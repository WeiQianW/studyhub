//! Mechatronics track: course notes by module, flashcards, quizzes and the formula sheet.
use crate::dom::esc;
use crate::*;
use web_sys::Element;

pub const IDX: &str = "content/mech/index.json";

#[derive(Clone, Default)]
pub struct CardRun { pub m: String, pub order: Vec<usize>, pub i: usize, pub unk: bool }
#[derive(Clone)]
pub struct QuizRun { pub m: String, pub items: Vec<usize>, pub cur: usize, pub picked: Vec<Option<usize>> }

fn shuffle(v: &mut [usize]) {
    for i in (1..v.len()).rev() { let j = (js_sys::Math::random() * (i + 1) as f64) as usize; v.swap(i, j.min(i)); }
}
fn mod_prog(ix: &MechIndex, m: &str) -> (usize, usize) {
    let ids: Vec<&MTopicMeta> = ix.topics.iter().filter(|tp| tp.module == m).collect();
    (ids.iter().filter(|tp| is_done(&format!("mech/{}", tp.id))).count(), ids.len())
}
fn head(no: &str, crumb: &str, href: &str, title: &str) -> String {
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">{no}</span><div><a class="lbl b" href="#{href}">{crumb}</a><h1>{title}</h1></div></section>"##)
}
fn mod_chips(ix: &MechIndex, route: &str, cur: &str, counts: &std::collections::HashMap<String, usize>) -> String {
    ix.order.iter().filter(|m| counts.get(*m).copied().unwrap_or(0) > 0).map(|m| format!(r##"<a class="chip{}" href="#{route}-{m}">{} <span class="mono">{}</span></a>"##,
        if m == cur { " on" } else { "" }, esc(ix.mods.get(m).map(|x| t(&x.name)).unwrap_or(m)), counts[m])).collect()
}

pub fn overview() -> String {
    let Some(ix) = need::<MechIndex>(IDX) else { return skeleton() };
    let (d, n) = mech_prog().unwrap_or((0, ix.topics.len()));
    let cards: usize = ix.nc.values().sum();
    let quiz: usize = ix.nq.values().sum();
    let mut body = String::new();
    for (pi, p) in ix.programs.iter().enumerate() {
        let (badge, cls) = match p.status.as_str() { "current" => (tr("Current", "进行中"), "o"), "next" => (tr("Next · AY2027", "下一阶段 · 2027 学年"), "b"), _ => (tr("Extra", "拓展"), "b") };
        let mut inner = String::new();
        if !t(&p.note).is_empty() { inner.push_str(&format!(r#"<p class="muted">{}</p>"#, esc(t(&p.note)))); }
        for term in &p.terms {
            let cardsh: String = term.mods.iter().enumerate().filter_map(|(i, m)| ix.mods.get(m).map(|mm| (i, m, mm))).map(|(i, m, mm)| {
                let (md, mn) = mod_prog(&ix, m);
                format!(r##"<a class="mcard rv" href="#mech-m-{m}" style="--i:{i}"><span class="corner"></span><div class="mcard-h"><span class="lbl b">{}</span><span class="mono">{mn} {}</span></div><h3>{}</h3>
<div class="mcard-f"><span class="meter"><i style="transform:scaleX({:.3})"></i></span><span class="mono {}">{md} / {mn}</span></div></a>"##,
                    esc(&mm.code), tr("topics", "个主题"), esc(t(&mm.name)), md as f64 / mn.max(1) as f64, if md == mn && mn > 0 { "ok" } else { "o" })
            }).collect();
            inner.push_str(&format!(r#"<span class="lbl">{}</span><div class="mgrid">{cardsh}</div>"#, esc(t(&term.name))));
        }
        body.push_str(&fold(&format!("prog-{pi}"), pi == 0, "", &format!("{:02}", pi + 1), &esc(t(&p.name)), &format!(r#"<span class="{cls}">{badge}</span> · {}"#, esc(t(&p.inst))), || inner));
    }
    format!(r##"{}
<p class="lead rv">{}</p>
<div class="spec rv"><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{d} / {n}</b></div></div>
<div class="tools rv"><a class="tool-c" href="#mech-cards"><span class="lbl b">{cards}</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#mech-quiz"><span class="lbl b">{quiz}</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#mech-fx"><span class="lbl b">52</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#mech-calc"><span class="lbl b">26</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#mech-lab"><span class="lbl b">9</span><b>{}</b><p>{}</p></a><a class="tool-c" href="#mech-lib"><span class="lbl b">224</span><b>{}</b><p>{}</p></a></div>
{}<div class="folds">{body}</div>"##,
        head("02", &format!("{} 02 · {}", tr("Track", "路线"), tr("core", "核心")), "home", tr("Mechatronics study hub", "机电一体化学习中心")),
        tr("Course notes organised by programme, semester and module. Every topic has short notes with diagrams, worked answers and a tap-to-reveal recap.", "课程笔记按课程、学期和模块整理。每个主题都有带图解的精简笔记、例题解答和点击显示的小结。"),
        tr("Modules", "模块"), ix.mods.len(), tr("Topics", "主题"), ix.topics.len(), tr("Signed off", "已完成"),
        tr("Flashcards", "抽认卡"), tr("Flip, mark what you know, shuffle.", "翻面、标记已掌握、随机顺序。"),
        tr("Quiz", "测验"), tr("Random sets with explanations.", "随机题组，附讲解。"),
        tr("Formula sheet", "公式表"), tr("Every symbol explained, grouped by subject.", "逐个符号讲解，按学科分组。"),
        tr("Calculators", "计算器"), tr("Check your answers with live results.", "实时结果，核对答案。"),
        tr("PLC lab", "PLC 实验室"), tr("Build and run ladder programs.", "编写并运行梯形图程序。"),
        tr("Library catalogue", "资料库书目"), tr("Electrical engineering textbooks by subject.", "按主题分类的电气工程教材。"),
        fold_tools())
}

pub fn module(m: &str) -> String {
    let Some(ix) = need::<MechIndex>(IDX) else { return skeleton() };
    let Some(mm) = ix.mods.get(m) else { return overview() };
    let (d, n) = mod_prog(&ix, m);
    let rows: String = ix.topics.iter().filter(|tp| tp.module == m).enumerate().map(|(i, tp)| {
        let done = is_done(&format!("mech/{}", tp.id));
        format!(r##"<a class="srow rv" href="#mech-t-{}" style="--i:{}"><span class="sno">{:02}</span><div><b>{}</b><p class="mono">{}</p></div><span></span><span class="mono {}">{}</span><span></span></a>"##,
            tp.id, i.min(12), i + 1, esc(t(&tp.title)), esc(&tp.wk), if done { "ok" } else { "muted" }, if done { tr("Signed off ✓", "已完成 ✓") } else { tr("Open", "打开") })
    }).collect();
    format!(r##"{}
<div class="spec rv"><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{n}</b></div><div><span class="lbl">{}</span><b>{d} / {n}</b></div></div>
<div class="row rv"><a class="btn ghost" href="#mech-cards-{m}">{} <span class="mono">{}</span></a><a class="btn ghost" href="#mech-quiz-{m}">{} <span class="mono">{}</span></a></div>
<div class="srows">{rows}</div>"##,
        head(&mm.code.chars().rev().take(2).collect::<String>().chars().rev().collect::<String>(), &format!("{} · {}", tr("Mechatronics", "机电一体化"), esc(&mm.code)), "mech", &esc(t(&mm.name))),
        tr("Module code", "模块代码"), esc(&mm.code), tr("Topics", "主题"), tr("Signed off", "已完成"),
        tr("Flashcards", "抽认卡"), ix.nc.get(m).copied().unwrap_or(0), tr("Quiz", "测验"), ix.nq.get(m).copied().unwrap_or(0))
}

/// Turn "The start button is ___." into a sentence with tap-to-reveal blanks.
fn recap_html(q: &str, a: &str) -> String {
    let parts: Vec<&str> = q.split("___").collect();
    let n = parts.len().saturating_sub(1);
    let answers: Vec<&str> = a.split(" · ").collect();
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        out.push_str(&esc(p));
        if i < n {
            let ans = if answers.len() == n { answers[i] } else { a };
            out.push_str(&format!(r#"<button class="blank" data-act="blank" data-a="{}">?</button>"#, esc(ans)));
        }
    }
    out
}

pub fn topic(id: &str) -> String {
    let Some(ix) = need::<MechIndex>(IDX) else { return skeleton() };
    let Some(tp) = need::<MTopic>(&format!("content/mech/t-{id}.json")) else { return skeleton() };
    let mm = ix.mods.get(&tp.module);
    let mname = mm.map(|m| crate::t1(&m.name)).unwrap_or("");
    set_last(&format!("mech-t-{id}"), &format!("{} · {} · {}", tr("Mechatronics", "机电一体化"), mname, crate::t1(&tp.title)));
    let key = format!("mech/{}", tp.id);
    let done = is_done(&key);
    let chips: String = tp.sections.iter().enumerate().map(|(i, s)| format!(r#"<button class="chip" data-act="jump" data-id="ms-{i}">{}. {}</button>"#, i + 1, esc(t(&s.h)))).collect();
    let extra = format!(r#"<span class="xtag">{}</span>"#, tr("Beyond the course notes", "课程笔记之外"));
    let secs: String = tp.sections.iter().enumerate().map(|(i, s)| fold(&format!("ms-{i}"), i < 2, "", &format!("{}", i + 1), &esc(t(&s.h)), if s.x { tr("extra", "拓展") } else { "" },
        || format!(r#"{}<div class="body">{}</div>"#, if s.x { extra.as_str() } else { "" }, crate::tb(&s.b, |x| x.to_string())))).collect();
    let terms = if tp.terms.is_empty() { String::new() } else { format!(r#"<section class="block rv"><span class="lbl">{}</span><div class="terms">{}</div></section>"#, tr("Key terms", "关键术语"),
        tp.terms.iter().map(|x| format!(r#"<span class="term">{} <i>{}</i></span>"#, esc(&x.0), esc(&x.1))).collect::<String>()) };
    let worked = if tp.worked.is_empty() { String::new() } else { format!(r#"<section class="block rv"><span class="lbl">{}</span><div>{}</div></section>"#, tr("Worked examples and exercise answers", "例题与练习解答"),
        tp.worked.iter().map(|w| format!(r#"<details class="qa"><summary>{}{}</summary><div class="sol">{}</div></details>"#, esc(t(&w.q)), if w.x { format!(r#" <span class="xw">{}</span>"#, tr("extra", "拓展")) } else { String::new() }, crate::tb(&w.s, |x| x.to_string()))).collect::<String>()) };
    let recap = if tp.recap.is_empty() { String::new() } else { format!(r#"<section class="block rv"><span class="lbl o">{}</span><ol class="recap">{}</ol></section>"#, tr("Recap: tap a blank to reveal", "小结：点击空格显示答案"),
        tp.recap.iter().map(|r| format!("<li>{}</li>", if crate::both() && !r.q.1.is_empty() { format!(r#"{}<span class="bz" lang="zh-Hans">{}</span>"#, recap_html(&r.q.0, &r.a.0), recap_html(&r.q.1, if r.a.1.is_empty() { &r.a.0 } else { &r.a.1 })) } else { recap_html(t(&r.q), t(&r.a)) })).collect::<String>()) };
    let sib: Vec<&MTopicMeta> = ix.topics.iter().filter(|x| x.module == tp.module).collect();
    let pos = sib.iter().position(|x| x.id == tp.id).unwrap_or(0);
    let prev = if pos > 0 { format!(r##"<a class="btn ghost" href="#mech-t-{}"><i>←</i> {}</a>"##, sib[pos - 1].id, esc(t(&sib[pos - 1].title))) } else { format!(r##"<a class="btn ghost" href="#mech-m-{}"><i>←</i> {}</a>"##, tp.module, esc(mname)) };
    let next = sib.get(pos + 1).map(|x| format!(r##"<a class="btn" href="#mech-t-{}">{} <i>→</i></a>"##, x.id, esc(t(&x.title)))).unwrap_or_default();
    format!(r##"{}
<div class="spec rv"><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{}</b></div><div><span class="lbl">{}</span><b>{} · {} · {}</b></div></div>
<nav class="chips rv">{chips}</nav>{}
<div class="folds reader">{secs}</div>{terms}{worked}{recap}
<section class="block rv">{}</section>
<div class="row"><button class="btn{}" data-act="done" data-k="{key}">{}</button></div>
<div class="row between">{prev}{next}</div>"##,
        head(&format!("{:02}", pos + 1), &format!("{} · {}", esc(mname), esc(&tp.wk)), &format!("mech-m-{}", tp.module), &esc(t(&tp.title))),
        tr("Module", "模块"), esc(mm.map(|m| m.code.as_str()).unwrap_or("")), tr("Where", "位置"), esc(&tp.wk),
        tr("In this topic", "本主题"), tp.sections.len(), tp.worked.len(), tp.recap.len(), fold_tools(), note_box(&key, tr("My notes and highlights", "我的笔记与高亮")),
        if done { " ok" } else { "" }, if done { tr("Signed off ✓", "已完成 ✓") } else { tr("Sign off this topic", "完成这个主题") })
}

pub fn cards(m: &str) -> String {
    let Some(ix) = need::<MechIndex>(IDX) else { return skeleton() };
    let m = if ix.mods.contains_key(m) { m.to_string() } else { ix.order.first().cloned().unwrap_or_default() };
    let Some(cs) = need::<Vec<Card>>(&format!("content/mech/cards-{m}.json")) else { return skeleton() };
    let known: Vec<bool> = cs.iter().map(|c| is_done(&format!("k/{}", c.id))).collect();
    let nk = known.iter().filter(|k| **k).count();
    let run = app(|a| {
        if a.mc.m != m {
            a.mc.m = m.clone();
            a.mc.order = (0..cs.len()).filter(|i| !a.mc.unk || !known[*i]).collect();
            a.mc.i = 0;
        }
        if a.mc.i >= a.mc.order.len() { a.mc.i = 0; }
        a.mc.clone()
    });
    let card = match run.order.get(run.i).and_then(|i| cs.get(*i).map(|c| (*i, c))) {
        Some((ci, c)) => {
            let tt = ix.topics.iter().find(|x| x.id == c.t).map(|x| t(&x.title)).unwrap_or("");
            let (front, back) = if c.term { (c.q.0.as_str(), c.a.0.as_str()) } else { (t(&c.q), t(&c.a)) };
            format!(r##"<div class="flash" data-act="mc-flip" tabindex="0" role="button" aria-label="{}"><div class="flash-in">
<div class="face"><div class="face-m"><span>{}</span><span>{} / {}</span></div><p class="fq">{}</p><span class="lbl">{}</span></div>
<div class="face back"><div class="face-m"><span>{}</span><span>{}</span></div><p class="fa">{}</p></div></div></div>
<div class="row center"><button class="btn ghost" data-act="mc-step" data-v="-1"><i>←</i></button><button class="btn ghost" data-act="mc-know" data-v="0" data-id="{id}">{}</button><button class="btn" data-act="mc-know" data-v="1" data-id="{id}">{}</button><button class="btn ghost" data-act="mc-step" data-v="1"><i>→</i></button></div>"##,
                tr("Flip card", "翻面"), esc(tt), run.i + 1, run.order.len(), esc(front), tr("Tap to flip", "点击翻面"),
                if c.term { tr("Term", "术语") } else { tr("Answer", "答案") }, if known[ci] { tr("known ✓", "已掌握 ✓") } else { "" }, esc(back),
                tr("Still learning", "还在学"), tr("I know this", "已掌握"), id = esc(&c.id))
        }
        None => format!(r#"<section class="panel pad"><h3>{}</h3><p class="muted">{}</p></section>"#, tr("Nothing left in this set", "这一组没有剩下的卡了"), tr("Every card here is marked as known. Turn the filter off to see them all.", "这里的卡都已标记为掌握。关闭筛选即可查看全部。")),
    };
    format!(r##"{}
<nav class="chips">{}</nav>
<div class="row"><button class="chip{}" data-act="mc-unk">{}</button><button class="chip" data-act="mc-shuf">{}</button><span class="mono o">{nk} / {} {}</span></div>
<span class="meter wide"><i style="transform:scaleX({:.3})"></i></span>
{card}"##, head("▮", tr("Mechatronics", "机电一体化"), "mech", tr("Flashcards", "抽认卡")), mod_chips(&ix, "mech-cards", &m, &ix.nc),
        if run.unk { " on" } else { "" }, tr("Only cards I'm still learning", "只看还在学的卡"), tr("Shuffle", "随机顺序"), cs.len(), tr("known", "已掌握"), nk as f64 / cs.len().max(1) as f64)
}

fn new_quiz(m: &str, total: usize, n: usize) {
    let mut ids: Vec<usize> = (0..total).collect();
    shuffle(&mut ids);
    ids.truncate(n.min(total));
    let k = ids.len();
    app(|a| a.mq = Some(QuizRun { m: m.to_string(), items: ids, cur: 0, picked: vec![None; k] }));
}

pub fn quiz(m: &str) -> String {
    let Some(ix) = need::<MechIndex>(IDX) else { return skeleton() };
    let m = if ix.nq.get(m).copied().unwrap_or(0) > 0 { m.to_string() } else { ix.order.iter().find(|x| ix.nq.get(*x).copied().unwrap_or(0) > 0).cloned().unwrap_or_default() };
    let Some(qs) = need::<Vec<MQ>>(&format!("content/mech/quiz-{m}.json")) else { return skeleton() };
    if app(|a| a.mq.as_ref().map(|q| q.m != m).unwrap_or(true)) { new_quiz(&m, qs.len(), 10); }
    let run = app(|a| a.mq.clone()).unwrap();
    let sizes: String = [5usize, 10, 20].iter().map(|n| format!(r#"<button class="chip" data-act="q-new" data-n="{n}">{n} {}</button>"#, tr("questions", "题"))).collect();
    let body = if run.cur >= run.items.len() {
        let right = run.items.iter().zip(&run.picked).filter(|(i, p)| **p == Some(qs[**i].a)).count();
        let review: String = run.items.iter().zip(&run.picked).filter(|(i, p)| **p != Some(qs[**i].a)).map(|(i, _)| {
            let q = &qs[*i];
            format!(r##"<li><b>{}</b><p class="ans">{}</p><p class="muted">{}</p><a class="lbl b" href="#mech-t-{}">{} →</a></li>"##, esc(t(&q.q)), esc(q.o.get(q.a).map(t).unwrap_or("")), esc(t(&q.x)), q.t, tr("Review the topic", "复习这个主题"))
        }).collect();
        format!(r#"<section class="panel pad score"><span class="lbl">{}</span><div class="row">{}<div><div class="count big" style="--n:{right}"></div><span class="mono">/ {}</span></div></div>{}<div class="row"><button class="btn" data-act="q-new" data-n="{}">{}</button></div></section>"#,
            tr("Result", "结果"), ring(pct(right, run.items.len())), run.items.len(),
            if review.is_empty() { format!("<p>{}</p>", tr("All correct.", "全部正确。")) } else { format!(r#"<span class="lbl o">{}</span><ol class="review">{review}</ol>"#, tr("Go over these", "再看看这些")) },
            run.items.len(), tr("Try another set", "再来一组"))
    } else {
        let q = &qs[run.items[run.cur]];
        let picked = run.picked[run.cur];
        let tt = ix.topics.iter().find(|x| x.id == q.t).map(|x| t(&x.title)).unwrap_or("");
        let opts: String = q.o.iter().enumerate().map(|(i, o)| {
            let cls = match picked { Some(_) if i == q.a => " right", Some(p) if i == p => " wrong", _ => "" };
            format!(r#"<button class="{}" data-act="q-pick" data-c="{i}"{}><span class="mono">{}</span>{}</button>"#, cls.trim(), if picked.is_some() { " disabled" } else { "" }, (b'A' + i as u8) as char, esc(t(o)))
        }).collect();
        let after = match picked {
            Some(p) => format!(r#"<p class="mq-x"><b>{}</b> {}</p><div class="row"><button class="btn" data-act="q-next">{} <i>→</i></button></div>"#,
                if p == q.a { tr("Correct.", "正确。") } else { tr("Not quite.", "不对。") }, esc(t(&q.x)), if run.cur + 1 == run.items.len() { tr("See result", "查看结果") } else { tr("Next question", "下一题") }),
            None => String::new(),
        };
        format!(r#"<section class="panel pad quiz"><div class="face-m"><span>{} {} / {}</span><span>{}</span></div><span class="meter wide"><i style="transform:scaleX({:.3})"></i></span>{}<h3>{}</h3><div class="mq{}"><div class="mq-o">{opts}</div></div>{after}</section>"#,
            tr("Question", "第"), run.cur + 1, run.items.len(), esc(tt), run.cur as f64 / run.items.len().max(1) as f64,
            q.fig.as_ref().map(|f| format!(r#"<div class="qfig body">{f}</div>"#)).unwrap_or_default(), esc(t(&q.q)), if picked.is_some() { " answered" } else { "" })
    };
    format!(r##"{}<nav class="chips">{}</nav><div class="row">{sizes}</div>{body}"##, head("?", tr("Mechatronics", "机电一体化"), "mech", tr("Quiz", "测验")), mod_chips(&ix, "mech-quiz", &m, &ix.nq))
}

pub fn fx() -> String {
    let Some(gs) = need::<Vec<FxGroup>>("content/mech/fx.json") else { return skeleton() };
    let body: String = gs.iter().enumerate().map(|(gi, g)| {
        let items = || g.items.iter().map(|f| {
            let syms: String = f.syms.iter().map(|s| format!("<tr><td>{}</td><td>{}</td><td class=\"mono\">{}</td></tr>", s.0, esc(t(&s.1)), esc(&s.2))).collect();
            let tips: String = f.tips.iter().map(|x| format!("<li>{}</li>", esc(t(x)))).collect();
            let html = &crate::tb(&f.html, |x| x.to_string());
            format!(r##"<details class="fxrow fxr" data-s="{}"><summary><b>{}</b><div class="body">{html}</div></summary>
<div class="fxbody"><div class="tblw"><table class="sym"><tr><th>{}</th><th>{}</th><th>{}</th></tr>{syms}</table></div><p>{}</p><pre class="fxex">{}</pre><ul>{tips}</ul>{}</div></details>"##,
                esc(&format!("{} {} {}", f.title.0, f.title.1, f.why.0).to_lowercase()), esc(t(&f.title)), tr("Symbol", "符号"), tr("Meaning", "含义"), tr("Unit", "单位"), esc(t(&f.why)), esc(t(&f.ex)),
                f.topic.as_ref().map(|tp| format!(r##"<a class="lbl b" href="#mech-t-{tp}">{} →</a>"##, tr("Open the topic notes", "打开主题笔记"))).unwrap_or_default())
        }).collect::<String>();
        fold(&format!("mfx-{gi}"), gi == 0, "", &format!("{:02}", gi + 1), &esc(t(&g.g)), &format!("{} {}", g.items.len(), tr("formulas", "条公式")), items)
    }).collect();
    format!(r##"{}<p class="lead rv">{}</p>
<div class="row"><input class="search" id="mfxq" type="search" data-filter=".fxr" data-openall placeholder="{}" aria-label="{}">{}</div><div class="folds">{body}</div>"##,
        head("ƒ", tr("Mechatronics", "机电一体化"), "mech", tr("Formula sheet", "公式表")),
        tr("Grouped by subject. Open a row to see what every symbol means, a worked example and the usual mistakes.", "按学科分组。展开任一行可查看每个符号的含义、例题和常见错误。"),
        tr("Search formulas", "搜索公式"), tr("Search formulas", "搜索公式"), fold_tools())
}

pub fn click(act: &str, el: &Element) {
    let at = |k: &str| el.get_attribute(k).unwrap_or_default();
    match act {
        "mc-flip" => { let _ = el.class_list().toggle("flipped"); }
        "mc-step" => { let fwd = at("data-v") == "1"; app(|a| { let n = a.mc.order.len().max(1); a.mc.i = if fwd { (a.mc.i + 1) % n } else { (a.mc.i + n - 1) % n }; }); render(false); }
        "mc-know" => {
            let k = format!("k/{}", at("data-id"));
            let know = at("data-v") == "1";
            app(|a| { if know { a.done.insert(k); } else { a.done.remove(&k); } let n = a.mc.order.len().max(1); a.mc.i = (a.mc.i + 1) % n; });
            store::save();
            render(false);
        }
        "mc-shuf" => { app(|a| { shuffle(&mut a.mc.order); a.mc.i = 0; }); render(false); }
        "mc-unk" => { app(|a| { a.mc.unk = !a.mc.unk; a.mc.m.clear(); }); render(false); }
        "q-new" => {
            let n: usize = at("data-n").parse().unwrap_or(10);
            let m = app(|a| a.mq.as_ref().map(|q| q.m.clone()).unwrap_or_default());
            if let Some(qs) = need::<Vec<MQ>>(&format!("content/mech/quiz-{m}.json")) { new_quiz(&m, qs.len(), n); render(false); }
        }
        "q-pick" => { let c: usize = at("data-c").parse().unwrap_or(0); app(|a| if let Some(q) = a.mq.as_mut() { if let Some(p) = q.picked.get_mut(q.cur) { if p.is_none() { *p = Some(c); } } }); render(false); }
        "q-next" => { app(|a| if let Some(q) = a.mq.as_mut() { q.cur += 1; }); render(false); }
        _ => {}
    }
}
