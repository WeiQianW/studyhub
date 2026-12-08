//! Computer Vision track: overview, nine stages, notes and resources.
use crate::dom::esc;
use crate::*;
use web_sys::Element;

fn code(tab: &str, src: &str) -> String {
    let lines: String = src.split('\n').map(|l| format!("<span>{}</span>", esc(l))).collect();
    format!(r#"<figure class="fig listing"><figcaption class="tab">{}</figcaption><pre class="code">{lines}</pre></figure>"#, esc(tab))
}
/// Lesson maths carries both languages as `@@english|chinese@@`; keep the one in use.
fn math_html(m: &str) -> String {
    let mut out = String::new();
    let mut rest = m;
    while let Some(a) = rest.find("@@") {
        out.push_str(&rest[..a]);
        let tail = &rest[a + 2..];
        let Some(b) = tail.find("@@") else { rest = ""; break };
        let pair = &tail[..b];
        let (en, zh_) = pair.split_once('|').unwrap_or((pair, pair));
        out.push_str(if zh() { zh_ } else { en });
        rest = &tail[b + 2..];
    }
    out.push_str(rest);
    out
}
fn res_rows(cv: &Cv, keys: &[String]) -> String {
    let rows: String = keys.iter().filter_map(|k| cv.res.get(k)).map(|r| format!(
        r#"<a href="{}" target="_blank" rel="noopener"><b>{}</b><span>{}</span><em>{} ↗</em></a>"#, esc(&r.url), esc(&r.name), esc(t(&r.note)), esc(&r.src))).collect();
    format!(r#"<div class="res">{rows}</div>"#)
}
fn stage_count(s: &CvStage) -> (usize, usize) {
    (s.lessons.iter().filter(|l| is_done(&format!("cv/{}", l.id))).count(), s.lessons.len())
}

fn pixel_grid() -> String {
    let mut h = String::new();
    for y in 0..8i32 {
        for x in 0..16i32 {
            let mut v = 24 + x * 6;
            let dd = (((x as f64) - 10.5).powi(2) + ((y as f64) - 3.5).powi(2)).sqrt();
            if dd < 3.1 { v = 236 } else if dd < 3.9 { v = 150 }
            if x > 1 && x < 5 && y > 4 { v = 96 }
            h.push_str(&format!(r#"<button data-act="px" data-y="{y}" data-x="{x}" data-v="{v}" style="background:rgb({v},{v},{v});color:{}">{v}</button>"#, if v > 128 { "#000" } else { "#fff" }));
        }
    }
    h
}
pub fn flip(el: &Element) {
    let v: i32 = el.get_attribute("data-v").and_then(|v| v.parse().ok()).unwrap_or(0);
    let n = if v < 128 { 255 } else { 0 };
    let _ = el.set_attribute("data-v", &n.to_string());
    el.set_text_content(Some(&n.to_string()));
    let _ = el.set_attribute("style", &format!("background:rgb({n},{n},{n});color:{}", if n > 128 { "#000" } else { "#fff" }));
    set_html("px-out", &format!("img[{}, {}] = {n}", el.get_attribute("data-y").unwrap_or_default(), el.get_attribute("data-x").unwrap_or_default()));
}

pub fn overview() -> String {
    let Some(cv) = need_cv() else { return skeleton() };
    let rows: String = cv.stages.iter().enumerate().map(|(i, s)| {
        let (d, n) = stage_count(s);
        format!(r##"<a class="srow rv" href="#cv-s{}" style="--i:{i}"><span class="sno">{:02}</span><div><b>{}</b><p>{}</p></div><span class="mono hide-s">{}</span><span class="mono {}">{d} / {n}</span><span class="meter"><i style="transform:scaleX({:.3})"></i></span></a>"##,
            s.n, s.n, esc(t(&s.t)), esc(t(&s.goal)), esc(t(&s.time)), if d == n { "ok" } else { "o" }, d as f64 / n.max(1) as f64)
    }).collect();
    let total: usize = cv.stages.iter().map(|s| s.lessons.len()).sum();
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">03</span><div><span class="lbl b">{trk} 03 · {spec}</span><h1>{title}</h1></div></section>
<h2 class="thesis rv">{th1} <em>{th2}</em>{th3}</h2>
<figure class="fig rv"><figcaption class="tab">{fig0}</figcaption><div class="px">{grid}</div><p class="cap2"><span>{figcap}</span><b id="px-out">img[3, 10] = 236</b></p></figure>
<p class="lead rv">{lead}</p>
<div class="spec rv"><div><span class="lbl">{dur}</span><b>{total_t}</b></div><div><span class="lbl">{les}</span><b>{total}</b></div><div><span class="lbl">{more}</span><b><a href="#cv-notes">{notes}</a> · <a href="#cv-res">{resl}</a></b></div></div>
<section class="block rv"><span class="lbl">{how}</span><ol class="plain"><li>{h1}</li><li>{h2}</li><li>{h3}</li><li>{h4}</li></ol></section>
<section class="block"><div class="sec-h rv"><span class="lbl">{cont}</span><h2>{stages}</h2></div><div class="srows">{rows}</div></section>
<div class="row"><a class="btn" href="#cv-s0">{start} <i>→</i></a></div>"##,
        trk = tr("Track", "路线"), spec = tr("specialisation", "专项"), title = tr("Computer vision roadmap", "计算机视觉学习路线"),
        th1 = tr("A camera only gives you", "相机给你的只有"), th2 = tr("numbers", "数字"), th3 = tr(". Learn to read them by hand.", "。亲手学会读懂它们。"),
        fig0 = tr("Fig. 0 · click a pixel to flip it", "图 0 · 点击像素可翻转"), grid = pixel_grid(),
        figcap = tr("An 8 by 16 image as the computer stores it.", "计算机实际存储的 8×16 图像。"),
        lead = tr("Nine stages that take you from a blank Python file to vision that guides an industrial arm, a quadruped or a humanoid. Every stage has the maths, code you type by hand, a note on where each fragment goes, a fully assembled program, and a project.",
                  "九个阶段，带你从空白 Python 文件走到用视觉引导工业机械臂、四足或人形机器人。每个阶段都有数学、亲手敲的代码、每个片段该放在哪里的说明、一份完整组装好的程序，以及一个项目。"),
        dur = tr("Duration", "时长"), total_t = tr("About 6 to 7 months at 5 to 6 hours a week", "每周 5–6 小时，约 6–7 个月"),
        les = tr("Lessons", "课数"), more = tr("Also here", "另见"), notes = tr("My notes", "我的笔记"), resl = tr("All resources", "全部资源"),
        how = tr("How each lesson works", "每一课怎么学"),
        h1 = tr("Read why it matters and the formula.", "读“为什么重要”和公式。"), h2 = tr("Type the code. Predict the output before you run it.", "把代码敲出来，运行前先预测输出。"),
        h3 = tr("Do the orange task with the reference hidden.", "遮住参考，完成橙色任务。"), h4 = tr("Sign off the lesson only when you can rewrite it from a blank file.", "只有能在空白文件里重写时才签核。"),
        cont = tr("Contents", "目录"), stages = tr("Stages", "阶段"), start = tr("Start stage 0", "从阶段 0 开始"))
}

pub fn stage(n: usize) -> String {
    let Some(cv) = need_cv() else { return skeleton() };
    let Some(s) = cv.stages.get(n) else { return overview() };
    set_last(&format!("cv-s{n}"), &format!("{} · {} {:02} · {}", tr("Computer vision", "计算机视觉"), tr("stage", "阶段"), n, crate::t1(&s.t)));
    let (d, total) = stage_count(s);
    let lessons: String = s.lessons.iter().enumerate().map(|(j, l)| {
        let no = format!("{}.{}", n, j + 1);
        let key = format!("cv/{}", l.id);
        let done = is_done(&key);
        let body = || {
            let mut b = format!(r#"<p>{}</p>"#, esc(t(&l.why)));
            if let Some(list) = &l.list { b.push_str(&format!("<ol>{}</ol>", list.iter().map(|x| format!("<li>{}</li>", esc(t(x)))).collect::<String>())); }
            if let Some(m) = &l.math { b.push_str(&format!(r#"<figure class="fig"><figcaption class="tab">{} {no}</figcaption><div class="eq">{}</div></figure>"#, tr("Eq", "公式"), math_html(m))); }
            if let Some(k) = &l.demo { b.push_str(&demos::html(k)); }
            if let Some(c) = &l.ctx { b.push_str(&format!(r#"<div class="ctx"><span class="lbl">{}</span><p>{}</p></div>"#, tr("Where this goes", "这段代码放在哪里"), esc(t(c)))); }
            if let Some(c) = &l.code { b.push_str(&code(&format!("{} {no} · {} · {}", tr("Listing", "代码清单"), l.lang.as_deref().unwrap_or(""), tr("type this yourself", "自己敲一遍")), c)); }
            if let Some(k) = &l.task { b.push_str(&format!(r#"<div class="task"><div><span class="lbl o">{}</span><p>{}</p></div></div>"#, tr("Now without looking", "现在不看参考"), esc(t(k)))); }
            b.push_str(&note_box(&key, tr("My notes", "我的笔记")));
            format!(r#"<label class="sign row"><input type="checkbox" data-sign="{key}"{}><span>{}</span></label>{b}"#, if done { " checked" } else { "" }, tr("Sign off this lesson", "签核这一课"))
        };
        fold(&format!("cvl-{}", l.id), j == 0, if done { "done" } else { "" }, &no, &esc(t(&l.t)), l.lang.as_deref().unwrap_or(""), body)
    }).collect();
    let asm = s.asm.as_ref().map(|a| format!(r#"<section class="asm rv"><span class="lbl b">{} {:02}</span><h3>{}</h3><ol>{}</ol>{}</section>"#,
        tr("Assembly", "组装"), n, tr("How the code in this stage combines", "本阶段的代码如何合并"),
        a.steps.iter().map(|x| format!("<li>{}</li>", esc(t(x)))).collect::<String>(), code(&format!("{} {:02} · {}", tr("Assembly", "组装"), n, a.lang), &a.code))).unwrap_or_default();
    let project = s.project.as_ref().map(|p| format!(r#"<section class="project rv"><span class="lbl o">{}</span><p>{}</p></section>"#, tr("Stage project", "阶段项目"), esc(t(p)))).unwrap_or_default();
    let quiz: String = s.quiz.iter().map(|q| format!("<details class=\"qa\"><summary>{}</summary><p>{}</p></details>", esc(t(&q.q)), esc(t(&q.a)))).collect();
    let prev = if n > 0 { format!(r##"<a class="btn ghost" href="#cv-s{}"><i>←</i> {:02} {}</a>"##, n - 1, n - 1, tr("Previous", "上一阶段")) } else { r##"<a class="btn ghost" href="#cv"><i>←</i> "##.to_string() + tr("Overview", "总览") + "</a>" };
    let next = if n + 1 < cv.stages.len() { format!(r##"<a class="btn" href="#cv-s{}">{} {:02} <i>→</i></a>"##, n + 1, tr("Next stage", "下一阶段"), n + 1) } else { String::new() };
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">{n:02}</span><div><a class="lbl b" href="#cv">{trk} · {st} {n:02}</a><h1>{title}</h1></div></section>
<p class="lead rv">{goal}</p>
<div class="spec rv"><div><span class="lbl">{dur}</span><b>{time}</b></div><div><span class="lbl">{les}</span><b>{total}</b></div><div><span class="lbl">{signed}</span><b>{d} / {total}</b></div></div>
{ft}<div class="folds">{lessons}</div><div class="col">{asm}{project}
<section class="block rv">{snote}</section>
<section class="block rv"><span class="lbl">{chk}</span><div>{quiz}</div></section>
<section class="block rv"><span class="lbl">{read}</span>{res}</section>
<div class="row between">{prev}{next}</div></div>"##,
        trk = tr("Computer vision", "计算机视觉"), st = tr("stage", "阶段"), title = esc(t(&s.t)), goal = esc(t(&s.goal)),
        dur = tr("Duration", "时长"), time = esc(t(&s.time)), les = tr("Lessons", "课数"), signed = tr("Signed off", "已签核"),
        snote = note_box(&format!("cv/{}", s.id), tr("Notes for this stage", "本阶段笔记")),
        ft = fold_tools(), chk = tr("Checkpoint: answer first, then open", "自测：先回答，再展开"), read = tr("Resources for this stage", "本阶段资源"), res = res_rows(&cv, &s.res))
}

pub fn resources() -> String {
    let Some(cv) = need_cv() else { return skeleton() };
    let body: String = cv.stages.iter().map(|s| format!(r#"<section class="block rv"><span class="lbl">{} {:02} · {}</span>{}</section>"#, tr("Stage", "阶段"), s.n, esc(t(&s.t)), res_rows(&cv, &s.res))).collect();
    format!(r##"<section class="shead"><div><a class="lbl b" href="#cv">{}</a><h1>{}</h1></div></section>{body}"##, tr("Computer vision", "计算机视觉"), tr("All resources", "全部资源"))
}

pub fn notes() -> String {
    let Some(cv) = need_cv() else { return skeleton() };
    let notes = app(|a| a.notes.clone());
    let mut body = String::new();
    for s in &cv.stages {
        let mut rows = vec![(format!("cv_{}", s.id), tr("Notes for this stage", "本阶段笔记").to_string())];
        rows.extend(s.lessons.iter().enumerate().map(|(j, l)| (format!("cv_{}", l.id), format!("{}.{} {}", s.n, j + 1, t(&l.t)))));
        let rows: String = rows.iter().filter_map(|(k, label)| notes.get(k).filter(|v| !v.trim().is_empty()).map(|v| format!(r#"<div><b>{}</b><p class="pre">{}</p></div>"#, esc(label), esc(v)))).collect();
        if !rows.is_empty() { body.push_str(&format!(r##"<section class="block rv"><a class="lbl b" href="#cv-s{}">{} {:02} · {}</a>{rows}</section>"##, s.n, tr("Stage", "阶段"), s.n, esc(t(&s.t)))); }
    }
    if body.is_empty() { body = format!(r#"<p class="lead">{}</p>"#, tr("No notes yet. Each lesson has a notes box.", "还没有笔记。每一课都有笔记框。")); }
    format!(r##"<section class="shead"><div><a class="lbl b" href="#cv">{}</a><h1>{}</h1></div></section>{body}"##, tr("Computer vision", "计算机视觉"), tr("My notes", "我的笔记"))
}
