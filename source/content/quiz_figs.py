# Original line drawings for the picture questions of Revision Set E (MC3011).
# Drawn for the study hub (not copied from the PDF); colours follow the site theme.
FG, MU, AC, BO, PA, LN = "var(--fg)", "var(--muted)", "var(--accent)", "var(--bolt)", "var(--panel)", "var(--line)"

def svg(w, h, label, body, maxw=None):
    st = f' style="max-width:{maxw}px"' if maxw else f' style="max-width:{w}px"'
    return (f'<svg class="dia qfigsvg" viewBox="0 0 {w} {h}"{st} role="img" aria-label="{label}">'
            f'{body}</svg>')

def t(x, y, s, size=12, anchor="middle", fill=FG, weight=400):
    return f'<text x="{x}" y="{y}" text-anchor="{anchor}" style="fill:{fill};font-size:{size}px;font-weight:{weight}">{s}</text>'

def line(x1, y1, x2, y2, c=FG, w=2, extra=""):
    return f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{c}" stroke-width="{w}" {extra}/>'

def mark(x, y, s="X"):
    return t(x, y, s, 22, fill="#e5383b", weight=800)

def arrow(x1, y1, x2, y2, c="#e5383b"):
    import math
    a = math.atan2(y2 - y1, x2 - x1)
    p = lambda d, r: (x2 - d * math.cos(a + r), y2 - d * math.sin(a + r))
    (ax, ay), (bx, by) = p(10, 0.45), p(10, -0.45)
    return line(x1, y1, x2, y2, c, 2.4) + f'<polygon points="{x2},{y2} {ax:.1f},{ay:.1f} {bx:.1f},{by:.1f}" fill="{c}"/>'

def cyl(cx, cy, rx, ry, length, fill=PA, stroke=FG, open_front=False):
    """A cylinder lying along x: back ellipse, body, front ellipse."""
    x2 = cx + length
    s = f'<path d="M{cx} {cy-ry} L{x2} {cy-ry} A{rx} {ry} 0 0 1 {x2} {cy+ry} L{cx} {cy+ry} A{rx} {ry} 0 0 1 {cx} {cy-ry}Z" fill="{fill}" stroke="{stroke}" stroke-width="1.6"/>'
    s += f'<ellipse cx="{x2}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill if not open_front else "none"}" stroke="{stroke}" stroke-width="1.6"/>'
    return s

# ---------- Q22 SCR symbol ----------
SCR = svg(240, 150, "SCR symbol with anode, cathode and gate",
    line(20, 60, 90, 60) + '<polygon points="90,35 90,85 135,60" fill="' + FG + '"/>' + line(135, 33, 135, 87, w=3) +
    line(135, 60, 215, 60) + line(135, 60, 165, 95) + line(165, 95, 165, 128) +
    t(40, 48, "Anode (A)", 11) + t(195, 48, "Cathode (K)", 11) + t(165, 143, "Gate (G)", 11), maxw=300)

# ---------- Q26 exploded permanent-magnet DC motor, X on the shaft ----------
Q26 = svg(560, 220, "Exploded view of a small permanent-magnet DC motor; one part is marked X",
    cyl(30, 95, 22, 55, 95) + t(80, 185, "Metal protective case", 11) +
    f'<path d="M165 55 A18 45 0 0 0 165 135" fill="none" stroke="{FG}" stroke-width="5"/><path d="M215 55 A18 45 0 0 1 215 135" fill="none" stroke="{FG}" stroke-width="5"/>' +
    t(190, 30, "Permanent magnets", 11) + line(172, 34, 168, 58, MU, 1.2) + line(206, 34, 212, 58, MU, 1.2) +
    line(245, 98, 445, 98, FG, 4) +                                   # shaft
    cyl(300, 98, 14, 34, 60, fill="var(--accent-soft)") +            # armature
    ''.join(line(306 + 9 * i, 66, 306 + 9 * i, 130, AC, 1.4) for i in range(6)) +
    cyl(372, 98, 8, 14, 22, fill="var(--bolt-soft)") +               # commutator
    t(330, 52, "Coil windings", 11) + t(400, 150, "Commutator", 11) + line(395, 138, 385, 112, MU, 1.2) +
    f'<ellipse cx="490" cy="98" rx="22" ry="52" fill="{PA}" stroke="{FG}" stroke-width="1.6"/><circle cx="490" cy="98" r="5" fill="{FG}"/>' +
    line(478, 140, 470, 160, FG, 2) + line(500, 140, 508, 160, FG, 2) + t(490, 178, "Terminals", 11) +
    arrow(265, 140, 268, 102) + mark(262, 160))

# ---------- Q27 exploded DC motor, X arrows to both end pieces ----------
def endbell(cx, cy, flip=False):
    s = f'<ellipse cx="{cx}" cy="{cy}" rx="26" ry="58" fill="{PA}" stroke="{FG}" stroke-width="1.8"/>'
    s += ''.join(f'<rect x="{cx-4}" y="{cy-44+i*12}" width="8" height="7" rx="2" fill="{MU}"/>' for i in range(8))
    s += f'<circle cx="{cx + (14 if not flip else -14)}" cy="{cy}" r="9" fill="none" stroke="{FG}" stroke-width="2"/>'
    return s
Q27 = svg(600, 250, "Exploded view of a DC motor; the parts at both ends are marked X",
    endbell(50, 105) + t(8, 25, "Ventilation openings", 11, "start") +
    t(100, 192, "Bearing", 11) + line(90, 182, 66, 112, MU, 1.2) +
    cyl(120, 105, 20, 50, 70) + f'<rect x="135" y="72" width="40" height="16" fill="var(--accent-soft)" stroke="{FG}" stroke-width="1"/><rect x="135" y="122" width="40" height="16" fill="var(--accent-soft)" stroke="{FG}" stroke-width="1"/>' +
    t(160, 40, "Housing", 11) + t(165, 172, "Field poles", 11) +
    line(225, 105, 470, 105, FG, 4) + t(240, 90, "Shaft", 11) +
    ''.join(line(262, 105, 262 + dx, 105 + dy, MU, 3) for dx, dy in [(0, -22), (0, 22), (-12, -14), (12, 14)]) + t(262, 145, "Cooling fan", 11) +
    cyl(300, 105, 12, 32, 60, fill="var(--accent-soft)") + ''.join(line(306 + 9 * i, 76, 306 + 9 * i, 134, AC, 1.4) for i in range(6)) +
    t(330, 58, "Core &amp; windings", 11) +
    cyl(372, 105, 7, 14, 22, fill="var(--bolt-soft)") + t(380, 145, "Commutator", 11) +
    f'<circle cx="425" cy="105" r="11" fill="none" stroke="{FG}" stroke-width="2"/>' + t(445, 82, "Bearing", 11) +
    endbell(520, 105, flip=True) +
    arrow(60, 222, 50, 168) + arrow(78, 220, 505, 168) + mark(64, 245))

# ---------- Q28 preventive maintenance schedule (data as in the revision set) ----------
COLS = ["Weekly", "Monthly", "Annually", "Every 2 years", "Every 3 years", "Change only if required"]
ROWS = [("Battery systems", "Check voltage", 1), ("", "Check voltage alarm", 1), ("", "Specific gravity and plates", 2),
        ("Emergency transfer schemes", "Standby generators — run up", 0), ("", "Complete transfer", 1),
        ("Main circuit breakers", "Operational check", 2), ("", "Oil inspection", 3),
        ("Main substation transformers", "Temperature &amp; load check", 1), ("", "Oil inspection", 3),
        ("Motors", "Bearings", 5), ("", "Grease", 5), ("", "Ventilation", 5)]
def table():
    w0, w1, cw, rh, top = 200, 190, 44, 19, 118
    W = w0 + w1 + cw * len(COLS)
    s = f'<rect x="0" y="0" width="{W}" height="{top + rh*len(ROWS)}" fill="{PA}" stroke="{LN}"/>'
    s += t(w0 / 2, top - 8, "Apparatus", 11, weight=700) + t(w0 + w1 / 2, top - 8, "Preventive maintenance", 11, weight=700)
    for i, c in enumerate(COLS):
        x = w0 + w1 + cw * i + cw / 2
        s += f'<text transform="translate({x+4},{top-6}) rotate(-55)" fill="{FG}" style="fill:{FG};font-size:10px;font-weight:700">{c}</text>'
        s += line(w0 + w1 + cw * i, 0, w0 + w1 + cw * i, top + rh * len(ROWS), LN, 1)
    s += line(w0, 0, w0, top + rh * len(ROWS), LN, 1)
    for r, (a, m, k) in enumerate(ROWS):
        y = top + rh * r
        if a:
            s += line(0, y, W, y, LN, 1.2) + t(6, y + 14, a, 10, "start", weight=600)
        s += t(w0 + 6, y + 14, m, 10, "start")
        s += f'<circle cx="{w0 + w1 + cw*k + cw/2}" cy="{y + rh/2}" r="5" fill="{FG}"/>'
    s += line(0, top, W, top, FG, 1.4)
    return svg(W + 70, top + rh * len(ROWS) + 2, "Preventive maintenance schedule for electrical apparatus", s)
Q28 = table()

# ---------- Q29 forward / reverse control circuit, Z on one push button ----------
def no_pb(x, y, lab):
    return (line(x, y, x + 12, y) + line(x + 30, y, x + 42, y) + line(x + 12, y + 8, x + 30, y + 8, FG, 2) +
            line(x + 21, y + 8, x + 21, y - 6, FG, 1.6) + line(x + 15, y - 6, x + 27, y - 6, FG, 2) +
            f'<circle cx="{x+12}" cy="{y}" r="2" fill="{FG}"/><circle cx="{x+30}" cy="{y}" r="2" fill="{FG}"/>' + t(x + 21, y - 12, lab, 10))
def nc_pb(x, y, lab):
    return (line(x, y, x + 12, y) + line(x + 30, y, x + 42, y) + line(x + 12, y + 3, x + 30, y + 3, FG, 2) +
            line(x + 21, y + 3, x + 21, y - 8, FG, 1.6) + line(x + 15, y - 8, x + 27, y - 8, FG, 2) +
            line(x + 12, y, x + 12, y + 3) + line(x + 30, y, x + 30, y + 3) + t(x + 21, y - 14, lab, 10))
def no_c(x, y, lab):
    return line(x, y, x + 14, y) + line(x + 14, y - 9, x + 14, y + 9) + line(x + 24, y - 9, x + 24, y + 9) + line(x + 24, y, x + 38, y) + t(x + 19, y - 13, lab, 10)
def nc_c(x, y, lab):
    return no_c(x, y, lab) + line(x + 10, y + 10, x + 28, y - 10, FG, 1.6)
def coil(x, y, lab):
    return f'<circle cx="{x}" cy="{y}" r="11" fill="none" stroke="{FG}" stroke-width="2"/>' + t(x, y + 4, lab, 10, weight=700)
Q29 = svg(560, 210, "Forward-reverse motor control circuit; one push button is marked Z",
    line(20, 20, 20, 190, FG, 2.6) + line(540, 20, 540, 190, FG, 2.6) + t(20, 14, "L1", 11, weight=700) + t(540, 14, "L2", 11, weight=700) +
    line(20, 60, 30, 60) + nc_pb(30, 60, "STOP") + line(72, 60, 100, 60) + f'<circle cx="100" cy="60" r="3" fill="{FG}"/>' +
    no_pb(100, 60, "") + line(142, 60, 260, 60) + nc_c(260, 60, "M2") + line(298, 60, 340, 60) + coil(351, 60, "M1") +
    line(362, 60, 440, 60) + nc_c(440, 60, "OL") + line(478, 60, 540, 60) +
    line(100, 60, 100, 150) + line(100, 95, 110, 95) + no_c(110, 95, "M1") + line(148, 95, 152, 95) + line(152, 95, 152, 60) +
    line(100, 150, 110, 150) + no_pb(110, 150, "REV") + line(152, 150, 260, 150) + nc_c(260, 150, "M1") + line(298, 150, 340, 150) +
    coil(351, 150, "M2") + line(362, 150, 410, 150) + line(410, 150, 410, 60) +
    line(100, 182, 110, 182) + no_c(110, 182, "M2") + line(148, 182, 160, 182) + line(160, 182, 160, 150) + line(100, 150, 100, 182) +
    arrow(121, 22, 121, 46) + mark(121, 18, "Z"))

# ---------- Q30 thermal overload relay (drawing + symbol) ----------
Q30 = svg(470, 210, "A component with a reset button, a current-setting dial and three terminals, and its circuit symbol",
    f'<rect x="40" y="30" width="150" height="150" rx="8" fill="{PA}" stroke="{FG}" stroke-width="2"/>' +
    ''.join(f'<rect x="{55+i*45}" y="40" width="30" height="22" rx="3" fill="none" stroke="{FG}"/><circle cx="{70+i*45}" cy="51" r="6" fill="none" stroke="{FG}"/>' for i in range(3)) +
    f'<rect x="58" y="80" width="114" height="44" rx="4" fill="#f6c945" stroke="{FG}"/>' + t(115, 96, "set current (A)", 10, fill="#222") +
    f'<circle cx="90" cy="110" r="9" fill="#fff" stroke="#222"/>' + line(90, 110, 95, 104, "#222", 2) + t(130, 116, "2.5 – 4", 11, fill="#222", weight=700) +
    f'<rect x="140" y="136" width="26" height="26" rx="4" fill="#3b82f6" stroke="{FG}"/>' + t(153, 176, "RESET", 9) +
    f'<rect x="58" y="140" width="60" height="16" rx="3" fill="none" stroke="{FG}"/>' + t(88, 152, "95 96 97 98", 8) +
    t(115, 200, "Figure A", 11, weight=700) +
    # symbol: thermal element in each line + NC contact 95-96
    ''.join(line(270 + i * 30, 30, 270 + i * 30, 55) + f'<path d="M{270+i*30} 55 h-8 v14 h16 v14 h-8" fill="none" stroke="{FG}" stroke-width="2"/>' + line(270 + i * 30, 83, 270 + i * 30, 110) for i in range(3)) +
    f'<rect x="250" y="50" width="80" height="38" fill="none" stroke="{MU}" stroke-dasharray="4 3"/>' + t(290, 125, "power part", 10, fill=MU) +
    line(390, 40, 390, 70) + line(390, 70, 405, 92, FG, 2) + line(390, 98, 390, 125) + line(385, 98, 400, 98) + t(415, 50, "95", 10) + t(415, 125, "96", 10) +
    t(395, 150, "NC trip contact", 10, fill=MU) + t(340, 190, "Symbol", 11, weight=700))

# ---------- Q31 3-pole contactor (drawing + symbol) ----------
Q31 = svg(470, 220, "A three-pole switching device with coil terminals A1 and A2, and its circuit symbol",
    f'<rect x="40" y="25" width="150" height="165" rx="8" fill="{PA}" stroke="{FG}" stroke-width="2"/>' +
    ''.join(f'<circle cx="{70+i*45}" cy="42" r="7" fill="none" stroke="{FG}"/><circle cx="{70+i*45}" cy="173" r="7" fill="none" stroke="{FG}"/>' for i in range(3)) +
    t(70, 64, "1/L1", 9) + t(115, 64, "3/L2", 9) + t(160, 64, "5/L3", 9) +
    t(70, 160, "2/T1", 9) + t(115, 160, "4/T2", 9) + t(160, 160, "6/T3", 9) +
    f'<rect x="78" y="80" width="74" height="54" rx="4" fill="var(--bolt-soft)" stroke="{FG}"/>' + t(115, 104, "coil 24 V", 10) +
    t(115, 122, "A1   A2", 10, weight=700) + t(115, 210, "Figure B", 11, weight=700) +
    # symbol: coil + three NO main contacts linked
    f'<rect x="250" y="70" width="30" height="50" fill="none" stroke="{FG}" stroke-width="2"/>' + line(265, 40, 265, 70) + line(265, 120, 265, 150) +
    t(285, 45, "A1", 10, "start") + t(285, 150, "A2", 10, "start") + t(265, 175, "coil K", 10) +
    ''.join(line(340 + i * 35, 40, 340 + i * 35, 80) + line(340 + i * 35, 80, 352 + i * 35, 105, FG, 2) + line(340 + i * 35, 110, 340 + i * 35, 150) for i in range(3)) +
    line(346, 93, 422, 93, MU, 1.2, 'stroke-dasharray="4 3"') + t(375, 175, "main contacts", 10) + t(360, 205, "Symbol", 11, weight=700))

# ---------- Q34 emergency stop ----------
Q34 = svg(300, 200, "A red mushroom-head push button on a yellow enclosure",
    f'<rect x="80" y="95" width="140" height="90" rx="10" fill="#f6c945" stroke="#3a3a3a" stroke-width="2"/>' +
    f'<rect x="80" y="150" width="140" height="35" rx="6" fill="#2b2b2b"/>' +
    f'<ellipse cx="150" cy="95" rx="58" ry="16" fill="#f2d55c" stroke="#3a3a3a"/>' +
    f'<rect x="132" y="68" width="36" height="24" fill="#9a1b1b"/>' +
    f'<ellipse cx="150" cy="66" rx="46" ry="20" fill="#d62828" stroke="#7a1010" stroke-width="2"/>' +
    f'<ellipse cx="140" cy="60" rx="18" ry="6" fill="#ff7b7b" opacity=".6"/>' +
    t(150, 116, "STOP", 10, fill="#222", weight=800), maxw=260)

# ---------- Q35 green flush push button ----------
Q35 = svg(300, 200, "A green flush push button with a contact block behind it",
    f'<rect x="185" y="55" width="70" height="100" rx="6" fill="{PA}" stroke="{FG}" stroke-width="2"/>' +
    t(220, 95, "NO", 11, weight=700) + t(220, 112, "13–14", 10) +
    f'<circle cx="120" cy="105" r="62" fill="#c9ccd1" stroke="#555" stroke-width="2"/>' +
    f'<circle cx="120" cy="105" r="48" fill="#1f9d55" stroke="#13683a" stroke-width="2"/>' +
    f'<ellipse cx="108" cy="90" rx="22" ry="10" fill="#7be0a6" opacity=".5"/>', maxw=260)

FIGS = {"scr": SCR, "q26": Q26, "q27": Q27, "q28": Q28, "q29": Q29, "q30": Q30, "q31": Q31, "q34": Q34, "q35": Q35}
