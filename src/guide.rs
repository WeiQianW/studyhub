//! Study guide: a chat panel that asks Claude, on the viewer's own account, with the
//! current page and their progress as context. Answers are always shown as plain text.
use crate::dom::*;
use crate::{app, cv_prog, math_prog, mech_prog, tr, zh};
use js_sys::{Function, Object, Promise, Reflect, JSON};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Element, HtmlElement, HtmlTextAreaElement};

thread_local! {
    static SAMPLE: RefCell<Option<Function>> = RefCell::new(None);
    static MSGS: RefCell<Vec<(bool, String)>> = RefCell::new(Vec::new());
    static BUSY: Cell<bool> = Cell::new(false);
    static ONTEXT: RefCell<Option<Closure<dyn FnMut(JsValue)>>> = RefCell::new(None);
}

/// Show the guide button only if this viewer can ask Claude from the page.
pub fn init() {
    spawn_local(async {
        let claude = get(&win(), "claude");
        if !get(&claude, "use").is_function() { return; }
        if let Ok(s) = acall(&claude, "use", &["sample".into()]).await {
            if let Ok(f) = s.dyn_into::<Function>() { SAMPLE.with(|x| *x.borrow_mut() = Some(f)); }
        }
    });
    // The button is always there: without Claude the panel still builds a prompt to copy into any AI.
    if let Some(b) = by_id("gbtn") { let _ = b.remove_attribute("hidden"); }
}

fn page_title() -> String {
    doc().query_selector("#view h1").ok().flatten().and_then(|h| h.text_content()).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn page_text() -> String {
    let raw = by_id("view").and_then(|v| v.text_content()).unwrap_or_default();
    raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(7000).collect()
}
fn progress_line() -> String {
    let f = |p: Option<(usize, usize)>| p.map(|(d, n)| format!("{d}/{n}")).unwrap_or_else(|| "unknown".into());
    let last = app(|a| a.last.clone()).map(|l| l.1).unwrap_or_else(|| "nothing yet".into());
    format!("Math topics signed off {}, Mechatronics topics {}, Computer vision lessons {}. Last page studied: {}.", f(math_prog()), f(mech_prog()), f(cv_prog()), last)
}

fn has_ai() -> bool { SAMPLE.with(|s| s.borrow().is_some()) }
fn rules() -> String {
    let lang = if crate::both() { "English first, then the same answer in Simplified Chinese" } else if zh() { "Simplified Chinese" } else { "English" };
    format!("You are the study guide inside a learning hub that teaches maths, mechatronics (electrical, motors, PLC, pneumatics, robotics) and computer vision to a student preparing for a polytechnic engineering diploma. Rules: explain in simple words, step by step, with numbers and units; use the page content below when it is relevant and say so when the answer is not on the page; when the student asks for help with a quiz or exercise, give a hint first and the full solution only if they ask again; end a teaching answer with one short check question; keep answers under 180 words unless asked for more; write plain text only, no Markdown symbols, tables or LaTeX, and write formulas like V = I x R. Answer in {lang}.\n\nStudent progress: {}\n\nPage title: {}\nPage content (may be cut short): {}", progress_line(), page_title(), page_text())
}
/// The question with its rules and page context as one block of text, for pasting into any AI chat.
fn copy_text(q: &str) -> String {
    let q = if q.trim().is_empty() { "Explain the main idea of this page in simple words, step by step." } else { q.trim() };
    format!("{}\n\nMy question: {q}", rules())
}
fn copy_prompt() {
    let q = by_id("gin").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()).map(|i| i.value()).unwrap_or_default();
    let text = copy_text(&q);
    let clip = get(&get(&win(), "navigator"), "clipboard");
    let done = |ok: bool, text: String| {
        if ok {
            set_html("gnote", tr("Copied. Paste it into any AI chat.", "已复制。粘贴到任意 AI 对话即可。"));
        } else {
            set_html("gnote", &format!(r#"{}<textarea class="g-raw" readonly rows="5">{}</textarea>"#, tr("Couldn't copy. Select the text below and copy it yourself.", "无法复制。请选中下面的文字自行复制。"), esc(&text)));
        }
    };
    // The write must start inside the click; the result arrives a moment later.
    match call(&clip, "writeText", &[text.clone().into()]) {
        Ok(p) => spawn_local(async move { let ok = JsFuture::from(Promise::resolve(&p)).await.is_ok(); done(ok, text); }),
        Err(_) => done(false, text),
    }
}

fn log_html() -> String {
    let msgs = MSGS.with(|m| m.borrow().clone());
    if msgs.is_empty() && !has_ai() {
        return format!(r#"<p class="g-hello">{}</p>"#, tr("The built-in guide needs a Claude account. Without one, type your question and press Copy: you get the question together with this page's content, ready to paste into any AI chat.", "内置助手需要 Claude 账户。没有账户时，输入问题后点“复制”：问题会连同本页内容一起复制，可粘贴到任意 AI 对话中。"));
    }
    if msgs.is_empty() {
        return format!(r#"<p class="g-hello">{}</p>"#, tr("Ask about the page you're on, get a worked example, or be quizzed. The guide can see this page and your progress.", "可以就当前页面提问、要一道例题，或让它考考你。助手能看到当前页面和你的进度。"));
    }
    let last = msgs.len() - 1;
    msgs.iter().enumerate().map(|(i, (user, text))| {
        let cur = !user && i == last;
        format!(r#"<div class="gm {}"{}>{}</div>"#, if *user { "me" } else { "ai" }, if cur { r#" id="gcur""# } else { "" },
            if text.is_empty() && cur { format!(r#"<span class="g-dots"><i></i><i></i><i></i></span>"#) } else { esc(text) })
    }).collect()
}
fn sugg_html() -> String {
    let s = [(tr("Explain this page simply", "用简单的话讲讲这一页"), "Explain the main idea of this page in simple words, step by step."),
        (tr("Quiz me on this page", "就这一页考考我"), "Ask me one question about this page, wait for my answer, then tell me if I am right and why."),
        (tr("Give me a worked example", "给我一道例题"), "Give me one fresh worked example with numbers for the main formula or idea on this page."),
        (tr("What should I study next?", "接下来该学什么？"), "Based on my progress, what should I study next and why? Keep it to three steps.")];
    s.iter().map(|(label, q)| format!(r#"<button class="chip" data-act="gsug" data-q="{}">{label}</button>"#, esc(q))).collect()
}
fn paint() {
    set_html("glog", &log_html());
    if let Some(l) = by_id("glog") { l.set_scroll_top(l.scroll_height()); }
}
fn open_panel() {
    let Some(p) = by_id("gpanel") else { return };
    p.set_inner_html(&format!(r##"<header><div><span class="lbl b">{} · Claude</span><b>{}</b></div><span class="row"><button class="ibtn" data-act="gclear" title="{}" aria-label="{}">⟲</button><button class="ibtn" data-act="guide" aria-label="{}">✕</button></span></header>
<div id="glog" aria-live="polite"></div><div class="g-sug">{}</div>
<div class="g-in"><textarea id="gin" rows="2" placeholder="{}" aria-label="{}"></textarea><span class="g-btns">{}<button class="btn ghost" data-act="gcopy" title="{}">{}</button></span></div>
<p class="g-foot" id="gnote" aria-live="polite">{}</p>"##,
        tr("AI", "AI"), tr("Study guide", "学习助手"), tr("Start over", "重新开始"), tr("Start over", "重新开始"), tr("Close", "关闭"), sugg_html(),
        tr("Ask about this page", "就当前页面提问"), tr("Your question", "你的问题"),
        if has_ai() { format!(r#"<button class="btn" data-act="gsend">{}</button>"#, tr("Send", "发送")) } else { String::new() },
        tr("Copy the question with this page's content, to paste into any AI", "复制问题和本页内容，可粘贴到任意 AI"), tr("Copy", "复制"),
        if has_ai() { tr("Answers come from Claude on your own account and can be wrong. Check them against the notes.", "回答由 Claude 通过你自己的账户生成，可能有误，请对照笔记核对。") }
        else { tr("Any AI can be wrong. Check its answer against the notes.", "任何 AI 都可能出错，请对照笔记核对。") }));
    let _ = p.remove_attribute("hidden");
    paint();
    if let Some(i) = by_id("gin").and_then(|e| e.dyn_into::<HtmlElement>().ok()) { let _ = i.focus(); }
}

fn build_input(question: &str) -> JsValue {
    let preamble = rules();
    let mut arr = vec![serde_json::json!({"role": "user", "content": preamble}), serde_json::json!({"role": "assistant", "content": "Understood. I will follow these rules and use the page and progress as context."})];
    let hist = MSGS.with(|m| m.borrow().clone());
    let keep = hist.len().saturating_sub(1).saturating_sub(10);
    for (user, text) in hist.iter().take(hist.len().saturating_sub(2)).skip(keep.saturating_sub(1)) {
        if !text.is_empty() { arr.push(serde_json::json!({"role": if *user { "user" } else { "assistant" }, "content": text})); }
    }
    arr.push(serde_json::json!({"role": "user", "content": question}));
    // The list must alternate and end on the user: drop any accidental doubled role.
    let mut clean: Vec<serde_json::Value> = Vec::new();
    for m in arr { if clean.last().map(|l| l["role"] == m["role"]).unwrap_or(false) { clean.pop(); } clean.push(m); }
    JSON::parse(&serde_json::Value::Array(clean).to_string()).unwrap_or(JsValue::NULL)
}

fn send(q: String) {
    let q = q.trim().to_string();
    if q.is_empty() || BUSY.with(|b| b.get()) { return; }
    let Some(f) = SAMPLE.with(|s| s.borrow().clone()) else { return };
    BUSY.with(|b| b.set(true));
    MSGS.with(|m| { let mut m = m.borrow_mut(); m.push((true, q.clone())); m.push((false, String::new())); });
    if let Some(i) = by_id("gin").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) { i.set_value(""); }
    paint();
    spawn_local(async move {
        let input = build_input(&q);
        let opts = Object::new();
        let on = Closure::<dyn FnMut(JsValue)>::new(|v: JsValue| {
            if let Some(txt) = get(&v, "text").as_string() {
                if let Some(e) = by_id("gcur") { e.set_text_content(Some(&txt)); }
                if let Some(l) = by_id("glog") { l.set_scroll_top(l.scroll_height()); }
            }
        });
        let _ = Reflect::set(&opts, &"onText".into(), on.as_ref());
        let _ = Reflect::set(&opts, &"cache".into(), &false.into());
        ONTEXT.with(|c| *c.borrow_mut() = Some(on));
        let res = match f.call2(&JsValue::NULL, &input, &opts) { Ok(p) => JsFuture::from(Promise::resolve(&p)).await, Err(e) => Err(e) };
        let text = match res {
            Ok(r) => get(&r, "text").as_string().unwrap_or_default(),
            Err(e) => {
                let partial = get(&e, "text").as_string().unwrap_or_default();
                let why = match get(&e, "code").as_string().as_deref() {
                    Some("not_granted") => tr("The guide needs your permission to ask Claude. Nothing was sent.", "学习助手需要你的许可才能向 Claude 提问。没有发送任何内容。"),
                    Some("rate_limited") => tr("Too many questions for now. Wait a minute and ask again.", "提问太频繁了，请等一分钟再试。"),
                    _ => tr("The guide couldn't answer that. Try again in a moment.", "学习助手没能回答，请稍后再试。"),
                };
                if partial.is_empty() { why.to_string() } else { format!("{partial}\n\n{why}") }
            }
        };
        MSGS.with(|m| if let Some(l) = m.borrow_mut().last_mut() { l.1 = if text.is_empty() { tr("No answer came back.", "没有收到回答。").to_string() } else { text }; });
        BUSY.with(|b| b.set(false));
        paint();
    });
}

/// Enter in the question box sends; Shift+Enter makes a new line.
pub fn submit() {
    if !has_ai() { copy_prompt(); return; }
    if let Some(i) = by_id("gin").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) { send(i.value()); }
}

pub fn click(act: &str, el: &Element) -> bool {
    match act {
        "guide" => match by_id("gpanel") { Some(p) if !p.has_attribute("hidden") => { let _ = p.set_attribute("hidden", ""); } _ => open_panel() },
        "gsend" => submit(),
        "gsug" => {
            let q = el.get_attribute("data-q").unwrap_or_default();
            if has_ai() { send(q); } else if let Some(i) = by_id("gin").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) { i.set_value(&q); }
        }
        "gcopy" => copy_prompt(),
        "gclear" => { if !BUSY.with(|b| b.get()) { MSGS.with(|m| m.borrow_mut().clear()); paint(); } }
        _ => return false,
    }
    true
}

/// Open the guide and ask it something (used by the notebook's "Ask the guide" button).
pub fn ask(q: &str) {
    if SAMPLE.with(|s| s.borrow().is_none()) { return; }
    if by_id("gpanel").map(|p| p.has_attribute("hidden")).unwrap_or(true) { open_panel(); }
    send(q.to_string());
}
