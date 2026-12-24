//! Pause, death, the map and the moment a gift arrives, in the valley style.
//! Pause is eyes half closed: the world dims at the edges and three boards hang from a beam. Death is the page going dark and
//! the chronicler writing one line. The map is drawn on hide. A gift arrives as ink blooming over everything.
use crate::draw::*;
use crate::game::{tmp, GameUi, Overlay};
use crate::scribe::Typeface;
use crate::sketch::Sketch;
use crate::valley::*;
use crate::valley_book::gift_sketch;
use crate::widgets::*;
use std::fmt::Write;
use ws_types::*;

const NOTE_LIGHT: u32 = 0xEFE7D6;

impl Ui {
    /// A wooden board hanging on two cords from whatever is above it. Carved words; it swings a little toward the pointer.
    pub(crate) fn hanging_board(&mut self, r: Rect, label: &str, size: f32, seed: u32) -> Response {
        let id = self.id(label); let resp = self.interact_r(id, r, 4.0); let on = resp.hovered || (resp.focused && self.input_kind() != InputKind::Mouse); let t = self.hover_t(id, on);
        let swing = (crate::soft::hash2(seed as i32, 3, 9) - 0.5) * 0.024 + 0.014 * t; let cord = Pen::new(InkKind::Thread, 1.8, rgb(0x9A8262)).seed(seed).wobble(0.0);
        self.stroke_line(&cord, [r.x + 22.0, r.y - 16.0], [r.x + 22.0, r.y + 4.0]); self.stroke_line(&cord, [r.right() - 22.0, r.y - 16.0], [r.right() - 22.0, r.y + 4.0]);
        self.with_rot(swing, [r.center()[0], r.y - 14.0], |ui| {
            ui.stuff(r, Stuff::Wood).radius(3.0).lift(5.0 + 5.0 * t).thick(4.0).seed(seed).tint(mix(rgb(0xE6DACA), rgb(0xFFFFFF), t)).draw();
            for x in [r.x + 22.0, r.right() - 22.0] { ui.blot(Rect::new(x - 3.0, r.y + 5.0, 6.0, 6.0), rgba(0x1A120A, 0.8), 0.3, seed); }
            let w = ui.face_measure(label, Typeface::Fell, size); ui.carve(r.center()[0] - w * 0.5, r.y + (r.h - size * 1.2) * 0.5, label, Typeface::Fell, size, mix(rgb(0x4A3524), rgb(0x24170C), t), rgba(0xFFF3D6, 0.5));
        });
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Menu item", label, ""); resp
    }
}

impl GameUi {
    // ---------- Pause ----------
    pub(crate) fn v_pause(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView, app: &AppSettings) {
        let open = self.overlay == Overlay::Pause; let p = ui.presence("pause", open); if p <= 0.002 && !open { return; }
        let mut next = None;
        ui.layer(Layer::Sheet, |ui| ui.with_alpha(p, |ui| {
            let c = ui.canvas();
            // Eyes half closed.
            // Two lids: the view narrows to an eye. Smooth, no grain.
            let open_h = c.h * (1.9 - 0.86 * p); ui.vignette_in(Rect::new(-c.w * 0.26, (c.h - open_h) * 0.5, c.w * 1.52, open_h), rgba(0x080504, 0.95), 0.6, 0.9); ui.vignette(rgba(0x0C0806, 0.55), 0.3, 1.1);
            let cx = (c.w * 0.5).round(); let bw = 330.0; let x = cx - bw * 0.5; let drop = (1.0 - p) * -26.0; let top = (c.h * 0.5 - 196.0).max(96.0) + drop;
            // The beam they hang from, and where you are.
            let beam = Rect::new(x - 46.0, top, bw + 92.0, 30.0); ui.stuff(beam, Stuff::Wood).radius(4.0).lift(8.0).thick(6.0).seed(91).tint(rgb(0xCDBFA8)).draw();
            let name = if app.last_world.is_empty() { "Paused" } else { app.last_world.as_str() }; let active = hud.laws.iter().filter(|l| l.status == LawStatus::Active || l.status == LawStatus::Locked).count();
            ui.with_text_shadow(|ui| { ui.write_in(Rect::new(cx - 300.0, top - 64.0, 600.0, 40.0), name, Typeface::Fell, 34.0, rgb(CREAM), Align::Center); });
            let line = tmp!("Day {}. {} law{}. Nothing moves while you rest.", snap.sky.day + 1, active, if active == 1 { "" } else { "s" }); let lw = ui.face_measure(&line, Typeface::Note, 23.0);
            ui.with_text_shadow(|ui| { ui.hand(cx - lw * 0.5, top - 28.0, &line, Typeface::Note, 23.0, rgba(NOTE_LIGHT, 0.95), 1.0, 4); });
            ui.push_id("pause", |ui| {
                ui.focus_default(ui.id("Resume"));
                let mut y = top + 46.0;
                for (i, (label, o)) in [("Resume", Overlay::None), ("World Options", Overlay::Options), ("Save and quit", Overlay::Death)].iter().enumerate() {
                    if ui.hanging_board(Rect::new(x, y, bw, 62.0), label, 29.0, 20 + i as u32).clicked { if *o == Overlay::Death { ui.emit(UiAction::SaveAndQuit); next = Some(Overlay::None); } else { next = Some(*o); } }
                    y += 78.0;
                }
                // The small things, on paper tags tied below.
                let tags = [("How to Play", 0u8), ("History", 1), ("Map", 2), ("Settings", 3), ("Fork", 4), ("Export", 5)]; let tw = 94.0; let gap = 8.0; let total = tags.len() as f32 * tw + (tags.len() - 1) as f32 * gap; let mut tx = cx - total * 0.5; let ty = y + 4.0;
                for (label, k) in tags {
                    ui.stroke_line(&Pen::new(InkKind::Thread, 1.0, rgba(0x9A8262, 0.9)).wobble(0.0), [tx + tw * 0.5, ty - 22.0], [tx + tw * 0.5, ty + 2.0]);
                    if ui.put(Rect::new(tx, ty, tw, 34.0)).button(label, ButtonKind::Normal).clicked { match k { 0 => self.guide.open_help(crate::guide::GuidePage::Ideas), 1 => next = Some(Overlay::History), 2 => next = Some(Overlay::Map), 3 => next = Some(Overlay::Settings),
                        4 => { ui.emit(UiAction::ForkWorld(app.last_world.clone())); ui.toast("A copy of this world was made", ToastKind::Good); } _ => ui.emit(UiAction::ExportWorld(app.last_world.clone())) } }
                    tx += tw + gap;
                }
            });
            if open && ui.key(UiKey::Escape) { next = Some(Overlay::None); }
        }));
        match next { Some(Overlay::None) => { self.close(); ui.emit(UiAction::Resume); } Some(o) => self.open(o), None => {} }
    }

    // ---------- Death ----------
    pub(crate) fn v_death(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        let open = self.overlay == Overlay::Death; let p = ui.presence("death", open); if p <= 0.002 && !open { return; } let mut act = 0;
        let age = if open { ui.spring("death-age", 1.0, 2.6, 1.0) } else { ui.spring("death-age", 0.0, 0.2, 1.0) }; let still = ui.a11y().reduce_motion;
        ui.layer(Layer::Sheet, |ui| ui.with_alpha(p, |ui| {
            let c = ui.canvas();
            // The page goes dark from its edges.
            ui.fill(c, 0.0, rgba(0x0A0706, 0.5)); ui.vignette(rgba(0x050302, 0.98), 0.02 + 0.1 * (1.0 - age), 0.72); ui.vignette(rgba(0x050302, 0.9), 0.3, 1.0);
            let cx = (c.w * 0.5).round(); let cy = (c.h * 0.5).round();
            // One line, in the chronicler's hand.
            let cause = hud.history.iter().rev().take(12).find(|e| e.kind == EntryKind::Death && (e.cause.actor_id == EntityId::PLAYER || e.title.to_lowercase().contains("you"))).map(|e| if e.cause.line.is_empty() { e.title.as_str() } else { e.cause.line.as_str() }).unwrap_or(if self.death_line.is_empty() { "The valley goes on without you, for a moment." } else { &self.death_line });
            let line = tmp!("Day {}. You died. {}", snap.sky.day + 1, cause); let prog = if still { 1.0 } else { (age * 1.5).min(1.0) };
            ui.with_rot(-0.012, [cx, cy - 40.0], |ui| { let w = 620.0f32.min(c.w - 80.0); let h = ui.face_wrap_height(&line, Typeface::Note, 38.0, 42.0, w); ui.write_wrap(Rect::new(cx - w * 0.5, cy - 44.0 - h * 0.5, w, 0.0), &line, Typeface::Note, 38.0, 42.0, rgb(NOTE_LIGHT), 4, prog); });
            let after = ((age - 0.62) / 0.3).clamp(0.0, 1.0); let after = if still { 1.0 } else { after };
            ui.with_alpha(after, |ui| {
                let note = if hud.settings.rules.keep_inventory { "You keep everything you carried." } else { "Your pack waits in a cairn where you fell. The belt stays with you." };
                ui.write_in(Rect::new(cx - 300.0, cy + 46.0, 600.0, 22.0), note, Typeface::TextItalic, 16.5, rgba(NOTE_LIGHT, 0.78), Align::Center);
                ui.push_id("death", |ui| { ui.focus_default(ui.id("Wake"));
                    if ui.put(Rect::new(cx - 228.0, cy + 92.0, 220.0, 40.0)).button("Read what happened", ButtonKind::Normal).clicked { act = 2; }
                    if ui.put(Rect::new(cx + 8.0, cy + 92.0, 160.0, 40.0)).button("Wake", ButtonKind::Primary).clicked { act = 1; } });
            });
        }));
        // One key wakes you, also when the hand was on the mouse and no button has the focus.
        if open && act == 0 && age > 0.62 && ui.key(UiKey::Enter) { act = 1; }
        if act == 1 { ui.emit(UiAction::Command(Command::Respawn)); self.close(); } else if act == 2 { self.overlay = Overlay::History; }
    }

    // ---------- Map: ink on hide ----------
    pub(crate) fn v_map(&mut self, ui: &mut Ui, snap: &Snapshot, hud: &HudView) {
        let open = self.overlay == Overlay::Map; let r = crate::game::layout::book(ui.canvas());
        let resp = ui.overlay("map", r.inset(-10.0), Material::None, open, 0.4, |ui, _| ui.with_rot(0.012, r.center(), |ui| {
            let ink = rgb(0x33241A); let reg = self.reg.clone();
            ui.stuff(r, Stuff::Hide).edge(Edge::Torn).radius(54.0).lift(12.0).thick(2.5).curl(0.8).seed(77).draw();
            for (px, py) in [(r.x + 30.0, r.y + 24.0), (r.right() - 30.0, r.y + 22.0), (r.x + 28.0, r.bottom() - 24.0), (r.right() - 32.0, r.bottom() - 26.0)] { ui.vp_pin([px, py]); }
            let m = Rect::new(r.x + 40.0, r.y + 36.0, r.h - 72.0, r.h - 72.0); let side = Rect::new(m.right() + 36.0, r.y + 44.0, r.right() - m.right() - 84.0, r.h - 88.0);
            if ui.put(Rect::new(r.right() - 62.0, r.y + 26.0, 28.0, 28.0)).icon_button(crate::icons::Icon::Close, "Close").clicked { self.close(); }
            let metres = [128.0, 512.0, 2048.0][self.map_zoom.min(2)]; let k = m.w / metres; let p = snap.player.pos; let c = m.center(); let at = |x: f32, z: f32| [c[0] + (x - p.x) * k, c[1] + (z - p.z) * k];
            ui.stroke_rect(&Pen::new(InkKind::Ink, 1.5, ink).seed(5).wobble(0.5), m); ui.stroke_rect(&Pen::new(InkKind::Ink, 0.7, fade(ink, 0.7)).seed(6).wobble(0.4), m.inset(-4.0));
            ui.clip(m.inset(1.0), |ui| {
                if let Some((img, centre, across)) = self.map_image { let s = across * k; let o = at(centre[0], centre[1]); ui.with_alpha(0.86, |ui| ui.image(Rect::new(o[0] - s * 0.5, o[1] - s * 0.5, s, s), img, 0.0)); }
                // Ruled in pencil: 32 m up close, 128 m regions further out.
                let step = if metres <= 128.0 { 32.0 } else if metres <= 512.0 { 128.0 } else { 512.0 }; let (x0, z0) = (((p.x - metres * 0.5) / step).floor() * step, ((p.z - metres * 0.5) / step).floor() * step); let n = (metres / step) as i32 + 2;
                for i in 0..n { let a = at(x0 + i as f32 * step, z0 + i as f32 * step); let pen = Pen::new(InkKind::Pencil, 0.8, rgba(0x33241A, 0.3)).seed(i as u32).wobble(0.15); ui.stroke_line(&pen, [a[0], m.y], [a[0], m.bottom()]); ui.stroke_line(&pen, [m.x, a[1]], [m.right(), a[1]]); }
                // Where laws hold: a ring of red ink.
                for (i, l) in hud.laws.iter().filter(|l| l.status != LawStatus::Reverted).take(32).enumerate() {
                    let pen = Pen::new(InkKind::Ink, 1.2, rgba(RED_INK, 0.85)).seed(i as u32 + 3).wobble(0.6);
                    match l.scope { LawScope::Sphere { center, r } => { let o = at(center.x as f32, center.z as f32); ui.stroke_circle(&pen, o, (r as f32 * k).max(5.0)); }
                        LawScope::Region(rg) => { let (cx, cz) = rg.center(); let o = at(cx as f32 - 64.0, cz as f32 - 64.0); ui.stroke_rect(&pen, Rect::new(o[0], o[1], 128.0 * k, 128.0 * k)); } LawScope::World => {} }
                }
                // Where things happened: a small drawing of what it was.
                for (i, e) in hud.history.iter().rev().take(60).enumerate() { if e.cause.at == BlockPos::default() { continue; } let o = at(e.cause.at.x as f32, e.cause.at.z as f32); if !m.inset(8.0).contains(o) { continue; }
                    let sk = match e.cause.thing { Some(t) if reg.exists(t) => Sketch::of_thing(t, &reg), _ => Sketch::of_words(&e.title, &reg) };
                    if matches!(sk, Sketch::Unknown) { let pen = Pen::ink(1.2).color(ink).seed(i as u32); ui.stroke_line(&pen, [o[0] - 4.0, o[1] - 4.0], [o[0] + 4.0, o[1] + 4.0]); ui.stroke_line(&pen, [o[0] + 4.0, o[1] - 4.0], [o[0] - 4.0, o[1] + 4.0]); } else { ui.sketch(Rect::new(o[0] - 11.0, o[1] - 11.0, 22.0, 22.0), &sk, &Pen::ink(0.9).color(ink).seed(i as u32)); } }
                for e in snap.ents.iter().take(300) { let o = at(e.pos.x, e.pos.z); if !m.contains(o) { continue; } match e.kind { EntKind::Villager => ui.blot(Rect::new(o[0] - 2.6, o[1] - 2.6, 5.2, 5.2), ink, 0.25, 1), EntKind::Creature => ui.blot(Rect::new(o[0] - 1.4, o[1] - 1.4, 2.8, 2.8), fade(ink, 0.6), 0.3, 2), _ => {} } }
                // You: a brass pin, and a red line the way you face.
                let (dx, dz) = (self.yaw.sin(), -self.yaw.cos()); ui.stroke_line(&Pen::new(InkKind::Ink, 1.6, rgb(RED_INK)).wobble(0.2), [c[0] + dx * 7.0, c[1] + dz * 7.0], [c[0] + dx * 24.0, c[1] + dz * 24.0]); ui.vp_pin(c);
            });
            // North, and how far.
            let n = [m.right() - 26.0, m.y + 34.0]; let pen = Pen::ink(1.2).color(ink); ui.stroke_line(&pen, [n[0], n[1] + 14.0], [n[0], n[1] - 14.0]); ui.stroke_path(&pen, &[[n[0] - 5.0, n[1] - 6.0], [n[0], n[1] - 15.0], [n[0] + 5.0, n[1] - 6.0]]); ui.stroke_line(&pen, [n[0] - 8.0, n[1]], [n[0] + 8.0, n[1]]); ui.write(n[0] - 5.0, n[1] - 36.0, "N", Typeface::Fell, 15.0, ink);
            let bar = [m.x + 16.0, m.bottom() - 16.0]; ui.stroke_line(&pen, bar, [bar[0] + m.w / 4.0, bar[1]]); ui.stroke_line(&pen, [bar[0], bar[1] - 4.0], [bar[0], bar[1] + 4.0]); ui.stroke_line(&pen, [bar[0] + m.w / 4.0, bar[1] - 4.0], [bar[0] + m.w / 4.0, bar[1] + 4.0]);
            ui.hand(bar[0] + 4.0, bar[1] - 24.0, &tmp!("{} paces", (metres / 4.0) as u32), Typeface::Note, 19.0, ink, 1.0, 2);
            // The legend, written straight onto the hide.
            ui.write(side.x, side.y - 8.0, "The valley", Typeface::Fell, 30.0, ink);
            ui.hand(side.x + 2.0, side.y + 26.0, &tmp!("{}. {}, {}, {}.", if hud.biome.is_empty() { "Unknown land" } else { hud.biome.as_str() }, hud.pos.x, hud.pos.y, hud.pos.z), Typeface::Note, 20.0, fade(ink, 0.9), 1.0, 3);
            let old = ui.th; ui.th.ink1 = ink; ui.th.ink2 = fade(ink, 0.8);
            ui.put(Rect::new(side.x - 4.0, side.y + 58.0, side.w.min(250.0), 34.0)).segmented("", &mut self.map_zoom, &["Near", "Far", "Region"]);
            let mut y = side.y + 106.0;
            let rows: [(&str, u8); 4] = [("you", 0), ("people", 1), ("where a law holds", 2), ("where something changed", 3)];
            for (label, kind) in rows { let o = [side.x + 10.0, y + 11.0];
                match kind { 0 => ui.vp_pin(o), 1 => ui.blot(Rect::new(o[0] - 2.6, o[1] - 2.6, 5.2, 5.2), ink, 0.25, 1), 2 => ui.stroke_circle(&Pen::new(InkKind::Ink, 1.2, rgb(RED_INK)).wobble(0.5), o, 6.0), _ => { let pen = Pen::ink(1.2).color(ink); ui.stroke_line(&pen, [o[0] - 4.0, o[1] - 4.0], [o[0] + 4.0, o[1] + 4.0]); ui.stroke_line(&pen, [o[0] + 4.0, o[1] - 4.0], [o[0] - 4.0, o[1] + 4.0]); } }
                ui.hand(side.x + 28.0, y, label, Typeface::Note, 20.0, ink, 1.0, kind as u32 + 5); y += 24.0; }
            y += 14.0; ui.write(side.x, y, "Nearest changes", Typeface::FellSc, 14.0, fade(ink, 0.8)); y += 24.0;
            let mut near: arrayvec::ArrayVec<(f32, usize), 4> = arrayvec::ArrayVec::new();
            for (i, e) in hud.history.iter().enumerate().rev().take(400) { if e.cause.at == BlockPos::default() { continue; } let d = ((e.cause.at.x as f32 - p.x).powi(2) + (e.cause.at.z as f32 - p.z).powi(2)).sqrt(); let at = near.iter().position(|x| d < x.0).unwrap_or(near.len()); if at < 4 { if near.is_full() { near.pop(); } near.insert(at, (d, i)); } }
            if near.is_empty() { ui.hand(side.x, y, "Nothing has left a mark yet.", Typeface::Note, 20.0, fade(ink, 0.8), 1.0, 9); }
            let mut go = None;
            for (d, i) in near.iter() { let e = &hud.history[*i]; let row = Rect::new(side.x - 4.0, y, side.w, 26.0); let id = ui.id(&tmp!("near{}", e.id.0)); let resp = ui.interact_r(id, row, 3.0); let hv = ui.hover_t(id, resp.hovered);
                ui.write_max(row.x + 4.0, row.y + 2.0, &e.title, Typeface::Text, 16.5, ink, row.w - 84.0); ui.write_in(Rect::new(row.right() - 76.0, row.y + 1.0, 72.0, 22.0), &tmp!("{} paces", *d as u32), Typeface::Note, 18.0, fade(ink, 0.85), Align::Right);
                if hv > 0.02 { ui.stroke_line(&Pen::ink(1.0).color(fade(ink, hv)).wobble(0.4).seed(*i as u32), [row.x + 4.0, row.bottom() - 2.0], [row.right() - 4.0, row.bottom() - 2.0]); }
                if resp.hovered { ui.cursor = Cursor::Pointer; }
                if resp.clicked { go = Some(e.id); } y += 28.0; }
            ui.th = old;
            if let Some(id) = go { self.book_sel = id; self.book_law = LawId(0); self.book_tab = 0; self.overlay = Overlay::History; }
        }));
        if resp.close { self.close(); }
    }

    // ---------- A gift arrives ----------
    /// Ink blooms over the whole view, the gift draws itself in gold, and it is gone again in a few seconds. Any key or click ends it.
    pub(crate) fn v_bloom(&mut self, ui: &mut Ui, hud: &HudView) {
        let Some((gift, level, age)) = self.bloom else { return };
        if age < 0.02 { ui.sound("gift"); }
        let still = ui.a11y().reduce_motion; let c = ui.canvas(); let fade_out = ((5.6 - age) / 0.7).clamp(0.0, 1.0); let grow = if still { 1.0 } else { 1.0 - (1.0 - (age / 0.9).min(1.0)).powi(3) }; let a_in = if still { (age / 0.3).min(1.0) } else { 1.0 };
        let skip = age > 0.35 && (ui.input().pressed[0] || ui.key(UiKey::Escape) || ui.key(UiKey::Enter) || ui.key(UiKey::Space));
        ui.layer(Layer::Popup, |ui| ui.with_alpha(fade_out * a_in, |ui| {
            let cx = c.w * 0.5; let cy = c.h * 0.5; let reach = (c.w * c.w + c.h * c.h).sqrt() * 0.62 * grow; let ink = rgb(0x100C0A);
            // The bloom: one wet blot, and smaller ones running ahead of its edge.
            for s in 0..3u32 { let k = 1.0 - 0.07 * s as f32; ui.blot(Rect::new(cx - reach * k, cy - reach * k, reach * 2.0 * k, reach * 2.0 * k), ink, 0.1 + 0.05 * s as f32, 7 + s * 5); }
            if !still { for i in 0..14u32 { let a = i as f32 * 0.449 * std::f32::consts::TAU; let d = reach * (0.86 + 0.2 * crate::soft::hash2(i as i32, 4, 2)); let s = (18.0 + 90.0 * crate::soft::hash2(i as i32, 9, 3)) * (1.2 - grow * 0.4); ui.blot(Rect::new(cx + a.cos() * d - s, cy + a.sin() * d * 0.8 - s, s * 2.0, s * 2.0), ink, 0.2, i + 11); } }
            if grow > 0.98 { ui.fill(c, 0.0, ink); }
            let t = ((age - 0.5) / 1.5).clamp(0.0, 1.0); let reg = self.reg.clone();
            // Light behind it, then the drawing, in gold.
            ui.light(Rect::new(cx - 260.0, cy - 250.0, 520.0, 420.0), rgba(0xFFC66B, 0.16 * t), 0.98, 3);
            let sk = gift_sketch(gift, &reg); ui.sketch(Rect::new(cx - 105.0, cy - 210.0, 210.0, 200.0), &sk, &Pen::new(InkKind::Gold, 2.4, rgb(GOLD)).seed(5).progress(if still { 1.0 } else { t }));
            let words = ((age - 1.4) / 0.6).clamp(0.0, 1.0); let words = if still { 1.0 } else { words };
            ui.with_alpha(words, |ui| {
                let title = if level <= 1 { tmp!("{}", gift.label()) } else { tmp!("{}, deeper", gift.label()) };
                ui.write_in(Rect::new(cx - 400.0, cy + 14.0, 800.0, 60.0), &title, Typeface::Fell, 48.0, rgb(CREAM), Align::Center);
                let can = hud.gifts.iter().find(|v| v.gift == gift).map(|v| v.can.as_str()).unwrap_or("");
                if !can.is_empty() { let w = 560.0f32.min(c.w - 80.0); let tw = ui.face_measure(can, Typeface::TextItalic, 19.0); if tw <= w { ui.write_in(Rect::new(cx - w * 0.5, cy + 78.0, w, 26.0), can, Typeface::TextItalic, 19.0, rgba(CREAM, 0.9), Align::Center); } else { ui.write_wrap(Rect::new(cx - w * 0.5, cy + 78.0, w, 0.0), can, Typeface::TextItalic, 19.0, 24.0, rgba(CREAM, 0.9), 3, 1.0); } }
            });
            let last = ((age - 2.3) / 1.2).clamp(0.0, 1.0); let last = if still { 1.0 } else { last };
            let note = match gift { Gift::Joining => "You can put things together now. I will need more pages.", Gift::Imagining => "You said it and it was. I wrote that down twice.", Gift::Kinship => "They stopped running from you. Noted.", Gift::Spellcraft => "You know a word that does something. Be careful with it.",
                Gift::Raising => "They would build beside you now.", Gift::Lightness => "The ground has less hold on you. I saw.", Gift::Weathering => "The sky listens. A little.", Gift::Voice => "They believe you sooner. Mind what you say.", Gift::Lawspeaking => "What you write, the world keeps. So will I." };
            let nw = ui.face_measure(note, Typeface::Note, 26.0); ui.with_rot(-0.015, [cx, cy + 160.0], |ui| { ui.write_wrap(Rect::new(cx - nw * 0.5, cy + 146.0, nw + 8.0, 0.0), note, Typeface::Note, 26.0, 30.0, rgba(NOTE_LIGHT, 0.92), 1, last); });
            if age > 2.6 { ui.write_in(Rect::new(cx - 200.0, c.h - 54.0, 400.0, 20.0), "any key", Typeface::FellSc, 13.0, rgba(CREAM, 0.4), Align::Center); }
        }));
        if skip && let Some(b) = &mut self.bloom && b.2 < 5.0 { b.2 = 5.0; }
    }
}
