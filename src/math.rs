//! Math track: stage map and stage pages with formulas, worked examples and quizzes.
use crate::dom::esc;
use crate::*;
use web_sys::Element;

fn group(track: &str) -> usize { match track { "maths" => 0, "course-notes" => 2, _ => 1 } }
fn timing(tm: &str) -> &'static str {
    match tm {
        "must-do-before-poly" => tr("Must do before poly", "入学前必须完成"),
        "start-before-poly" => tr("Start before poly", "入学前开始"),
        _ => tr("Alongside poly", "入学后同步学习"),
    }
}
fn stage_prog(s: &StageMeta) -> (usize, usize) {
    (s.topics.iter().filter(|tp| is_done(&format!("math/{}/{}", s.id, tp.id))).count(), s.topics.len())
}

pub fn overview() -> String {
    let Some(mi) = need_mi() else { return skeleton() };
    let names = [(tr("Maths", "数学"), tr("The core path. Do these in order.", "核心路线，按顺序学习。")),
        (tr("Engineering science", "工程科学"), tr("Where the maths gets used: physics, mechanics, thermofluids, fluid power and electrical.", "数学的用武之地：物理、力学、热流体、流体动力和电学。")),
        (tr("My poly lecture notes", "我的理工学院课堂笔记"), tr("Formula-first notes from the Engineering Mathematics modules.", "工程数学模块的公式笔记。"))];
    let mut body = String::new();
    for (g, (name, sub)) in names.iter().enumerate() {
        let cards: String = mi.stages.iter().filter(|s| group(&s.track) == g).enumerate().map(|(i, s)| {
            let (d, n) = stage_prog(s);
            let pre: Vec<&str> = s.prereqs.iter().filter_map(|p| mi.stages.iter().find(|x| &x.id == p)).map(|x| t(&x.title)).collect();
            format!(r##"<a class="mcard rv" href="#math-{id}" style="--i:{i}"><span class="corner"></span><div class="mcard-h"><span class="lbl {tc}">{tm}</span><span class="mono">{h0}–{h1} h</span></div>
<h3>{title}</h3><p>{why}</p>{pre}<div class="mcard-f"><span class="meter"><i style="transform:scaleX({frac:.3})"></i></span><span class="mono {dc}">{d} / {n}</span></div></a>"##,
                id = s.id, tc = if s.timing == "must-do-before-poly" { "o" } else { "b" }, tm = timing(&s.timing), h0 = s.hours_min, h1 = s.hours_max,
                title = esc(t(&s.title)), why = esc(t(&s.why)),
                pre = if pre.is_empty() { String::new() } else { format!(r#"<span class="pre-req mono">{} {}</span>"#, tr("After:", "先修："), esc(&pre.join(" · "))) },
                frac = d as f64 / n.max(1) as f64, dc = if d == n { "ok" } else { "o" })
        }).collect();
        body.push_str(&format!(r#"<section class="block"><div class="sec-h rv"><span class="lbl">{} {}</span><h2>{name}</h2><p class="muted">{sub}</p></div><div class="mgrid">{cards}</div></section>"#, tr("Group", "分组"), (b'A' + g as u8) as char));
    }
    let (d, n) = math_prog().unwrap_or((0, 0));
    let hours: (u32, u32) = mi.stages.iter().fold((0, 0), |a, s| (a.0 + s.hours_min, a.1 + s.hours_max));
    let planner = crate::extras::planner();
    let print = crate::extras::print_hint();
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">01</span><div><span class="lbl b">{} 01 · {}</span><h1>{}</h1></div></section>
<p class="lead rv">{}</p>
<div class="spec rv"><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{}–{} h</b></div><div><span class="lbl">{}</span><b>{d} / {n}</b></div></div>
{planner}<div class="tools rv"><a class="tool-c" href="#math-fx"><span class="lbl b">366</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#math-sym"><span class="lbl b">533</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#math-progress"><span class="lbl b">{d} / {n}</span><b>{}</b><p>{}</p></a></div>{print}{body}"##,
        tr("Track", "路线"), tr("foundations", "基础"), tr("Math roadmap", "数学学习路线"),
        tr("Every stage explains each idea in plain words, shows the formula with every symbol defined, works one example, lists the common mistakes and ends with a short quiz.", "每个阶段都用白话解释概念，给出公式并说明每个符号，演示一道例题，列出常见错误，最后是一个小测验。"),
        tr("Stages", "阶段"), mi.stages.len(), tr("Study time", "学习时间"), hours.0, hours.1, tr("Topics signed off", "已完成主题"),
        tr("Formula sheet", "公式表"), tr("Every formula, grouped by stage and topic.", "全部公式，按阶段和主题分组。"), tr("Symbols", "符号表"), tr("Every letter and sign, with units and how to say it.", "每个字母和记号，含单位和读法。"),
        tr("My progress", "我的进度"), tr("Per-stage progress, and save or load a copy.", "各阶段进度，并可保存或载入副本。"))
}

pub fn formula(f: &Formula, sx: &std::collections::HashMap<String, Symbol>) -> String {
    let syms: String = f.symbols.iter().filter_map(|s| sx.get(s)).map(sym_row).collect();
    let symh = if syms.is_empty() { String::new() } else { format!(r#"<details><summary>{} ({})</summary><div class="tblw"><table class="sym">{}{syms}</table></div></details>"#,
        tr("What each symbol means", "每个符号的含义"), f.symbols.len(), sym_head()) };
    let ex = f.example.as_ref().map(|e| format!(r#"<details><summary>{}</summary><p>{}</p><ol>{}</ol><p class="ans">{}</p></details>"#, tr("Worked example", "例题"), esc(t(&e.question)),
        e.steps.iter().map(|s| format!("<li>{}</li>", esc(t(s)))).collect::<String>(), esc(t(&e.answer)))).unwrap_or_default();
    format!(r#"<div class="fx fxr" data-s="{}"><span class="lbl b">{}</span><div class="fx-eq">{}</div><p>{}</p>{symh}{ex}</div>"#,
        esc(&format!("{} {} {}", f.name.0, f.name.1, f.plain.0).to_lowercase()), esc(t(&f.name)), tex(&f.latex, true), esc(t(&f.plain)))
}
fn sym_head() -> String {
    format!("<tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>", tr("Symbol", "符号"), tr("Name", "名称"), tr("Meaning", "含义"), tr("Unit", "单位"))
}
fn sym_row(s: &Symbol) -> String {
    format!("<tr class=\"symr\" data-s=\"{}\"><td>{}</td><td><b>{}</b><span class=\"say\">{}</span></td><td>{}</td><td class=\"mono\">{}</td></tr>",
        esc(&format!("{} {} {} {}", s.name.0, s.name.1, s.meaning.0, s.id).to_lowercase()), tex(&s.latex, false), esc(t(&s.name)), esc(t(&s.say)), esc(t(&s.meaning)),
        s.unit.as_ref().map(|u| format!("{} <span class=\"muted\">{}</span>", esc(&u.symbol), esc(t(&u.name)))).unwrap_or_else(|| "—".into()))
}
fn track_name(tr_: &str) -> &'static str {
    match group(tr_) { 0 => tr("Maths", "数学"), 2 => tr("My poly lecture notes", "我的理工学院课堂笔记"), _ => tr("Engineering science", "工程科学") }
}

/// Formula sheet: every formula, grouped by stage (chapter) and then by topic. A chapter loads when opened.
pub fn sheet() -> String {
    let Some(ix) = need::<SheetIndex>("content/math/sheet-index.json") else { return skeleton() };
    let total: usize = ix.stages.iter().map(|s| s.n).sum();
    let mut body = String::new();
    let mut last = "";
    for (i, s) in ix.stages.iter().enumerate() {
        let tn = track_name(&s.track);
        if tn != last { body.push_str(&format!(r#"<h2 class="grp">{tn}</h2>"#)); last = tn; }
        let id = format!("fxs-{}", s.id);
        let inner = if is_open(&id, false) {
            match need::<Sheet>(&format!("content/math/sheet-{}.json", s.id)) {
                Some(sh) => sh.topics.iter().enumerate().map(|(j, tp)| fold(&format!("{id}-{j}"), true, "sub", "", &esc(t(&tp.title)), &tp.fx.len().to_string(),
                    || tp.fx.iter().map(|f| formula(f, &sh.sx)).collect::<String>())).collect(),
                None => skeleton(),
            }
        } else { String::new() };
        body.push_str(&fold(&id, false, "", &format!("{i:02}"), &esc(t(&s.title)), &format!("{} {}", s.n, tr("formulas", "条公式")), || inner));
    }
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">ƒ</span><div><a class="lbl b" href="#math">{}</a><h1>{}</h1></div></section>
<p class="lead rv">{} {total} {}</p>
<div class="row"><input class="search" id="fxq" type="search" data-filter=".fxr" data-openall placeholder="{}" aria-label="{}">{}<a class="chip" href="#math-sym">{} →</a></div>
<div class="folds">{body}</div>"##, tr("Math", "数学"), tr("Formula sheet", "公式表"), tr("All", "共"),
        tr("formulas, grouped by stage and topic. Open a chapter, or search across all of them.", "条公式，按阶段和主题分组。展开一章，或搜索全部。"),
        tr("Search formulas", "搜索公式"), tr("Search formulas", "搜索公式"), fold_tools(), tr("Symbols", "符号表"))
}

/// Symbol book: every letter and sign, grouped by the stage that first uses it.
pub fn symbols() -> String {
    let Some(sb) = need::<SymBook>("content/math/symbols.json") else { return skeleton() };
    let total: usize = sb.groups.iter().map(|g| g.items.len()).sum();
    let body: String = sb.groups.iter().enumerate().map(|(i, g)| {
        let id = format!("sym-{i}");
        let inner = if is_open(&id, i == 0) { format!(r#"<div class="tblw"><table class="sym">{}{}</table></div>"#, sym_head(), g.items.iter().map(sym_row).collect::<String>()) } else { String::new() };
        fold(&id, i == 0, "", &format!("{i:02}"), &esc(t(&g.title)), &format!("{} {}", g.items.len(), tr("symbols", "个符号")), || inner)
    }).collect();
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">α</span><div><a class="lbl b" href="#math">{}</a><h1>{}</h1></div></section>
<p class="lead rv">{total} {}</p>
<div class="row"><input class="search" id="symq" type="search" data-filter=".symr" data-openall placeholder="{}" aria-label="{}">{}<a class="chip" href="#math-fx">{} →</a></div>
<div class="folds">{body}</div>"##, tr("Math", "数学"), tr("Symbols", "符号表"),
        tr("letters and signs: what each one means, its unit and how to say it. Grouped by where you first meet it.", "个字母和记号：含义、单位和读法，按首次出现的阶段分组。"),
        tr("Search symbols", "搜索符号"), tr("Search symbols", "搜索符号"), fold_tools(), tr("Formula sheet", "公式表"))
}

pub fn stage(id: &str) -> String {
    let Some(mi) = need_mi() else { return skeleton() };
    let Some(st) = need_ms(id) else { return skeleton() };
    let pos = mi.stages.iter().position(|s| s.id == id).unwrap_or(0);
    set_last(&format!("math-{id}"), &format!("{} · {}", tr("Math", "数学"), crate::t1(&st.title)));
    let chips: String = st.topics.iter().enumerate().map(|(i, tp)| {
        let done = is_done(&format!("math/{}/{}", st.id, tp.id));
        format!(r#"<button class="chip{}" data-act="jump" data-id="tp-{}">{}. {}</button>"#, if done { " ok" } else { "" }, esc(&tp.id), i + 1, esc(t(&tp.title)))
    }).collect();
    let topics: String = st.topics.iter().enumerate().map(|(i, tp)| {
        let key = format!("math/{}/{}", st.id, tp.id);
        let done = is_done(&key);
        let body = || {
            let fx: String = tp.formulas.iter().filter_map(|f| st.fx.get(f)).map(|f| formula(f, &st.sx)).collect();
            let mistakes = if tp.mistakes.is_empty() { String::new() } else { format!(r#"<div class="warn"><span class="lbl o">{}</span><ul>{}</ul></div>"#, tr("Common mistakes", "常见错误"), tp.mistakes.iter().map(|m| format!("<li>{}</li>", esc(t(m)))).collect::<String>()) };
            let quiz: String = tp.quiz.iter().enumerate().map(|(qi, q)| format!(r#"<div class="mq"><p><b>{}.</b> {}</p><div class="mq-o">{}</div><p class="mq-x" hidden>{}</p></div>"#, qi + 1, esc(t(&q.prompt)),
                q.choices.iter().enumerate().map(|(ci, c)| format!(r#"<button data-act="mq" data-ok="{}"><span class="mono">{}</span>{}</button>"#, (ci == q.answer) as u8, (b'A' + ci as u8) as char, esc(t(c)))).collect::<String>(), esc(t(&q.explain)))).collect();
            let quizh = if quiz.is_empty() { String::new() } else { format!(r#"<div class="block"><span class="lbl">{}</span>{quiz}</div>"#, tr("Check yourself", "自测")) };
            let res: String = tp.resources.iter().filter(|r| r.url.starts_with("https://")).map(|r| format!(r#"<a href="{}" target="_blank" rel="noopener"><b>{}</b><em>{} ↗</em></a>"#, esc(&r.url), esc(&r.title), esc(&r.lang))).collect();
            let resh = if res.is_empty() { String::new() } else { format!(r#"<div class="block"><span class="lbl">{}</span><div class="res two">{res}</div></div>"#, tr("Go deeper", "延伸学习")) };
            format!(r#"<p>{explain}</p><div class="ctx"><span class="lbl">{whyl}</span><p>{why}</p></div>{fx}{mistakes}{quizh}{resh}
<div class="row"><button class="btn{cls}" data-act="done" data-k="{key}">{label}</button></div>"#,
                explain = esc(t(&tp.explain)), whyl = tr("Where an engineer uses it", "工程师在哪里用到它"), why = esc(t(&tp.why)),
                cls = if done { " ok" } else { "" }, label = if done { tr("Signed off ✓", "已完成 ✓") } else { tr("Sign off this topic", "完成这个主题") })
        };
        fold(&format!("tp-{}", esc(&tp.id)), i == 0, if done { "done" } else { "" }, &format!("{}", i + 1), &esc(t(&tp.title)),
            &format!("{} {}", tp.formulas.len(), tr("formulas", "条公式")), body)
    }).collect();
    let d = st.topics.iter().filter(|tp| is_done(&format!("math/{}/{}", st.id, tp.id))).count();
    let prev = if pos > 0 { format!(r##"<a class="btn ghost" href="#math-{}"><i>←</i> {}</a>"##, mi.stages[pos - 1].id, esc(t(&mi.stages[pos - 1].title))) } else { format!(r##"<a class="btn ghost" href="#math"><i>←</i> {}</a>"##, tr("All stages", "全部阶段")) };
    let next = mi.stages.get(pos + 1).map(|s| format!(r##"<a class="btn" href="#math-{}">{} <i>→</i></a>"##, s.id, esc(t(&s.title)))).unwrap_or_default();
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">{no:02}</span><div><a class="lbl b" href="#math">{trk} · {stl} {no:02}</a><h1>{title}</h1></div></section>
<p class="lead rv">{why}</p>
<div class="spec rv"><div><span class="lbl">{time}</span><b>{h0}–{h1} h</b></div><div><span class="lbl">{tl}</span><b>{n}</b></div><div><span class="lbl">{signed}</span><b>{d} / {n}</b></div></div>
<nav class="chips rv" aria-label="{tl}">{chips}</nav>{ft}
<div class="folds">{topics}</div><div class="row between">{prev}{next}</div>"##,
        no = pos, trk = tr("Math", "数学"), stl = tr("stage", "阶段"), title = esc(t(&st.title)), why = esc(t(&st.why)), time = tr("Study time", "学习时间"),
        h0 = st.hours_min, h1 = st.hours_max, tl = tr("Topics", "主题"), n = st.topics.len(), signed = tr("Signed off", "已完成"), ft = fold_tools())
}

/// A quiz choice was clicked: mark it, show the right answer and the explanation.
pub fn pick(el: &Element) {
    let Some(q) = el.closest(".mq").ok().flatten() else { return };
    if q.class_list().contains("answered") { return; }
    let _ = q.class_list().add_1("answered");
    let right = el.get_attribute("data-ok").as_deref() == Some("1");
    let _ = el.class_list().add_1(if right { "right" } else { "wrong" });
    if let Ok(Some(c)) = q.query_selector(r#"[data-ok="1"]"#) { let _ = c.class_list().add_1("right"); }
    if let Ok(Some(x)) = q.query_selector(".mq-x") { let _ = x.remove_attribute("hidden"); }
}
