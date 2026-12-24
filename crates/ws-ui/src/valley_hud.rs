//! The HUD and Talk in the valley style. Nothing here is a panel: a leather belt with nine loops, a red cord for health that
//! unravels, a loaf that is bitten away, a candle for sway, bubbles in a jar for breath, a brass compass, a jar of light for
//! wonder. They show only when they have something to say. A new law is a page corner that flips in and is sealed.
use crate::draw::*;
use crate::game::{layout, tmp, GameUi, Overlay};
use crate::icons::Icon;
use crate::scrap::{Scrap, ScrapKind};
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

/// Seconds a whisper stays: long lines need longer to read.
pub(crate) fn whisper_life(s: &str) -> f32 { 4.3 + (s.len() as f32 - 40.0).max(0.0) * 0.045 }
fn mood_of(word: &str) -> Mood { struct W<'a>(&'a str); impl W<'_> { fn contains(&self, n: &str) -> bool { crate::sketch::find_ci(self.0, n).is_some() } } let w = W(word); if w.contains("ang") || w.contains("furious") { Mood::Anger } else if w.contains("fear") || w.contains("afraid") || w.contains("scared") { Mood::Fear } else if w.contains("sad") || w.contains("sorrow") || w.contains("grie") { Mood::Sorrow } else if w.contains("joy") || w.contains("happy") || w.contains("glad") { Mood::Joy } else if w.contains("awe") || w.contains("devout") || w.contains("rever") { Mood::Awe } else if w.contains("curious") { Mood::Curiosity } else if w.contains("disgust") { Mood::Disgust } else { Mood::Content } }

/// A small heart cut from squares, `cols` of its seven columns wide, grown by `out` for the dark edge behind it.
fn heart(ui: &mut Ui, x: f32, y: f32, px: f32, cols: usize, c: Color, out: f32) {
    const ROWS: [&[(usize, usize)]; 6] = [&[(1, 3), (4, 6)], &[(0, 7)], &[(0, 7)], &[(1, 6)], &[(2, 5)], &[(3, 4)]];
    for (j, row) in ROWS.iter().enumerate() { for (a, b) in row.iter() { let b = (*b).min(cols); if b > *a { ui.fill(Rect::new(x + *a as f32 * px - out, y + j as f32 * px - out, (b - a) as f32 * px + out * 2.0, px + out * 2.0), 0.0, c); } } }
}

impl GameUi {
    /// Cream words written straight onto the world, with a soft shadow so they read on anything.
    fn over_world(ui: &mut Ui, x: f32, y: f32, s: &str, face: Typeface, size: f32, alpha: f32) -> f32 { let mut w = 0.0; ui.with_alpha(alpha, |ui| ui.with_text_shadow(|ui| { let room = (ui.canvas().w - x - 12.0).clamp(40.0, 700.0); w = ui.write_max(x, y, s, face, size, rgb(CREAM), room); })); w }

    /// A torn strip of paper under a line, so ink reads over snow, noon sky and leaves alike.
    pub(crate) fn scrap_under(ui: &mut Ui, r: Rect, seed: u32, alpha: f32) { ui.with_alpha(alpha, |ui| ui.with_rot(-0.006, r.center(), |ui| ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0).seed(seed).tint(rgb(0xF4ECDA)).draw())); }

    pub(crate) fn v_hud(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView, app: &AppSettings) {
        let l = layout::hud(ui.canvas()); let quiet = self.overlay != Overlay::None; let reg = self.reg.clone(); let cream = rgb(CREAM);
        if !quiet {
            // Crosshair: four ticks and a dot, closing on what is in reach.
            let c = l.crosshair.center(); let near = snap.player.target.is_some() || !snap.player.target_entity.is_none(); let gap = ui.spring("xh", if near { 3.5 } else { 6.0 }, 0.16, 1.0); let dark = rgba(0x1A120A, 0.6);
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { let (x, y) = (c[0] + dx * (gap + 1.5), c[1] + dy * (gap + 1.5)); let r = if dx != 0.0 { Rect::new(x - 1.5, y - 0.75, 3.0, 1.5) } else { Rect::new(x - 0.75, y - 1.5, 1.5, 3.0) }; ui.fill(r.inset(-1.0), 1.75, dark); ui.fill(r, 0.75, cream); }
            ui.fill(Rect::new(c[0] - 2.0, c[1] - 2.0, 4.0, 4.0), 2.0, dark); ui.fill(Rect::new(c[0] - 1.0, c[1] - 1.0, 2.0, 2.0), 1.0, cream);
            if snap.player.dig > 0.0 { ui.stroke_line(&Pen::new(InkKind::Ink, 2.4, cream).wobble(0.0), [c[0] - 14.0, c[1] + 16.0], [c[0] - 14.0 + 28.0 * snap.player.dig, c[1] + 16.0]); }
            // What you are looking at: a paper label.
            if !hud.target_name.is_empty() {
                let nw = ui.face_measure(&hud.target_name, Typeface::Fell, 17.5); let tw = if hud.target_note.is_empty() { 0.0 } else { ui.face_measure(&hud.target_note, Typeface::TextItalic, 14.5) + 10.0 }; let w = (nw + tw + 26.0).min(l.target.w + 40.0);
                let r = Rect::new(l.target.x, l.target.y - 2.0, w, 27.0);
                ui.with_rot(-0.02, r.center(), |ui| { ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.5).seed(hud.target_name.len() as u32).draw();
                    let x = ui.write_max(r.x + 12.0, r.y + 3.0, &hud.target_name, Typeface::Fell, 17.5, rgb(INK), r.w - 24.0); if tw > 0.0 { ui.write_max(r.x + 20.0 + x, r.y + 6.0, &hud.target_note, Typeface::TextItalic, 14.5, rgba(INK, 0.72), (r.w - 30.0 - x).max(0.0)); } });
            }
            // What the key does: a wooden key and a word.
            if !hud.hint.is_empty() {
                let (capk, rest) = crate::game::split_hint(&hud.hint); let cw = if capk.is_empty() { 0.0 } else { ui.key_cap_w(capk) + 8.0 }; let room = 300.0 - cw;
                ui.face_lines(rest, Typeface::Fell, 18.5, room); let lines = std::mem::take(&mut ui.lines); let n = lines.len().min(6); let mut tw = 0.0f32; for (a, b) in lines.iter().take(n) { tw = tw.max(ui.face_measure(&rest[*a as usize..*b as usize], Typeface::Fell, 18.5)); }
                let tw = tw.min(room); let x = (l.prompt.center()[0] - (cw + tw) * 0.5).round();
                Self::scrap_under(ui, Rect::new(x - 14.0, l.prompt.y - 1.0, cw + tw + 28.0, 9.0 + 21.0 * n as f32), 61, 1.0);
                if !capk.is_empty() { ui.key_cap_at(Rect::new(x, l.prompt.y + 3.5, cw - 8.0, 21.0), capk); }
                for (i, (a, b)) in lines.iter().take(n).enumerate() { ui.write_max(x + cw, l.prompt.y + 1.0 + 21.0 * i as f32, &rest[*a as usize..*b as usize], Typeface::Fell, 18.5, rgb(INK), room + 2.0); }
                ui.lines = lines;
            }
        }
        if !matches!(self.overlay, Overlay::Talk | Overlay::Death) {
            // The compass: brass, the red end points north, the sun or moon rides the rim.
            let c = [l.world.x + 20.0, l.world.y + 16.0]; let disc = Rect::new(c[0] - 17.0, c[1] - 17.0, 34.0, 34.0);
            ui.stuff(disc, Stuff::Brass).radius(17.0).lift(3.0).thick(1.5).seed(3).draw(); ui.stroke_circle(&Pen::new(InkKind::Carve, 0.9, rgb(0x5A4416)).wobble(0.0).seed(2), c, 13.0);
            let a = -self.yaw; let n = [a.sin(), -a.cos()]; ui.stroke_line(&Pen::new(InkKind::Ink, 2.2, rgb(RED_INK)).wobble(0.0), c, [c[0] + n[0] * 10.5, c[1] + n[1] * 10.5]); ui.stroke_line(&Pen::new(InkKind::Ink, 2.0, rgb(0x3A2E1C)).wobble(0.0), c, [c[0] - n[0] * 8.5, c[1] - n[1] * 8.5]); ui.seal(c, 2.2, rgb(0x6B5220), 1, 0.0);
            let t = snap.sky.time.rem_euclid(1.0); let sa = t * std::f32::consts::TAU; let sp = [c[0] - sa.cos() * 16.5, c[1] - sa.sin() * 16.5];
            if t < 0.5 { ui.light(Rect::new(sp[0] - 7.0, sp[1] - 7.0, 14.0, 14.0), rgba(0xFFE6A0, 0.7), 0.9, 1); ui.blot(Rect::new(sp[0] - 3.0, sp[1] - 3.0, 6.0, 6.0), rgb(0xFFF1C2), 0.3, 1); } else { ui.blot(Rect::new(sp[0] - 3.0, sp[1] - 3.0, 6.0, 6.0), rgb(0xE8ECF4), 0.25, 2); }
            // The day, on a slip tucked under the compass: ink on paper reads against any sky.
            let day = tmp!("Day {}", snap.sky.day + 1); let dw = ui.face_measure(&day, Typeface::Fell, 18.0); let tag = Rect::new(c[0] + 16.0, c[1] - 13.0, dw + 30.0, 26.0);
            ui.with_alpha(if quiet { 0.8 } else { 1.0 }, |ui| ui.with_rot(-0.03, [tag.x, tag.center()[1]], |ui| { ui.stuff(tag, Stuff::Paper).edge(Edge::Torn).sides(SIDE_RIGHT).lift(2.0).seed(41).tint(rgb(0xF4ECDA)).draw(); ui.write(tag.x + 18.0, tag.y + 2.0, &day, Typeface::Fell, 18.0, rgb(INK)); }));
            let x = tag.right();
            if hud.settings.rules.show_coordinates { Self::over_world(ui, c[0] + 26.0, c[1] + 17.0, &tmp!("{}, {}, {}  {}", hud.pos.x, hud.pos.y, hud.pos.z, hud.biome), Typeface::Hand, 14.0, 0.9); }
            let _ = x;
        }
        // A small frame counter in the corner, for those tuning the machine. Faint, so it never asks for attention.
        if app.show_fps && !matches!(self.overlay, Overlay::Death | Overlay::Talk) {
            let fps = self.fps.max(1.0); let s = tmp!("{:.0}", fps); let sw = ui.face_measure(&s, Typeface::Fell, 14.0);
            let x = ui.canvas().w - sw - 16.0; let y = if self.overlay == Overlay::None { 30.0 } else { 16.0 };
            let a = if self.overlay == Overlay::None { 0.85 } else { 0.6 };
            Self::over_world(ui, x, y, &s, Typeface::Fell, 14.0, a);
        }
        // Something forming: a pencil drawing that keeps starting over, and a line in a hand.
        if !matches!(self.overlay, Overlay::Death) {
            let mut y = l.forming.y;
            if let Some((what, p)) = hud.crafting { let name = reg.recipe(what).map(|r| reg.name(r.output.0)).unwrap_or("something"); let mut s = tmp!("Making "); for ch in name.chars().take(40) { for l in ch.to_lowercase() { let _ = s.try_push(l); } } let w = ui.face_measure(&s, Typeface::Hand, 17.0); let x = l.forming.right() - w;
                Self::over_world(ui, x, y, &s, Typeface::Hand, 17.0, 1.0); ui.stroke_line(&Pen::new(InkKind::Ink, 1.6, cream).progress(p.clamp(0.02, 1.0)).wobble(0.4), [x, y + 25.0], [x + w, y + 25.0]); y += 36.0; }
            for (i, f) in self.forming.iter().enumerate().take(3) {
                let a = (f.left / 0.4).min(1.0); let w = ui.face_measure(&f.label, Typeface::Hand, 17.0); let x = l.forming.right() - w; Self::over_world(ui, x, y, &f.label, Typeface::Hand, 17.0, a);
                let prog = if ui.a11y().reduce_motion { 0.8 } else { (ui.time() * 0.35 + i as f32 * 0.3).fract() }; ui.with_alpha(a, |ui| ui.sketch(Rect::new(x - 34.0, y - 4.0, 28.0, 28.0), &Sketch::Unknown, &Pen::new(InkKind::Pencil, 1.4, cream).seed(i as u32 + 4).progress(prog)));
                y += 32.0;
            }
        }
        // A law has settled: a page corner flips in from the top and takes a seal.
        if let Some(b) = self.banners.front().filter(|b| b.age > 0.0) {
            let p = ui.presence("law-page", b.age < b.hold); let drop = if ui.a11y().reduce_motion { 0.0 } else { (1.0 - p) * -70.0 }; let lw = l.banner.w - 110.0;
            let lines = (ui.face_wrap_height(&b.line, Typeface::TextItalic, 15.5, 19.0, lw) / 19.0).round().clamp(1.0, 3.0); let r = Rect::new(l.banner.x - 10.0, l.banner.y - 34.0 + drop, l.banner.w + 20.0, 92.0 + 19.0 * lines);
            let (title, line, kind, age) = (&b.title, &b.line, b.kind, b.age);
            ui.with_alpha(p.min(1.0), |ui| ui.with_rot(0.012 + (1.0 - p) * 0.06, [r.center()[0], r.y], |ui| {
                ui.stuff(r, Stuff::Paper).edge(Edge::Deckle).sides(SIDE_LEFT | SIDE_RIGHT | SIDE_BOTTOM).lift(7.0).thick(2.0).curl(1.0).seed(17).draw();
                let subject = Sketch::of_words(title, &reg); let subject = if matches!(subject, Sketch::Unknown) { Sketch::of_words(line, &reg) } else { subject };
                ui.sketch(Rect::new(r.x + 12.0, r.y + 40.0, 60.0, 60.0), &subject, &Pen::ink(1.15).seed(5).progress((age / 0.9).min(1.0)));
                let size = (30.0 * (lw + 10.0) / ui.face_measure(title, Typeface::Fell, 30.0).max(1.0)).clamp(19.0, 30.0); ui.write_max(r.x + 84.0, r.y + 36.0 + (30.0 - size) * 0.8, title, Typeface::Fell, size, rgb(INK), lw + 16.0); ui.write_wrap(Rect::new(r.x + 84.0, r.y + 75.0, lw, 0.0), line, Typeface::TextItalic, 15.5, 19.0, rgba(INK, 0.75), 3, 1.0);
                // The thud of wax.
                let sp = ((age - 0.35) / 0.18).clamp(0.0, 1.0); if sp > 0.0 { let c = [r.right() - 34.0, r.bottom() - 30.0]; ui.seal(c, 15.0 * (1.5 - 0.5 * sp), rgb(WAX), 6, sp); let (icon, _) = ui.th.cause(kind); ui.icon(Rect::new(c[0] - 7.0, c[1] - 7.0, 14.0, 14.0), icon, rgba(0x4A0F0A, 0.7 * sp)); }
                let k = crate::guide::key_of(app, Action::History); let kw = ui.key_cap_w(k); ui.key_cap_at(Rect::new(r.right() - 62.0 - kw, r.bottom() - 40.0, kw, 20.0), k);
            }));
        }
        // Whispers: a handwritten line each on a torn strip, wrapped so it never reaches the belt. The newest is lowest.
        // They wait while a giant is being fought.
        if (!quiet || self.overlay.is_bench()) && hud.boss.is_none() {
            let mut bottom = l.whisper.bottom() + 2.0; let floor = self.guide.note_floor(ui.canvas());
            for (i, w) in self.whispers.iter().enumerate().rev() {
                let hold = whisper_life(&w.text); let a = (w.age / 0.25).min(1.0) * ((hold - w.age) / 0.4).clamp(0.0, 1.0); let lead = if w.kind.is_some() { 24.0 } else { 0.0 }; let room = l.whisper.w - 34.0 - lead;
                ui.face_lines(&w.text, Typeface::Hand, 17.0, room); let lines = std::mem::take(&mut ui.lines); let n = lines.len().min(6); let h = n as f32 * 21.0 + 9.0;
                let mut wide = 0.0f32; for (s, e) in lines.iter().take(n) { wide = wide.max(ui.face_measure(&w.text[*s as usize..*e as usize], Typeface::Hand, 17.0)); }
                let r = Rect::new(l.whisper.x - 10.0, bottom - h, wide.min(room) + lead + 32.0, h); if r.y < floor { ui.lines = lines; break; } bottom -= h + 5.0;
                Self::scrap_under(ui, r, w.text.len() as u32 + 7, a);
                ui.with_alpha(a, |ui| {
                    if let Some(k) = w.kind { let (icon, _) = ui.th.cause(k); ui.icon(Rect::new(r.x + 13.0, r.y + 6.0, 17.0, 17.0), icon, rgba(INK, 0.8)); }
                    for (j, (s, e)) in lines.iter().take(n).enumerate() { ui.hand(r.x + 14.0 + lead, r.y + 3.0 + j as f32 * 21.0, &w.text[*s as usize..*e as usize], Typeface::Hand, 17.0, rgb(INK), 0.7, i as u32 * 5 + j as u32 + 3); }
                });
                ui.lines = lines;
            }
        }
        // Captions: a plain strip, for those who need the words.
        if app.captions && !quiet {
            let mut y = l.captions.bottom() - if self.sel_age < 1.9 || hud.breath.is_some() { 34.0 } else { 0.0 };
            for (i, c) in self.captions.iter().rev().enumerate() {
                let a = (c.age / 0.15).min(1.0); let lead = if c.dir.is_some() { 24.0 } else { 0.0 }; let tw = ui.face_measure(&c.text, Typeface::Text, 16.5).min(l.captions.w - 30.0 - lead); let w = tw + 30.0 + lead; y -= 31.0; let r = Rect::new((l.captions.center()[0] - w * 0.5).round(), y, w, 27.0);
                ui.with_alpha(a, |ui| { ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0).seed(i as u32 + 9).draw();
                    if let Some(d) = c.dir { let d = d.rem_euclid(std::f32::consts::TAU); let icon = if !(0.6..=5.68).contains(&d) { Icon::ArrowUp } else if d < 2.54 { Icon::ChevronRight } else if d < 3.74 { Icon::ChevronDown } else { Icon::ChevronLeft }; ui.icon(Rect::new(r.x + 10.0, r.y + 6.0, 15.0, 15.0), icon, rgba(INK, 0.7)); }
                    ui.write_max(r.x + 15.0 + lead, r.y + 3.0, &c.text, Typeface::Text, 16.5, rgb(INK), tw + 1.0); });
                y -= 3.0;
            }
        }
        // A law you chose to watch: a note pinned at the edge.
        if let Some(id) = self.pinned && !quiet && let Some(law) = hud.laws.iter().find(|x| x.id == id) {
            let r = Rect::new(l.pinned.x, l.pinned.y, l.pinned.w, 74.0);
            ui.with_rot(0.03, [r.center()[0], r.y], |ui| { ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_BOTTOM).lift(4.0).curl(0.7).seed(23).draw(); ui.vp_pin([r.center()[0], r.y + 8.0]);
                ui.write_max(r.x + 14.0, r.y + 16.0, &law.name, Typeface::Fell, 17.0, rgb(INK), r.w - 28.0);
                if let Some((label, n)) = law.cause.counts.last() { ui.hand(r.x + 14.0, r.y + 40.0, &tmp!("{} {}", n, label), Typeface::Note, 20.0, rgba(0x3A3350, 0.92), 1.0, 5); } else { ui.write_max(r.x + 14.0, r.y + 42.0, &law.text, Typeface::TextItalic, 14.0, rgba(INK, 0.72), r.w - 28.0); } });
        }
        if !matches!(self.overlay, Overlay::Death | Overlay::Talk) { self.v_vitals(ui, hud, &l); }
        if !quiet { self.v_boss(ui, hud); }
        if !self.overlay.is_bench() && !matches!(self.overlay, Overlay::Death | Overlay::Talk) { self.v_belt(ui, hud, false); }
        // Wonder: a jar of light, only when it has just changed.
        if self.wonder_age < 5.0 && hud.mode != GameMode::Creative && !quiet { let a = (self.wonder_age / 0.3).min(1.0) * ((5.0 - self.wonder_age) / 0.6).clamp(0.0, 1.0); let jar = Rect::new(l.hotbar.x - 70.0, l.hotbar.y - 12.0, 34.0, 52.0); self.wonder_jar(ui, jar, hud.wonder, a, false); Self::over_world(ui, jar.x - 4.0, jar.y - 26.0, &tmp!("{}", hud.wonder), Typeface::Fell, 18.0, a); }
    }

    /// Health, food, sway, breath as things. Each hides when it is full and has been for a while.
    fn v_vitals(&mut self, ui: &mut Ui, hud: &HudView, l: &layout::HudRects) {
        if hud.mode != GameMode::Survival { return; }
        let hp = hud.hp as f32 / hud.hp_max.max(1) as f32; let food = hud.food as f32 / hud.food_max.max(1) as f32; let bench = self.overlay.is_bench();
        let _ = bench;
        // Ten hearts on the left, ten bites of food on the right, always there and always in the same place.
        for k in 0..10 {
            let y = l.health.y - 11.0; let fill = |v: f32| (v * 10.0 - k as f32).clamp(0.0, 1.0); let dark = rgba(0x1A0C06, 0.62);
            let h = Rect::new(l.health.x - 4.0 + k as f32 * 21.0, y, 19.0, 19.0); let f = fill(hp); let red = mix(rgb(0xE0392B), rgb(0xFFFFFF), self.hp_flash * 0.6);
            heart(ui, h.x, h.y, 2.6, 7, dark, 1.3); if f > 0.05 { heart(ui, h.x, h.y, 2.6, if f >= 0.95 { 7 } else { 4 }, red, 0.0); ui.fill(Rect::new(h.x + 2.6, h.y + 2.6, 2.6, 2.6), 0.0, rgba(0xFFFFFF, 0.55)); }
            if hud.settings.rules.hunger {
                let b = Rect::new(l.hunger.right() - 15.0 - k as f32 * 21.0, y + 1.0, 17.0, 17.0); let f = fill(food); let crust = mix(rgb(0xE0A04A), rgb(0xFFFFFF), self.food_flash * 0.6);
                ui.fill(b.inset(-0.5), 7.0, dark); if f > 0.05 { let w = if f >= 0.95 { 1.0 } else { 0.5 }; let c = b.inset(2.0); ui.fill(Rect::new(c.right() - c.w * w, c.y, c.w * w, c.h), 5.5, crust); ui.fill(Rect::new(c.right() - c.w * w + 2.0, c.y + 2.0, (c.w * w - 4.0).max(1.0), 3.0), 1.5, rgba(0xFFF0C8, 0.6)); }
            }
        }
        // Breath: bubbles in a jar.
        if let Some(b) = hud.breath { let v = (b as f32 / 300.0).clamp(0.0, 1.0); let jar = Rect::new(l.hotbar.x - 60.0, l.hotbar.y + 4.0, 30.0, 40.0); let cream = rgb(CREAM); let pen = Pen::new(InkKind::Ink, 1.3, cream).seed(3).wobble(0.3);
            ui.stroke_path(&pen, &[[jar.x + 4.0, jar.y], [jar.x + 1.0, jar.y + 8.0], [jar.x, jar.bottom() - 5.0], [jar.x + 5.0, jar.bottom()], [jar.right() - 5.0, jar.bottom()], [jar.right(), jar.bottom() - 5.0], [jar.right() - 1.0, jar.y + 8.0], [jar.right() - 4.0, jar.y]]);
            ui.blot(Rect::new(jar.x + 2.0, jar.y + 6.0, jar.w - 4.0, jar.h - 8.0), rgba(0x7FB2D9, 0.28), 0.3, 4);
            for i in 0..(v * 7.0).ceil() as u32 { let t = ui.time() * 0.6 + i as f32 * 0.37; let p = [jar.x + 7.0 + (i % 3) as f32 * 8.0 + (t * 2.0).sin() * 1.2, jar.bottom() - 6.0 - (i / 3) as f32 * 9.0 - (t.fract()) * 3.0]; ui.stroke_circle(&Pen::new(InkKind::Ink, 0.9, cream).seed(i), p, 2.6); } }
        // Sway: a candle that burns down as it is spent.
        if hud.sway_max > 0 && !hud.spells.is_empty() { let v = hud.sway as f32 / hud.sway_max as f32; let a = ui.presence("vit-sway", v < 0.999 || bench);
            if a > 0.01 { let base = [l.spell.x + 54.0, l.spell.bottom() - 4.0]; let h = 8.0 + 30.0 * v.clamp(0.0, 1.0);
                ui.with_alpha(a, |ui| { let body = Rect::new(base[0] - 5.0, base[1] - h, 10.0, h); ui.stuff(body, Stuff::Paper).radius(3.0).tint(rgb(0xF2E7C9)).lift(2.0).thick(1.0).seed(8).draw(); ui.blot(Rect::new(body.x - 3.0, body.bottom() - 3.0, 16.0, 6.0), rgb(0xE9DDBC), 0.3, 3);
                    if v > 0.0 { let f = [base[0], body.y - 6.0 + (ui.time() * 7.0).sin() * 0.5]; ui.light(Rect::new(f[0] - 16.0, f[1] - 16.0, 32.0, 32.0), rgba(0xFFC978, 0.55), 0.98, 2); ui.blot(Rect::new(f[0] - 3.0, f[1] - 6.0, 6.0, 11.0), rgb(0xFFB54A), 0.4, 5); ui.blot(Rect::new(f[0] - 1.4, f[1] - 2.0, 2.8, 5.5), rgb(0xFFF4D0), 0.5, 6); }
                    ui.stroke_line(&Pen::new(InkKind::Ink, 0.9, rgb(0x2B2520)).wobble(0.0), [base[0], body.y], [base[0], body.y - 3.0]); });
                if let Some(sp) = self.spell_now(hud) { Self::over_world(ui, base[0] + 14.0, l.spell.y + 22.0, &sp.name, Typeface::Hand, 16.0, a); } } }
    }

    /// A small chip of what a tool is made of, so a stone pick and a wood pick can be told apart at a glance.
    pub(crate) fn chip(&self, ui: &mut Ui, r: Rect, of: Sym) { if of.is_none() { return; } let t = if self.reg.item_ix.contains_key(&of) { Thing::item(of) } else { Thing::block(of) }; if self.reg.exists(t) { ui.thing(r, t, false); } }

    /// The belt: leather, nine loops, a brass buckle. The chosen loop's strap lifts.
    pub(crate) fn v_belt(&mut self, ui: &mut Ui, hud: &HudView, live: bool) {
        let l = layout::hud(ui.canvas()); let r = l.hotbar; let belt = Rect::new(r.x - 14.0, r.y - 3.0, r.w + 64.0, 54.0);
        ui.stuff(belt, Stuff::Leather).edge(Edge::Stitched).radius(5.0).lift(5.0).thick(3.0).seed(31).draw();
        let b = Rect::new(belt.right() - 40.0, belt.y + 7.0, 30.0, 40.0); ui.stuff(b, Stuff::Brass).radius(7.0).lift(2.5).thick(1.5).seed(4).draw(); ui.stuff(b.inset(7.0), Stuff::Leather).radius(3.0).seed(31).tint(rgb(0xD8C8C0)).draw(); ui.stroke_line(&Pen::new(InkKind::Ink, 2.2, rgb(0x8A6A22)).wobble(0.0), [b.x + 5.0, b.center()[1]], [b.right() - 9.0, b.center()[1]]);
        for i in 0..HOTBAR {
            let sr = Rect::new(r.x + i as f32 * 52.0, r.y, 48.0, 48.0); let st = hud.slots.get(i); let on = hud.selected as usize == i; let view = self.slot_view(st, i as u8, on, (i + 1) as u8);
            let id = ui.id(&tmp!("belt{i}")); let (hovered, clicked, secondary) = if live { let resp = ui.interact_r(id, sr, 6.0); (resp.hovered, resp.clicked, resp.secondary) } else { (false, false, false) };
            let lift = ui.spring(&tmp!("loop{i}"), if on { 1.0 } else if hovered { 0.5 } else { 0.0 }, 0.18, 0.75);
            // the loop behind, the thing, then the strap over it
            ui.blot(Rect::new(sr.x + 7.0, sr.y + 6.0, 34.0, 38.0), rgba(0x1A0C06, 0.4), 0.7, i as u32);
            if view.count > 0 && view.thing.key.is_some() { ui.thing(Rect::new(sr.x + 7.0, sr.y + 4.0 - 5.0 * lift, 34.0, 34.0), view.thing, view.dim); self.chip(ui, Rect::new(sr.x + 3.0, sr.y + 1.0 - 5.0 * lift, 15.0, 15.0), view.of); }
            let strap = Rect::new(sr.x + 3.0, sr.y + 29.0 - 4.0 * lift, 42.0, 11.0); ui.stuff(strap, Stuff::Leather).radius(2.5).tint(mix(rgb(0xD9B9A6), rgb(0xFFE9D6), lift)).lift(1.5 + 3.0 * lift).thick(1.0).seed(40 + i as u32).draw();
            if on { ui.stroke_line(&Pen::new(InkKind::Stitch, 1.3, rgb(0xF0E2C0)).wobble(0.0), [strap.x + 4.0, strap.center()[1]], [strap.right() - 4.0, strap.center()[1]]); }
            if view.count > 1 { let s = tmp!("{}", view.count); ui.with_text_shadow(|ui| ui.write_in(Rect::new(sr.x, sr.y + 1.0 - 4.0 * lift, sr.w - 2.0, 15.0), &s, Typeface::TextBold, 13.5, rgb(CREAM), Align::Right)); }
            if let Some(w) = view.wear { let x0 = sr.x + 8.0; ui.stroke_line(&Pen::new(InkKind::Thread, 1.6, if w > 0.75 { rgb(0xC0392B) } else { rgb(0xD9C9A0) }).wobble(0.0), [x0, sr.bottom() - 4.0], [x0 + 32.0 * (1.0 - w).clamp(0.05, 1.0), sr.bottom() - 4.0]); }
            ui.write_in(Rect::new(sr.x, sr.bottom() - 2.0, sr.w, 12.0), &tmp!("{}", i + 1), Typeface::FellSc, 10.5, rgba(0xE9DFC8, if on { 0.95 } else { 0.5 }), Align::Center);
            if live { if hovered && st.is_some_and(|s| !s.is_empty()) { self.inspect = i as u8; } self.slot_click(ui, hud, i as u8, clicked, secondary); }
        }
        // The name of what is in hand, in a hand, for a moment.
        if !live && self.overlay == Overlay::None && self.sel_age < 1.9 && let Some(s) = hud.slots.get(hud.selected as usize) && !s.is_empty() {
            let a = (self.sel_age / 0.12).min(1.0) * ((1.9f32 - self.sel_age) / 0.4).clamp(0.0, 1.0); let made = if s.material.is_some() { crate::craft_cards::rung(&self.reg, s.material) } else { "" }; let name = if made.is_empty() { tmp!("{}", self.reg.name(s.thing)) } else { tmp!("{} {}", made, self.reg.name(s.thing)) }; let name: &str = &name; let w = ui.face_measure(name, Typeface::Fell, 18.5);
            Self::over_world(ui, (r.center()[0] - w * 0.5).round(), r.y - if hud.mode == GameMode::Survival { 56.0 } else { 36.0 }, name, Typeface::Fell, 18.5, a);
        }
    }

    // ---------- Talk ----------
    pub(crate) fn v_talk(&mut self, ui: &mut Ui, hud: &HudView) {
        let Some(t) = hud.talk.as_ref() else { return }; let open = self.overlay == Overlay::Talk; let c = ui.canvas(); let reg = self.reg.clone();
        let strip = Rect::new(((c.w - 620.0) * 0.5).round(), c.h - 84.0, 620.0, 52.0); let area = Rect::new(strip.x - 20.0, c.h - 230.0, strip.w + 40.0, 220.0);
        // When their words changed, they start writing themselves again.
        let last = t.lines.iter().rev().find(|x| !x.0).map(|x| x.1.as_str()).unwrap_or(""); let sig = last.len() as u32 ^ (t.lines.len() as u32) << 16; if sig != self.talk_sig { self.talk_sig = sig; self.talk_age = 0.0; } self.talk_age += ui.dt();
        let resp = ui.overlay("talk", area, Material::None, open, 0.0, |ui, _| {
            let cream = rgb(CREAM); let mood = mood_of(&t.mood);
            // Their words: paper held up beside their head.
            let mouth = self.talk_anchor.unwrap_or([c.w * 0.5 + 10.0, c.h * 0.4]); let seed = t.who.0.wrapping_mul(31) + 7;
            if let Some(prev) = t.lines.iter().rev().filter(|x| !x.0).nth(1).filter(|p| p.1 != last && !t.thinking) { ui.speech_scrap(&Scrap { text: &prev.1, mood: Mood::Content, progress: 1.0, distance: 0.0, seed: seed + 1, kind: ScrapKind::Overheard, age: 9.0, alpha: 0.72 }, [mouth[0] - 150.0, mouth[1] - 96.0]); }
            if t.thinking { ui.speech_scrap(&Scrap { text: ". . .", mood, progress: ((ui.time() * 1.5).fract() * 1.3).min(1.0), distance: 0.0, seed, kind: ScrapKind::Said, age: 9.0, alpha: 1.0 }, mouth); }
            else if !last.is_empty() { let chars = last.chars().count().max(1) as f32; ui.speech_scrap(&Scrap { text: last, mood, progress: (self.talk_age * 28.0 / chars).min(1.0), distance: 0.0, seed, kind: ScrapKind::Said, age: self.talk_age, alpha: 1.0 }, mouth); }
            // Who, and one plain line about how they stand with you.
            let word = if t.affinity > 60 { "close to you" } else if t.affinity > 20 { "warm to you" } else if t.affinity >= -20 { "neither warm nor cold" } else if t.affinity >= -60 { "wary of you" } else { "wants you gone" };
            let trust = if t.trust > 70 { "and takes your word" } else if t.trust > 35 { "and half believes you" } else { "and doubts what you say" };
            let mut need = 0.0; for ch in t.chips.iter().take(4) { need += (ui.face_measure(ch, Typeface::Text, 15.5) + 48.0).min(210.0) + 10.0; } let up = if need > strip.w - 2.0 { 36.0 } else { 0.0 };
            let about = { let mut s = crate::game::Tmp::new(); for ch in t.job.chars().take(40) { for l in ch.to_lowercase() { let _ = s.try_push(l); } } let _ = write!(s, ", {word} {trust}"); s };
            let (nw, aw) = (ui.face_measure(&t.name, Typeface::Fell, 23.0), ui.face_measure(&about, Typeface::TextItalic, 16.0));
            Self::scrap_under(ui, Rect::new(strip.x - 8.0, strip.y - 107.0 - up, (nw + aw + 40.0).min(strip.w * 0.98), 34.0), seed + 9, 1.0);
            let x = ui.write_max(strip.x + 6.0, strip.y - 105.0 - up, &t.name, Typeface::Fell, 23.0, rgb(INK), 260.0); ui.write_max(strip.x + 14.0 + x, strip.y - 100.0 - up, &about, Typeface::TextItalic, 16.0, rgba(INK, 0.8), strip.w - x - 30.0);
            // What they took from your words: a drawing that fills with ink the more they believe it.
            if let Some((claim, pct)) = t.beliefs.last() {
                let b = Rect::new(strip.right() - 196.0, strip.y - 178.0 - up, 196.0, 62.0); let p = (*pct as f32 / 100.0).clamp(0.0, 1.0);
                ui.with_rot(0.025, b.center(), |ui| { ui.stuff(b, Stuff::Paper).edge(Edge::Torn).lift(3.0).curl(0.6).seed(seed + 3).draw(); let sk = Sketch::of_words(claim, &reg); let pr = Rect::new(b.x + 8.0, b.y + 6.0, 50.0, 50.0);
                    ui.sketch(pr, &sk, &Pen::pencil(1.2).seed(5)); ui.sketch(pr, &sk, &Pen::ink(1.3).seed(5).progress(p));
                    ui.write_wrap(Rect::new(b.x + 64.0, b.y + 7.0, b.w - 72.0, 0.0), claim, Typeface::Hand, 15.5, 18.0, rgba(0x1F3A5F, 0.95), 2, 1.0);
                    ui.write_max(b.x + 64.0, b.bottom() - 21.0, if p > 0.8 { "quite sure of it" } else if p > 0.5 { "mostly believed" } else if p > 0.2 { "half believed" } else { "barely believed" }, Typeface::TextItalic, 13.5, rgba(INK, 0.65), b.w - 70.0); });
            }
            // Loose slips: things you might say.
            let field_id = ui.id("say"); let typing = ui.is_focused(field_id); let mut send: Option<String> = None; let mut x = strip.x + 6.0; let mut row = 0.0f32;
            for (i, ch) in t.chips.iter().take(4).enumerate() {
                let w = (ui.face_measure(ch, Typeface::Text, 15.5) + 48.0).min(210.0); if x + w > strip.right() && x > strip.x + 7.0 { x = strip.x + 26.0; row += 1.0; } let cr = Rect::new(x, strip.y - 48.0 - row * 36.0 + (i % 2) as f32 * 5.0, w, 28.0); x += w + 10.0;
                let id = ui.id(&tmp!("chip{i}")); let r2 = ui.interact_r(id, cr, 4.0); let hv = ui.hover_t(id, r2.hovered);
                ui.with_rot((i as f32 - 1.5) * 0.014, cr.center(), |ui| { ui.stuff(cr, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0 + 2.5 * hv).seed(60 + i as u32).tint(rgb(0xF6EFDD)).draw(); ui.key_cap_at(Rect::new(cr.x + 7.0, cr.y + 5.0, 18.0, 18.0), &tmp!("{}", i + 1)); ui.write_max(cr.x + 32.0, cr.y + 3.5, ch, Typeface::Text, 15.5, rgb(INK), cr.w - 40.0); });
                if r2.hovered { ui.cursor = Cursor::Pointer; }
                if r2.clicked || (!typing && ui.key(UiKey::Digit((i + 1) as u8))) { send = Some(ch.clone()); }
            }
            // Your strip: you write on it by hand.
            ui.with_rot(-0.006, strip.center(), |ui| ui.stuff(strip, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(5.0).curl(0.5).seed(51).draw());
            ui.put(Rect::new(strip.x + 12.0, strip.y + 8.0, 190.0, 36.0)).segmented("", &mut self.talk_mode, &["Say", "Ask", "Tell", "Give"]);
            if self.talk_mode == 3 {
                let held = hud.slots.get(hud.selected as usize).filter(|s| !s.is_empty()); let label = match held { Some(s) => tmp!("Give {}", self.reg.name(s.thing)), None => tmp!("Nothing in hand") };
                ui.enabled_if(held.is_some(), "Hold what you want to give", |ui| { if ui.put(Rect::new(strip.x + 216.0, strip.y + 8.0, 190.0, 36.0)).button(&label, ButtonKind::Normal).clicked { ui.emit(UiAction::Command(Command::Give { to: t.who, slot: hud.selected, count: 1 })); } });
                let mut wx = strip.x + 424.0; for (i, (thing, price)) in t.wares.iter().take(3).enumerate() { let sr = Rect::new(wx, strip.y + 4.0, 44.0, 44.0); ui.thing(sr.inset(4.0), *thing, false); let id = ui.id(&tmp!("ware{i}")); let r2 = ui.interact_r(id, sr, 6.0); if r2.clicked && held.is_some() { ui.emit(UiAction::Command(Command::Trade { with: t.who, offer: hud.selected, count: *price, want: *thing })); } ui.tooltip(&tmp!("Trade {} of what you hold for {}", price, self.reg.name(*thing))); wx += 50.0; }
            } else {
                let hint = ["Say something", "Ask a question", "Tell them something as true"][self.talk_mode.min(2)];
                ui.hand_text = true; let f = ui.put(Rect::new(strip.x + 214.0, strip.y + 8.0, strip.w - 214.0 - 58.0, 36.0)).text_field("say", &mut self.say, hint, 200, false); ui.hand_text = false;
                let go = ui.put(Rect::new(strip.right() - 50.0, strip.y + 10.0, 32.0, 32.0)).icon_button(Icon::ArrowUp, "Say it").clicked;
                if (f.submitted || go) && !self.say.trim().is_empty() { let mut w = self.say.trim().to_owned(); if self.talk_mode == 1 && !w.ends_with('?') { w.push('?'); } send = Some(w); self.say.clear(); }
                if !typing && ui.key(UiKey::Enter) { ui.focus(field_id); }
            }
            if let Some(words) = send { ui.emit(UiAction::Command(Command::Say { to: t.who, words })); ui.sound("voice_mid"); }
            let _ = cream;
        });
        if resp.close { self.close(); }
    }
}

impl Ui {
    /// A speech scrap drawn by the interface itself (Talk, previews). In the world ws-render calls `Scribe::speech_scrap`.
    pub fn speech_scrap(&mut self, s: &Scrap, mouth: [f32; 2]) -> Rect {
        let canvas = self.canvas(); let alpha = self.alpha; let mut scratch = std::mem::take(&mut self.scratch); scratch.clear(); let mut inks = self.inks;
        let r = self.scribe.scrap_into(&Scrap { alpha: s.alpha * alpha, ..*s }, mouth, [canvas.w, canvas.h], &mut inks, &mut |d| scratch.push(d));
        self.inks = inks;
        // The scrap carries its own tilt; put it inside whatever transform is current, and restore it after.
        let outer = self.m;
        for d in scratch.drain(..) { match d { Draw::Transform { m } => { let cur = if m == IDENTITY { outer } else { crate::valley::compose(&outer, &m) }; self.m = cur; } other => self.push(other) } }
        self.m = outer; self.scratch = scratch; r
    }
}
