//! What the world writes over itself (docs/PEAK.md): lettering across the sky when a law is born, an act begins or a giant
//! arrives; the long ink stroke that is a boss's life, wiped away phase by phase; and the making sheet, where the promises of
//! a thing being proven are ticked or crossed one by one.
use crate::draw::*;
use crate::game::{tmp, GameUi};
use crate::icons::Icon;
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const NOTE_INK: u32 = 0x3A3350;
const BRUSH: u32 = 0x0D0A08;
fn h01(i: u32, k: u32) -> f32 { crate::soft::hash2(i as i32, k as i32, 91) }

/// Words across the sky, from `RenderEvent::Title`.
pub(crate) struct TitleCard { pub text: String, pub sub: String, /** 0 a law, 1 an act of the story, 2 a boss */ pub style: u8, pub age: f32, /** seconds it takes to go */ pub out: f32 }
impl TitleCard {
    pub fn new(text: &str, sub: &str, style: Sym) -> TitleCard {
        let s = style.as_str(); let style = if ["boss", "giant", "nemesis"].iter().any(|w| s.contains(w)) { 2 } else if ["act", "story", "leaf", "ending"].iter().any(|w| s.contains(w)) { 1 } else { 0 };
        TitleCard { text: ws_types::text::clean(text, 60), sub: ws_types::text::clean(sub, 96), style, age: 0.0, out: 0.9 }
    }
    /// The fight has begun: a name that has been read makes way for it.
    pub fn hurry(&mut self) { if self.style == 2 && self.age > 0.9 && self.age < self.life() - 0.3 { self.age = self.life() - 0.3; self.out = 0.3; } }
    pub fn life(&self) -> f32 { if self.style == 2 { 5.4 } else { 4.8 } }
}

impl Ui {
    /// A tick, made the way a pen makes one: down, then the long stroke up. `progress` 0..1 draws it.
    pub fn ink_tick(&mut self, c: [f32; 2], size: f32, progress: f32, color: Color, seed: u32) {
        if progress <= 0.0 { return; } let pen = Pen::new(InkKind::Ink, (size * 0.15).max(1.3), color).seed(seed).wobble(0.25).progress(progress);
        self.stroke_poly(&pen, &[[c[0] - size * 0.5, c[1] - size * 0.02], [c[0] - size * 0.14, c[1] + size * 0.42], [c[0] + size * 0.62, c[1] - size * 0.6]], false);
    }
    /// A cross: two strokes, one after the other.
    pub fn ink_cross(&mut self, c: [f32; 2], size: f32, progress: f32, color: Color, seed: u32) {
        if progress <= 0.0 { return; } let h = size * 0.46; let pen = Pen::new(InkKind::Ink, (size * 0.15).max(1.3), color).seed(seed).wobble(0.25);
        self.stroke_line(&pen.progress((progress * 2.0).min(1.0)), [c[0] - h, c[1] - h], [c[0] + h, c[1] + h]); if progress > 0.5 { self.stroke_line(&pen.seed(seed + 5).progress(progress * 2.0 - 1.0), [c[0] + h, c[1] - h], [c[0] - h, c[1] + h]); }
    }
    /// A line struck through words, a little uneven.
    pub fn ink_strike(&mut self, x0: f32, x1: f32, y: f32, progress: f32, color: Color, seed: u32) {
        if progress <= 0.0 || x1 <= x0 { return; } self.stroke_path(&Pen::new(InkKind::Ink, 1.5, color).seed(seed).wobble(0.5).progress(progress), &[[x0 - 3.0, y + 0.8], [(x0 + x1) * 0.5, y - 1.2], [x1 + 4.0, y + 0.4]]);
    }
    /// A small box drawn by hand, for a list waiting to be ticked.
    pub fn ink_box(&mut self, c: [f32; 2], size: f32, color: Color, seed: u32) { let h = size * 0.5; self.stroke_rect(&Pen::new(InkKind::Pencil, 1.0, color).seed(seed).wobble(0.35), Rect::new(c[0] - h, c[1] - h, size, size)); }
}

impl GameUi {
    pub(crate) fn making_sig(m: &MakingView) -> u64 { use std::hash::{Hash, Hasher}; let mut h = rustc_hash::FxHasher::default(); m.name.hash(&mut h); m.words.hash(&mut h); m.thing.hash(&mut h); h.finish() | 1 }
    /// The making that should be on the page now: one the player has not put aside.
    pub(crate) fn making_shown(&self, hud: &HudView) -> Option<MakingView> { hud.making.as_ref().or(self.made_page.as_ref()).filter(|m| Self::making_sig(m) != self.making_seen).cloned() }

    // ---------- Lettering across the sky ----------
    /// Thinned ink laid on the sky before pale letters, so they read at noon and over sand.
    fn wash(ui: &mut Ui, cx: f32, cy: f32, w: f32, h: f32) { for k in 0..2u32 { let g = 1.0 - 0.22 * k as f32; ui.blot(Rect::new(cx - w * 0.5 * g, cy - h * 0.5 * g, w * g, h * g), rgba(BRUSH, 0.36), 0.95, 71 + k); } }
    pub(crate) fn v_title(&mut self, ui: &mut Ui) {
        let Some(t) = &self.title else { return }; let c = ui.canvas(); let still = ui.a11y().reduce_motion; let life = t.life();
        let a = (t.age / 0.25).min(1.0) * ((life - t.age) / t.out).clamp(0.0, 1.0); let wr = if still { 1.0 } else { ((t.age - 0.2) / 1.0).clamp(0.0, 1.0) };
        let cx = (c.w * 0.5).round(); let y = (c.h * 0.17).round(); let cream = rgb(CREAM); let later = if still { 1.0 } else { ((t.age - 1.1) / 0.5).clamp(0.0, 1.0) };
        ui.with_alpha(a, |ui| match t.style {
            2 => {
                // A giant: its name on three loaded strokes of the brush, dragged across the sky.
                let size = 60.0f32; let tw = ui.face_measure(&t.text, Typeface::Fell, size).min(c.w - 140.0); let w = (tw + 170.0).min(c.w - 40.0);
                ui.with_rot(-0.028, [cx, y + 40.0], |ui| {
                    for k in 0..3u32 { let yy = y + 16.0 + k as f32 * 23.0; let p = if still { 1.0 } else { ((t.age - k as f32 * 0.07) / 0.42).clamp(0.0, 1.0) }; let pen = Pen::new(if k == 2 { InkKind::Wet } else { InkKind::Ink }, 31.0 - k as f32 * 3.0, rgba(BRUSH, 0.95)).seed(31 + k).wobble(1.8).progress(p);
                        ui.stroke_path(&pen, &[[cx - w * 0.5 + k as f32 * 16.0, yy + 5.0], [cx - w * 0.2, yy - 5.0], [cx + w * 0.16, yy + 3.0], [cx + w * 0.5 - k as f32 * 26.0, yy - 5.0]]); }
                    // Where the brush lifted: dry streaks and a spatter.
                    if wr > 0.0 { for i in 0..9u32 { let s = 2.0 + 7.0 * h01(i, 1); let px = cx + w * 0.5 + 6.0 + 60.0 * h01(i, 2); let py = y + 6.0 + 70.0 * h01(i, 3); ui.blot(Rect::new(px - s, py - s * 0.7, s * 2.0, s * 1.4), rgba(BRUSH, 0.9 * wr), 0.2, i + 3); }
                        for i in 0..4u32 { let yy = y + 14.0 + i as f32 * 17.0; ui.stroke_line(&Pen::new(InkKind::Wet, 2.2, rgba(BRUSH, 0.7)).seed(i + 50).wobble(0.6).progress(wr), [cx - w * 0.5 - 46.0 * h01(i, 5), yy], [cx - w * 0.5 + 12.0, yy + 2.0]); } }
                    let x = cx - tw * 0.5; for o in [0.9f32, 0.0] { ui.write_wrap(Rect::new(x + o, y + 6.0, tw + 12.0, 0.0), &t.text, Typeface::Fell, size, size * 1.1, cream, 1, wr); }
                });
                if !t.sub.is_empty() { ui.with_alpha(later, |ui| ui.with_text_shadow(|ui| ui.write_in(Rect::new(cx - 420.0, y + 104.0, 840.0, 40.0), &t.sub, Typeface::Note, 31.0, cream, Align::Center))); }
            }
            1 => {
                // An act of the story: small capitals over the name, a rule either side.
                let size = 52.0f32; let tw = ui.face_measure(&t.text, Typeface::Fell, size).min(c.w - 160.0);
                Self::wash(ui, cx, y + 38.0, tw + 340.0, 120.0);
                ui.with_text_shadow(|ui| {
                    if !t.sub.is_empty() { ui.write_in(Rect::new(cx - 400.0, y - 6.0, 800.0, 24.0), &t.sub, Typeface::FellSc, 18.0, rgba(CREAM, 0.92), Align::Center); }
                    ui.write_wrap(Rect::new(cx - tw * 0.5, y + 20.0, tw + 12.0, 0.0), &t.text, Typeface::Fell, size, size * 1.1, cream, 1, wr);
                });
                let pen = Pen::new(InkKind::Ink, 1.6, rgba(CREAM, 0.85)).wobble(0.4).progress(later);
                ui.stroke_line(&pen.seed(2), [cx - tw * 0.5 - 150.0, y + 54.0], [cx - tw * 0.5 - 24.0, y + 53.0]); ui.stroke_line(&pen.seed(3), [cx + tw * 0.5 + 24.0, y + 53.0], [cx + tw * 0.5 + 150.0, y + 54.0]);
            }
            _ => {
                // A law: written across the sky as the book writes it, and underlined once in red.
                let size = 46.0f32; let tw = ui.face_measure(&t.text, Typeface::Fell, size).min(c.w - 120.0); let sw = ui.face_measure(&t.sub, Typeface::TextItalic, 19.0);
                Self::wash(ui, cx, y + if t.sub.is_empty() { 30.0 } else { 46.0 }, tw.max(sw) + 240.0, if t.sub.is_empty() { 110.0 } else { 140.0 });
                ui.with_text_shadow(|ui| { ui.write_wrap(Rect::new(cx - tw * 0.5, y, tw + 12.0, 0.0), &t.text, Typeface::Fell, size, size * 1.1, cream, 1, wr); });
                ui.stroke_path(&Pen::new(InkKind::Wet, 3.4, rgb(0xB8372B)).seed(9).wobble(0.9).progress(later), &[[cx - tw * 0.5 - 8.0, y + 58.0], [cx - tw * 0.1, y + 61.0], [cx + tw * 0.2, y + 56.0], [cx + tw * 0.5 + 14.0, y + 59.0]]);
                if !t.sub.is_empty() { ui.with_alpha(later, |ui| ui.with_text_shadow(|ui| ui.write_in(Rect::new(cx - 420.0, y + 68.0, 840.0, 28.0), &t.sub, Typeface::TextItalic, 19.0, rgba(CREAM, 0.95), Align::Center))); }
            }
        });
    }

    // ---------- A boss: one long stroke of ink ----------
    /// Its life is a line of ink across the top of the view, in as many pieces as the fight has phases. What is lost is wiped
    /// away and leaves a stain. No numbers.
    pub(crate) fn v_boss(&mut self, ui: &mut Ui, hud: &HudView) {
        // its name is still being painted across the sky: one thing at a time
        if self.title.as_ref().is_some_and(|t| t.style == 2) { return; }
        let Some(b) = &hud.boss else { return }; let c = ui.canvas(); let cx = (c.w * 0.5).round(); let w = (c.w * 0.46).clamp(260.0, 640.0); let y = 70.0; let x0 = cx - w * 0.5;
        let target = b.hp_pct.min(100) as f32 / 100.0; let hp = ui.spring("boss-hp", target, 0.55, 1.0).clamp(0.0, 1.0); let n = b.phases.clamp(1, 6) as u32; let cream = rgb(CREAM);
        // the name on one stroke of the brush, the epithet on thinned ink
        let nw = ui.face_measure(&b.name, Typeface::Fell, 26.0); ui.stroke_path(&Pen::new(InkKind::Ink, 27.0, rgba(BRUSH, 0.85)).seed(12).wobble(1.2), &[[cx - nw * 0.5 - 22.0, y - 27.0], [cx, y - 29.0], [cx + nw * 0.5 + 26.0, y - 26.0]]);
        if !b.epithet.is_empty() { let ew = ui.face_measure(&b.epithet, Typeface::TextItalic, 17.0); Self::wash(ui, cx, y + 23.0, ew + 90.0, 40.0); }
        ui.with_text_shadow(|ui| { ui.write_in(Rect::new(cx - 320.0, y - 44.0, 640.0, 32.0), &b.name, Typeface::Fell, 26.0, cream, Align::Center); if !b.epithet.is_empty() { ui.write_in(Rect::new(cx - 320.0, y + 12.0, 640.0, 20.0), &b.epithet, Typeface::TextItalic, 17.0, cream, Align::Center); } });
        let cut = x0 + w * hp;
        for k in 0..n {
            let (a, e) = (x0 + w * k as f32 / n as f32 + if k > 0 { 5.0 } else { 0.0 }, x0 + w * (k + 1) as f32 / n as f32 - if k + 1 < n { 5.0 } else { 0.0 }); let bow = (h01(k, 4) - 0.5) * 4.0;
            // The stain where ink was.
            ui.stroke_path(&Pen::new(InkKind::Ink, 9.0, rgba(BRUSH, 0.22)).seed(k + 20).wobble(1.0), &[[a, y], [(a + e) * 0.5, y + bow], [e, y]]);
            if cut > a + 1.0 { let e2 = e.min(cut); let mid = [(a + e2) * 0.5, y + bow * (e2 - a) / (e - a).max(1.0)];
                ui.stroke_path(&Pen::new(InkKind::Ink, 11.0, rgba(CREAM, 0.5)).seed(k).wobble(0.0), &[[a, y], mid, [e2, y]]); ui.stroke_path(&Pen::new(InkKind::Ink, 7.6, rgba(BRUSH, 0.97)).seed(k + 9).wobble(1.0), &[[a, y], mid, [e2, y]]); }
        }
        // Being wiped: a smear over what is going, and the wet end drips.
        if hp - target > 0.004 { let to = x0 + w * target; ui.stroke_line(&Pen::new(InkKind::Wet, 15.0, rgba(CREAM, 0.22)).seed(3).wobble(1.4), [to, y - 1.0], [cut + 6.0, y + 1.0]);
            for i in 0..3u32 { let f = ((hp - target) * 9.0 + i as f32 * 0.31).fract(); ui.blot(Rect::new(cut - 2.0 - i as f32 * 7.0, y + 5.0 + f * 16.0, 3.4, 5.0), rgba(BRUSH, 0.85 * (1.0 - f)), 0.3, i); } }
    }

    // ---------- The making sheet ----------
    /// `a`: the writing area of the page. `compact`: the small sheet on the fusing stone.
    pub(crate) fn v_making(&mut self, ui: &mut Ui, a: Rect, m: &MakingView, compact: bool) {
        let ink = rgb(INK); let ink2 = rgba(INK, 0.72); let red = rgb(RED_INK); let reg = self.reg.clone(); let note = rgba(NOTE_INK, 0.95);
        let (title, body, row) = if compact { (20.0, 14.5, 22.0) } else { (28.0, 16.5, 27.0) };
        let name = if !m.name.is_empty() { m.name.as_str() } else if m.done { "It would not be made" } else { "Something is forming" };
        let side = if compact { 0.0 } else { 150.0 }; let w = a.w - side;
        ui.write_max(a.x, a.y - 6.0, name, Typeface::Fell, title, ink, w - 8.0); let mut y = a.y + title + 2.0;
        if !m.words.is_empty() && !compact { y += ui.write_wrap(Rect::new(a.x + 2.0, y, w - 12.0, 0.0), &m.words, Typeface::Hand, 16.5, 21.0, rgba(GRAPHITE, 0.95), 2, 1.0) + 8.0; }
        // The drawing: guessed in pencil while it is proven, inked once it stands.
        if !compact { let pic = Rect::new(a.right() - 136.0, a.y + 4.0, 130.0, 124.0); let p = (m.pct.min(100) as f32 / 100.0).max(0.15);
            match m.thing.filter(|t| m.done && reg.exists(*t)) { Some(t) => { let d = ui.presence("made-ink", true); ui.sketch(pic, &Sketch::of_thing(t, &reg), &Pen::ink(1.35).seed(12).progress(d)); ui.thing(Rect::new(pic.x - 6.0, pic.bottom() - 30.0, 40.0, 40.0), t, false); }
                None => { let sk = Sketch::of_words(&m.words, &reg); ui.sketch(pic, &sk, &Pen::pencil(1.2).seed(12).color(rgba(GRAPHITE, 0.7)).progress(if m.done { 0.4 } else { p })); } } }
        // What was promised, one line each.
        ui.write(a.x, y, if m.promises.is_empty() { "Listening" } else { "What you asked for" }, Typeface::FellSc, 13.5, ink2); y += 21.0;
        let max_rows = if compact { 3 } else { 7 }; let first_open = m.promises.iter().position(|p| p.1.is_none());
        for (i, (what, kept)) in m.promises.iter().take(max_rows).enumerate() {
            let c = [a.x + 9.0, y + row * 0.5 - 1.0]; let seed = i as u32 * 7 + 3; ui.ink_box(c, if compact { 11.0 } else { 13.0 }, rgba(GRAPHITE, 0.7), seed);
            let col = match kept { Some(true) => ink, Some(false) => ink2, None => rgba(GRAPHITE, 0.75) };
            let tw = ui.write_max(a.x + 26.0, y + (row - body * 1.25) * 0.5, what, Typeface::Text, body, col, w - 40.0);
            match kept {
                Some(true) => { let p = ui.presence(&tmp!("kept{i}"), true); ui.ink_tick(c, 14.0, p, ink, seed); }
                Some(false) => { let p = ui.presence(&tmp!("broke{i}"), true); ui.ink_cross(c, 12.0, p, red, seed); ui.ink_strike(a.x + 26.0, a.x + 26.0 + tw, y + row * 0.5, p, red, seed + 1); }
                None => if first_open == Some(i) && !m.done && !ui.a11y().reduce_motion { let t = ui.time() * 3.0; ui.stroke_circle(&Pen::pencil(1.0).seed(seed), [c[0] + t.cos() * 1.2, c[1] + t.sin() * 1.2], 2.0); },
            }
            y += row;
        }
        if m.promises.len() > max_rows { ui.write(a.x + 26.0, y, &tmp!("and {} more", m.promises.len() - max_rows), Typeface::TextItalic, 14.0, ink2); y += 20.0; }
        // The proving, as a line that inks itself.
        if !m.done { y += 6.0; let (x0, x1) = (a.x, a.x + w - 16.0); ui.stroke_line(&Pen::pencil(1.0).color(rgba(GRAPHITE, 0.5)).seed(4), [x0, y], [x1, y]); ui.stroke_line(&Pen::ink(1.8).seed(5).progress((m.pct.min(100) as f32 / 100.0).max(0.02)), [x0, y], [x1, y]);
            ui.hand(x0, y + 5.0, "Being proven, somewhere you cannot see.", Typeface::Note, if compact { 17.0 } else { 20.0 }, note, 1.0, 6); y += 30.0; } else { y += 6.0; }
        // What could not be kept, said plainly.
        let by = a.bottom() - if compact { 38.0 } else { 40.0 }; let room = by - if m.done && m.thing.is_some() && !compact { 62.0 } else { 6.0 };
        for (i, n) in m.notes.iter().take(3).enumerate() { if y + 20.0 > room { break; } let left = ((room - y) / 22.0).floor().clamp(1.0, 2.0) as u32; let p = ui.presence(&tmp!("note{i}"), true); y += ui.write_wrap(Rect::new(a.x, y, w - 10.0, 0.0), n, Typeface::Note, if compact { 17.0 } else { 20.0 }, 22.0, note, left, p) + 2.0; }
        if !m.done { return; }
        let sig = Self::making_sig(m);
        let Some(t) = m.thing.filter(|t| reg.exists(*t)) else { if ui.put(Rect::new(a.x, by, 120.0, 36.0)).button("Start again", ButtonKind::Normal).clicked { self.making_seen = sig; self.made = None; } return; };
        if compact {
            if ui.put(Rect::new(a.x, by, 90.0, 34.0)).button_icon("Keep", Icon::Star, ButtonKind::Normal).clicked { ui.emit(UiAction::SaveCreation(t)); ui.toast("Kept in your creations", ToastKind::Good); }
            if ui.put(Rect::new(a.x + 98.0, by, 84.0, 34.0)).button("Again", ButtonKind::Quiet).clicked { self.making_seen = sig; self.made = None; self.fuse = [255; 3]; }
            return;
        }
        // Change it in words; it goes through the proving again. Earlier versions lie underneath.
        ui.write(a.x, by - 54.0, "Tweak it", Typeface::FellSc, 13.5, ink2);
        ui.hand_text = true; let f = ui.put(Rect::new(a.x + 70.0, by - 64.0, a.w - 70.0 - 132.0, 34.0)).text_field("tweak", &mut self.tweak, "bigger, less angry, make it follow me", 80, false); ui.hand_text = false;
        let go = ui.put(Rect::new(a.right() - 124.0, by - 62.0, 120.0, 34.0)).button("Try that", ButtonKind::Primary).clicked;
        if (go || f.submitted) && self.tweak.trim().chars().count() >= 2 { ui.emit(UiAction::Command(Command::Tweak { thing: t, words: ws_types::text::clean(&self.tweak, 80) })); self.tweak.clear(); self.tweaks = self.tweaks.saturating_add(1); ui.sound("forming_start"); }
        ui.put(Rect::new(a.x - 4.0, by, a.w + 8.0, 36.0)).row_h(36.0, 10.0, |ui| {
            if ui.button_icon("Keep", Icon::Star, ButtonKind::Normal).clicked { ui.emit(UiAction::SaveCreation(t)); ui.toast("Kept in your creations", ToastKind::Good); }
            if self.tweaks > 0 && ui.button_icon("The one before", Icon::Undo, ButtonKind::Quiet).clicked { ui.emit(UiAction::Command(Command::Untweak { thing: t })); self.tweaks -= 1; ui.sound("page"); }
            if ui.button("Another", ButtonKind::Quiet).clicked { self.making_seen = sig; self.made = None; self.describe.clear(); self.tweaks = 0; }
        });
    }
}
