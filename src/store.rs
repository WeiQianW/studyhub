//! Account storage. Progress, notes and preferences live in the visitor's own
//! private area of the artifact database. Outside Claude (for example the copy hosted
//! on Vercel) there is no account, so the same documents are kept in this browser instead.
use crate::dom::*;
use crate::{app, render, Sync};
use js_sys::{Array, Promise, JSON};
use std::cell::RefCell;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};

thread_local! {
    static COL: RefCell<Option<JsValue>> = RefCell::new(None);
    static DIRTY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static BUSY: RefCell<bool> = RefCell::new(false);
    static TIMER: RefCell<bool> = RefCell::new(false);
    static DBH: RefCell<Option<JsValue>> = RefCell::new(None);
    static UID: RefCell<Option<String>> = RefCell::new(None);
    static LOCAL: RefCell<Option<JsValue>> = RefCell::new(None);
    static WEB: RefCell<bool> = RefCell::new(false);
}
fn web() -> bool { WEB.with(|w| *w.borrow()) }

const LP: &str = "learning-hub:";
/// The browser store, when this copy runs outside Claude and the browser allows it.
fn local_store() -> Option<JsValue> {
    let w: JsValue = win().into();
    let ls = js_sys::Reflect::get(&w, &"localStorage".into()).ok()?;
    if ls.is_null() || ls.is_undefined() { return None; }
    // A browser that blocks storage throws on write: test once.
    call(&ls, "setItem", &[format!("{LP}probe").into(), "1".into()]).ok()?;
    let _ = call(&ls, "removeItem", &[format!("{LP}probe").into()]);
    Some(ls)
}
/// Load what this browser saved before. Returns false when the browser offers no storage.
fn load_local(keep: bool) -> Option<Vec<String>> {
    let ls = local_store()?;
    let mut got = Vec::new();
    let n = get(&ls, "length").as_f64().unwrap_or(0.0) as u32;
    let keys: Vec<String> = (0..n).filter_map(|i| call(&ls, "key", &[i.into()]).ok()?.as_string()).collect();
    for k in keys {
        let Some(id) = k.strip_prefix(LP) else { continue };
        if id != "hub" && !id.starts_with("note-") { continue; }
        let txt = call(&ls, "getItem", &[k.clone().into()]).ok().and_then(|v| v.as_string()).unwrap_or_default();
        apply_doc(id, &txt);
        got.push(id.to_string());
    }
    if keep { LOCAL.with(|l| *l.borrow_mut() = Some(ls)); }
    crate::apply_theme();
    Some(got)
}

/// The database namespace, once connected.
pub fn db() -> Option<JsValue> { DBH.with(|d| d.borrow().clone()) }
/// This visitor's id, once connected.
pub fn uid() -> Option<String> { UID.with(|u| u.borrow().clone()) }
/// Write one document of the per-user collection (JSON text). One write at a time is the caller's job.
pub async fn save_doc(id: &str, json: &str) -> bool {
    let Some(col) = COL.with(|c| c.borrow().clone()) else { return false };
    let val = JSON::parse(json).unwrap_or(JsValue::NULL);
    match call(&col, "doc", &[id.into()]) { Ok(d) => acall(&d, "set", &[val]).await.is_ok(), Err(_) => false }
}
/// Delete one document of the per-user collection.
pub async fn delete_doc(id: &str) -> bool {
    let Some(col) = COL.with(|c| c.borrow().clone()) else { return false };
    match call(&col, "doc", &[id.into()]) { Ok(d) => acall(&d, "delete", &[]).await.is_ok(), Err(_) => false }
}

fn set_sync(s: Sync) {
    app(|a| a.sync = s);
    crate::render_sync();
}

fn note_key(k: &str) -> String { format!("note-{}", k.replace('/', "_")) }

/// Connect to the account store and load whatever this person saved before.
pub fn init() {
    spawn_local(async {
        match connect().await {
            Some(col) => {
                COL.with(|c| *c.borrow_mut() = Some(col));
                set_sync(Sync::Cloud);
                crate::notebook::on_connected();
                render(false);
            }
            None => {
                crate::notebook::on_offline();
                // Hosted outside Claude: use the site's own sign-in when the learner is signed in.
                if crate::account::probe().await && crate::account::signed_in() {
                    if let Some(docs) = crate::account::load().await {
                        let has_hub = docs.iter().any(|(id, _)| id == "hub");
                        for (id, txt) in &docs { if id == "hub" || id.starts_with("note-") { apply_doc(id, txt); } }
                        WEB.with(|w| *w.borrow_mut() = true);
                        crate::apply_theme();
                        set_sync(Sync::Cloud);
                        // First sign-in: carry over what this browser saved so nothing is lost.
                        if !has_hub { if let Some(keys) = load_local(false) { mark("hub".into()); for k in keys { if k != "hub" { mark(k); } } } }
                        render(false);
                        return;
                    }
                }
                if load_local(true).is_some() { set_sync(Sync::Local); render(false); } else { set_sync(Sync::Off); }
            }
        }
    });
}

async fn connect() -> Option<JsValue> {
    let claude = get(&win(), "claude");
    if !get(&claude, "use").is_function() { return None; }
    let db = acall(&claude, "use", &["db".into()]).await.ok()?;
    let user = acall(&claude, "use", &["user".into()]).await.ok()?;
    if db.is_null() || db.is_undefined() || user.is_null() || user.is_undefined() { return None; }
    let uid = acall(&user, "id", &[]).await.ok()?.as_string()?;
    DBH.with(|d| *d.borrow_mut() = Some(db.clone()));
    UID.with(|u| *u.borrow_mut() = Some(uid.clone()));
    let col = call(&db, "collection", &[format!("data/users/{uid}").into()]).ok()?;
    let p: Promise = call(&col, "get", &[]).ok()?.dyn_into().ok()?;
    let snap = JsFuture::from(Promise::race(&Array::of2(&p, &sleep(10_000)))).await.ok()?;
    if snap.is_undefined() { return None; }
    let docs: Array = get(&snap, "docs").dyn_into().ok()?;
    for d in docs.iter() {
        let id = get(&d, "id").as_string().unwrap_or_default();
        let data = call(&d, "data", &[]).unwrap_or(JsValue::NULL);
        let txt = JSON::stringify(&data).ok().and_then(|s| s.as_string()).unwrap_or_default();
        if id.starts_with("hl-") || id == "nb-prefs" { crate::notebook::load_private(&id, &txt); continue; }
        apply_doc(&id, &txt);
    }
    crate::apply_theme();
    Some(col)
}

/// Apply one saved document (progress and preferences, or a note) to the app state.
fn apply_doc(id: &str, txt: &str) {
    let v: serde_json::Value = serde_json::from_str(txt).unwrap_or(serde_json::Value::Null);
    app(|a| {
        if id == "hub" {
        if let Some(l) = v["lang"].as_str() { a.zh = l == "zh"; a.both = l == "both"; }
        if let Some(t) = v["theme"].as_str() { a.theme = t.to_string(); }
        if let Some(arr) = v["done"].as_array() {
            for k in arr { if let Some(k) = k.as_str() { a.done.insert(k.to_string()); } }
        }
        if let (Some(r), Some(t)) = (v["last"].as_str(), v["lastTitle"].as_str()) { a.last = Some((r.to_string(), t.to_string())); }
        } else if let Some(k) = id.strip_prefix("note-") {
        if let Some(t) = v["text"].as_str() { a.notes.insert(k.to_string(), t.to_string()); }
        }
    });
}

/// Queue the main document (preferences and progress) for saving.
pub fn save() { mark("hub".into()); }
/// Queue one note for saving.
pub fn save_note(k: &str) { mark(note_key(k)); }

fn mark(key: String) {
    if let Some(ls) = LOCAL.with(|l| l.borrow().clone()) {
        let ok = call(&ls, "setItem", &[format!("{LP}{key}").into(), body(&key).into()]).is_ok();
        set_sync(if ok { Sync::Local } else { Sync::Failed });
        return;
    }
    if COL.with(|c| c.borrow().is_none()) && !web() { return; }
    DIRTY.with(|d| d.borrow_mut().insert(key));
    if TIMER.with(|t| t.replace(true)) { return; }
    timeout(900, || { TIMER.with(|t| *t.borrow_mut() = false); flush(); });
}

fn body(key: &str) -> String {
    app(|a| {
        if key == "hub" {
            let mut done: Vec<&String> = a.done.iter().collect();
            done.sort();
            serde_json::json!({"lang": if a.both {"both"} else if a.zh {"zh"} else {"en"}, "theme": a.theme, "done": done,
                "last": a.last.as_ref().map(|l| l.0.clone()), "lastTitle": a.last.as_ref().map(|l| l.1.clone())}).to_string()
        } else {
            let k = key.trim_start_matches("note-");
            serde_json::json!({"text": a.notes.get(k).cloned().unwrap_or_default()}).to_string()
        }
    })
}

/// Write queued documents one at a time, so two writes never race on one document.
fn flush() {
    if BUSY.with(|b| b.replace(true)) { return; }
    spawn_local(async {
        set_sync(Sync::Saving);
        let mut ok = true;
        loop {
            let next = DIRTY.with(|d| { let mut d = d.borrow_mut(); let k = d.iter().next().cloned(); if let Some(k) = &k { d.remove(k); } k });
            let Some(key) = next else { break };
            if web() {
                if !crate::account::put(&key, &body(&key)).await { DIRTY.with(|d| d.borrow_mut().insert(key)); ok = false; break; }
                continue;
            }
            let Some(col) = COL.with(|c| c.borrow().clone()) else { break };
            let val = JSON::parse(&body(&key)).unwrap_or(JsValue::NULL);
            let res = match call(&col, "doc", &[key.clone().into()]) { Ok(d) => acall(&d, "set", &[val]).await, Err(e) => Err(e) };
            if res.is_err() { ok = false; break; }
        }
        BUSY.with(|b| *b.borrow_mut() = false);
        set_sync(if ok { Sync::Cloud } else { Sync::Failed });
    });
}
