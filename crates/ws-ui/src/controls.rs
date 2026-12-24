//! Controls built on the `Ui` core: buttons, toggles, sliders, pickers, text entry, rows, cards, slots, sheets and modals.
use crate::draw::*;
use crate::icons::Icon;
use crate::text::TextStyle;
use crate::controls_valley::seed_of;
use crate::widgets::*;
use arrayvec::ArrayString;
use std::fmt::Write;
use std::ops::RangeInclusive;
use ws_types::*;

/// Default key name for an action, shown in hints.
pub fn key_label(a: Action) -> &'static str {
    match a {
        Action::Forward => "W", Action::Back => "S", Action::Left => "A", Action::Right => "D", Action::Jump => "Space", Action::Sprint => "Shift", Action::Crouch => "Ctrl",
        Action::Dig => "Click", Action::Use => "Right click", Action::Pick => "Middle click", Action::Drop => "Q", Action::Inventory => "E", Action::Talk => "T", Action::Describe => "G",
        Action::Fuse => "F", Action::Cast => "R", Action::NextSpell => "Tab", Action::History => "H", Action::Map => "M", Action::Camera => "F5", Action::HideUi => "F1", Action::Screenshot => "F2", Action::Pause => "Esc", Action::Fly => "Space Space",
    }
}

impl Fmt {
    pub fn write(self, v: f32, out: &mut ArrayString<32>) {
        out.clear();
        let _ = match self {
            Fmt::Int => write!(out, "{}", v.round() as i64), Fmt::Pct => write!(out, "{}%", v.round() as i64), Fmt::Times => write!(out, "{:.2}\u{00D7}", v), Fmt::Mins => write!(out, "{} min", v.round() as i64),
            Fmt::Days => write!(out, "{} days", v.round() as i64), Fmt::Secs => write!(out, "{:.1} s", v), Fmt::Deg => write!(out, "{}\u{00B0}", v.round() as i64),
            Fmt::Named(n) => { let mut best = n.first().map(|x| x.1).unwrap_or(""); for (at, name) in n { if v + 0.001 >= *at { best = name; } } write!(out, "{best}") }
        };
    }
}

fn prev_char(s: &str, i: usize) -> usize { s[..i].char_indices().next_back().map(|(k, _)| k).unwrap_or(0) }
fn next_char(s: &str, i: usize) -> usize { s[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(s.len()) }

impl Ui {
    pub(crate) fn hover_t(&mut self, id: Id, on: bool) -> f32 { self.spring_id(id.0 ^ 0x51ED, 0.0, if on { 1.0 } else { 0.0 }, 0.16, 1.0).clamp(0.0, 1.0) }
    pub(crate) fn press_t(&mut self, id: Id, on: bool) -> f32 { self.spring_id(id.0 ^ 0x9A3B, 0.0, if on { 1.0 } else { 0.0 }, 0.12, 0.8).clamp(-0.5, 1.2) }

    // ---------- buttons ----------
    pub fn button(&mut self, label: &str, kind: ButtonKind) -> Response { self.button_full(label, None, kind) }
    pub fn button_icon(&mut self, label: &str, icon: Icon, kind: ButtonKind) -> Response { self.button_full(label, Some(icon), kind) }
    fn button_colors(&self, kind: ButtonKind, hv: f32, ps: f32) -> (Color, Color) {
        let t = &self.th; let ps = ps.clamp(0.0, 1.0);
        match kind {
            ButtonKind::Primary => (mix(mix(t.accent, rgb(0xFFFFFF), 0.12 * hv), rgb(0x000000), 0.14 * ps), t.on_accent),
            ButtonKind::Normal => (mix(mix(t.fill0, t.fill_hover, hv), t.fill_press, ps), t.ink1),
            ButtonKind::Quiet => (mix(fade(t.fill_hover, hv), t.fill_press, ps), mix(t.ink2, t.ink1, hv)),
            ButtonKind::Danger => (fade(t.bad, 0.16 + 0.08 * hv + 0.1 * ps), t.bad),
        }
    }
    fn button_full(&mut self, label: &str, icon: Option<Icon>, kind: ButtonKind) -> Response {
        let id = self.id(label); let tw = if self.valley() { self.face_measure(label, crate::scribe::Typeface::Fell, 18.0) + 4.0 } else { self.measure(label, TextStyle::CalloutEm) };
        let w = (tw + 32.0 + if icon.is_some() { 22.0 } else { 0.0 }).max(if label.is_empty() { 36.0 } else { 72.0 }).ceil();
        let r = self.alloc(w, 36.0); let resp = self.interact(id, r);
        let (hv, ps) = (self.hover_t(id, resp.hovered), self.press_t(id, resp.held)); let (bg, fg) = self.button_colors(kind, hv, ps);
        if self.valley() { self.vp_tag(r, label, icon, kind, hv, ps, seed_of(id)); if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); } self.describe(id, "Button", label, ""); return resp; }
        let hc = self.th.high_contrast && kind != ButtonKind::Primary; let (hair, hw) = (self.th.hairline, self.hair() * 2.0);
        self.with_scale(1.0 - 0.03 * ps, r.center(), |ui| {
            ui.boxed(r, 8.0, bg, if hc { hair } else { CLEAR }, hw);
            let cw = tw.min(r.w - 16.0) + if icon.is_some() { 22.0 } else { 0.0 }; let mut x = r.x + ((r.w - cw) * 0.5).round();
            if let Some(i) = icon { ui.icon(Rect::new(x, r.y + (r.h - 16.0) * 0.5, 16.0, 16.0), i, fg); x += 22.0; }
            ui.text_in(Rect::new(x, r.y, (r.right() - 8.0 - x).max(0.0), r.h), label, TextStyle::CalloutEm, fg, Align::Left);
        });
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Button", label, ""); resp
    }
    pub fn icon_button(&mut self, icon: Icon, spoken: &str) -> Response {
        let id = self.id(spoken); let r = self.alloc(32.0, 32.0); let resp = self.interact_r(id, r, 16.0);
        let (hv, ps) = (self.hover_t(id, resp.hovered), self.press_t(id, resp.held)); let (bg, fg) = self.button_colors(ButtonKind::Quiet, hv, ps);
        if self.valley() { self.vp_icon_button(r, icon, hv, ps, seed_of(id)); } else { self.with_scale(1.0 - 0.05 * ps, r.center(), |ui| { ui.fill(r, r.h * 0.5, bg); ui.icon(r.centered(18.0, 18.0), icon, fg); }); }
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Button", spoken, ""); self.tooltip(spoken); resp
    }
    /// Fills while held; `clicked` when the fill completes. With keys: press Enter three times.
    pub fn hold_button(&mut self, label: &str, secs: f32, kind: ButtonKind) -> Response {
        let id = self.id(label); let tw = self.measure(label, TextStyle::CalloutEm); let r = self.alloc((tw + 32.0).max(72.0).ceil(), 36.0);
        let mut resp = self.interact(id, r); let key_press = std::mem::take(&mut resp.clicked) && !self.input.released[0];
        let secs = (secs * self.a11y().hold_secs).max(0.1);
        let mut t = if self.hold.0 == id { self.hold.1 } else { 0.0 };
        if resp.held { t += self.dt / secs; } else if key_press { t += 0.34; } else { t = (t - self.dt * 1.5).max(0.0); }
        if t >= 1.0 { resp.clicked = true; t = 0.0; self.sound("click"); }
        if t > 0.0 || resp.held { self.hold = (id, t); } else if self.hold.0 == id { self.hold = (Id(0), 0.0); }
        let hv = self.hover_t(id, resp.hovered); let (bg, fg) = self.button_colors(kind, hv, 0.0); let fillc = if kind == ButtonKind::Danger { fade(self.th.bad, 0.55) } else { fade(self.th.accent, 0.6) };
        if self.valley() { self.vp_hold(r, label, kind, hv, t, seed_of(id)); if resp.hovered { self.cursor = Cursor::Pointer; } self.describe(id, "Hold button", label, ""); return resp; }
        self.fill(r, 8.0, bg);
        if t > 0.0 { self.clip(Rect::new(r.x, r.y, r.w * t.min(1.0), r.h), |ui| ui.fill(r, 8.0, fillc)); }
        let fg = if t > 0.5 { self.th.ink1 } else { fg }; self.text_in(r.inset_xy(8.0, 0.0), label, TextStyle::CalloutEm, fg, Align::Center);
        if resp.hovered { self.cursor = Cursor::Pointer; }
        self.describe(id, "Hold button", label, ""); resp
    }
    /// A Home / Pause row: no box, the focused or hovered row brightens, slides 4 pt and gets an accent bar.
    pub fn menu_row(&mut self, label: &str) -> Response {
        let id = self.id(label); let r = self.alloc(0.0, 44.0); let resp = self.interact_r(id, r, -1.0);
        let on = resp.hovered || (resp.focused && self.input_kind() != InputKind::Mouse); let t = self.hover_t(id, on);
        if self.valley() { self.vp_board(r, label, t, seed_of(id)); if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); } self.describe(id, "Menu item", label, ""); return resp; }
        let (accent, c) = (self.th.accent, mix(self.th.ink2, self.th.ink1, t));
        if t > 0.01 { self.fill(Rect::new(r.x - 16.0, r.y + 10.0, 3.0, r.h - 20.0), 1.5, fade(accent, t)); }
        self.text_in(Rect::new(r.x + 4.0 * t, r.y, r.w - 4.0, r.h), label, TextStyle::Title2, c, Align::Left);
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Menu item", label, ""); resp
    }

    // ---------- labelled rows ----------
    fn labeled(&mut self, label: &str, h: f32) -> (Rect, Rect) { self.labeled_w(label, h, 0.0) }
    /// `ctrl_w` > 0: the control is small and fixed, so the label may take the rest of the row.
    fn labeled_w(&mut self, label: &str, h: f32, ctrl_w: f32) -> (Rect, Rect) {
        let r = self.alloc(0.0, h); if label.is_empty() { return (r, r); }
        let lw = if ctrl_w > 0.0 { (r.w - ctrl_w).max(r.w * 0.4) } else { (r.w * 0.42).clamp(120.0, 280.0).min(r.w * 0.6) }; let ink = self.th.ink1;
        self.text_in(Rect::new(r.x, r.y, lw - 12.0, r.h), label, TextStyle::Body, ink, Align::Left);
        (r, Rect::new(r.x + lw, r.y, r.w - lw, r.h))
    }
    /// Label on the left, your control in the rect on the right.
    pub fn setting_row(&mut self, label: &str, f: impl FnOnce(&mut Ui, Rect)) { let (_, c) = self.labeled(label, 36.0); f(self, c); }
    /// Small heading for a group of rows.
    pub fn section(&mut self, title: &str) { self.space(8.0); let c = self.th.ink3; let r = self.alloc(0.0, 18.0); if self.valley() { self.vp_section(r, title); return; } self.text_in(r, title, TextStyle::Caption, c, Align::Left); }
    pub fn toggle(&mut self, label: &str, v: &mut bool) -> Response {
        let id = self.id(label); let (row, c) = self.labeled_w(label, 36.0, 54.0);
        let sw = Rect::new(c.right() - 42.0, c.y + 6.0, 42.0, 24.0); let mut resp = self.interact_r(id, if label.is_empty() { sw } else { row }, if label.is_empty() { 12.0 } else { 8.0 });
        if resp.clicked { *v = !*v; resp.changed = true; self.sound("click"); }
        let t = self.spring_id(id.0 ^ 0x70, if *v { 1.0 } else { 0.0 }, if *v { 1.0 } else { 0.0 }, 0.22, 0.85); let hv = self.hover_t(id, resp.hovered);
        if self.valley() { self.vp_peg(sw.offset(-8.0, 0.0), t, hv, seed_of(id)); } else {
        let track = mix(mix(self.th.fill_press, self.th.fill_hover, hv), self.th.accent, t.clamp(0.0, 1.0));
        self.fill(sw, 12.0, track); if self.th.high_contrast { let (h, w) = (self.th.hairline, self.hair() * 2.0); self.stroke(sw, 12.0, h, w); }
        let kx = sw.x + 2.0 + (sw.w - 24.0) * t.clamp(-0.05, 1.05); let stretch = if resp.held { 4.0 } else { 0.0 };
        self.shadow(Rect::new(kx, sw.y + 3.0, 20.0, 20.0), 10.0, 3.0, rgba(0x000000, 0.3));
        self.fill(Rect::new(kx - if *v { stretch } else { 0.0 }, sw.y + 2.0, 20.0 + stretch, 20.0), 10.0, rgb(0xFBFAF6));
        }
        if resp.hovered { self.cursor = Cursor::Pointer; }
        self.describe(id, "Switch", label, if *v { "on" } else { "off" }); resp
    }
    pub fn slider(&mut self, label: &str, v: &mut f32, range: RangeInclusive<f32>, step: f32, fmt: Fmt) -> Response {
        let id = self.id(label); let (_, c) = self.labeled(label, 36.0); let (lo, hi) = (*range.start(), *range.end());
        let val_w = 68.0; let track = Rect::new(c.x + 8.0, c.y + 16.0, (c.w - val_w - 16.0).max(24.0), 4.0);
        let mut resp = self.interact(id, Rect::new(track.x - 8.0, c.y + 4.0, track.w + 16.0, 28.0));
        let span = (hi - lo).max(1e-6); let snap = |x: f32| { let x = if step > 0.0 { ((x - lo) / step).round() * step + lo } else { x }; x.clamp(lo, hi) };
        let old = *v; let kx = |val: f32| track.x + track.w * ((val - lo) / span).clamp(0.0, 1.0);
        let grab = Id(id.0 ^ 0x6AB);
        if resp.held {
            if self.input.pressed[0] { let k = kx(*v); let off = if (self.mouse[0] - k).abs() <= 10.0 { self.mouse[0] - k } else { 0.0 }; self.set_value(grab, off); }
            let off = self.value(grab, 0.0); *v = snap(lo + span * ((self.mouse[0] - off - track.x) / track.w).clamp(0.0, 1.0));
        }
        if resp.focused && self.input_kind() != InputKind::Mouse {
            let big = if self.input.shift { 10.0 } else { 1.0 }; let st = if step > 0.0 { step } else { span / 100.0 } * big;
            if self.key(UiKey::Left) { *v = snap(*v - st); }
            if self.key(UiKey::Right) { *v = snap(*v + st); }
        }
        resp.changed = (*v - old).abs() > 1e-6;
        let (hv, ps) = (self.hover_t(id, resp.hovered || resp.held), self.press_t(id, resp.held)); let x = kx(*v);
        let (t0, acc) = (self.th.fill_press, self.th.accent);
        if self.valley() { self.vp_bead(track, x, hv, ps, seed_of(id)); } else {
        self.fill(track, 2.0, t0); self.fill(Rect::new(track.x, track.y, (x - track.x).max(0.0), 4.0), 2.0, acc);
        let kr = 8.0 + 1.0 * hv + 1.5 * ps.clamp(0.0, 1.0);
        self.shadow(Rect::new(x - kr, track.y + 2.0 - kr + 1.5, kr * 2.0, kr * 2.0), kr, 4.0, rgba(0x000000, 0.35));
        self.fill(Rect::new(x - kr, track.y + 2.0 - kr, kr * 2.0, kr * 2.0), kr, rgb(0xFBFAF6));
        }
        let mut s = ArrayString::<32>::new(); fmt.write(*v, &mut s); let ink = self.th.ink2;
        self.text_in(Rect::new(c.right() - val_w, c.y, val_w, c.h), &s, if matches!(fmt, Fmt::Named(_)) { TextStyle::Callout } else { TextStyle::Num }, ink, Align::Right);
        if resp.hovered { self.cursor = Cursor::Pointer; }
        self.describe(id, "Slider", label, &s); resp
    }
    pub fn stepper(&mut self, label: &str, v: &mut i32, range: RangeInclusive<i32>) -> Response {
        let id = self.id(label); let (row, c) = self.labeled_w(label, 36.0, 116.0); let old = *v; let mut resp = Response { rect: row, ..Default::default() };
        let b = Rect::new(c.right() - 104.0, c.y + 4.0, 104.0, 28.0); let (f0, ink, off) = (self.th.fill0, self.th.ink1, self.th.ink_off); if !self.valley() { self.fill(b, 8.0, f0); }
        for (k, icon, d) in [(0x1u64, Icon::Minus, -1), (0x2, Icon::Plus, 1)] {
            let br = if d < 0 { Rect::new(b.x, b.y, 32.0, 28.0) } else { Rect::new(b.right() - 32.0, b.y, 32.0, 28.0) }; let bid = Id(id.0 ^ k.wrapping_mul(0x9E37_79B9));
            let can = if d < 0 { *v > *range.start() } else { *v < *range.end() }; let r = self.interact(bid, br); let hv = self.hover_t(bid, r.hovered && can);
            let fh = fade(self.th.fill_hover, hv); if self.valley() { if hv > 0.05 { self.stroke_ellipse(&crate::valley::Pen::pencil(1.0).progress(hv), br.inset(4.0)); } } else { self.fill(br.inset(2.0), 6.0, fh); } self.icon(br.centered(14.0, 14.0), icon, if can { ink } else { off });
            if r.clicked && can { *v += d; self.sound("click"); }
            resp.hovered |= r.hovered; resp.focused |= r.focused; self.describe(bid, "Stepper", label, if d < 0 { "decrease" } else { "increase" });
        }
        let mut s = ArrayString::<32>::new(); let _ = write!(s, "{}", *v); self.text_in(Rect::new(b.x + 32.0, b.y, 40.0, 28.0), &s, TextStyle::Num, ink, Align::Center);
        *v = (*v).clamp(*range.start(), *range.end()); resp.changed = *v != old; resp
    }
    pub fn segmented(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response {
        let id = self.id(if label.is_empty() { items.first().copied().unwrap_or("seg") } else { label }); let (row, c) = self.labeled(label, 36.0); let n = items.len().max(1);
        let mut resp = Response { rect: row, ..Default::default() }; let old = *v;
        let w = if label.is_empty() { c.w } else { c.w.min(n as f32 * 104.0) }; let b = Rect::new(c.right() - w, c.y + 4.0, w, 28.0); let sw = (b.w - 4.0) / n as f32;
        let (f0, sel, ink1, ink2) = (self.th.fill0, self.th.fill_press, self.th.ink1, self.th.ink2); let valley = self.valley(); if !valley { self.fill(b, 8.0, f0); }
        let t = self.spring_id(id.0 ^ 0x5E6, *v as f32, *v as f32, 0.22, 1.0);
        let thumb = Rect::new(b.x + 2.0 + t * sw, b.y + 2.0, sw, 24.0); if !valley { self.shadow(thumb.offset(0.0, 1.0), 6.0, 3.0, rgba(0x000000, 0.2)); self.fill(thumb, 6.0, sel); }
        for (i, it) in items.iter().enumerate() {
            let r = Rect::new(b.x + 2.0 + i as f32 * sw, b.y, sw, 28.0); let sid = Id(id.0 ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A)); let rr = self.interact_r(sid, r, 6.0);
            if rr.clicked && *v != i { *v = i; self.sound("click"); }
            self.text_in(r.inset_xy(6.0, 0.0), it, if *v == i && !valley { TextStyle::CalloutEm } else { TextStyle::Callout }, if *v == i || rr.hovered { ink1 } else { ink2 }, Align::Center);
            if valley && *v == i { let tw = self.measure(it, TextStyle::Callout).min(r.w - 8.0); self.vp_choice_ring(r.centered(tw + 22.0, 25.0), seed_of(sid)); }
            if rr.hovered { self.cursor = Cursor::Pointer; } resp.hovered |= rr.hovered; resp.focused |= rr.focused; self.describe(sid, "Option", it, if *v == i { "selected" } else { "" });
        }
        resp.changed = *v != old; resp
    }
    pub fn dropdown(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response {
        let id = self.id(if label.is_empty() { "dropdown" } else { label }); let (_, c) = self.labeled(label, 36.0);
        let w = if label.is_empty() { c.w } else { c.w.min(240.0) }; let b = Rect::new(c.right() - w, c.y + 4.0, w, 28.0);
        let mut resp = self.interact(id, b); let hv = self.hover_t(id, resp.hovered); let open = self.popup == id;
        let (bg, ink1, ink2) = (mix(self.th.fill0, self.th.fill_hover, hv.max(if open { 1.0 } else { 0.0 })), self.th.ink1, self.th.ink2);
        if self.valley() { let y = b.bottom() - 3.0; self.stroke_path(&crate::valley::Pen::ink(0.9).color(mix(self.th.ink3, self.th.ink1, hv)).seed(seed_of(id)), &[[b.x + 4.0, y], [b.center()[0], y + 0.8], [b.right() - 2.0, y]]); } else { self.fill(b, 8.0, bg); } let cur = items.get(*v).copied().unwrap_or("");
        self.text_in(Rect::new(b.x + 10.0, b.y, b.w - 34.0, b.h), cur, TextStyle::Callout, ink1, Align::Left); self.icon(Rect::new(b.right() - 22.0, b.y + 7.0, 14.0, 14.0), Icon::ChevronDown, ink2);
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked && !open { self.popup = id; self.sound("open"); let first = Id(id.0 ^ (*v as u64 + 1).wrapping_mul(0xA24B_AED4_963E)); self.focus[Layer::Popup as usize] = first; }
        let p = self.presence_id(id.0 ^ 0xD0, open);
        if p > 0.002 || open {
            let mut widest = b.w - 44.0; for it in items { widest = widest.max(self.measure(it, TextStyle::Callout)); }
            let rows = items.len().min(12) as f32; let ph = rows * 28.0 + 8.0; let cv = self.canvas();
            let pw = (widest + 44.0).min(cv.w - 16.0); let px = (b.right() - pw).clamp(8.0, (cv.w - pw - 8.0).max(8.0)); let below = b.bottom() + 4.0 + ph < cv.h - 8.0;
            let pr = Rect::new(px, if below { b.bottom() + 4.0 } else { (b.y - 4.0 - ph).max(8.0) }, pw, ph); let old = *v; let mut close = false;
            let origin = [b.center()[0], if below { pr.y } else { pr.bottom() }];
            self.layer(Layer::Popup, |ui| ui.with_alpha(p, |ui| ui.with_scale(0.96 + 0.04 * p, origin, |ui| {
                if ui.valley() { ui.vp_popup(pr, seed_of(id)); } else { ui.shadow(pr.offset(0.0, 6.0), 10.0, 12.0, rgba(0x000000, 0.25)); let (hair, hw) = (ui.th.hairline, ui.hair()); ui.boxed(pr, 10.0, rgba(0x25272D, 0.985), hair, hw); }
                let body = pr.inset_xy(4.0, 4.0);
                let draw = |ui: &mut Ui| for (i, it) in items.iter().enumerate() {
                    let iid = Id(id.0 ^ (i as u64 + 1).wrapping_mul(0xA24B_AED4_963E)); let r = ui.alloc(0.0, 28.0); let rr = ui.interact_r(iid, r, 6.0);
                    let on = rr.hovered || (rr.focused && ui.input_kind() != InputKind::Mouse);
                    let (acc, on_acc, ink) = (ui.th.accent, if ui.valley() { ui.th.accent } else { ui.th.on_accent }, ui.th.ink1); if on && !ui.valley() { ui.fill(r, 6.0, acc); }
                    if i == *v { ui.icon(Rect::new(r.x + 6.0, r.y + 7.0, 14.0, 14.0), Icon::Check, if on { on_acc } else { ink }); }
                    ui.text_in(Rect::new(r.x + 26.0, r.y, r.w - 32.0, r.h), it, TextStyle::Callout, if on { on_acc } else { ink }, Align::Left);
                    if rr.clicked { *v = i; close = true; }
                    ui.describe(iid, "Menu item", it, "");
                };
                if items.len() > 12 { ui.scroll("items", body, |ui| { let a = ui.avail(); ui.area_gap(a, 0.0, draw); ui.space(items.len() as f32 * 28.0 + 8.0); }); } else { ui.area_gap(body, 0.0, draw); }
                if open && (ui.key(UiKey::Escape) || (ui.input.pressed[0] && !pr.contains(ui.mouse) && !b.contains(ui.mouse))) { close = true; }
            })));
            if close { self.popup = Id(0); self.sound("close"); }
            resp.changed = *v != old;
        }
        self.describe(id, "Menu", label, cur); resp
    }
    /// One pill. Natural width.
    pub fn chip(&mut self, label: &str, icon: Option<Icon>, selected: bool) -> Response {
        let id = self.id(label); let tw = self.measure(label, TextStyle::Callout); let w = (tw + 24.0 + if icon.is_some() { 20.0 } else { 0.0 }).ceil();
        let r = self.alloc(w, 28.0); self.chip_at(id, r, label, icon, selected)
    }
    fn chip_at(&mut self, id: Id, r: Rect, label: &str, icon: Option<Icon>, selected: bool) -> Response {
        let resp = self.interact_r(id, r, 14.0); let (hv, ps) = (self.hover_t(id, resp.hovered), self.press_t(id, resp.held));
        let (bg, fg) = if selected { (fade(self.th.accent, 0.2 + 0.06 * hv), self.th.accent) } else { (mix(self.th.fill0, self.th.fill_hover, hv), mix(self.th.ink2, self.th.ink1, hv)) };
        if self.valley() { self.vp_slip(r, label, icon, selected, hv, ps, seed_of(id)); if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); } self.describe(id, "Chip", label, if selected { "on" } else { "off" }); return resp; }
        let (hc, hair, hw) = (self.th.high_contrast, if selected { self.th.accent } else { self.th.hairline }, self.hair() * 2.0);
        self.with_scale(1.0 - 0.03 * ps.clamp(0.0, 1.0), r.center(), |ui| {
            ui.boxed(r, 14.0, bg, if hc { hair } else { CLEAR }, hw); let mut x = r.x + 12.0;
            if let Some(i) = icon { ui.icon(Rect::new(x - 2.0, r.y + 6.0, 16.0, 16.0), i, fg); x += 20.0; }
            ui.text_in(Rect::new(x, r.y, r.right() - 10.0 - x, r.h), label, TextStyle::Callout, fg, Align::Left);
        });
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Chip", label, if selected { "on" } else { "off" }); resp
    }
    /// Multi-select pills that wrap; `on` is a bit set. At least `min_on` stay on.
    pub fn chips(&mut self, label: &str, on: &mut u64, items: &[&str], min_on: u32) -> Response {
        let id = self.id(if label.is_empty() { "chips" } else { label });
        if !label.is_empty() { let c = self.th.ink1; self.label(label, TextStyle::Body, c); }
        let a = self.avail(); let mut rows = 1; let mut x = 0.0;
        for it in items { let w = (self.measure(it, TextStyle::Callout) + 24.0).ceil(); if x > 0.0 && x + w > a.w { rows += 1; x = 0.0; } x += w + 8.0; }
        let r = self.alloc(0.0, rows as f32 * 28.0 + (rows - 1) as f32 * 8.0); let mut resp = Response { rect: r, ..Default::default() }; let old = *on;
        let (mut x, mut y) = (r.x, r.y);
        for (i, it) in items.iter().enumerate().take(64) {
            let w = (self.measure(it, TextStyle::Callout) + 24.0).ceil(); if x > r.x && x + w > r.right() { x = r.x; y += 36.0; }
            let cid = Id(id.0 ^ (i as u64 + 1).wrapping_mul(0xC2B2_AE3D_27D4)); let sel = *on >> i & 1 == 1; let rr = self.chip_at(cid, Rect::new(x, y, w, 28.0), it, None, sel);
            if rr.clicked { if sel && on.count_ones() <= min_on { self.sound("deny"); } else { *on ^= 1 << i; } }
            resp.hovered |= rr.hovered; resp.focused |= rr.focused; x += w + 8.0;
        }
        resp.changed = *on != old; resp
    }
    /// Colour dots (0xRRGGBB). `custom` adds a mixer with hue, saturation and brightness.
    pub fn swatches(&mut self, label: &str, v: &mut u32, palette: &[u32], custom: bool) -> Response {
        let id = self.id(if label.is_empty() { "swatches" } else { label }); let (lr, c0) = self.labeled(label, 36.0); let old = *v;
        let per_row = ((c0.w + 6.0) / 28.0).floor().max(1.0) as usize; let total = palette.len() + custom as usize; let rows = total.div_ceil(per_row).max(1);
        if rows > 1 { self.alloc(0.0, (rows - 1) as f32 * 28.0 - 8.0); }
        let mut resp = Response { rect: lr, ..Default::default() }; let ink = self.th.ink1;
        let cell = |i: usize| Rect::new(c0.x + (i % per_row) as f32 * 28.0, c0.y + 7.0 + (i / per_row) as f32 * 28.0, 22.0, 22.0);
        for (i, col) in palette.iter().enumerate() {
            let r = cell(i); let sid = Id(id.0 ^ (i as u64 + 1).wrapping_mul(0x1656_67B1_9E37)); let rr = self.interact_r(sid, r.inset(-3.0), 14.0); let hv = self.hover_t(sid, rr.hovered);
            if self.valley() { self.blot(r.inset(-1.5 - hv), rgb(*col), 0.12, i as u32 + 1); if *v == *col { self.vp_choice_ring(r.inset(-4.0), i as u32); } } else {
            self.fill(r.inset(-hv), 12.0, rgb(*col)); let h = self.hair(); self.stroke(r.inset(-hv), 12.0, rgba(0x000000, 0.25), h);
            if *v == *col { self.stroke(r.inset(-3.0), 14.0, ink, 2.0); } }
            if rr.clicked { *v = *col; self.sound("click"); }
            if rr.hovered { self.cursor = Cursor::Pointer; } resp.hovered |= rr.hovered; resp.focused |= rr.focused;
        }
        if custom {
            let r = cell(palette.len()); let rr = self.interact_r(id, r.inset(-3.0), 14.0); let is_custom = !palette.contains(v);
            let (f0, ink2) = (self.th.fill_press, self.th.ink2); self.fill(r, 12.0, if is_custom { rgb(*v) } else { f0 }); if is_custom { self.stroke(r.inset(-3.0), 14.0, ink, 2.0); } else { self.icon(r.centered(14.0, 14.0), Icon::Sliders, ink2); }
            let open = self.popup == id;
            if rr.clicked && !open { self.popup = id; let (h, s, b) = rgb_to_hsv(*v); self.set_value(Id(id.0 ^ 1), h); self.set_value(Id(id.0 ^ 2), s); self.set_value(Id(id.0 ^ 3), b); }
            if open {
                let cv = self.canvas(); let pr = Rect::new((r.right() - 260.0).clamp(8.0, cv.w - 268.0), if r.bottom() + 150.0 < cv.h { r.bottom() + 8.0 } else { r.y - 150.0 }, 260.0, 140.0); let mut close = false;
                let (mut h, mut s, mut b) = (self.value(Id(id.0 ^ 1), 0.0), self.value(Id(id.0 ^ 2), 50.0), self.value(Id(id.0 ^ 3), 80.0));
                self.layer(Layer::Popup, |ui| {
                    if ui.valley() { ui.vp_popup(pr, 5); } else { ui.shadow(pr.offset(0.0, 6.0), 12.0, 12.0, rgba(0x000000, 0.25)); let (hair, hw) = (ui.th.hairline, ui.hair()); ui.boxed(pr, 12.0, rgba(0x25272D, 0.985), hair, hw); }
                    ui.push_id(id.0, |ui| ui.area_gap(pr.inset_xy(14.0, 10.0), 4.0, |ui| { ui.slider("Hue", &mut h, 0.0..=360.0, 1.0, Fmt::Deg); ui.slider("Colour", &mut s, 0.0..=100.0, 1.0, Fmt::Pct); ui.slider("Light", &mut b, 0.0..=100.0, 1.0, Fmt::Pct); }));
                    if ui.key(UiKey::Escape) || (ui.input.pressed[0] && !pr.contains(ui.mouse) && !r.contains(ui.mouse)) { close = true; }
                });
                self.set_value(Id(id.0 ^ 1), h); self.set_value(Id(id.0 ^ 2), s); self.set_value(Id(id.0 ^ 3), b); *v = hsv_to_rgb(h, s, b);
                if close { self.popup = Id(0); }
            }
        }
        resp.changed = *v != old; resp
    }

    // ---------- text entry ----------
    pub fn text_field(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, secret: bool) -> Response { self.text_input(key, s, hint, max_chars, secret, 1, None) }
    pub fn text_area(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, lines: u32) -> Response { self.text_input(key, s, hint, max_chars, false, lines.max(2), None) }
    pub fn search_field(&mut self, key: &str, s: &mut String, hint: &str) -> Response { self.text_input(key, s, hint, 64, false, 1, Some(Icon::Search)) }
    fn text_input(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, secret: bool, lines: u32, icon: Option<Icon>) -> Response {
        let id = self.id(key); let st = TextStyle::Body; let lh = self.line_h(st); let multi = lines > 1;
        let r = self.alloc(0.0, if multi { lines as f32 * lh + 16.0 } else { 36.0 });
        let mut resp = self.interact(id, r); let focused = resp.focused;
        let pad_l = if icon.is_some() { 34.0 } else { 12.0 }; let inner = Rect::new(r.x + pad_l, r.y + if multi { 8.0 } else { 0.0 }, r.w - pad_l - 12.0, r.h - if multi { 16.0 } else { 0.0 });
        if focused && self.edit.id != id { self.edit = Edit { id, caret: s.len(), anchor: if self.input_kind() == InputKind::Mouse { s.len() } else { 0 }, blink: 0.0, scroll: 0.0 }; }
        let mut e = self.edit; if focused { e.caret = e.caret.min(s.len()); e.anchor = e.anchor.min(s.len()); while !s.is_char_boundary(e.caret) { e.caret -= 1; } while !s.is_char_boundary(e.anchor) { e.anchor -= 1; } }
        // What is shown: bullets for secrets.
        let mut shown = std::mem::take(&mut self.tmp); shown.clear();
        if secret { for _ in s.chars() { shown.push('\u{2022}'); } } else { shown.push_str(s); }
        if multi { self.wrap_lines(&shown, st, inner.w); }
        let lines_v = std::mem::take(&mut self.lines);
        let line_of = |c: usize| -> usize { if !multi { return 0; } let mut l = 0; for (i, (a, _)) in lines_v.iter().enumerate() { if *a as usize <= c { l = i; } } l };
        let hit = |ui: &mut Ui, p: [f32; 2], scroll: f32| -> usize {
            let (a, b) = if multi { let li = (((p[1] - inner.y) / lh).floor().max(0.0) as usize).min(lines_v.len().saturating_sub(1)); lines_v.get(li).map(|x| (x.0 as usize, x.1 as usize)).unwrap_or((0, 0)) } else { (0, shown.len()) };
            let x = p[0] - inner.x + scroll; let mut best = a; let mut bd = f32::MAX; let mut k = a;
            loop { let d = (ui.measure(&shown[a..k], st) - x).abs(); if d < bd { bd = d; best = k; }
            if k >= b { break; } k = next_char(&shown, k); }
            if secret { let n = shown[..best].chars().count(); s.char_indices().nth(n).map(|x| x.0).unwrap_or(s.len()) } else { best }
        };
        if focused {
            let before = { use std::hash::Hasher; let mut h = rustc_hash::FxHasher::default(); h.write(s.as_bytes()); h.finish() };
            if self.input.pressed[0] && resp.hovered { let c = hit(self, self.mouse, e.scroll); e.caret = c; if !self.input.shift { e.anchor = c; } e.blink = 0.0; }
            else if resp.held { e.caret = hit(self, self.mouse, e.scroll); e.blink = 0.0; }
            let sel = |e: &Edit| (e.caret.min(e.anchor), e.caret.max(e.anchor));
            let shift = self.input.shift;
            let moved = |e: &mut Edit, to: usize| { e.caret = to; if !shift { e.anchor = to; } e.blink = 0.0; };
            if self.key(UiKey::SelectAll) { e.anchor = 0; e.caret = s.len(); }
            if self.key(UiKey::Copy) && !secret { let (a, b) = sel(&e); if a < b { let t = s[a..b].to_owned(); self.copy_text(&t); } }
            while self.key(UiKey::Left) { let (a, _) = sel(&e); let to = if e.caret != e.anchor && !shift { a } else { prev_char(s, e.caret) }; moved(&mut e, to); }
            while self.key(UiKey::Right) { let (_, b) = sel(&e); let to = if e.caret != e.anchor && !shift { b } else { next_char(s, e.caret) }; moved(&mut e, to); }
            if self.key(UiKey::Home) { moved(&mut e, 0); }
            if self.key(UiKey::End) { let n = s.len(); moved(&mut e, n); }
            if multi && !secret {
                let li = line_of(e.caret);
                for (k, d) in [(UiKey::Up, -1i32), (UiKey::Down, 1)] {
                    let target = li as i32 + d; if target < 0 || target >= lines_v.len() as i32 { continue; }
                    if self.key(k) { let (a, _) = lines_v[li]; let x = self.measure(&shown[a as usize..e.caret], st); let (na, _) = lines_v[target as usize]; let to = hit(self, [inner.x + x, inner.y + target as f32 * lh + 1.0], 0.0).max(na as usize); moved(&mut e, to); }
                }
            }
            let erase = |s: &mut String, e: &mut Edit| { let (a, b) = (e.caret.min(e.anchor), e.caret.max(e.anchor)); if a < b { s.replace_range(a..b, ""); e.caret = a; e.anchor = a; true } else { false } };
            while self.key(UiKey::Backspace) { if !erase(s, &mut e) && e.caret > 0 { let p = prev_char(s, e.caret); s.replace_range(p..e.caret, ""); e.caret = p; e.anchor = p; } }
            while self.key(UiKey::Delete) { if !erase(s, &mut e) && e.caret < s.len() { let n = next_char(s, e.caret); s.replace_range(e.caret..n, ""); } }
            self.key(UiKey::Space); self.key(UiKey::Paste);
            for d in 0..10 { self.key(UiKey::Digit(d)); }
            if self.key(UiKey::Enter) { if multi && shift { /* newline below */ self.input.text.push('\n'); } else { resp.submitted = true; } }
            if !self.input.text.is_empty() {
                let text = std::mem::take(&mut self.input.text); erase(s, &mut e); let mut n = s.chars().count();
                for ch in text.chars() { let ch = if ch == '\n' && !multi { ' ' } else { ch }; if (ch.is_control() && ch != '\n') || n >= max_chars as usize { continue; } s.insert(e.caret, ch); e.caret += ch.len_utf8(); n += 1; }
                e.anchor = e.caret; e.blink = 0.0; self.input.text = text; self.input.text.clear();
            }
            resp.changed = before != { use std::hash::Hasher; let mut h = rustc_hash::FxHasher::default(); h.write(s.as_bytes()); h.finish() };
            self.keys.retain(|k| !matches!(k, UiKey::Action(_)));
            self.edit = e;
        } else if self.edit.id == id { self.edit.id = Id(0); }
        self.lines = lines_v; self.tmp = shown;
        self.text_input_draw(id, r, inner, s, hint, secret, multi, icon, resp)
    }
    #[allow(clippy::too_many_arguments)]
    fn text_input_draw(&mut self, id: Id, r: Rect, inner: Rect, s: &str, hint: &str, secret: bool, multi: bool, icon: Option<Icon>, resp: Response) -> Response {
        let st = TextStyle::Body; let lh = self.line_h(st); let focused = resp.focused; let hv = self.hover_t(id, resp.hovered);
        let (well, hair, acc, ink1, ink3) = (self.th.well, mix(self.th.hairline, self.th.ink3, hv * 0.5), self.th.accent, self.th.ink1, self.th.ink3); let hw = self.hair();
        if self.valley() { let n = if multi { ((inner.h + 1.0) / lh).round() as u32 } else { 1 }; self.vp_ruled(r, inner, n, lh, focused, hv, seed_of(id)); } else { self.boxed(r, 8.0, well, if focused { acc } else { hair }, if focused { 1.5 } else { hw }); }
        if let Some(i) = icon { self.icon(Rect::new(r.x + 10.0, r.y + (r.h - 16.0) * 0.5, 16.0, 16.0), i, ink3); }
        let mut shown = std::mem::take(&mut self.tmp); shown.clear();
        if secret { for _ in s.chars() { shown.push('\u{2022}'); } } else { shown.push_str(s); }
        let map = |i: usize| if secret { s[..i.min(s.len())].chars().count() * '\u{2022}'.len_utf8() } else { i.min(s.len()) };
        let e = self.edit; let (ca, an) = if focused { (map(e.caret), map(e.anchor)) } else { (0, 0) }; let (sa, sb) = (ca.min(an), ca.max(an));
        let caret_on = focused && (self.a11y().limit_flashes && self.a11y().reduce_motion || (e.blink % 1.06) < 0.56);
        if shown.is_empty() && !hint.is_empty() { if multi { self.text_wrap(inner, hint, st, ink3, 8); } else { self.text_in(inner, hint, st, ink3, Align::Left); } }
        if multi {
            self.wrap_lines(&shown, st, inner.w); let lines = std::mem::take(&mut self.lines);
            self.clip(r.inset(1.0), |ui| for (i, (a, b)) in lines.iter().enumerate() {
                let (a, b) = (*a as usize, *b as usize); let y = inner.y + i as f32 * lh; let last = i + 1 == lines.len(); let next_a = lines.get(i + 1).map(|x| x.0 as usize).unwrap_or(usize::MAX);
                if focused && sa < sb && sb > a && sa <= b { let x0 = ui.measure(&shown[a..sa.clamp(a, b)], st); let x1 = ui.measure(&shown[a..sb.clamp(a, b)], st); ui.fill(Rect::new(inner.x + x0, y + 1.0, (x1 - x0).max(2.0), lh - 2.0), 3.0, fade(acc, 0.35)); }
                ui.text(inner.x, y, &shown[a..b], st, ink1);
                if caret_on && ca >= a && (ca <= b || last) && ca < next_a { let x = ui.measure(&shown[a..ca.clamp(a, b)], st); ui.fill(Rect::new(inner.x + x - 0.75, y + 2.0, 1.5, lh - 4.0), 0.75, acc); }
            });
            self.lines = lines;
        } else {
            let cx = self.measure(&shown[..ca], st); let mut scroll = if focused { e.scroll } else { 0.0 };
            if focused { if cx - scroll > inner.w - 2.0 { scroll = cx - inner.w + 2.0; }
            if cx - scroll < 0.0 { scroll = cx; } let total = self.measure(&shown, st); scroll = scroll.min((total - inner.w + 2.0).max(0.0)).max(0.0); self.edit.scroll = scroll; }
            let y = inner.y + ((inner.h - lh) * 0.5).round();
            self.clip(Rect::new(inner.x - 2.0, r.y, inner.w + 4.0, r.h), |ui| {
                if focused && sa < sb { let x0 = ui.measure(&shown[..sa], st); let x1 = ui.measure(&shown[..sb], st); ui.fill(Rect::new(inner.x + x0 - scroll, y + 1.0, x1 - x0, lh - 2.0), 3.0, fade(acc, 0.35)); }
                if focused { ui.text(inner.x - scroll, y, &shown, st, ink1); } else { ui.text_max(inner.x, y, &shown, st, ink1, inner.w); }
                if caret_on { ui.fill(Rect::new(inner.x + cx - scroll - 0.75, y + 1.0, 1.5, lh - 2.0), 0.75, acc); }
            });
        }
        self.tmp = shown;
        if resp.hovered { self.cursor = Cursor::Text; }
        self.describe(id, "Text field", hint, if secret { "" } else { s }); resp
    }

    // ---------- rows, cards ----------
    pub fn card(&mut self, key: &str, image: Option<u64>, title: &str, sub: &str, selected: bool) -> Response {
        let id = self.id(key); let a = self.avail(); let w = if self.in_row() { 256.0 } else { a.w }; let ih = (w * 9.0 / 16.0).round();
        let r = self.alloc(w, ih + 56.0); let resp = self.interact_r(id, r, 12.0); let (hv, ps) = (self.hover_t(id, resp.hovered), self.press_t(id, resp.held));
        let (bg, acc, ink1, ink2, hair) = (mix(self.th.fill0, self.th.fill_hover, hv), self.th.accent, self.th.ink1, self.th.ink2, self.th.hairline); let hw = self.hair();
        self.with_scale(1.0 - 0.02 * ps.clamp(0.0, 1.0), r.center(), |ui| {
            if ui.valley() { ui.stuff(r, Stuff::Paper).edge(Edge::Deckle).radius(2.0).lift(2.5 + 2.5 * hv).curl(0.3).seed(seed_of(id)).draw(); if selected { ui.stroke_rect(&crate::valley::Pen::new(InkKind::Ink, 1.5, rgb(crate::valley::RED_INK)).seed(seed_of(id)).wobble(0.5), r.inset(4.0)); } } else { ui.boxed(r, 12.0, bg, if selected { acc } else { hair }, if selected { 2.0 } else { hw }); }
            let ir = if ui.valley() { Rect::new(r.x + 9.0, r.y + 9.0, r.w - 18.0, r.h - 68.0) } else { Rect::new(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 60.0) };
            match image { Some(i) => ui.image(ir, i, 9.0), None => { ui.fill(ir, 9.0, rgba(0x000000, 0.22)); ui.icon(ir.centered(28.0, 28.0), Icon::Globe, fade(ink2, 0.5)); } }
            ui.text_in(Rect::new(r.x + 12.0, r.bottom() - 50.0, r.w - 24.0, 22.0), title, TextStyle::Headline, ink1, Align::Left);
            ui.text_in(Rect::new(r.x + 12.0, r.bottom() - 28.0, r.w - 24.0, 16.0), sub, TextStyle::Caption, ink2, Align::Left);
        });
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Card", title, sub); resp
    }
    pub fn list_row(&mut self, key: &str, icon: Option<Icon>, title: &str, sub: &str, trailing: &str) -> Response { self.list_row_sel(key, icon, title, sub, trailing, false) }
    pub fn list_row_sel(&mut self, key: &str, icon: Option<Icon>, title: &str, sub: &str, trailing: &str, selected: bool) -> Response {
        let id = self.id(key); let two = !sub.is_empty(); let r = self.alloc(0.0, if two { 52.0 } else { 44.0 }); let resp = self.interact(id, r); let hv = self.hover_t(id, resp.hovered);
        let (bg, ink1, ink2, ink3) = (if selected { self.th.fill_press } else { fade(self.th.fill0, hv) }, self.th.ink1, self.th.ink2, self.th.ink3); if self.valley() { self.vp_row_marks(r, selected, hv, seed_of(id)); } else { self.fill(r, 8.0, bg); }
        let mut x = r.x + 12.0; if let Some(i) = icon { self.icon(Rect::new(x, r.y + (r.h - 20.0) * 0.5, 20.0, 20.0), i, ink2); x += 32.0; }
        let tw = if trailing.is_empty() { 0.0 } else { self.measure(trailing, TextStyle::Callout).min(r.w * 0.4) + 12.0 };
        let tr = Rect::new(x, r.y, (r.right() - 12.0 - tw - x).max(0.0), r.h);
        if two { self.text_in(Rect::new(tr.x, r.y + 7.0, tr.w, 20.0), title, TextStyle::Body, ink1, Align::Left); self.text_in(Rect::new(tr.x, r.y + 28.0, tr.w, 16.0), sub, TextStyle::Caption, ink2, Align::Left); } else { self.text_in(tr, title, TextStyle::Body, ink1, Align::Left); }
        if !trailing.is_empty() { self.text_in(Rect::new(r.right() - 12.0 - tw, r.y, tw, r.h), trailing, TextStyle::Callout, ink3, Align::Right); }
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Row", title, sub); resp
    }
    pub fn sidebar_row(&mut self, label: &str, icon: Option<Icon>, selected: bool) -> Response {
        let id = self.id(label); let r = self.alloc(0.0, 32.0); let resp = self.interact(id, r); let hv = self.hover_t(id, resp.hovered);
        let (bg, fg, ic) = (if selected { self.th.fill_press } else { fade(self.th.fill0, hv) }, if selected { self.th.ink1 } else { mix(self.th.ink2, self.th.ink1, hv) }, if selected { self.th.accent } else { self.th.ink2 }); if self.valley() { self.vp_row_marks(r, selected, hv, seed_of(id)); } else { self.fill(r, 8.0, bg); }
        let mut x = r.x + 10.0; if let Some(i) = icon { self.icon(Rect::new(x, r.y + 7.0, 18.0, 18.0), i, ic); x += 26.0; }
        self.text_in(Rect::new(x, r.y, r.right() - 8.0 - x, r.h), label, if selected { TextStyle::CalloutEm } else { TextStyle::Callout }, fg, Align::Left);
        if resp.hovered { self.cursor = Cursor::Pointer; }
        if resp.clicked { self.sound("click"); }
        self.describe(id, "Tab", label, if selected { "selected" } else { "" }); resp
    }

    // ---------- meters ----------
    pub fn meter(&mut self, v: f32, color: Color, r: Rect) {
        if self.valley() { self.vp_meter(r, v, color, (r.x as u32).wrapping_mul(7) ^ r.y as u32); return; }
        let t = self.th.fill_press; self.fill(r, r.h * 0.5, t); let w = (r.w * v.clamp(0.0, 1.0)).max(if v > 0.0 { r.h } else { 0.0 });
        if w > 0.0 { self.fill(Rect::new(r.x, r.y, w, r.h), r.h * 0.5, color); }
    }
    /// Thin progress line with a label; `None` = working, length unknown.
    pub fn progress(&mut self, label: &str, v: Option<f32>) {
        let (ink, acc, track) = (self.th.ink2, self.th.accent, self.th.fill_press);
        if !label.is_empty() { self.label(label, TextStyle::Callout, ink); }
        let r = self.alloc(0.0, 4.0);
        if self.valley() { let t = match v { Some(v) => v, None => if self.a11y().reduce_motion { 0.5 } else { (self.time() * 0.5).fract() } }; self.vp_meter(r.inset_xy(0.0, -2.0), t, acc, 5); return; }
        self.fill(r, 2.0, track);
        match v { Some(v) => self.fill(Rect::new(r.x, r.y, r.w * v.clamp(0.0, 1.0), 4.0), 2.0, acc),
            None => { let t = if self.a11y().reduce_motion { 0.3 } else { (self.time() * 0.6).fract() }; let w = r.w * 0.3; let x = r.x + (r.w + w) * t - w; self.clip(r, |ui| ui.fill(Rect::new(x, r.y, w, 4.0), 2.0, acc)); } }
    }
    /// Property bars with names, strongest first as given.
    pub fn prop_bars(&mut self, props: &[(Prop, u8)]) { for (p, v) in props { self.prop_row(p.name(), *v, *v); } }
    /// The same with a range per property (fusion preview: "somewhere between").
    pub fn prop_ranges(&mut self, props: &[(Prop, u8, u8)]) { for (p, lo, hi) in props { self.prop_row(p.name(), *lo, *hi); } }
    fn prop_row(&mut self, name: &str, lo: u8, hi: u8) {
        let r = self.alloc(0.0, 18.0); let paper = self.on_paper; let (ink, bar, track) = if paper { (self.th.paper_ink2, self.th.paper_ink, self.th.paper_rule) } else { (self.th.ink2, self.th.ink1, self.th.fill_press) };
        self.text_in(Rect::new(r.x, r.y, 88.0, r.h), name, TextStyle::Caption, ink, Align::Left);
        let tr = Rect::new(r.x + 92.0, r.y + 7.0, (r.w - 92.0 - 44.0).max(8.0), 4.0);
        if self.valley() { let y = tr.y + 2.0; let (a, b) = (lo.min(hi) as f32 / 100.0, lo.max(hi) as f32 / 100.0); self.stroke_line(&crate::valley::Pen::ink(0.8).color(self.th.hairline).wobble(0.0), [tr.x, y], [tr.right(), y]); self.stroke_line(&crate::valley::Pen::ink(2.6).seed(lo as u32 + 3).wobble(0.2), [tr.x, y], [tr.x + (tr.w * a).max(3.0), y]); if hi != lo { self.stroke_line(&crate::valley::Pen::pencil(2.6).seed(hi as u32), [tr.x + tr.w * a, y], [tr.x + tr.w * b, y]); }
            let mut s = ArrayString::<32>::new(); let _ = if lo == hi { write!(s, "{hi}") } else { write!(s, "{}\u{2013}{}", lo.min(hi), lo.max(hi)) }; self.text_in(Rect::new(r.right() - 44.0, r.y, 44.0, r.h), &s, TextStyle::NumSmall, ink, Align::Right); return; }
        self.fill(tr, 2.0, track);
        let (a, b) = (lo.min(hi) as f32 / 100.0, lo.max(hi) as f32 / 100.0);
        if lo == hi { self.fill(Rect::new(tr.x, tr.y, (tr.w * b).max(4.0), 4.0), 2.0, fade(bar, 0.85)); }
        else { self.fill(Rect::new(tr.x, tr.y, (tr.w * a).max(4.0), 4.0), 2.0, fade(bar, 0.85)); self.fill(Rect::new(tr.x + tr.w * a, tr.y, (tr.w * (b - a)).max(4.0), 4.0), 2.0, fade(bar, 0.35)); }
        let mut s = ArrayString::<32>::new(); let _ = if lo == hi { write!(s, "{hi}") } else { write!(s, "{}\u{2013}{}", lo.min(hi), lo.max(hi)) };
        self.text_in(Rect::new(r.right() - 44.0, r.y, 44.0, r.h), &s, TextStyle::NumSmall, ink, Align::Right);
    }

    // ---------- game pieces ----------
    /// Inventory cell (48 pt by default).
    pub fn slot(&mut self, key: &str, v: &SlotView) -> Response {
        let id = self.id(key); let r = self.alloc(48.0, 48.0); let resp = self.interact_r(id, r, 10.0); let hv = self.hover_t(id, resp.hovered);
        let (well, hair, acc, ink1) = (mix(self.th.well, rgba(0xFFFFFF, 0.14), hv * 0.6), self.th.hairline, self.th.accent, self.th.ink1); let hw = self.hair();
        if self.valley() { self.vp_pocket(r, v.selected, hv, seed_of(id)); } else {
        self.boxed(r, 10.0, well, hair, hw);
        if v.selected { self.stroke(r.inset(-1.0), 11.0, acc, 2.0); } }
        if v.count > 0 && v.thing.key.is_some() {
            let pad = (r.w * 0.14).round(); self.thing(r.inset(pad), v.thing, v.dim);
            if v.of.is_some() { let chip = match v.of.as_str() { "plank" | "stone" => Thing::block(v.of), _ => Thing::item(v.of) }; self.thing(Rect::new(r.x + 2.0, r.y + 2.0, 15.0, 15.0), chip, v.dim); }
            if v.count > 1 { let mut s = ArrayString::<32>::new(); let _ = write!(s, "{}", v.count); self.with_text_shadow(|ui| ui.text_in(Rect::new(r.x, r.bottom() - 17.0, r.w - 5.0, 14.0), &s, TextStyle::NumSmall, if v.dim { fade(ink1, 0.5) } else { ink1 }, Align::Right)); }
            if let Some(w) = v.wear { let c = if w > 0.75 { self.th.bad } else if w > 0.5 { self.th.warn } else { self.th.good }; let br = Rect::new(r.x + 6.0, r.bottom() - 6.0, r.w - 12.0, 2.5); self.fill(br, 1.25, rgba(0x000000, 0.5)); self.fill(Rect::new(br.x, br.y, br.w * (1.0 - w).clamp(0.0, 1.0), br.h), 1.25, c); }
        }
        if v.digit > 0 { let mut s = ArrayString::<32>::new(); let _ = write!(s, "{}", v.digit); let c = self.th.ink3; self.text(r.x + 5.0, r.y + 2.0, &s, TextStyle::NumSmall, c); }
        resp
    }
    /// Live 3D preview of a person; drag to turn.
    pub fn viewport(&mut self, key: &str, r: Rect, look: &Appearance) -> Response {
        let id = self.id(key); let resp = self.interact_r(id, r, 12.0); let mut yaw = self.value(id, 0.5);
        if resp.held { let last = self.value(Id(id.0 ^ 7), self.mouse[0]); yaw += (self.mouse[0] - last) * 0.012; self.cursor = Cursor::Grab; }
        else if resp.focused && self.input_kind() != InputKind::Mouse { if self.key(UiKey::Left) { yaw -= 0.3; }
        if self.key(UiKey::Right) { yaw += 0.3; } }
        self.set_value(Id(id.0 ^ 7), self.mouse[0]); self.set_value(id, yaw);
        let w = self.th.well; self.fill(r, 12.0, w); self.person(r, look, yaw); resp
    }
    /// A key cap such as `E`.
    pub fn key_cap(&mut self, text: &str) {
        let w = (self.measure(text, TextStyle::Caption) + 12.0).max(22.0).ceil(); let r = self.alloc(w, 20.0); self.key_cap_at(r, text);
    }
    pub fn key_cap_at(&mut self, r: Rect, text: &str) {
        if self.valley() { self.vp_key(r, text); return; }
        let (f, h, ink) = (rgba(0xFFFFFF, 0.14), self.th.hairline, self.th.ink1); let hw = self.hair();
        self.boxed(r, 5.0, f, h, hw); self.text_in(r, text, TextStyle::Caption, ink, Align::Center);
    }
    pub fn key_cap_w(&mut self, text: &str) -> f32 { (self.measure(text, TextStyle::Caption) + 12.0).max(22.0).ceil() }
    pub fn key_hint(&mut self, a: Action) { self.key_cap(key_label(a)); }

    // ---------- sheets ----------
    /// A floating panel above the game or menu: optional dimming, animates in and out, Esc or a click outside asks to close.
    /// Keep calling with `open = false` until `visible` is false.
    pub fn overlay(&mut self, key: &str, r: Rect, m: Material, open: bool, dim: f32, f: impl FnOnce(&mut Ui, Rect)) -> SheetResponse { self.overlay_on(Layer::Sheet, key, r, m, open, dim, f) }
    fn overlay_on(&mut self, layer: Layer, key: &str, r: Rect, m: Material, open: bool, dim: f32, f: impl FnOnce(&mut Ui, Rect)) -> SheetResponse {
        let id = self.id(key); let p = self.presence_id(id.0, open);
        if p <= 0.002 && !open { return SheetResponse::default(); }
        let mut close = false; let was_top = self.prev_block <= layer as usize;
        self.layer(layer, |ui| {
            ui.ids.push(id.0);
            if dim > 0.0 { if ui.valley() { ui.vignette(rgba(0x120C06, (dim * 1.5 * p).min(0.85)), 0.25, 1.15); let c = ui.canvas(); ui.fill(c, 0.0, rgba(0x120C06, dim * 0.35 * p)); } else { let c = ui.canvas(); ui.fill(c, 0.0, rgba(0x000000, dim * p)); } }
            if open && was_top && ui.input.pressed[0] && !r.contains(ui.mouse) && ui.active.0 == 0 { close = true; }
            if r.contains(ui.mouse) { ui.hit_any = true; }
            let paper = m == Material::Paper; let old_paper = ui.on_paper; let old_th = ui.th; ui.on_paper = paper; if paper { ui.th = old_th.on_paper(); }
            ui.with_alpha(p, |ui| ui.with_scale(0.96 + 0.04 * p, r.center(), |ui| { ui.surface(r, 20.0, m); f(ui, r); }));
            ui.on_paper = old_paper; ui.th = old_th;
            if open && was_top && ui.block <= layer as usize && ui.key(UiKey::Escape) { close = true; }
            ui.ids.pop();
        });
        if close { self.sound("close"); }
        SheetResponse { visible: true, close }
    }
    /// The standard sheet of ui.md section 4: scrim, thick glass, header with title and close, hairlines, your content.
    pub fn sheet(&mut self, key: &str, title: &str, open: bool, sidebar: bool, f: impl FnOnce(&mut Ui, &SheetRects)) -> SheetResponse {
        let rects = sheet_rects(self.canvas(), sidebar); let mut x = false;
        let journal = self.valley();
        let mut resp = self.overlay(key, rects.outer, if journal { Material::None } else { Material::Thick }, open, 0.35, |ui, _| {
            let (ink, hair) = (ui.th.ink1, ui.th.hairline);
            if journal { ui.vp_journal(&rects, sidebar); ui.write_max(rects.header.x + 26.0, rects.header.y + 12.0, title, crate::scribe::Typeface::Fell, 30.0, ink, rects.header.w - 110.0);
                if ui.put(Rect::new(rects.header.right() - 46.0, rects.header.y + 14.0, 28.0, 28.0)).icon_button(Icon::Close, "Close").clicked { x = true; }
                f(ui, &rects); return; }
            ui.text_in(Rect::new(rects.header.x + 24.0, rects.header.y + 4.0, rects.header.w - 96.0, rects.header.h - 4.0), title, TextStyle::Title1, ink, Align::Left);
            if ui.put(Rect::new(rects.header.right() - 48.0, rects.header.y + 12.0, 32.0, 32.0)).icon_button(Icon::Close, "Close").clicked { x = true; }
            ui.hline(rects.outer.x, rects.header.bottom(), rects.outer.w, hair); ui.hline(rects.outer.x, rects.footer.y, rects.outer.w, hair);
            if sidebar { ui.vline(rects.sidebar.right(), rects.sidebar.y, rects.sidebar.h, hair); }
            f(ui, &rects);
        });
        resp.close |= x; resp
    }
    /// A small confirm panel in the middle of the screen. Traps focus; Esc closes.
    pub fn modal(&mut self, key: &str, title: &str, open: bool, f: impl FnOnce(&mut Ui)) -> SheetResponse {
        let id = self.id(key); let hid = Id(id.0 ^ 0x4D0D); let h = self.value(hid, 200.0); let c = self.canvas(); let w = 440.0f32.min(c.w - 32.0);
        let r = Rect::new(((c.w - w) * 0.5).round(), ((c.h - h) * 0.45).round().max(16.0), w, h); let mut content = h;
        let resp = self.overlay_on(Layer::Modal, key, r, Material::Thick, open, 0.35, |ui, r| {
            if ui.valley() { ui.vp_pin([r.center()[0], r.y + 9.0]); }
            let ink = ui.th.ink1; let th = ui.text_wrap(Rect::new(r.x + 24.0, r.y + 22.0, r.w - 48.0, 0.0), title, TextStyle::Title2, ink, 3);
            ui.begin_area(Rect::new(r.x + 24.0, r.y + 22.0 + th + 10.0, r.w - 48.0, 1.0e5), 8.0); f(ui); content = 22.0 + th + 10.0 + ui.end_area() + 24.0;
        });
        if resp.visible { self.set_value(hid, content); }
        resp
    }
}


pub fn rgb_to_hsv(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = (((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let mx = r.max(g).max(b); let mn = r.min(g).min(b); let d = mx - mn;
    let h = if d < 1e-5 { 0.0 } else if mx == r { 60.0 * (((g - b) / d).rem_euclid(6.0)) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
    (h, if mx <= 0.0 { 0.0 } else { d / mx * 100.0 }, mx * 100.0)
}
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let (s, v) = (s.clamp(0.0, 100.0) / 100.0, v.clamp(0.0, 100.0) / 100.0); let c = v * s; let hp = h.rem_euclid(360.0) / 60.0; let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) }; let m = v - c;
    let q = |f: f32| ((f + m) * 255.0).round() as u32; q(r) << 16 | q(g) << 8 | q(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(ui: &mut Ui, mouse: [f32; 2], down: bool, pressed: bool, released: bool, keys: &[UiKey], text: &str) {
        ui.begin_frame(&UiInput { size: [1280.0, 720.0], scale: 1.0, dt: 1.0 / 60.0, mouse, down: [down, false, false], pressed: [pressed, false, false], released: [released, false, false], keys: keys.to_vec(), text: text.into(), ..Default::default() }, &A11y::default());
    }
    #[test]
    fn button_clicks_on_release_inside() {
        let mut ui = Ui::new(); let r = Rect::new(100.0, 100.0, 120.0, 36.0); let mut clicks = 0;
        for (m, d, p, rel) in [([150.0, 110.0], false, false, false), ([150.0, 110.0], true, true, false), ([150.0, 110.0], false, false, true), ([150.0, 110.0], true, true, false), ([400.0, 400.0], false, false, true)] {
            frame(&mut ui, m, d, p, rel, &[], ""); if ui.put(r).button("Play", ButtonKind::Primary).clicked { clicks += 1; } ui.end_frame();
        }
        assert_eq!(clicks, 1, "release outside cancels");
    }
    #[test]
    fn keys_move_focus_and_activate() {
        let mut ui = Ui::new(); let mut hit = [0; 3];
        let keys: [&[UiKey]; 6] = [&[UiKey::Down], &[], &[UiKey::Down], &[UiKey::Enter], &[UiKey::Up], &[UiKey::Enter]];
        for k in keys {
            frame(&mut ui, [900.0, 600.0], false, false, false, k, "");
            ui.area(Rect::new(64.0, 100.0, 300.0, 400.0), |ui| { for (i, l) in ["Resume", "History", "Quit"].iter().enumerate() { if ui.menu_row(l).clicked { hit[i] += 1; } } });
            ui.end_frame();
        }
        assert_eq!(hit, [1, 1, 0]);
    }
    #[test]
    fn text_field_edits_and_respects_the_limit() {
        let mut ui = Ui::new(); let mut s = String::new(); let r = Rect::new(10.0, 10.0, 200.0, 36.0); let mut submitted = false;
        let steps: [(&[UiKey], &str, bool); 6] = [(&[], "", true), (&[], "moon wolf", false), (&[UiKey::Backspace], "", false), (&[UiKey::Left, UiKey::Left], "", false), (&[], "XYZ", false), (&[UiKey::Enter], "", false)];
        for (keys, text, click) in steps {
            frame(&mut ui, [50.0, 20.0], click, click, false, keys, text); let resp = ui.put(r).text_field("name", &mut s, "Name", 10, false); submitted |= resp.submitted; ui.end_frame();
            frame(&mut ui, [50.0, 20.0], false, false, click, &[], ""); ui.put(r).text_field("name", &mut s, "Name", 10, false); ui.end_frame();
        }
        assert_eq!(s, "moon wXYol"); assert!(submitted); assert!(ui.typing());
    }
    #[test]
    fn slider_snaps_and_clamps() {
        let mut ui = Ui::new(); let mut v = 1.0f32; let r = Rect::new(0.0, 0.0, 400.0, 36.0);
        frame(&mut ui, [5000.0, 18.0], true, false, false, &[], ""); ui.put(r).slider("Gravity", &mut v, 0.25..=3.0, 0.05, Fmt::Times); ui.end_frame();
        assert_eq!(v, 1.0, "not grabbed");
        let x = 300.0;
        frame(&mut ui, [x, 18.0], true, true, false, &[], ""); ui.put(r).slider("Gravity", &mut v, 0.25..=3.0, 0.05, Fmt::Times); ui.end_frame();
        frame(&mut ui, [9000.0, 18.0], true, false, false, &[], ""); let c = ui.put(r).slider("Gravity", &mut v, 0.25..=3.0, 0.05, Fmt::Times).changed; ui.end_frame();
        assert!(c); assert_eq!(v, 3.0);
        let mut s = ArrayString::<32>::new(); Fmt::Named(&[(0.0, "Still"), (50.0, "Slow"), (100.0, "Normal")]).write(60.0, &mut s); assert_eq!(&s[..], "Slow");
    }
    #[test]
    fn hsv_round_trip() { for c in [0xF0B45Cu32, 0x7FB2D9, 0x000000, 0xFFFFFF, 0x3A2A22] { let (h, s, v) = rgb_to_hsv(c); let d = hsv_to_rgb(h, s, v); for sh in [16, 8, 0] { assert!(((c >> sh & 255) as i32 - (d >> sh & 255) as i32).abs() <= 1, "{c:06X} -> {d:06X}"); } } }
}
