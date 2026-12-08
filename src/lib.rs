//! Learning Hub: one Rust/WebAssembly app for the Math, Mechatronics and
//! Computer Vision tracks. No framework: views are HTML strings, events are
//! delegated from the document, and content is fetched per track on demand.
mod account;
mod cv;
mod calc;
mod data;
mod demos;
mod dom;
mod extras;
mod fx;
mod guide;
mod home;
mod lab;
mod math;
mod mech;
mod notebook;
mod store;

use data::*;
use dom::*;
use js_sys::{Array, Object, Reflect};
use serde::de::DeserializeOwned;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlDialogElement, HtmlInputElement, HtmlTextAreaElement, IntersectionObserver, IntersectionObserverEntry, KeyboardEvent};

#[derive(Clone, Copy, PartialEq)]
pub enum Sync { Load, Cloud, Local, Saving, Off, Failed }

pub struct App {
    pub zh: bool,
    pub theme: String,
    pub done: HashSet<String>,
    pub both: bool,
    pub notes: HashMap<String, String>,
    pub last: Option<(String, String)>,
    pub sync: Sync,
    pub man: Option<Rc<Manifest>>,
    pub cv: Option<Rc<Cv>>,
    pub mi: Option<Rc<MathIndex>>,
    pub ms: HashMap<String, Rc<MathStage>>,
    pub loading: HashSet<String>,
    pub err: Option<String>,
    pub cache: HashMap<String, Rc<dyn Any>>,
    pub folds: HashMap<String, bool>,
    pub mc: mech::CardRun,
    pub mq: Option<mech::QuizRun>,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App { zh: false, both: false, theme: "dark".into(), done: HashSet::new(), notes: HashMap::new(), last: None,
        sync: Sync::Load, man: None, cv: None, mi: None, ms: HashMap::new(), loading: HashSet::new(), err: None, cache: HashMap::new(), folds: HashMap::new(), mc: mech::CardRun::default(), mq: None });
    static ZH: Cell<bool> = Cell::new(false);
    static BOTH: Cell<bool> = Cell::new(false);
    static INTERN: RefCell<HashMap<u64, &'static str>> = RefCell::new(HashMap::new());
    static OBS: RefCell<Option<IntersectionObserver>> = RefCell::new(None);
    static KATEX: Cell<bool> = Cell::new(false);
}

pub fn app<R>(f: impl FnOnce(&mut App) -> R) -> R { APP.with(|a| f(&mut a.borrow_mut())) }
pub fn zh() -> bool { ZH.with(|z| z.get()) }
pub fn both() -> bool { BOTH.with(|z| z.get()) }
/// Marks where the Chinese half starts in a both-languages string; `esc` turns it into a styled span.
pub const BI_MARK: char = '\u{E000}';
fn has_both(b: &Bi) -> bool { both() && !b.1.is_empty() && b.1 != b.0 }
/// One language only (English when both are shown): for titles saved to the account and plain-text uses.
pub fn t1(b: &Bi) -> &str { if zh() && !b.1.is_empty() { &b.1 } else { &b.0 } }
/// Content text. In both-languages mode it carries English, the marker, then Chinese; pass it through `esc`.
pub fn t(b: &Bi) -> &str {
    if !has_both(b) { return t1(b); }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.0.hash(&mut h); b.1.hash(&mut h);
    let k = h.finish();
    INTERN.with(|m| *m.borrow_mut().entry(k).or_insert_with(|| Box::leak(format!("{}{BI_MARK}{}", b.0, b.1).into_boxed_str())))
}
/// Content that is already HTML: applies `f` to each language and stacks them in both-languages mode.
pub fn tb(b: &Bi, f: impl Fn(&str) -> String) -> String {
    if has_both(b) { format!(r#"{}<span class="bz" lang="zh-Hans">{}</span>"#, f(&b.0), f(&b.1)) } else { f(t1(b)) }
}
/// Interface label in one language only (English when both are shown), for tight spots such as the header.
pub fn tr1(en: &'static str, zh_: &'static str) -> &'static str { if zh() { zh_ } else { en } }
/// Runs `f` with both-languages mode switched off, then restores it.
fn single<R>(f: impl FnOnce() -> R) -> R { let was = both(); BOTH.with(|z| z.set(false)); let r = f(); BOTH.with(|z| z.set(was)); r }
pub fn tr(en: &'static str, zh_: &'static str) -> &'static str {
    if zh() { return zh_; }
    if !both() || en.is_empty() || zh_.is_empty() || en == zh_ { return en; }
    // Interface labels in both-languages mode: plain "English · 中文", safe in text and in attributes.
    let k = (en.as_ptr() as u64).rotate_left(32) ^ (zh_.as_ptr() as u64) ^ ((en.len() as u64) << 48);
    INTERN.with(|m| *m.borrow_mut().entry(k).or_insert_with(|| Box::leak(format!("{en} · {zh_}").into_boxed_str())))
}
pub fn is_done(k: &str) -> bool { app(|a| a.done.contains(k)) }

// ---------- content loading ----------

thread_local! {
    /// Set while warming the cache ahead of a click: those loads don't redraw the page.
    static QUIET: Cell<bool> = Cell::new(false);
    /// Files a page asked for while a quiet load of them was already running.
    static WAITING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}
fn load_once(key: &str, fut: impl Future<Output = Result<(), String>> + 'static) {
    let quiet = QUIET.with(|q| q.get());
    if !app(|a| a.loading.insert(key.to_string())) {
        if !quiet { WAITING.with(|w| w.borrow_mut().insert(key.to_string())); }
        return;
    }
    let k = key.to_string();
    spawn_local(async move {
        let res = fut.await;
        let waited = WAITING.with(|w| w.borrow_mut().remove(&k));
        if let Err(e) = res { if quiet && !waited { app(|a| a.loading.remove(&k)); return; } app(|a| a.err = Some(e)); }
        if !quiet || waited { render_with(true, false); }
    });
}
fn quietly(f: impl FnOnce()) { QUIET.with(|q| q.set(true)); f(); QUIET.with(|q| q.set(false)); }

/// Start loading what a page needs before the learner opens it, so the click shows it at once.
pub fn warm(route: &str) {
    quietly(|| {
        let r = route;
        if r == "math" || r == "math-progress" { need_mi(); }
        else if r == "math-fx" {
            if let Some(ix) = need::<SheetIndex>("content/math/sheet-index.json") {
                if let Some(s) = ix.stages.first() { need::<Sheet>(&format!("content/math/sheet-{}.json", s.id)); }
            }
        }
        else if r == "math-sym" { need::<SymBook>("content/math/symbols.json"); }
        else if let Some(id) = r.strip_prefix("math-") { need_mi(); need_ms(id); }
        else if r == "mech-fx" { need::<Vec<FxGroup>>("content/mech/fx.json"); }
        else if r == "mech-calc" { need::<MechIndex>(mech::IDX); need::<Vec<calc::Def>>(calc::URL); }
        else if r == "mech-lab" { need::<lab::LabData>(lab::DATA); }
        else if r == "mech-lib" { need::<MechIndex>(mech::IDX); need::<extras::Lib>(extras::LIB); }
        else if let Some(id) = r.strip_prefix("mech-t-") { need::<MechIndex>(mech::IDX); need::<MTopic>(&format!("content/mech/t-{id}.json")); }
        else if let Some(m) = r.strip_prefix("mech-cards-") { need::<Vec<Card>>(&format!("content/mech/cards-{m}.json")); }
        else if let Some(m) = r.strip_prefix("mech-quiz-") { need::<Vec<MQ>>(&format!("content/mech/quiz-{m}.json")); }
        else if r.starts_with("mech") { need::<MechIndex>(mech::IDX); }
        else if r.starts_with("cv") { need_cv(); }
    });
    load_tex();
}
/// Load the maths typesetter in the background (once).
pub fn load_tex() { if get(&win(), "katex").is_undefined() { run_tex(); } }
/// Fetch a JSON file once and keep it; returns None (and re-renders when ready) while it loads.
pub fn need<T: DeserializeOwned + 'static>(url: &str) -> Option<Rc<T>> {
    if let Some(x) = app(|a| a.cache.get(url).cloned()) { return x.downcast::<T>().ok(); }
    let u = url.to_string();
    load_once(url, async move { let d: T = fetch_json(&u).await?; app(|a| a.cache.insert(u, Rc::new(d) as Rc<dyn Any>)); Ok(()) });
    None
}
pub fn need_man() -> Option<Rc<Manifest>> {
    let c = app(|a| a.man.clone());
    if c.is_none() { load_once("man", async { let d: Manifest = fetch_json("content/manifest.json").await?; app(|a| a.man = Some(Rc::new(d))); Ok(()) }); }
    c
}
pub fn need_cv() -> Option<Rc<Cv>> {
    let c = app(|a| a.cv.clone());
    if c.is_none() { load_once("cv", async { let d: Cv = fetch_json("content/cv.json").await?; app(|a| a.cv = Some(Rc::new(d))); Ok(()) }); }
    c
}
pub fn need_mi() -> Option<Rc<MathIndex>> {
    let c = app(|a| a.mi.clone());
    if c.is_none() { load_once("mi", async { let d: MathIndex = fetch_json("content/math/index.json").await?; app(|a| a.mi = Some(Rc::new(d))); Ok(()) }); }
    c
}
pub fn need_ms(id: &str) -> Option<Rc<MathStage>> {
    let c = app(|a| a.ms.get(id).cloned());
    if c.is_none() {
        let id = id.to_string();
        load_once(&format!("ms-{id}"), async move {
            let d: MathStage = fetch_json(&format!("content/math/stage-{id}.json")).await?;
            app(|a| a.ms.insert(id, Rc::new(d)));
            Ok(())
        });
    }
    c
}

// ---------- progress ----------

pub fn cv_prog() -> Option<(usize, usize)> {
    let m = need_man()?;
    Some((m.cv.iter().filter(|i| is_done(&format!("cv/{i}"))).count(), m.cv.len()))
}
pub fn math_prog() -> Option<(usize, usize)> {
    let m = need_man()?;
    Some((m.math.iter().filter(|i| is_done(&format!("math/{i}"))).count(), m.math.len()))
}
pub fn mech_prog() -> Option<(usize, usize)> {
    let m = need_man()?;
    Some((m.mech.iter().filter(|i| is_done(&format!("mech/{i}"))).count(), m.mech.len()))
}
pub fn pct(d: usize, n: usize) -> usize { if n == 0 { 0 } else { d * 100 / n } }

// ---------- shared pieces ----------

pub fn is_open(id: &str, def: bool) -> bool { app(|a| a.folds.get(id).copied().unwrap_or(def)) }
/// A collapsible chapter. Open state is remembered, so it survives re-renders.
/// The body is only built while the chapter is open; opening one fills just that chapter.
pub fn fold(id: &str, def: bool, cls: &str, no: &str, title: &str, meta: &str, body: impl FnOnce() -> String) -> String {
    let open = is_open(id, def);
    format!(r#"<details class="fold lazy {cls}" id="{id}" data-fold="{id}" data-def="{}"{}><summary><span class="f-no">{no}</span><span class="f-t">{title}</span><span class="f-m">{meta}</span><span class="f-x" aria-hidden="true"></span></summary><div class="fold-b">{}</div></details>"#,
        def as u8, if open { " open" } else { "" }, if open { body() } else { String::new() })
}
pub fn fold_tools() -> String {
    format!(r#"<div class="row fold-tools"><button class="chip" data-act="fold-all" data-v="1">{}</button><button class="chip" data-act="fold-all" data-v="0">{}</button></div>"#, tr("Expand all", "全部展开"), tr("Collapse all", "全部收起"))
}

pub fn ring(p: usize) -> String {
    let c = 2.0 * std::f64::consts::PI * 26.0;
    format!(r#"<svg class="ring" viewBox="0 0 64 64" aria-hidden="true"><circle class="r0" cx="32" cy="32" r="26"/><circle class="r1" cx="32" cy="32" r="26" stroke-dasharray="{c:.1}" style="--off:{:.1}" transform="rotate(-90 32 32)"/><text x="32" y="37" text-anchor="middle">{p}%</text></svg>"#, c * (1.0 - p as f64 / 100.0))
}
pub fn skeleton() -> String {
    if let Some(e) = app(|a| a.err.clone()) {
        return format!(r#"<section class="panel pad"><span class="lbl">{}</span><h2>{}</h2><p class="muted">{}</p></section>"#,
            tr("Fault", "故障"), tr("This page couldn't load", "页面无法加载"), esc(&e));
    }
    r#"<div class="skel" aria-busy="true"><i></i><i></i><i></i><i></i></div>"#.to_string()
}
pub fn tex(src: &str, display: bool) -> String {
    format!(r#"<span class="tex" data-tex="{}"{}></span>"#, esc(src), if display { " data-d" } else { "" })
}
pub fn note_box(key: &str, label: &str) -> String {
    let v = app(|a| a.notes.get(&key.replace('/', "_")).cloned().unwrap_or_default());
    format!(r#"<label class="note"><span class="lbl">{}</span><textarea data-note="{}" placeholder="{}">{}</textarea></label>"#,
        label, esc(key), tr("What did you learn, what broke, what will you try next?", "学到了什么？哪里出错了？下一步想试什么？"), esc(&v))
}

// ---------- routing and rendering ----------

fn view(route: &str) -> String {
    match route {
        "cv" => cv::overview(),
        "cv-res" => cv::resources(),
        "cv-notes" => cv::notes(),
        "math" => math::overview(),
        "mech" => mech::overview(),
        "mech-fx" => mech::fx(),
        "math-fx" => math::sheet(),
        "math-sym" => math::symbols(),
        "math-progress" => extras::progress(),
        "mech-lib" => extras::library(),
        "mech-calc" => calc::view(),
        "mech-lab" => lab::view(),
        r if r.starts_with("mech-m-") => mech::module(&r[7..]),
        r if r.starts_with("mech-t-") => mech::topic(&r[7..]),
        r if r.starts_with("mech-cards") => mech::cards(r[10..].trim_start_matches('-')),
        r if r.starts_with("mech-quiz") => mech::quiz(r[9..].trim_start_matches('-')),
        r if r.starts_with("cv-s") => cv::stage(r[4..].parse().unwrap_or(0)),
        r if r.starts_with("math-") => math::stage(&r[5..]),
        _ => home::view(),
    }
}

pub fn render(animate: bool) { render_with(animate, animate); }

/// `reveal` replays the entrance animations; `nav` also scrolls to the top and cross-fades the page.
fn render_with(reveal: bool, nav: bool) {
    ZH.with(|z| z.set(app(|a| a.zh)));
    BOTH.with(|z| z.set(app(|a| a.both)));
    let route = hash();
    let html = view(&route);
    render_chrome(&route);
    let Some(v) = by_id("view") else { return };
    v.set_class_name(if reveal { "view" } else { "view still" });
    let apply = move || {
        set_html("view", &html);
        if nav { win().scroll_to_with_x_and_y(0.0, 0.0); }
        after_render();
    };
    let d: JsValue = doc().into();
    let f = get(&d, "startViewTransition");
    if nav && f.is_function() {
        let cb = Closure::once_into_js(apply);
        let _ = Reflect::apply(f.unchecked_ref::<js_sys::Function>(), &d, &Array::of1(&cb));
    } else {
        apply();
    }
}

fn after_render() {
    OBS.with(|o| if let Some(o) = o.borrow().as_ref() { each(".rv:not(.in)", |e| o.observe(&e)); });
    let mut any = false;
    each("[data-tex]:not([data-ok])", |_| any = true);
    if any { run_tex(); }
    demos::init();
    notebook::init();
    lab::init();
}

fn run_tex() {
    let k = get(&win(), "katex");
    if k.is_undefined() {
        if KATEX.with(|c| c.replace(true)) { return; }
        let d = doc();
        let Some(head) = d.query_selector("head").ok().flatten() else { return };
        if let Ok(l) = d.create_element("link") { let _ = l.set_attribute("rel", "stylesheet"); let _ = l.set_attribute("href", "katex/katex.min.css"); let _ = head.append_child(&l); }
        if let Ok(s) = d.create_element("script") {
            let _ = s.set_attribute("src", "katex/katex.min.js");
            let cb = Closure::once_into_js(run_tex);
            let _ = s.add_event_listener_with_callback("load", cb.unchecked_ref());
            let _ = head.append_child(&s);
        }
        return;
    }
    each("[data-tex]:not([data-ok])", |e| {
        let src = e.get_attribute("data-tex").unwrap_or_default();
        let o = Object::new();
        let _ = Reflect::set(&o, &"throwOnError".into(), &false.into());
        let _ = Reflect::set(&o, &"displayMode".into(), &e.has_attribute("data-d").into());
        let _ = call(&k, "render", &[src.into(), e.clone().into(), o.into()]);
        let _ = e.set_attribute("data-ok", "1");
    });
}

pub fn apply_theme() {
    let th = app(|a| a.theme.clone());
    if let Some(r) = doc().document_element() { let _ = r.set_attribute("data-theme", &th); }
}

fn nav_link(route: &str, cur: &str, label: &str, no: &str) -> String {
    let on = cur == route || (route != "home" && cur.starts_with(route)) || (route == "home" && cur.is_empty());
    format!(r##"<a href="#{route}"{}><span class="n">{no}</span>{label}</a>"##, if on { r#" aria-current="page""# } else { "" })
}

fn render_chrome(route: &str) { let bo = app(|a| a.both); single(|| render_chrome_in(route, bo)) }
fn render_chrome_in(route: &str, bo: bool) {
    let (d, n) = [cv_prog(), math_prog(), mech_prog()].iter().flatten().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let zh_on = zh();
    let dark = app(|a| a.theme != "light");
    let h = format!(r##"
<div class="tb-brand"><span class="lbl">DOC LH-01 · REV A</span><a href="#home">{title}</a></div>
<nav class="tb-nav" aria-label="{tracks}">{n0}{n1}{n2}{n3}</nav>
<div class="tb-cell tb-prog"><span class="lbl">{signed}</span><b>{d} / {total}</b><span class="meter"><i style="transform:scaleX({frac:.3})"></i></span></div>
<div class="tb-cell tb-tools">
  <button class="ibtn" data-act="search" aria-label="{search}" title="{search} ( / )"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><circle cx="11" cy="11" r="7" fill="none" stroke="currentColor" stroke-width="2"/><path d="m16.5 16.5 5 5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg></button>
  <span class="seg" role="group" aria-label="Language"><button data-act="lang" data-v="en" aria-pressed="{en}">EN</button><button data-act="lang" data-v="zh" aria-pressed="{zhp}">中文</button><button data-act="lang" data-v="both" aria-pressed="{bo}" title="English + 中文">EN+中</button></span>
  <button class="ibtn" data-act="theme" aria-label="{theme}" title="{theme}">{ticon}</button>
  <span id="acct" class="acct"></span>
</div>
<div class="tb-cell tb-sync"><span class="lbl">{storage}</span><span id="sync"></span></div>"##,
        title = tr("Learning hub", "学习中心"), tracks = tr("Tracks", "学习路线"),
        n0 = nav_link("home", route, tr("Home", "首页"), "00"), n1 = nav_link("math", route, tr("Math", "数学"), "01"),
        n2 = nav_link("mech", route, tr("Mechatronics", "机电一体化"), "02"), n3 = nav_link("cv", route, tr("Computer vision", "计算机视觉"), "03"),
        signed = tr("Signed off", "已完成"), total = if n == 0 { "··".to_string() } else { n.to_string() },
        frac = if n == 0 { 0.0 } else { d as f64 / n as f64 }, search = tr("Search", "搜索"), en = !zh_on && !bo, zhp = zh_on, bo = bo,
        theme = tr("Switch light or dark", "切换浅色或深色"), ticon = if dark { "☀" } else { "☾" }, storage = tr("Storage", "存储"));
    set_html("tb", &h);
    account::render();
    render_sync();
    if let Some(r) = doc().document_element() { let _ = r.set_attribute("lang", if zh_on { "zh-Hans" } else { "en" }); }
}

pub fn render_sync() { single(render_sync_in) }
fn render_sync_in() {
    let (cls, txt) = match app(|a| a.sync) {
        Sync::Load => ("", tr("Connecting…", "正在连接…")),
        Sync::Cloud => ("s-ok", tr("Saved to your account", "已保存到你的账户")),
        Sync::Local => ("s-ok", tr("Saved in this browser", "已保存在此浏览器")),
        Sync::Saving => ("", tr("Saving…", "保存中…")),
        Sync::Off => ("s-warn", tr("Not saved: sign in to Claude", "未保存：请登录 Claude")),
        Sync::Failed => ("s-warn", tr("Couldn't save, will retry", "保存失败，将重试")),
    };
    set_html("sync", &format!(r#"<span class="sync {cls}"><i></i>{txt}</span>"#));
}

/// Remember the page a learner was on, for the "continue" card on the home page.
pub fn set_last(route: &str, title: &str) {
    let changed = app(|a| { let n = Some((route.to_string(), title.to_string())); let c = a.last != n; a.last = n; c });
    if changed { store::save(); }
}

// ---------- search ----------

fn search_results(q: &str) -> String {
    let q = q.trim().to_lowercase();
    if q.is_empty() { return format!(r#"<p class="sx-hint">{}</p>"#, tr("Type a keyword in English or Chinese, for example: convolution, torque, Laplace.", "输入中文或英文关键词，例如：卷积、扭矩、拉普拉斯。")); }
    let mut out = String::new();
    let mut n = 0;
    let mut push = |kind: &str, title: &Bi, ctx: &str, route: &str| {
        if n >= 40 { return; }
        if title.0.to_lowercase().contains(&q) || title.1.contains(&q) {
            n += 1;
            out.push_str(&format!(r#"<button class="sx-i" data-act="sx-go" data-r="{route}"><span class="sx-k">{kind}</span><b>{}</b><small>{}</small></button>"#, esc(t(title)), esc(ctx)));
        }
    };
    if let Some(cv) = need_cv() {
        for s in &cv.stages {
            let r = format!("cv-s{}", s.n);
            push(tr("CV stage", "视觉阶段"), &s.t, "", &r);
            for l in &s.lessons { push(tr("CV lesson", "视觉课"), &l.t, t(&s.t), &r); }
        }
    }
    if let Some(mi) = need_mi() {
        for s in &mi.stages {
            let r = format!("math-{}", s.id);
            push(tr("Math stage", "数学阶段"), &s.title, "", &r);
            for tp in &s.topics { push(tr("Math topic", "数学主题"), &tp.title, t(&s.title), &r); }
        }
    }
    if let Some(ix) = need::<MechIndex>(mech::IDX) {
        for tp in &ix.topics {
            let ctx = ix.mods.get(&tp.module).map(|m| t(&m.name).to_string()).unwrap_or_default();
            push(tr("Mech topic", "机电主题"), &tp.title, &ctx, &format!("mech-t-{}", tp.id));
        }
    }
    if n == 0 { out = format!(r#"<p class="sx-hint">{}</p>"#, tr("No results", "没有找到结果")); }
    out
}
fn open_search() {
    need_cv();
    need_mi();
    need::<MechIndex>(mech::IDX);
    let Some(d) = by_id("sx").and_then(|e| e.dyn_into::<HtmlDialogElement>().ok()) else { return };
    if d.open() { return; }
    set_html("sx-l", &search_results(""));
    if let Some(i) = by_id("sx-q").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_value(""); let _ = i.set_attribute("placeholder", tr("Search every track", "搜索所有路线")); }
    let _ = d.show_modal();
}
fn close_search() { if let Some(d) = by_id("sx").and_then(|e| e.dyn_into::<HtmlDialogElement>().ok()) { d.close(); } }

// ---------- events ----------

fn on_click(e: Event) {
    let Some(tg) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    if tg.id() == "sx" { close_search(); return; }
    if tg.closest("#acct").ok().flatten().is_none() { account::close(); }
    let Some(el) = tg.closest("[data-act]").ok().flatten() else { return };
    let at = |k: &str| el.get_attribute(k).unwrap_or_default();
    if account::click(&at("data-act")) { return; }
    match at("data-act").as_str() {
        "lang" => { let v = at("data-v"); app(|a| { a.zh = v == "zh"; a.both = v == "both"; }); store::save(); render(false); if by_id("sx").is_some() { set_html("sx-l", ""); } }
        "theme" => { app(|a| a.theme = if a.theme == "light" { "dark".into() } else { "light".into() }); apply_theme(); store::save(); render_chrome(&hash()); }
        "search" => open_search(),
        "sx-go" => { close_search(); let _ = win().location().set_hash(&at("data-r")); }
        "done" => { let k = at("data-k"); app(|a| if !a.done.remove(&k) { a.done.insert(k); }); store::save(); render(false); }
        "jump" => {
            let id = at("data-id");
            app(|a| a.folds.insert(id.clone(), true));
            if let Some(x) = by_id(&id) { let _ = x.set_attribute("open", ""); x.scroll_into_view(); }
        }
        "fold-all" => {
            let open = at("data-v") == "1";
            each("#view details.fold", |d| {
                if let Some(id) = d.get_attribute("data-fold") { app(|a| a.folds.insert(id, open)); }
                if open { let _ = d.set_attribute("open", ""); } else { let _ = d.remove_attribute("open"); }
            });
            render(false);
        }
        "blank" => { el.set_text_content(Some(&at("data-a"))); let _ = el.class_list().add_1("shown"); }
        "mq" => math::pick(&el),
        "px" => cv::flip(&el),
        "top" => win().scroll_to_with_x_and_y(0.0, 0.0),
        other => { if !guide::click(other, &el) && !extras::click(other, &el) && !calc::click(other, &el) && !lab::click(other, &el) { mech::click(other, &el); } }
    }
}
fn on_change(e: Event) {
    let Some(i) = e.target().and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) else { return };
    if let Some(k) = i.get_attribute("data-sign") {
        app(|a| if i.checked() { a.done.insert(k); } else { a.done.remove(&k); });
        store::save();
        render(false);
    }
}
fn on_input(e: Event) {
    let Some(tg) = e.target() else { return };
    if let Some(el) = tg.dyn_ref::<Element>() { if calc::input(el) { return; } }
    if let Some(ta) = tg.dyn_ref::<HtmlTextAreaElement>() {
        if let Some(k) = ta.get_attribute("data-note") { let k = k.replace('/', "_"); app(|a| a.notes.insert(k.clone(), ta.value())); store::save_note(&k); }
    } else if let Some(i) = tg.dyn_ref::<HtmlInputElement>() {
        if i.id() == "sx-q" { set_html("sx-l", &search_results(&i.value())); }
        if let Some(sel) = i.get_attribute("data-filter") { filter(&sel, &i.value()); }
        extras::input(i);
    }
}
fn on_key(e: Event) {
    let Some(k) = e.dyn_ref::<KeyboardEvent>() else { return };
    if k.key() == "Enter" && !k.shift_key() && e.target().and_then(|x| x.dyn_into::<Element>().ok()).map(|x| x.id() == "gin").unwrap_or(false) { e.prevent_default(); guide::submit(); return; }
    let typing = e.target().and_then(|x| x.dyn_into::<Element>().ok()).map(|x| matches!(x.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")).unwrap_or(false);
    if (k.key() == "/" && !typing) || ((k.ctrl_key() || k.meta_key()) && k.key().eq_ignore_ascii_case("k")) { e.prevent_default(); open_search(); }
}

/// Live filter for the formula and symbol sheets: hide rows that don't match, and open the chapters that do.
fn filter(sel: &str, q: &str) {
    let q = q.trim().to_lowercase();
    each(sel, |e| {
        let hit = q.is_empty() || e.get_attribute("data-s").map(|s| s.contains(&q)).unwrap_or(false);
        if hit { let _ = e.remove_attribute("hidden"); } else { let _ = e.set_attribute("hidden", ""); }
    });
    let live = format!("{sel}:not([hidden])");
    each("#view details.fold", |d| {
        let any = d.query_selector(&live).ok().flatten().is_some();
        if q.is_empty() { let _ = d.remove_attribute("hidden"); }
        else if any { let _ = d.remove_attribute("hidden"); let _ = d.set_attribute("open", ""); }
        else { let _ = d.set_attribute("hidden", ""); }
    });
}
/// Chapters report when they open or close; lazy ones load their content on first open.
fn on_toggle(e: Event) {
    let Some(d) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    let Some(id) = d.get_attribute("data-fold") else { return };
    let open = d.has_attribute("open");
    let was = is_open(&id, d.get_attribute("data-def").as_deref() == Some("1"));
    app(|a| a.folds.insert(id.clone(), open));
    let _ = was;
    if !open { return; }
    // Fill only this chapter: build the view off-screen and move its body across.
    let Some(live) = d.query_selector(":scope > .fold-b").ok().flatten() else { return };
    if live.child_element_count() > 0 { return; }
    ZH.with(|z| z.set(app(|a| a.zh)));
    BOTH.with(|z| z.set(app(|a| a.both)));
    let Ok(tmp) = doc().create_element("div") else { return };
    tmp.set_inner_html(&view(&hash()));
    if let Ok(Some(src)) = tmp.query_selector(&format!("[data-fold=\"{id}\"] > .fold-b")) {
        live.set_inner_html(&src.inner_html());
        after_render();
    }
}
/// Focusing a sheet's search box loads every chapter so the search covers all of them.
fn on_focus(e: Event) {
    let Some(i) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    if !i.has_attribute("data-openall") { return; }
    let mut changed = false;
    each("#view details.fold.lazy:not([open])", |d| { if let Some(id) = d.get_attribute("data-fold") { app(|a| a.folds.insert(id, true)); changed = true; } });
    if changed {
        render(false);
        if let Some(x) = by_id(&i.id()).and_then(|x| x.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = x.focus(); }
    }
}

fn listen(ev: &str, f: fn(Event)) {
    let c = Closure::<dyn FnMut(Event)>::new(f);
    let _ = doc().add_event_listener_with_callback(ev, c.as_ref().unchecked_ref());
    c.forget();
}

#[wasm_bindgen(start)]
pub fn start() {
    apply_theme();
    let cb = Closure::<dyn FnMut(Array)>::new(|entries: Array| {
        for x in entries.iter() {
            if let Ok(en) = x.dyn_into::<IntersectionObserverEntry>() {
                if en.is_intersecting() {
                    let _ = en.target().class_list().add_1("in");
                    OBS.with(|o| if let Some(o) = o.borrow().as_ref() { o.unobserve(&en.target()); });
                }
            }
        }
    });
    if let Ok(o) = IntersectionObserver::new(cb.as_ref().unchecked_ref()) { OBS.with(|c| *c.borrow_mut() = Some(o)); }
    cb.forget();
    listen("click", on_click);
    listen("change", on_change);
    listen("input", on_input);
    listen("keydown", on_key);
    listen("focusin", on_focus);
    let tc = Closure::<dyn FnMut(Event)>::new(on_toggle);
    let _ = doc().add_event_listener_with_callback_and_bool("toggle", tc.as_ref().unchecked_ref(), true);
    tc.forget();
    let hc = Closure::<dyn FnMut()>::new(|| render(true));
    let _ = win().add_event_listener_with_callback("hashchange", hc.as_ref().unchecked_ref());
    hc.forget();
    listen("pointerover", on_hover);
    listen("touchstart", on_hover);
    render_with(true, false);
    store::init();
    fx::start();
    guide::init();
    // Once the first page is up, quietly fetch the main tabs and the maths typesetter.
    timeout(1200, || { for r in ["math", "mech", "cv", "math-fx", "mech-fx"] { warm(r); } });
}

/// Pointing at (or touching) a link starts loading its page before the click lands.
fn on_hover(e: Event) {
    let Some(tg) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) else { return };
    let Some(a) = tg.closest("a[href^='#']").ok().flatten() else { return };
    let r = a.get_attribute("href").unwrap_or_default();
    let r = r.trim_start_matches('#');
    if !r.is_empty() { warm(r); }
}
