//! Extras: math study planner, "My progress" page (save / load a text copy),
//! print hint, and the Electrical Engineering Library catalogue of the Mechatronics track.
use crate::dom::*;
use crate::*;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use web_sys::Element;

pub(crate) const LIB: &str = "content/mech/lib.json";
const PLAN_KEY: &str = "plan_hpw";

#[derive(Deserialize)]
pub struct Lib {
    libcat: Vec<(String, String, String, u32)>,
    libg: HashMap<String, (String, String, Option<String>)>,
    ui: HashMap<String, String>,
}

thread_local! {
    static Q: RefCell<String> = RefCell::new(String::new());
    static CAT: RefCell<String> = RefCell::new(String::new());
    static PENDING: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

fn head(no: &str, crumb: &str, href: &str, title: &str) -> String {
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">{no}</span><div><a class="lbl b" href="#{href}">{crumb}</a><h1>{title}</h1></div></section>"##)
}

// ---------------------------------------------------------------- planner

fn stage_done(mi_s: &StageMeta) -> bool {
    !mi_s.topics.is_empty() && mi_s.topics.iter().all(|tp| is_done(&format!("math/{}/{}", mi_s.id, tp.id)))
}
/// Hours left (min, max) over must-do stages that are not yet fully done.
fn hours_left(mi: &MathIndex) -> (u32, u32) {
    mi.stages.iter().filter(|s| s.timing == "must-do-before-poly" && !stage_done(s)).fold((0, 0), |a, s| (a.0 + s.hours_min, a.1 + s.hours_max))
}
/// Same rule as the original: a whole number, clamped to 1..=60; anything else counts as 1.
fn hpw_of(raw: &str) -> u32 { raw.trim().parse::<u32>().unwrap_or(1).clamp(1, 60) }
fn stored_hpw() -> String { app(|a| a.notes.get(PLAN_KEY).cloned()).unwrap_or_else(|| "10".to_string()) }

fn fmt_date(d: &js_sys::Date) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (y, m, day) = (d.get_full_year(), d.get_month() as usize, d.get_date());
    if zh() { format!("{y}年{}月{day}日", m + 1) } else { format!("{day} {} {y}", M[m]) }
}
fn date_in(days: u32) -> String {
    let n = js_sys::Date::new_0();
    let d = js_sys::Date::new_with_year_month_day(n.get_full_year(), n.get_month() as i32, n.get_date() as i32 + days as i32);
    fmt_date(&d)
}
fn finish_text(mi: &MathIndex, raw: &str) -> String {
    let (h0, h1) = hours_left(mi);
    if h0 == 0 && h1 == 0 { return tr("You have finished every must-do stage. Well done.", "你已完成所有必修阶段。做得好！").to_string(); }
    let hpw = hpw_of(raw);
    let days = |h: u32| (h * 7 + hpw - 1) / hpw;
    let (a, b) = (date_in(days(h0)), date_in(days(h1)));
    if zh() { format!("按这个速度，你大约在 {a} 到 {b} 之间完成。") } else { format!("At this pace you could finish between {a} and {b}.") }
}

/// The "Plan your time" block for the Math overview page.
pub fn planner() -> String {
    let Some(mi) = need_mi() else { return String::new() };
    let (h0, h1) = hours_left(&mi);
    let raw = stored_hpw();
    let hs = if h0 == 0 && h1 == 0 { "0 h".to_string() } else { format!("{h0}–{h1} h") };
    format!(r#"<section class="panel pad planner rv" id="plan" aria-labelledby="plan-t"><span class="lbl b">{}</span><h2 id="plan-t">{}</h2>
<div class="planner-grid"><p class="planner-hours"><span class="lbl">{}</span><b class="planner-value">{}</b></p>
<label class="planner-hpw"><span class="lbl">{}</span><input id="plan-hpw" class="search" type="number" inputmode="numeric" min="1" max="60" step="1" value="{}"></label></div>
<p class="planner-finish" id="plan-fin" aria-live="polite">{}</p>
<p class="planner-note muted">{}</p></section>"#,
        tr("Planner", "计划"), tr("Plan your time", "安排时间"), tr("Hours left for must-do stages", "必修阶段剩余学时"), hs, tr("Hours you can study each week", "每周可学习的小时数"),
        esc(&raw), esc(&finish_text(&mi, &raw)),
        tr("Ngee Ann Poly Semester 1 starts around 19 Apr 2027 (date from a secondary calendar — check the NP site).", "义安理工学院第一学期大约在 2027 年 4 月 19 日开学（日期来自第三方日历，请以义安理工官网为准）。"))
}

// ---------------------------------------------------------------- print

pub fn print_hint() -> String {
    format!(r#"<p class="print-hint muted">{}</p>"#, tr("To print or save as PDF: expand the chapters you want, then use your browser's print command (Ctrl/Cmd + P) from its menu.", "打印或存为 PDF：先展开需要的章节，再从浏览器菜单选择打印（Ctrl/Cmd + P）。"))
}

// ---------------------------------------------------------------- my progress

const PREFIXES: [&str; 4] = ["cv/", "math/", "mech/", "k/"];
fn key_ok(k: &str) -> bool {
    k.len() <= 120 && PREFIXES.iter().any(|p| k.starts_with(p)) && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
}
fn export_text() -> String {
    let mut v: Vec<String> = app(|a| a.done.iter().cloned().collect());
    v.sort();
    format!(r#"{{"hub":1,"done":{}}}"#, serde_json::to_string(&v).unwrap_or_else(|_| "[]".into()))
}

pub fn progress() -> String {
    let Some(mi) = need_mi() else { return skeleton() };
    let (mut d, mut n, mut sd) = (0, 0, 0);
    let rows: String = mi.stages.iter().map(|s| {
        let c = s.topics.iter().filter(|tp| is_done(&format!("math/{}/{}", s.id, tp.id))).count();
        d += c; n += s.topics.len();
        if stage_done(s) { sd += 1; }
        let must = s.timing == "must-do-before-poly";
        format!(r##"<a class="xp-row" href="#math-{id}"><span class="xp-t"><b>{}</b>{}</span><span class="meter"><i style="transform:scaleX({:.3})"></i></span><span class="mono {}">{c} / {}</span></a>"##,
            esc(t(&s.title)), if must { format!(r#"<span class="lbl o">{}</span>"#, tr("Must do before poly", "入学前必须完成")) } else { String::new() },
            c as f64 / s.topics.len().max(1) as f64, if c == s.topics.len() { "ok" } else { "o" }, s.topics.len(), id = s.id)
    }).collect();
    let (h0, h1) = hours_left(&mi);
    let lede = if zh() { format!("你已完成 {n} 个主题中的 {d} 个。") } else { format!("You have finished {d} of {n} topics.") };
    format!(r##"{}
<p class="lead rv">{lede}</p>
<div class="spec rv"><div><span class="lbl">{}</span><b>{d} / {n}</b></div><div><span class="lbl">{}</span><b>{sd} / {}</b></div><div><span class="lbl">{}</span><b>{h0}–{h1} h</b></div></div>
<section class="block rv"><div class="xp-rows">{rows}</div></section>
<section class="panel pad rv"><span class="lbl b">{}</span><h2>{}</h2><p class="muted">{}</p>
<div class="row"><button class="btn" data-act="xp-copy">{}</button><span id="xp-copy-msg" class="mono" role="status" aria-live="polite"></span></div>
<label class="xp-f"><span class="lbl">{}</span><textarea id="xp-out" class="xp-ta" readonly rows="4" spellcheck="false">{}</textarea></label></section>
<section class="panel pad rv"><span class="lbl b">{}</span><h2>{}</h2><p class="muted">{}</p>
<label class="xp-f"><span class="lbl">{}</span><textarea id="xp-in" class="xp-ta" rows="4" spellcheck="false" placeholder='{{"hub":1,"done":[...]}}'></textarea></label>
<div class="row"><button class="btn ghost" data-act="xp-load">{}</button></div>
<div id="xp-msg" class="xp-msg" role="status" aria-live="polite"></div></section>"##,
        head("01", &format!("{} 01 · {}", tr("Track", "路线"), tr("Math", "数学")), "math", tr("My progress", "我的进度")),
        tr("Topics done", "已完成主题"), tr("Stages done", "已完成阶段"), mi.stages.len(), tr("Must-do hours left", "必修剩余学时"),
        tr("Save a copy", "保存副本"), tr("Your progress as text", "进度文本"),
        tr("Keep your own copy as text, as a backup or to move your progress without signing in. Press Copy, then paste it into a note.", "把进度复制成文字自己保存：作为备份，或在不登录的情况下换设备。点击复制，再粘贴到备忘录里。"),
        tr("Copy progress", "复制进度"), tr("Your progress as text", "进度文本"), esc(&export_text()),
        tr("Load a copy", "载入副本"), tr("Paste a saved copy", "粘贴已保存的副本"),
        tr("Paste a copy made here or from the original Math Roadmap. Nothing is removed: loading only adds finished topics. If the text is not valid, nothing changes.", "粘贴在这里或原版数学路线图中保存的副本。不会删除任何内容：载入只会增加已完成的主题。文字无效时不会有任何改变。"),
        tr("Paste your progress here", "把进度粘贴到这里"), tr("Check pasted progress", "检查粘贴的进度"))
}

fn fail(msg_en: &'static str, msg_zh: &'static str) -> String {
    let m = if zh() { format!("导入失败，进度没有改变。（{msg_zh}）") } else { format!("{msg_en} Your progress was not changed.") };
    format!(r#"<p class="bad">{}</p>"#, esc(&m))
}

/// Parse a pasted copy into the done keys it holds; Err carries the message to show.
/// Accepts {"hub":1,"done":[..]} and the original Math Roadmap {"version":1,"best":{topic:score}} (score >= 80 counts as done).
fn parse_copy(text: &str, mi: &MathIndex) -> Result<(Vec<String>, usize), String> {
    let not = || fail("That text is not a progress copy.", "不是进度副本");
    let v: serde_json::Value = serde_json::from_str(text.trim()).map_err(|_| not())?;
    let o = v.as_object().ok_or_else(not)?;
    let mut keys = Vec::new();
    let mut ignored = 0;
    if let Some(h) = o.get("hub") {
        if h.as_i64() != Some(1) { return Err(fail("That copy is from a different version of this site.", "副本来自不同版本")); }
        let arr = o.get("done").and_then(|x| x.as_array()).ok_or_else(not)?;
        for k in arr {
            let k = k.as_str().ok_or_else(not)?;
            if key_ok(k) { keys.push(k.to_string()); } else { ignored += 1; }
        }
    } else if let Some(ver) = o.get("version") {
        if ver.as_i64() != Some(1) { return Err(fail("That copy is from a different version of this site.", "副本来自不同版本")); }
        let best = o.get("best").and_then(|x| x.as_object()).ok_or_else(not)?;
        for (id, sc) in best {
            let sc = sc.as_u64().ok_or_else(not)?;
            if sc > 100 { return Err(fail("That copy has a score above 100.", "副本中有高于 100 的分数")); }
            match mi.stages.iter().find(|s| s.topics.iter().any(|tp| &tp.id == id)) {
                Some(s) if sc >= 80 => keys.push(format!("math/{}/{id}", s.id)),
                Some(_) => {}
                None => ignored += 1,
            }
        }
    } else { return Err(not()); }
    keys.sort();
    keys.dedup();
    Ok((keys, ignored))
}

fn copy_msg(ok: bool) {
    let (cls, s) = if ok { ("ok", tr("Copied", "已复制")) } else { ("bad", tr("Copy failed, select and copy manually", "复制失败，请选中文字后手动复制")) };
    set_html("xp-copy-msg", &format!(r#"<span class="{cls}">{s}</span>"#));
}

fn do_copy() {
    let text = by_id("xp-out").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok());
    let Some(ta) = text else { return };
    let val = ta.value();
    // The write must start inside the click handler; only the result is awaited.
    let nav = get(&win(), "navigator");
    let cb = get(&nav, "clipboard");
    let p = if cb.is_undefined() || cb.is_null() { None } else { call(&cb, "writeText", &[val.into()]).ok() };
    match p {
        Some(p) => spawn_local(async move {
            let ok = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&p)).await.is_ok();
            if !ok { if let Some(t) = by_id("xp-out").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) { t.select(); } }
            copy_msg(ok);
        }),
        None => { ta.select(); copy_msg(false); }
    }
}

fn do_check() {
    let Some(mi) = app(|a| a.mi.clone()) else { return };
    let text = by_id("xp-in").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()).map(|t| t.value()).unwrap_or_default();
    match parse_copy(&text, &mi) {
        Err(m) => { PENDING.with(|p| p.borrow_mut().clear()); set_html("xp-msg", &m); }
        Ok((keys, ignored)) => {
            let (new, have): (Vec<String>, Vec<String>) = app(|a| keys.iter().cloned().partition(|k| !a.done.contains(k)));
            let list: String = new.iter().take(12).map(|k| format!("<li class=\"mono\">{}</li>", esc(k))).collect();
            let more = if new.len() > 12 { format!(r#"<li class="muted">… +{}</li>"#, new.len() - 12) } else { String::new() };
            let summary = if zh() { format!("将新增 {} 项；已有 {} 项；忽略 {} 项。", new.len(), have.len(), ignored) } else { format!("This will add {} new item(s). {} already done, {} ignored.", new.len(), have.len(), ignored) };
            let btn = if new.is_empty() { format!(r#"<p class="muted">{}</p>"#, tr("Nothing new to add.", "没有可新增的内容。")) } else { format!(r#"<ul class="xp-list">{list}{more}</ul><div class="row"><button class="btn" data-act="xp-apply">{}</button></div>"#, tr("Merge into my progress", "合并到我的进度")) };
            PENDING.with(|p| *p.borrow_mut() = new);
            set_html("xp-msg", &format!(r#"<p>{}</p>{btn}"#, esc(&summary)));
        }
    }
}

fn do_apply() {
    let new = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    if new.is_empty() { return; }
    let n = new.len();
    app(|a| { for k in new { a.done.insert(k); } });
    store::save();
    render(false);
    let m = if zh() { format!("已载入：新增 {n} 项。") } else { format!("Loaded: {n} item(s) added.") };
    set_html("xp-msg", &format!(r#"<p class="ok">{}</p>"#, esc(&m)));
}

// ---------------------------------------------------------------- library catalogue

const ORDER: [&str; 10] = ["P", "D", "S", "T", "O", "A", "L", "I", "E", "G"];

fn counts(lib: &Lib) -> (usize, u32) { (lib.libcat.len(), lib.libcat.iter().map(|r| r.3).sum()) }
fn group_ids(lib: &Lib) -> Vec<String> {
    let mut g: Vec<String> = ORDER.iter().filter(|k| lib.libg.contains_key(**k)).map(|k| k.to_string()).collect();
    let mut rest: Vec<String> = lib.libg.keys().filter(|k| !ORDER.contains(&k.as_str())).cloned().collect();
    rest.sort();
    g.extend(rest);
    g
}
fn matches(r: &(String, String, String, u32), q: &str) -> bool { q.is_empty() || r.1.contains(q) || r.2.to_lowercase().contains(q) }
fn titles_books(titles: usize, books: u32) -> String {
    if zh() { format!("{titles} 个书名 · {books} 本") } else { format!("{titles} titles · {books} books") }
}

fn lib_list(lib: &Lib) -> (String, usize, u32) {
    let q = Q.with(|q| q.borrow().trim().to_lowercase());
    let cat = CAT.with(|c| c.borrow().clone());
    let (mut nt, mut nb) = (0, 0);
    let mut out = String::new();
    for (i, g) in group_ids(lib).iter().enumerate() {
        if !cat.is_empty() && &cat != g { continue; }
        let rows: Vec<&(String, String, String, u32)> = lib.libcat.iter().filter(|r| &r.0 == g && matches(r, &q)).collect();
        if rows.is_empty() { continue; }
        let books: u32 = rows.iter().map(|r| r.3).sum();
        nt += rows.len();
        nb += books;
        let (en, cn, gid) = &lib.libg[g];
        let title = if zh() { cn.as_str() } else { en.as_str() };
        out.push_str(&fold(&format!("lib-{g}"), true, "", &format!("{:02}", i + 1), &esc(title), &esc(&titles_books(rows.len(), books)), || {
            let guide = gid.as_ref().map(|id| format!(r##"<div class="row"><a class="btn ghost" href="#mech-t-{}">{}</a></div>"##, esc(id), tr("Open study guide", "打开学习指南"))).unwrap_or_default();
            let trs: String = rows.iter().map(|r| format!(r#"<tr><td lang="zh-Hans">{}</td><td>{}</td><td class="xnum mono">{}</td></tr>"#, esc(&r.1), esc(&r.2), r.3)).collect();
            format!(r#"{guide}<div class="tblw"><table class="sym lib"><thead><tr><th>{}</th><th>{}</th><th class="xnum">{}</th></tr></thead><tbody>{trs}</tbody></table></div>"#,
                tr("Chinese title / 中文书名", "中文书名 / Chinese title"), tr("English title / 英文书名", "英文书名 / English title"), tr("Books / 本数", "本数 / Books"))
        }));
    }
    if out.is_empty() { out = format!(r#"<p class="muted">{}</p>"#, tr("No titles match. / 没有匹配的书名。", "没有匹配的书名。 / No titles match.")); }
    (out, nt, nb)
}

fn chips(lib: &Lib) -> String {
    let cat = CAT.with(|c| c.borrow().clone());
    let (_, total) = counts(lib);
    let mk = |id: &str, label: String, n: u32| format!(r#"<button class="chip{}" data-act="lib-cat" data-cat="{id}" aria-pressed="{}">{} <span class="mono">{n}</span></button>"#,
        if cat == id { " on" } else { "" }, cat == id, esc(&label));
    let mut s = mk("", tr("All", "全部").to_string(), total);
    for g in group_ids(lib) {
        let n: u32 = lib.libcat.iter().filter(|r| r.0 == g).map(|r| r.3).sum();
        let (en, cn, _) = &lib.libg[&g];
        s.push_str(&mk(&g, (if zh() { cn } else { en }).clone(), n));
    }
    s
}

fn refresh_lib() {
    let Some(lib) = need::<Lib>(LIB) else { return };
    let (h, nt, nb) = lib_list(&lib);
    set_html("lib-list", &h);
    set_html("lib-n", &esc(&titles_books(nt, nb)));
    set_html("lib-chips", &chips(&lib));
}

pub fn library() -> String {
    let (lib, ix) = (need::<Lib>(LIB), need::<MechIndex>(crate::mech::IDX));
    let (Some(lib), Some(ix)) = (lib, ix) else { return skeleton() };
    let (_, tot) = counts(&lib);
    let ui = |k: &str| lib.ui.get(k).cloned().unwrap_or_default();
    let intro = ui(if zh() { "extra_intro_zh" } else { "extra_intro_en" }).replace("{tot}", &tot.to_string());
    let books = ui(if zh() { "extra_books_zh" } else { "extra_books_en" });
    let card = |tp: &MTopicMeta, i: usize| format!(r##"<a class="mcard rv" href="#mech-t-{}" style="--i:{}"><span class="corner"></span><div class="mcard-h"><span class="lbl b">{}</span></div><h3>{}</h3></a>"##,
        esc(&tp.id), i.min(12), esc(&tp.wk), esc(t(&tp.title)));
    let xl: Vec<&MTopicMeta> = ix.topics.iter().filter(|x| x.module == "xl").collect();
    let overviews: String = xl.iter().filter(|x| x.wk.starts_with("Lib")).enumerate().map(|(i, x)| card(x, i)).collect();
    let notes: Vec<&&MTopicMeta> = xl.iter().filter(|x| !x.wk.starts_with("Lib")).collect();
    let notes_body: String = notes.iter().enumerate().map(|(i, x)| card(x, i)).collect();
    let (list, nt, nb) = lib_list(&lib);
    let q = Q.with(|q| q.borrow().clone());
    format!(r##"{}
<p class="lead rv">{}</p>
<div class="body"><div class="note">{}</div></div>
<section class="block rv"><div class="sec-h"><h2>{}</h2><p class="muted">{}</p></div>
<div class="folds">{}</div></section>
<section class="block rv"><div class="sec-h"><h2>{}</h2></div><div class="mgrid">{overviews}</div></section>
<section class="block rv"><div class="sec-h"><h2>{}</h2></div>
<div class="row"><input id="lib-q" class="search" type="search" value="{}" placeholder="{}" aria-label="{}" autocomplete="off"><span id="lib-n" class="mono muted">{}</span></div>
<div id="lib-chips" class="chips" role="group" aria-label="{}">{}</div>{}
<div id="lib-list" class="folds">{list}</div></section>"##,
        head("XL", &format!("{} · {}", tr("Mechatronics", "机电一体化"), tr("Extra · beyond the course", "拓展 · 课程之外")), "mech", tr("Electrical engineering library", "电气工程资料库")),
        esc(&intro),
        tr("Chinese practice follows GB standards, which can differ from Singapore (SS 638, IEC). For anything you do in the workshop, follow your lecturers and the Singapore rules.", "中国的做法依据 GB 标准，可能与新加坡（SS 638、IEC）不同。凡是在车间里实际操作的事情，请以讲师和新加坡的规定为准。"),
        tr("Book notes — chapter by chapter", "读书笔记——逐章"), esc(&books),
        fold("lib-notes", false, "", "BK", &esc(tr("Book notes", "读书笔记")), &format!("{} {}", notes.len(), tr("notes", "篇")), || format!(r#"<div class="mgrid">{notes_body}</div>"#)),
        tr("Subject overviews", "主题概览"),
        tr("Book catalogue", "书目"), esc(&q), tr("Search title in English or Chinese / 用中文或英文搜索书名", "用中文或英文搜索书名 / Search title in English or Chinese"),
        tr("Search the catalogue / 搜索书目", "搜索书目 / Search the catalogue"), esc(&titles_books(nt, nb)), tr("Filter by subject", "按主题筛选"), chips(&lib), fold_tools())
}

// ---------------------------------------------------------------- events

/// Handle a delegated click; true when the act belongs to this module.
pub fn click(act: &str, el: &Element) -> bool {
    match act {
        "lib-cat" => {
            let c = el.get_attribute("data-cat").unwrap_or_default();
            CAT.with(|x| *x.borrow_mut() = c);
            refresh_lib();
            true
        }
        "xp-copy" => { do_copy(); true }
        "xp-load" => { do_check(); true }
        "xp-apply" => { do_apply(); true }
        _ => false,
    }
}

/// Handle an input event from an <input>; unknown ids are ignored.
pub fn input(el: &Element) {
    let Some(i) = el.dyn_ref::<HtmlInputElement>() else { return };
    match i.id().as_str() {
        "plan-hpw" => {
            let mut raw = i.value();
            if let Ok(n) = raw.trim().parse::<u32>() {
                let c = n.clamp(1, 60);
                if c != n { raw = c.to_string(); i.set_value(&raw); }
            }
            app(|a| a.notes.insert(PLAN_KEY.to_string(), raw.clone()));
            store::save_note(PLAN_KEY);
            if let Some(mi) = need_mi() { set_html("plan-fin", &esc(&finish_text(&mi, &raw))); }
        }
        "lib-q" => { Q.with(|q| *q.borrow_mut() = i.value()); refresh_lib(); }
        _ => {}
    }
}
