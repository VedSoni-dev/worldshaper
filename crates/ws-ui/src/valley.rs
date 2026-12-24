//! Art direction v2 (docs/ART_UI.md): the interface is made of things from the valley.
//! This file holds what every screen builds from: sheets of material, the ink pen, hand-set text, transforms.
//! The look of each primitive is defined in `soft.rs` and docs/build/ui-materials.md.
use crate::draw::*;
use crate::icons::{self, Icon};
use crate::scribe::Typeface;
use crate::text::TextStyle;
use crate::widgets::*;

/// Which interface the player gets. `Plain` is the first design (system fonts, glass panels): an accessibility choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum UiStyle { #[default] Valley, Plain }

// Inks and dyes of Wrenfold.
pub const INK: u32 = 0x2B2520; pub const RED_INK: u32 = 0x9A2A1F; pub const WAX: u32 = 0x8A2B22; pub const CREAM: u32 = 0xF3ECDB; pub const GOLD: u32 = 0xC9A24A; pub const NIGHT_BLUE: u32 = 0x27365E; pub const GRAPHITE: u32 = 0x4A4744;

/// Face, size and line height of a text style in the valley.
pub(crate) fn vstyle(st: TextStyle) -> (Typeface, f32, f32) {
    match st {
        TextStyle::Display => (Typeface::Fell, 46.0, 50.0), TextStyle::Title1 => (Typeface::Fell, 31.0, 36.0), TextStyle::Title2 => (Typeface::Fell, 25.0, 30.0), TextStyle::Headline => (Typeface::Fell, 20.0, 24.0),
        TextStyle::Body => (Typeface::Text, 17.0, 21.0), TextStyle::BodyEm => (Typeface::TextBold, 17.0, 21.0), TextStyle::Callout => (Typeface::Text, 15.5, 19.0), TextStyle::CalloutEm => (Typeface::TextBold, 15.5, 19.0),
        TextStyle::Caption => (Typeface::TextItalic, 14.0, 16.0), TextStyle::Book => (Typeface::Text, 18.0, 24.0), TextStyle::BookEm => (Typeface::Fell, 20.0, 24.0), TextStyle::BookItalic => (Typeface::TextItalic, 16.5, 21.0),
        TextStyle::BookTitle => (Typeface::Fell, 28.0, 32.0), TextStyle::BookCaption => (Typeface::TextItalic, 14.5, 18.0), TextStyle::Num => (Typeface::Text, 15.5, 19.0), TextStyle::NumSmall => (Typeface::TextBold, 13.5, 15.0),
    }
}

/// How a stroke is drawn: what with, how wide, how steady the hand.
#[derive(Clone, Copy, Debug)]
pub struct Pen { pub kind: InkKind, pub width: f32, pub color: Color, pub seed: u32, /** pt the hand strays */ pub wobble: f32, /** 0..1 of the stroke drawn so far */ pub progress: f32 }
impl Pen {
    pub fn new(kind: InkKind, width: f32, color: Color) -> Pen { Pen { kind, width, color, seed: 1, wobble: 0.5, progress: 1.0 } }
    pub fn ink(width: f32) -> Pen { Pen::new(InkKind::Ink, width, rgb(INK)) }
    pub fn pencil(width: f32) -> Pen { Pen::new(InkKind::Pencil, width, rgb(GRAPHITE)) }
    pub fn seed(mut self, s: u32) -> Pen { self.seed = s; self }
    pub fn wobble(mut self, w: f32) -> Pen { self.wobble = w; self }
    pub fn progress(mut self, p: f32) -> Pen { self.progress = p.clamp(0.0, 1.0); self }
    pub fn color(mut self, c: Color) -> Pen { self.color = c; self }
    pub fn width(mut self, w: f32) -> Pen { self.width = w; self }
}
fn h01(i: u32, k: u32, seed: u32) -> f32 { crate::soft::hash2(i as i32, k as i32, seed) }
fn mid(a: [f32; 2], b: [f32; 2]) -> [f32; 2] { [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5] }
fn dist(a: [f32; 2], b: [f32; 2]) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]) }

/// Turn a run of points into `Draw::Ink` curves. `smooth`: a flowing line through the points (they become control points,
/// the line passes through their midpoints); otherwise straight pieces with corners. Nothing is allocated.
pub(crate) fn path_curves(pen: &Pen, pts: &[[f32; 2]], closed: bool, smooth: bool, clip: Rect, alpha: f32, budget: &mut usize, sink: &mut dyn FnMut(Draw)) {
    let n = pts.len(); if n < 2 || pen.progress <= 0.0 || alpha <= 0.003 { return; }
    let jit = |i: usize| -> [f32; 2] { let p = pts[i % n]; if pen.wobble == 0.0 { p } else { [p[0] + pen.wobble * (h01(i as u32 % n as u32, 1, pen.seed) - 0.5) * 2.0, p[1] + pen.wobble * (h01(i as u32 % n as u32, 2, pen.seed) - 0.5) * 2.0] } };
    let mut total = 0.0; for i in 0..if closed { n } else { n - 1 } { total += dist(pts[i], pts[(i + 1) % n]); }
    let limit = total * pen.progress; let color = [pen.color[0], pen.color[1], pen.color[2], (pen.color[3] as f32 * alpha) as u8];
    let mut u = 0.0f32; let mut done = false;
    let mut emit = |a: [f32; 2], c: [f32; 2], b: [f32; 2], mut ends: u8, u: &mut f32, done: &mut bool| {
        if *done || *budget >= INK_FRAME_CURVES { return; }
        let len = (dist(a, c) + dist(c, b)) * 0.96; let (mut c2, mut b2) = (c, b);
        if *u + len > limit { let t = ((limit - *u) / len.max(0.001)).clamp(0.0, 1.0); if t <= 0.01 { *done = true; return; } let ac = [a[0] + (c[0] - a[0]) * t, a[1] + (c[1] - a[1]) * t]; let cb = [c[0] + (b[0] - c[0]) * t, c[1] + (b[1] - c[1]) * t]; c2 = ac; b2 = [ac[0] + (cb[0] - ac[0]) * t, ac[1] + (cb[1] - ac[1]) * t]; ends |= 2; *done = true; }
        *budget += 1; sink(Draw::Ink { a, c: c2, b: b2, width: pen.width, color, kind: pen.kind, seed: pen.seed, u: *u, ends, clip }); *u += len;
    };
    if !smooth || n == 2 {
        let segs = if closed { n } else { n - 1 };
        for i in 0..segs { let (a, b) = (jit(i), jit(i + 1)); let ends = if closed { 0 } else { (i == 0) as u8 | ((i == segs - 1) as u8) << 1 }; emit(a, mid(a, b), b, ends, &mut u, &mut done); }
    } else if closed {
        let mut a = mid(jit(n - 1), jit(0)); for i in 0..n { let c = jit(i); let b = mid(c, jit(i + 1)); emit(a, c, b, 0, &mut u, &mut done); a = b; }
    } else {
        let mut a = jit(0); for i in 1..n - 1 { let c = jit(i); let b = if i == n - 2 { jit(n - 1) } else { mid(c, jit(i + 1)) }; emit(a, c, b, (i == 1) as u8 | ((i == n - 2) as u8) << 1, &mut u, &mut done); a = b; }
    }
}

/// Paths of the line icons replayed as ink: `icons::paint_ink` drives this the way it drives the atlas painter.
pub(crate) struct InkPen<'a> { ui: &'a mut Ui, r: Rect, pen: Pen, pts: [[f32; 2]; 72], n: usize, starts: [usize; 8], subs: usize, at: [f32; 2] }
impl InkPen<'_> {
    fn map(&self, x: f32, y: f32) -> [f32; 2] { [self.r.x + x / 24.0 * self.r.w, self.r.y + y / 24.0 * self.r.h] }
    fn add(&mut self, x: f32, y: f32) { if self.n < self.pts.len() { self.pts[self.n] = self.map(x, y); self.n += 1; } self.at = [x, y]; }
    pub fn m(&mut self, x: f32, y: f32) { if self.subs < self.starts.len() { self.starts[self.subs] = self.n; self.subs += 1; } self.add(x, y); }
    pub fn l(&mut self, x: f32, y: f32) { self.add(x, y); }
    pub fn c(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { let a = self.at; for i in 1..=5 { let t = i as f32 / 5.0; let u = 1.0 - t; self.add(u * u * u * a[0] + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x, u * u * u * a[1] + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y); } }
    pub fn q(&mut self, cx: f32, cy: f32, x: f32, y: f32) { let a = self.at; for i in 1..=4 { let t = i as f32 / 4.0; let u = 1.0 - t; self.add(u * u * a[0] + 2.0 * u * t * cx + t * t * x, u * u * a[1] + 2.0 * u * t * cy + t * t * y); } }
    pub fn z(&mut self) { if self.subs > 0 { let s = self.starts[self.subs - 1]; if self.n > s && self.n < self.pts.len() { self.pts[self.n] = self.pts[s]; self.n += 1; } } }
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) { let steps = (((a1 - a0).abs() / 40.0).ceil() as usize).clamp(2, 10); for i in 0..=steps { let a = (a0 + (a1 - a0) * i as f32 / steps as f32).to_radians(); self.add(cx + a.cos() * r, cy + a.sin() * r); } }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32) { self.m(cx + r, cy); self.arc(cx, cy, r, 40.0, 400.0); }
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) { self.m(x + r, y); self.l(x + w - r, y); self.q(x + w, y, x + w, y + r); self.l(x + w, y + h - r); self.q(x + w, y + h, x + w - r, y + h); self.l(x + r, y + h); self.q(x, y + h, x, y + h - r); self.l(x, y + r); self.q(x, y, x + r, y); }
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) { self.m(x1, y1); self.l(x2, y2); }
    pub fn sw(&mut self, w: f32) { self.pen.width = w / 24.0 * self.r.w; }
    pub fn butt(&mut self, _on: bool) {}
    fn flush(&mut self, fill: bool) {
        for s in 0..self.subs {
            let (a, b) = (self.starts[s], if s + 1 < self.subs { self.starts[s + 1] } else { self.n }); if b < a + 2 { continue; }
            let pts = &self.pts[a..b]; let clip = self.ui.xclip(); let alpha = self.ui.alpha; let pen = Pen { seed: self.pen.seed + s as u32, ..self.pen };
            let mut inks = self.ui.inks; let ui = &mut *self.ui; path_curves(&pen, pts, false, true, clip, alpha, &mut inks, &mut |d| ui.push(d)); ui.inks = inks;
            if fill { ui.hatch(&Pen { width: pen.width * 0.9, wobble: 0.0, ..pen }, pts, pen.width * 1.05, 0.6); }
        }
        self.n = 0; self.subs = 0;
    }
    pub fn stroke(&mut self) { self.flush(false) }
    pub fn fill(&mut self) { self.flush(true) }
    pub fn dot(&mut self, cx: f32, cy: f32, r: f32) { let p = self.map(cx, cy); let w = r / 24.0 * self.r.w * 2.0; let pen = Pen { width: w.max(0.8), wobble: 0.0, ..self.pen }; self.ui.stroke_line(&pen, p, [p[0] + 0.01, p[1] + 0.01]); }
}

/// One sheet of material, described before it is laid down.
pub struct SheetB<'a> { ui: &'a mut Ui, r: Rect, rot: f32, radius: f32, stuff: Stuff, edge: Edge, sides: u8, seed: u32, tint: Color, lift: f32, thick: f32, curl: f32 }
impl SheetB<'_> {
    pub fn edge(mut self, e: Edge) -> Self { self.edge = e; self }
    pub fn sides(mut self, s: u8) -> Self { self.sides = s; self }
    pub fn rot(mut self, r: f32) -> Self { self.rot = r; self }
    pub fn radius(mut self, r: f32) -> Self { self.radius = r; self }
    pub fn seed(mut self, s: u32) -> Self { self.seed = s; self }
    pub fn tint(mut self, c: Color) -> Self { self.tint = c; self }
    pub fn lift(mut self, l: f32) -> Self { self.lift = l; self }
    pub fn thick(mut self, t: f32) -> Self { self.thick = t; self }
    pub fn curl(mut self, c: f32) -> Self { self.curl = c; self }
    pub fn draw(self) { let ui = self.ui; if ui.alpha <= 0.003 { return; } let d = Draw::Sheet { r: self.r, rot: self.rot, radius: self.radius, stuff: self.stuff, edge: self.edge, sides: self.sides, seed: self.seed, tint: ui.ca(self.tint), lift: self.lift, thick: self.thick, curl: self.curl, clip: ui.xclip() }; ui.push(d); }
}

pub(crate) fn compose(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] { mat_mul(a, b) }
fn mat_mul(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] { [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]] }
fn mat_inv(m: &[f32; 6]) -> [f32; 6] { let det = m[0] * m[3] - m[1] * m[2]; let i = if det.abs() < 1e-9 { 0.0 } else { 1.0 / det }; [m[3] * i, -m[1] * i, -m[2] * i, m[0] * i, (m[2] * m[5] - m[3] * m[4]) * i, (m[1] * m[4] - m[0] * m[5]) * i] }
fn mat_pt(m: &[f32; 6], p: [f32; 2]) -> [f32; 2] { [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]] }
fn mat_box(m: &[f32; 6], r: Rect) -> Rect {
    if r.w > 1.0e5 { return r; }
    let c = [mat_pt(m, [r.x, r.y]), mat_pt(m, [r.right(), r.y]), mat_pt(m, [r.x, r.bottom()]), mat_pt(m, [r.right(), r.bottom()])];
    let (x0, x1) = (c[0][0].min(c[1][0]).min(c[2][0]).min(c[3][0]), c[0][0].max(c[1][0]).max(c[2][0]).max(c[3][0])); let (y0, y1) = (c[0][1].min(c[1][1]).min(c[2][1]).min(c[3][1]), c[0][1].max(c[1][1]).max(c[2][1]).max(c[3][1]));
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}
/// The matrix that turns by `angle` (radians, clockwise) about `pivot`.
pub fn rot_about(angle: f32, pivot: [f32; 2]) -> [f32; 6] { let (s, c) = angle.sin_cos(); [c, s, -s, c, pivot[0] - c * pivot[0] + s * pivot[1], pivot[1] - s * pivot[0] - c * pivot[1]] }

impl Ui {
    pub fn style(&self) -> UiStyle { self.style }
    pub fn valley(&self) -> bool { self.style == UiStyle::Valley }
    /// Switch between the valley's objects and the Plain accessibility style. Takes effect on the next frame.
    pub fn set_style(&mut self, s: UiStyle) { if s != self.style { self.style = s; self.mark_style_changed(); } }
    /// Bounds on the canvas of a rect given in the current (possibly turned) space.
    pub fn to_canvas(&self, r: Rect) -> Rect { if self.m == IDENTITY { r } else { mat_box(&self.m, r) } }
    /// Where a widget sits on the canvas for moving focus: its own size about its turned centre, so rows in a tilted list
    /// do not overlap the way their bounding boxes would. Quarter turns swap width and height.
    pub(crate) fn nav_rect(&self, r: Rect) -> Rect {
        if self.m == IDENTITY { return r; } let m = &self.m; let bb = mat_box(m, r); let (sx, sy) = (m[0].hypot(m[1]), m[2].hypot(m[3])); let sin = if sx > 0.0 { (m[1] / sx).abs() } else { 0.0 };
        let (w, h) = if sin < 0.5 { (r.w * sx, r.h * sy) } else if sin > 0.866 { (r.h * sy, r.w * sx) } else { (bb.w, bb.h) }; let c = bb.center(); Rect::new(c[0] - w * 0.5, c[1] - h * 0.5, w, h)
    }
    /// Draw and hit-test everything inside under an affine transform (see `Draw::Transform`). Nests.
    pub fn with_transform(&mut self, m: [f32; 6], f: impl FnOnce(&mut Ui)) {
        let (old_m, old_mouse, old_clip) = (self.m, self.mouse, self.clip_r); let inv = mat_inv(&m);
        self.m = mat_mul(&old_m, &m); self.mouse = mat_pt(&inv, old_mouse); self.clip_r = mat_box(&inv, old_clip).inset(-2.0);
        f(self); self.m = old_m; self.mouse = old_mouse; self.clip_r = old_clip;
    }
    pub fn with_rot(&mut self, angle: f32, pivot: [f32; 2], f: impl FnOnce(&mut Ui)) { if angle == 0.0 { f(self) } else { self.with_transform(rot_about(angle, pivot), f) } }

    // ---------- materials ----------
    /// A sheet of material: `ui.stuff(r, Stuff::Paper).edge(Edge::Deckle).lift(3.0).draw()`.
    pub fn stuff(&mut self, r: Rect, stuff: Stuff) -> SheetB<'_> { SheetB { ui: self, r, rot: 0.0, radius: 0.0, stuff, edge: Edge::Straight, sides: SIDES_ALL, seed: 1 + stuff as u32 * 7, tint: [255; 4], lift: 0.0, thick: 0.0, curl: 0.0 } }
    /// A soft stain or wash filling the ellipse of `r`.
    pub fn blot(&mut self, r: Rect, color: Color, soft: f32, seed: u32) { if self.alpha > 0.003 { let d = Draw::Blot { r, rot: 0.0, color: self.ca(color), soft, seed, add: false, clip: self.xclip() }; self.push(d); } }
    /// A patch of warm light (added, not blended): a candle, the crack between two things being fused.
    pub fn light(&mut self, r: Rect, color: Color, soft: f32, seed: u32) { if self.alpha > 0.003 { let d = Draw::Blot { r, rot: 0.0, color: self.ca(color), soft, seed, add: true, clip: self.xclip() }; self.push(d); } }
    pub fn seal(&mut self, c: [f32; 2], radius: f32, color: Color, seed: u32, press: f32) { if self.alpha > 0.003 { let d = Draw::Seal { c, radius, color: self.ca(color), seed, press, clip: self.xclip() }; self.push(d); } }
    /// A vignette about any rect: clear inside `inner`, `color` beyond `outer` (fractions of the half size). An eye, a porthole.
    pub fn vignette_in(&mut self, r: Rect, color: Color, inner: f32, outer: f32) { let d = Draw::Vignette { r, color: self.ca(color), inner, outer, clip: self.xclip() }; self.push(d); }
    pub fn vignette(&mut self, color: Color, inner: f32, outer: f32) { let r = self.canvas(); let d = Draw::Vignette { r, color: self.ca(color), inner, outer, clip: self.xclip() }; self.push(d); }

    // ---------- ink ----------
    fn curves(&mut self, pen: &Pen, pts: &[[f32; 2]], closed: bool, smooth: bool) { let (clip, alpha) = (self.xclip(), self.alpha); let mut inks = self.inks; path_curves(pen, pts, closed, smooth, clip, alpha, &mut inks, &mut |d| self.push(d)); self.inks = inks; }
    /// A flowing line through the points.
    pub fn stroke_path(&mut self, pen: &Pen, pts: &[[f32; 2]]) { self.curves(pen, pts, false, true) }
    /// A closed flowing outline.
    pub fn stroke_loop(&mut self, pen: &Pen, pts: &[[f32; 2]]) { self.curves(pen, pts, true, true) }
    /// Straight pieces with corners.
    pub fn stroke_poly(&mut self, pen: &Pen, pts: &[[f32; 2]], closed: bool) { self.curves(pen, pts, closed, false) }
    pub fn stroke_line(&mut self, pen: &Pen, a: [f32; 2], b: [f32; 2]) { self.curves(pen, &[a, b], false, false) }
    /// A ring drawn by hand: it starts where the seed says and overshoots its own beginning a little.
    pub fn stroke_ellipse(&mut self, pen: &Pen, r: Rect) {
        let c = r.center(); let (rx, ry) = (r.w * 0.5 / 0.924, r.h * 0.5 / 0.924); let a0 = h01(pen.seed, 3, 77) * std::f32::consts::TAU; let mut pts = [[0.0; 2]; 11];
        for (i, p) in pts.iter_mut().enumerate() { let a = a0 + i as f32 * std::f32::consts::TAU / 8.0; let k = 1.0 + 0.02 * i as f32 * (h01(pen.seed, 4, 9) - 0.5); *p = [c[0] + a.cos() * rx * k, c[1] + a.sin() * ry * k]; }
        self.curves(pen, &pts, false, true);
    }
    pub fn stroke_circle(&mut self, pen: &Pen, c: [f32; 2], radius: f32) { self.stroke_ellipse(pen, Rect::new(c[0] - radius, c[1] - radius, radius * 2.0, radius * 2.0)) }
    /// A box ruled by hand: four lines that run a little past the corners.
    pub fn stroke_rect(&mut self, pen: &Pen, r: Rect) {
        let o = 1.2 + pen.width * 0.5; let sides = [([r.x - o, r.y], [r.right() + o * 0.6, r.y]), ([r.right(), r.y - o * 0.5], [r.right(), r.bottom() + o]), ([r.right() + o, r.bottom()], [r.x - o * 0.7, r.bottom()]), ([r.x, r.bottom() + o * 0.6], [r.x, r.y - o])];
        for (i, (a, b)) in sides.iter().enumerate() { let p = Pen { seed: pen.seed + i as u32 * 13, ..*pen }; self.curves(&p, &[*a, mid(*a, *b), *b], false, true); }
    }
    /// Fill a polygon with parallel pen lines (even-odd), the way a drawing is shaded with a nib. `angle` in radians.
    pub fn hatch(&mut self, pen: &Pen, poly: &[[f32; 2]], spacing: f32, angle: f32) {
        let n = poly.len(); if n < 3 || spacing <= 0.05 { return; } let (s, c) = angle.sin_cos(); let rot = |p: [f32; 2]| [p[0] * c + p[1] * s, -p[0] * s + p[1] * c]; let back = |p: [f32; 2]| [p[0] * c - p[1] * s, p[0] * s + p[1] * c];
        let (mut y0, mut y1) = (f32::MAX, f32::MIN); for p in poly { let q = rot(*p); y0 = y0.min(q[1]); y1 = y1.max(q[1]); }
        let lines = (((y1 - y0) / spacing) as usize).min(60); let mut y = y0 + spacing * 0.5;
        for li in 0..lines {
            let mut xs = [0.0f32; 12]; let mut k = 0;
            for i in 0..n { let (a, b) = (rot(poly[i]), rot(poly[(i + 1) % n])); if (a[1] <= y) != (b[1] <= y) && k < xs.len() { xs[k] = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]); k += 1; } }
            xs[..k].sort_by(|a, b| a.total_cmp(b));
            for j in (0..k.saturating_sub(1)).step_by(2) { let (a, b) = (xs[j] + 0.4, xs[j + 1] - 0.4); if b - a > 0.6 { let p = Pen { seed: pen.seed + li as u32 * 7 + j as u32, ..*pen }; let jit = (h01(li as u32, j as u32, pen.seed) - 0.5) * spacing * 0.3; self.curves(&p, &[back([a, y + jit]), back([b, y - jit])], false, false); } }
            y += spacing;
        }
    }
    /// The focus ring of the valley: one quick ink loop round the thing, drawn by hand.
    pub(crate) fn ink_ring(&mut self, r: Rect, radius: f32, w: f32) {
        let pen = Pen::new(InkKind::Ink, w.max(1.6), rgb(RED_INK)).seed(41).wobble(0.9); let k = radius.min(r.w * 0.5).min(r.h * 0.5) * 0.45;
        let pts = [[r.x + k, r.y - 1.0], [r.center()[0], r.y - 2.0], [r.right() - k, r.y - 1.0], [r.right() + 2.0, r.y + k], [r.right() + 2.5, r.center()[1]], [r.right() + 1.0, r.bottom() - k], [r.right() - k, r.bottom() + 1.5], [r.center()[0], r.bottom() + 2.0], [r.x + k, r.bottom() + 1.0], [r.x - 2.0, r.bottom() - k], [r.x - 2.5, r.center()[1]], [r.x - 1.5, r.y + k], [r.x + k * 1.6, r.y - 2.2], [r.x + r.w * 0.3, r.y - 2.6]];
        self.curves(&pen, &pts, false, true);
    }
    /// A line icon, drawn in ink instead of stamped from the atlas.
    pub(crate) fn ink_icon(&mut self, r: Rect, icon: Icon, color: Color) {
        let side = r.w.min(r.h); let r = r.centered(side, side); let pen = Pen::new(InkKind::Ink, icons::STROKE / 24.0 * side * 1.05, color).seed(icon as u32 * 31 + 5).wobble(side * 0.012);
        let mut p = InkPen { ui: self, r, pen, pts: [[0.0; 2]; 72], n: 0, starts: [0; 8], subs: 0, at: [0.0; 2] }; icons::paint_ink(icon, &mut p);
    }

    // ---------- type ----------
    pub fn face_measure(&mut self, s: &str, face: Typeface, size: f32) -> f32 { self.scribe.measure(s, face, size * self.a11y.text_scale) }
    fn flush_face(&mut self, color: Color) { let quads = std::mem::take(&mut self.scribe.quads); let (clip, c) = (self.xclip(), self.ca(color)); for q in &quads { self.push(Draw::Glyph { r: q.r, uv: q.uv, color: c, clip }); } self.scribe.quads = quads; self.scribe.quads.clear(); }
    /// One line in a face of the valley, baseline at `y + size`. Returns its width.
    pub fn write(&mut self, x: f32, y: f32, s: &str, face: Typeface, size: f32, color: Color) -> f32 { self.write_max(x, y, s, face, size, color, f32::MAX) }
    pub fn write_max(&mut self, x: f32, y: f32, s: &str, face: Typeface, size: f32, color: Color, max_w: f32) -> f32 {
        if s.is_empty() || self.alpha <= 0.003 { return 0.0; } let size = size * self.a11y.text_scale; self.scribe.quads.clear();
        let w = self.scribe.emit(s, face, size, x, y + size, max_w);
        if self.text_shadow { let quads = std::mem::take(&mut self.scribe.quads); let clip = self.xclip(); let sc = [20, 14, 8, (color[3] as f32 * 0.55 * self.alpha) as u8]; let o = 0.9; for q in &quads { self.push(Draw::Glyph { r: q.r.offset(o * 0.6, o), uv: q.uv, color: sc, clip }); } self.scribe.quads = quads; }
        self.flush_face(color); w
    }
    pub fn write_in(&mut self, r: Rect, s: &str, face: Typeface, size: f32, color: Color, align: Align) {
        let w = self.face_measure(s, face, size).min(r.w); let x = match align { Align::Left => r.x, Align::Center => r.x + ((r.w - w) * 0.5).round(), Align::Right => r.right() - w };
        let m = self.scribe.metrics(face, size * self.a11y.text_scale); let y = r.y + (r.h - (m.ascent + m.descent)) * 0.5 + m.ascent - size * self.a11y.text_scale; self.write_max(x, y, s, face, size, color, r.w);
    }
    /// Break into lines no wider than `w`; byte ranges land in `self.lines`.
    pub(crate) fn face_lines(&mut self, s: &str, face: Typeface, size: f32, w: f32) {
        self.lines.clear(); let size = size * self.a11y.text_scale; let space = self.scribe.measure(" ", face, size); let b = s.as_bytes(); let (mut start, mut end, mut pen, mut i) = (0usize, 0usize, 0.0f32, 0usize);
        while i <= b.len() {
            let mut j = i; while j < b.len() && b[j] != b' ' && b[j] != b'\n' { j += 1; }
            if j > i { let ww = self.scribe.measure(&s[i..j], face, size).min(w); if pen > 0.0 && pen + ww > w { self.lines.push((start as u32, end as u32)); start = i; pen = 0.0; } pen += ww + space; end = j; }
            if j >= b.len() { break; }
            if b[j] == b'\n' { self.lines.push((start as u32, end.max(start) as u32)); start = j + 1; end = j + 1; pen = 0.0; }
            i = j + 1;
        }
        if start < b.len() || self.lines.is_empty() { self.lines.push((start as u32, end.max(start).min(b.len()) as u32)); }
    }
    /// Wrapped text in a face. `progress` 0..1 = how much has been written so far (words appear in order). Returns the height.
    pub fn write_wrap(&mut self, r: Rect, s: &str, face: Typeface, size: f32, line: f32, color: Color, max_lines: u32, progress: f32) -> f32 {
        if s.is_empty() { return 0.0; } self.face_lines(s, face, size, r.w); let lines = std::mem::take(&mut self.lines); let n = lines.len().min(max_lines.max(1) as usize);
        let shown = (s.len() as f32 * progress.clamp(0.0, 1.0)) as usize;
        for (i, (a, b)) in lines.iter().take(n).enumerate() { let (a, mut b) = (*a as usize, *b as usize); if a >= shown && progress < 1.0 { break; }
        if progress < 1.0 && b > shown { b = shown; while b > a && !s.is_char_boundary(b) { b -= 1; } } self.write_max(r.x, r.y + i as f32 * line, &s[a..b], face, size, color, r.w + 1.0); }
        self.lines = lines; n as f32 * line
    }
    pub fn face_wrap_height(&mut self, s: &str, face: Typeface, size: f32, line: f32, w: f32) -> f32 { if s.is_empty() { return 0.0; } self.face_lines(s, face, size, w); self.lines.len() as f32 * line }
    /// A line in someone's hand: the letters sit a little off the line and lean a little, never the same twice. `mess` 0 = neat.
    pub fn hand(&mut self, x: f32, y: f32, s: &str, face: Typeface, size: f32, color: Color, mess: f32, seed: u32) -> f32 {
        if s.is_empty() || self.alpha <= 0.003 { return 0.0; } let size = size * self.a11y.text_scale; self.scribe.quads.clear(); let w = self.scribe.emit(s, face, size, x, y + size, f32::MAX);
        let quads = std::mem::take(&mut self.scribe.quads); let (clip, c) = (self.xclip(), self.ca(color));
        for (i, q) in quads.iter().enumerate() { let dy = (h01(i as u32, 1, seed) - 0.5) * 0.09 * size * mess; let rot = (h01(i as u32, 2, seed) - 0.5) * 0.12 * mess; self.push(Draw::Mark { r: q.r.offset(0.0, dy), rot, uv: q.uv, color: c, clip }); }
        self.scribe.quads = quads; self.scribe.quads.clear(); w
    }
    /// Text cut into stone or wood: the letters dark, with a lit lower edge.
    pub fn carve(&mut self, x: f32, y: f32, s: &str, face: Typeface, size: f32, dark: Color, lit: Color) -> f32 { let room = (self.canvas().w * 1.2 - x).clamp(40.0, 900.0); self.write_max(x + 0.6, y + 0.9, s, face, size, lit, room); self.write_max(x, y, s, face, size, dark, room) }
}
