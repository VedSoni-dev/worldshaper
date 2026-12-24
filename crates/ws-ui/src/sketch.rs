//! Small ink drawings made from what a thing is: a creature from its `BodyDef`, a block from its `Shape`, a tree from its
//! `TreeShape`, and a handful of subjects laws and beliefs talk about (a moon, a flame, water). The chronicler's hand:
//! a few confident outlines, shading hatched on the side away from the light, never filled in.
//! Used in the History book, on recipe cards, for what a villager believes, and on the Describe page.
//! A drawing can be shown part-way (`Pen::progress`): its strokes appear in the order a hand would make them.
use crate::draw::*;
use crate::valley::Pen;
use crate::widgets::Ui;
use ws_types::*;

#[derive(Clone, Copy, Debug)]
pub enum Sketch<'a> { Body(&'a BodyDef), Block(Shape), Tree(TreeShape), /** By role alone (kept for callers without a registry). */ Item(ItemRole, ToolClass), /** By silhouette, as the icon in the pack. */ Made(crate::sketch_items::ItemInk), Moon, Sun, Star, Flame, Water, Eye, House, Person, Bread, Book, Bell, Stone, Spell,
    /** Things the mystery is made of. */ Chair, Door, Page, Notes, Hand, Grave, Shadow, /** A small oddity from a clue card, by its number in `ODD`. */ Odd(u8), Unknown }

const WORDS: &[(&str, u8)] = &[("moon", 0), ("night", 0), ("sun", 1), ("day", 1), ("star", 2), ("sky", 2), ("fire", 3), ("flame", 3), ("burn", 3), ("torch", 3), ("ember", 3), ("warm", 3), ("water", 4), ("rain", 4), ("river", 4), ("sea", 4), ("flood", 4), ("eye", 5), ("watch", 5), ("fate", 5),
    ("house", 6), ("home", 6), ("village", 6), ("shelter", 6), ("built", 6), ("wrenfold", 6), ("bread", 8), ("hunger", 8), ("food", 8), ("grain", 8), ("crop", 8), ("book", 9), ("history", 9), ("bell", 10), ("stone", 11), ("gravity", 11), ("rock", 11), ("magic", 12), ("spell", 12), ("miscast", 12),
    ("tree", 13), ("wood", 13), ("forest", 13), ("paleleaf", 13), ("pine", 13), ("sapling", 13), ("leaf", 13), ("stump", 13), ("villager", 7), ("people", 7), ("god", 7), ("you ", 7), ("blame", 7), ("told", 7)];
impl<'a> Sketch<'a> {
    /// The drawing for a thing in the registry.
    pub fn of_thing(t: Thing, reg: &'a Registry) -> Sketch<'a> {
        match t.kind {
            ThingKind::Creature => reg.species(t.key).map(|d| Sketch::Body(&d.body)).unwrap_or(Sketch::Unknown),
            ThingKind::Block => match reg.block_by_key(t.key) { Some(d) if d.tags.iter().any(|g| matches!(g.as_str(), "trunk" | "leaf" | "sapling")) => Sketch::Tree(TreeShape::Round), Some(d) if d.tags.iter().any(|g| g.as_str() == "liquid") => Sketch::Water, Some(d) => Sketch::Block(d.shape), None => Sketch::Unknown },
            ThingKind::Item => reg.item(t.key).map(|d| Sketch::Made(crate::sketch_items::ink_of(d))).unwrap_or(Sketch::Unknown),
            ThingKind::Spell => Sketch::Spell, ThingKind::Building => Sketch::House,
        }
    }
    /// The subject of a sentence: a species or thing it names, else the first familiar word.
    pub fn of_words(s: &str, reg: &'a Registry) -> Sketch<'a> {
        let low = &s[..s.char_indices().nth(240).map(|c| c.0).unwrap_or(s.len())];
        for d in &reg.species { if !d.name.is_empty() && (find_ci(low, &d.name).is_some() || (!d.plural.is_empty() && find_ci(low, &d.plural).is_some())) { return Sketch::Body(&d.body); } }
        // People are the last resort: almost every sentence has a "you" in it.
        let mut best: Option<(usize, u8)> = None; for (w, k) in WORDS { if let Some(at) = find_ci(low, w) { let at = if *k == 7 { at + 10_000 } else { at }; if best.is_none_or(|b| at < b.0) { best = Some((at, *k)); } } }
        if best.is_none_or(|b| b.1 == 7) { for (w, sk) in MYSTERY { if find_ci(low, w).is_some() { return *sk; } } if let Some(i) = crate::sketch_items::ink_of_word(low) { return Sketch::Made(i); } }
        match best.map(|b| b.1) { Some(0) => Sketch::Moon, Some(1) => Sketch::Sun, Some(2) => Sketch::Star, Some(3) => Sketch::Flame, Some(4) => Sketch::Water, Some(5) => Sketch::Eye, Some(6) => Sketch::House, Some(7) => Sketch::Person, Some(8) => Sketch::Bread, Some(9) => Sketch::Book, Some(10) => Sketch::Bell, Some(11) => Sketch::Stone, Some(12) => Sketch::Spell, Some(13) => Sketch::Tree(TreeShape::Round), _ => Sketch::Unknown }
    }
}

/// What the clue cards ask for by one exact word (content/clues, `sketch`), and the number of its drawing in `odd`.
const ODD: &[(&str, u8)] = &[("post", 0), ("ring", 1), ("stones", 1), ("dots", 2), ("tally", 3), ("face", 4), ("rings", 5), ("teeth", 6), ("steps", 7), ("shoe", 8), ("paws", 9), ("drawing", 9), ("desk", 10), ("line", 11), ("mouth", 12), ("bolt", 13), ("plinth", 14), ("law", 15)];
const MYSTERY: &[(&str, Sketch<'static>)] = &[("chair", Sketch::Chair), ("seat", Sketch::Chair), ("door", Sketch::Door), ("gate", Sketch::Door), ("page", Sketch::Page), ("leaf", Sketch::Page), ("letter", Sketch::Page), ("note", Sketch::Page), ("melody", Sketch::Notes), ("song", Sketch::Notes), ("tune", Sketch::Notes),
    ("hum", Sketch::Notes), ("hand", Sketch::Hand), ("print", Sketch::Hand), ("carving", Sketch::Hand), ("grave", Sketch::Grave), ("cairn", Sketch::Grave), ("tomb", Sketch::Grave), ("shadow", Sketch::Shadow), ("noon", Sketch::Shadow), ("oak", Sketch::Tree(TreeShape::Round)), ("name", Sketch::Page), ("struck", Sketch::Page), ("shaper", Sketch::Person)];
impl<'a> Sketch<'a> {
    /// The drawing for a key from the story or the content: a thing in the registry by that key, else the words in the key
    /// ("empty_chair", "bell_that_answers"). Clue cards and errands are drawn from this.
    pub fn of_key(key: Sym, reg: &'a Registry) -> Sketch<'a> {
        if key.is_none() { return Sketch::Unknown; }
        if let Some(o) = ODD.iter().find(|o| o.0 == key.as_str()) { return Sketch::Odd(o.1); }
        if key.as_str() == "chair" { return Sketch::Chair; }
        for kind in [ThingKind::Creature, ThingKind::Item, ThingKind::Block] { let t = Thing { kind, key }; if reg.exists(t) { return Sketch::of_thing(t, reg); } }
        let k = key.as_str(); for (w, sk) in MYSTERY { if find_ci(k, w).is_some() { return *sk; } }
        Sketch::of_words(k, reg)
    }
}

/// Where `needle` first appears in `hay`, ignoring ASCII case. No allocation: this runs for HUD pages every frame.
pub(crate) fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes()); if n.is_empty() || n.len() > h.len() { return None; }
    (0..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

pub(crate) struct Sk<'a> { ui: &'a mut Ui, c: [f32; 2], k: f32, pen: Pen, n: u32, total: u32, dry: bool }
impl Sk<'_> {
    pub(crate) fn go(&mut self) -> Option<Pen> { let i = self.n; self.n += 1; if self.dry { return None; } let t = (self.pen.progress * self.total as f32 - i as f32).clamp(0.0, 1.0); if t <= 0.0 { None } else { Some(Pen { progress: t, seed: self.pen.seed.wrapping_add(i * 17), ..self.pen }) } }
    pub(crate) fn map(&self, pts: &[[f32; 2]], out: &mut [[f32; 2]; 20]) -> usize { let n = pts.len().min(20); for i in 0..n { out[i] = [self.c[0] + pts[i][0] * self.k, self.c[1] + pts[i][1] * self.k]; } n }
    /// A flowing open line.
    pub(crate) fn path(&mut self, pts: &[[f32; 2]]) { if let Some(p) = self.go() { let mut b = [[0.0; 2]; 20]; let n = self.map(pts, &mut b); self.ui.stroke_path(&p, &b[..n]); } }
    /// A flowing closed outline.
    pub(crate) fn lp(&mut self, pts: &[[f32; 2]]) { if let Some(p) = self.go() { let mut b = [[0.0; 2]; 20]; let n = self.map(pts, &mut b); self.ui.stroke_loop(&p, &b[..n]); } }
    /// Straight pieces.
    pub(crate) fn poly(&mut self, pts: &[[f32; 2]], closed: bool) { if let Some(p) = self.go() { let mut b = [[0.0; 2]; 20]; let n = self.map(pts, &mut b); self.ui.stroke_poly(&p, &b[..n], closed); } }
    pub(crate) fn ring(&mut self, x: f32, y: f32, r: f32) { if let Some(p) = self.go() { self.ui.stroke_circle(&p, [self.c[0] + x * self.k, self.c[1] + y * self.k], r * self.k); } }
    pub(crate) fn dot(&mut self, x: f32, y: f32, w: f32) { if let Some(p) = self.go() { let q = [self.c[0] + x * self.k, self.c[1] + y * self.k]; self.ui.stroke_line(&Pen { width: (w * self.k).max(p.width * 1.2), wobble: 0.0, ..p }, q, [q[0] + 0.02, q[1] + 0.02]); } }
    /// Hatching on the shaded side.
    pub(crate) fn shade(&mut self, poly: &[[f32; 2]], spacing: f32) { if let Some(p) = self.go() { let mut b = [[0.0; 2]; 20]; let n = self.map(poly, &mut b); let alpha = (p.color[3] as f32 * 0.6 * p.progress) as u8; self.ui.hatch(&Pen { width: p.width * 0.7, color: [p.color[0], p.color[1], p.color[2], alpha], wobble: 0.0, progress: 1.0, ..p }, &b[..n], spacing * self.k, 0.9); } }
    pub(crate) fn ground(&mut self, x0: f32, x1: f32, y: f32) { self.path(&[[x0, y], [(x0 + x1) * 0.5, y + 0.02], [x1, y - 0.01]]); }
}

fn quadruped(s: &mut Sk, b: &BodyDef) {
    let (g, lg, nk, hd, tl) = (b.girth_pct as f32 / 100.0, b.leg_pct as f32 / 100.0, b.neck_pct as f32 / 100.0, b.head_pct as f32 / 100.0, b.tail_pct as f32 / 100.0);
    let ry = (0.2 * g).clamp(0.12, 0.3); let foot = (ry + 0.42 * lg).min(0.84);
    s.lp(&[[-0.34, -ry * 0.9], [0.1, -ry * 1.15], [0.48, -ry * 0.85], [0.58, 0.0], [0.46, ry], [0.05, ry * 1.1], [-0.32, ry * 0.9], [-0.42, 0.0]]);
    let (hx, hy, hs) = (-0.6, -0.1 - 0.2 * nk, 0.2 * hd);
    s.path(&[[-0.28, -ry * 0.85], [-0.38, -0.1 - 0.12 * nk], [hx + hs * 0.8, hy - hs * 0.4]]); s.path(&[[-0.4, ry * 0.35], [-0.47, 0.02 - 0.04 * nk], [hx + hs * 0.3, hy + hs * 0.8]]);
    s.lp(&[[hx + hs * 0.9, hy - hs * 0.5], [hx, hy - hs * 0.95], [hx - hs * 1.0, hy - hs * 0.25], [hx - hs * 1.9, hy + hs * 0.3], [hx - hs * 1.1, hy + hs * 0.75], [hx + hs * 0.6, hy + hs * 0.75]]);
    for e in 0..b.ears.min(2) { let o = e as f32 * hs * 0.45; s.poly(&[[hx + hs * 0.05 + o, hy - hs * 0.85], [hx + hs * 0.35 + o, hy - hs * 1.95], [hx + hs * 0.7 + o, hy - hs * 0.7]], false); }
    for h in 0..b.horns.min(2) { let o = h as f32 * hs * 0.3; s.path(&[[hx - hs * 0.2 + o, hy - hs * 0.9], [hx - hs * 0.5 + o, hy - hs * 2.0], [hx + hs * 0.1 + o, hy - hs * 2.7]]); }
    s.dot(hx - hs * 0.45, hy - hs * 0.15, 0.035); if b.glow_eyes { s.ring(hx - hs * 0.45, hy - hs * 0.15, hs * 0.3); }
    for (x, back) in [(-0.22, false), (-0.31, true), (0.4, false), (0.31, true)] { let top = if back { ry * 0.6 } else { ry * 0.9 }; s.path(&[[x, top], [x - 0.03, (top + foot) * 0.5], [x + 0.02, foot], [x - 0.07, foot + 0.01]]); }
    if tl > 0.05 { s.path(&[[0.56, -ry * 0.3], [0.7, -0.02], [0.8 + 0.04 * tl, 0.2 * tl], [0.76 + 0.06 * tl, 0.42 * tl]]); s.path(&[[0.5, ry * 0.2], [0.62, 0.12], [0.7, 0.3 * tl], [0.76 + 0.06 * tl, 0.42 * tl]]); }
    if b.mane { for i in 0..4 { let t = i as f32 / 3.0; let (x, y) = (-0.32 - 0.12 * t, -ry * 0.9 - (0.1 + 0.16 * nk) * t); s.path(&[[x, y], [x + 0.07, y - 0.09], [x + 0.11, y - 0.02]]); } }
    if b.spikes { s.poly(&[[-0.2, -ry * 1.05], [-0.12, -ry * 1.6], [-0.02, -ry * 1.1], [0.08, -ry * 1.7], [0.18, -ry * 1.1], [0.28, -ry * 1.55], [0.38, -ry * 0.95]], false); }
    if b.shell { s.path(&[[-0.3, -ry * 0.7], [0.0, -ry * 2.0], [0.5, -ry * 0.7]]); s.path(&[[0.0, -ry * 1.75], [0.05, -ry * 1.1]]); s.path(&[[0.22, -ry * 1.45], [0.26, -ry * 1.0]]); }
    if b.wings { s.path(&[[-0.1, -ry * 0.9], [0.1, -0.75], [0.62, -0.62], [0.36, -0.42], [0.5, -0.3], [0.2, -ry * 0.95]]); }
    s.shade(&[[-0.28, ry * 0.25], [0.5, ry * 0.25], [0.44, ry * 0.95], [0.04, ry * 1.05], [-0.28, ry * 0.85]], 0.075);
    s.ground(-0.5, 0.62, foot + 0.05);
}
fn biped(s: &mut Sk, big: bool) {
    let k = if big { 1.12 } else { 1.0 };
    s.ring(0.0, -0.58 * k, 0.15 * k);
    s.lp(&[[-0.2 * k, -0.38], [0.2 * k, -0.38], [0.24 * k, 0.1], [0.0, 0.16], [-0.24 * k, 0.1]]);
    s.path(&[[-0.2 * k, -0.34], [-0.38 * k, -0.06], [-0.3 * k, 0.16]]); s.path(&[[0.2 * k, -0.34], [0.4 * k, -0.1], [0.34 * k, 0.14]]);
    s.path(&[[-0.12, 0.14], [-0.15, 0.5], [-0.14, 0.82], [-0.26, 0.83]]); s.path(&[[0.12, 0.14], [0.14, 0.5], [0.13, 0.82], [0.25, 0.83]]);
    s.shade(&[[0.02, -0.34], [0.2 * k, -0.34], [0.22 * k, 0.08], [0.02, 0.13]], 0.075); s.ground(-0.4, 0.45, 0.87);
}
fn creature(s: &mut Sk, b: &BodyDef) {
    match b.plan.base() {
        BodyPlan::Quadruped => quadruped(s, b),

        BodyPlan::Biped | BodyPlan::Person => biped(s, false), BodyPlan::Giant => biped(s, true),
        BodyPlan::Bird => {
            s.lp(&[[-0.3, -0.1], [0.0, -0.3], [0.4, -0.12], [0.7, 0.12], [0.3, 0.22], [-0.1, 0.24], [-0.34, 0.1]]); s.ring(-0.42, -0.3, 0.14); s.poly(&[[-0.54, -0.34], [-0.78, -0.26], [-0.54, -0.22]], false); s.dot(-0.44, -0.33, 0.03);
            s.path(&[[-0.14, -0.08], [0.16, 0.08], [0.46, 0.02]]); s.path(&[[0.0, 0.0], [0.2, 0.14], [0.42, 0.1]]); s.path(&[[0.62, 0.1], [0.86, 0.02]]); s.path(&[[0.6, 0.16], [0.84, 0.2]]);
            s.path(&[[-0.06, 0.24], [-0.08, 0.6], [-0.18, 0.62]]); s.path(&[[0.12, 0.24], [0.12, 0.6], [0.02, 0.62]]); s.shade(&[[-0.1, 0.06], [0.5, 0.12], [0.3, 0.21], [-0.1, 0.23]], 0.07); s.ground(-0.4, 0.4, 0.66);
        }
        BodyPlan::Fish => { s.lp(&[[-0.7, 0.0], [-0.4, -0.26], [0.1, -0.3], [0.5, -0.08], [0.5, 0.08], [0.1, 0.3], [-0.4, 0.26]]); s.poly(&[[0.5, -0.04], [0.84, -0.3], [0.76, 0.0], [0.84, 0.3], [0.5, 0.04]], false); s.dot(-0.48, -0.06, 0.035); s.path(&[[-0.3, -0.2], [-0.24, 0.0], [-0.3, 0.2]]); s.path(&[[-0.05, -0.29], [0.1, -0.5], [0.3, -0.2]]); s.shade(&[[-0.5, 0.06], [0.48, 0.06], [0.1, 0.28], [-0.4, 0.24]], 0.075); for i in 0..3 { let x = -0.3 + i as f32 * 0.5; s.path(&[[x, 0.62], [x + 0.12, 0.56], [x + 0.26, 0.62]]); } }
        BodyPlan::Serpent => { s.path(&[[-0.74, 0.3], [-0.5, -0.1], [-0.2, 0.3], [0.1, -0.1], [0.4, 0.3], [0.62, 0.0], [0.6, -0.34]]); s.path(&[[-0.74, 0.46], [-0.5, 0.06], [-0.2, 0.46], [0.1, 0.06], [0.42, 0.44], [0.78, 0.02], [0.74, -0.36]]); s.lp(&[[0.56, -0.34], [0.6, -0.56], [0.76, -0.56], [0.8, -0.36], [0.68, -0.26]]); s.dot(0.64, -0.46, 0.03); s.poly(&[[0.68, -0.56], [0.7, -0.72], [0.62, -0.8]], false); s.ground(-0.8, 0.8, 0.52); }
        BodyPlan::Bug => { s.ring(-0.42, 0.0, 0.14); s.ring(-0.1, 0.0, 0.2); s.lp(&[[0.1, -0.2], [0.5, -0.24], [0.74, 0.0], [0.5, 0.24], [0.1, 0.2]]); for i in 0..3 { let x = -0.22 + i as f32 * 0.16; s.path(&[[x, 0.16], [x - 0.12, 0.42], [x - 0.04, 0.62]]); s.path(&[[x, -0.16], [x - 0.12, -0.42], [x - 0.2, -0.36]]); } s.path(&[[-0.5, -0.1], [-0.7, -0.36], [-0.84, -0.3]]); s.path(&[[-0.52, -0.02], [-0.78, -0.12]]); s.shade(&[[0.12, 0.02], [0.72, 0.02], [0.5, 0.22], [0.12, 0.18]], 0.07); }
        BodyPlan::Blob => { s.lp(&[[-0.6, 0.4], [-0.5, -0.2], [-0.1, -0.5], [0.4, -0.3], [0.62, 0.2], [0.5, 0.44], [0.0, 0.5]]); s.dot(-0.2, -0.1, 0.045); s.dot(0.12, -0.12, 0.045); s.path(&[[-0.16, 0.12], [-0.02, 0.2], [0.12, 0.1]]); s.shade(&[[0.0, 0.1], [0.58, 0.16], [0.48, 0.42], [0.0, 0.47]], 0.08); s.ground(-0.7, 0.7, 0.56); }
        BodyPlan::Ray => { s.lp(&[[-0.7, 0.0], [-0.1, -0.42], [0.4, 0.0], [-0.1, 0.42]]); s.path(&[[0.36, 0.0], [0.6, 0.06], [0.86, -0.06]]); s.dot(-0.34, -0.1, 0.03); s.dot(-0.34, 0.1, 0.03); s.shade(&[[-0.6, 0.04], [0.36, 0.04], [-0.1, 0.4]], 0.075); }
        BodyPlan::Crab => { s.lp(&[[-0.4, -0.1], [0.0, -0.26], [0.4, -0.1], [0.44, 0.14], [0.0, 0.26], [-0.44, 0.14]]); for sgn in [-1.0f32, 1.0] { s.path(&[[0.36 * sgn, -0.12], [0.6 * sgn, -0.4], [0.5 * sgn, -0.6]]); s.lp(&[[0.44 * sgn, -0.62], [0.62 * sgn, -0.74], [0.7 * sgn, -0.58], [0.56 * sgn, -0.5]]); for i in 0..3 { let y = 0.1 + i as f32 * 0.1; s.path(&[[0.4 * sgn, y], [0.66 * sgn, y + 0.14], [0.72 * sgn, y + 0.36]]); } } s.dot(-0.12, -0.3, 0.03); s.dot(0.12, -0.3, 0.03); s.shade(&[[-0.4, 0.04], [0.42, 0.04], [0.0, 0.24]], 0.07); }
        BodyPlan::Wisp => { s.path(&[[0.0, 0.6], [-0.3, 0.3], [0.2, 0.0], [-0.14, -0.3], [0.06, -0.66]]); s.path(&[[0.16, 0.56], [0.36, 0.2], [0.02, -0.04], [0.3, -0.34], [0.14, -0.6]]); s.ring(0.04, -0.06, 0.1); for (x, y) in [(-0.5, -0.4), (0.56, -0.1), (-0.44, 0.24)] { s.dot(x, y, 0.03); } }
        _ => {}
    }
}
fn cube(s: &mut Sk, h: f32) {
    let (t, b) = (-0.05 - h, -0.05 + h * 0.0);
    s.poly(&[[0.0, t - 0.35], [0.7, t], [0.0, t + 0.35], [-0.7, t]], true); s.poly(&[[-0.7, t], [-0.7, b + 0.4], [0.0, b + 0.78], [0.7, b + 0.4], [0.7, t]], false); s.poly(&[[0.0, t + 0.35], [0.0, b + 0.78]], false);
    s.shade(&[[0.03, t + 0.37], [0.67, t + 0.04], [0.67, b + 0.38], [0.03, b + 0.74]], 0.09);
}
fn block(s: &mut Sk, shape: Shape) {
    match shape {
        Shape::Slab | Shape::Carpet => cube(s, 0.1), Shape::Stairs => { cube(s, 0.25); s.poly(&[[-0.35, -0.48], [0.35, -0.12], [0.35, 0.06]], false); }
        Shape::Cross | Shape::Tuft | Shape::Crop => { for (i, (x, lean)) in [(-0.3, -0.3), (-0.12, -0.12), (0.0, 0.04), (0.14, 0.2), (0.3, 0.36), (-0.2, -0.44), (0.22, 0.46)].iter().enumerate() { let top = -0.5 + (i % 3) as f32 * 0.14; s.path(&[[*x * 0.5, 0.7], [*x * 0.7 + lean * 0.2, 0.1], [*x + *lean, top]]); if shape == Shape::Crop && i < 5 { s.lp(&[[*x + *lean - 0.05, top], [*x + *lean, top - 0.16], [*x + *lean + 0.05, top]]); } } s.ground(-0.5, 0.5, 0.74); }
        Shape::Mushroom => { s.lp(&[[-0.6, 0.0], [-0.4, -0.44], [0.0, -0.6], [0.4, -0.44], [0.6, 0.0], [0.0, 0.08]]); s.path(&[[-0.14, 0.06], [-0.1, 0.4], [-0.18, 0.72]]); s.path(&[[0.14, 0.06], [0.1, 0.4], [0.2, 0.72]]); s.dot(-0.2, -0.3, 0.05); s.dot(0.16, -0.36, 0.04); s.shade(&[[0.02, -0.5], [0.56, -0.02], [0.02, 0.04]], 0.08); s.ground(-0.4, 0.4, 0.76); }
        Shape::Torch => { s.path(&[[-0.04, 0.8], [-0.02, 0.2], [-0.05, -0.12]]); s.path(&[[0.08, 0.8], [0.07, 0.2], [0.09, -0.12]]); s.lp(&[[0.02, -0.72], [0.22, -0.4], [0.16, -0.16], [-0.12, -0.16], [-0.18, -0.4]]); s.path(&[[0.02, -0.46], [0.08, -0.3], [0.0, -0.22]]); }
        Shape::Crystal => { s.poly(&[[-0.1, 0.7], [-0.2, -0.3], [0.0, -0.76], [0.2, -0.3], [0.12, 0.7]], true); s.poly(&[[-0.2, 0.7], [-0.56, 0.0], [-0.44, -0.3], [-0.24, -0.02]], false); s.poly(&[[0.2, 0.7], [0.5, 0.1], [0.42, -0.2], [0.24, 0.1]], false); s.poly(&[[0.0, -0.76], [0.0, 0.7]], false); s.shade(&[[0.02, -0.7], [0.18, -0.3], [0.1, 0.68], [0.02, 0.68]], 0.07); s.ground(-0.6, 0.6, 0.74); }
        Shape::Liquid => water(s),
        Shape::Door => { s.poly(&[[-0.36, 0.78], [-0.36, -0.4], [0.36, -0.4], [0.36, 0.78]], false); s.path(&[[-0.36, -0.4], [0.0, -0.8], [0.36, -0.4]]); s.dot(0.2, 0.2, 0.045); s.poly(&[[0.0, -0.7], [0.0, 0.78]], false); s.ground(-0.6, 0.6, 0.8); }
        Shape::Ladder => { s.poly(&[[-0.26, 0.8], [-0.2, -0.8]], false); s.poly(&[[0.26, 0.8], [0.2, -0.8]], false); for i in 0..5 { let y = 0.6 - i as f32 * 0.3; s.poly(&[[-0.25, y], [0.25, y - 0.02]], false); } }
        Shape::Fence | Shape::Post => { for x in [-0.5, 0.0, 0.5] { if shape == Shape::Fence || x == 0.0 { s.poly(&[[x - 0.07, 0.76], [x - 0.07, -0.5], [x, -0.64], [x + 0.07, -0.5], [x + 0.07, 0.76]], false); } } if shape == Shape::Fence { s.poly(&[[-0.7, -0.2], [0.7, -0.22]], false); s.poly(&[[-0.7, 0.3], [0.7, 0.28]], false); } s.ground(-0.7, 0.7, 0.8); }
        Shape::Pane => { s.poly(&[[-0.5, -0.6], [0.5, -0.6], [0.5, 0.6], [-0.5, 0.6]], true); s.poly(&[[-0.3, 0.1], [0.0, -0.3]], false); s.poly(&[[-0.1, 0.3], [0.3, -0.24]], false); }
        Shape::Hanging => { for (i, x) in [-0.4, -0.14, 0.12, 0.38].iter().enumerate() { let l = 0.3 + (i % 2) as f32 * 0.4; s.path(&[[*x, -0.7], [*x + 0.06, -0.3], [*x - 0.04, -0.7 + l + 0.5]]); } s.poly(&[[-0.6, -0.72], [0.6, -0.7]], false); }
        Shape::Lump => stone(s),
        _ => cube(s, 0.35),
    }
}
fn tree(s: &mut Sk, shape: TreeShape) {
    s.path(&[[-0.1, 0.84], [-0.07, 0.4], [-0.04, 0.02]]); s.path(&[[0.1, 0.84], [0.08, 0.4], [0.05, 0.02]]);
    match shape {
        TreeShape::Cone | TreeShape::Tall | TreeShape::Columnar | TreeShape::Spiral => { for i in 0..3 { let y = 0.1 - i as f32 * 0.3; let w = 0.5 - i as f32 * 0.12; s.poly(&[[-w, y], [0.0, y - 0.44], [w, y]], false); s.path(&[[-w, y], [0.0, y + 0.06], [w, y]]); } s.shade(&[[0.02, -0.9], [0.44, 0.08], [0.02, 0.12]], 0.09); }
        TreeShape::Dead => { s.path(&[[-0.04, 0.02], [-0.2, -0.3], [-0.5, -0.5]]); s.path(&[[0.05, 0.02], [0.2, -0.36], [0.5, -0.56]]); s.path(&[[0.0, -0.02], [0.02, -0.4], [-0.08, -0.8]]); s.path(&[[-0.22, -0.32], [-0.3, -0.66]]); s.path(&[[0.24, -0.4], [0.4, -0.8]]); }
        TreeShape::Weeping => { s.path(&[[-0.6, -0.1], [-0.3, -0.7], [0.3, -0.7], [0.6, -0.1]]); for i in 0..6 { let x = -0.55 + i as f32 * 0.22; s.path(&[[x, -0.3 - (0.3 - (x * 0.5).abs())], [x - 0.03, 0.0], [x + 0.02, 0.4]]); } }
        TreeShape::Umbrella | TreeShape::Palm => { s.lp(&[[-0.8, -0.3], [-0.4, -0.62], [0.2, -0.66], [0.8, -0.34], [0.3, -0.24], [-0.3, -0.22]]); s.shade(&[[0.0, -0.6], [0.74, -0.34], [0.3, -0.26], [0.0, -0.26]], 0.08); }
        _ => { s.lp(&[[-0.56, -0.1], [-0.62, -0.5], [-0.2, -0.82], [0.3, -0.8], [0.64, -0.46], [0.56, -0.1], [0.0, 0.06]]); s.path(&[[-0.3, -0.34], [-0.1, -0.5], [0.08, -0.36]]); s.path(&[[0.06, -0.12], [0.26, -0.3], [0.42, -0.16]]); s.shade(&[[0.06, -0.74], [0.6, -0.44], [0.52, -0.12], [0.06, 0.02]], 0.09); }
    }
    s.ground(-0.5, 0.56, 0.88);
}
fn moon(s: &mut Sk) { s.path(&[[0.2, -0.66], [-0.3, -0.56], [-0.6, -0.1], [-0.44, 0.44], [0.06, 0.66], [0.5, 0.46]]); s.path(&[[0.2, -0.66], [-0.06, -0.3], [-0.04, 0.16], [0.2, 0.42], [0.5, 0.46]]); s.shade(&[[0.1, -0.6], [-0.3, -0.5], [-0.54, -0.1], [-0.4, 0.4], [0.06, 0.6], [0.4, 0.46], [0.12, 0.38], [-0.12, 0.14], [-0.14, -0.3]], 0.1); for (x, y) in [(0.52, -0.3), (0.34, 0.02), (0.7, 0.1)] { s.poly(&[[x - 0.06, y], [x + 0.06, y]], false); s.poly(&[[x, y - 0.06], [x, y + 0.06]], false); } }
fn sun(s: &mut Sk) { s.ring(0.0, 0.0, 0.34); for i in 0..8 { let a = i as f32 * 0.785 + 0.2; s.poly(&[[a.cos() * 0.5, a.sin() * 0.5], [a.cos() * 0.78, a.sin() * 0.78]], false); } }
fn water(s: &mut Sk) { for i in 0..3 { let y = -0.3 + i as f32 * 0.3; let o = (i % 2) as f32 * 0.14; s.path(&[[-0.7 + o, y], [-0.46 + o, y - 0.14], [-0.22 + o, y], [0.02 + o, y + 0.12], [0.26 + o, y], [0.5 + o, y - 0.14], [0.7, y]]); } }
pub(crate) fn stone(s: &mut Sk) { s.poly(&[[-0.6, 0.5], [-0.66, 0.0], [-0.3, -0.5], [0.2, -0.56], [0.62, -0.14], [0.56, 0.5]], true); s.poly(&[[-0.3, -0.5], [-0.06, -0.08], [0.2, -0.56]], false); s.poly(&[[-0.06, -0.08], [0.02, 0.5]], false); s.shade(&[[0.0, -0.06], [0.24, -0.5], [0.58, -0.14], [0.52, 0.46], [0.06, 0.46]], 0.09); s.ground(-0.74, 0.74, 0.56); }
pub(crate) fn bread(s: &mut Sk) { s.lp(&[[-0.7, 0.2], [-0.6, -0.24], [-0.1, -0.44], [0.5, -0.36], [0.72, 0.0], [0.6, 0.34], [0.0, 0.42]]); for x in [-0.3, 0.0, 0.3] { s.path(&[[x - 0.1, -0.26], [x, -0.1], [x + 0.12, -0.2]]); } s.shade(&[[-0.6, 0.12], [0.68, 0.08], [0.56, 0.32], [0.0, 0.39], [-0.6, 0.22]], 0.07); }
pub(crate) fn bell(sk: &mut Sk) { sk.lp(&[[-0.5, 0.4], [-0.3, -0.3], [0.0, -0.6], [0.3, -0.3], [0.5, 0.4], [0.0, 0.5]]); sk.dot(0.0, 0.62, 0.08); sk.path(&[[-0.1, -0.6], [0.0, -0.8], [0.1, -0.6]]); sk.shade(&[[0.03, -0.54], [0.28, -0.28], [0.46, 0.38], [0.03, 0.46]], 0.08); }
fn mystery(sk: &mut Sk, what: &Sketch) {
    match what {
        Sketch::Chair => { sk.poly(&[[-0.4, -0.7], [-0.4, 0.7]], false); sk.poly(&[[-0.4, 0.06], [0.44, 0.06], [0.44, 0.7]], false); sk.poly(&[[-0.4, -0.7], [-0.16, -0.74], [-0.16, 0.06]], false); sk.poly(&[[-0.4, -0.4], [-0.16, -0.42]], false); sk.poly(&[[-0.4, 0.16], [0.44, 0.16]], false); sk.poly(&[[-0.3, 0.46], [0.44, 0.46]], false); sk.ground(-0.6, 0.66, 0.74); }
        Sketch::Door => { sk.poly(&[[-0.4, 0.72], [-0.4, -0.5], [0.0, -0.76], [0.4, -0.5], [0.4, 0.72]], false); sk.poly(&[[-0.28, 0.72], [-0.28, -0.42], [0.0, -0.6], [0.28, -0.42], [0.28, 0.72]], false); sk.dot(0.16, 0.12, 0.07); sk.shade(&[[0.02, -0.56], [0.26, -0.4], [0.26, 0.7], [0.02, 0.7]], 0.09); sk.ground(-0.66, 0.66, 0.74); }
        Sketch::Page => { sk.poly(&[[-0.46, -0.7], [0.3, -0.72], [0.5, -0.5], [0.44, 0.1], [0.5, 0.4], [0.36, 0.7], [-0.5, 0.66]], true); sk.poly(&[[0.3, -0.72], [0.3, -0.5], [0.5, -0.5]], false); for y in [-0.4f32, -0.2, 0.0, 0.2] { sk.path(&[[-0.3, y], [0.0, y - 0.03], [0.28, y + 0.01]]); } sk.poly(&[[-0.34, 0.44], [0.3, 0.36]], false); }
        Sketch::Notes => { for y in [-0.3f32, -0.1, 0.1, 0.3] { sk.path(&[[-0.76, y], [0.0, y + 0.03], [0.76, y]]); } for (x, y) in [(-0.46f32, 0.2f32), (-0.1, 0.0), (0.24, -0.2), (0.54, 0.1)] { sk.dot(x, y, 0.13); sk.poly(&[[x + 0.07, y], [x + 0.07, y - 0.46]], false); } }
        Sketch::Hand => { sk.path(&[[-0.3, 0.74], [-0.44, 0.2], [-0.4, -0.2]]); sk.path(&[[0.34, 0.74], [0.44, 0.2], [0.4, -0.1]]); for (x, top) in [(-0.3f32, -0.5f32), (-0.1, -0.72), (0.1, -0.76), (0.3, -0.58)] { sk.path(&[[x - 0.1, -0.1], [x - 0.08, top], [x + 0.08, top], [x + 0.1, -0.1]]); } sk.path(&[[0.4, -0.1], [0.66, -0.3], [0.74, -0.14], [0.44, 0.2]]); }
        Sketch::Grave => { sk.path(&[[-0.36, 0.6], [-0.38, -0.3], [0.0, -0.7], [0.38, -0.3], [0.36, 0.6]]); sk.poly(&[[-0.14, -0.2], [0.14, -0.2]], false); sk.poly(&[[-0.2, 0.0], [0.2, 0.0]], false); sk.path(&[[-0.76, 0.62], [-0.3, 0.5], [0.3, 0.52], [0.76, 0.62]]); sk.shade(&[[0.04, -0.62], [0.34, -0.28], [0.32, 0.5], [0.04, 0.5]], 0.09); }
        _ => { sk.path(&[[-0.1, 0.5], [-0.06, 0.0], [0.0, -0.4]]); sk.lp(&[[0.0, -0.4], [-0.4, -0.5], [-0.3, -0.8], [0.2, -0.84], [0.44, -0.56]]); sk.ground(-0.5, 0.4, 0.52); sk.dot(0.0, -0.96, 0.05); }
    }
}
fn odd(s: &mut Sk, n: u8) {
    match n {
        // a fingerpost with an empty socket
        0 => { s.poly(&[[-0.06, 0.76], [-0.06, -0.8], [0.08, -0.8], [0.08, 0.76]], false); s.poly(&[[0.08, -0.66], [0.56, -0.66], [0.72, -0.54], [0.56, -0.42], [0.08, -0.42]], false); s.poly(&[[-0.06, -0.34], [-0.52, -0.34], [-0.68, -0.22], [-0.52, -0.1], [-0.06, -0.1]], false); s.poly(&[[-0.03, 0.08], [0.05, 0.08], [0.05, 0.2], [-0.03, 0.2]], true); s.ground(-0.5, 0.5, 0.78); }
        // standing stones in a ring, one of them bare
        1 => { for i in 0..7 { let a = i as f32 * 0.898 + 0.3; let (x, y) = (a.cos() * 0.62, a.sin() * 0.4 + 0.1); let h = 0.3 + 0.05 * (i % 3) as f32; s.path(&[[x - 0.09, y], [x - 0.08, y - h], [x + 0.06, y - h - 0.03], [x + 0.09, y]]); if i != 3 { s.dot(x, y - h * 0.55, 0.035); } } }
        2 => { s.poly(&[[-0.76, -0.34], [0.76, -0.4], [0.76, 0.34], [-0.76, 0.4]], true); for i in 0..9 { s.dot(-0.44 + (i % 3) as f32 * 0.44, -0.2 + (i / 3) as f32 * 0.2, 0.05); } }
        3 => { for (k, x) in [-0.62f32, 0.12].iter().enumerate() { let n = if k == 0 { 4 } else { 2 }; for i in 0..n { let x = x + i as f32 * 0.15; s.path(&[[x, -0.42], [x + 0.02, 0.0], [x - 0.01, 0.42]]); } if k == 0 { s.path(&[[-0.74, 0.26], [-0.4, 0.0], [-0.02, -0.26]]); } } }
        // somebody whose face nobody agrees on
        4 => { s.lp(&[[-0.34, -0.3], [-0.24, -0.66], [0.04, -0.76], [0.3, -0.6], [0.36, -0.26], [0.22, 0.12], [0.0, 0.24], [-0.24, 0.1]]); s.path(&[[-0.76, 0.76], [-0.6, 0.42], [-0.16, 0.3], [0.2, 0.3], [0.62, 0.42], [0.78, 0.76]]); s.shade(&[[-0.26, -0.5], [0.24, -0.54], [0.28, -0.2], [0.14, 0.08], [-0.18, 0.06], [-0.28, -0.24]], 0.1); }
        5 => { for r in [0.12f32, 0.28, 0.44, 0.58] { s.ring(0.02 * r, 0.0, r); } s.ring(0.0, 0.0, 0.74); s.path(&[[0.0, 0.0], [0.34, -0.2], [0.72, -0.3]]); }
        6 => { s.path(&[[-0.72, -0.1], [-0.4, -0.5], [0.0, -0.62], [0.4, -0.5], [0.72, -0.1]]); s.path(&[[-0.66, 0.16], [-0.36, 0.5], [0.0, 0.6], [0.36, 0.5], [0.66, 0.16]]); for i in 0..5 { let x = -0.46 + i as f32 * 0.23; let d = x * x * 0.7; s.poly(&[[x - 0.07, -0.54 + d], [x, -0.28 + d], [x + 0.07, -0.54 + d]], false); s.poly(&[[x - 0.07, 0.5 - d], [x, 0.26 - d], [x + 0.07, 0.5 - d]], false); } }
        7 => { s.poly(&[[-0.76, 0.62], [-0.76, 0.34], [-0.4, 0.34], [-0.4, 0.06], [-0.04, 0.06], [-0.04, -0.22], [0.32, -0.22], [0.32, -0.5], [0.7, -0.5]], false); s.poly(&[[0.7, -0.5], [0.7, 0.62], [-0.76, 0.62]], false); s.shade(&[[-0.36, 0.38], [0.0, 0.1], [0.36, -0.18], [0.66, -0.46], [0.66, 0.58], [-0.36, 0.58]], 0.1); }
        8 => { s.lp(&[[-0.6, -0.4], [-0.16, -0.44], [-0.06, -0.04], [0.34, 0.06], [0.68, 0.22], [0.7, 0.42], [-0.62, 0.42]]); s.path(&[[-0.64, 0.42], [-0.62, 0.52], [0.7, 0.52], [0.72, 0.4]]); for i in 0..3 { let x = -0.04 + i as f32 * 0.13; s.poly(&[[x, -0.06 + i as f32 * 0.04], [x + 0.1, 0.1 + i as f32 * 0.03]], false); } }
        9 => { for (x, y) in [(-0.36f32, 0.3f32), (0.34, -0.26)] { s.lp(&[[x - 0.16, y + 0.12], [x, y - 0.04], [x + 0.16, y + 0.12], [x, y + 0.24]]); for (a, b) in [(-0.2f32, -0.06f32), (-0.07, -0.2), (0.08, -0.2), (0.21, -0.06)] { s.dot(x + a, y + b, 0.09); } } }
        10 => { s.poly(&[[-0.74, -0.16], [0.74, -0.16], [0.74, -0.04], [-0.74, -0.04]], true); s.poly(&[[-0.62, -0.04], [-0.62, 0.66]], false); s.poly(&[[0.62, -0.04], [0.62, 0.66]], false); s.poly(&[[0.14, -0.04], [0.14, 0.24], [0.62, 0.24]], false); s.dot(0.38, 0.1, 0.05); s.poly(&[[-0.44, -0.18], [-0.34, -0.36], [0.06, -0.36], [0.0, -0.18]], false); s.ground(-0.76, 0.76, 0.7); }
        // lines of writing, one of them struck through hard
        11 => { for y in [-0.46f32, -0.2, 0.32, 0.56] { s.path(&[[-0.66, y], [0.0, y - 0.03], [0.6, y + 0.02]]); } for o in [-0.05f32, 0.0, 0.05] { s.path(&[[-0.74, 0.06 + o], [-0.1, 0.02 - o], [0.74, 0.07 + o]]); } }
        12 => { s.lp(&[[-0.62, 0.0], [-0.24, -0.26], [0.0, -0.16], [0.24, -0.26], [0.62, 0.0], [0.26, 0.3], [-0.26, 0.3]]); s.path(&[[-0.6, 0.0], [-0.2, 0.05], [0.2, 0.05], [0.6, 0.0]]); }
        13 => { s.poly(&[[0.16, -0.8], [-0.34, 0.08], [-0.02, 0.08], [-0.2, 0.8], [0.4, -0.16], [0.06, -0.16], [0.34, -0.8]], true); }
        // a plinth with nothing on it but the marks of two feet
        14 => { s.poly(&[[-0.5, -0.1], [0.5, -0.1], [0.5, 0.06], [-0.5, 0.06]], true); s.poly(&[[-0.4, 0.06], [-0.4, 0.56], [0.4, 0.56], [0.4, 0.06]], false); s.poly(&[[-0.58, 0.72], [-0.58, 0.56], [0.58, 0.56], [0.58, 0.72]], true); s.dot(-0.13, -0.16, 0.1); s.dot(0.13, -0.16, 0.1); s.shade(&[[0.04, 0.1], [0.36, 0.1], [0.36, 0.54], [0.04, 0.54]], 0.09); }
        // a law, sealed
        _ => { s.poly(&[[-0.46, -0.72], [0.46, -0.72], [0.46, 0.5], [-0.46, 0.5]], true); for y in [-0.48f32, -0.28, -0.08] { s.path(&[[-0.3, y], [0.3, y]]); } s.ring(0.14, 0.42, 0.18); s.poly(&[[0.04, 0.58], [0.0, 0.8], [0.12, 0.7]], false); s.poly(&[[0.2, 0.58], [0.28, 0.8], [0.14, 0.7]], false); }
    }
}
pub(crate) fn book(s: &mut Sk) { s.path(&[[0.0, -0.3], [-0.3, -0.46], [-0.72, -0.36]]); s.path(&[[0.0, -0.3], [0.3, -0.46], [0.72, -0.36]]); s.poly(&[[-0.72, -0.36], [-0.72, 0.4]], false); s.poly(&[[0.72, -0.36], [0.72, 0.4]], false); s.path(&[[-0.72, 0.4], [-0.3, 0.3], [0.0, 0.46]]); s.path(&[[0.72, 0.4], [0.3, 0.3], [0.0, 0.46]]); s.poly(&[[0.0, -0.3], [0.0, 0.46]], false); for i in 0..3 { let y = -0.16 + i as f32 * 0.16; s.path(&[[0.14, y - 0.06], [0.36, y - 0.12], [0.58, y - 0.06]]); } }
fn spell(s: &mut Sk) { s.ring(0.0, 0.0, 0.62); s.poly(&[[-0.14, -0.4], [-0.14, 0.4]], false); s.poly(&[[-0.14, -0.3], [0.26, -0.06], [-0.14, 0.18]], false); for a in [0.6f32, 2.4, 4.3] { s.dot(a.cos() * 0.84, a.sin() * 0.84, 0.035); } }

impl Ui {
    /// Draw `what` inside `r` with `pen`. `pen.progress` under 1 shows the drawing part-way, stroke after stroke.
    pub fn sketch(&mut self, r: Rect, what: &Sketch, pen: &Pen) {
        if !r.overlaps(self.clip_r) && self.m == IDENTITY { return; }
        let side = r.w.min(r.h); let c = r.center(); let pen = Pen { wobble: pen.wobble.min(side * 0.012), ..*pen };
        let mut sk = Sk { ui: self, c, k: side * 0.5, pen, n: 0, total: 0, dry: true };
        for pass in 0..2 {
            sk.n = 0; sk.dry = pass == 0;
            match what {
                Sketch::Body(b) => creature(&mut sk, b), Sketch::Block(sh) => block(&mut sk, *sh), Sketch::Tree(t) => tree(&mut sk, *t), Sketch::Made(i) => crate::sketch_items::draw(&mut sk, *i), Sketch::Item(role, tool) => crate::sketch_items::draw(&mut sk, crate::sketch_items::ink_of(&ItemDef { role: *role, tool: *tool, ..Default::default() })), Sketch::Chair | Sketch::Door | Sketch::Page | Sketch::Notes | Sketch::Hand | Sketch::Grave | Sketch::Shadow => mystery(&mut sk, what), Sketch::Odd(n) => odd(&mut sk, *n),
                Sketch::Moon => moon(&mut sk), Sketch::Sun => sun(&mut sk), Sketch::Water => water(&mut sk), Sketch::Stone => stone(&mut sk), Sketch::Bread => bread(&mut sk), Sketch::Book => book(&mut sk), Sketch::Spell => spell(&mut sk), Sketch::Person => biped(&mut sk, false),
                Sketch::Star => sk.poly(&[[0.0, -0.74], [0.18, -0.22], [0.72, -0.22], [0.28, 0.1], [0.44, 0.62], [0.0, 0.3], [-0.44, 0.62], [-0.28, 0.1], [-0.72, -0.22], [-0.18, -0.22]], true),
                Sketch::Flame => { sk.lp(&[[0.04, -0.8], [0.4, -0.2], [0.44, 0.3], [0.0, 0.66], [-0.44, 0.3], [-0.3, -0.1], [-0.1, 0.0]]); sk.path(&[[0.02, -0.2], [0.2, 0.16], [0.0, 0.44], [-0.16, 0.2]]); sk.ground(-0.4, 0.4, 0.74); }
                Sketch::Eye => { sk.path(&[[-0.74, 0.0], [-0.3, -0.36], [0.3, -0.36], [0.74, 0.0]]); sk.path(&[[-0.74, 0.0], [-0.3, 0.34], [0.3, 0.34], [0.74, 0.0]]); sk.ring(0.0, 0.0, 0.24); sk.dot(0.0, 0.0, 0.1); for x in [-0.4f32, 0.0, 0.4] { sk.poly(&[[x, -0.42], [x * 1.2, -0.6]], false); } }
                Sketch::House => { sk.poly(&[[-0.5, 0.7], [-0.5, -0.06], [0.5, -0.06], [0.5, 0.7]], false); sk.poly(&[[-0.66, 0.0], [0.0, -0.6], [0.66, 0.0]], false); sk.poly(&[[-0.1, 0.7], [-0.1, 0.26], [0.14, 0.26], [0.14, 0.7]], false); sk.path(&[[0.34, -0.36], [0.4, -0.6], [0.3, -0.74], [0.42, -0.9]]); sk.shade(&[[0.03, -0.54], [0.6, 0.0], [0.48, 0.0], [0.48, 0.68], [0.18, 0.68], [0.18, 0.0], [0.03, 0.0]], 0.09); sk.ground(-0.74, 0.74, 0.74); }
                Sketch::Bell => bell(&mut sk),
                Sketch::Unknown => { sk.path(&[[-0.24, -0.34], [-0.1, -0.66], [0.3, -0.6], [0.3, -0.2], [0.02, 0.02], [0.0, 0.26]]); sk.dot(0.0, 0.56, 0.07); }
            }
            if pass == 0 { sk.total = sk.n; }
        }
    }
}
