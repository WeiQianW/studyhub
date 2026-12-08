//! Nine small interactive demos (wrap, hsv, kernel, pinhole, gd, conv, iou, pctl, frame),
//! ported from the JavaScript originals. `html(kind)` gives the markup, `init()` wires it.
use crate::dom::{by_id, doc, esc, win};
use crate::tr;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d as Ctx, Event, HtmlCanvasElement, HtmlInputElement, HtmlSelectElement, ImageData, PointerEvent};

const TAU: f64 = std::f64::consts::TAU;

// ---------- small helpers ----------

fn val(id: &str) -> f64 { by_id(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).and_then(|i| i.value().trim().parse().ok()).unwrap_or(0.0) }
fn txt(id: &str, s: &str) { if let Some(e) = by_id(id) { e.set_text_content(Some(s)); } }
/// Show a range input's current value in its `<id>V` label.
fn show(id: &str) { if let Some(i) = by_id(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { txt(&format!("{id}V"), &i.value()); } }
fn ctx(id: &str) -> Ctx { by_id(id).unwrap().dyn_into::<HtmlCanvasElement>().unwrap().get_context("2d").unwrap().unwrap().dyn_into::<Ctx>().unwrap() }
fn on(id: &str, ev: &str, f: impl FnMut(Event) + 'static) {
    if let Some(e) = by_id(id) { let c = Closure::<dyn FnMut(Event)>::new(f); let _ = e.add_event_listener_with_callback(ev, c.as_ref().unchecked_ref()); c.forget(); }
}
/// Run `f` once now and again on every `input` event of each id.
fn bind(ids: &'static [&'static str], f: impl Fn() + 'static) {
    let f = Rc::new(f);
    for id in ids { let f = f.clone(); on(id, "input", move |_| f()); }
    f();
}
fn cssv(name: &str) -> String {
    let el = doc().document_element().unwrap();
    win().get_computed_style(&el).ok().flatten().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default().trim().to_string()
}
struct Col { fg: String, mu: String, or: String, bl: String }
fn cols() -> Col { Col { fg: cssv("--fg"), mu: cssv("--muted"), or: cssv("--orange"), bl: cssv("--blue") } }
fn reduced() -> bool { win().match_media("(prefers-reduced-motion: reduce)").ok().flatten().map(|m| m.matches()).unwrap_or(false) }
fn fmt(v: f64, d: usize) -> String { format!("{:.*}", d, v) }

// ---------- animation: requestAnimationFrame, one running animation per slot ----------

thread_local! { static GEN: Cell<[u32; 2]> = Cell::new([0; 2]); }
const GD: usize = 0;
const PCTL: usize = 1;
fn cancel(slot: usize) -> u32 { GEN.with(|g| { let mut a = g.get(); a[slot] += 1; g.set(a); a[slot] }) }
/// Call `f(t)` with t in 0..=1 over `ms` milliseconds; a newer animation (or cancel) in the same slot stops it.
/// With reduced motion it jumps straight to t = 1.
fn animate(slot: usize, ms: f64, f: impl FnMut(f64) + 'static) {
    let g = cancel(slot);
    let mut f = f;
    if reduced() { f(1.0); return; }
    tick(slot, g, ms, Rc::new(Cell::new(-1.0)), Rc::new(RefCell::new(f)));
}
fn tick(slot: usize, g: u32, ms: f64, start: Rc<Cell<f64>>, f: Rc<RefCell<dyn FnMut(f64)>>) {
    let cb = Closure::<dyn FnMut(f64)>::once_into_js(move |now: f64| {
        if GEN.with(|x| x.get()[slot]) != g { return; }
        if start.get() < 0.0 { start.set(now); }
        let t = ((now - start.get()) / ms).min(1.0);
        (f.borrow_mut())(t);
        if t < 1.0 { tick(slot, g, ms, start, f); }
    });
    let _ = win().request_animation_frame(cb.unchecked_ref());
}

// ---------- markup ----------

fn fig(title: &str, inner: &str) -> String {
    format!(r#"<figure class="fig demo"><figcaption class="tab">{} · {}</figcaption>{}</figure>"#, tr("Bench demo", "演示"), title, inner)
}
fn rng(id: &str, label: &str, min: &str, max: &str, step: &str, v: &str) -> String {
    format!(r#"<label for="{id}"><span class="lbl">{} <b id="{id}V"></b></span><input type="range" id="{id}" min="{min}" max="{max}" step="{step}" value="{v}"></label>"#, esc(label))
}
fn num(id: &str, label: &str, v: &str, min: &str, step: &str) -> String {
    format!(r#"<label for="{id}"><span class="lbl">{}</span><input id="{id}" type="number" value="{v}" min="{min}" step="{step}"></label>"#, esc(label))
}

pub fn html(kind: &str) -> String {
    match kind {
        "wrap" => fig(tr("8-bit overflow", "8 位溢出"), &format!(r#"<div class="tool">{}</div><div class="wrapgrid" id="wGrid"></div>"#,
            rng("wAdd", tr("Add to every pixel", "给每个像素加上"), "0", "200", "5", "100"))),
        "hsv" => fig(tr("HSV threshold", "HSV 阈值"), &format!(r#"<div class="kdemo"><canvas id="hSrc" width="200" height="120"></canvas><canvas id="hOut" width="200" height="120"></canvas></div><div class="tool">{}{}{}</div>"#,
            rng("hLo", tr("Hue low", "色相下限"), "0", "179", "1", "5"), rng("hHi", tr("Hue high", "色相上限"), "0", "179", "1", "20"), rng("hS", tr("Min saturation", "最小饱和度"), "0", "255", "5", "120"))),
        "kernel" => {
            let cells: String = (0..9).map(|i| format!(r#"<input type="number" step="0.1" id="k{i}" aria-label="k{i}">"#)).collect();
            fig(tr("Edit the kernel", "编辑卷积核"), &format!(r#"<div class="kdemo"><canvas class="pxl" id="kSrc" width="84" height="84"></canvas><div class="kgrid" id="kGrid">{cells}</div><canvas class="pxl" id="kOut" width="84" height="84"></canvas></div><div class="tool"><label for="kSel"><span class="lbl">{}</span><select id="kSel"><option value="blur">Box blur</option><option value="sharp">Sharpen</option><option value="sx">Sobel x</option><option value="sy">Sobel y</option><option value="lap">Laplacian</option><option value="id">Identity</option></select></label></div>"#, tr("Preset", "预设")))
        }
        "pinhole" => fig(tr("Distance calculator", "距离计算器"), &format!(r#"<div class="tool">{}{}{}<div><span class="lbl">{}</span><div class="out" id="pOut"></div></div></div>"#,
            num("pf", tr("Focal length f (px)", "焦距 f（像素）"), "800", "1", "1"), num("pW", tr("Real width W (cm)", "实际宽度 W（厘米）"), "5", "0.1", "0.1"),
            num("pw", tr("Width in image w (px)", "图像中宽度 w（像素）"), "100", "1", "1"), tr("Distance Z", "距离 Z"))),
        "gd" => fig(tr("Gradient descent", "梯度下降"), &format!(r#"<div class="kdemo"><canvas id="gPlot" width="360" height="220"></canvas><canvas id="gLoss" width="200" height="220"></canvas></div><div class="tool">{}<button type="button" id="gStep">{}</button><button type="button" id="gRun">{}</button><button type="button" id="gReset">{}</button></div><p class="readout" id="gOut"></p>"#,
            rng("gLr", tr("Learning rate", "学习率"), "0", "5", "1", "2"), tr("Step", "单步"), tr("Run 100", "运行 100 步"), tr("Reset", "重置"))),
        "conv" => fig(tr("Layer output size", "卷积层输出尺寸"), &format!(r#"<div class="tool">{}{}{}{}<div><span class="lbl">O = (W − F + 2P) / S + 1</span><div class="out" id="cOut"></div></div></div><p class="readout" id="cNote"></p>"#,
            num("cW", "W", "28", "1", "1"), num("cF", "F", "3", "1", "1"), num("cP", "P", "1", "0", "1"), num("cS", "S", "1", "1", "1"))),
        "iou" => fig(tr("Drag the orange box", "拖动橙色框"), r#"<div class="kdemo"><canvas id="iCv" width="360" height="220" style="touch-action:none;cursor:grab"></canvas><div><span class="lbl">IoU</span><div class="out" id="iOut"></div><p class="readout" id="iNote" style="padding:6px 0 0"></p></div></div>"#),
        "pctl" => fig(tr("Proportional control", "比例控制"), &format!(r#"<div class="kdemo"><canvas id="pCv" width="460" height="200"></canvas></div><div class="tool">{}{}</div><p class="readout" id="pNote"></p>"#,
            rng("pKp", tr("Kp (deg per px)", "Kp（度/像素）"), "0.01", "0.25", "0.01", "0.03"), rng("pDb", tr("Dead band (px)", "死区（像素）"), "0", "40", "1", "15"))),
        "frame" => fig(tr("Camera frame to base frame", "相机坐标系到基座坐标系"), &format!(r#"<div class="kdemo"><canvas id="fCv" width="380" height="260"></canvas><div><span class="lbl">p_base (m)</span><div class="out" id="fOut"></div></div></div><div class="tool">{}{}</div>"#,
            rng("fAng", tr("Camera rotation (deg)", "相机旋转（度）"), "-180", "180", "5", "30"), rng("fPx", tr("Point x in camera frame (m)", "点在相机系中的 x（米）"), "0", "0.6", "0.05", "0.4"))),
        _ => String::new(),
    }
}

// ---------- wiring ----------

/// Wire every demo that is on the page and not yet marked `data-wired`, then draw its first frame.
pub fn init() {
    let roots: [(&str, fn()); 9] = [("wAdd", wrap), ("hSrc", hsv), ("kSrc", kernel), ("pf", pinhole), ("gPlot", gd), ("cW", conv), ("iCv", iou), ("pCv", pctl), ("fCv", frame)];
    for (id, f) in roots {
        if let Some(e) = by_id(id) {
            if e.has_attribute("data-wired") { continue; }
            let _ = e.set_attribute("data-wired", "1");
            f();
        }
    }
}

// wrap: show how uint8 addition wraps around while cv2.add saturates
fn wrap() {
    const BASE: [i32; 8] = [0, 40, 80, 120, 160, 200, 230, 255];
    fn row(label: &str, vals: &[i32]) -> String {
        let cells: String = vals.iter().map(|v| format!(r#"<span style="background:rgb({v},{v},{v});color:{}">{v}</span>"#, if *v > 128 { "#000" } else { "#fff" })).collect();
        format!(r#"<span class="rl">{label}</span>{cells}"#)
    }
    bind(&["wAdd"], || {
        show("wAdd");
        let n = val("wAdd") as i32;
        let a: Vec<i32> = BASE.iter().map(|v| (v + n) % 256).collect();
        let b: Vec<i32> = BASE.iter().map(|v| (v + n).min(255)).collect();
        if let Some(g) = by_id("wGrid") { g.set_inner_html(&(row(tr("original", "原始值"), &BASE) + &row("a + n", &a) + &row("cv2.add", &b))); }
    });
}

// hsv: threshold a small synthetic scene by hue range and minimum saturation
fn hsv() {
    let c = ctx("hSrc");
    c.set_fill_style_str("rgb(120,120,125)"); c.fill_rect(0.0, 0.0, 200.0, 120.0);
    for (x, y, r, col) in [(45., 60., 28., "rgb(255,140,0)"), (105., 42., 22., "rgb(40,170,70)"), (160., 70., 26., "rgb(40,90,220)"), (105., 96., 15., "rgb(150,120,90)")] {
        c.set_fill_style_str(col); c.begin_path(); let _ = c.arc(x, y, r, 0.0, 7.0); c.fill();
    }
    let src = c.get_image_data(0.0, 0.0, 200.0, 120.0).unwrap().data().0;
    let oc = ctx("hOut");
    bind(&["hLo", "hHi", "hS"], move || {
        for id in ["hLo", "hHi", "hS"] { show(id); }
        let (lo, hi, sm) = (val("hLo"), val("hHi"), val("hS"));
        let mut out = vec![255u8; src.len()];
        for (i, p) in src.chunks(4).enumerate() {
            let (r, g, b) = (p[0] as f64, p[1] as f64, p[2] as f64);
            let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
            let d = mx - mn;
            let mut h = 0.0;
            if d != 0.0 {
                h = if mx == r { ((g - b) / d) % 6.0 } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
                h *= 60.0; if h < 0.0 { h += 360.0; }
            }
            let s = if mx != 0.0 { 255.0 * d / mx } else { 0.0 };
            let on = if h / 2.0 >= lo && h / 2.0 <= hi && s >= sm { 255 } else { 0 };
            out[i * 4] = on; out[i * 4 + 1] = on; out[i * 4 + 2] = on;
        }
        if let Ok(im) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&out[..]), 200, 120) { let _ = oc.put_image_data(&im, 0.0, 0.0); }
    });
}

// kernel: 3x3 convolution of a synthetic image with an editable kernel (edge-clamped)
fn kernel() {
    const N: usize = 84;
    let mut g = vec![0f32; N * N];
    for y in 0..N { for x in 0..N {
        let (xf, yf) = (x as f32, y as f32);
        let mut v = 40.0 + xf * 0.6;
        if x > 14 && x < 40 && y > 14 && y < 40 { v = 220.0; }
        if (xf - 58.0).powi(2) + (yf - 56.0).powi(2) < 17.0 * 17.0 { v = 150.0; }
        if (xf - yf + 30.0).abs() < 2.0 { v = 255.0; }
        g[y * N + x] = v;
    } }
    let put = |id: &str, a: &[f32]| {
        let mut buf = vec![255u8; N * N * 4];
        for (i, v) in a.iter().enumerate() { let p = v.clamp(0.0, 255.0) as u8; buf[i * 4] = p; buf[i * 4 + 1] = p; buf[i * 4 + 2] = p; }
        if let Ok(im) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&buf[..]), N as u32, N as u32) { let _ = ctx(id).put_image_data(&im, 0.0, 0.0); }
    };
    put("kSrc", &g);
    let run = Rc::new(move || {
        let k: Vec<f32> = (0..9).map(|i| val(&format!("k{i}")) as f32).collect();
        let abs = k.iter().sum::<f32>().abs() < 1e-6;
        let mut o = vec![0f32; N * N];
        for y in 0..N as i32 { for x in 0..N as i32 {
            let mut s = 0.0;
            for i in -1..=1 { for j in -1..=1 {
                let yy = (y + i).clamp(0, N as i32 - 1) as usize; let xx = (x + j).clamp(0, N as i32 - 1) as usize;
                s += k[((i + 1) * 3 + j + 1) as usize] * g[yy * N + xx];
            } }
            o[y as usize * N + x as usize] = if abs { s.abs() } else { s };
        } }
        put("kOut", &o);
    });
    let load = { let run = run.clone(); Rc::new(move || {
        let sel = by_id("kSel").unwrap().dyn_into::<HtmlSelectElement>().unwrap().value();
        let k: [f64; 9] = match sel.as_str() {
            "blur" => [(1000.0 / 9.0f64).round() / 1000.0; 9],
            "sharp" => [0., -1., 0., -1., 5., -1., 0., -1., 0.], "sx" => [-1., 0., 1., -2., 0., 2., -1., 0., 1.],
            "sy" => [-1., -2., -1., 0., 0., 0., 1., 2., 1.], "lap" => [0., 1., 0., 1., -4., 1., 0., 1., 0.],
            _ => [0., 0., 0., 0., 1., 0., 0., 0., 0.],
        };
        for (i, v) in k.iter().enumerate() { if let Some(e) = by_id(&format!("k{i}")).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { e.set_value(&v.to_string()); } }
        run();
    }) };
    { let l = load.clone(); on("kSel", "change", move |_| l()); }
    for i in 0..9 { let r = run.clone(); on(&format!("k{i}"), "input", move |_| r()); }
    load();
}

// pinhole: Z = f * W / w
fn pinhole() {
    bind(&["pf", "pW", "pw"], || {
        let z = val("pf") * val("pW") / val("pw");
        txt("pOut", &if z.is_finite() && z > 0.0 { format!("{} cm", fmt(z, 1)) } else { "n/a".into() });
    });
}

// gd: least-squares line fit by batch gradient descent; Run 100 animates over ~1 s
struct Gd { xs: Vec<f64>, ys: Vec<f64>, w: f64, b: f64, n: u32, hist: Vec<f64> }
impl Gd {
    fn loss(&self) -> f64 { self.xs.iter().zip(&self.ys).map(|(x, y)| (self.w * x + self.b - y).powi(2)).sum::<f64>() / self.xs.len() as f64 }
    fn reset(&mut self) { self.w = 0.0; self.b = 0.0; self.n = 0; self.hist = vec![self.loss()]; }
    fn step(&mut self, lr: f64, k: u32) {
        for _ in 0..k {
            let (mut dw, mut db) = (0.0, 0.0);
            for (x, y) in self.xs.iter().zip(&self.ys) { let e = self.w * x + self.b - y; dw += 2.0 * e * x; db += 2.0 * e; }
            let m = self.xs.len() as f64;
            self.w -= lr * dw / m; self.b -= lr * db / m; self.n += 1;
            if self.hist.len() < 400 { let l = self.loss(); self.hist.push(l); }
            if !self.w.is_finite() { break; }
        }
    }
}
const LRS: [f64; 6] = [0.001, 0.005, 0.01, 0.02, 0.03, 0.05];
fn lr() -> f64 { LRS[(val("gLr") as usize).min(5)] }
fn gd_draw(s: &Gd) {
    let k = cols();
    let (xm, ym) = (|x: f64| 20.0 + x * 32.0, |y: f64| 205.0 - y * 5.0);
    let c = ctx("gPlot");
    c.clear_rect(0.0, 0.0, 360.0, 220.0); c.set_stroke_style_str(&k.mu); c.set_line_width(1.0);
    c.begin_path(); c.move_to(20.0, 10.0); c.line_to(20.0, 205.0); c.line_to(350.0, 205.0); c.stroke();
    c.set_fill_style_str(&k.fg);
    for (x, y) in s.xs.iter().zip(&s.ys) { c.begin_path(); let _ = c.arc(xm(*x), ym(*y), 3.0, 0.0, 7.0); c.fill(); }
    c.save(); c.begin_path(); c.rect(20.0, 0.0, 340.0, 206.0); c.clip();
    c.set_stroke_style_str(&k.or); c.set_line_width(3.0); c.begin_path(); c.move_to(xm(0.0), ym(s.b)); c.line_to(xm(10.0), ym(s.w * 10.0 + s.b)); c.stroke(); c.restore();
    let l = ctx("gLoss");
    l.clear_rect(0.0, 0.0, 200.0, 220.0); l.set_stroke_style_str(&k.mu); l.set_line_width(1.0);
    l.begin_path(); l.move_to(10.0, 10.0); l.line_to(10.0, 205.0); l.line_to(195.0, 205.0); l.stroke();
    l.set_stroke_style_str(&k.bl); l.set_line_width(2.0); l.begin_path();
    for (i, v) in s.hist.iter().enumerate() {
        let px = 10.0 + 185.0 * i as f64 / (s.hist.len().max(2) - 1) as f64;
        let py = 205.0 - (((v.max(0.1)).log10() + 1.0) * 28.0).clamp(0.0, 195.0);
        if i > 0 { l.line_to(px, py) } else { l.move_to(px, py) }
    }
    l.stroke(); l.set_fill_style_str(&k.mu); l.set_font("11px monospace"); let _ = l.fill_text("log loss", 16.0, 20.0);
    let lv = *s.hist.last().unwrap();
    let bad = !lv.is_finite() || lv > 1e6;
    txt("gLrV", &lr().to_string());
    txt("gOut", &format!("step {}   loss {}   w {}   b {}", s.n, if bad { tr("diverged", "已发散").to_string() } else { fmt(lv, 3) }, if bad { "…".into() } else { fmt(s.w, 2) }, if bad { "…".into() } else { fmt(s.b, 2) }));
}
fn gd() {
    // deterministic LCG, same data as the original
    let mut seed: u64 = 7;
    let mut rnd = move || { seed = (seed * 1103515245 + 12345) % 2147483648; seed as f64 / 2147483648.0 };
    let (mut xs, mut ys) = (vec![], vec![]);
    for _ in 0..30 { let x = rnd() * 10.0; xs.push(x); ys.push(3.0 * x + 2.0 + (rnd() - 0.5) * 3.0); }
    let mut s = Gd { xs, ys, w: 0.0, b: 0.0, n: 0, hist: vec![] };
    s.reset();
    let s = Rc::new(RefCell::new(s));
    { let s = s.clone(); on("gStep", "click", move |_| { cancel(GD); s.borrow_mut().step(lr(), 1); gd_draw(&s.borrow()); }); }
    { let s = s.clone(); on("gRun", "click", move |_| {
        let (s, l, done) = (s.clone(), lr(), Rc::new(Cell::new(0u32)));
        animate(GD, 1000.0, move |t| {
            let target = if t >= 1.0 { 100 } else { (t * 100.0) as u32 };
            s.borrow_mut().step(l, target - done.get()); done.set(target); gd_draw(&s.borrow());
        });
    }); }
    let rs = { let s = s.clone(); Rc::new(move || { cancel(GD); s.borrow_mut().reset(); gd_draw(&s.borrow()); }) };
    { let r = rs.clone(); on("gReset", "click", move |_| r()); }
    { let r = rs.clone(); on("gLr", "input", move |_| r()); }
    rs();
}

// conv: output size O = (W - F + 2P) / S + 1
fn conv() {
    bind(&["cW", "cF", "cP", "cS"], || {
        let o = (val("cW") - val("cF") + 2.0 * val("cP")) / val("cS").max(1.0) + 1.0;
        txt("cOut", &if o.is_finite() { ((o * 100.0).round() / 100.0).to_string() } else { "n/a".into() });
        txt("cNote", if o.is_finite() && o.fract() == 0.0 && o > 0.0 { "" } else { tr("not a whole number: this layer does not fit", "不是整数：这一层尺寸不匹配") });
    });
}

// iou: intersection over union of a fixed box A and a draggable box B
fn iou() {
    let a = [60.0f64, 50.0, 200.0, 170.0];
    let b = Rc::new(Cell::new([130.0f64, 90.0, 280.0, 200.0]));
    let grab: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
    let draw = { let b = b.clone(); Rc::new(move || {
        let (b, k, c) = (b.get(), cols(), ctx("iCv"));
        c.clear_rect(0.0, 0.0, 360.0, 220.0);
        let (ix1, iy1, ix2, iy2) = (a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3]));
        let inter = (ix2 - ix1).max(0.0) * (iy2 - iy1).max(0.0);
        let uni = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - inter;
        if inter > 0.0 { c.set_global_alpha(0.35); c.set_fill_style_str(&k.or); c.fill_rect(ix1, iy1, ix2 - ix1, iy2 - iy1); c.set_global_alpha(1.0); }
        c.set_line_width(2.5); c.set_stroke_style_str(&k.fg); c.stroke_rect(a[0], a[1], a[2] - a[0], a[3] - a[1]);
        c.set_stroke_style_str(&k.or); c.stroke_rect(b[0], b[1], b[2] - b[0], b[3] - b[1]);
        txt("iOut", &fmt(inter / uni, 2)); txt("iNote", &format!("∩ {inter} px²   ∪ {uni} px²"));
    }) };
    // pointer position in canvas pixel units
    fn pos(e: &PointerEvent) -> (f64, f64) {
        let r = by_id("iCv").unwrap().get_bounding_client_rect();
        ((e.client_x() as f64 - r.left()) * 360.0 / r.width(), (e.client_y() as f64 - r.top()) * 220.0 / r.height())
    }
    { let (b, g) = (b.clone(), grab.clone()); on("iCv", "pointerdown", move |e| {
        let e: PointerEvent = e.unchecked_into(); let (px, py) = pos(&e); let bb = b.get();
        if px >= bb[0] && px <= bb[2] && py >= bb[1] && py <= bb[3] { g.set(Some((px - bb[0], py - bb[1]))); let _ = by_id("iCv").unwrap().set_pointer_capture(e.pointer_id()); }
    }); }
    { let (b, g, d) = (b.clone(), grab.clone(), draw.clone()); on("iCv", "pointermove", move |e| {
        let Some((gx, gy)) = g.get() else { return };
        let e: PointerEvent = e.unchecked_into(); let (px, py) = pos(&e); let bb = b.get();
        let (w, h) = (bb[2] - bb[0], bb[3] - bb[1]);
        let x = (px - gx).round().clamp(0.0, 360.0 - w); let y = (py - gy).round().clamp(0.0, 220.0 - h);
        b.set([x, y, x + w, y + h]); d();
    }); }
    { let g = grab.clone(); on("iCv", "pointerup", move |_| g.set(None)); }
    draw();
}

// pctl: error decays by f = 1 - 10 Kp each frame until inside the dead band; curve draws in progressively
fn pctl() {
    bind(&["pKp", "pDb"], || {
        for id in ["pKp", "pDb"] { show(id); }
        let (kp, dbv) = (val("pKp"), val("pDb"));
        let f = 1.0 - 10.0 * kp;
        let mut e = 200.0f64;
        let mut ys = Vec::with_capacity(40);
        for _ in 0..40 { ys.push(e.clamp(-320.0, 320.0)); if e.abs() > dbv { e *= f; } }
        txt("pNote", &format!("{} · {}", if f >= 0.0 { tr("settles smoothly", "平稳收敛") } else if f > -1.0 { tr("overshoots, then settles", "过冲后收敛") } else { tr("unstable: oscillation grows", "不稳定：振荡越来越大") },
            tr("error in px over 40 frames, assuming 10 px per degree", "40 帧内的像素误差，假设每度 10 像素")));
        animate(PCTL, 700.0, move |t| {
            let k = cols(); let c = ctx("pCv");
            let yy = |e: f64| 100.0 - e * 90.0 / 320.0;
            c.clear_rect(0.0, 0.0, 460.0, 200.0);
            c.set_global_alpha(0.18); c.set_fill_style_str(&k.mu); c.fill_rect(10.0, yy(dbv), 440.0, yy(-dbv) - yy(dbv)); c.set_global_alpha(1.0);
            c.set_stroke_style_str(&k.mu); c.set_line_width(1.0); c.begin_path(); c.move_to(10.0, 100.0); c.line_to(450.0, 100.0); c.stroke();
            c.set_stroke_style_str(&k.or); c.set_line_width(2.5); c.begin_path();
            let end = t * 39.0;
            let px = |i: f64| 10.0 + i * 440.0 / 39.0;
            for (i, y) in ys.iter().enumerate() {
                let fi = i as f64;
                if fi <= end { if i > 0 { c.line_to(px(fi), yy(*y)) } else { c.move_to(px(fi), yy(*y)) } }
                else { // partial last segment
                    let (p, q) = (ys[i - 1], *y); let fr = end - (fi - 1.0);
                    c.line_to(px(end), yy(p + (q - p) * fr)); break;
                }
            }
            c.stroke(); c.set_fill_style_str(&k.fg); c.set_font("11px monospace");
            let _ = c.fill_text("+200 px", 14.0, 30.0); let _ = c.fill_text("0", 14.0, 96.0);
        });
    });
}

// frame: rotate and translate a camera-frame point into the base frame
fn frame() {
    bind(&["fAng", "fPx"], || {
        for id in ["fAng", "fPx"] { show(id); }
        let (a, px, py, t) = (val("fAng").to_radians(), val("fPx"), 0.15, [0.7, 0.35]);
        let (k, c) = (cols(), ctx("fCv"));
        let p = |x: f64, y: f64| (40.0 + x * 260.0, 230.0 - y * 260.0);
        let r = |x: f64, y: f64| (a.cos() * x - a.sin() * y + t[0], a.sin() * x + a.cos() * y + t[1]);
        let line = |p0: (f64, f64), q0: (f64, f64), col: &str, w: f64, dash: &[f64]| {
            let (p0, q0) = (p(p0.0, p0.1), p(q0.0, q0.1));
            c.set_stroke_style_str(col); c.set_line_width(w);
            let d = js_sys::Array::new(); for v in dash { d.push(&JsValue::from_f64(*v)); }
            let _ = c.set_line_dash(&d); c.begin_path(); c.move_to(p0.0, p0.1); c.line_to(q0.0, q0.1); c.stroke();
            let _ = c.set_line_dash(&js_sys::Array::new());
        };
        c.clear_rect(0.0, 0.0, 380.0, 260.0); c.set_font("12px monospace");
        line((0., 0.), (0.3, 0.), &k.fg, 3.0, &[]); line((0., 0.), (0., 0.3), &k.fg, 1.5, &[]);
        c.set_fill_style_str(&k.fg); let (x, y) = p(0.31, -0.02); let _ = c.fill_text("base x", x, y); let (x, y) = p(-0.05, 0.31); let _ = c.fill_text("y", x, y);
        line((t[0], t[1]), r(0.3, 0.), &k.bl, 3.0, &[]); line((t[0], t[1]), r(0., 0.3), &k.bl, 1.5, &[]);
        c.set_fill_style_str(&k.bl); let l = r(0.34, 0.); let (x, y) = p(l.0, l.1); let _ = c.fill_text("cam x", x, y);
        let pb = r(px, py); line((0., 0.), pb, &k.or, 1.5, &[5.0, 5.0]);
        let (x, y) = p(pb.0, pb.1); c.set_fill_style_str(&k.or); c.begin_path(); let _ = c.arc(x, y, 6.0, 0.0, TAU); c.fill();
        txt("fOut", &format!("({}, {})", fmt(pb.0, 2), fmt(pb.1, 2)));
    });
}
