//! Words inked across the sky (`RenderEvent::Title`): a law is born, a giant arrives, an act begins.
//! Written letter by letter in the old-print serif, a brush rule drawn under them, then left to soak away.
//! Laid out with ws-ui's scribe and emitted as ordinary UI draws under the HUD.
use crate::entities::{hash, hash01};
use crate::vfx::{reduce_motion, INK, PAPER};
use ws_ui::{Draw, InkKind, Rect, Scribe, Typeface};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleStyle { Law, Boss, Act }
struct Run { text: String, sub: String, style: TitleStyle, t0: f32, seed: u32 }
#[derive(Default)]
pub struct Titles { run: Option<Run>, /** kept so a new title reuses the strings of the last */ spare: Option<(String, String)> }
impl Titles {
    pub fn clear(&mut self) { self.run = None; }
    pub fn active(&self) -> bool { self.run.is_some() }
    /// `style`: "boss", "act", anything else is a law.
    pub fn set(&mut self, text: &str, sub: &str, style: &str, now: f32) {
        let (mut a, mut b) = self.run.take().map(|r| (r.text, r.sub)).or(self.spare.take()).unwrap_or_default();
        a.clear(); a.push_str(text.trim()); b.clear(); b.push_str(sub.trim());
        if a.is_empty() { self.spare = Some((a, b)); return; }
        let style = if style.contains("boss") || style.contains("giant") || style.contains("nemesis") { TitleStyle::Boss } else if style.contains("act") || style.contains("story") { TitleStyle::Act } else { TitleStyle::Law };
        let seed = hash(a.bytes().fold(0x811C_9DC5u32, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193)));
        self.run = Some(Run { text: a, sub: b, style, t0: now, seed });
    }
    /// Seconds the current title takes to write itself.
    fn write_secs(n: usize) -> f32 { (0.5 + n as f32 * 0.045).min(1.8) }
    /// Emit this frame's draws. `canvas` in points; `day` 0 (night) .. 1: dark ink on a bright sky, pale ink on a dark one.
    pub fn draw(&mut self, now: f32, canvas: [f32; 2], day: f32, scribe: &mut Scribe, out: &mut Vec<Draw>) {
        let Some(run) = &self.run else { return };
        let age = now - run.t0;
        let n = run.text.chars().filter(|c| !c.is_whitespace()).count().max(1);
        let write = Self::write_secs(n);
        let (hold, fade) = (if run.style == TitleStyle::Boss { 2.2 } else { 3.0 }, 0.9);
        if age >= write + hold + fade || age < 0.0 { if age >= 0.0 { let r = self.run.take().unwrap(); self.spare = Some((r.text, r.sub)); } return; }
        let calm = reduce_motion();
        let out_k = ((age - write - hold) / fade).clamp(0.0, 1.0);
        let clip = Rect { x: 0.0, y: 0.0, w: canvas[0], h: canvas[1] };
        let (face, sub_face) = match run.style { TitleStyle::Boss => (Typeface::FellSc, Typeface::FellItalic), TitleStyle::Act => (Typeface::FellItalic, Typeface::Fell), TitleStyle::Law => (Typeface::Fell, Typeface::FellItalic) };
        // as large as the line allows, within reason
        let unit = scribe.measure(&run.text, face, 40.0).max(1.0) / 40.0;
        let size = (canvas[0] * 0.74 / unit).clamp(22.0, if run.style == TitleStyle::Boss { 76.0 } else { 62.0 });
        let w = unit * size;
        let x0 = (canvas[0] - w) * 0.5; let base = canvas[1] * if run.style == TitleStyle::Boss { 0.24 } else { 0.2 };
        let bright = day > 0.45;
        let (ink, ground) = if bright { (INK, PAPER) } else { (PAPER, INK) };
        let rgb = |c: u32, a: f32| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (a.clamp(0.0, 1.0) * 255.0) as u8];
        let all = 1.0 - out_k;
        // tilt of a hand that did not rule the page first
        let rot = (hash01(run.seed) - 0.5) * 0.035 - 0.012;
        let (cx, cy) = (canvas[0] * 0.5, base - size * 0.3); let (sn, cs) = rot.sin_cos();
        out.push(Draw::Transform { m: [cs, sn, -sn, cs, cx - cs * cx + sn * cy, cy - sn * cx - cs * cy] });
        // a wash of the page laid on the sky first, so the ink reads over cloud, sun or night
        let wash_in = (age / 0.35).min(1.0) * all;
        for k in 0..3u32 { let (u, v) = (hash01(run.seed ^ (k * 7 + 1)) - 0.5, hash01(run.seed ^ (k * 13 + 2)) - 0.5);
            out.push(Draw::Blot { r: Rect { x: x0 - size * 0.9 + u * size, y: base - size * 1.35 + v * size * 0.3, w: w + size * 1.8, h: size * 2.3 }, rot: u * 0.08, color: rgb(ground, 0.20 * wash_in), soft: 0.55, seed: run.seed ^ k, add: false, clip }); }
        // the words, written
        scribe.quads.clear();
        scribe.emit(&run.text, face, size, x0, base, w + 4.0);
        let count = scribe.quads.len().max(1);
        let mut pen_x = x0;
        for (i, q) in scribe.quads.iter().enumerate() {
            let at = i as f32 / count as f32 * write;
            let k = ((age - at) / 0.11).clamp(0.0, 1.0);
            if k <= 0.0 { break; }
            pen_x = q.r.x + q.r.w;
            let h = hash(run.seed ^ (i as u32 * 31 + 5));
            // each letter lands a touch heavy and settles; none sits quite square
            let grow = if calm { 1.0 } else { 1.0 + 0.16 * (1.0 - k) * (1.0 - k) };
            let r = Rect { x: q.r.x - q.r.w * (grow - 1.0) * 0.5, y: q.r.y - q.r.h * (grow - 1.0) * 0.5 + (hash01(h) - 0.5) * size * 0.02, w: q.r.w * grow, h: q.r.h * grow };
            let wet = 1.0 - ((age - at - 0.11) / 0.5).clamp(0.0, 1.0);
            // fresh ink pools under the letter and dries
            if wet > 0.0 && k >= 1.0 { out.push(Draw::Blot { r: Rect { x: q.r.x - 1.0, y: q.r.y + q.r.h * 0.45, w: q.r.w + 2.0, h: q.r.h * 0.6 }, rot: 0.0, color: rgb(ink, 0.16 * wet * all), soft: 0.5, seed: h, add: false, clip }); }
            // letters soak away from the first written
            let gone = ((out_k * 1.6 - i as f32 / count as f32 * 0.6) / 1.0).clamp(0.0, 1.0);
            out.push(Draw::Mark { r, rot: (hash01(h ^ 9) - 0.5) * 0.05, uv: q.uv, color: rgb(ink, k * (1.0 - gone)), clip });
        }
        scribe.quads.clear();
        // the nib: a drop of wet ink where the hand is
        if age < write { out.push(Draw::Blot { r: Rect { x: pen_x - 2.0, y: base - size * 0.34, w: size * 0.16, h: size * 0.16 }, rot: 0.0, color: rgb(ink, 0.85), soft: 0.3, seed: run.seed, add: false, clip }); }
        // the rule under it, one pull of the brush
        let rule = ((age - write * 0.85) / 0.32).clamp(0.0, 1.0);
        if rule > 0.0 {
            let y = base + size * 0.3; let (xa, xb) = (x0 - size * 0.25, x0 - size * 0.25 + (w + size * 0.5) * rule);
            let accent = match run.style { TitleStyle::Boss => 0x9E2B25, _ => ink };
            let sag = size * 0.05;
            out.push(Draw::Ink { a: [xa, y], c: [(xa + xb) * 0.5, y + sag], b: [xb, y - sag * 0.4], width: size * if run.style == TitleStyle::Boss { 0.085 } else { 0.05 }, color: rgb(accent, all), kind: InkKind::Ink, seed: run.seed ^ 3, u: 0.0, ends: 1 | (((rule >= 1.0) as u8) << 1), clip });
            if run.style == TitleStyle::Boss { let y2 = base - size * 0.92; out.push(Draw::Ink { a: [xb, y2], c: [(xa + xb) * 0.5, y2 - sag], b: [xa + size * 0.4, y2 + sag * 0.3], width: size * 0.035, color: rgb(ink, all), kind: InkKind::Ink, seed: run.seed ^ 4, u: 0.0, ends: 3, clip }); }
            if run.style == TitleStyle::Act { out.push(Draw::Ink { a: [xa + size * 0.3, y + size * 0.11], c: [(xa + xb) * 0.5, y + size * 0.11 + sag * 0.5], b: [xb - size * 0.3, y + size * 0.1], width: size * 0.018, color: rgb(ink, all * 0.8), kind: InkKind::Ink, seed: run.seed ^ 6, u: 0.0, ends: 3, clip }); }
        }
        // the smaller line, in the same hand, once the rule is down
        let sub_k = ((age - write - 0.25) / 0.4).clamp(0.0, 1.0);
        if sub_k > 0.0 && !run.sub.is_empty() {
            let ss = (size * 0.4).clamp(13.0, 26.0);
            let sw = scribe.measure(&run.sub, sub_face, ss).min(canvas[0] * 0.8);
            scribe.quads.clear();
            scribe.emit(&run.sub, sub_face, ss, (canvas[0] - sw) * 0.5, base + size * 0.3 + ss * 1.45, canvas[0] * 0.8);
            for q in scribe.quads.iter() { out.push(Draw::Glyph { r: Rect { y: q.r.y + (1.0 - sub_k) * 4.0, ..q.r }, uv: q.uv, color: rgb(ink, sub_k * all * 0.92), clip }); }
            scribe.quads.clear();
        }
        out.push(Draw::Transform { m: ws_ui::IDENTITY });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_title_writes_itself_holds_and_goes() {
        let mut t = Titles::default(); let mut s = Scribe::new(); let mut out = Vec::new();
        t.set("  Wolves Hunt Only at Night ", "the first law of Wrenfold", "law", 10.0);
        let mut marks_at = Vec::new(); let mut now = 10.0f32;
        while now < 20.0 && t.active() { s.begin(2.0); out.clear(); t.draw(now, [1280.0, 720.0], 1.0, &mut s, &mut out);
            marks_at.push(out.iter().filter(|d| matches!(d, Draw::Mark { color, .. } if color[3] > 0)).count());
            for d in &out { if let Draw::Mark { r, .. } = d { assert!(r.x > 40.0 && r.x + r.w < 1240.0 && r.y > 40.0 && r.y < 300.0, "off the sky: {r:?}"); } }
            now += 1.0 / 30.0; }
        assert!(now > 14.0 && now < 17.0, "lasted {} s", now - 10.0);
        // letter by letter, then all 22 of them
        assert!(marks_at[2] < 6 && marks_at[10] > marks_at[2]); assert_eq!(*marks_at.iter().max().unwrap(), 22);
        assert!(!t.active());
        t.set("", "", "law", 30.0); assert!(!t.active());
    }
}
