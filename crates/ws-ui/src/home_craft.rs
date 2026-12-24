//! Things from the valley the menus are made of (docs/ART_UI.md): planks, paper, a leather-bound journal, stamped
//! tags, ink rings, brass pins, picture frames. Built from plain boxes and text so they work with any renderer;
//! where the ws-ui lead's shader materials exist they can replace the fills here one function at a time.
//! Light comes from the upper left, like the world's.
use crate::*;

pub const PAPER: u32 = 0xEFE6D2;
pub const PAPER_LIT: u32 = 0xF5EEDD;
pub const PAPER_DIM: u32 = 0xE0D5BC;
pub const INK: u32 = 0x2A2620;
pub const RED_INK: u32 = 0x9E3B2E;
pub const LEATHER: u32 = 0x4B2B24;
pub const LEATHER_LIT: u32 = 0x6A4034;
pub const WOOD: u32 = 0xB9976B;
pub const WOOD_LIT: u32 = 0xD2B588;
pub const WOOD_DARK: u32 = 0x7C5C3D;
pub const WOOD_OLD: u32 = 0x94806A;
pub const PAINT: u32 = 0xEDE3C8;
pub const PAINT_INK: u32 = 0x24403F;
pub const BRASS: u32 = 0xC29A4E;
pub const LINEN: u32 = 0xCFC3A6;

/// Handwriting until the embedded hand lands: the book italic.
pub const HAND: TextStyle = TextStyle::BookItalic;

/// Repeatable 0..1 for grain, wobble and the like. Never time based: a board looks the same every frame.
pub fn h01(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B).wrapping_add(0x27D4_EB2F);
    x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A_2D39); x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Run `f` with dark ink on a light page: every widget picks its colours from the theme.
pub fn on_paper(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    let (old_th, old) = (ui.th, ui.on_paper);
    ui.th = old_th.on_paper(); ui.on_paper = true;
    f(ui);
    ui.th = old_th; ui.on_paper = old;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wood { /** planed paleleaf */ Fresh, /** grey from weather */ Old, /** freshly painted */ Painted, Dark }

/// A sawn plank lying flat to the screen: lit top edge, shaded bottom edge, a few grain lines, end grain.
pub fn plank(ui: &mut Ui, r: Rect, wood: Wood, seed: u32) {
    let (top, bottom, grain) = match wood {
        Wood::Fresh => (WOOD_LIT, WOOD, WOOD_DARK), Wood::Old => (0xA9977F, WOOD_OLD, 0x5F5244),
        Wood::Painted => (0xF6EED8, PAINT, 0xB9AB8A), Wood::Dark => (0x8A6846, 0x6B4E33, 0x3E2C1C),
    };
    ui.shadow(r.offset(2.0, 4.0), 3.0, 6.0, rgba(0x000000, 0.3));
    ui.gradient(r, 2.5, rgb(top), rgb(bottom));
    // Grain: long thin strokes that stop short of the ends, never evenly spaced.
    let n = (r.h / 9.0).clamp(2.0, 9.0) as u32;
    for i in 0..n {
        let y = r.y + 4.0 + (r.h - 8.0) * ((i as f32 + h01(seed, i)) / n as f32);
        let x0 = r.x + 6.0 + h01(seed, i + 40) * r.w * 0.3;
        let x1 = r.right() - 6.0 - h01(seed, i + 80) * r.w * 0.3;
        if x1 > x0 { ui.fill(Rect::new(x0, y, x1 - x0, 1.0), 0.5, rgba(grain, 0.16 + 0.14 * h01(seed, i + 120))); }
    }
    // Edges: light catches the top, the underside is in shade, the sawn ends are darker.
    ui.fill(Rect::new(r.x + 2.0, r.y, r.w - 4.0, 1.0), 0.0, rgba(0xFFFFFF, 0.28));
    ui.fill(Rect::new(r.x + 2.0, r.bottom() - 1.5, r.w - 4.0, 1.5), 0.0, rgba(0x000000, 0.22));
    ui.fill(Rect::new(r.x, r.y + 1.0, 2.5, r.h - 2.0), 1.0, rgba(grain, 0.55));
    ui.fill(Rect::new(r.right() - 2.5, r.y + 1.0, 2.5, r.h - 2.0), 1.0, rgba(grain, 0.7));
}

/// A wooden peg or nail head.
pub fn peg(ui: &mut Ui, x: f32, y: f32, d: f32) {
    ui.fill(Rect::new(x - d * 0.5 + 0.5, y - d * 0.5 + 1.0, d, d), d * 0.5, rgba(0x000000, 0.3));
    ui.gradient(Rect::new(x - d * 0.5, y - d * 0.5, d, d), d * 0.5, rgb(0x6B5038), rgb(0x3F2E20));
    ui.fill(Rect::new(x - d * 0.22, y - d * 0.3, d * 0.3, d * 0.3), d * 0.15, rgba(0xFFFFFF, 0.25));
}

/// A brass pin holding paper to a board.
pub fn pin(ui: &mut Ui, x: f32, y: f32) {
    ui.fill(Rect::new(x - 3.0, y - 2.0, 9.0, 9.0), 4.5, rgba(0x000000, 0.28));
    ui.gradient(Rect::new(x - 4.5, y - 4.5, 9.0, 9.0), 4.5, rgb(0xE2BE72), rgb(0x9A7534));
    ui.fill(Rect::new(x - 2.5, y - 3.0, 3.0, 3.0), 1.5, rgba(0xFFFFFF, 0.55));
}

/// A sheet of paper lying on whatever is behind it. Slightly lighter where the light falls.
pub fn paper(ui: &mut Ui, r: Rect, seed: u32) {
    ui.shadow(r.offset(2.0, 5.0), 3.0, 9.0, rgba(0x000000, 0.28));
    ui.gradient(r, 2.0, rgb(PAPER_LIT), rgb(PAPER));
    // Fibre: a handful of short pale flecks.
    for i in 0..((r.w * r.h / 9000.0) as u32).min(40) {
        let (x, y) = (r.x + 6.0 + h01(seed, i) * (r.w - 16.0), r.y + 6.0 + h01(seed, i + 500) * (r.h - 12.0));
        ui.fill(Rect::new(x, y, 3.0 + 5.0 * h01(seed, i + 900), 1.0), 0.5, rgba(0x8A7A58, 0.09));
    }
    ui.fill(Rect::new(r.x + 1.0, r.bottom() - 1.5, r.w - 2.0, 1.5), 0.0, rgba(0x6B5A3A, 0.16));
    ui.fill(Rect::new(r.right() - 1.5, r.y + 1.0, 1.5, r.h - 2.0), 0.0, rgba(0x6B5A3A, 0.12));
}

/// A ruled line to write on.
pub fn rule(ui: &mut Ui, x: f32, y: f32, w: f32) { ui.fill(Rect::new(x, y, w, 1.0), 0.0, rgba(INK, 0.22)); }

/// A ring of ink drawn round a chosen word: two passes that do not quite meet, like a pen going round twice.
pub fn ink_ring(ui: &mut Ui, r: Rect, color: u32, weight: f32) {
    let rad = (r.h * 0.5).min(14.0);
    ui.stroke(r, rad, rgba(color, 0.9), 1.4 * weight);
    ui.stroke(Rect::new(r.x - 1.5, r.y + 1.0, r.w + 2.5, r.h - 0.5), rad, rgba(color, 0.3), 1.0 * weight);
}

/// A word you can choose. Chosen = ringed in ink; otherwise plain, darker when pointed at.
pub fn word(ui: &mut Ui, key: &str, r: Rect, label: &str, chosen: bool, style: TextStyle) -> Response {
    let id = ui.id(key);
    let resp = ui.interact_r(id, r, r.h * 0.5);
    let th = ui.th;
    let c = if chosen || resp.hovered { th.ink1 } else { th.ink2 };
    if chosen { ink_ring(ui, r, INK, 1.0); } else if resp.hovered { ui.fill(Rect::new(r.x + 10.0, r.bottom() - 5.0, r.w - 20.0, 1.0), 0.0, rgba(INK, 0.35)); }
    ui.text_in(r.inset_xy(4.0, 0.0), label, style, c, Align::Center);
    if resp.clicked { ui.sound("click"); }
    resp
}

/// A row of words, one ringed. Returns true when the choice changed. Widths follow the words.
pub fn words_row(ui: &mut Ui, key: &str, r: Rect, labels: &[&str], sel: &mut usize, style: TextStyle) -> bool {
    let n = labels.len().max(1) as f32;
    let mut text_w = 0.0; for l in labels { text_w += ui.measure(l, style); }
    // Room round each word for its ring; tighter when the row is full.
    let pad = ((r.w - text_w - 4.0 * (n - 1.0)) / n).clamp(12.0, 26.0);
    let mut x = r.x; let mut changed = false;
    ui.push_id(key, |ui| {
        for (i, l) in labels.iter().enumerate() {
            let w = (ui.measure(l, style) + pad).ceil();
            if word(ui, l, Rect::new(x, r.y, w, r.h), l, *sel == i, style).clicked && *sel != i { *sel = i; changed = true; }
            x += w + 4.0;
        }
    });
    changed
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tag { /** the one thing this screen is for: red stamp */ Stamp, Plain, /** destructive: red ink */ Red, /** just words */ Quiet }

/// A paper tag that presses in: the button of this game.
pub fn tag(ui: &mut Ui, label: &str, r: Rect, kind: Tag) -> Response {
    let id = ui.id(label);
    let resp = ui.interact_r(id, r, 4.0);
    let press = ui.spring(label, if resp.held { 1.0 } else { 0.0 }, 0.12, 0.8);
    let off = ui.disabled > 0;
    ui.with_scale(1.0 - 0.03 * press, r.center(), |ui| {
        let hot = resp.hovered || resp.focused;
        match kind {
            Tag::Quiet => {
                ui.text_in(r, label, TextStyle::BookEm, rgba(INK, if hot { 1.0 } else { 0.72 }), Align::Center);
                if hot { rule(ui, r.x + 12.0, r.bottom() - 9.0, r.w - 24.0); }
            }
            _ => {
                if !off { ui.shadow(r.offset(1.0, 3.0 - 2.0 * press), 3.0, 5.0, rgba(0x000000, 0.26)); }
                ui.gradient(r, 3.0, rgb(if hot { 0xFBF5E6 } else { PAPER_LIT }), rgb(if hot { PAPER_LIT } else { PAPER }));
                let ink = if kind == Tag::Plain { INK } else { RED_INK };
                if kind == Tag::Stamp {
                    // A rubber stamp: heavy frame, a second thin one inside, letters in the same red.
                    ui.stroke(r.inset(3.0), 2.0, rgba(ink, 0.92), 2.0);
                    ui.stroke(r.inset(7.0), 1.0, rgba(ink, 0.5), 1.0);
                } else {
                    ui.stroke(r.inset(0.5), 3.0, rgba(INK, 0.38), 1.0);
                }
                // The string hole of a tag.
                let hole = kind != Tag::Stamp && r.w > 90.0;
                if hole { ui.fill(Rect::new(r.x + 8.0, r.y + r.h * 0.5 - 2.5, 5.0, 5.0), 2.5, rgba(INK, 0.3)); }
                // A stamp is set as large as the word allows; a long one drops to the text face rather than being cut.
                let big = kind == Tag::Stamp && ui.measure(label, TextStyle::BookTitle) <= r.w - 30.0;
                let tr = if hole { Rect::new(r.x + 18.0, r.y, r.w - 26.0, r.h) } else { r.inset_xy(12.0, 0.0) };
                ui.text_in(tr, label, if big { TextStyle::BookTitle } else { TextStyle::BookEm }, rgb(ink), Align::Center);
            }
        }
    });
    if resp.clicked { ui.sound("click"); }
    resp
}

/// An open leather-bound journal filling `r`. Returns the writable part of the left and right page.
pub fn journal(ui: &mut Ui, r: Rect) -> (Rect, Rect) {
    // Boards: leather showing round the page block, lighter at the worn corners, a stitched edge.
    ui.shadow(r.offset(0.0, 10.0), 12.0, 12.0, rgba(0x000000, 0.3));
    ui.gradient(r, 10.0, rgb(LEATHER_LIT), rgb(LEATHER));
    ui.stroke(r.inset(4.0), 7.0, rgba(0xD9B98A, 0.22), 1.0);
    for (cx, cy) in [(r.x, r.y), (r.right() - 26.0, r.y), (r.x, r.bottom() - 26.0), (r.right() - 26.0, r.bottom() - 26.0)] { ui.fill(Rect::new(cx, cy, 26.0, 26.0), 10.0, rgba(0xC89B6C, 0.16)); }
    // Page block: a sliver of stacked pages under each side, then the two top pages.
    let b = r.inset_xy(12.0, 10.0);
    let mid = b.x + b.w * 0.5;
    ui.fill(Rect::new(b.x, b.y + 3.0, b.w, b.h), 3.0, rgb(0xC9BD9F));
    ui.fill(Rect::new(b.x + 1.5, b.y + 1.5, b.w - 3.0, b.h), 3.0, rgb(0xDDD2B6));
    let (lp, rp) = (Rect::new(b.x + 3.0, b.y, mid - b.x - 3.0, b.h), Rect::new(mid, b.y, b.right() - 3.0 - mid, b.h));
    ui.gradient(lp, 2.0, rgb(PAPER_LIT), rgb(PAPER));
    ui.gradient(rp, 2.0, rgb(PAPER_LIT), rgb(PAPER));
    // Gutter: the pages curve down into the binding. Whole-pixel strips, darkest at the fold.
    let px = ui.hair();
    let n = (22.0 / px).round().max(4.0) as u32;
    for i in 0..n {
        let t = 1.0 - i as f32 / n as f32;
        let a = 0.2 * t * t;
        ui.fill(Rect::new(mid + i as f32 * px, b.y, px, b.h), 0.0, rgba(0x3A2C1A, a));
        ui.fill(Rect::new(mid - (i + 1) as f32 * px, b.y, px, b.h), 0.0, rgba(0x3A2C1A, a * 0.8));
    }
    (Rect::new(lp.x + 28.0, lp.y + 24.0, lp.w - 28.0 - 30.0, lp.h - 44.0), Rect::new(rp.x + 30.0, rp.y + 24.0, rp.w - 30.0 - 28.0, rp.h - 44.0))
}

/// A ribbon bookmark hanging out of the top of the book at `x`.
pub fn ribbon(ui: &mut Ui, x: f32, y: f32, len: f32, color: u32) {
    ui.fill(Rect::new(x + 1.0, y, 12.0, len + 1.0), 1.0, rgba(0x000000, 0.2));
    ui.gradient(Rect::new(x, y, 12.0, len), 1.0, rgb(color), rgba(color, 0.86));
    ui.fill(Rect::new(x, y, 2.0, len), 0.0, rgba(0xFFFFFF, 0.18));
}

/// A wooden picture frame round `r` (the picture area). Draw the picture after this.
pub fn frame(ui: &mut Ui, r: Rect, seed: u32, lifted: f32) {
    let o = r.inset(-9.0);
    ui.shadow(o.offset(3.0, 6.0 + 6.0 * lifted), 2.0, 8.0 + 6.0 * lifted, rgba(0x000000, 0.34));
    let dark = h01(seed, 3) > 0.5;
    ui.gradient(o, 2.0, rgb(if dark { 0x8A6846 } else { WOOD_LIT }), rgb(if dark { 0x64492F } else { WOOD }));
    ui.stroke(o, 2.0, rgba(0x000000, 0.25), 1.0);
    ui.fill(Rect::new(o.x + 1.0, o.y + 1.0, o.w - 2.0, 1.0), 0.0, rgba(0xFFFFFF, 0.3));
    // Mitre joints and the inner lip in shade.
    ui.fill(r.inset(-2.0), 1.0, rgba(0x20160C, 0.55));
}

/// A small paper note for one question, above everything else. Esc or a click outside closes.
pub fn slip(ui: &mut Ui, key: &str, title: &str, open: bool, f: impl FnOnce(&mut Ui)) -> SheetResponse {
    let id = ui.id(key);
    let p = ui.presence(key, open);
    if p <= 0.002 && !open { return SheetResponse::default(); }
    let hid = Id(id.0 ^ 0x51_1F);
    let h = ui.value(hid, 190.0);
    let c = ui.canvas();
    let w = 440.0f32.min(c.w - 32.0);
    let r = Rect::new(((c.w - w) * 0.5).round(), ((c.h - h) * 0.42).round().max(16.0), w, h);
    let mut close = false;
    let mut content = h;
    ui.layer(Layer::Modal, |ui| {
        ui.push_id(key, |ui| {
            ui.fill(c, 0.0, rgba(0x000000, 0.4 * p));
            let mouse = ui.mouse();
            if open && ui.input().pressed[0] && !r.contains(mouse) { close = true; }
            // Claim the pointer over the note so nothing underneath reacts.
            ui.interact(Id(id.0 ^ 0xB10C), r);
            ui.with_alpha(p, |ui| ui.with_scale(0.96 + 0.04 * p, r.center(), |ui| {
                paper(ui, r, id.0 as u32);
                on_paper(ui, |ui| {
                    let th = ui.th;
                    let th_h = ui.text_wrap(Rect::new(r.x + 26.0, r.y + 22.0, r.w - 52.0, 0.0), title, TextStyle::BookTitle, th.ink1, 3);
                    let top = r.y + 22.0 + th_h + 8.0;
                    ui.area(Rect::new(r.x + 26.0, top, r.w - 52.0, 1.0e5), |ui| {
                        f(ui);
                        content = ui.avail().y - r.y + 16.0;
                    });
                });
            }));
            if open && ui.key(UiKey::Escape) { close = true; }
        });
    });
    ui.set_value(hid, content);
    if close { ui.sound("close"); }
    SheetResponse { visible: true, close }
}

/// Carved lettering: a dark cut with a thin lit lower edge.
pub fn carved(ui: &mut Ui, r: Rect, s: &str, style: TextStyle, cut: Color, align: Align) {
    ui.text_in(r.offset(0.6, 1.0), s, style, rgba(0xFFF6DC, 0.32), align);
    ui.text_in(r, s, style, cut, align);
}
