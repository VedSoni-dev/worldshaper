//! How every control of the kit is drawn in the valley style: the same behaviour as `controls.rs`, as objects.
//! Button = a stamped paper tag that presses in. Toggle = a wooden peg. Slider = a bead on a cord. Choice = a word with an
//! ink ring. Text field = a ruled line. Slot = a stitched pocket. Key = a small wooden key. (docs/ART_UI.md "Controls")
use crate::draw::*;
use crate::icons::Icon;
use crate::scribe::Typeface;
use crate::valley::*;
use crate::widgets::*;

fn h01(i: u32, k: u32) -> f32 { crate::soft::hash2(i as i32, k as i32, 91) }
pub(crate) fn seed_of(id: Id) -> u32 { (id.0 as u32) ^ (id.0 >> 32) as u32 }

impl Ui {
    /// A paper tag with a word stamped on it. It lifts under the pointer and presses into the page when pushed.
    pub(crate) fn vp_tag(&mut self, r: Rect, label: &str, icon: Option<Icon>, kind: ButtonKind, hv: f32, ps: f32, seed: u32) {
        let ps = ps.clamp(0.0, 1.0); let ink = rgb(INK); let red = rgb(RED_INK);
        if kind == ButtonKind::Quiet {
            let c = mix(self.th.ink2, self.th.ink1, hv); let w = self.face_measure(label, Typeface::Fell, 18.0) + if icon.is_some() { 22.0 } else { 0.0 }; let x = r.x + ((r.w - w) * 0.5).round();
            if let Some(i) = icon { self.icon(Rect::new(x, r.y + (r.h - 16.0) * 0.5, 16.0, 16.0), i, c); }
            self.write_in(Rect::new(x + if icon.is_some() { 22.0 } else { 0.0 }, r.y, r.w, r.h).intersect(r.inset_xy(-40.0, 0.0)), label, Typeface::Fell, 18.0, c, Align::Left);
            if hv > 0.05 { self.stroke_path(&Pen::pencil(1.1).seed(seed).progress(hv), &[[x, r.bottom() - 6.0], [x + w * 0.5, r.bottom() - 5.0], [x + w, r.bottom() - 6.5]]); }
            return;
        }
        let rot = (h01(seed, 1) - 0.5) * 0.028; let tag = r.inset_xy(1.0, 3.0).offset(0.5 * ps, 1.2 * ps);
        let tint = match kind { ButtonKind::Primary => rgb(0xFBF4E2), ButtonKind::Danger => rgb(0xF6E3DA), _ => rgb(0xF4EBD6) };
        self.with_rot(rot, tag.center(), |ui| {
            ui.stuff(tag, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).radius(1.5).lift(2.4 + 2.0 * hv - 2.2 * ps).tint(tint).seed(seed).draw();
            let fg = match kind { ButtonKind::Primary | ButtonKind::Danger => red, _ => ink };
            let tw = ui.face_measure(label, Typeface::Fell, 18.0).min(tag.w - 18.0); let cw = tw + if icon.is_some() { 22.0 } else { 0.0 }; let mut x = tag.x + ((tag.w - cw) * 0.5).round();
            if let Some(i) = icon { ui.icon(Rect::new(x, tag.y + (tag.h - 16.0) * 0.5, 16.0, 16.0), i, fg); x += 22.0; }
            ui.write_in(Rect::new(x, tag.y - 1.0, (tag.right() - 8.0 - x).max(0.0), tag.h), label, Typeface::Fell, 18.0, fg, Align::Left);
            // The stamp frame of the one that matters.
            if kind == ButtonKind::Primary { ui.stroke_rect(&Pen::new(InkKind::Ink, 1.1, red).seed(seed).wobble(0.4), tag.inset_xy(7.0, 4.0)); }
            if kind == ButtonKind::Danger { let y = tag.bottom() - 6.0; ui.stroke_path(&Pen::new(InkKind::Ink, 1.0, red).seed(seed), &[[x, y], [x + tw * 0.3, y + 1.5], [x + tw * 0.6, y - 1.0], [x + tw, y + 0.5]]); }
        });
    }
    pub(crate) fn vp_icon_button(&mut self, r: Rect, icon: Icon, hv: f32, ps: f32, seed: u32) {
        let c = mix(self.th.ink2, self.th.ink1, hv); let k = 1.0 - 0.08 * ps.clamp(0.0, 1.0); self.icon(r.centered(19.0 * k, 19.0 * k), icon, c);
        if hv > 0.05 { self.stroke_ellipse(&Pen::pencil(1.0).seed(seed).progress(hv), r.inset(2.0)); }
    }
    /// Hold to confirm: the word is underlined in red, slowly, and the tag gives way when the line is finished.
    pub(crate) fn vp_hold(&mut self, r: Rect, label: &str, kind: ButtonKind, hv: f32, t: f32, seed: u32) {
        self.vp_tag(r, label, None, if kind == ButtonKind::Primary { ButtonKind::Normal } else { kind }, hv, t * 0.6, seed);
        if t > 0.0 { let y = r.bottom() - 7.0; let pen = Pen::new(InkKind::Ink, 2.0, rgb(RED_INK)).seed(seed + 3).progress(t.min(1.0)); self.stroke_path(&pen, &[[r.x + 10.0, y], [r.x + r.w * 0.35, y + 1.5], [r.x + r.w * 0.7, y - 1.0], [r.right() - 10.0, y + 0.5]]); }
    }
    /// A board hanging from two cords, the word cut into it. The one you point at swings forward.
    pub(crate) fn vp_board(&mut self, r: Rect, label: &str, t: f32, seed: u32) {
        let b = Rect::new(r.x - 8.0, r.y + 4.0, (self.face_measure(label, Typeface::Fell, 25.0) + 44.0).max(150.0).min(r.w + 16.0), r.h - 8.0); let swing = (h01(seed, 2) - 0.5) * 0.03 - 0.012 * t;
        let cord = Pen::new(InkKind::Thread, 1.6, rgb(0x8B7355)).seed(seed).wobble(0.0);
        self.stroke_line(&cord, [b.x + 16.0, b.y - 10.0], [b.x + 14.0, b.y + 3.0]); self.stroke_line(&cord, [b.right() - 16.0, b.y - 10.0], [b.right() - 14.0, b.y + 3.0]);
        self.with_rot(swing, [b.center()[0], b.y - 8.0], |ui| {
            ui.stuff(b.offset(4.0 * t, 0.0), Stuff::Wood).radius(3.0).lift(4.0 + 5.0 * t).thick(3.5).seed(seed).tint(mix(rgb(0xE9DFCF), rgb(0xFFFFFF), t)).draw();
            ui.carve(b.x + 20.0 + 4.0 * t, b.y + (b.h - 30.0) * 0.5 - 1.0, label, Typeface::Fell, 25.0, mix(rgb(0x4A3524), rgb(0x2A1C10), t), rgba(0xFFF3D6, 0.5));
        });
    }
    /// A peg in a strip of wood with two holes: left is off, right is on.
    pub(crate) fn vp_peg(&mut self, sw: Rect, t: f32, hv: f32, seed: u32) {
        let t = t.clamp(-0.05, 1.05); let plate = sw.inset_xy(-2.0, 1.0); self.stuff(plate, Stuff::Wood).radius(5.0).lift(1.5).thick(1.5).seed(seed).draw();
        let (lx, rx, cy) = (plate.x + 12.0, plate.right() - 12.0, plate.center()[1]);
        for x in [lx, rx] { self.blot(Rect::new(x - 5.0, cy - 5.0, 10.0, 10.0), rgba(0x24160C, 0.8), 0.25, seed); }
        let x = lx + (rx - lx) * t; let col = mix(rgb(0xC9B38A), rgb(WAX), t.clamp(0.0, 1.0)); self.seal([x, cy - 0.5], 7.0 + 0.6 * hv, col, 3, 0.0);
    }
    /// A bead on a cord.
    pub(crate) fn vp_bead(&mut self, track: Rect, x: f32, hv: f32, ps: f32, seed: u32) {
        let y = track.y + 2.0; let cord = Pen::new(InkKind::Thread, 2.0, rgb(0x8B7355)).seed(seed).wobble(0.0);
        self.stroke_path(&cord, &[[track.x - 4.0, y], [track.x + track.w * 0.5, y + 1.2], [track.right() + 4.0, y]]);
        for kx in [track.x - 5.0, track.right() + 5.0] { self.stroke_line(&Pen::ink(1.6).wobble(0.0), [kx, y - 4.0], [kx, y + 4.0]); }
        let sag = 1.2 * (1.0 - ((x - track.x) / track.w.max(1.0) * 2.0 - 1.0).powi(2)); self.seal([x, y + sag], 8.0 + 0.8 * hv + 1.0 * ps.clamp(0.0, 1.0), rgb(WAX), 7, 0.0);
    }
    /// The ring a hand draws round the chosen word.
    pub(crate) fn vp_choice_ring(&mut self, r: Rect, seed: u32) { self.stroke_ellipse(&Pen::new(InkKind::Ink, 1.3, rgb(RED_INK)).seed(seed).wobble(0.6), r); }
    /// A slip of paper with a word on it (chips, loose suggestions). Chosen ones are ticked in red.
    pub(crate) fn vp_slip(&mut self, r: Rect, label: &str, icon: Option<Icon>, selected: bool, hv: f32, ps: f32, seed: u32) {
        let rot = (h01(seed, 3) - 0.5) * 0.05; let ink = if selected { rgb(INK) } else { mix(self.th.ink2, self.th.ink1, hv) };
        self.with_rot(rot, r.center(), |ui| {
            ui.stuff(r.offset(0.0, 0.8 * ps.clamp(0.0, 1.0)), Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(1.6 + 1.6 * hv - 1.2 * ps.clamp(0.0, 1.0)).seed(seed).tint(if selected { rgb(0xFBF4E2) } else { rgb(0xEFE6D4) }).draw();
            let mut x = r.x + 11.0; if let Some(i) = icon { ui.icon(Rect::new(x - 2.0, r.y + (r.h - 15.0) * 0.5, 15.0, 15.0), i, if selected { rgb(RED_INK) } else { ink }); x += 19.0; }
            ui.write_in(Rect::new(x, r.y - 1.0, r.right() - 8.0 - x, r.h), label, Typeface::Text, 15.5, ink, Align::Left);
            if selected && icon.is_none() { let y = r.bottom() - 5.0; ui.stroke_path(&Pen::new(InkKind::Ink, 1.1, rgb(RED_INK)).seed(seed), &[[x, y], [(x + r.right() - 10.0) * 0.5, y + 1.2], [r.right() - 10.0, y - 0.6]]); }
        });
    }
    /// A ruled line to write on (one line per text line).
    pub(crate) fn vp_ruled(&mut self, r: Rect, inner: Rect, lines: u32, lh: f32, focused: bool, hv: f32, seed: u32) {
        let c = if focused { rgb(INK) } else { mix(self.th.ink3, self.th.ink2, hv) }; let pen = Pen::new(InkKind::Ink, if focused { 1.2 } else { 0.9 }, c).seed(seed).wobble(0.3);
        if lines <= 1 { let y = r.bottom() - 6.0; self.stroke_path(&pen, &[[r.x + 2.0, y], [r.center()[0], y + 0.8], [r.right() - 2.0, y]]); }
        else { for i in 0..lines { let y = inner.y + (i + 1) as f32 * lh - 1.0; let p = Pen { seed: seed + i, ..pen }; self.stroke_path(&p, &[[r.x + 2.0, y], [r.center()[0], y + 0.6], [r.right() - 2.0, y]]); } }
    }
    /// Marks of a row in a list: a red tick in the margin for the chosen one, a pencil line under the one pointed at.
    pub(crate) fn vp_row_marks(&mut self, r: Rect, selected: bool, hv: f32, seed: u32) {
        if selected { self.stroke_path(&Pen::new(InkKind::Ink, 1.5, rgb(RED_INK)).seed(seed), &[[r.x - 2.0, r.center()[1] - 2.0], [r.x + 2.5, r.center()[1] + 4.0], [r.x + 9.0, r.center()[1] - 6.0]]); }
        if hv > 0.05 && !selected { self.stroke_path(&Pen::pencil(1.0).seed(seed).progress(hv), &[[r.x + 14.0, r.bottom() - 3.0], [r.center()[0], r.bottom() - 2.0], [r.right() - 10.0, r.bottom() - 3.5]]); }
    }
    /// A stitched pocket in the canvas of the pack.
    pub(crate) fn vp_pocket(&mut self, r: Rect, selected: bool, hv: f32, seed: u32) {
        self.stuff(r, Stuff::Canvas).edge(Edge::Stitched).sides(SIDE_LEFT | SIDE_RIGHT | SIDE_BOTTOM).radius(3.0).tint(mix(rgb(0xE4DAC4), rgb(0xF6EFDD), hv)).lift(0.8 + 1.4 * hv).seed(seed).draw();
        self.blot(Rect::new(r.x + 5.0, r.y - 3.0, r.w - 10.0, 9.0), rgba(0x2A1C10, 0.28), 0.9, seed);
        if selected { self.stroke_ellipse(&Pen::new(InkKind::Thread, 1.8, rgb(RED_INK)).seed(seed).wobble(0.3), r.inset(-2.5)); }
    }
    /// A small wooden key with its letter cut in.
    pub(crate) fn vp_key(&mut self, r: Rect, text: &str) {
        self.stuff(r, Stuff::Wood).radius(3.5).lift(1.2).thick(1.6).tint(rgb(0xF2E6D2)).seed(text.len() as u32 + 9).draw();
        self.write_in(r.offset(0.0, -1.0), text, Typeface::TextBold, 12.5, rgb(0x3A2A1C), Align::Center);
    }
    /// A measure drawn in ink: a thin ruled line, and a heavier one laid over the part that is full.
    pub(crate) fn vp_meter(&mut self, r: Rect, v: f32, color: Color, seed: u32) {
        let y = r.center()[1]; let v = v.clamp(0.0, 1.0); self.stroke_line(&Pen::new(InkKind::Ink, 0.9, self.th.ink3).seed(seed).wobble(0.0), [r.x, y], [r.right(), y]);
        if v > 0.0 { let c = if color == self.th.accent || color == self.th.ink1 { rgb(INK) } else { mix(color, rgb(INK), 0.35) }; self.stroke_path(&Pen::new(InkKind::Ink, (r.h * 0.8).clamp(2.0, 4.0), c).seed(seed).wobble(0.25), &[[r.x, y], [r.x + r.w * v * 0.5, y + 0.4], [r.x + r.w * v, y]]); }
        for x in [r.x, r.right()] { self.stroke_line(&Pen::new(InkKind::Ink, 0.9, self.th.ink3).wobble(0.0), [x, y - 3.0], [x, y + 3.0]); }
    }
    /// The backing of a floating list (dropdown, colour mixer): a slip of paper.
    pub(crate) fn vp_popup(&mut self, r: Rect, seed: u32) { self.stuff(r.inset(-2.0), Stuff::Paper).edge(Edge::Torn).sides(SIDE_TOP | SIDE_BOTTOM).lift(7.0).curl(0.3).seed(seed).draw(); }
    /// A sheet of the journal: what `Material` surfaces become in the valley.
    /// A sheet in the valley style is a journal lying open: leather boards, a narrow index leaf and the page being written on.
    pub(crate) fn vp_journal(&mut self, s: &SheetRects, sidebar: bool) {
        let o = s.outer; let pencil = Pen::new(InkKind::Pencil, 0.9, rgba(INK, 0.3)).wobble(0.25);
        // A ribbon marker hangs out below the pages.
        self.stuff(Rect::new(o.right() - 132.0, o.bottom() - 14.0, 15.0, 46.0), Stuff::Cloth).edge(Edge::Notched).tint(rgb(0x8E2F2A)).lift(2.0).seed(5).draw();
        self.stuff(o.inset(-9.0), Stuff::Leather).edge(Edge::Stitched).radius(7.0).tint(rgb(0xB9C39A)).lift(12.0).thick(5.0).seed(91).draw();
        for i in (1..=3).rev() { let d = i as f32; self.stuff(Rect::new(o.x + 3.0 + d * 1.4, o.y + 3.0 + d * 1.1, o.w - 6.0, o.h - 6.0), Stuff::Paper).radius(2.0).tint(rgb(0xD9CDB4)).seed(40 + i).draw(); }
        let gut = if sidebar { s.sidebar.right() } else { o.x + 3.0 };
        if sidebar { self.stuff(Rect::new(o.x + 3.0, o.y + 3.0, gut - o.x - 3.0, o.h - 6.0), Stuff::Paper).radius(2.0).tint(rgb(0xF0E7D3)).seed(7).curl(0.15).lift(1.0).draw(); }
        self.stuff(Rect::new(gut, o.y + 3.0, o.right() - 3.0 - gut, o.h - 6.0), Stuff::Paper).radius(2.0).seed(8).curl(0.5).lift(1.0).draw();
        if sidebar { self.blot(Rect::new(gut - 22.0, o.y - 24.0, 44.0, o.h + 48.0), rgba(0x2A1C10, 0.18), 1.0, 3); self.blot(Rect::new(gut - 8.0, o.y - 24.0, 16.0, o.h + 48.0), rgba(0x2A1C10, 0.15), 1.0, 4); self.stroke_line(&Pen::ink(0.8).color(rgba(INK, 0.4)).wobble(0.0), [gut, o.y + 5.0], [gut, o.bottom() - 5.0]); }
        // Ruled in pencil under the heading and above the foot of the page.
        self.stroke_line(&pencil.seed(1), [gut + 22.0, s.header.bottom() - 1.0], [o.right() - 26.0, s.header.bottom()]); self.stroke_line(&pencil.seed(2), [gut + 22.0, s.footer.y], [o.right() - 26.0, s.footer.y + 1.0]);
    }
    pub(crate) fn vp_surface(&mut self, r: Rect, m: Material) {
        let seed = (r.w as u32).wrapping_mul(31) ^ (r.h as u32);
        match m {
            Material::None => {}
            Material::Thin => self.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_LEFT | SIDE_RIGHT).lift(2.0).seed(seed).tint(rgb(0xF4ECDA)).draw(),
            _ => self.stuff(r, Stuff::Paper).edge(Edge::Deckle).radius(2.0).lift(if r.w > 500.0 { 9.0 } else { 6.0 }).thick(if r.w > 500.0 { 3.0 } else { 0.0 }).curl(0.35).seed(seed).draw(),
        }
    }
    /// A brass pin holding a note.
    pub(crate) fn vp_pin(&mut self, c: [f32; 2]) { self.blot(Rect::new(c[0] - 3.0, c[1] + 1.0, 10.0, 8.0), rgba(0x1A120A, 0.35), 0.9, 2); self.seal(c, 5.0, rgb(0xC39A3C), 5, 0.0); }
    /// Section label: small capitals and a short rule.
    pub(crate) fn vp_section(&mut self, r: Rect, title: &str) {
        let mut low = crate::game::Tmp::new(); for ch in title.chars().take(90) { for l in ch.to_lowercase() { let _ = low.try_push(l); } }
        let w = self.write(r.x, r.y + 1.0, &low, Typeface::FellSc, 14.0, self.th.ink2); let c = self.th.hairline;
        self.stroke_line(&Pen::new(InkKind::Ink, 0.8, c).wobble(0.0), [r.x + w + 8.0, r.y + 10.0], [(r.x + w + 70.0).min(r.right()), r.y + 10.0]);
    }
}
