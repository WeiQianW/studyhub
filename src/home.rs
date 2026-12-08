//! Home page: hero drawing, live counts, the three tracks and the continue card.
use crate::dom::esc;
use crate::*;

const HERO: &str = r##"<svg class="hero-fig" viewBox="0 0 520 380" role="img" aria-label="Blueprint drawing: a sine wave, a two-link robot arm with a gear, and a camera detection box">
<rect class="draw" pathLength="1" x="6" y="6" width="508" height="368" fill="none"/>
<g class="tick"><path d="M6 40h14M6 340h14M500 40h14M500 340h14M40 6v14M480 6v14M40 360v14M480 360v14"/></g>
<text x="20" y="28" class="cap">FIG. 1 · SHEET 1 / 4</text><text x="500" y="28" class="cap" text-anchor="end">SCALE 1 : 1</text>
<g class="wave"><path class="axis" d="M30 96h460"/><path class="sig" d="M30 96 q20 -44 40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t40 0 t20 0"/><text x="30" y="60" class="cap">y = A sin(ωt + φ)</text></g>
<g class="dim"><path class="draw" pathLength="1" d="M110 338h170"/><path d="M110 331v14M280 331v14"/><text x="195" y="358" class="cap" text-anchor="middle">L₁ + L₂ = 240</text></g>
<g class="gear"><circle cx="410" cy="286" r="38"/><circle cx="410" cy="286" r="48" class="teeth"/><circle cx="410" cy="286" r="8"/></g>
<g class="gear g2"><circle cx="474" cy="232" r="18"/><circle cx="474" cy="232" r="25" class="teeth"/><circle cx="474" cy="232" r="5"/></g>
<path class="base" d="M84 322h72l-12-22H96z"/>
<g class="arm1"><path class="link" d="M120 300L120 200"/><circle class="joint" cx="120" cy="300" r="9"/>
  <g class="arm2"><path class="link" d="M120 200L210 160"/><circle class="joint" cx="120" cy="200" r="7"/>
    <g class="grip"><path d="M210 160l14-12M210 160l16 4"/><circle class="joint" cx="210" cy="160" r="5"/></g></g></g>
<g class="tgt"><g class="part"><path d="M306 176l16-9 16 9v18l-16 9-16-9z"/><circle cx="322" cy="185" r="6"/></g>
<g class="det"><path d="M288 152h16M288 152v16M356 152h-16M356 152v16M288 218h16M288 218v-16M356 218h-16M356 218v-16"/><text x="288" y="144" class="cap o">nut 0.97</text><path class="scan" d="M290 156h64"/></g></g>
<text x="500" y="358" class="cap hint" text-anchor="end">MOVE THE POINTER HERE</text>
</svg>"##;

fn reference(route: &str, tag: &str, title: &str, body: &str, samples: [String; 3], i: usize) -> String {
    format!(r##"<a class="ref rv" href="#{route}" style="--i:{i}"><span class="corner"></span><span class="lbl b">{tag}</span><h3>{title}</h3>
<div class="ref-eq">{}{}{}</div><p>{body}</p><span class="go">{} <i>→</i></span></a>"##,
        format!(r#"<div class="eq-s" style="--k:0">{}</div>"#, samples[0]), format!(r#"<div class="eq-s" style="--k:1">{}</div>"#, samples[1]),
        format!(r#"<div class="eq-s" style="--k:2">{}</div>"#, samples[2]), tr("Open", "打开"))
}

fn stat(n: usize, label: &str, i: usize) -> String {
    format!(r#"<div class="stat rv" style="--i:{i}"><b class="count" style="--n:{n}"></b><span class="lbl">{label}</span></div>"#)
}

fn track(no: &str, route: &str, tag: &str, title: &str, body: &str, meta: &str, prog: Option<(usize, usize)>, i: usize) -> String {
    let (ringh, line) = match prog {
        Some((d, n)) => (ring(pct(d, n)), format!("{d} / {n} {}", tr("signed off", "已完成"))),
        None => (ring(0), tr("Content moving in", "内容迁移中").to_string()),
    };
    format!(r##"<a class="track rv" href="#{route}" style="--i:{i}"><span class="corner"></span>
<div class="track-h"><div><span class="lbl b">{tr0} {no} · {tag}</span><h3>{title}</h3></div>{ringh}</div>
<p>{body}</p><div class="track-f"><span class="mono">{meta}</span><span class="mono o">{line}</span></div>
<span class="go">{open} <i>→</i></span></a>"##, tr0 = tr("Track", "路线"), open = tr("Open track", "打开路线"))
}

pub fn view() -> String {
    let man = need_man();
    let cvp = cv_prog();
    let mp = math_prog();
    let lessons = man.as_ref().map(|m| m.cv.len()).unwrap_or(32);
    let topics = man.as_ref().map(|m| m.math.len() + m.mech.len()).unwrap_or(319);
    let stages = man.as_ref().map(|m| m.cv_stages + m.math_stages).unwrap_or(24) + 7;
    let cont = match app(|a| a.last.clone()) {
        Some((r, title)) => format!(r##"<a class="cont rv" href="#{}"><div><span class="lbl">{}</span><b>{}</b></div><span class="btn">{} <i>→</i></span></a>"##,
            esc(&r), tr("Continue where you left off", "从上次的位置继续"), esc(&title), tr("Resume", "继续")),
        None => String::new(),
    };
    format!(r##"
<section class="hero">
  <div class="hero-t">
    <span class="lbl b rv">DWG LH-01 · {sheet}</span>
    <h1 class="rv" style="--i:1">{h1a} <em>{h1b}</em></h1>
    <p class="lead rv" style="--i:2">{lead}</p>
    <div class="row rv" style="--i:3"><a class="btn" href="#math">{cta1} <i>→</i></a><a class="btn ghost" href="#cv">{cta2}</a><button class="btn ghost" data-act="search">{cta3} <kbd>/</kbd></button></div>
  </div>
  <div class="hero-f rv" style="--i:2">{HERO}</div>
</section>
<div class="ticker" aria-hidden="true"><div>{tick}{tick}</div></div>
<section class="stats">{s0}{s1}{s2}{s3}</section>
{cont}
<section class="block"><div class="sec-h rv"><span class="lbl">{sec}</span><h2>{sech}</h2></div>
<div class="tracks">{t1}{t2}{t3}</div></section>
<section class="block"><div class="sec-h rv"><span class="lbl">{refl}</span><h2>{refh}</h2></div>
<div class="refs">{r1}{r2}{r3}</div></section>
<section class="block"><div class="sec-h rv"><span class="lbl">{how}</span><h2>{howh}</h2></div>
<div class="spec rv"><div><span class="lbl">{k1}</span><b>Rust → WebAssembly</b><p>{v1}</p></div><div><span class="lbl">{k2}</span><b>{b2}</b><p>{v2}</p></div><div><span class="lbl">{k3}</span><b>{b3}</b><p>{v3}</p></div></div></section>"##,
        sheet = tr("three tracks, one bench", "三条路线，一个工作台"),
        h1a = crate::tr1("From fixing algebra to", "从补好代数，到"), h1b = crate::tr1("guiding a robot with a camera.", "用相机引导机器人。"),
        lead = tr("Notes, worked examples, quizzes and live demos for maths, mechatronics and computer vision. Every page comes in English and 中文, and your progress follows your account.",
                  "数学、机电一体化与计算机视觉的笔记、例题、测验和交互演示。每一页都有英文和中文，学习进度跟随你的账户。"),
        cta1 = tr("Start with math", "从数学开始"), cta2 = tr("Computer vision", "计算机视觉"), cta3 = tr("Search", "搜索"),
        s0 = stat(stages, tr("stages and modules", "个阶段与模块"), 0), s1 = stat(lessons + topics, tr("lessons and topics", "节课与主题"), 1),
        s2 = stat(418, tr("formulas explained", "条公式讲解"), 2), s3 = stat(533, tr("symbols defined", "个符号释义"), 3),
        sec = tr("Section A", "A 区"), sech = tr("Pick a track", "选择路线"),
        t1 = track("01", "math", tr("foundations", "基础"), tr("Math", "数学"),
            tr("Algebra repair through calculus, Laplace and the maths behind robotics, then physics, mechanics, thermofluids and electrical.", "从代数补强到微积分、拉普拉斯和机器人数学，再到物理、力学、热流体和电学。"),
            tr("15 stages · 366 formulas", "15 个阶段 · 366 条公式"), mp.or(Some((0, topics))), 0),
        t2 = track("02", "mech", tr("core", "核心"), tr("Mechatronics", "机电一体化"),
            tr("Course notes with diagrams and worked answers, flashcards, quizzes, 26 calculators, a formula sheet and a PLC ladder-logic lab.", "带图解和例题解答的课程笔记、抽认卡、测验、26 个计算器、公式表和 PLC 梯形图实验室。"),
            tr("7 modules · 201 topics · 2,509 cards", "7 个模块 · 201 个主题 · 2509 张卡"), mech_prog(), 1),
        t3 = track("03", "cv", tr("specialisation", "专项"), tr("Computer vision", "计算机视觉"),
            tr("Nine stages from a blank Python file to vision that guides an industrial arm, a quadruped or a humanoid.", "九个阶段，从空白 Python 文件到引导工业机械臂、四足或人形机器人的视觉。"),
            tr("9 stages · hand-typed code", "9 个阶段 · 手敲代码"), cvp.or(Some((0, lessons))), 2),
        tick = "<span>∑ CONVOLUTION</span><span>τ = F · r</span><span>LAPLACE</span><span>PID LOOP</span><span>V = I · R</span><span>PINHOLE MODEL</span><span>PLC LADDER</span><span>∂L/∂w</span><span>STAR / DELTA</span><span>KINEMATICS</span><span>IoU</span><span>BERNOULLI</span>",
        refl = tr("Section B", "B 区"), refh = tr("Formulas and symbols", "公式与符号"),
        r1 = reference("math-fx", tr("366 formulas · Math", "366 条公式 · 数学"), tr("Math formula sheet", "数学公式表"),
            tr("Every formula grouped by stage and topic, with each symbol defined and a worked example.", "全部公式按阶段和主题分组，逐个符号释义，并配例题。"),
            [tex(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", true), tex(r"F(s) = \int_0^\infty f(t)\,e^{-st}\,dt", true), tex(r"\frac{d}{dx}\,x^n = n\,x^{n-1}", true)], 0),
        r2 = reference("mech-fx", tr("52 formulas · Mechatronics", "52 条公式 · 机电一体化"), tr("Mechatronics formula sheet", "机电公式表"),
            tr("Grouped by subject: three-phase, motors, drives, PLC, pneumatics, robotics and more.", "按学科分组：三相、电机、驱动、PLC、气动、机器人等。"),
            [tex(r"V_L = \sqrt{3}\,V_P", true), tex(r"N_s = \frac{120 f}{P}", true), tex(r"T = \frac{9.55\,P}{N}", true)], 1),
        r3 = reference("math-sym", tr("533 symbols", "533 个符号"), tr("Symbol book", "符号表"),
            tr("Every letter and sign: what it means, its unit and how to say it, grouped by where you first meet it.", "每个字母和记号：含义、单位和读法，按首次出现的阶段分组。"),
            [tex(r"\alpha \quad \beta \quad \omega \quad \Delta", true), tex(r"\Sigma \quad \eta \quad \rho \quad \theta", true), tex(r"\lambda \quad \mu \quad \tau \quad \phi", true)], 2),
        how = tr("Section C", "C 区"), howh = tr("How this is built", "它是怎么做的"),
        k1 = tr("Language", "语言"), v1 = tr("The interface and all logic are written in Rust with no web framework.", "界面和全部逻辑都用 Rust 编写，没有使用网页框架。"),
        k2 = tr("Loading", "加载"), b2 = tr("One track at a time", "按路线加载"), v2 = tr("Each track's content is fetched only when you open it.", "只有打开某条路线时才获取它的内容。"),
        k3 = tr("Storage", "存储"), b3 = tr("Your account", "你的账户"), v3 = tr("Sign-offs and notes are private to each signed-in visitor.", "完成记录和笔记对每位已登录的访客都是私有的。"))
}

