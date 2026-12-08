//! Ambient motion: the drifting node network behind the page, the pointer
//! spotlight and tilt on cards, and the scroll progress line.
//! Everything here is cosmetic and switches itself off for reduced motion.
use crate::dom::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, HtmlElement, MouseEvent};

struct Node { x: f64, y: f64, vx: f64, vy: f64 }
struct Net { w: f64, h: f64, nodes: Vec<Node>, mx: f64, my: f64, tick: u32 }

fn rnd() -> f64 { js_sys::Math::random() }
fn reduced() -> bool { win().match_media("(prefers-reduced-motion: reduce)").ok().flatten().map(|m| m.matches()).unwrap_or(false) }

fn size(c: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d, net: &mut Net) {
    let w = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1280.0);
    let h = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
    let dpr = 1.0; // a soft background does not need retina pixels
    c.set_width((w * dpr) as u32);
    c.set_height((h * dpr) as u32);
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    let n = ((w * h / 34000.0) as usize).clamp(18, 46);
    net.w = w;
    net.h = h;
    net.nodes = (0..n).map(|_| Node { x: rnd() * w, y: rnd() * h, vx: (rnd() - 0.5) * 0.5, vy: (rnd() - 0.5) * 0.5 }).collect();
}

fn frame(ctx: &CanvasRenderingContext2d, net: &mut Net) {
    net.tick = net.tick.wrapping_add(1);
    if net.tick % 2 == 1 { return; } // ~30 fps is plenty for a slow drift
    let light = doc().document_element().and_then(|r| r.get_attribute("data-theme")).as_deref() == Some("light");
    let (blue, orange) = if light { ("18,96,196", "194,80,10") } else { ("74,163,255", "255,138,61") };
    ctx.clear_rect(0.0, 0.0, net.w, net.h);
    for n in net.nodes.iter_mut() {
        n.x += n.vx; n.y += n.vy;
        if n.x < 0.0 || n.x > net.w { n.vx = -n.vx; }
        if n.y < 0.0 || n.y > net.h { n.vy = -n.vy; }
    }
    ctx.set_line_width(1.0);
    let k = net.nodes.len();
    for i in 0..k {
        let (ax, ay) = (net.nodes[i].x, net.nodes[i].y);
        for j in (i + 1)..k {
            let (dx, dy) = (ax - net.nodes[j].x, ay - net.nodes[j].y);
            let d2 = dx * dx + dy * dy;
            if d2 < 16900.0 {
                ctx.set_stroke_style_str(&format!("rgba({blue},{:.3})", (1.0 - d2.sqrt() / 130.0) * 0.26));
                ctx.begin_path(); ctx.move_to(ax, ay); ctx.line_to(net.nodes[j].x, net.nodes[j].y); ctx.stroke();
            }
        }
        let (dx, dy) = (ax - net.mx, ay - net.my);
        let d2 = dx * dx + dy * dy;
        if d2 < 32400.0 {
            ctx.set_stroke_style_str(&format!("rgba({orange},{:.3})", (1.0 - d2.sqrt() / 180.0) * 0.55));
            ctx.begin_path(); ctx.move_to(ax, ay); ctx.line_to(net.mx, net.my); ctx.stroke();
        }
        ctx.set_fill_style_str(&format!("rgba({blue},0.55)"));
        ctx.fill_rect(ax - 1.5, ay - 1.5, 3.0, 3.0);
    }
}

/// The hero drawing is live: the two-link arm solves inverse kinematics to reach the pointer,
/// and the detected part follows it. Pointer events only record where the pointer is; one
/// animation-frame loop does the maths and eases the arm toward it, then stops when idle.
#[derive(Default)]
struct Hero { px: f64, py: f64, over: bool, running: bool, a1: f64, a2: f64, tx: f64, ty: f64, init: bool }
thread_local! {
    static HERO: RefCell<Hero> = RefCell::new(Hero::default());
    static HERO_CB: RefCell<Option<Closure<dyn FnMut()>>> = RefCell::new(None);
}
fn set_tf(sel: &str, v: &str) {
    if let Some(e) = doc().query_selector(sel).ok().flatten().and_then(|e| e.dyn_into::<web_sys::SvgElement>().ok()) {
        if v.is_empty() { let _ = e.style().remove_property("transform"); } else { let _ = e.style().set_property("transform", v); }
    }
}
fn hero_stop() {
    if let Some(svg) = doc().query_selector(".hero-fig").ok().flatten() { let _ = svg.class_list().remove_1("live"); }
    for s in [".hero-fig .arm1", ".hero-fig .arm2", ".hero-fig .tgt"] { set_tf(s, ""); }
    HERO.with(|h| { let mut h = h.borrow_mut(); h.running = false; h.init = false; });
}
fn hero_frame() {
    let (px, py, over) = HERO.with(|h| { let h = h.borrow(); (h.px, h.py, h.over) });
    let frame = doc().query_selector(".hero-f").ok().flatten();
    let (Some(frame), true) = (frame, over) else { hero_stop(); return };
    let r = frame.get_bounding_client_rect();
    let tx = ((px - r.left()) / r.width().max(1.0) * 520.0).clamp(30.0, 490.0);
    let ty = ((py - r.top()) / r.height().max(1.0) * 380.0).clamp(50.0, 330.0);
    let (l1, l2) = (100.0_f64, 98.49_f64);
    let (x, y) = (tx - 120.0, 300.0 - ty);
    let raw = (x * x + y * y).sqrt().max(1.0);
    let d = raw.clamp((l1 - l2).abs() + 1.0, l1 + l2 - 1.0);
    // Keep the part inside the arm's reach so the gripper always lands on it.
    let (x, y) = (x * d / raw, y * d / raw);
    let elbow = -((d * d - l1 * l1 - l2 * l2) / (2.0 * l1 * l2)).clamp(-1.0, 1.0).acos();
    let p1 = y.atan2(x) - (l2 * elbow.sin()).atan2(l1 + l2 * elbow.cos());
    let r1 = 90.0 - p1.to_degrees();
    let r2 = (23.96 - r1) - (p1 + elbow).to_degrees();
    let (gx, gy) = (120.0 + x - 322.0, 300.0 - y - 185.0);
    let (a1, a2, cx, cy) = HERO.with(|h| {
        let mut h = h.borrow_mut();
        if !h.init { h.init = true; h.a1 = 9.0; h.a2 = 6.0; h.tx = 0.0; h.ty = 0.0; }
        let k = 0.28; // ease toward the target each frame
        h.a1 += (r1 - h.a1) * k; h.a2 += (r2 - h.a2) * k; h.tx += (gx - h.tx) * 0.5; h.ty += (gy - h.ty) * 0.5;
        (h.a1, h.a2, h.tx, h.ty)
    });
    if let Some(svg) = doc().query_selector(".hero-fig").ok().flatten() { let _ = svg.class_list().add_1("live"); }
    set_tf(".hero-fig .arm1", &format!("rotate({a1:.2}deg)"));
    set_tf(".hero-fig .arm2", &format!("rotate({a2:.2}deg)"));
    set_tf(".hero-fig .tgt", &format!("translate({cx:.1}px,{cy:.1}px)"));
    HERO_CB.with(|c| if let Some(cb) = c.borrow().as_ref() { let _ = win().request_animation_frame(cb.as_ref().unchecked_ref()); });
}
fn hero_arm(e: &Event, m: &MouseEvent) {
    let over = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest(".hero-f").ok().flatten()).is_some();
    let start = HERO.with(|h| {
        let mut h = h.borrow_mut();
        h.px = m.client_x() as f64; h.py = m.client_y() as f64; h.over = over;
        if over && !h.running { h.running = true; true } else { false }
    });
    if start {
        HERO_CB.with(|c| { if c.borrow().is_none() { *c.borrow_mut() = Some(Closure::new(hero_frame)); } });
        HERO_CB.with(|c| if let Some(cb) = c.borrow().as_ref() { let _ = win().request_animation_frame(cb.as_ref().unchecked_ref()); });
    }
}

pub fn start() {
    // Pointer spotlight and tilt: cards read --mx/--my/--rx/--ry from their own style.
    let net = Rc::new(RefCell::new(Net { w: 0.0, h: 0.0, nodes: vec![], mx: -999.0, my: -999.0, tick: 0 }));
    let n2 = net.clone();
    let mv = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        let Some(m) = e.dyn_ref::<MouseEvent>() else { return };
        { let mut n = n2.borrow_mut(); n.mx = m.client_x() as f64; n.my = m.client_y() as f64; }
        hero_arm(&e, m);
        if HERO.with(|h| h.borrow().over) { return; }
        let Some(card) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest(".track,.mcard,.tool-c,.ref,.cont,.stat").ok().flatten()) else { return };
        let r = card.get_bounding_client_rect();
        let (x, y) = (m.client_x() as f64 - r.left(), m.client_y() as f64 - r.top());
        if let Ok(h) = card.dyn_into::<HtmlElement>() {
            let s = h.style();
            let _ = s.set_property("--mx", &format!("{x:.0}px"));
            let _ = s.set_property("--my", &format!("{y:.0}px"));
            let _ = s.set_property("--ry", &format!("{:.2}deg", (x / r.width().max(1.0) - 0.5) * 7.0));
            let _ = s.set_property("--rx", &format!("{:.2}deg", (0.5 - y / r.height().max(1.0)) * 7.0));
        }
    });
    let _ = doc().add_event_listener_with_callback("pointermove", mv.as_ref().unchecked_ref());
    mv.forget();

    // Scroll progress line under the title block.
    let sc = Closure::<dyn FnMut()>::new(|| {
        let Some(root) = doc().document_element() else { return };
        let max = (root.scroll_height() - root.client_height()).max(1) as f64;
        let p = (win().scroll_y().unwrap_or(0.0) / max).clamp(0.0, 1.0);
        if let Some(b) = by_id("sp").and_then(|e| e.dyn_into::<HtmlElement>().ok()) { let _ = b.style().set_property("transform", &format!("scaleX({p:.4})")); }
    });
    let _ = win().add_event_listener_with_callback("scroll", sc.as_ref().unchecked_ref());
    sc.forget();

    if reduced() { return; }
    let Some(c) = by_id("net").and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok()) else { return };
    let Some(ctx) = c.get_context("2d").ok().flatten().and_then(|x| x.dyn_into::<CanvasRenderingContext2d>().ok()) else { return };
    size(&c, &ctx, &mut net.borrow_mut());
    let (c2, ctx2, n3) = (c.clone(), ctx.clone(), net.clone());
    let rs = Closure::<dyn FnMut()>::new(move || size(&c2, &ctx2, &mut n3.borrow_mut()));
    let _ = win().add_event_listener_with_callback("resize", rs.as_ref().unchecked_ref());
    rs.forget();

    let f: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let g = f.clone();
    *g.borrow_mut() = Some(Closure::new(move || {
        if !doc().hidden() && win().scroll_y().unwrap_or(0.0) < 1400.0 { frame(&ctx, &mut net.borrow_mut()); }
        if let Some(cb) = f.borrow().as_ref() { let _ = win().request_animation_frame(cb.as_ref().unchecked_ref()); }
    }));
    let first = g.borrow().as_ref().map(|cb| cb.as_ref().unchecked_ref::<js_sys::Function>().clone());
    if let Some(cb) = first { let _ = win().request_animation_frame(&cb); }
}
