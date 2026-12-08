//! Text highlighting and the notebook.
//!
//! Select text in a Mechatronics topic (or a formula-sheet row): a toolbar offers four colours,
//! "Add note" and "Ask the guide". A highlight is stored as `{topic, sec, quote, occ, color, note, ts}`:
//! the section index, the quoted text and which occurrence of that text in the section it is.
//! Marks are re-found from that on every render, so they survive re-renders and lazily opened sections.
//!
//! Storage is on the account only. Private items are documents `hl-<id>` in the per-user collection;
//! shared items are documents `nb/<uid>/items/<id>` (with an index document `nb/<uid>`), readable by
//! everyone who can open the page. Nothing is written to the browser.
use crate::data::MechIndex;
use crate::dom::*;
use crate::{app, tr};
use js_sys::{Array, Date, Math, Promise};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlTextAreaElement, Node, Text};

const COLORS: [(&str, &str); 4] = [("yellow", "#f5c518"), ("green", "#2fcf86"), ("blue", "#3aa0ff"), ("pink", "#ff6fae")];
const FX_BASE: i64 = 1_000_000;
const CONTAINERS: &str = "details[id^='ms-'] > .fold-b > .body, .fxr";

fn hex(c: &str) -> &'static str { COLORS.iter().find(|x| x.0 == c).map(|x| x.1).unwrap_or(COLORS[0].1) }

#[derive(Clone)]
struct Item {
    id: String,
    owner: String, // "" = mine, otherwise the classmate's user id
    topic: String,
    sec: i64,
    quote: String,
    occ: usize,
    color: String,
    note: String,
    ts: f64,
    shared: bool, // where the person wants it
    loc: bool,    // where the document lives now
}

#[derive(Clone)]
struct Pending { topic: String, sec: i64, quote: String, occ: usize }

#[derive(Clone)]
enum Target { Private(String), Shared(String, String), Index(String) }

struct Job { target: Target, body: Option<String>, item: Option<String>, del_after: Option<Target> }

struct St {
    mine: Vec<Item>,
    others: Vec<Item>,
    names: HashMap<String, String>,
    uid: String,
    signed: Option<bool>,
    open: bool,
    all: bool,
    show_others: bool,
    def_shared: bool,
    editing: Option<String>,
    focus: Option<String>,
    pending: Option<Pending>,
    queue: VecDeque<Job>,
    running: bool,
    index_ok: bool,
    warned: bool,
    dirty: HashSet<String>,
}

thread_local! {
    static ST: RefCell<St> = RefCell::new(St { mine: vec![], others: vec![], names: HashMap::new(), uid: String::new(), signed: None, open: false, all: false,
        show_others: true, def_shared: false, editing: None, focus: None, pending: None, queue: VecDeque::new(), running: false, index_ok: false, warned: false, dirty: HashSet::new() });
    static READY: Cell<bool> = Cell::new(false);
    static SAVE_TIMER: Cell<bool> = Cell::new(false);
}
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R { ST.with(|s| f(&mut s.borrow_mut())) }

// ---------- small helpers ----------

fn ws(c: u16) -> bool { c == 32 || c == 9 || c == 10 || c == 13 || c == 160 || c == 12 }
fn squash(s: &str) -> String { s.split(|c: char| c.is_whitespace()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ") }
fn new_id() -> String {
    let mut n = Date::now() as u64;
    let mut s = String::new();
    while n > 0 { s.insert(0, std::char::from_digit((n % 36) as u32, 36).unwrap_or('0')); n /= 36; }
    for _ in 0..5 { s.push(std::char::from_digit((Math::random() * 36.0) as u32 % 36, 36).unwrap_or('0')); }
    format!("h{s}")
}
fn safe_id(s: &str) -> bool { !s.is_empty() && s.len() <= 48 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') }
fn fx_sec(data_s: &str) -> i64 {
    let mut h: u32 = 2166136261;
    for b in data_s.bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); }
    FX_BASE + (h % 1_000_000_000) as i64
}
/// The notebook key of the page being viewed: a topic id, or `mech-fx` / `math-fx`.
fn page_key() -> Option<String> {
    let h = hash();
    if h == "mech-fx" || h == "math-fx" { return Some(h); }
    h.strip_prefix("mech-t-").map(|x| x.to_string())
}
fn route_of(topic: &str) -> String { if topic.ends_with("-fx") { topic.to_string() } else { format!("mech-t-{topic}") } }
fn topic_label(topic: &str) -> String {
    match topic {
        "mech-fx" => return tr("Mechatronics formula sheet", "机电公式表").to_string(),
        "math-fx" => return tr("Math formula sheet", "数学公式表").to_string(),
        _ => {}
    }
    if let Some(ix) = crate::need::<MechIndex>(crate::mech::IDX) {
        if let Some(tp) = ix.topics.iter().find(|x| x.id == topic) { return crate::t1(&tp.title).to_string(); }
    }
    topic.to_string()
}
fn toast(msg: &str) {
    let d = doc();
    if let Some(old) = by_id("nbToast") { old.remove(); }
    let Ok(e) = d.create_element("div") else { return };
    e.set_id("nbToast");
    e.set_class_name("nbtoast");
    let _ = e.set_attribute("role", "status");
    e.set_text_content(Some(msg));
    if let Some(b) = d.body() { let _ = b.append_child(&e); }
    timeout(5000, || { if let Some(x) = by_id("nbToast") { x.remove(); } });
}
fn offline_notice() {
    let first = st(|s| !s.warned && s.signed == Some(false));
    if first {
        st(|s| s.warned = true);
        toast(tr("Not saved: sign in to Claude to keep your highlights. They stay for this visit only.", "未保存：请登录 Claude 以保存高亮。它们只在本次访问中保留。"));
    }
}
fn date_text(ts: f64) -> String {
    if ts <= 0.0 { return String::new(); }
    let d = Date::new(&JsValue::from_f64(ts));
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}", M[(d.get_month() as usize).min(11)], d.get_date())
}

// ---------- text model of one section ----------

struct Model { nodes: Vec<(Text, usize, usize)>, full: Vec<u16>, norm: Vec<u16>, map: Vec<usize> }

fn model(root: &Element) -> Model {
    let mut nodes = Vec::new();
    let mut full: Vec<u16> = Vec::new();
    if let Ok(w) = doc().create_tree_walker_with_what_to_show(root, 4) {
        while let Ok(Some(n)) = w.next_node() {
            let Ok(tx) = n.dyn_into::<Text>() else { continue };
            if let Some(p) = tx.parent_element() { if p.closest("svg,.tex,.katex,script,style").ok().flatten().is_some() { continue; } }
            let u: Vec<u16> = tx.data().encode_utf16().collect();
            nodes.push((tx, full.len(), u.len()));
            full.extend(u);
        }
    }
    let mut norm: Vec<u16> = Vec::new();
    let mut map: Vec<usize> = Vec::new();
    for (i, &c) in full.iter().enumerate() {
        if ws(c) { if norm.last() == Some(&32) { continue; } norm.push(32); } else { norm.push(c); }
        map.push(i);
    }
    Model { nodes, full, norm, map }
}
fn find_all(h: &[u16], q: &[u16]) -> Vec<usize> {
    let mut v = Vec::new();
    if q.is_empty() || q.len() > h.len() { return v; }
    for i in 0..=(h.len() - q.len()) { if &h[i..i + q.len()] == q { v.push(i); } }
    v
}
fn quote_units(q: &str) -> Vec<u16> { squash(q).encode_utf16().collect() }
/// Where a saved quote sits in the section: a range of `full` offsets.
fn locate(m: &Model, quote: &str, occ: usize) -> Option<(usize, usize)> {
    let q = quote_units(quote);
    let hits = find_all(&m.norm, &q);
    let i = *hits.get(occ).or_else(|| hits.first())?;
    Some((m.map[i], m.map[i + q.len() - 1] + 1))
}
/// Offset in `full` of a DOM boundary point inside `root`.
fn pos(m: &Model, root: &Element, cont: &Node, off: u32) -> Option<usize> {
    let r = doc().create_range().ok()?;
    r.set_start(root, 0).ok()?;
    r.set_end(cont, off).ok()?;
    let mut last = 0;
    for (tx, s, l) in &m.nodes {
        let n: &Node = tx.as_ref();
        if n.is_same_node(Some(cont)) { return Some(s + (off as usize).min(*l)); }
        if r.compare_point(n, *l as u32).ok()? == 0 { last = s + l; } else { break; }
    }
    Some(last)
}
fn mark_attrs(it: &Item, mk: &Element) {
    let mut cls = String::from("hl");
    if !it.note.is_empty() { cls.push_str(" has-note"); }
    if !it.owner.is_empty() { cls.push_str(" other"); }
    mk.set_class_name(&cls);
    let _ = mk.set_attribute("data-id", &it.id);
    if !it.owner.is_empty() { let _ = mk.set_attribute("data-o", &it.owner); }
    let _ = mk.set_attribute("style", &format!("--c:{}", hex(&it.color)));
    if !it.note.is_empty() { let _ = mk.set_attribute("title", &it.note); }
}
/// Wrap every text node part inside `s..e` in a `<mark>`.
fn wrap(m: &Model, s: usize, e: usize, it: &Item) -> bool {
    let mut any = false;
    for (tx, st0, len) in &m.nodes {
        let a = s.max(*st0);
        let b = e.min(st0 + len);
        if a >= b || m.full[a..b].iter().all(|c| ws(*c)) { continue; }
        let Some(parent) = tx.parent_element() else { continue };
        if matches!(parent.tag_name().as_str(), "TABLE" | "TBODY" | "THEAD" | "TFOOT" | "TR" | "UL" | "OL" | "COLGROUP" | "SELECT") { continue; }
        let mut node = tx.clone();
        if a > *st0 { match node.split_text((a - st0) as u32) { Ok(r) => node = r, Err(_) => continue } }
        if b - a < node.length() as usize { let _ = node.split_text((b - a) as u32); }
        let Ok(mk) = doc().create_element("mark") else { continue };
        mark_attrs(it, &mk);
        if parent.insert_before(&mk, Some(&node)).is_ok() { let _ = mk.append_child(&node); any = true; }
    }
    any
}
fn unwrap_marks(c: &Element) {
    let mut marks = Vec::new();
    if let Ok(l) = c.query_selector_all("mark.hl") { for i in 0..l.length() { if let Some(n) = l.item(i) { marks.push(n); } } }
    for mk in marks {
        let Some(p) = mk.parent_node() else { continue };
        while let Some(ch) = mk.first_child() { let _ = p.insert_before(&ch, Some(&mk)); }
        let _ = p.remove_child(&mk);
    }
    c.normalize();
}

fn containers() -> Vec<(Element, i64)> {
    let mut v = Vec::new();
    let Some(key) = page_key() else { return v };
    if key.ends_with("-fx") {
        each("#view .fxr", |e| { let s = e.get_attribute("data-s").unwrap_or_default(); v.push((e, fx_sec(&s))); });
    } else {
        each("#view details.fold[id^='ms-']", |d| {
            let n: i64 = d.id().trim_start_matches("ms-").parse().unwrap_or(-1);
            if n >= 0 { if let Ok(Some(b)) = d.query_selector(":scope > .fold-b > .body") { v.push((b, n)); } }
        });
    }
    v
}
/// Draw the marks of every item that belongs to this page. Safe to call any number of times.
fn apply_all() {
    let Some(key) = page_key() else { return };
    let (items, show) = st(|s| {
        let mut v: Vec<Item> = s.mine.iter().filter(|i| i.topic == key).cloned().collect();
        if s.show_others { v.extend(s.others.iter().filter(|i| i.topic == key).cloned()); }
        (v, s.show_others)
    });
    let _ = show;
    for (c, sec) in containers() {
        let mine: Vec<&Item> = items.iter().filter(|i| i.sec == sec).collect();
        let sig = mine.iter().map(|i| format!("{}:{}:{}:{}:{}", i.owner, i.id, i.color, i.note.is_empty() as u8, i.quote.len())).collect::<Vec<_>>().join(",");
        let has = c.query_selector("mark.hl").ok().flatten().is_some();
        if c.get_attribute("data-nbsig").as_deref() == Some(sig.as_str()) && (mine.is_empty() || has) { continue; }
        unwrap_marks(&c);
        for it in mine {
            let m = model(&c);
            if let Some((s, e)) = locate(&m, &it.quote, it.occ) { wrap(&m, s, e, it); }
        }
        let _ = c.set_attribute("data-nbsig", &sig);
    }
}

// ---------- selection and toolbar ----------

fn container_of(n: &Node) -> Option<Element> {
    let e = if let Some(e) = n.dyn_ref::<Element>() { e.clone() } else { n.parent_element()? };
    e.closest(CONTAINERS).ok().flatten()
}
fn section_of(c: &Element) -> Option<i64> {
    if c.class_list().contains("fxr") { return Some(fx_sec(&c.get_attribute("data-s").unwrap_or_default())); }
    let d = c.closest("details[id^='ms-']").ok().flatten()?;
    d.id().trim_start_matches("ms-").parse().ok()
}
/// What the current selection would highlight, with its screen rectangle (top, bottom, left, width).
fn read_selection() -> Option<(Pending, (f64, f64, f64, f64))> {
    let key = page_key()?;
    let sel = win().get_selection().ok()??;
    if sel.is_collapsed() || sel.range_count() == 0 { return None; }
    let r = sel.get_range_at(0).ok()?;
    let sc = r.start_container().ok()?;
    let ec = r.end_container().ok()?;
    let c = container_of(&sc)?;
    let m = model(&c);
    let s = pos(&m, &c, &sc, r.start_offset().ok()?)?;
    let e = match container_of(&ec) { Some(c2) if c2.is_same_node(Some(&c)) => pos(&m, &c, &ec, r.end_offset().ok()?)?, _ => m.full.len() };
    if e <= s { return None; }
    let mut ns = m.map.iter().position(|&x| x >= s)?;
    let mut ne = m.map.iter().rposition(|&x| x < e)?;
    while ns < ne && m.norm[ns] == 32 { ns += 1; }
    while ne > ns && m.norm[ne] == 32 { ne -= 1; }
    if ne < ns || m.norm[ns] == 32 { return None; }
    let q = &m.norm[ns..=ne];
    if q.len() > 2000 { return None; }
    let occ = find_all(&m.norm, q).iter().position(|&i| i == ns).unwrap_or(0);
    let rc = r.get_bounding_client_rect();
    Some((Pending { topic: key, sec: section_of(&c)?, quote: String::from_utf16_lossy(q), occ }, (rc.top(), rc.bottom(), rc.left(), rc.width())))
}
fn toolbar() -> Option<Element> { by_id("nbTb") }
fn hide_toolbar() {
    if let Some(tb) = toolbar() { let _ = tb.set_attribute("hidden", ""); }
    st(|s| s.pending = None);
}
fn refresh_toolbar() {
    let Some(tb) = toolbar() else { return };
    let Some((p, (top, bottom, left, width))) = read_selection() else { hide_toolbar(); return };
    st(|s| s.pending = Some(p));
    let ask = by_id("gbtn").map(|g| !g.has_attribute("hidden")).unwrap_or(false);
    if let Some(b) = tb.query_selector("[data-nb='ask']").ok().flatten() { if ask { let _ = b.remove_attribute("hidden"); } else { let _ = b.set_attribute("hidden", ""); } }
    let _ = tb.remove_attribute("hidden");
    let w = tb.dyn_ref::<HtmlElement>().map(|h| h.offset_width() as f64).unwrap_or(260.0);
    let vw = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1000.0);
    let (sx, sy) = (win().scroll_x().unwrap_or(0.0), win().scroll_y().unwrap_or(0.0));
    let y = if top > 70.0 { top - 52.0 } else { bottom + 10.0 };
    let x = (left + width / 2.0 - w / 2.0).clamp(8.0, (vw - w - 8.0).max(8.0));
    let _ = tb.set_attribute("style", &format!("top:{:.0}px;left:{:.0}px", y + sy, x + sx));
}

// ---------- items: create, change, delete ----------

fn find_mut<R>(id: &str, owner: &str, f: impl FnOnce(&mut Item) -> R) -> Option<R> {
    st(|s| { let v = if owner.is_empty() { &mut s.mine } else { &mut s.others }; v.iter_mut().find(|i| i.id == id && i.owner == owner).map(f) })
}
fn json_of(i: &Item) -> String {
    serde_json::json!({"topic": i.topic, "sec": i.sec, "quote": i.quote, "occ": i.occ, "color": i.color, "note": i.note, "ts": i.ts}).to_string()
}
fn push_job(j: Job) {
    st(|s| {
        s.queue.retain(|q| !same_target(&q.target, &j.target));
        s.queue.push_back(j);
    });
    pump();
}
fn same_target(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::Private(x), Target::Private(y)) => x == y,
        (Target::Shared(u, x), Target::Shared(v, y)) => u == v && x == y,
        (Target::Index(x), Target::Index(y)) => x == y,
        _ => false,
    }
}
/// Save one of my items where it should live now, and remove it from where it lived before.
fn persist(id: &str) {
    let Some(it) = st(|s| s.mine.iter().find(|i| i.id == id).cloned()) else { return };
    let signed = st(|s| s.signed);
    if signed == Some(false) { offline_notice(); return; }
    let (uid, index_ok) = st(|s| (s.uid.clone(), s.index_ok));
    if it.shared {
        if !index_ok && signed == Some(true) {
            st(|s| s.index_ok = true);
            push_job(Job { target: Target::Index(uid.clone()), body: Some(serde_json::json!({"n": 1, "ts": Date::now()}).to_string()), item: Some(id.to_string()), del_after: None });
        }
        let del = if !it.loc { Some(Target::Private(id.to_string())) } else { None };
        push_job(Job { target: Target::Shared(uid, id.to_string()), body: Some(json_of(&it)), item: Some(id.to_string()), del_after: del });
    } else {
        let del = if it.loc { Some(Target::Shared(uid, id.to_string())) } else { None };
        push_job(Job { target: Target::Private(id.to_string()), body: Some(json_of(&it)), item: Some(id.to_string()), del_after: del });
    }
}
fn schedule_save(id: &str) {
    st(|s| { s.dirty.insert(id.to_string()); });
    if SAVE_TIMER.with(|t| t.replace(true)) { return; }
    timeout(800, || { SAVE_TIMER.with(|t| t.set(false)); flush_dirty(); });
}
fn flush_dirty() {
    let ids: Vec<String> = st(|s| s.dirty.drain().collect());
    for id in ids { persist(&id); }
}
fn save_prefs() {
    if st(|s| s.signed) != Some(true) { return; }
    let (d, o) = st(|s| (s.def_shared, s.show_others));
    push_job(Job { target: Target::Private("nb-prefs".into()), body: Some(serde_json::json!({"defShared": d, "showOthers": o}).to_string()), item: None, del_after: None });
}
fn add_highlight(color: &str) -> Option<String> {
    let p = st(|s| s.pending.clone())?;
    let id = new_id();
    let shared = st(|s| s.def_shared && s.signed == Some(true));
    let it = Item { id: id.clone(), owner: String::new(), topic: p.topic, sec: p.sec, quote: p.quote, occ: p.occ, color: color.to_string(), note: String::new(), ts: Date::now(), shared, loc: false };
    st(|s| s.mine.push(it));
    if let Some(sel) = win().get_selection().ok().flatten() { let _ = sel.remove_all_ranges(); }
    hide_toolbar();
    apply_all();
    persist(&id);
    update_fab();
    offline_notice();
    if st(|s| s.open) { render_panel(); }
    Some(id)
}
fn delete_item(id: &str) {
    let Some(it) = st(|s| { let p = s.mine.iter().position(|i| i.id == id)?; Some(s.mine.remove(p)) }) else { return };
    if st(|s| s.signed) == Some(true) {
        let uid = st(|s| s.uid.clone());
        let target = if it.loc { Target::Shared(uid, id.to_string()) } else { Target::Private(id.to_string()) };
        push_job(Job { target, body: None, item: None, del_after: None });
    }
    apply_all();
    update_fab();
    render_panel();
}
/// A write to a shared path was refused (a viewer cannot write): keep the item private and say so.
fn refuse(id: &str) {
    let was = find_mut(id, "", |i| { let w = i.shared; i.shared = false; w }).unwrap_or(false);
    st(|s| s.index_ok = s.mine.iter().any(|i| i.loc && i.shared));
    persist(id);
    if was {
        toast(tr("Couldn't share: your account can't write shared notes here. Kept private.", "无法分享：你的账户没有在此写入共享笔记的权限，已保留为私有。"));
    }
    render_panel();
}

// ---------- the write queue (one write at a time) ----------

fn pump() {
    if st(|s| s.running || s.signed != Some(true) || s.queue.is_empty()) { return; }
    st(|s| s.running = true);
    spawn_local(async {
        loop {
            let Some(job) = st(|s| s.queue.pop_front()) else { break };
            let ok = write(&job.target, job.body.as_deref()).await;
            if ok {
                if let Some(id) = &job.item {
                    let to_shared = matches!(job.target, Target::Shared(..));
                    if !matches!(job.target, Target::Index(_)) { find_mut(id, "", |i| i.loc = to_shared); }
                }
                if let Some(d) = job.del_after { push_job_inner(Job { target: d, body: None, item: None, del_after: None }); }
            } else if let (Some(id), true) = (&job.item, matches!(job.target, Target::Shared(..) | Target::Index(_)) && job.body.is_some()) {
                st(|s| s.queue.retain(|q| q.item.as_deref() != Some(id.as_str()) || !matches!(q.target, Target::Shared(..))));
                refuse(id);
            }
        }
        st(|s| s.running = false);
    });
}
fn push_job_inner(j: Job) { st(|s| s.queue.push_back(j)); }
async fn write(target: &Target, body: Option<&str>) -> bool {
    match target {
        Target::Private(id) => {
            let doc_id = if id == "nb-prefs" { id.clone() } else { format!("hl-{id}") };
            match body { Some(b) => crate::store::save_doc(&doc_id, b).await, None => crate::store::delete_doc(&doc_id).await }
        }
        Target::Shared(uid, id) => {
            let Some(db) = crate::store::db() else { return false };
            let Ok(col) = call(&db, "collection", &[format!("nb/{uid}/items").into()]) else { return false };
            doc_write(&col, id, body).await
        }
        Target::Index(uid) => {
            let Some(db) = crate::store::db() else { return false };
            let Ok(col) = call(&db, "collection", &["nb".into()]) else { return false };
            doc_write(&col, uid, body).await
        }
    }
}
async fn doc_write(col: &JsValue, id: &str, body: Option<&str>) -> bool {
    let Ok(d) = call(col, "doc", &[id.into()]) else { return false };
    match body {
        Some(b) => { let v = js_sys::JSON::parse(b).unwrap_or(JsValue::NULL); acall(&d, "set", &[v]).await.is_ok() }
        None => acall(&d, "delete", &[]).await.is_ok(),
    }
}

// ---------- loading ----------

fn parse_item(id: &str, v: &serde_json::Value, owner: &str, shared: bool) -> Option<Item> {
    if !safe_id(id) { return None; }
    let quote = v["quote"].as_str()?.to_string();
    if squash(&quote).is_empty() || quote.len() > 4000 { return None; }
    let topic = v["topic"].as_str()?.to_string();
    if !safe_id(&topic) { return None; }
    let sec = v["sec"].as_i64().or_else(|| v["sec"].as_f64().map(|f| f as i64))?;
    let color = v["color"].as_str().filter(|c| COLORS.iter().any(|x| x.0 == *c)).unwrap_or("yellow").to_string();
    Some(Item { id: id.to_string(), owner: owner.to_string(), topic, sec, quote, occ: v["occ"].as_u64().unwrap_or(0) as usize, color,
        note: v["note"].as_str().unwrap_or("").chars().take(4000).collect(), ts: v["ts"].as_f64().unwrap_or(0.0), shared, loc: shared })
}
/// Called by the store while it loads this person's documents.
pub fn load_private(id: &str, json: &str) {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    if id == "nb-prefs" {
        st(|s| { s.def_shared = v["defShared"].as_bool().unwrap_or(false); s.show_others = v["showOthers"].as_bool().unwrap_or(true); });
    } else if let Some(i) = id.strip_prefix("hl-") {
        if let Some(it) = parse_item(i, &v, "", false) { st(|s| if !s.mine.iter().any(|x| x.id == it.id) { s.mine.push(it); }); }
    }
}
pub fn on_offline() {
    st(|s| { s.signed = Some(false); s.queue.clear(); });
    update_fab();
    render_panel();
}
pub fn on_connected() {
    let uid = crate::store::uid().unwrap_or_default();
    st(|s| { s.uid = uid; s.signed = Some(true); });
    update_fab();
    spawn_local(async {
        load_shared().await;
        apply_all();
        update_fab();
        render_panel();
        pump();
    });
    pump();
}
async fn docs_of(col: &JsValue) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    let Ok(p) = call(col, "get", &[]) else { return out };
    let Ok(p) = p.dyn_into::<Promise>() else { return out };
    let Ok(snap) = JsFuture::from(Promise::race(&Array::of2(&p, &sleep(10_000)))).await else { return out };
    if snap.is_undefined() { return out; }
    let Ok(docs) = get(&snap, "docs").dyn_into::<Array>() else { return out };
    for d in docs.iter() {
        let id = get(&d, "id").as_string().unwrap_or_default();
        let data = call(&d, "data", &[]).unwrap_or(JsValue::NULL);
        let txt = js_sys::JSON::stringify(&data).ok().and_then(|s| s.as_string()).unwrap_or_default();
        out.push((id, serde_json::from_str(&txt).unwrap_or(serde_json::Value::Null)));
    }
    out
}
async fn load_shared() {
    let (Some(db), uid) = (crate::store::db(), st(|s| s.uid.clone())) else { return };
    if uid.is_empty() { return; }
    if let Ok(col) = call(&db, "collection", &[format!("nb/{uid}/items").into()]) {
        for (id, v) in docs_of(&col).await {
            if let Some(it) = parse_item(&id, &v, "", true) { st(|s| { s.index_ok = true; if let Some(x) = s.mine.iter_mut().find(|x| x.id == it.id) { *x = it; } else { s.mine.push(it); } }); }
        }
    }
    let mut people: Vec<String> = Vec::new();
    if let Ok(col) = call(&db, "collection", &["nb".into()]) {
        for (id, _) in docs_of(&col).await { if id != uid && safe_id(&id) { people.push(id); } }
    }
    let mut found: Vec<Item> = Vec::new();
    for p in &people {
        if let Ok(col) = call(&db, "collection", &[format!("nb/{p}/items").into()]) {
            for (id, v) in docs_of(&col).await { if let Some(it) = parse_item(&id, &v, p, true) { found.push(it); } }
        }
    }
    let owners: Vec<String> = { let mut s: Vec<String> = found.iter().map(|i| i.owner.clone()).collect(); s.sort(); s.dedup(); s };
    st(|s| s.others = found);
    if owners.is_empty() { return; }
    let claude = get(&win(), "claude");
    if !get(&claude, "use").is_function() { return; }
    if let Ok(user) = acall(&claude, "use", &["user".into()]).await {
        if user.is_null() || user.is_undefined() { return; }
        let arr = Array::new();
        for o in &owners { arr.push(&JsValue::from_str(o)); }
        if let Ok(res) = acall(&user, "profiles", &[arr.into()]).await {
            for o in &owners {
                if let Some(n) = get(&get(&res, o), "name").as_string() { st(|s| { s.names.insert(o.clone(), n); }); }
            }
        }
    }
}

// ---------- panel ----------

fn update_fab() {
    let n = st(|s| s.mine.len());
    if let Some(b) = by_id("nbFab").and_then(|e| e.query_selector("b").ok().flatten()) { b.set_text_content(Some(&n.to_string())); }
}
fn dots(it: &Item) -> String {
    COLORS.iter().map(|(n, h)| format!(r#"<button class="dot8{}" data-nb="recolor" data-c="{n}" style="--c:{h}" aria-label="{n}"></button>"#, if it.color == *n { " on" } else { "" })).collect()
}
fn item_html(it: &Item, mine: bool, editing: &Option<String>, focus: &Option<String>) -> String {
    let note = if mine && (!it.note.is_empty() || editing.as_deref() == Some(&it.id)) {
        format!(r#"<textarea data-nb-note="{}" rows="2" placeholder="{}" aria-label="{}">{}</textarea>"#, esc(&it.id), tr("Your note", "你的笔记"), tr("Note", "笔记"), esc(&it.note))
    } else if !mine && !it.note.is_empty() { format!(r#"<p class="nbn">{}</p>"#, esc(&it.note)) } else { String::new() };
    let tools = if mine {
        format!(r#"<button class="lnk" data-nb="edit">{}</button>{}<button class="lnk" data-nb="share" aria-pressed="{sh}">{}</button><button class="lnk danger" data-nb="del">{}</button>"#,
            if it.note.is_empty() { tr("Add note", "添加笔记") } else { tr("Edit note", "编辑笔记") }, dots(it),
            if it.shared { tr("Shared", "已分享") } else { tr("Private", "私有") }, tr("Delete", "删除"), sh = it.shared)
    } else { String::new() };
    format!(r#"<div class="nbi{}" data-id="{}" data-o="{}" style="--c:{}"><span class="nbt">{}</span><blockquote class="nbq">{}</blockquote>{note}<div class="nbrow nbm"><button class="lnk" data-nb="go">{}</button>{tools}<span class="nbd">{}</span></div></div>"#,
        if focus.as_deref() == Some(&it.id) { " pulse" } else { "" }, esc(&it.id), esc(&it.owner), hex(&it.color), esc(&topic_label(&it.topic)), esc(&it.quote), tr("Go to", "跳转"), date_text(it.ts))
}
fn list_html(items: &[Item], mine: bool, all: bool, editing: &Option<String>, focus: &Option<String>) -> String {
    if items.is_empty() { return format!(r#"<p class="nbempty">{}</p>"#, tr("Nothing highlighted here yet.", "这里还没有高亮。")); }
    let mut g: BTreeMap<String, Vec<&Item>> = BTreeMap::new();
    for i in items { g.entry(if all { topic_label(&i.topic) } else { String::new() }).or_default().push(i); }
    g.iter().map(|(h, v)| format!("{}{}", if h.is_empty() { String::new() } else { format!(r#"<h4 class="nbgrp">{}</h4>"#, esc(h)) },
        v.iter().map(|i| item_html(i, mine, editing, focus)).collect::<String>())).collect::<Vec<_>>().join("")
}
fn render_panel() {
    let Some(p) = by_id("nb") else { return };
    if !st(|s| s.open) { let _ = p.set_attribute("hidden", ""); return; }
    let (mine, others, names, all, show, def_sh, signed, editing, focus) = st(|s| (s.mine.clone(), s.others.clone(), s.names.clone(), s.all, s.show_others, s.def_shared, s.signed, s.editing.clone(), s.focus.clone()));
    let key = page_key();
    let on_page = |i: &&Item| all || key.as_deref() == Some(i.topic.as_str());
    let mut mine_v: Vec<Item> = mine.iter().filter(on_page).cloned().collect();
    mine_v.sort_by(|a, b| a.topic.cmp(&b.topic).then(a.sec.cmp(&b.sec)).then(a.ts.partial_cmp(&b.ts).unwrap_or(std::cmp::Ordering::Equal)));
    let status = match signed {
        Some(false) => format!(r#"<p class="nbstat">{}</p>"#, tr("Not saved: sign in to Claude. Your highlights stay for this visit only.", "未保存：请登录 Claude。高亮只在本次访问中保留。")),
        _ => String::new(),
    };
    let def = if signed == Some(true) { format!(r#"<div class="nbdef"><span>{}</span><span class="seg"><button data-nb="def" data-v="0" aria-pressed="{}">{}</button><button data-nb="def" data-v="1" aria-pressed="{}">{}</button></span></div>"#,
        tr("New highlights are", "新高亮默认"), !def_sh, tr("Private", "私有"), def_sh, tr("Shared", "分享")) } else { String::new() };
    let mut people: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for i in others.iter().filter(on_page) { people.entry(i.owner.clone()).or_default().push(i.clone()); }
    let others_html = if people.is_empty() { format!(r#"<p class="nbempty">{}</p>"#, tr("No classmates have shared notes here yet.", "还没有同学在这里分享笔记。")) } else {
        people.iter().map(|(o, v)| format!(r#"<details class="nbbox" open><summary class="nbh"><div class="nbwho"><b>{}</b></div><span class="nbc">{}</span></summary>{}</details>"#,
            esc(names.get(o).map(|s| s.as_str()).unwrap_or(tr("Classmate", "同学"))), v.len(), list_html(v, false, all, &editing, &focus))).collect::<String>()
    };
    p.set_inner_html(&format!(r#"<div class="nbhead"><h3>{}</h3><button class="ibtn" data-nb="close" aria-label="{}">✕</button></div>
<div class="seg nbscope"><button data-nb="scope" data-s="page" aria-pressed="{}">{}</button><button data-nb="scope" data-s="all" aria-pressed="{}">{}</button></div>{status}
<section class="nbbox mine"><div class="nbh"><div class="nbwho"><b>{}</b></div><span class="nbc">{}</span></div>{def}<p class="nbhint">{}</p><div class="nbl">{}</div></section>
<div class="nbhead2"><h4>{}</h4><label class="nbchk"><input type="checkbox" id="nbShow"{}> <span>{}</span></label></div>{others_html}"#,
        tr("Notebook", "笔记本"), tr("Close", "关闭"), !all, tr("This page", "本页"), all, tr("All topics", "全部课题"),
        tr("My notebook", "我的笔记本"), mine.len(), tr("Select any text in the topic notes or formula sheets to highlight it.", "在课题笔记或公式表中选中任意文字即可高亮。"),
        list_html(&mine_v, true, all, &editing, &focus), tr("Classmates' notebooks", "同学的笔记本"), if show { " checked" } else { "" }, tr("Show their highlights in the text", "在正文中显示他们的高亮")));
    if let Some(id) = st(|s| s.editing.take()) {
        if let Ok(Some(ta)) = p.query_selector(&format!("textarea[data-nb-note='{id}']")) { if let Some(h) = ta.dyn_ref::<HtmlElement>() { let _ = h.focus(); } }
    }
    let _ = p.remove_attribute("hidden");
}
fn set_open(open: bool) {
    st(|s| s.open = open);
    if let Some(b) = doc().body() { let _ = b.class_list().toggle_with_force("nb-open", open); }
    if open {
        if let (Some(p), Some(h)) = (by_id("nb"), doc().query_selector(".tb").ok().flatten()) {
            let bottom = h.get_bounding_client_rect().bottom().max(0.0);
            let _ = p.set_attribute("style", &format!("--hdr:{bottom:.0}px"));
        }
    }
    render_panel();
    if let Some(f) = by_id("nbFab") { let _ = f.set_attribute("aria-expanded", if open { "true" } else { "false" }); }
}
fn pulse(id: &str, owner: &str) {
    let sel = format!("[data-id='{id}']");
    let _ = owner;
    each(&sel, |e| { let _ = e.class_list().add_1("pulse"); });
    let sel2 = sel.clone();
    timeout(1800, move || each(&sel2, |e| { let _ = e.class_list().remove_1("pulse"); }));
}
fn open_at(id: &str) {
    st(|s| { s.focus = Some(id.to_string()); });
    let on_page = st(|s| s.mine.iter().chain(s.others.iter()).find(|i| i.id == id).map(|i| Some(i.topic.clone()) == page_key()).unwrap_or(true));
    if !on_page { st(|s| s.all = true); }
    set_open(true);
    if let Some(e) = doc().query_selector(&format!("#nb .nbi[data-id='{id}']")).ok().flatten() { e.scroll_into_view(); }
    timeout(1800, || { st(|s| s.focus = None); each("#nb .nbi.pulse", |e| { let _ = e.class_list().remove_1("pulse"); }); });
}
/// Navigate to the topic, open the section, and pulse the mark.
fn goto(it: Item) {
    let route = route_of(&it.topic);
    spawn_local(async move {
        if hash() != route { let _ = win().location().set_hash(&route); }
        let mut opened_all = false;
        for _ in 0..50 {
            JsFuture::from(sleep(100)).await.ok();
            if hash() != route { continue; }
            if route.ends_with("-fx") {
                if !opened_all && by_id("view").map(|v| v.query_selector(".folds").ok().flatten().is_some()).unwrap_or(false) {
                    opened_all = true;
                    let mut changed = false;
                    each("#view details.fold.lazy:not([open])", |d| { if let Some(id) = d.get_attribute("data-fold") { app(|a| a.folds.insert(id, true)); changed = true; } });
                    if changed { crate::render(false); }
                }
            } else {
                let sid = format!("ms-{}", it.sec);
                if let Some(d) = by_id(&sid) {
                    if !d.has_attribute("open") { app(|a| a.folds.insert(sid.clone(), true)); let _ = d.set_attribute("open", ""); }
                }
            }
            apply_all();
            if let Some(m) = doc().query_selector(&format!("#view mark.hl[data-id='{}']", it.id)).ok().flatten() {
                m.scroll_into_view();
                pulse(&it.id, &it.owner);
                break;
            }
        }
    });
}

// ---------- events ----------

fn item_of(el: &Element) -> Option<(String, String)> {
    let b = el.closest(".nbi").ok().flatten()?;
    Some((b.get_attribute("data-id")?, b.get_attribute("data-o").unwrap_or_default()))
}
fn selection_active() -> bool { win().get_selection().ok().flatten().map(|s| !s.is_collapsed()).unwrap_or(false) }

fn on_click(e: Event) {
    let Some(tg) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    if let Ok(Some(mk)) = tg.closest("mark.hl") {
        if selection_active() { return; }
        if tg.closest("summary").ok().flatten().is_some() { e.prevent_default(); }
        if let Some(id) = mk.get_attribute("data-id") { open_at(&id); }
        return;
    }
    if selection_active() && tg.closest("summary").ok().flatten().is_some() && tg.closest(".fxr").ok().flatten().is_some() { e.prevent_default(); }
    let Ok(Some(el)) = tg.closest("[data-nb]") else { return };
    let at = |k: &str| el.get_attribute(k).unwrap_or_default();
    match at("data-nb").as_str() {
        "fab" => { let o = st(|s| s.open); set_open(!o); }
        "close" => set_open(false),
        "scope" => { st(|s| s.all = at("data-s") == "all"); render_panel(); }
        "def" => { st(|s| s.def_shared = at("data-v") == "1"); save_prefs(); render_panel(); }
        "hl" => { let c = at("data-c"); add_highlight(&c); }
        "note" => {
            if let Some(id) = add_highlight("yellow") { st(|s| s.editing = Some(id)); st(|s| s.all = false); set_open(true); }
        }
        "ask" => {
            if let Some(p) = st(|s| s.pending.clone()) {
                hide_toolbar();
                if let Some(sel) = win().get_selection().ok().flatten() { let _ = sel.remove_all_ranges(); }
                crate::guide::ask(&format!("Explain this: \"{}\"", p.quote));
            }
        }
        "recolor" => if let Some((id, _)) = item_of(&el) { find_mut(&id, "", |i| i.color = at("data-c")); apply_all(); persist(&id); render_panel(); },
        "edit" => if let Some((id, _)) = item_of(&el) { st(|s| s.editing = Some(id)); render_panel(); },
        "share" => if let Some((id, _)) = item_of(&el) {
            if st(|s| s.signed) != Some(true) { offline_notice(); toast(tr("Sign in to Claude to share notes.", "登录 Claude 后才能分享笔记。")); return; }
            find_mut(&id, "", |i| i.shared = !i.shared);
            persist(&id);
            render_panel();
        },
        "del" => if let Some((id, _)) = item_of(&el) { delete_item(&id); },
        "go" => if let Some((id, o)) = item_of(&el) {
            if let Some(it) = st(|s| s.mine.iter().chain(s.others.iter()).find(|i| i.id == id && i.owner == o).cloned()) { goto(it); }
        },
        _ => {}
    }
}
fn on_input(e: Event) {
    let Some(ta) = e.target().and_then(|x| x.dyn_into::<HtmlTextAreaElement>().ok()) else { return };
    let Some(id) = ta.get_attribute("data-nb-note") else { return };
    let v = ta.value();
    find_mut(&id, "", |i| i.note = v);
    schedule_save(&id);
}
fn on_change(e: Event) {
    let Some(tg) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    if let Some(id) = tg.get_attribute("data-nb-note") { flush_dirty(); let _ = id; apply_all(); return; }
    if tg.id() == "nbShow" {
        if let Some(i) = tg.dyn_ref::<HtmlInputElement>() { let c = i.checked(); st(|s| s.show_others = c); save_prefs(); apply_all(); }
    }
}
fn on(ev: &str, f: impl FnMut(Event) + 'static) {
    let c = Closure::<dyn FnMut(Event)>::new(f);
    let _ = doc().add_event_listener_with_callback(ev, c.as_ref().unchecked_ref());
    c.forget();
}
fn after_pointer(_: Event) { timeout(20, refresh_toolbar); }

fn make_ui() {
    let d = doc();
    let Some(body) = d.body() else { return };
    if by_id("nbTb").is_none() {
        if let Ok(tb) = d.create_element("div") {
            tb.set_id("nbTb");
            tb.set_class_name("nbtb");
            let _ = tb.set_attribute("role", "toolbar");
            let _ = tb.set_attribute("hidden", "");
            let sw: String = COLORS.iter().map(|(n, h)| format!(r#"<button class="sw8" data-nb="hl" data-c="{n}" style="--c:{h}" title="{}" aria-label="{}"></button>"#, tr("Highlight", "高亮"), n)).collect();
            tb.set_inner_html(&format!(r#"{sw}<button class="nbtn" data-nb="note">{}</button><button class="nbtn" data-nb="ask" hidden>{}</button>"#, tr("Add note", "添加笔记"), tr("Ask the guide", "问学习助手")));
            let _ = body.append_child(&tb);
        }
    }
    if by_id("nbFab").is_none() {
        if let Ok(f) = d.create_element("button") {
            f.set_id("nbFab");
            f.set_class_name("nbfab");
            let _ = f.set_attribute("data-nb", "fab");
            let _ = f.set_attribute("aria-controls", "nb");
            let _ = f.set_attribute("aria-expanded", "false");
            f.set_inner_html(&format!("<span>{}</span><b>0</b>", tr("Notebook", "笔记本")));
            let _ = body.append_child(&f);
        }
    }
    if by_id("nb").is_none() {
        if let Ok(p) = d.create_element("aside") {
            p.set_id("nb");
            p.set_class_name("nb");
            let _ = p.set_attribute("hidden", "");
            let _ = p.set_attribute("aria-label", tr("Notebook", "笔记本"));
            let _ = body.append_child(&p);
        }
    }
}

/// Called after every render (and after a lazily opened section is filled). Safe to repeat.
pub fn init() {
    make_ui();
    if !READY.with(|r| r.replace(true)) {
        on("click", on_click);
        on("input", on_input);
        on("change", on_change);
        on("mouseup", after_pointer);
        on("keyup", after_pointer);
        on("touchend", after_pointer);
        on("mousedown", |e| {
            if let Some(el) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) {
                if el.closest(".nbtb").ok().flatten().is_some() { e.prevent_default(); }
                else if !el.closest(".nb").ok().flatten().is_some() { /* a new selection may start */ }
            }
        });
        on("selectionchange", |_| { if !selection_active() { hide_toolbar(); } });
        on("keydown", |e| {
            if let Some(k) = e.dyn_ref::<web_sys::KeyboardEvent>() { if k.key() == "Escape" { hide_toolbar(); if st(|s| s.open) { set_open(false); } } }
        });
        on("hashchange", |_| { hide_toolbar(); timeout(50, || { if st(|s| s.open) { render_panel(); } }); });
    }
    apply_all();
    update_fab();
}
