//! Mechatronics PLC lab: build, edit and run a ladder program in the browser.
//! A port of the "PLC Lab" tab of the original study hub. The program is a list of rungs; each rung is
//! a series of blocks, each block an OR of branches, each branch an AND of contacts, then one output.
//! The scan cycle runs rung by rung, top to bottom, on a timer at the chosen scan time, and only while
//! the lab is on screen. Only the parts that change (wires, contacts, coils, lamps) are repainted per scan.
use crate::dom::*;
use crate::*;
use serde::{Deserialize, Serialize, Serializer};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, PointerEvent};

pub const DATA: &str = "content/mech/lab.json";
const ORDER: [&str; 9] = ["latch", "fwdrev", "stardelta", "flasher", "batch", "cylinder", "toggle", "horn", "blank"];
const SCANS: [u32; 6] = [10, 50, 100, 250, 500, 1000];
const COILS: [&str; 9] = ["OUT", "OUTN", "SET", "RST", "TON", "TOF", "TONR", "CTU", "CTD"];
const KINDS: [&str; 4] = ["NO", "NC", "P", "N"];
/// Chinese names for the I/O labels the examples use (from the original hub's term dictionary).
const ZD: [(&str, &str); 30] = [
    ("B1 fault sensor", "B1 故障传感器"), ("Batch full lamp", "批满灯"), ("Conveyor", "输送机"), ("Delta contactor", "三角形接触器"),
    ("Enable", "使能"), ("Fault lamp", "故障灯"), ("Flashing lamp", "闪烁灯"), ("Forward PB", "正转按钮"), ("Forward contactor", "正转接触器"),
    ("Horn H1", "喇叭 H1"), ("Light", "灯"), ("Main contactor", "主接触器"), ("Motor contactor", "电机接触器"), ("One-shot", "单脉冲"),
    ("Overload lamp", "过载灯"), ("Overload trip", "过载脱扣"), ("Part sensor", "零件传感器"), ("Push button", "按钮"), ("Reset PB", "复位按钮"),
    ("Reverse PB", "反转按钮"), ("Reverse contactor", "反转接触器"), ("Run lamp", "运行灯"), ("S1 retracted", "S1 缩回到位"), ("S1 silence PB", "S1 静音按钮"),
    ("S2 extended", "S2 伸出到位"), ("Star contactor", "星形接触器"), ("Start PB", "起动按钮"), ("Stop PB", "停止按钮"), ("Y1 extend", "Y1 伸出"), ("Y2 retract", "Y2 缩回"),
];

// ---------- program model (same JSON shape as the original, so programs can be swapped) ----------

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Contact { pub a: String, pub k: String }
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Coil {
    pub t: String,
    pub a: String,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num")] pub pt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num")] pub pv: Option<f64>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Rung { #[serde(default)] pub c: String, #[serde(default)] pub b: Vec<Vec<Vec<Contact>>>, pub o: Coil }
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Input { pub a: String, #[serde(default)] pub name: String, #[serde(default = "toggle")] pub mode: String }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct Prog {
    #[serde(default)] pub title: String,
    #[serde(default)] pub desc: String,
    #[serde(default)] pub inputs: Vec<Input>,
    #[serde(default)] pub names: BTreeMap<String, String>,
    #[serde(default)] pub rungs: Vec<Rung>,
}
fn toggle() -> String { "toggle".into() }
/// Write whole numbers without ".0", as the original does.
fn num<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => s.serialize_i64(*x as i64),
        Some(x) => s.serialize_f64(*x),
        None => s.serialize_none(),
    }
}

#[derive(Deserialize)]
pub struct Zp { #[serde(default)] pub title: String, #[serde(default)] pub desc: String, #[serde(default)] pub c: Vec<String> }
#[derive(Deserialize)]
pub struct LabData {
    pub presets: HashMap<String, Prog>,
    #[serde(default)] pub zp: HashMap<String, Zp>,
    #[serde(default)] pub chint: HashMap<String, String>,
    #[serde(default)] pub ohint: HashMap<String, String>,
    #[serde(default)] pub zchint: HashMap<String, String>,
    #[serde(default)] pub zohint: HashMap<String, String>,
    #[serde(default)] pub zkl: HashMap<String, String>,
    #[serde(default)] pub zil: HashMap<String, String>,
}

// ---------- runtime ----------

#[derive(Clone, Copy, Default)]
struct Tmr { e: f64, done: bool }
#[derive(Clone, Copy, Default)]
struct Ctr { cv: i64, done: bool, prev: bool }
#[derive(Clone, Default)]
struct Rt {
    held: [bool; 8],
    img: [[bool; 8]; 3],
    t: [Tmr; 8],
    c: [Ctr; 8],
    prev: [[bool; 8]; 5],
    scans: u64,
}
impl Rt {
    fn bit(&self, k: usize, n: usize) -> bool {
        match k { 0..=2 => self.img[k][n], 3 => self.t[n].done, _ => self.c[n].done }
    }
    fn snapshot(&self) -> [[bool; 8]; 5] {
        let mut s = [[false; 8]; 5];
        for k in 0..5 { for n in 0..8 { s[k][n] = self.bit(k, n); } }
        s
    }
}

/// Power flow of one rung: per block (in, out), per branch out, per contact (closed, powered).
#[derive(Clone, Default, PartialEq)]
struct RViz { blocks: Vec<(bool, bool, Vec<(bool, Vec<(bool, bool)>)>)>, power: bool }

#[derive(Clone, Copy, PartialEq)]
enum Sel { C(usize, usize, usize, usize), K(usize) }

struct Lab {
    prog: Option<Prog>,
    preset: String,
    arm_load: u32,
    arm_clear: u32,
    running: bool,
    scan_ms: u32,
    show_il: bool,
    sel: Option<Sel>,
    rt: Rt,
    viz: Vec<RViz>,
    cfg: bool,
    io: bool,
    io_msg: (String, String),
}

thread_local! {
    static LAB: RefCell<Lab> = RefCell::new(Lab { prog: None, preset: "latch".into(), arm_load: 0, arm_clear: 0, running: true, scan_ms: 50,
        show_il: false, sel: None, rt: Rt::default(), viz: vec![], cfg: false, io: false, io_msg: (String::new(), String::new()) });
    static TICK: Cell<(i32, u32)> = Cell::new((0, 0));
    static LAST: Cell<f64> = Cell::new(0.0);
    static PAINTED: RefCell<(Vec<(String, &'static str, bool)>, String, String)> = RefCell::new((vec![], String::new(), String::new()));
    static HOOKED: Cell<bool> = Cell::new(false);
    static GEN: Cell<u32> = Cell::new(0);
}
fn lab<R>(f: impl FnOnce(&mut Lab) -> R) -> R { LAB.with(|l| f(&mut l.borrow_mut())) }

/// Address → (kind, index): I=0, Q=1, M=2, T=3, C=4.
fn addr(a: &str) -> Option<(usize, usize)> {
    let k = match a.as_bytes().first()? { b'I' => 0, b'Q' => 1, b'M' => 2, b'T' => 3, b'C' => 4, _ => return None };
    let n: usize = if k < 3 { a[1..].strip_prefix("0.")?.parse().ok()? } else { a[1..].parse().ok()? };
    if n < 8 { Some((k, n)) } else { None }
}
fn aname(k: usize, n: usize) -> String { if k < 3 { format!("{}0.{n}", ["I", "Q", "M"][k]) } else { format!("{}{n}", ["", "", "", "T", "C"][k]) } }

fn contact(c: &Contact, rt: &Rt) -> bool {
    let Some((k, n)) = addr(&c.a) else { return c.k == "NC" };
    let v = rt.bit(k, n);
    let p = rt.prev[k][n];
    match c.k.as_str() { "NC" => !v, "P" => v && !p, "N" => !v && p, _ => v }
}
fn eval(r: &Rung, rt: &Rt) -> RViz {
    let mut p = true;
    let mut blocks = Vec::with_capacity(r.b.len());
    for blk in &r.b {
        let inp = p;
        let mut out = blk.is_empty() && inp;
        let mut brs = Vec::with_capacity(blk.len());
        for br in blk {
            let mut q = inp;
            let mut cs = Vec::with_capacity(br.len());
            for c in br { let cl = contact(c, rt); cs.push((cl, q)); q = q && cl; }
            out |= q;
            brs.push((q, cs));
        }
        p = out;
        blocks.push((inp, out, brs));
    }
    RViz { blocks, power: p }
}
fn pt_ms(o: &Coil) -> f64 { o.pt.unwrap_or(3.0) * 1000.0 }
fn pv(o: &Coil) -> i64 { o.pv.unwrap_or(3.0) as i64 }
/// The coil that defines a timer or counter (its type and preset), if the program has one.
fn def_coil<'a>(p: &'a Prog, a: &str) -> Option<&'a Coil> {
    p.rungs.iter().map(|r| &r.o).find(|o| o.a == a && matches!(o.t.as_str(), "TON" | "TOF" | "TONR" | "CTU" | "CTD"))
}
fn exec(p: &Prog, o: &Coil, pw: bool, rt: &mut Rt, dt: f64) {
    let Some((k, n)) = addr(&o.a) else { return };
    match o.t.as_str() {
        "OUT" | "OUTN" | "SET" if k == 1 || k == 2 => {
            let v = if o.t == "OUT" { pw } else if o.t == "OUTN" { !pw } else { pw || rt.img[k][n] };
            rt.img[k][n] = v;
        }
        "RST" if pw => match k {
            1 | 2 => rt.img[k][n] = false,
            3 => rt.t[n] = Tmr::default(),
            4 => { let c = &mut rt.c[n]; c.cv = match def_coil(p, &o.a) { Some(d) if d.t == "CTD" => pv(d), _ => 0 }; c.done = false; }
            _ => {}
        },
        "TON" | "TOF" | "TONR" if k == 3 => {
            let pt = pt_ms(o);
            let t = &mut rt.t[n];
            match o.t.as_str() {
                "TON" => if pw { t.e = (t.e + dt).min(pt); t.done = t.e >= pt; } else { *t = Tmr::default(); },
                "TOF" => if pw { t.done = true; t.e = 0.0; } else if t.done { t.e = (t.e + dt).min(pt); if t.e >= pt { t.done = false; } },
                _ => if pw { t.e = (t.e + dt).min(pt); t.done = t.e >= pt; },
            }
        }
        "CTU" | "CTD" if k == 4 => {
            let c = &mut rt.c[n];
            if pw && !c.prev { if o.t == "CTU" { c.cv += 1; } else { c.cv = (c.cv - 1).max(0); } }
            c.prev = pw;
            c.done = if o.t == "CTU" { c.cv >= pv(o) } else { c.cv <= 0 };
        }
        _ => {}
    }
}
impl Lab {
    fn scan(&mut self, dt: f64) {
        let Some(p) = &self.prog else { return };
        let rt = &mut self.rt;
        rt.img[0] = rt.held;
        let mut viz = Vec::with_capacity(p.rungs.len());
        for r in &p.rungs { let v = eval(r, rt); exec(p, &r.o, v.power, rt, dt); viz.push(v); }
        rt.scans += 1;
        rt.prev = rt.snapshot();
        self.viz = viz;
    }
    /// Clear every bit, timer, counter and input, then run one scan.
    fn reset(&mut self) {
        self.rt = Rt::default();
        if let Some(p) = &self.prog {
            for r in &p.rungs { if r.o.t == "CTD" { if let Some((4, n)) = addr(&r.o.a) { self.rt.c[n].cv = pv(&r.o); } } }
        }
        self.scan(0.0);
    }
    /// Recompute the drawn power flow after an edit without running the program.
    fn reflow(&mut self) { if let Some(p) = &self.prog { self.viz = p.rungs.iter().map(|r| eval(r, &self.rt)).collect(); } }
}

// ---------- text helpers ----------

/// JavaScript's toFixed(1): exact ties round up.
fn fx1(x: f64) -> String {
    // Work on the exact decimal expansion of x so ties are only real ties.
    let s = format!("{:.80}", x.abs());
    let (ip, fp) = s.split_once('.').unwrap_or((&s, "0"));
    let mut n: u64 = ip.parse::<u64>().unwrap_or(0) * 10 + fp.as_bytes()[0].saturating_sub(b'0') as u64;
    let rest = &fp[1..];
    if rest.as_bytes().first().map(|c| *c >= b'5').unwrap_or(false) { n += 1; }
    format!("{}{}.{}", if x < 0.0 && n > 0 { "-" } else { "" }, n / 10, n % 10)
}
fn zd(s: &str) -> String {
    if zh() { if let Some((_, z)) = ZD.iter().find(|(e, _)| *e == s) { return z.to_string(); } }
    s.to_string()
}
fn name_of(p: &Prog, a: &str) -> String {
    if a.starts_with('I') { p.inputs.iter().find(|i| i.a == a).map(|i| zd(&i.name)).unwrap_or_default() } else { p.names.get(a).map(|s| zd(s)).unwrap_or_default() }
}
fn opt_label(p: &Prog, a: &str) -> String { let n = name_of(p, a); if n.is_empty() { a.to_string() } else { format!("{a} · {n}") } }
fn csym(k: &str) -> &'static str { match k { "NC" => "-|/|-", "P" => "-|P|-", "N" => "-|N|-", _ => "-| |-" } }
fn osym(t: &str) -> &'static str {
    match t { "OUTN" => "-(/)-", "SET" => "-(S)-", "RST" => "-(R)-", "TON" => "[TON]", "TOF" => "[TOF]", "TONR" => "[TONR]", "CTU" => "[CTU]", "CTD" => "[CTD]", _ => "-( )-" }
}
fn kname(d: &LabData, k: &str) -> String {
    if zh() { if let Some(z) = d.zkl.get(k) { return z.clone(); } }
    match k { "NC" => "Normally closed", "P" => "Rising edge", "N" => "Falling edge", _ => "Normally open" }.into()
}
fn tname(d: &LabData, t: &str) -> String {
    if zh() { if let Some(z) = d.zil.get(t) { return z.clone(); } }
    match t { "OUTN" => "Negated output", "SET" => "Set (latch)", "RST" => "Reset", "TON" => "On-delay timer", "TOF" => "Off-delay timer",
        "TONR" => "Accumulative timer", "CTU" => "Count up", "CTD" => "Count down", _ => "Output" }.into()
}
fn chint(d: &LabData, k: &str) -> String { (if zh() { d.zchint.get(k).or(d.chint.get(k)) } else { d.chint.get(k) }).cloned().unwrap_or_default() }
fn ohint(d: &LabData, t: &str) -> String { (if zh() { d.zohint.get(t).or(d.ohint.get(t)) } else { d.ohint.get(t) }).cloned().unwrap_or_default() }
/// Example titles, descriptions and rung comments are shown in Chinese when they are still the example's own text.
fn zp_title<'a>(d: &'a LabData, p: &'a Prog) -> (&'a str, &'a str) {
    if zh() {
        for (k, pr) in &d.presets { if pr.title == p.title { if let Some(z) = d.zp.get(k) { return (&z.title, if pr.desc == p.desc { &z.desc } else { &p.desc }); } } }
    }
    (&p.title, &p.desc)
}
fn zp_cmt(d: &LabData, c: &str) -> String {
    if zh() && !c.is_empty() {
        for (k, pr) in &d.presets {
            if let Some(j) = pr.rungs.iter().position(|r| r.c == c) { if let Some(z) = d.zp.get(k).and_then(|z| z.c.get(j)) { if !z.is_empty() { return z.clone(); } } }
        }
    }
    c.to_string()
}
fn fnum(x: f64) -> String { format!("{x}") }

/// Instruction list for one rung, printed the way the original prints it.
pub fn il(r: &Rung) -> String {
    let opd = |c: &Contact| match c.k.as_str() { "NC" => format!("NOT {}", c.a), "P" => format!("↑{}", c.a), "N" => format!("↓{}", c.a), _ => c.a.clone() };
    let mut l: Vec<String> = vec![];
    if r.b.is_empty() { l.push("LD  AlwaysON".into()); }
    for (bi, blk) in r.b.iter().enumerate() {
        let first = bi == 0;
        let blk: Vec<&Vec<Contact>> = blk.iter().filter(|b| !b.is_empty()).collect();
        if blk.len() == 1 {
            for (ci, c) in blk[0].iter().enumerate() { l.push(format!("{} {}", if first && ci == 0 { "LD" } else { "AND" }, opd(c))); }
            continue;
        }
        if blk.iter().all(|b| b.len() == 1) {
            for (i, b) in blk.iter().enumerate() { l.push(format!("{} {}", if i == 0 { "LD" } else { "OR" }, opd(&b[0]))); }
        } else {
            for (i, b) in blk.iter().enumerate() {
                for (ci, c) in b.iter().enumerate() { l.push(format!("{} {}", if ci == 0 { "LD" } else { "AND" }, opd(c))); }
                if i > 0 { l.push("OR LD".into()); }
            }
        }
        if !first && !blk.is_empty() { l.push("AND LD".into()); }
    }
    let o = &r.o;
    l.push(match o.t.as_str() {
        "OUT" => format!("OUT {}", o.a),
        "OUTN" => format!("OUT NOT {}", o.a),
        "SET" => format!("SET {}", o.a),
        "RST" => format!("RSET {}", o.a),
        "TON" | "TOF" | "TONR" => format!("{} {}  PT := T#{}s", o.t, o.a, fnum(o.pt.unwrap_or(3.0))),
        _ => format!("{} {}  PV := {}", o.t, o.a, fnum(o.pv.unwrap_or(3.0))),
    });
    l.join("\n")
}

// ---------- public API for the main app ----------

/// The learner's current program as JSON (the original's format), for saving to the account.
#[allow(dead_code)]
pub fn export_json() -> String { lab(|l| l.prog.as_ref().and_then(|p| serde_json::to_string(p).ok()).unwrap_or_default()) }
/// Load a program saved with `export_json`. Returns false (and changes nothing) if the text isn't a valid program.
pub fn import_json(s: &str) -> bool {
    let Ok(p) = serde_json::from_str::<Prog>(s.trim()) else { return false };
    if p.rungs.iter().any(|r| r.o.a.is_empty() || r.o.t.is_empty()) { return false; }
    lab(|l| { l.prog = Some(p); l.sel = None; l.reset(); });
    true
}

// ---------- view ----------

fn head() -> String {
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">PLC</span><div><a class="lbl b" href="#mech">{}</a><h1>{}</h1></div></section>"##,
        tr("Mechatronics · ladder logic", "机电一体化 · 梯形图"), tr("PLC lab", "PLC 实验室"))
}

pub fn view() -> String {
    let Some(d) = need::<LabData>(DATA) else { return skeleton() };
    lab(|l| if l.prog.is_none() { l.prog = d.presets.get("latch").cloned().or_else(|| d.presets.values().next().cloned()); l.reset(); });
    set_last("mech-lab", &format!("{} · {}", tr("Mechatronics", "机电一体化"), tr("PLC lab", "PLC 实验室")));
    let html = lab(|l| body(&d, l));
    html
}

fn body(d: &LabData, l: &Lab) -> String {
    let p = l.prog.as_ref().unwrap();
    let mut keys: Vec<&str> = ORDER.iter().copied().filter(|k| d.presets.contains_key(*k)).collect();
    let mut extra: Vec<&str> = d.presets.keys().map(|s| s.as_str()).filter(|k| !ORDER.contains(k)).collect();
    extra.sort();
    keys.extend(extra);
    let opts: String = keys.iter().map(|k| {
        let pr = &d.presets[*k];
        let title = if zh() { d.zp.get(*k).map(|z| z.title.as_str()).unwrap_or(&pr.title) } else { &pr.title };
        format!(r#"<option value="{k}"{}>{}</option>"#, if *k == l.preset { " selected" } else { "" }, esc(title))
    }).collect();
    let scans: String = SCANS.iter().map(|s| format!(r#"<option value="{s}"{}>{s} ms</option>"#, if *s == l.scan_ms { " selected" } else { "" })).collect();
    let (_, desc) = zp_title(d, p);
    let rungs: String = if p.rungs.is_empty() {
        format!(r#"<div class="panel pl-empty"><p class="muted">{}</p></div>"#, tr("No rungs yet. Add a rung to start your program.", "还没有梯级。添加一个梯级开始编写程序。"))
    } else { p.rungs.iter().enumerate().map(|(ri, r)| rung_html(d, l, p, ri, r)).collect() };
    format!(r##"{head}
<p class="lead rv">{lead}</p>
<section class="panel pl-bar" aria-label="{ctl}">
 <label class="pl-f pl-fw"><span class="lbl">{ex}</span><select data-lab="lp">{opts}</select></label>
 <button class="btn ghost" id="lpLoad" data-act="lab-load">{load}</button>
 <span class="pl-sep" aria-hidden="true"></span>
 <button class="btn pl-run" id="lRun" data-act="lab-run" aria-pressed="{run}">{runl}</button>
 <button class="btn ghost" id="lStep" data-act="lab-step"{stepdis}>{step}</button>
 <label class="pl-f"><span class="lbl">{scant}</span><select id="lScan" data-lab="scan">{scans}</select></label>
 <button class="btn ghost" id="lReset" data-act="lab-reset" title="{rstt}">{rst}</button>
 <button class="chip{ilon}" id="lIL" data-act="lab-il" aria-pressed="{il}">{ilt}</button>
 <span class="mono muted" id="lScans">{scn}</span>
</section>
<p class="muted pl-desc" id="lDesc">{desc}</p>
<div class="pl-grid">
 <aside class="panel pl-side" id="lPanel"><span class="lbl">{inl}</span><div class="pl-swl">{sw}</div><span class="lbl">{outl}</span><div id="lStat" class="pl-stat">{stat}</div></aside>
 <div class="pl-main">
  <div class="pl-rungs" id="rungs">{rungs}</div>
  <div class="row pl-acts"><button class="btn ghost" data-act="lab-add-rung">{addr}</button><button class="btn ghost" id="clearProg" data-act="lab-clear">{clr}</button></div>
  {cfg}
  {io}
 </div>
</div>"##,
        head = head(),
        lead = tr("Build, edit and run your own ladder program. Click any contact or coil to edit it.", "编写、编辑并运行你自己的梯形图程序。点击任意触点或线圈即可编辑。"),
        ctl = tr("Lab controls", "实验室控制"), ex = tr("Example program", "示例程序"),
        load = load_label(l), run = l.running, runl = run_label(l.running), stepdis = if l.running { " disabled" } else { "" },
        step = tr("Single scan", "单次扫描"), scant = tr("Scan time", "扫描时间"),
        rstt = tr("Clear all bits, timers and counters", "清除所有位、定时器和计数器"), rst = tr("Reset runtime", "复位运行数据"),
        ilon = if l.show_il { " on" } else { "" }, il = l.show_il, ilt = tr("Show instruction list", "显示指令表"), scn = scans_label(l.rt.scans),
        desc = esc(desc), inl = tr("Inputs", "输入"), sw = switches(p, &l.rt), outl = tr("Outputs & status", "输出与状态"), stat = status_html(p, &l.rt),
        addr = tr("＋ Add rung", "＋ 添加梯级"), clr = clear_label(l), cfg = cfg_html(l, p), io = io_html(l, p))
}
fn load_label(l: &Lab) -> &'static str { if l.arm_load > 0 { tr("Click again to replace your program", "再点一次以替换你的程序") } else { tr("Load example", "载入示例") } }
fn clear_label(l: &Lab) -> &'static str { if l.arm_clear > 0 { tr("Click again to delete all rungs", "再点一次删除所有梯级") } else { tr("Clear program", "清空程序") } }
fn run_label(r: bool) -> &'static str { if r { tr("❚❚ Pause", "❚❚ 暂停") } else { tr("▶ Run", "▶ 运行") } }
fn scans_label(n: u64) -> String { format!("{} #{n}", tr("scan", "扫描")) }

fn switches(p: &Prog, rt: &Rt) -> String {
    if p.inputs.is_empty() { return format!(r#"<p class="muted">{}</p>"#, tr("No inputs. Add one under Configure.", "没有输入。请在“配置”中添加。")); }
    p.inputs.iter().map(|i| {
        let on = addr(&i.a).map(|(_, n)| rt.held[n]).unwrap_or(false);
        let push = i.mode == "push";
        format!(r#"<button class="pl-sw{}{}" data-in="{a}" data-act="lab-in" aria-pressed="{on}"><span class="pl-led" aria-hidden="true"></span><span class="pl-swt"><b class="mono">{a}</b><small>{} · {}</small></span></button>"#,
            if on { " on" } else { "" }, if push { " push" } else { "" }, esc(&zd(&i.name)), if push { tr("push button", "按钮") } else { tr("switch", "开关") }, a = esc(&i.a))
    }).collect()
}

/// Addresses shown in the status panel: outputs and memory bits that are used or named, then timers and counters in use.
fn used(p: &Prog) -> Vec<(usize, usize)> {
    let mut u = [[false; 8]; 5];
    let mut mark = |a: &str| if let Some((k, n)) = addr(a) { u[k][n] = true; };
    for r in &p.rungs { for blk in &r.b { for br in blk { for c in br { mark(&c.a); } } } mark(&r.o.a); }
    for (a, v) in &p.names { if !v.is_empty() { mark(a); } }
    let mut out = vec![];
    for k in 1..5 { for n in 0..8 { if u[k][n] { out.push((k, n)); } } }
    out
}
fn status_html(p: &Prog, rt: &Rt) -> String {
    let mut h = String::new();
    for (k, n) in used(p) {
        let a = aname(k, n);
        let (on, sn, extra) = match k {
            3 => {
                let (t, pt) = def_coil(p, &a).filter(|o| o.t.starts_with('T')).map(|o| (o.t.as_str(), o.pt.unwrap_or(3.0))).unwrap_or(("TON", 3.0));
                let e = rt.t[n].e;
                let f = if pt > 0.0 { (e / (pt * 1000.0)).clamp(0.0, 1.0) } else { 0.0 };
                (rt.t[n].done, format!("{t} {} / {} s", fx1(e / 1000.0), fx1(pt)), format!(r#"<span class="pl-tbar"><i style="transform:scaleX({f:.4})"></i></span>"#))
            }
            4 => {
                let (t, v) = def_coil(p, &a).filter(|o| o.t.starts_with('C')).map(|o| (o.t.as_str(), pv(o))).unwrap_or(("CTU", 3));
                (rt.c[n].done, format!("{t} CV {} / PV {v}", rt.c[n].cv), String::new())
            }
            _ => (rt.img[k][n], esc(&name_of(p, &a)), String::new()),
        };
        h.push_str(&format!(r#"<div class="pl-st" data-a="{a}"><span class="pl-lamp{}" aria-hidden="true"></span><span class="mono">{a}</span><span class="pl-sn">{sn}</span><span class="sr">{}</span></div>{extra}"#,
            if on { " on" } else { "" }, if on { tr("on", "接通") } else { tr("off", "断开") }));
    }
    h
}

fn rung_html(d: &LabData, l: &Lab, p: &Prog, ri: usize, r: &Rung) -> String {
    let v = l.viz.get(ri).cloned().unwrap_or_else(|| eval(r, &l.rt));
    let n = p.rungs.len();
    let mut lad = String::new();
    if r.b.is_empty() { lad.push_str(&format!(r#"<span class="pl-aon">{}</span>"#, tr("always ON", "常通"))); }
    for (bi, blk) in r.b.iter().enumerate() {
        let bv = v.blocks.get(bi);
        let multi = blk.len() > 1;
        if multi {
            let (i, o) = bv.map(|b| (b.0, b.1)).unwrap_or((false, false));
            lad.push_str(&format!(r#"<div class="pl-par{}{}" id="lp-{ri}-{bi}">"#, if i { " e" } else { "" }, if o { " eo" } else { "" }));
        }
        for (bri, br) in blk.iter().enumerate() {
            let brv = bv.and_then(|b| b.2.get(bri));
            if multi { lad.push_str(r#"<div class="pl-br">"#); }
            for (ci, c) in br.iter().enumerate() {
                let (cl, pw) = brv.and_then(|b| b.1.get(ci)).copied().unwrap_or((false, false));
                let sel = l.sel == Some(Sel::C(ri, bi, bri, ci));
                let id = format!("{ri}-{bi}-{bri}-{ci}");
                lad.push_str(&format!(r#"<span class="pl-cw"><i class="pl-w{}" id="lw-{id}"></i><button class="pl-c{}{}" id="lc-{id}" data-act="lab-pick" data-id="{id}" title="{}" aria-pressed="{sel}"><span class="pl-sym">{}</span><span class="pl-lb">{}</span><span class="pl-nm">{}</span></button></span>"#,
                    if pw { " e" } else { "" }, if cl { " cl" } else { "" }, if sel { " sel" } else { "" }, esc(&chint(d, &c.k)), csym(&c.k), esc(&c.a), esc(&name_of(p, &c.a))));
            }
            if multi { lad.push_str(&format!(r#"<i class="pl-w g{}" id="lo-{ri}-{bi}-{bri}"></i></div>"#, if brv.map(|b| b.0).unwrap_or(false) { " e" } else { "" })); }
        }
        if multi { lad.push_str("</div>"); }
    }
    let o = &r.o;
    let lb = match o.t.as_str() { "TON" | "TOF" | "TONR" => format!("{} · {}s", o.a, fnum(o.pt.unwrap_or(3.0))), "CTU" | "CTD" => format!("{} · PV {}", o.a, fnum(o.pv.unwrap_or(3.0))), _ => o.a.clone() };
    let onm = if matches!(o.t.as_str(), "OUT" | "OUTN" | "SET" | "RST") { name_of(p, &o.a) } else { String::new() };
    let e = if v.power { " e" } else { "" };
    let ksel = l.sel == Some(Sel::K(ri));
    lad.push_str(&format!(r#"<i class="pl-w g{e}" id="le-{ri}"></i><button class="pl-c pl-k{}{}" id="lk-{ri}" data-act="lab-coil" data-r="{ri}" title="{}" aria-pressed="{ksel}"><span class="pl-sym">{}</span><span class="pl-lb">{}</span><span class="pl-nm">{}</span></button><i class="pl-w{e}" id="lf-{ri}"></i>"#,
        if v.power { " on" } else { "" }, if ksel { " sel" } else { "" }, esc(&ohint(d, &o.t)), osym(&o.t), esc(&lb), esc(&onm)));
    let ed = match l.sel { Some(Sel::C(r2, b, br, c)) if r2 == ri => contact_editor(d, p, r, b, br, c), Some(Sel::K(r2)) if r2 == ri => coil_editor(d, p, o), _ => String::new() };
    let ilh = if l.show_il { format!(r#"<pre class="pl-il" aria-label="{}">{}</pre>"#, tr("Instruction list", "指令表"), esc(&il(r))) } else { String::new() };
    let cmt = zp_cmt(d, &r.c);
    format!(r#"<article class="panel pl-rung" data-r="{ri}">
<div class="pl-rh"><span class="pl-rn mono">R{rn}</span><input class="pl-cmt" data-lab="cmt" data-r="{ri}" value="{cv}" placeholder="{ph}" aria-label="{al}">
<div class="pl-rb"><button class="chip" data-act="lab-ra" data-v="addc" data-r="{ri}" title="{addt}">{add}</button><button class="chip" data-act="lab-ra" data-v="up" data-r="{ri}" title="{upt}" aria-label="{upt}"{upd}>↑</button><button class="chip" data-act="lab-ra" data-v="down" data-r="{ri}" title="{dnt}" aria-label="{dnt}"{dnd}>↓</button><button class="chip" data-act="lab-ra" data-v="dup" data-r="{ri}" title="{dupt}" aria-label="{dupt}">⧉</button><button class="chip pl-del" data-act="lab-ra" data-v="del" data-r="{ri}" title="{delt}" aria-label="{delt}">✕</button></div></div>
<div class="pl-lad"><div class="pl-l">{lad}</div></div>{ed}{ilh}</article>"#,
        rn = ri + 1, cv = esc(&cmt), ph = tr("Add a comment for this rung", "为此梯级添加注释"), al = format!("{} {} {}", tr("Rung", "梯级"), ri + 1, tr("comment", "注释")),
        addt = tr("Add a contact at the end", "在末尾添加触点"), add = tr("＋ Contact", "＋ 触点"), upt = tr("Move up", "上移"), dnt = tr("Move down", "下移"),
        upd = if ri == 0 { " disabled" } else { "" }, dnd = if ri + 1 == n { " disabled" } else { "" }, dupt = tr("Duplicate", "复制梯级"), delt = tr("Delete rung", "删除梯级"))
}

fn addr_opts(p: &Prog, groups: &[usize], cur: &str) -> String {
    let mut h = String::new();
    let mut found = false;
    for &k in groups {
        let label = match k { 0 => tr("Inputs", "输入"), 1 => tr("Outputs", "输出"), 2 => tr("Memory bits", "内部位"), 3 => tr("Timer done bits", "定时器完成位"), _ => tr("Counter done bits", "计数器完成位") };
        let list: Vec<String> = if k == 0 { p.inputs.iter().map(|i| i.a.clone()).collect() } else { (0..8).map(|n| aname(k, n)).collect() };
        let mut o: String = list.iter().map(|a| { if a == cur { found = true; } format!(r#"<option value="{a}"{}>{}</option>"#, if a == cur { " selected" } else { "" }, esc(&opt_label(p, a))) }).collect();
        if k == 0 && !found && cur.starts_with('I') { found = true; o = format!(r#"<option value="{c}" selected>{c}</option>{o}"#, c = esc(cur)); }
        h.push_str(&format!(r#"<optgroup label="{label}">{o}</optgroup>"#));
    }
    h
}
fn contact_editor(d: &LabData, p: &Prog, r: &Rung, b: usize, br: usize, ci: usize) -> String {
    let Some(c) = r.b.get(b).and_then(|x| x.get(br)).and_then(|x| x.get(ci)) else { return String::new() };
    let kinds: String = KINDS.iter().map(|k| format!(r#"<option value="{k}"{}>{}  {}</option>"#, if *k == c.k { " selected" } else { "" }, csym(k), esc(&kname(d, k)))).collect();
    format!(r#"<div class="pl-ed"><div class="pl-edrow">
<label class="pl-f"><span class="lbl">{al}</span><select data-lab="ed-a">{ao}</select></label>
<label class="pl-f"><span class="lbl">{kl}</span><select data-lab="ed-k">{kinds}</select></label></div>
<p class="pl-hint">{hint}</p>
<div class="pl-edb"><button class="chip" data-act="lab-ea" data-v="ser">{ser}</button><button class="chip" data-act="lab-ea" data-v="par">{par}</button><button class="chip" data-act="lab-ea" data-v="after">{aft}</button><button class="chip pl-del" data-act="lab-ea" data-v="del">{del}</button><button class="chip on" data-act="lab-ea" data-v="close">{done}</button></div></div>"#,
        al = tr("Address", "地址"), ao = addr_opts(p, &[0, 1, 2, 3, 4], &c.a), kl = tr("Contact type", "触点类型"), hint = esc(&chint(d, &c.k)),
        ser = tr("＋ Series contact after this", "＋ 在其后串联触点"), par = tr("＋ Parallel branch (OR)", "＋ 并联分支（或）"), aft = tr("＋ Contact after this group", "＋ 在该组之后添加触点"),
        del = tr("Delete contact", "删除触点"), done = tr("Done", "完成"))
}
fn groups_for(t: &str) -> &'static [usize] {
    match t { "RST" => &[1, 2, 3, 4], "TON" | "TOF" | "TONR" => &[3], "CTU" | "CTD" => &[4], _ => &[1, 2] }
}
fn coil_editor(d: &LabData, p: &Prog, o: &Coil) -> String {
    let types: String = COILS.iter().map(|t| format!(r#"<option value="{t}"{}>{}  {}</option>"#, if *t == o.t { " selected" } else { "" }, osym(t), esc(&tname(d, t)))).collect();
    let extra = match o.t.as_str() {
        "TON" | "TOF" | "TONR" => format!(r#"<label class="pl-f"><span class="lbl">{}</span><input data-lab="eo-pt" type="number" min="0.1" step="0.1" value="{}"></label>"#, tr("Preset PT (s)", "预设值 PT（秒）"), fnum(o.pt.unwrap_or(3.0))),
        "CTU" | "CTD" => format!(r#"<label class="pl-f"><span class="lbl">{}</span><input data-lab="eo-pv" type="number" min="1" step="1" value="{}"></label>"#, tr("Preset PV (count)", "预设值 PV（次数）"), fnum(o.pv.unwrap_or(3.0))),
        "RST" => String::new(),
        _ => format!(r#"<label class="pl-f"><span class="lbl">{} {}</span><input data-lab="eo-nm" type="text" value="{}" placeholder="{}"></label>"#,
            if zh() { esc(&o.a) } else { "Name for".into() }, if zh() { "的名称".to_string() } else { esc(&o.a) }, esc(p.names.get(&o.a).map(|s| s.as_str()).unwrap_or("")), tr("e.g. Motor", "例如：电机")),
    };
    format!(r#"<div class="pl-ed"><div class="pl-edrow">
<label class="pl-f"><span class="lbl">{il}</span><select data-lab="eo-t">{types}</select></label>
<label class="pl-f"><span class="lbl">{al}</span><select data-lab="eo-a">{ao}</select></label>{extra}</div>
<p class="pl-hint">{hint}</p>
<div class="pl-edb"><button class="chip on" data-act="lab-ea" data-v="close">{done}</button></div></div>"#,
        il = tr("Instruction", "指令"), al = tr("Address", "地址"), ao = addr_opts(p, groups_for(&o.t), &o.a), hint = esc(&ohint(d, &o.t)), done = tr("Done", "完成"))
}

fn cfg_html(l: &Lab, p: &Prog) -> String {
    let body = if l.cfg {
        let rows: String = p.inputs.iter().enumerate().map(|(i, x)| format!(r#"<div class="pl-cfgrow"><span class="mono">{a}</span><input type="text" data-lab="in-name" data-i="{i}" value="{}" aria-label="{} {a}"><select data-lab="in-mode" data-i="{i}" aria-label="{} {a}"><option value="toggle"{}>{}</option><option value="push"{}>{}</option></select><button class="chip pl-del" data-act="lab-in-del" data-i="{i}" aria-label="{} {a}">✕</button></div>"#,
            esc(&x.name), tr("Name for", "名称"), tr("Type for", "类型"), if x.mode != "push" { " selected" } else { "" }, tr("Switch (stays on)", "开关（保持接通）"),
            if x.mode == "push" { " selected" } else { "" }, tr("Push button (on while held)", "按钮（按住时接通）"), tr("Remove", "删除"), a = esc(&x.a))).collect();
        let names: String = [1usize, 2].iter().flat_map(|k| (0..8).map(move |n| aname(*k, n))).map(|a| format!(r#"<div class="pl-cfgrow"><span class="mono">{a}</span><input type="text" data-lab="nm" data-a="{a}" value="{}" placeholder="{}" aria-label="{} {a}"></div>"#,
            esc(p.names.get(&a).map(|s| s.as_str()).unwrap_or("")), tr("unnamed", "未命名"), tr("Name for", "名称"))).collect();
        let add = if p.inputs.len() < 8 { format!(r#"<button class="chip" data-act="lab-in-add">{}</button>"#, tr("＋ Add input", "＋ 添加输入")) } else { String::new() };
        format!(r#"<div class="pl-cfgb"><span class="lbl">{}</span><div class="pl-cfgrows">{rows}</div>{add}<span class="lbl">{}</span><div class="pl-cfgrows two">{names}</div><p class="muted pl-note">{}</p></div>"#,
            tr("Inputs", "输入"), tr("Output & memory names", "输出与内部位名称"),
            tr("Push buttons are on only while you hold them (mouse, finger, or Space/Enter). Use NC contacts in the program for stop buttons, as in the real starter circuits.",
               "按钮只在按住时接通（鼠标、手指或空格/回车键）。和真实的起动电路一样，停止按钮在程序中用常闭触点。"))
    } else { String::new() };
    format!(r#"<section class="panel pl-cfg"><button class="pl-sum" data-act="lab-cfg" aria-expanded="{}"><span>{}</span><i aria-hidden="true"></i></button>{body}</section>"#, l.cfg, tr("Configure inputs & names", "配置输入与名称"))
}
fn io_html(l: &Lab, p: &Prog) -> String {
    let body = if l.io {
        let msg = if zh() { &l.io_msg.1 } else { &l.io_msg.0 };
        format!(r#"<div class="pl-cfgb"><p class="muted pl-note">{}</p><textarea id="ioText" rows="6" spellcheck="false" aria-label="{}">{}</textarea><div class="row"><button class="chip" data-act="lab-copy">{}</button><button class="chip" data-act="lab-import">{}</button><span class="muted pl-note" id="ioMsg" role="status">{}</span></div></div>"#,
            tr("Your program is kept while this page is open. Copy this text to keep a backup or send it to a classmate; paste text here and press Import to load one.",
               "页面打开期间会保留你的程序。复制这段文字可以备份或发给同学；把文字粘贴到这里再按“导入”即可载入。"),
            tr("Program as text", "程序文本"), esc(&serde_json::to_string(p).unwrap_or_default()), tr("Copy", "复制"), tr("Import", "导入"), esc(msg))
    } else { String::new() };
    format!(r#"<section class="panel pl-cfg"><button class="pl-sum" data-act="lab-io" aria-expanded="{}"><span>{}</span><i aria-hidden="true"></i></button>{body}</section>"#, l.io, tr("Save or share program as text", "以文本保存或分享程序"))
}

// ---------- live repaint ----------

fn flags(l: &Lab) -> Vec<(String, &'static str, bool)> {
    let mut f = vec![];
    let Some(p) = &l.prog else { return f };
    for (ri, r) in p.rungs.iter().enumerate() {
        let Some(v) = l.viz.get(ri) else { continue };
        for (bi, blk) in r.b.iter().enumerate() {
            let Some(bv) = v.blocks.get(bi) else { continue };
            let multi = blk.len() > 1;
            if multi { f.push((format!("lp-{ri}-{bi}"), "e", bv.0)); f.push((format!("lp-{ri}-{bi}"), "eo", bv.1)); }
            for (bri, br) in blk.iter().enumerate() {
                let Some(brv) = bv.2.get(bri) else { continue };
                for ci in 0..br.len() {
                    let (cl, pw) = brv.1.get(ci).copied().unwrap_or((false, false));
                    f.push((format!("lw-{ri}-{bi}-{bri}-{ci}"), "e", pw));
                    f.push((format!("lc-{ri}-{bi}-{bri}-{ci}"), "cl", cl));
                }
                if multi { f.push((format!("lo-{ri}-{bi}-{bri}"), "e", brv.0)); }
            }
        }
        f.push((format!("le-{ri}"), "e", v.power));
        f.push((format!("lk-{ri}"), "on", v.power));
        f.push((format!("lf-{ri}"), "e", v.power));
    }
    f
}
/// Repaint only what changed since the last paint: wires, contacts, coils, status lamps, switches and the scan count.
fn paint() {
    let (f, stat, scn, held) = lab(|l| (flags(l), l.prog.as_ref().map(|p| status_html(p, &l.rt)).unwrap_or_default(), scans_label(l.rt.scans), l.rt.held));
    PAINTED.with(|c| {
        let mut c = c.borrow_mut();
        for (i, (id, cls, on)) in f.iter().enumerate() {
            if c.0.get(i) == Some(&(id.clone(), *cls, *on)) { continue; }
            if let Some(e) = by_id(id) { let cl = e.class_list(); let _ = if *on { cl.add_1(cls) } else { cl.remove_1(cls) }; }
        }
        c.0 = f;
        if c.1 != stat { set_html("lStat", &stat); c.1 = stat; }
        if c.2 != scn { set_html("lScans", &scn); c.2 = scn; }
    });
    paint_inputs(&held);
}
fn paint_inputs(held: &[bool; 8]) {
    each("#lPanel [data-in]", |e| {
        let on = e.get_attribute("data-in").and_then(|a| addr(&a)).map(|(_, n)| held[n]).unwrap_or(false);
        let _ = if on { e.class_list().add_1("on") } else { e.class_list().remove_1("on") };
        let _ = e.set_attribute("aria-pressed", if on { "true" } else { "false" });
    });
}
/// After a full render the page already shows the current state: remember it as painted.
fn mark_painted() {
    let (f, stat, scn) = lab(|l| (flags(l), l.prog.as_ref().map(|p| status_html(p, &l.rt)).unwrap_or_default(), scans_label(l.rt.scans)));
    PAINTED.with(|c| *c.borrow_mut() = (f, stat, scn));
}

// ---------- scan loop ----------

fn on_screen() -> bool { hash() == "mech-lab" && by_id("lStat").is_some() }
fn stop() {
    let (id, _) = TICK.with(|t| t.get());
    if id != 0 { win().clear_interval_with_handle(id); TICK.with(|t| t.set((0, 0))); }
}
fn start() {
    let ms = lab(|l| l.scan_ms);
    let (id, cur) = TICK.with(|t| t.get());
    if id != 0 && cur == ms { return; }
    stop();
    LAST.with(|c| c.set(js_sys::Date::now()));
    let cb = Closure::<dyn FnMut()>::new(tick);
    let id = win().set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms as i32).unwrap_or(0);
    cb.forget();
    TICK.with(|t| t.set((id, ms)));
}
fn tick() {
    if !on_screen() || !lab(|l| l.running) { stop(); return; }
    let now = js_sys::Date::now();
    let last = LAST.with(|c| c.replace(now));
    if doc().hidden() { return; }
    let dt = (now - last).clamp(0.0, 1000.0);
    lab(|l| l.scan(dt));
    paint();
}
fn sync_loop() { if on_screen() && lab(|l| l.running) { start(); } else { stop(); } }

/// Called after every render: starts or stops the scan loop and wires the lab's pointer and keyboard events once.
pub fn init() {
    if on_screen() { mark_painted(); }
    sync_loop();
    if HOOKED.with(|h| h.replace(true)) { return; }
    hook("pointerdown", on_down);
    hook("pointerup", on_up);
    hook("pointercancel", on_up);
    hook("keydown", on_keydown);
    hook("keyup", on_keyup);
    hook("change", on_change);
    hook("input", on_input);
}
fn hook(ev: &str, f: fn(Event)) {
    let c = Closure::<dyn FnMut(Event)>::new(f);
    let _ = doc().add_event_listener_with_callback(ev, c.as_ref().unchecked_ref());
    c.forget();
}

// ---------- inputs ----------

fn push_target(e: &Event) -> Option<(Element, usize)> {
    let el = e.target()?.dyn_into::<Element>().ok()?.closest("#lPanel [data-in].push").ok()??;
    let (_, n) = addr(&el.get_attribute("data-in")?)?;
    Some((el, n))
}
fn set_held(n: usize, on: bool) {
    let changed = lab(|l| { let c = l.rt.held[n] != on; l.rt.held[n] = on; c });
    if changed { let h = lab(|l| l.rt.held); paint_inputs(&h); }
}
thread_local! { static PTR: RefCell<Vec<(i32, usize)>> = RefCell::new(vec![]); }
fn on_down(e: Event) {
    let Some((el, n)) = push_target(&e) else { return };
    if let Some(pe) = e.dyn_ref::<PointerEvent>() {
        if pe.button() > 0 { return; }
        let _ = el.set_pointer_capture(pe.pointer_id());
        PTR.with(|p| p.borrow_mut().push((pe.pointer_id(), n)));
    }
    e.prevent_default();
    set_held(n, true);
}
fn on_up(e: Event) {
    let id = e.dyn_ref::<PointerEvent>().map(|p| p.pointer_id()).unwrap_or(-1);
    let rel: Vec<usize> = PTR.with(|p| { let mut v = p.borrow_mut(); let r = v.iter().filter(|x| x.0 == id).map(|x| x.1).collect(); v.retain(|x| x.0 != id); r });
    for n in rel { set_held(n, false); }
}
fn is_key(e: &Event) -> Option<KeyboardEvent> { let k = e.dyn_ref::<KeyboardEvent>()?; if k.key() == " " || k.key() == "Enter" { Some(k.clone()) } else { None } }
fn on_keydown(e: Event) {
    let Some(k) = is_key(&e) else { return };
    let Some((_, n)) = push_target(&e) else { return };
    e.prevent_default();
    if !k.repeat() { set_held(n, true); }
}
fn on_keyup(e: Event) {
    if is_key(&e).is_none() { return; }
    let Some((_, n)) = push_target(&e) else { return };
    e.prevent_default();
    set_held(n, false);
}

// ---------- edits ----------

fn edit(f: impl FnOnce(&mut Prog, &mut Lab)) {
    lab(|l| {
        let Some(mut p) = l.prog.take() else { return };
        f(&mut p, l);
        l.prog = Some(p);
        l.reflow();
    });
    render(false);
}
fn val(el: &Element) -> String {
    if let Some(s) = el.dyn_ref::<HtmlSelectElement>() { return s.value(); }
    if let Some(i) = el.dyn_ref::<HtmlInputElement>() { return i.value(); }
    el.dyn_ref::<HtmlTextAreaElement>().map(|t| t.value()).unwrap_or_default()
}
fn on_input(e: Event) {
    let Some(el) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if el.get_attribute("data-lab").as_deref() != Some("cmt") { return; }
    let ri: usize = el.get_attribute("data-r").and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let v = val(&el);
    lab(|l| if let Some(r) = l.prog.as_mut().and_then(|p| p.rungs.get_mut(ri)) { r.c = v; });
}
fn on_change(e: Event) {
    let Some(el) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(k) = el.get_attribute("data-lab") else { return };
    let v = val(&el);
    let at = |n: &str| el.get_attribute(n).and_then(|s| s.parse::<usize>().ok()).unwrap_or(usize::MAX);
    match k.as_str() {
        "lp" => { lab(|l| { l.preset = v; l.arm_load = 0; }); set_text("lpLoad", load_label_now()); }
        "scan" => { lab(|l| l.scan_ms = v.parse().unwrap_or(50)); sync_loop(); }
        "cmt" => {}
        "ed-a" | "ed-k" => {
            let Some(Sel::C(r, b, br, c)) = lab(|l| l.sel) else { return };
            edit(|p, _| if let Some(x) = p.rungs.get_mut(r).and_then(|x| x.b.get_mut(b)).and_then(|x| x.get_mut(br)).and_then(|x| x.get_mut(c)) {
                if k == "ed-a" { x.a = v; } else { x.k = v; }
            });
        }
        "eo-t" | "eo-a" | "eo-pt" | "eo-pv" | "eo-nm" => {
            let Some(Sel::K(r)) = lab(|l| l.sel) else { return };
            edit(|p, _| {
                if k == "eo-nm" {
                    let a = p.rungs.get(r).map(|x| x.o.a.clone()).unwrap_or_default();
                    if v.trim().is_empty() { p.names.remove(&a); } else { p.names.insert(a, v); }
                    return;
                }
                let Some(o) = p.rungs.get_mut(r).map(|x| &mut x.o) else { return };
                match k.as_str() {
                    "eo-t" => {
                        o.t = v;
                        let g = groups_for(&o.t);
                        if !addr(&o.a).map(|(k, _)| g.contains(&k)).unwrap_or(false) { o.a = aname(g[0], 0); }
                        if o.t.starts_with('T') && o.pt.is_none() { o.pt = Some(3.0); }
                        if o.t.starts_with('C') && o.pv.is_none() { o.pv = Some(3.0); }
                    }
                    "eo-a" => o.a = v,
                    "eo-pt" => if let Ok(x) = v.parse::<f64>() { if x > 0.0 { o.pt = Some(x); } },
                    _ => if let Ok(x) = v.parse::<f64>() { if x >= 1.0 { o.pv = Some(x.round()); } },
                }
            });
        }
        "in-name" => { let i = at("data-i"); edit(|p, _| if let Some(x) = p.inputs.get_mut(i) { x.name = v; }); }
        "in-mode" => {
            let i = at("data-i");
            edit(|p, l| if let Some(x) = p.inputs.get_mut(i) { x.mode = v; if let Some((_, n)) = addr(&x.a) { l.rt.held[n] = false; } });
        }
        "nm" => { let a = el.get_attribute("data-a").unwrap_or_default(); edit(|p, _| if v.trim().is_empty() { p.names.remove(&a); } else { p.names.insert(a, v); }); }
        _ => {}
    }
}
fn load_label_now() -> &'static str { lab(|l| load_label(l)) }
fn set_text(id: &str, t: &str) { if let Some(e) = by_id(id) { e.set_text_content(Some(t)); } }
/// Two-click confirmation: the first click arms the button for three seconds.
fn arm(which: u8) {
    let g = GEN.with(|c| { c.set(c.get() + 1); c.get() });
    lab(|l| if which == 0 { l.arm_load = g; } else { l.arm_clear = g; });
    let (id, t) = if which == 0 { ("lpLoad", load_label_now()) } else { ("clearProg", lab(|l| clear_label(l))) };
    set_text(id, t);
    timeout(3000, move || {
        let still = lab(|l| { let a = if which == 0 { &mut l.arm_load } else { &mut l.arm_clear }; if *a == g { *a = 0; true } else { false } });
        if still { if which == 0 { set_text("lpLoad", load_label_now()); } else { set_text("clearProg", lab(|l| clear_label(l))); } }
    });
}
fn pick_contact(r: usize, b: usize, br: usize, c: usize) -> Option<Contact> {
    lab(|l| l.prog.as_ref()?.rungs.get(r)?.b.get(b)?.get(br)?.get(c).cloned())
}

pub fn click(act: &str, el: &Element) -> bool {
    if !act.starts_with("lab-") { return false; }
    let at = |k: &str| el.get_attribute(k).unwrap_or_default();
    let num = |k: &str| at(k).parse::<usize>().unwrap_or(usize::MAX);
    match act {
        "lab-load" => {
            if lab(|l| l.arm_load == 0) { arm(0); return true; }
            let Some(d) = need::<LabData>(DATA) else { return true };
            lab(|l| { l.arm_load = 0; if let Some(p) = d.presets.get(&l.preset) { l.prog = Some(p.clone()); l.sel = None; l.reset(); } });
            render(false);
        }
        "lab-run" => { lab(|l| l.running = !l.running); render(false); }
        "lab-step" => { let ms = lab(|l| l.scan_ms); lab(|l| if !l.running { l.scan(ms as f64) }); paint(); }
        "lab-reset" => { lab(|l| l.reset()); paint(); }
        "lab-il" => { lab(|l| l.show_il = !l.show_il); render(false); }
        "lab-in" => {
            if el.class_list().contains("push") { return true; }
            if let Some((_, n)) = addr(&at("data-in")) { let on = lab(|l| !l.rt.held[n]); set_held(n, on); }
        }
        "lab-pick" => {
            let v: Vec<usize> = at("data-id").split('-').filter_map(|s| s.parse().ok()).collect();
            if v.len() != 4 { return true; }
            let s = Sel::C(v[0], v[1], v[2], v[3]);
            lab(|l| l.sel = Some(s));
            render(false);
        }
        "lab-coil" => { let s = Sel::K(num("data-r")); lab(|l| l.sel = Some(s)); render(false); }
        "lab-ea" => {
            let v = at("data-v");
            if v == "close" { lab(|l| l.sel = None); render(false); return true; }
            let Some(Sel::C(r, b, br, c)) = lab(|l| l.sel) else { return true };
            let Some(x) = pick_contact(r, b, br, c) else { return true };
            // New contacts take the clicked contact's address, as normally open.
            let x = Contact { a: x.a, k: "NO".into() };
            edit(|p, l| {
                let Some(rung) = p.rungs.get_mut(r) else { return };
                match v.as_str() {
                    "ser" => { rung.b[b][br].insert(c + 1, x); l.sel = Some(Sel::C(r, b, br, c + 1)); }
                    "par" => { rung.b[b].push(vec![x]); l.sel = Some(Sel::C(r, b, rung.b[b].len() - 1, 0)); }
                    "after" => { rung.b.insert(b + 1, vec![vec![x]]); l.sel = Some(Sel::C(r, b + 1, 0, 0)); }
                    "del" => {
                        rung.b[b][br].remove(c);
                        if rung.b[b][br].is_empty() { rung.b[b].remove(br); }
                        if rung.b[b].is_empty() { rung.b.remove(b); }
                        l.sel = None;
                    }
                    _ => {}
                }
            });
        }
        "lab-ra" => {
            let r = num("data-r");
            let v = at("data-v");
            edit(|p, l| {
                if r >= p.rungs.len() { return; }
                match v.as_str() {
                    "addc" => p.rungs[r].b.push(vec![vec![Contact { a: "I0.0".into(), k: "NO".into() }]]),
                    "up" if r > 0 => { p.rungs.swap(r, r - 1); l.sel = None; }
                    "down" if r + 1 < p.rungs.len() => { p.rungs.swap(r, r + 1); l.sel = None; }
                    "dup" => { let x = p.rungs[r].clone(); p.rungs.insert(r + 1, x); l.sel = None; }
                    "del" => { p.rungs.remove(r); l.sel = None; }
                    _ => {}
                }
            });
        }
        "lab-add-rung" => edit(|p, _| p.rungs.push(Rung { c: String::new(), b: vec![vec![vec![Contact { a: "I0.0".into(), k: "NO".into() }]]], o: Coil { t: "OUT".into(), a: "Q0.0".into(), pt: None, pv: None } })),
        "lab-clear" => {
            if lab(|l| l.arm_clear == 0) { arm(1); return true; }
            lab(|l| l.arm_clear = 0);
            edit(|p, l| { p.rungs.clear(); l.sel = None; });
        }
        "lab-in-add" => edit(|p, _| {
            let Some(n) = (0..8).find(|n| !p.inputs.iter().any(|i| addr(&i.a) == Some((0, *n)))) else { return };
            p.inputs.push(Input { a: aname(0, n), name: format!("Input {n}"), mode: "toggle".into() });
            p.inputs.sort_by_key(|i| addr(&i.a).map(|x| x.1).unwrap_or(9));
        }),
        "lab-in-del" => { let i = num("data-i"); edit(|p, l| if i < p.inputs.len() { let x = p.inputs.remove(i); if let Some((_, n)) = addr(&x.a) { l.rt.held[n] = false; } }); }
        "lab-cfg" => { lab(|l| l.cfg = !l.cfg); render(false); }
        "lab-io" => { lab(|l| { l.io = !l.io; l.io_msg = Default::default(); }); render(false); }
        "lab-copy" => {
            let txt = by_id("ioText").map(|e| val(&e)).unwrap_or_default();
            let clip = get(&get(&win().into(), "navigator"), "clipboard");
            let ok = !clip.is_undefined() && call(&clip, "writeText", &[txt.into()]).is_ok();
            if let Some(t) = by_id("ioText").and_then(|e| e.dyn_into::<HtmlTextAreaElement>().ok()) { t.select(); }
            let m = if ok { tr("Copied.", "已复制。") } else { tr("Select the text and copy it.", "请选中文字后复制。") };
            set_text("ioMsg", m);
        }
        "lab-import" => {
            let txt = by_id("ioText").map(|e| val(&e)).unwrap_or_default();
            if import_json(&txt) {
                lab(|l| l.io_msg = ("Program loaded.".into(), "程序已载入。".into()));
            } else {
                lab(|l| l.io_msg = ("That text is not a valid program. Copy the full text from the box above.".into(), "这段文字不是有效的程序。请复制上面文本框中的全部文字。".into()));
                set_text("ioMsg", if zh() { "这段文字不是有效的程序。请复制上面文本框中的全部文字。" } else { "That text is not a valid program. Copy the full text from the box above." });
                return true;
            }
            render(false);
        }
        _ => return false,
    }
    true
}
