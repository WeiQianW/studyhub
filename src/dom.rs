//! Small DOM helpers shared by every view.
use js_sys::{Array, Function, Promise, Reflect};
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Element, Response, Window};

pub fn win() -> Window { web_sys::window().unwrap() }
pub fn doc() -> Document { win().document().unwrap() }
pub fn by_id(id: &str) -> Option<Element> { doc().get_element_by_id(id) }
pub fn set_html(id: &str, h: &str) { if let Some(e) = by_id(id) { e.set_inner_html(h); } }

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    let mut open = false;
    for c in s.chars() {
        match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"),
            crate::BI_MARK => { if open { o.push_str("</span>"); } o.push_str("<span class=bz lang=zh-Hans>"); open = true; }
            _ => o.push(c) }
    }
    if open { o.push_str("</span>"); }
    o
}
pub fn hash() -> String { win().location().hash().unwrap_or_default().trim_start_matches('#').to_string() }

pub fn timeout(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    let c = Closure::once_into_js(f);
    win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms).unwrap_or(0)
}
pub fn sleep(ms: i32) -> Promise {
    Promise::new(&mut |res, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&res, ms); })
}
pub fn get(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &JsValue::from_str(k)).unwrap_or(JsValue::UNDEFINED) }
pub fn call(o: &JsValue, m: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: Function = get(o, m).dyn_into()?;
    let a = Array::new();
    for x in args { a.push(x); }
    Reflect::apply(&f, o, &a)
}
pub async fn acall(o: &JsValue, m: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    JsFuture::from(Promise::resolve(&call(o, m, args)?)).await
}
pub async fn fetch_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let r = JsFuture::from(win().fetch_with_str(url)).await.map_err(|_| "network".to_string())?;
    let r: Response = r.dyn_into().map_err(|_| "response".to_string())?;
    if !r.ok() { return Err(format!("http {}", r.status())); }
    let t = JsFuture::from(r.text().map_err(|_| "body".to_string())?).await.map_err(|_| "body".to_string())?;
    serde_json::from_str(&t.as_string().unwrap_or_default()).map_err(|e| e.to_string())
}
pub fn each(sel: &str, mut f: impl FnMut(Element)) {
    if let Ok(l) = doc().query_selector_all(sel) {
        for i in 0..l.length() { if let Some(n) = l.item(i) { if let Ok(e) = n.dyn_into::<Element>() { f(e); } } }
    }
}
