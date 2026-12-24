//! Speech in the world: a scrap of cut paper held up beside the speaker (docs/ART_UI.md "Speech").
//! One function lays a scrap out as `Draw` items; ws-render's entities call it for every bubble in the world and
//! the interface calls it for the Talk screen, so both look the same. The shape and the ink carry the feeling.
use crate::draw::*;
use crate::scribe::{Scribe, Typeface};
use crate::valley::{path_curves, rot_about, Pen, CREAM, GOLD, INK, NIGHT_BLUE};
use ws_types::Mood;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScrapKind { #[default] Said, /** gossip not meant for you: smaller, perforated edge */ Overheard, /** crayon */ Child, /** letters out of order that settle */ Spell }
#[derive(Clone, Copy, Debug)]
pub struct Scrap<'a> {
    pub text: &'a str, pub mood: Mood,
    /// 0..1 of the words written so far (keep in time with the babble voice).
    pub progress: f32,
    /// Metres from the listener: legible within 6 m, only scribble beyond 14 m.
    pub distance: f32,
    pub seed: u32, pub kind: ScrapKind,
    /// Seconds since it appeared (anger shakes once, spells settle, joy bounces).
    pub age: f32,
    /// 0..1, for fading in and out.
    pub alpha: f32,
}
fn h01(i: u32, k: u32, seed: u32) -> f32 { crate::soft::hash2(i as i32, k as i32, seed) }

impl Scribe {
    /// Lay out one scrap beside `mouth` (canvas pt), keeping inside `canvas`. Appends to `out`; returns the paper's rect.
    /// Call `begin` once a frame before the first scrap. Uses this scribe's atlas.
    pub fn speech_scrap(&mut self, s: &Scrap, mouth: [f32; 2], canvas: [f32; 2], out: &mut Vec<Draw>) -> Rect { let mut budget = 0; self.scrap_into(s, mouth, canvas, &mut budget, &mut |d| out.push(d)) }
    pub(crate) fn scrap_into(&mut self, s: &Scrap, mouth: [f32; 2], canvas: [f32; 2], budget: &mut usize, sink: &mut dyn FnMut(Draw)) -> Rect {
        let clip = Rect::new(0.0, 0.0, canvas[0], canvas[1]); let alpha = s.alpha.clamp(0.0, 1.0); if alpha <= 0.01 || s.text.is_empty() { return Rect::ZERO; }
        let far = ((s.distance - 6.0) / 8.0).clamp(0.0, 1.0); let k = (1.12 - s.distance / 45.0).clamp(0.62, 1.0);
        let (face, mut size) = match s.kind { ScrapKind::Child => (Typeface::Hand, 20.0), ScrapKind::Overheard => (Typeface::Hand, 14.5), _ => (Typeface::Hand, 17.5) };
        if s.mood == Mood::Fear { size *= 0.84; }
        if s.mood == Mood::Anger { size *= 1.08; } size *= k;
        let lh = size * 1.32; let max_w = (if s.kind == ScrapKind::Overheard { 170.0 } else { 230.0 }) * k;
        // Break into at most five lines.
        let mut lines = [(0usize, 0usize); 5]; let mut n = 0; let b = s.text.as_bytes(); let space = self.measure(" ", face, size); let (mut start, mut end, mut pen, mut i, mut widest) = (0, 0, 0.0f32, 0, 0.0f32);
        while i <= b.len() && n < 5 { let mut j = i; while j < b.len() && b[j] != b' ' && b[j] != b'\n' { j += 1; }
            if j > i { let ww = self.measure(&s.text[i..j], face, size).min(max_w); if pen > 0.0 && pen + ww > max_w { lines[n] = (start, end); n += 1; widest = widest.max(pen - space); start = i; pen = 0.0; if n >= 5 { break; } } pen += ww + space; end = j; }
            if j >= b.len() { break; } i = j + 1; }
        if n < 5 && end > start { lines[n] = (start, end); n += 1; widest = widest.max(pen - space); }
        let (pad_x, pad_y) = (13.0 * k, 8.0 * k); let (w, h) = (widest + pad_x * 2.0, n as f32 * lh + pad_y * 2.0);
        let side = if h01(s.seed, 1, 3) > 0.5 { 1.0 } else { -1.0 }; let cx = (mouth[0] + side * w * 0.32).clamp(w * 0.5 + 6.0, (canvas[0] - w * 0.5 - 6.0).max(w * 0.5 + 6.0)); let top = (mouth[1] - 20.0 * k - h).clamp(6.0, (canvas[1] - h - 6.0).max(6.0));
        let r = Rect::new((cx - w * 0.5).round(), top.round(), w, h); let c = r.center();
        // The whole scrap tilts a little; anger shakes it once.
        let mut rot = (h01(s.seed, 2, 3) - 0.5) * 0.07; if s.mood == Mood::Anger && s.age < 0.5 { rot += (s.age * 42.0).sin() * 0.07 * (1.0 - s.age / 0.5); }
        if s.mood == Mood::Curiosity { rot -= 0.03; }
        sink(Draw::Transform { m: rot_about(rot, c) });
        let awe = s.mood == Mood::Awe; let a8 = |v: f32| (v * alpha).clamp(0.0, 255.0) as u8;
        let (edge, sides) = match (s.kind, s.mood) { (ScrapKind::Overheard, _) => (Edge::Dotted, SIDES_ALL), (_, Mood::Anger) => (Edge::Jagged, SIDES_ALL), (_, Mood::Fear) => (Edge::Torn, SIDES_ALL), _ => (Edge::Torn, SIDE_LEFT | SIDE_RIGHT) };
        let tint = if awe { let b = NIGHT_BLUE; [(b >> 16) as u8, (b >> 8) as u8, b as u8, a8(255.0)] } else if s.mood == Mood::Sorrow { [226, 232, 238, a8(255.0)] } else if s.kind == ScrapKind::Overheard { [244, 240, 232, a8(235.0)] } else { [255, 255, 255, a8(255.0)] };
        // The sliver toward the mouth, under the paper.
        let (tx, ty) = (c[0] - side * w * 0.2, r.bottom() - 3.0); let dist = (mouth[1] - ty).hypot(mouth[0] - tx).max(0.01); let d = [(mouth[0] - tx) / dist, (mouth[1] - ty) / dist]; let tl = (dist - 5.0).clamp(8.0, 30.0 * k);
        sink(Draw::Sheet { r: Rect::new(tx + d[0] * tl * 0.5 - 4.0 * k, ty + d[1] * tl * 0.5 - tl * 0.5, 8.0 * k, tl), rot: (-d[0]).atan2(d[1]), radius: 3.0, stuff: Stuff::Paper, edge: Edge::Notched, sides: SIDES_ALL, seed: s.seed ^ 9, tint, lift: 1.5, thick: 0.0, curl: 0.0, clip });
        sink(Draw::Sheet { r, rot: 0.0, radius: 1.5, stuff: Stuff::Paper, edge, sides, seed: s.seed, tint, lift: 3.0 * k, thick: 0.0, curl: 0.5, clip });
        if s.mood == Mood::Sorrow { for i in 0..3u32 { let x = r.x + r.w * (0.2 + 0.3 * i as f32 + 0.1 * h01(i, 4, s.seed)); sink(Draw::Blot { r: Rect::new(x - 16.0 * k, r.bottom() - 14.0 * k, 32.0 * k, 20.0 * k), rot: 0.0, color: [84, 110, 152, a8(40.0)], soft: 0.75, seed: s.seed + i, add: false, clip }); } }
        // Words.
        let ink: [u8; 4] = if awe { [(GOLD >> 16) as u8, (GOLD >> 8) as u8, GOLD as u8, a8(255.0)] } else if s.kind == ScrapKind::Child { [0x3A, 0x5C, 0x9A, a8(235.0)] } else if s.mood == Mood::Sorrow { [0x33, 0x3D, 0x52, a8(235.0)] } else if s.kind == ScrapKind::Overheard { [(INK >> 16) as u8, (INK >> 8) as u8, INK as u8, a8(190.0)] } else { [(INK >> 16) as u8, (INK >> 8) as u8, INK as u8, a8(250.0)] };
        let total: usize = lines[..n].iter().map(|l| s.text[l.0..l.1].chars().filter(|c| !c.is_whitespace()).count()).sum(); let shown = (total as f32 * s.progress.clamp(0.0, 1.0)).ceil() as usize; let settle = (s.age / 1.2).clamp(0.0, 1.0);
        let m = self.metrics(face, size); let mut gi = 0usize; let mut wi = 0u32;
        for (li, (a, b2)) in lines[..n].iter().enumerate() {
            let base = r.y + pad_y + li as f32 * lh + (lh - (m.ascent + m.descent)) * 0.5 + m.ascent; let mut x = r.x + pad_x;
            for word in s.text[*a..*b2].split(' ') {
                if word.is_empty() { continue; } let room = (r.right() - pad_x - x + 1.0).max(0.0); let ww = self.measure(word, face, size).min(room); wi += 1; if room < size * 0.5 { break; }
                let scribbled = far > 0.0 && h01(wi, 5, s.seed) < far * 1.15;
                if scribbled {
                    // Too far to read: the word is only the shape of handwriting.
                    if gi < shown { let pen = Pen { kind: if s.kind == ScrapKind::Child { InkKind::Crayon } else { InkKind::Ink }, width: 1.1 * k, color: ink, seed: s.seed + wi, wobble: 0.0, progress: 1.0 }; let steps = ((ww / (size * 0.3)) as usize).clamp(2, 14); let mut pts = [[0.0f32; 2]; 16];
                        for (j, p) in pts.iter_mut().enumerate().take(steps + 1) { let t = j as f32 / steps as f32; *p = [x + ww * t, base - m.x_height * (0.15 + 0.7 * h01(j as u32, wi, s.seed))]; }
                        path_curves(&pen, &pts[..steps + 1], false, true, clip, 1.0, budget, sink); }
                    gi += word.chars().count();
                } else {
                    self.quads.clear(); self.emit(word, face, size, x, base, room); let quads = std::mem::take(&mut self.quads);
                    for q in &quads { if gi >= shown { break; } let i = gi as u32; gi += 1; let (mut dx, mut dy, mut gr) = (0.0, (h01(i, 1, s.seed) - 0.5) * 0.07 * size, (h01(i, 2, s.seed) - 0.5) * 0.08);
                        match s.mood { Mood::Joy => dy += (i as f32 * 0.9 + s.age * 6.0).sin() * 0.11 * size, Mood::Fear => { dy += (i as f32 * 1.7).sin() * 0.06 * size; gr += (i as f32 * 2.3).sin() * 0.06; } Mood::Anger => gr += (h01(i, 6, s.seed) - 0.5) * 0.1, _ => {} }
                        if s.kind == ScrapKind::Spell { dx += (h01(i, 7, s.seed) - 0.5) * 26.0 * (1.0 - settle); dy += (h01(i, 8, s.seed) - 0.5) * 10.0 * (1.0 - settle); gr += (h01(i, 9, s.seed) - 0.5) * 1.2 * (1.0 - settle); }
                        if s.kind == ScrapKind::Child { gr += (h01(i, 10, s.seed) - 0.5) * 0.16; dy += (h01(i, 11, s.seed) - 0.5) * 0.1 * size; }
                        if s.mood == Mood::Anger { sink(Draw::Mark { r: q.r.offset(dx + 0.45, dy + 0.2), rot: gr, uv: q.uv, color: ink, clip }); }
                        sink(Draw::Mark { r: q.r.offset(dx, dy), rot: gr, uv: q.uv, color: ink, clip });
                        // Damp paper: now and then a letter runs.
                        if s.mood == Mood::Sorrow && h01(i, 12, s.seed) > 0.8 && *budget < INK_FRAME_CURVES { let o = [q.r.x + q.r.w * 0.5, q.r.bottom() - 1.0]; let l = size * (0.3 + 0.5 * h01(i, 13, s.seed)); *budget += 1; sink(Draw::Ink { a: o, c: [o[0], o[1] + l * 0.5], b: [o[0] + 0.3, o[1] + l], width: 1.0 * k, color: [ink[0], ink[1], ink[2], a8(110.0)], kind: InkKind::Wet, seed: s.seed + i, u: 0.0, ends: 2, clip }); } }
                    self.quads = quads; self.quads.clear();
                }
                x += ww + space;
            }
        }
        if s.kind == ScrapKind::Child && s.progress >= 1.0 { let pen = Pen { kind: InkKind::Crayon, width: 2.4 * k, color: [0xC9, 0x4A, 0x3A, a8(200.0)], seed: s.seed, wobble: 1.0, progress: 1.0 }; let y = r.bottom() - pad_y * 0.7; path_curves(&pen, &[[r.x + pad_x, y], [c[0] - 6.0, y + 2.0], [c[0] + 10.0, y - 1.5], [r.right() - pad_x, y + 1.0]], false, true, clip, 1.0, budget, sink); }
        let _ = CREAM;
        sink(Draw::Transform { m: IDENTITY });
        r
    }
}
