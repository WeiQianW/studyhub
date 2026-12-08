//! Mechatronics calculators: 26 live calculators grouped by module. Inputs and the compute
//! functions are table-driven; the pure maths between the CORE markers has no DOM dependency.
use crate::dom::*;
use crate::*;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement};

pub(crate) const URL: &str = "content/mech/calcs.json";

// ==CORE BEGIN==
use std::f64::consts::PI;
const S3: f64 = 1.7320508075688772;

pub struct Row { pub l: (String, String), pub v: (String, String) }
pub enum Item { R(Row), E(String, String) }
#[derive(Default)]
pub struct O(pub Vec<Item>);
impl O {
    fn r(&mut self, l: &str, lz: &str, v: String) { self.rz(l, lz, v, String::new()) }
    fn rz(&mut self, l: &str, lz: &str, v: String, vz: String) { self.0.push(Item::R(Row { l: (l.into(), lz.into()), v: (v, vz) })) }
    fn e(&mut self, en: &str, zh: &str) { self.0.push(Item::E(en.into(), zh.into())) }
}

/// JS `Number.prototype.toFixed` (exact decimal value, ties away from zero).
fn tofixed(x: f64, dp: usize) -> String {
    let (neg, a) = (x < 0.0, x.abs());
    let ex = format!("{:.*}", dp + 25, a);
    let (ip, fr) = ex.split_once('.').unwrap_or((&ex, ""));
    let tail = &fr[dp.min(fr.len())..];
    let mut s = if tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0') {
        let mut d = format!("{}{}", ip, &fr[..dp]).into_bytes();
        let mut i = d.len();
        loop {
            if i == 0 { d.insert(0, b'1'); break; }
            i -= 1;
            if d[i] == b'9' { d[i] = b'0'; } else { d[i] += 1; break; }
        }
        let st = String::from_utf8(d).unwrap_or_default();
        if dp == 0 { st } else { let k = st.len() - dp; format!("{}.{}", &st[..k], &st[k..]) }
    } else { format!("{:.*}", dp, a) };
    if neg { s.insert(0, '-'); }
    s
}
/// The app's number format: `dp` decimals (none from 10 000 up), a lone ".000" dropped, "—" for non-finite.
pub fn fm(x: f64, dp: usize) -> String {
    if !x.is_finite() { return "—".into(); }
    let mut s = tofixed(x, if x.abs() >= 1e4 { 0 } else { dp });
    if let Some(p) = s.find('.') { if s[p + 1..].bytes().all(|b| b == b'0') { s.truncate(p); } }
    s
}
fn fu(x: f64, dp: usize, u: &str) -> String { format!("{} {}", fm(x, dp), u) }
/// JS `String(number)`.
fn js(x: f64) -> String {
    if !x.is_finite() { return "—".into(); }
    if x == 0.0 { return "0".into(); }
    if x.abs() >= 1e21 || x.abs() < 1e-6 {
        let s = format!("{:e}", x);
        return match s.split_once('e') { Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"), _ => s };
    }
    format!("{}", x)
}
/// JS `Number(str)` for a non-empty token (decimal, 0x/0o/0b, Infinity); NaN otherwise.
fn jsn(t: &str) -> f64 {
    let t = t.trim();
    if t.is_empty() { return 0.0; }
    let b = t.as_bytes();
    if t.len() > 2 && b[0] == b'0' {
        let r = match b[1] { b'x' | b'X' => 16, b'b' | b'B' => 2, b'o' | b'O' => 8, _ => 0 };
        if r > 0 { return t[2..].chars().try_fold(0f64, |a, c| c.to_digit(r).map(|d| a * r as f64 + d as f64)).unwrap_or(f64::NAN); }
    }
    let (neg, rest) = match b[0] { b'-' => (true, &t[1..]), b'+' => (false, &t[1..]), _ => (false, t) };
    let v = if rest == "Infinity" { f64::INFINITY }
        else if !rest.is_empty() && rest.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')) { rest.parse::<f64>().unwrap_or(f64::NAN) }
        else { f64::NAN };
    if neg { -v } else { v }
}
/// Comma/space separated list as typed into the "resistors" and "currents" boxes.
fn lst(s: &str, inf: bool) -> Vec<f64> {
    s.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()).map(jsn).filter(|v| v.is_finite() || (inf && !v.is_nan())).collect()
}
fn group4(s: &str) -> String {
    let p = (4 - s.len() % 4) % 4;
    let z = format!("{}{}", "0".repeat(p), s);
    z.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join(" ")
}

fn c3p(x: &[f64], s: &[String], g: usize, o: &mut O) {
    let (v, i, pf) = (x[0], x[2], x[4]);
    let (vl, vp, il, ip);
    if g == 0 { vl = if s[1] == "Line" { v } else { v * S3 }; vp = vl / S3; il = i; ip = i; }
    else { vl = v; vp = v; if s[3] == "Line" { il = i; ip = i / S3; } else { ip = i; il = i * S3; } }
    o.r("Line voltage VL", "线电压", fu(vl, 2, "V")); o.r("Phase voltage VP", "相电压", fu(vp, 2, "V"));
    o.r("Line current IL", "线电流", fu(il, 3, "A")); o.r("Phase current IP", "相电流", fu(ip, 3, "A"));
    o.r("Power P", "功率", fu(S3 * vl * il * pf / 1000.0, 3, "kW"));
}
fn cres(x: &[f64], _: &[String], g: usize, o: &mut O) {
    let (vl, r) = (x[0], x[1]);
    let (vp, ip, il);
    if g == 0 { vp = vl / S3; ip = vp / r; il = ip; } else { vp = vl; ip = vp / r; il = ip * S3; }
    o.r("Phase voltage", "相电压", fu(vp, 2, "V")); o.r("Phase current", "相电流", fu(ip, 3, "A"));
    o.r("Line current", "线电流", fu(il, 3, "A")); o.r("Total power", "总功率", fu(3.0 * vp * ip / 1000.0, 3, "kW"));
}
fn ceff(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let pin = if x[0] > 0.0 { x[0] } else { x[1] * x[2] };
    let po = if x[3] > 0.0 { x[3] } else { 2.0 * PI * x[4] * x[5] / 60.0 };
    let tq = if x[3] > 0.0 { po * 60.0 / (2.0 * PI * x[4]) } else { x[5] };
    o.r("Input power", "输入功率", fu(pin, 1, "W")); o.r("Output power", "输出功率", fu(po, 1, "W"));
    o.r("Efficiency η", "效率", fu(po / pin * 100.0, 1, "%")); o.r("Torque", "转矩", fu(tq, 2, "N·m"));
    o.r("Output in HP", "输出（马力）", fu(po / 746.0, 2, "HP"));
}
fn csync(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let pol: f64 = s[0].parse().unwrap_or(2.0);
    let (f, n) = (x[1], 120.0 * x[1] / pol);
    let nr = if x[2] > 0.0 { x[2] } else { n * (1.0 - x[3] / 100.0) };
    if nr > n { let m = fm(n, 2); return o.e(&format!("Rotor speed cannot exceed synchronous speed ({m} rpm) when motoring."), &format!("电动运行时转子转速不能超过同步转速（{m} rpm）。")); }
    let (sl, sp) = (n - nr, (n - nr) / n * 100.0);
    o.r("Pole pairs p", "极对数", fm(pol / 2.0, 0)); o.r("Synchronous speed N", "同步转速", fu(n, 2, "rpm"));
    o.r("Rotor speed Nr", "转子转速", fu(nr, 1, "rpm")); o.r("Slip speed", "转差速度", fu(sl, 1, "rpm"));
    o.r("Slip s", "转差率", fu(sp, 2, "%")); o.r("Rotor frequency fr", "转子频率", fu(sp / 100.0 * f, 2, "Hz"));
}
fn cdc(x: &[f64], _: &[String], g: usize, o: &mut O) {
    let (v, i, ra, rx) = (x[0], x[1], x[2], x[3]);
    let p = fu(v * i / 1000.0, 3, "kW");
    if g == 0 {
        let f = v / rx;
        let ia = i - f;
        if ia < 0.0 { return o.e("Supply current is smaller than the field current.", "电源电流小于励磁电流。"); }
        o.r("Field current If", "励磁电流", fu(f, 3, "A")); o.r("Armature current Ia", "电枢电流", fu(ia, 3, "A"));
        o.r("Back EMF Eb", "反电动势", fu(v - ia * ra, 2, "V"));
    } else {
        let dr = i * rx;
        o.r("Ia = I", "Ia = I", fu(i, 2, "A")); o.r("Series field drop", "串励绕组压降", fu(dr, 2, "V")); o.r("Back EMF Eb", "反电动势", fu(v - i * ra - dr, 2, "V"));
    }
    o.r("Input power", "输入功率", p);
}
fn cemf(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let (pp, c) = (x[0] / 2.0, if s[4] == "Lap" { x[0] } else { 2.0 });
    o.r("Pole pairs P", "极对数", js(pp)); o.r("Parallel paths c", "并联支路数", js(c));
    o.r("EMF", "电动势", fu(2.0 * pp * x[1] / 1000.0 * x[2] * x[3] / (60.0 * c), 2, "V"));
}
fn cchop(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (t, d) = (x[1] + x[2], x[1] / (x[1] + x[2]));
    o.r("Period T", "周期", fu(t, 3, "ms")); o.r("Chopping frequency", "斩波频率", fu(1000.0 / t, 1, "Hz"));
    o.r("Duty cycle A", "占空比", fu(d * 100.0, 1, "%")); o.r("Average output V0", "平均输出", fu(x[0] * d, 2, "V"));
}
fn cstep(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (a, m) = (360.0 / x[0], x[2] * 60.0 / x[0]);
    o.r("Step angle", "步距角", fu(a, 3, "°")); o.r("Rotation for pulses", "脉冲对应的转角", fu(x[1] * a / x[3], 2, "°"));
    o.r("Motor speed", "电机转速", fu(m, 2, "rpm")); o.r("Output speed after gear", "减速后输出转速", fu(m / x[3], 2, "rpm"));
}
fn cservo(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let pw = x[0];
    if pw < 1.0 || pw > 2.0 { return o.e("The notes use 1.0–2.0 ms pulses (every 20 ms).", "讲义使用 1.0–2.0 ms 的脉冲（每 20 ms 一次）。"); }
    let a = (pw - 1.5) * 180.0;
    o.r("Shaft angle", "轴角度", format!("{}{} °", if a > 0.0 { "+" } else { "" }, fm(a, 1)));
    let (d, dz) = if a > 0.0 { ("Clockwise", "顺时针") } else if a < 0.0 { ("Anticlockwise", "逆时针") } else { ("Neutral", "中位") };
    o.rz("Direction", "方向", d.into(), dz.into());
    o.r("Duty cycle (20 ms frame)", "占空比（20 ms 周期）", fu(pw / 20.0 * 100.0, 2, "%"));
}
fn cplcp(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let (a, b) = (lst(&s[0], false).iter().fold(0.0, |p, q| p + q), lst(&s[1], false).iter().fold(0.0, |p, q| p + q));
    let (p5, p24) = (a * 5.0, b * 24.0);
    let (tot, h) = (p5 + p24, x[2] - (p5 + p24));
    o.r("Total 5 V current", "5 V 总电流", fu(a, 3, "A")); o.r("Total 24 V current", "24 V 总电流", fu(b, 3, "A"));
    o.r("5 V power", "5 V 功率", fu(p5, 3, "W")); o.r("24 V power", "24 V 功率", fu(p24, 3, "W")); o.r("Total power", "总功率", fu(tot, 3, "W"));
    if h >= 0.0 { o.rz("PSU headroom", "电源余量", format!("{} spare", fu(h, 2, "W")), format!("剩余 {}", fu(h, 2, "W"))); }
    else { o.rz("PSU headroom", "电源余量", format!("OVER by {}", fu(-h, 2, "W")), format!("超出 {}", fu(-h, 2, "W"))); }
}
fn cohm(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (mut v, mut i, mut r) = (x[0], x[1], x[2]);
    let z = [v <= 0.0, i <= 0.0, r <= 0.0];
    if z.iter().filter(|b| **b).count() > 1 { return o.e("Enter any two of V, I and R.", "请至少输入 V、I、R 中的两个。"); }
    if z[0] { v = i * r; } else if z[1] { i = v / r; } else if z[2] { r = v / i; }
    let p = v * i;
    o.r("Voltage V", "电压 V", fu(v, 3, "V"));
    o.r("Current I", "电流 I", if i.abs() < 1.0 { fu(i * 1000.0, 3, "mA") } else { fu(i, 3, "A") });
    o.r("Resistance R", "电阻 R", fu(r, 2, "Ω"));
    o.r("Power P = V × I", "功率 P = V × I", if p.abs() < 1.0 { fu(p * 1000.0, 2, "mW") } else { fu(p, 3, "W") });
}
fn cser(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let rs: Vec<f64> = lst(&s[0], true).into_iter().filter(|r| *r > 0.0).collect();
    if rs.is_empty() { return o.e("Enter at least one resistance.", "请至少输入一个电阻值。"); }
    let (v, rt) = (x[1], rs.iter().fold(0.0, |p, q| p + q));
    let rp = 1.0 / rs.iter().fold(0.0, |p, q| p + 1.0 / q);
    let j = |f: &dyn Fn(f64) -> String| rs.iter().map(|r| f(*r)).collect::<Vec<_>>().join(", ");
    o.r("Series RT", "串联总电阻 RT", fu(rt, 2, "Ω")); o.r("Series current", "串联电流", fu(v / rt * 1000.0, 3, "mA"));
    o.r("Series drops", "串联各电阻压降", j(&|r| fu(v * r / rt, 2, "V"))); o.r("Parallel RT", "并联总电阻 RT", fu(rp, 3, "Ω"));
    o.r("Parallel branch currents", "并联各支路电流", j(&|r| fu(v / r, 3, "A"))); o.r("Parallel total current", "并联总电流", fu(v / rp, 3, "A"));
}
fn crect(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let vp = x[0] * 2f64.sqrt();
    let (k, d, dz) = match s[1].as_str() { "Half-wave" => (0, "1", "1"), "Full-wave centre-tap" => (1, "2 (centre-tapped transformer)", "2（中心抽头变压器）"), _ => (2, "4", "4") };
    let po = 0f64.max(vp - x[2] * if k == 2 { 2.0 } else { 1.0 });
    o.r("Peak input Vp", "输入峰值 Vp", fu(vp, 2, "V")); o.r("Peak output", "输出峰值", fu(po, 2, "V"));
    o.r("Average DC", "平均直流电压", fu(if k == 0 { po / PI } else { 2.0 * po / PI }, 2, "V"));
    o.r("Output pulse frequency", "输出脉动频率", fu(if k == 0 { x[3] } else { 2.0 * x[3] }, 2, "Hz")); o.rz("Diodes", "二极管数量", d.into(), dz.into());
}
fn czen(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (vin, vz, r, rl) = (x[0], x[1], x[2], x[3]);
    if vin <= vz { return o.e("VIN must be greater than VZ for the zener to regulate.", "VIN 必须大于 VZ，稳压管才能稳压。"); }
    let (vr, ir, il) = (vin - vz, (vin - vz) / r * 1000.0, vz / rl * 1000.0);
    let iz = ir - il;
    if iz < 0.0 {
        o.r("VR", "VR", fu(vr, 2, "V")); o.r("IR", "IR", fu(ir, 3, "mA")); o.r("IL wanted", "所需 IL", fu(il, 3, "mA"));
        return o.e("IZ would be negative — the load takes more than R can supply, so the output falls below VZ (not regulating).", "IZ 将为负值——负载所需电流超过 R 的供电能力，输出将低于 VZ（不稳压）。");
    }
    o.r("VL = VZ", "VL = VZ", fu(vz, 2, "V")); o.r("VR = VIN − VZ", "VR = VIN − VZ", fu(vr, 2, "V")); o.r("IR = VR / R", "IR = VR / R", fu(ir, 3, "mA"));
    o.r("IL = VZ / RL", "IL = VZ / RL", fu(il, 3, "mA")); o.r("IZ = IR − IL", "IZ = IR − IL", fu(iz, 3, "mA")); o.r("Zener power", "稳压管功率", fu(vz * iz, 2, "mW"));
}
fn cbjt(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (ib, beta) = (x[0] / 1e6, x[1]);
    let ic = beta * ib;
    o.r("IC = β × IB", "IC = β × IB", fu(ic * 1e3, 3, "mA")); o.r("IE = IC + IB", "IE = IC + IB", fu((ic + ib) * 1e3, 3, "mA"));
    o.r("α = β / (1 + β)", "α = β / (1 + β)", fm(beta / (1.0 + beta), 4));
}
fn cbase(_: &[f64], s: &[String], _: usize, o: &mut O) {
    let b: u32 = s[1].parse().unwrap_or(10);
    let n = s[0].trim();
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_hexdigit() && c.to_digit(16).map_or(false, |d| d < b)) { return o.e(&format!("Digits not valid for base {b}."), &format!("数字不符合 {b} 进制。")); }
    let v = n.chars().fold(0u128, |a, c| a.saturating_mul(b as u128).saturating_add(c.to_digit(16).unwrap_or(0) as u128));
    if v > 9007199254740991 { return o.e("Number too large.", "数值过大。"); }
    o.r("Decimal", "十进制", v.to_string()); o.r("Binary", "二进制", group4(&format!("{:b}", v))); o.r("Octal", "八进制", format!("{:o}", v));
    o.r("Hexadecimal", "十六进制", format!("{:X}", v));
    o.r("BCD", "BCD", v.to_string().chars().map(|c| format!("{:04b}", c.to_digit(10).unwrap_or(0))).collect::<Vec<_>>().join(" "));
    o.r("Bits needed", "所需位数", (128 - v.leading_zeros()).max(1).to_string());
}
fn cwave(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (t, tw) = (x[0], x[1]);
    if tw > t { return o.e("The pulse width cannot be longer than the period.", "脉宽不能大于周期。"); }
    let f = 1000.0 / t;
    o.r("Frequency f = 1/T", "频率 f = 1/T", if f >= 1000.0 { fu(f / 1000.0, 3, "kHz") } else { fu(f, 3, "Hz") });
    o.r("Duty cycle", "占空比", fu(tw / t * 100.0, 2, "%")); o.r("LOW time", "低电平时间", fu(t - tw, 3, "ms"));
}
fn cspin(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let (d, v) = (x[0], x[2]);
    let (lo, hi, zm) = match s[1].as_str() { "Mild steel" => (25.0, 30.0, "低碳钢"), "Cast iron" => (20.0, 30.0, "铸铁"), "Brass" => (40.0, 60.0, "黄铜"), _ => (60.0, 90.0, "铝") };
    let sp = |m: f64| 1000.0 * m / (PI * d);
    if v > 0.0 {
        let vs = fm(v, 2);
        o.r(&format!("Spindle speed at {vs} m/min"), &format!("切削速度 {vs} m/min 时的主轴转速"), fu(sp(v), 2, "rpm"));
        if v < lo || v > hi { o.rz("Note", "备注", format!("Outside the notes' range for {} ({lo}–{hi} m/min)", s[1].to_lowercase()), format!("超出讲义中{zm}的范围（{lo}–{hi} m/min）")); }
    }
    o.r(&format!("Table range {lo}–{hi} m/min"), &format!("表中范围 {lo}–{hi} m/min"), format!("{} – {} rpm", fm(sp(lo), 2), fm(sp(hi), 2)));
}
fn ctap(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (d, p) = (x[0], x[1]);
    if p >= d { return o.e("Pitch must be smaller than the diameter.", "螺距必须小于直径。"); }
    o.r("Thread", "螺纹", format!("M{} × {}", fm(d, 2), fm(p, 2))); o.r("Tap drill = D − P", "底孔直径 = D − P", fu(d - p, 2, "mm"));
    o.rz("Countersink / deburr", "倒角 / 去毛刺", "light chamfer at the hole mouth to help start the tap".into(), "孔口轻倒角，便于丝锥起攻".into());
}
fn cgear(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (n1, a, b, c, d) = (x[0], x[1], x[2], x[3], x[4]);
    let (r1, s1) = (b / a, n1 * a / b);
    o.r("Stage 1 ratio", "第 1 级传动比", format!("{} : 1", fm(r1, 3))); o.r("Speed after stage 1", "第 1 级后转速", fu(s1, 2, "rpm"));
    if c > 0.0 && d > 0.0 {
        let fs = s1 * (c / d);
        o.r("Stage 2 ratio", "第 2 级传动比", format!("{} : 1", fm(d / c, 3))); o.r("Final speed (compound)", "最终转速（复合轮系）", fu(fs, 2, "rpm"));
        o.r("Overall ratio", "总传动比", format!("{} : 1", fm(n1 / fs, 3)));
    }
    o.rz("Direction (simple pair)", "转向（单对）", "reversed for gears; same for an open belt".into(), "齿轮反向；开口皮带同向".into());
}
fn cfit(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (hh, hl, sh, sl) = (x[0], x[1], x[2], x[3]);
    if hh < hl || sh < sl { return o.e("Each high limit must be at least the low limit.", "每个上限值都不能小于下限值。"); }
    let (mx, mn) = (hh - sl, hl - sh);
    let sg = |v: f64| format!("{}{} mm", if v >= 0.0 { "+" } else { "" }, fm(v, 3));
    o.r("Hole tolerance", "孔公差", fu(hh - hl, 3, "mm")); o.r("Shaft tolerance", "轴公差", fu(sh - sl, 3, "mm"));
    o.r("Max allowance", "最大间隙", sg(mx)); o.r("Min allowance", "最小间隙", sg(mn));
    let (f, fz) = if mn >= 0.0 { ("Clearance fit", "间隙配合") } else if mx <= 0.0 { ("Interference fit", "过盈配合") } else { ("Transition fit", "过渡配合") };
    o.rz("Type of fit", "配合类型", f.into(), fz.into());
}
fn cpnf(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (dd, d, p) = (x[0], x[1], x[2]);
    if dd <= 0.0 || p <= 0.0 { return o.e("Enter a bore diameter and a pressure above zero.", "请输入大于零的缸径和压力。"); }
    if d >= dd { return o.e("The rod must be smaller than the bore.", "活塞杆必须小于缸径。"); }
    let a1 = PI * dd * dd / 4.0 / 100.0;
    let d = d.max(0.0);
    let a2 = PI * d * d / 4.0 / 100.0;
    let (f1, f2) = (p * 10.0 * a1, p * 10.0 * (a1 - a2));
    o.r("Piston area A", "活塞面积", fu(a1, 3, "cm²")); o.r("Rod area a", "活塞杆面积", fu(a2, 3, "cm²"));
    o.r("Extend force P × A", "伸出力", format!("{} N ≈ {} kgf", fm(f1, 1), fm(f1 / 9.81, 1)));
    o.r("Retract force P × (A − a)", "缩回力", format!("{} N ≈ {} kgf", fm(f2, 1), fm(f2 / 9.81, 1)));
    o.r("Absolute pressure", "绝对压力", fu(p + 1.013, 3, "bar abs"));
}
fn cled(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (vs, vf, i) = (x[0], x[1], x[2]);
    if i <= 0.0 { return o.e("Enter an LED current above zero.", "请输入大于零的 LED 电流。"); }
    if vs <= vf { return o.e("The supply must be higher than the LED forward voltage.", "电源电压必须高于 LED 正向电压。"); }
    let r = (vs - vf) / i * 1000.0;
    let p10 = |k: i32| if k >= 0 { 10f64.powi(k) } else { 1.0 / 10f64.powi(-k) };
    let dec = r.log10().floor() as i32;
    let rs = (dec - 1..=dec + 1).flat_map(|e| [10, 12, 15, 18, 22, 27, 33, 39, 47, 56, 68, 82].map(|m| m as f64 * p10(e - 1))).filter(|v| *v >= r * (1.0 - 1e-4)).fold(f64::INFINITY, f64::min);
    let e = (rs.log10() + 1e-9).floor() as i32;
    let m = (rs / p10(e - 1)).round() as usize;
    let col = ["black", "brown", "red", "orange", "yellow", "green", "blue", "violet", "grey", "white"];
    let bands = if rs >= 10.0 && e - 1 <= 9 { format!("{} · {} · {}", col[m / 10 % 10], col[m % 10], col[(e - 1) as usize]) } else { "—".into() };
    let ia = (vs - vf) / rs * 1000.0;
    o.r("R = (Vs − Vf) / I", "R = (Vs − Vf) / I", fu(r, 1, "Ω")); o.r("Next standard (E12) value", "大一档标准值（E12）", fu(rs, 0, "Ω"));
    o.r("Colour bands", "色环", bands); o.r("Current with that resistor", "用该电阻时的电流", fu(ia, 2, "mA")); o.r("Resistor power", "电阻功率", fu((vs - vf) * ia, 1, "mW"));
}
fn cus(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let v = x[1];
    if v <= 0.0 { return o.e("Enter a value above zero.", "请输入大于零的数值。"); }
    if s[0].starts_with("Echo") {
        let d = v / 29.0 / 2.0;
        o.r("Distance = t / 29 / 2", "距离", fu(d, 1, "cm")); o.r("int distance (as the Arduino computes it)", "int distance（Arduino 的整数计算结果）", format!("{} cm", d.floor()));
        o.r("Round-trip path", "往返路程", fu(v / 29.0, 1, "cm"));
    } else {
        let t = v * 2.0 * 29.0;
        o.r("Echo time = d × 2 × 29", "回波时间", fu(t, 0, "µs")); o.r("In milliseconds", "换算为毫秒", fu(t / 1000.0, 3, "ms"));
    }
}
fn cpwm(x: &[f64], s: &[String], _: usize, o: &mut O) {
    let (v, a) = (x[1], s[0].starts_with("analog"));
    let (w, duty);
    if a {
        if !(0.0..=255.0).contains(&v) { return o.e("analogWrite takes 0–255.", "取值 0–255。"); }
        w = (v + 0.5).floor(); duty = w / 255.0 * 100.0;
    } else {
        if !(0.0..=100.0).contains(&v) { return o.e("Duty cycle must be 0–100 %.", "占空比必须在 0–100 % 之间。"); }
        w = (v * 255.0 / 100.0 + 0.5).floor(); duty = v;
    }
    o.r("analogWrite value", "值", format!("{w}")); o.r("Duty cycle", "占空比", fu(duty, 1, "%")); o.r("Average voltage", "平均电压", fu(x[2] * duty / 100.0, 2, "V"));
}
fn cpay(x: &[f64], _: &[String], _: usize, o: &mut O) {
    let (p, t, w) = (x[0], x[1], x[2]);
    if p <= 0.0 { return o.e("Enter the rated payload.", "请输入额定负载。"); }
    if t >= p { return o.e("The tooling alone reaches the rated payload — no capacity left for a part.", "仅工具就已达到额定负载——没有余量搬工件。"); }
    o.r("Maximum part mass = payload − tooling", "最大工件质量 = 负载 − 工具", fu(p - t, 2, "kg"));
    if w > 0.0 {
        let tot = t + w;
        o.r("Tooling + part", "工具 + 工件", fu(tot, 2, "kg"));
        if tot <= p { let u = fm(tot / p * 100.0, 0); o.rz("Result", "结果", format!("within payload ({u} % used)"), format!("在额定负载内（已用 {u} %）")); }
        else { let u = fu(tot - p, 2, "kg"); o.rz("Result", "结果", format!("OVER payload by {u}"), format!("超出额定负载 {u}")); }
    }
}

type Fun = fn(&[f64], &[String], usize, &mut O);
const FUNS: [(&str, Fun); 26] = [("c3p", c3p), ("cres", cres), ("ceff", ceff), ("csync", csync), ("cdc", cdc), ("cemf", cemf), ("cchop", cchop), ("cstep", cstep), ("cservo", cservo), ("cplcp", cplcp),
    ("cohm", cohm), ("cser", cser), ("crect", crect), ("czen", czen), ("cbjt", cbjt), ("cbase", cbase), ("cwave", cwave), ("cspin", cspin), ("ctap", ctap), ("cgear", cgear), ("cfit", cfit),
    ("cpnf", cpnf), ("cled", cled), ("cus", cus), ("cpwm", cpwm), ("cpay", cpay)];

/// Run calculator `id`: `seg` is the segment index, `v` the raw field strings, `num` which fields are numeric.
pub fn run(id: &str, seg: usize, v: &[String], num: &[bool]) -> Vec<Item> {
    let x: Vec<f64> = v.iter().zip(num).map(|(s, n)| if *n && !s.trim().is_empty() { jsn(s) } else { f64::NAN }).collect();
    let mut o = O::default();
    if x.iter().zip(num).any(|(a, n)| *n && !a.is_finite()) { o.e("Enter a number in every field.", "请在每个输入框中填入数字。"); }
    else if let Some((_, f)) = FUNS.iter().find(|(i, _)| *i == id) { f(&x, v, seg, &mut o); }
    o.0
}
// ==CORE END==

// ---------- table: Chinese captions, keyed by calculator id ----------
// (id, title, segment labels, one label per field, option labels per select field)
static ZH: &[Zh] = &[
    ("c3p", "三相星形 / 三角形", &["星形", "三角形"], &["已知电压", "该电压为", "已知电流", "该电流为", "功率因数"], &[&["线值", "相值"], &["线值", "相值"]]),
    ("cres", "三相电阻负载", &["星形", "三角形"], &["线电压", "每相电阻"], &[]),
    ("ceff", "效率与转矩", &[], &["输入功率 Pi (W)——填 0 则用", "电压", "电流", "输出功率 Po (W)——填 0 则用 N 和", "转速", "转矩"], &[]),
    ("csync", "感应电机转速与转差", &[], &["极数", "电源频率", "转子转速 Nr (rpm)——填 0 则用转差率", "转差率 (%)——Nr = 0 时使用"], &[&["2", "4", "6", "8", "10", "12"]]),
    ("cdc", "直流电机反电动势", &["并励", "串励"], &["电源电压", "电源电流", "电枢电阻", "励磁电阻"], &[]),
    ("cemf", "感应电动势（2PΦNZ / 60c）", &[], &["极数", "每极磁通", "转速", "导体数", "绕组"], &[&["叠绕", "波绕"]]),
    ("cchop", "直流斩波器", &[], &["电源", "导通时间", "关断时间"], &[]),
    ("cstep", "步进电机", &[], &["每转步数", "发送脉冲数", "脉冲频率（脉冲/秒）", "减速比"], &[]),
    ("cservo", "伺服 PWM 位置", &[], &["脉冲宽度"], &[]),
    ("cplcp", "功率预算", &[], &["电流 (A)，用逗号分隔", "电流 (A)，用逗号分隔", "电源额定功率"], &[]),
    ("cohm", "欧姆定律与功率", &[], &["电压 V（V）——未知填 0", "电流 I（A）——未知填 0", "电阻 R（Ω）——未知填 0"], &[]),
    ("cser", "串联与并联电阻", &[], &["电阻（Ω），用逗号分隔", "电源电压（V）"], &[]),
    ("crect", "整流输出", &[], &["次级电压（V 有效值）", "整流电路", "二极管压降（V）——忽略填 0", "市电频率（Hz）"], &[&["半波", "全波中心抽头", "全波桥式"]]),
    ("czen", "稳压二极管稳压电路", &[], &["输入电压 VIN（V）", "稳压值 VZ（V）", "串联电阻 R（Ω）", "负载 RL（Ω）"], &[]),
    ("cbjt", "晶体管放大系数", &[], &["基极电流 IB（µA）", "电流放大系数"], &[]),
    ("cbase", "数制转换器", &[], &["数字", "输入数制"], &[&["2", "8", "10", "16"]]),
    ("cwave", "数字波形", &[], &["周期 T（ms）", "脉冲宽度 tw（ms）"], &[]),
    ("cspin", "钻孔主轴转速", &[], &["钻头直径 d（mm）", "材料", "切削速度 V（m/min）——填 0 用表中值"], &[&["低碳钢", "铸铁", "黄铜", "铝"]]),
    ("ctap", "攻丝底孔尺寸", &[], &["大径（mm）", "螺距（mm）"], &[]),
    ("cgear", "齿轮与带轮转速", &[], &["主动转速 N1（rpm）", "主动齿数/带轮直径", "从动齿数/带轮直径", "第二级主动齿数（0 = 无）", "第二级从动齿数"], &[]),
    ("cfit", "极限与配合", &[], &["孔上极限（mm）", "孔下极限（mm）", "轴上极限（mm）", "轴下极限（mm）"], &[]),
    ("cpnf", "气缸推力", &[], &["缸径（活塞直径）D（mm）", "活塞杆直径 d（mm）", "表压 P（bar）"], &[]),
    ("cled", "串联电阻", &[], &["电源电压（V）", "正向电压（V）", "电流（mA）"], &[]),
    ("cus", "超声波测距", &[], &["换算", "回波时间（µs）或距离（cm）"], &[&["回波时间 → 距离", "距离 → 回波时间"]]),
    ("cpwm", "占空比与平均电压", &[], &["输入", "数值", "电源电压（V）"], &[&["analogWrite 值（0–255）", "占空比（%）"]]),
    ("cpay", "机器人负载校核", &[], &["额定负载（kg）", "末端工具质量（kg）", "工件质量（kg）——填 0 跳过"], &[]),
];
/// cdc: the "Series" segment loads its own worked example.
const PRESET: (&str, usize, [&str; 4]) = ("cdc", 1, ["200", "45", "0.5", "0.3"]);

#[derive(Deserialize)]
#[serde(untagged)]
enum Dv { N(f64), O(Vec<String>), S(String) }
#[derive(Deserialize)]
pub struct Def { id: String, title: String, topic: String, seg: Option<Vec<String>>, fields: Vec<(String, String, Dv)> }

struct St { seg: usize, v: Vec<String> }
thread_local! { static ST: RefCell<HashMap<String, St>> = RefCell::new(HashMap::new()); }

type Zh = (&'static str, &'static str, &'static [&'static str], &'static [&'static str], &'static [&'static [&'static str]]);
fn zh_of(id: &str) -> Option<&'static Zh> { ZH.iter().find(|z| z.0 == id) }
fn defaults(d: &Def) -> Vec<String> { d.fields.iter().map(|f| match &f.2 { Dv::N(n) => js(*n), Dv::O(o) => o.first().cloned().unwrap_or_default(), Dv::S(s) => s.clone() }).collect() }
/// Current (segment, field values) of a calculator; created from the defaults on first use.
fn state(d: &Def) -> (usize, Vec<String>) {
    ST.with(|s| { let mut m = s.borrow_mut(); let e = m.entry(d.id.clone()).or_insert_with(|| St { seg: 0, v: defaults(d) }); (e.seg, e.v.clone()) })
}
fn pick<'a>(en: &'a str, zh_: &'a str) -> &'a str { if zh() && !zh_.is_empty() { zh_ } else { en } }
fn out_html(d: &Def) -> String {
    let (seg, v) = state(d);
    let num: Vec<bool> = d.fields.iter().map(|f| matches!(f.2, Dv::N(_))).collect();
    let items = run(&d.id, seg, &v, &num);
    let rows: String = items.iter().filter_map(|i| if let Item::R(r) = i { Some(format!("<dt>{}</dt><dd>{}</dd>", esc(pick(&r.l.0, &r.l.1)), esc(pick(&r.v.0, &r.v.1)))) } else { None }).collect();
    let errs: String = items.iter().filter_map(|i| if let Item::E(a, b) = i { Some(format!(r#"<p class="cerr" role="alert">{}</p>"#, esc(pick(a, b)))) } else { None }).collect();
    format!("{}{errs}", if rows.is_empty() { String::new() } else { format!(r#"<dl class="cout">{rows}</dl>"#) })
}
/// "T3" / "W1" / "Ch11" week codes of the topic notes become the link caption.
fn notes_label(wk: &str) -> String {
    let n: String = wk.chars().filter(|c| c.is_ascii_digit()).collect();
    match (wk.chars().next(), zh()) {
        (Some('T'), true) => format!("主题 {n} 笔记"), (Some('W'), true) => format!("第{n}周 笔记"), (Some('C'), true) => format!("第{n}章 笔记"),
        (_, true) => format!("{wk} 笔记"), _ => format!("{wk} notes"),
    }
}
fn card_inner(d: &Def, wk: &str) -> String {
    let (seg, v) = state(d);
    let z = zh_of(&d.id);
    let segs: String = d.seg.as_ref().map(|s| format!(r#"<div class="seg" role="group">{}</div>"#, s.iter().enumerate().map(|(k, l)| format!(r#"<button data-act="calc-seg" data-c="{}" data-i="{k}" aria-pressed="{}">{}</button>"#, d.id, k == seg, esc(pick(l, z.and_then(|z| z.2.get(k)).copied().unwrap_or(""))))).collect::<String>())).unwrap_or_default();
    let mut sel_k = 0;
    let fields: String = d.fields.iter().enumerate().map(|(i, (_, lab, dv))| {
        let lab = esc(pick(lab, z.and_then(|z| z.3.get(i)).copied().unwrap_or("")));
        let ctl = match dv {
            Dv::N(_) => format!(r#"<input type="number" step="any" inputmode="decimal" data-cc="{}" data-f="{i}" value="{}">"#, d.id, esc(&v[i])),
            Dv::S(_) => format!(r#"<input type="text" spellcheck="false" autocomplete="off" data-cc="{}" data-f="{i}" value="{}">"#, d.id, esc(&v[i])),
            Dv::O(os) => {
                let zo = z.and_then(|z| z.4.get(sel_k)).copied().unwrap_or(&[]);
                sel_k += 1;
                format!(r#"<select data-cc="{}" data-f="{i}">{}</select>"#, d.id, os.iter().enumerate().map(|(k, o)| format!(r#"<option value="{}"{}>{}</option>"#, esc(o), if *o == v[i] { " selected" } else { "" }, esc(pick(o, zo.get(k).copied().unwrap_or(""))))).collect::<String>())
            }
        };
        format!(r#"<label class="cf"><span>{lab}</span>{ctl}</label>"#)
    }).collect();
    format!(r##"<div class="cc-h"><h3>{}</h3><span class="row"><a class="chip" href="#mech-t-{}">{}</a><button class="chip" data-act="calc-reset" data-c="{}" title="{}">↺</button></span></div>{segs}<div class="cf-grid">{fields}</div><div class="co" id="co-{}" aria-live="polite">{}</div>"##,
        esc(pick(&d.title, z.map(|z| z.1).unwrap_or(""))), d.topic, esc(&notes_label(wk)), d.id, tr("Reset to the worked example", "恢复例题数据"), d.id, out_html(d))
}
fn wk_of(ix: &MechIndex, topic: &str) -> String { ix.topics.iter().find(|x| x.id == topic).map(|x| x.wk.clone()).unwrap_or_default() }
fn find(id: &str) -> Option<(std::rc::Rc<Vec<Def>>, usize)> {
    let defs = need::<Vec<Def>>(URL)?;
    let k = defs.iter().position(|d| d.id == id)?;
    Some((defs, k))
}

pub fn view() -> String {
    let (Some(ix), Some(defs)) = (need::<MechIndex>(mech::IDX), need::<Vec<Def>>(URL)) else { return skeleton() };
    let mut body = String::new();
    let mut no = 0;
    for m in &ix.order {
        let ds: Vec<&Def> = defs.iter().filter(|d| ix.topics.iter().any(|t| t.id == d.topic && &t.module == m)).collect();
        let Some(mm) = ix.mods.get(m).filter(|_| !ds.is_empty()) else { continue };
        no += 1;
        body.push_str(&fold(&format!("calcm-{m}"), true, "", &format!("{no:02}"), &esc(t(&mm.name)), &format!("{} · {} {}", esc(&mm.code), ds.len(), tr("calculators", "个计算器")), || {
            let cards: String = ds.iter().map(|d| {
                let z = zh_of(&d.id);
                let s = format!("{} {} {}", d.title, z.map(|z| z.1).unwrap_or(""), wk_of(&ix, &d.topic)).to_lowercase();
                format!(r#"<article class="panel calc-card" id="cc-{}" data-s="{}">{}</article>"#, d.id, esc(&s), card_inner(d, &wk_of(&ix, &d.topic)))
            }).collect();
            format!(r#"<div class="calc-grid">{cards}</div>"#)
        }));
    }
    format!(r##"<section class="shead"><span class="bignum" aria-hidden="true">Ω</span><div><a class="lbl b" href="#mech">{} · {}</a><h1>{}</h1></div></section>
<p class="lead rv">{}</p>
<div class="row"><input class="search" id="calcq" type="search" data-filter=".calc-card" data-openall placeholder="{}" aria-label="{}">{}</div>
<div class="folds">{body}</div>"##,
        tr("Mechatronics", "机电一体化"), tr("tools", "工具"), tr("Calculators", "计算器"),
        tr("Pre-filled with examples from the notes — change any value and the results update as you type.", "已预填讲义中的例题数据——可修改任何数值，结果会随输入实时更新。"),
        tr("Search calculators", "搜索计算器"), tr("Search calculators", "搜索计算器"), fold_tools())
}

/// Segment buttons and the per-card reset.
pub fn click(act: &str, el: &Element) -> bool {
    if act != "calc-seg" && act != "calc-reset" { return false; }
    let id = el.get_attribute("data-c").unwrap_or_default();
    let Some((defs, k)) = find(&id) else { return true };
    let d = &defs[k];
    let seg: usize = if act == "calc-reset" { 0 } else { el.get_attribute("data-i").and_then(|s| s.parse().ok()).unwrap_or(0) };
    ST.with(|s| { let mut m = s.borrow_mut(); let e = m.entry(id.clone()).or_insert_with(|| St { seg: 0, v: defaults(d) });
        e.seg = seg;
        if act == "calc-reset" || id == PRESET.0 { e.v = if act == "calc-seg" && seg == PRESET.1 { PRESET.2.iter().map(|s| s.to_string()).collect() } else { defaults(d) }; } });
    if let Some(ix) = need::<MechIndex>(mech::IDX) { set_html(&format!("cc-{id}"), &card_inner(d, &wk_of(&ix, &d.topic))); }
    true
}
/// Live update: store the typed value and redraw only that card's results (focus stays in the field).
pub fn input(el: &Element) -> bool {
    let (Some(id), Some(f)) = (el.get_attribute("data-cc"), el.get_attribute("data-f").and_then(|s| s.parse::<usize>().ok())) else { return false };
    let val = if let Some(i) = el.dyn_ref::<HtmlInputElement>() { i.value() } else if let Some(s) = el.dyn_ref::<HtmlSelectElement>() { s.value() } else { return false };
    let Some((defs, k)) = find(&id) else { return true };
    ST.with(|s| { if let Some(e) = s.borrow_mut().get_mut(&id) { if let Some(x) = e.v.get_mut(f) { *x = val; } } });
    set_html(&format!("co-{id}"), &out_html(&defs[k]));
    true
}
