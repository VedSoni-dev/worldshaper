//! Things from the valley the menus are made of (docs/ART_UI.md): planks, paper, a leather-bound journal, stamped
//! tags, ink rings, brass pins, picture frames. Each is a few `Sheet`s of a material plus ink (docs/build/ui-materials.md).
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
/// The wood material's own colour and the tints the boards use (for contrast checks).
pub const WOOD_BASE: u32 = 0xB58D5C;
pub const WOOD_TINT_OLD: u32 = 0x9E9A92;
pub const WOOD_TINT_DARK: u32 = 0xA98A72;
/// Lettering paint: cream on dark boards, umber on pale ones.
pub const LETTER_CREAM: u32 = 0xF6EFDD;
pub const LETTER_UMBER: u32 = 0x2A1C10;
pub const PAINT_INK: u32 = 0x24403F;
pub const BRASS: u32 = 0xC29A4E;
pub const LINEN: u32 = 0xCFC3A6;

/// The size people write at in notes and on scraps.
pub const HAND_PT: f32 = 16.0;
/// One line in someone's hand inside `r` (cut with an ellipsis rather than spilling).
pub fn hand_in(ui: &mut Ui, r: Rect, s: &str, color: Color, align: Align) { ui.write_in(r, s, Typeface::Hand, HAND_PT, color, align); }
pub fn hand_w(ui: &mut Ui, s: &str) -> f32 { ui.face_measure(s, Typeface::Hand, HAND_PT) }
/// A handwritten line taking space from the layout.
pub fn hand_label(ui: &mut Ui, s: &str, color: Color) { let r = ui.alloc(0.0, 22.0); hand_in(ui, r, s, color, Align::Left); }
pub fn hand_h(ui: &mut Ui, s: &str, w: f32) -> f32 { ui.face_wrap_height(s, Typeface::Hand, HAND_PT, 21.0, w) }
/// Handwriting wrapped inside `r`.
pub fn hand_wrap(ui: &mut Ui, r: Rect, s: &str, color: Color, max_lines: u32) -> f32 { ui.write_wrap(r, s, Typeface::Hand, HAND_PT, 21.0, color, max_lines, 1.0) }
/// A handwritten paragraph taking space from the layout.
pub fn hand_par(ui: &mut Ui, s: &str, color: Color) { let w = ui.avail().w; let h = hand_h(ui, s, w); let r = ui.alloc(0.0, h); hand_wrap(ui, r, s, color, 1000); }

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

/// A sawn plank: the wood material, a little thick, casting a small shadow on whatever is behind.
pub fn plank(ui: &mut Ui, r: Rect, wood: Wood, seed: u32) {
    let tint = match wood { Wood::Fresh | Wood::Painted => rgb(0xFFFFFF), Wood::Old => rgb(WOOD_TINT_OLD), Wood::Dark => rgb(WOOD_TINT_DARK) };
    ui.stuff(r, Stuff::Wood).radius(2.0).seed(seed).tint(tint).lift(3.0).thick(3.0).draw();
    if wood == Wood::Painted {
        // One coat of limewash: the grain still shows through, the ends are left bare.
        ui.fill(Rect::new(r.x + 3.0, r.y + 1.0, r.w - 6.0, r.h - 2.0), 1.5, rgba(PAINT, 0.86));
    }
}

/// A wooden peg or nail head.
pub fn peg(ui: &mut Ui, x: f32, y: f32, d: f32) {
    ui.fill(Rect::new(x - d * 0.5 + 0.5, y - d * 0.5 + 1.0, d, d), d * 0.5, rgba(0x000000, 0.3));
    ui.gradient(Rect::new(x - d * 0.5, y - d * 0.5, d, d), d * 0.5, rgb(0x6B5038), rgb(0x3F2E20));
    ui.fill(Rect::new(x - d * 0.22, y - d * 0.3, d * 0.3, d * 0.3), d * 0.15, rgba(0xFFFFFF, 0.25));
}

/// A brass pin holding paper to a board.
pub fn pin(ui: &mut Ui, x: f32, y: f32) { ui.stuff(Rect::new(x - 4.5, y - 4.5, 9.0, 9.0), Stuff::Brass).radius(4.5).lift(1.5).seed(x as u32).draw(); }

/// A sheet of hand-made paper lying on whatever is behind it.
pub fn paper(ui: &mut Ui, r: Rect, seed: u32) { ui.stuff(r, Stuff::Paper).edge(Edge::Deckle).radius(1.5).lift(4.0).curl(0.35).seed(seed).draw(); }
/// A cut scrap or tag: straight edges, lying closer.
pub fn scrap(ui: &mut Ui, r: Rect, seed: u32, lift: f32) { ui.stuff(r, Stuff::Paper).radius(1.5).lift(lift).seed(seed).draw(); }

/// A line ruled by hand to write on.
pub fn rule(ui: &mut Ui, x: f32, y: f32, w: f32) { let pen = Pen::ink(0.8).color(rgba(INK, 0.3)).seed((x + y) as u32).wobble(0.25); ui.stroke_line(&pen, [x, y], [x + w, y]); }

/// A ring of ink drawn round a chosen word or entry, by hand: it overshoots where it began.
pub fn ink_ring(ui: &mut Ui, r: Rect, color: u32, weight: f32) {
    let pen = Pen::ink(1.5 * weight).color(rgba(color, 0.92)).seed((r.x * 3.0 + r.y) as u32).wobble(0.6);
    if r.w < r.h * 5.0 { ui.stroke_ellipse(&pen, r.inset_xy(-3.0, -1.0)); return; }
    // Long things get a rounded loop rather than a flat oval.
    let k = (r.h * 0.5).min(16.0);
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let pts = [[x0 + k, y0], [(x0 + x1) * 0.5, y0 - 0.8], [x1 - k, y0], [x1 - k * 0.3, y0 + k * 0.3], [x1, (y0 + y1) * 0.5], [x1 - k * 0.3, y1 - k * 0.3], [x1 - k, y1], [(x0 + x1) * 0.5, y1 + 0.8], [x0 + k, y1], [x0 + k * 0.3, y1 - k * 0.3], [x0, (y0 + y1) * 0.5], [x0 + k * 0.3, y0 + k * 0.3]];
    ui.stroke_loop(&pen, &pts);
}

/// A word you can choose. Chosen = ringed in ink; otherwise plain, darker when pointed at.
pub fn word(ui: &mut Ui, key: &str, r: Rect, label: &str, chosen: bool, style: TextStyle) -> Response {
    let id = ui.id(key);
    let resp = ui.interact_r(id, r, r.h * 0.5);
    let th = ui.th;
    let c = if chosen || resp.hovered { th.ink1 } else { th.ink2 };
    if chosen { ink_ring(ui, r.inset_xy(0.0, 1.0), INK, 1.0); } else if resp.hovered { rule(ui, r.x + 10.0, r.bottom() - 5.0, r.w - 20.0); }
    ui.text_in(r.inset_xy(4.0, 0.0), label, style, c, Align::Center);
    if resp.clicked { ui.sound("click"); }
    resp
}

/// A row of words, one ringed. Returns true when the choice changed. Widths follow the words.
pub fn words_row(ui: &mut Ui, key: &str, r: Rect, labels: &[&str], sel: &mut usize, style: TextStyle) -> bool {
    let mut changed = false;
    let mut cells = [Rect::ZERO; 12];
    let n = words_rects(ui, r, labels, style, &mut cells);
    ui.push_id(key, |ui| {
        for (i, l) in labels.iter().enumerate().take(n) {
            if word(ui, l, cells[i], l, *sel == i, style).clicked && *sel != i { *sel = i; changed = true; }
        }
    });
    changed
}
/// Where each word of a `words_row` sits (up to 12). Returns how many.
pub fn words_rects(ui: &mut Ui, r: Rect, labels: &[&str], style: TextStyle, out: &mut [Rect; 12]) -> usize {
    let n = labels.len().min(12);
    let mut text_w = 0.0; for l in &labels[..n] { text_w += ui.measure(l, style); }
    // Room round each word for its ring; tighter when the row is full.
    let pad = ((r.w - text_w - 4.0 * (n as f32 - 1.0)) / n.max(1) as f32).clamp(12.0, 26.0);
    let mut x = r.x;
    for (i, l) in labels[..n].iter().enumerate() { let w = (ui.measure(l, style) + pad).ceil(); out[i] = Rect::new(x, r.y, w, r.h); x += w + 4.0; }
    n
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tag { /** the one thing this screen is for: red stamp */ Stamp, Plain, /** destructive: red ink */ Red, /** just words */ Quiet }

/// A paper tag that presses in: the button of this game.
pub fn tag(ui: &mut Ui, label: &str, r: Rect, kind: Tag) -> Response {
    let id = ui.id(label);
    let resp = ui.interact_r(id, r, 4.0);
    let press = ui.spring(label, if resp.held { 1.0 } else { 0.0 }, 0.12, 0.8);
    let off = ui.disabled > 0;
    let hot = resp.hovered || resp.focused;
    let seed = id.0 as u32;
    ui.with_scale(1.0 - 0.03 * press, r.center(), |ui| match kind {
        Tag::Quiet => {
            ui.write_in(r, label, Typeface::Fell, 19.0, rgba(INK, if hot { 1.0 } else { 0.74 }), Align::Center);
            if hot { rule(ui, r.x + 10.0, r.bottom() - 8.0, r.w - 20.0); }
        }
        Tag::Stamp => {
            // Stamped in red on a cut slip: a heavy ruled frame, a thin one inside, small capitals.
            scrap(ui, r, seed, if off { 0.5 } else { 3.0 - 2.4 * press + if hot { 1.0 } else { 0.0 } });
            let red = rgba(RED_INK, 0.94);
            ui.stroke_rect(&Pen::ink(2.2).color(red).seed(seed).wobble(0.3), r.inset(5.0));
            ui.stroke_rect(&Pen::ink(0.9).color(rgba(RED_INK, 0.6)).seed(seed + 5).wobble(0.3), r.inset(9.0));
            let size = if ui.face_measure(label, Typeface::FellSc, 21.0) <= r.w - 34.0 { 21.0 } else { 17.0 };
            ui.write_in(r.inset_xy(14.0, 0.0), label, Typeface::FellSc, size, red, Align::Center);
        }
        _ => {
            scrap(ui, r, seed, if off { 0.5 } else { 2.5 - 2.0 * press + if hot { 1.0 } else { 0.0 } });
            let hole = r.w > 90.0;
            if hole { ui.fill(Rect::new(r.x + 8.0, r.y + r.h * 0.5 - 2.5, 5.0, 5.0), 2.5, rgba(0x2A1E12, 0.55)); }
            let tr = if hole { Rect::new(r.x + 18.0, r.y, r.w - 26.0, r.h) } else { r.inset_xy(10.0, 0.0) };
            ui.write_in(tr, label, Typeface::Fell, 19.0, rgb(if kind == Tag::Red { RED_INK } else { INK }), Align::Center);
        }
    });
    if resp.hovered { ui.cursor = Cursor::Pointer; }
    if resp.clicked { ui.sound("click"); }
    resp
}

/// The writable part of the left and right page of a journal filling `r`. Pure: the bot script and tests use it too.
pub fn journal_pages(r: Rect) -> (Rect, Rect) {
    let b = r.inset_xy(15.0, 13.0);
    let mid = (b.x + b.w * 0.5).round();
    let (lp, rp) = (Rect::new(b.x, b.y, mid - b.x, b.h), Rect::new(mid, b.y, b.right() - mid, b.h));
    (Rect::new(lp.x + 30.0, lp.y + 24.0, lp.w - 30.0 - 32.0, lp.h - 44.0), Rect::new(rp.x + 32.0, rp.y + 24.0, rp.w - 32.0 - 30.0, rp.h - 44.0))
}

/// An open leather-bound journal filling `r`. Returns the writable part of the left and right page.
pub fn journal(ui: &mut Ui, r: Rect) -> (Rect, Rect) {
    // Boards: leather showing round the page block, stitched along the edge.
    ui.stuff(r, Stuff::Leather).radius(9.0).edge(Edge::Stitched).lift(8.0).thick(5.0).seed(17).draw();
    // Page block: the pages under each side show as thickness, then the two top pages.
    let b = r.inset_xy(15.0, 13.0);
    let mid = (b.x + b.w * 0.5).round();
    let (lp, rp) = (Rect::new(b.x, b.y, mid - b.x, b.h), Rect::new(mid, b.y, b.right() - mid, b.h));
    ui.stuff(lp, Stuff::Paper).radius(2.0).thick(4.0).seed(23).sides(SIDE_TOP | SIDE_BOTTOM | SIDE_LEFT).draw();
    ui.stuff(rp, Stuff::Paper).radius(2.0).thick(4.0).seed(29).sides(SIDE_TOP | SIDE_BOTTOM | SIDE_RIGHT).draw();
    // Gutter: the pages curve down into the binding. Whole-pixel strips, darkest at the fold.
    let px = ui.hair();
    let n = (26.0 / px).round().max(4.0) as u32;
    for i in 0..n {
        let t = 1.0 - i as f32 / n as f32;
        let a = 0.22 * t * t;
        ui.fill(Rect::new(mid + i as f32 * px, b.y, px, b.h), 0.0, rgba(0x3A2C1A, a));
        ui.fill(Rect::new(mid - (i + 1) as f32 * px, b.y, px, b.h), 0.0, rgba(0x3A2C1A, a * 0.8));
    }
    journal_pages(r)
}

/// A ribbon bookmark hanging out of the top of the book at `x`.
pub fn ribbon(ui: &mut Ui, x: f32, y: f32, len: f32, color: u32) { ui.stuff(Rect::new(x, y, 13.0, len), Stuff::Cloth).tint(rgb(color)).edge(Edge::Notched).sides(SIDE_BOTTOM).lift(1.5).seed(color).draw(); }

/// A wooden picture frame round `r` (the picture area). Draw the picture after this.
pub fn frame(ui: &mut Ui, r: Rect, seed: u32, lifted: f32) {
    let dark = h01(seed, 3) > 0.5;
    ui.stuff(r.inset(-10.0), Stuff::Wood).radius(1.5).seed(seed).tint(if dark { rgb(0x9C7C66) } else { rgb(0xFFFFFF) }).lift(3.0 + 5.0 * lifted).thick(3.0).draw();
    // The inner lip, in shade.
    ui.fill(r.inset(-2.0), 1.0, rgba(0x20160C, 0.6));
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
            // Being on the modal layer already keeps the pointer from whatever is underneath.
            ui.with_alpha(p, |ui| ui.with_scale(0.96 + 0.04 * p, r.center(), |ui| {
                ui.stuff(r, Stuff::Paper).edge(Edge::Torn).sides(SIDE_TOP).radius(1.5).lift(7.0).curl(0.4).seed(id.0 as u32).draw();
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

/// Lettering cut into a board and then painted in: the paint is what you read, the cut gives it an edge.
pub fn painted(ui: &mut Ui, r: Rect, s: &str, style: TextStyle, paint: Color, cut: Color, align: Align) {
    ui.text_in(r.offset(0.6, 0.9), s, style, cut, align);
    ui.text_in(r, s, style, paint, align);
}

/// WCAG contrast ratio of two sRGB colours (0xRRGGBB).
pub fn contrast(a: u32, b: u32) -> f32 {
    let lum = |c: u32| { let f = |v: u32| { let x = (v & 255) as f32 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(c >> 16) + 0.7152 * f(c >> 8) + 0.0722 * f(c) };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// `base` multiplied by `tint`, the way a tinted `Sheet` comes out.
pub fn tinted(base: u32, tint: u32) -> u32 { let m = |s: u32| ((base >> s & 255) * (tint >> s & 255) / 255) << s; m(16) | m(8) | m(0) }

/// Carved lettering: a dark cut with a thin lit lower edge.
pub fn carved(ui: &mut Ui, r: Rect, s: &str, style: TextStyle, cut: Color, align: Align) {
    ui.text_in(r.offset(0.6, 1.0), s, style, rgba(0xFFF6DC, 0.32), align);
    ui.text_in(r, s, style, cut, align);
}
