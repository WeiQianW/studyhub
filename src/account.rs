//! Sign-in for copies of the hub hosted outside Claude (Vercel). The site's own
//! functions under /api handle GitHub and Google sign-in and keep each learner's
//! documents; this module talks to them and draws the account button.
use crate::dom::*;
use crate::tr;
use js_sys::JSON;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[derive(Default, Clone)]
struct User { name: String, avatar: String, provider: String }

#[derive(Default)]
struct St { ready: bool, providers: Vec<String>, user: Option<User>, open: bool }

thread_local! { static S: RefCell<St> = RefCell::new(St::default()); }

fn init_obj(method: &str, body: Option<&str>) -> JsValue {
    let mut o = serde_json::json!({"method": method, "credentials": "same-origin", "headers": {"Accept": "application/json"}});
    if let Some(b) = body { o["body"] = b.into(); o["headers"]["Content-Type"] = "application/json".into(); }
    JSON::parse(&o.to_string()).unwrap_or(JsValue::NULL)
}
async fn req(method: &str, url: &str, body: Option<&str>) -> Option<(u16, String)> {
    let w: JsValue = win().into();
    let r = acall(&w, "fetch", &[url.into(), init_obj(method, body)]).await.ok()?;
    let status = get(&r, "status").as_f64().unwrap_or(0.0) as u16;
    let text = acall(&r, "text", &[]).await.ok()?.as_string().unwrap_or_default();
    Some((status, text))
}

/// Ask the site who is signed in. False when this host has no sign-in service.
pub async fn probe() -> bool {
    let proto = win().location().protocol().unwrap_or_default();
    if proto != "https:" && proto != "http:" { return false; }
    let Some((200, txt)) = req("GET", "/api/me", None).await else { return false };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return false };
    let providers: Vec<String> = v["providers"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let user = v["user"].as_object().map(|u| User {
        name: u.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        avatar: u.get("avatar").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        provider: u.get("provider").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    });
    S.with(|s| { let mut s = s.borrow_mut(); s.ready = true; s.providers = providers; s.user = user; });
    render();
    true
}
pub fn signed_in() -> bool { S.with(|s| s.borrow().user.is_some()) }

/// Every saved document of the signed-in learner, as (id, JSON text).
pub async fn load() -> Option<Vec<(String, String)>> {
    let (200, txt) = req("GET", "/api/data", None).await? else { return None };
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    Some(v["docs"].as_object()?.iter().filter_map(|(k, d)| d.as_str().map(|d| (k.clone(), d.to_string()))).collect())
}
pub async fn put(id: &str, json: &str) -> bool {
    matches!(req("PUT", &format!("/api/data?id={id}"), Some(json)).await, Some((200, _)))
}
#[allow(dead_code)]
pub async fn del(id: &str) -> bool {
    matches!(req("DELETE", &format!("/api/data?id={id}"), None).await, Some((200, _)))
}

fn provider_name(p: &str) -> &'static str { match p { "github" => "GitHub", "google" => "Google", _ => "" } }
fn icon(p: &str) -> &'static str {
    match p {
        "github" => r#"<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path fill="currentColor" d="M8 0a8 8 0 0 0-2.53 15.59c.4.07.55-.17.55-.38v-1.33c-2.23.48-2.7-1.07-2.7-1.07-.36-.93-.89-1.17-.89-1.17-.73-.5.05-.49.05-.49.8.06 1.23.83 1.23.83.72 1.22 1.87.87 2.33.66.07-.52.28-.87.5-1.07-1.78-.2-3.65-.89-3.65-3.96 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 4 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.28.82 2.15 0 3.08-1.87 3.76-3.66 3.96.29.25.54.74.54 1.49v2.2c0 .21.15.46.55.38A8 8 0 0 0 8 0Z"/></svg>"#,
        "google" => r##"<svg viewBox="0 0 48 48" width="16" height="16" aria-hidden="true"><path fill="#EA4335" d="M24 9.5c3.5 0 6.6 1.2 9.1 3.6l6.8-6.8C35.8 2.4 30.3 0 24 0 14.6 0 6.6 5.4 2.7 13.3l7.9 6.1C12.5 13.6 17.8 9.5 24 9.5z"/><path fill="#4285F4" d="M46.1 24.5c0-1.6-.1-3.1-.4-4.5H24v9h12.4c-.5 2.9-2.2 5.3-4.6 6.9l7.4 5.8c4.3-4 6.9-9.9 6.9-17.2z"/><path fill="#FBBC05" d="M10.6 28.6A14.5 14.5 0 0 1 9.5 24c0-1.6.3-3.2.8-4.6l-7.9-6.1A24 24 0 0 0 0 24c0 3.9.9 7.5 2.7 10.7l7.9-6.1z"/><path fill="#34A853" d="M24 48c6.5 0 11.9-2.1 15.9-5.8l-7.4-5.8c-2.1 1.4-4.8 2.3-8.5 2.3-6.2 0-11.5-4.1-13.4-9.9l-7.9 6.1C6.6 42.6 14.6 48 24 48z"/></svg>"##,
        _ => "",
    }
}

/// Draw the account button (and its menu) in the top bar.
pub fn render() {
    let (ready, providers, user, open) = S.with(|s| { let s = s.borrow(); (s.ready, s.providers.clone(), s.user.clone(), s.open) });
    if !ready || (providers.is_empty() && user.is_none()) { set_html("acct", ""); return; }
    let next = format!("/%23{}", hash());
    let btn = match &user {
        Some(u) => {
            let face = if u.avatar.starts_with("https://") { format!(r#"<img src="{}" alt="" width="22" height="22" referrerpolicy="no-referrer">"#, esc(&u.avatar)) }
                else { format!("<b>{}</b>", esc(&u.name.chars().next().unwrap_or('?').to_uppercase().to_string())) };
            format!(r#"<button class="acct-b on" data-act="acct" aria-expanded="{open}" title="{}">{face}</button>"#, esc(&u.name))
        }
        None => format!(r#"<button class="acct-b" data-act="acct" aria-expanded="{open}">{}</button>"#, tr("Sign in", "登录")),
    };
    let menu = if !open { String::new() } else {
        let body = match &user {
            Some(u) => format!(r#"<p class="acct-who">{}<br><small>{} {}</small></p><p class="acct-note">{}</p><button class="acct-row" data-act="acct-out">{}</button>"#,
                esc(&u.name), tr("Signed in with", "登录方式："), provider_name(&u.provider),
                tr("Your progress, notes and settings save to this account on any device.", "你的进度、笔记和设置会保存到此账户，在任何设备上都能继续。"), tr("Sign out", "退出登录")),
            None => format!(r#"<p class="acct-note">{}</p>{}"#,
                tr("Sign in to keep your progress, notes and settings on every device. Without signing in they stay in this browser.", "登录后，你的进度、笔记和设置可在所有设备上使用。不登录时只保存在此浏览器。"),
                providers.iter().map(|p| format!(r#"<a class="acct-row" href="/api/auth/{p}?next={next}">{}{} {}</a>"#, icon(p), tr("Continue with", "使用"), provider_name(p))).collect::<String>()),
        };
        format!(r#"<div class="acct-pop" role="dialog" aria-label="{}">{body}</div>"#, tr("Account", "账户"))
    };
    set_html("acct", &format!("{btn}{menu}"));
}

/// Clicks on the account button and menu. Returns true when handled.
pub fn click(act: &str) -> bool {
    match act {
        "acct" => { S.with(|s| { let mut s = s.borrow_mut(); s.open = !s.open; }); render(); true }
        "acct-out" => {
            wasm_bindgen_futures::spawn_local(async {
                let _ = req("POST", "/api/me?logout=1", Some("{}")).await;
                let _ = win().location().reload();
            });
            true
        }
        _ => false,
    }
}
/// Close the menu when the learner clicks elsewhere.
pub fn close() { if S.with(|s| std::mem::replace(&mut s.borrow_mut().open, false)) { render(); } }
