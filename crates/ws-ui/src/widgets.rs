//! The `Ui` context and widgets.
//! Immediate mode: screens call widget functions every frame; `Ui` keeps only what must survive a frame
//! (focus, springs, scroll offsets, the text being edited, the glyph atlas). Controls live in `controls.rs`.
use crate::draw::*;
use crate::icons::Icon;
use crate::scribe::Scribe;
use crate::text::{Fonts, TextStyle};
use crate::valley::UiStyle;
use rustc_hash::FxHashMap;
use std::hash::{Hash, Hasher};
use ws_types::*;

pub type Color = [u8; 4];
pub const CLEAR: Color = [0, 0, 0, 0];
pub const fn rgb(hex: u32) -> Color { [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255] }
pub fn rgba(hex: u32, a: f32) -> Color { [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, (a.clamp(0.0, 1.0) * 255.0).round() as u8] }
/// Multiply a colour's alpha.
pub fn fade(c: Color, a: f32) -> Color { [c[0], c[1], c[2], (c[3] as f32 * a.clamp(0.0, 1.0)).round() as u8] }
pub fn mix(a: Color, b: Color, t: f32) -> Color { let t = t.clamp(0.0, 1.0); let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8; [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])] }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)] pub struct Id(pub u64);
#[derive(Clone, Copy, Debug, Default)]
pub struct Response { pub rect: Rect, pub hovered: bool, pub focused: bool, pub held: bool, pub clicked: bool, pub secondary: bool, pub changed: bool, /** Enter in a text field */ pub submitted: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Material { None, Thin, Regular, Thick, Paper }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum ButtonKind { Primary, Normal, Quiet, Danger }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum InputKind { Mouse, Keys, Pad }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Align { Left, Center, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum ToastKind { Info, Good, Warn, Bad }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum Cursor { #[default] Default, Pointer, Text, Grab }
/// Painter's order between layers; a layer at or above `Sheet` (except `Tip`) blocks input to the ones below while it is shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)] pub enum Layer { Base = 0, Sheet = 1, Modal = 2, Popup = 3, Tip = 4 }
#[derive(Clone, Copy, Debug)] pub struct SheetRects { pub outer: Rect, pub header: Rect, pub sidebar: Rect, pub body: Rect, pub footer: Rect }
#[derive(Clone, Copy, Debug, Default)] pub struct SheetResponse { pub visible: bool, pub close: bool }
#[derive(Clone, Copy, Debug)] pub enum Fmt { Int, Pct, Times, Mins, Days, Secs, Deg, Named(&'static [(f32, &'static str)]) }
#[derive(Clone, Copy, Debug, Default)] pub struct SlotView { pub thing: Thing, pub count: u16, pub wear: Option<f32>, pub selected: bool, pub dim: bool, /** 1..=9 shows the hotbar digit; 0 none */ pub digit: u8, /** what a tool is made of: a chip of it sits in the corner */ pub of: Sym }

/// Accessibility switches for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct A11y { pub ui_scale: f32, pub text_scale: f32, pub high_contrast: bool, pub reduce_motion: bool, pub reduce_transparency: bool, pub limit_flashes: bool, pub color_vision: ColorVision, pub hold_secs: f32, pub ring: f32 }
impl Default for A11y { fn default() -> Self { A11y { ui_scale: 1.0, text_scale: 1.0, high_contrast: false, reduce_motion: false, reduce_transparency: false, limit_flashes: true, color_vision: ColorVision::Off, hold_secs: 1.0, ring: 2.0 } } }
impl A11y {
    pub fn from_settings(s: &AppSettings) -> A11y {
        A11y { ui_scale: (s.ui_scale_pct as f32 / 100.0).clamp(0.8, 1.5), text_scale: if s.large_text { 1.2 } else { 1.0 }, high_contrast: s.high_contrast, reduce_motion: s.reduce_motion, reduce_transparency: s.high_contrast, limit_flashes: s.reduce_flashes, color_vision: s.color_vision, hold_secs: 1.0, ring: if s.high_contrast { 3.0 } else { 2.0 } }
    }
}

/// Colour tokens (ui.md section 2), already adjusted for High Contrast and colour vision.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub ink1: Color, pub ink2: Color, pub ink3: Color, pub ink_off: Color, pub fill0: Color, pub fill_hover: Color, pub fill_press: Color, pub hairline: Color,
    pub accent: Color, pub on_accent: Color, pub good: Color, pub warn: Color, pub bad: Color, pub info: Color,
    pub paper: Color, pub paper_ink: Color, pub paper_ink2: Color, pub paper_rule: Color, pub solid: Color, pub well: Color,
    pub glass_thin: Color, pub glass_regular: Color, pub glass_thick: Color, pub solid_glass: bool, pub high_contrast: bool, pub color_vision: ColorVision,
}
impl Theme {
    pub fn new(a: &A11y) -> Theme {
        let hc = a.high_contrast; let ink = 0xF4F1EA;
        let (good, warn, bad, info) = match a.color_vision { ColorVision::Off => (0x7FBF8A, 0xE3C26A, 0xE5654F, 0x7FB2D9), ColorVision::Protan | ColorVision::Deutan => (0x6FA8E8, 0xF0DC78, 0xE08A2E, 0xB9C4D6), ColorVision::Tritan => (0x6FC7B5, 0xF2B8C6, 0xE5503C, 0x9AA7B8) };
        Theme {
            ink1: rgb(ink), ink2: rgba(ink, if hc { 1.0 } else { 0.68 }), ink3: rgba(ink, if hc { 0.8 } else { 0.44 }), ink_off: rgba(ink, if hc { 0.5 } else { 0.28 }),
            fill0: rgba(0xFFFFFF, if hc { 0.14 } else { 0.08 }), fill_hover: rgba(0xFFFFFF, if hc { 0.2 } else { 0.12 }), fill_press: rgba(0xFFFFFF, if hc { 0.26 } else { 0.16 }), hairline: rgba(0xFFFFFF, if hc { 0.3 } else { 0.1 }),
            accent: rgb(0xF0B45C), on_accent: rgb(0x1A1408), good: rgb(good), warn: rgb(warn), bad: rgb(bad), info: rgb(info),
            paper: rgb(0xEDE6D6), paper_ink: rgb(0x2A2620), paper_ink2: rgba(0x2A2620, if hc { 0.9 } else { 0.7 }), paper_rule: rgba(0x2A2620, if hc { 0.4 } else { 0.14 }), solid: rgb(0x1B1D22), well: rgba(0x000000, if hc { 0.5 } else { 0.24 }),
            glass_thin: rgba(0x14161A, 0.55), glass_regular: rgba(0x14161A, 0.72), glass_thick: rgba(0x14161A, 0.88), solid_glass: a.reduce_transparency || hc, high_contrast: hc, color_vision: a.color_vision,
        }
    }
    /// The valley style: everything sits on paper, wood or cloth, so the ink is dark; red ink and wax for what matters.
    pub fn valley(a: &A11y) -> Theme {
        let hc = a.high_contrast; let ink = 0x2B2520;
        Theme { ink1: rgb(ink), ink2: rgba(ink, if hc { 0.92 } else { 0.72 }), ink3: rgba(ink, if hc { 0.78 } else { 0.5 }), ink_off: rgba(ink, 0.28), fill0: rgba(ink, 0.06), fill_hover: rgba(ink, 0.1), fill_press: rgba(ink, 0.16), hairline: rgba(ink, if hc { 0.5 } else { 0.2 }),
            accent: rgb(0x8A2B22), on_accent: rgb(0xF3ECDB), good: rgb(0x3F7A4B), warn: rgb(0x8A6A12), bad: rgb(0xB23A28), info: rgb(0x2F5F8A), well: rgba(ink, 0.05), ..Theme::new(a) }
    }
    /// The same tokens for the paper of the History book: dark ink on a light page, ink for the accent.
    pub fn on_paper(&self) -> Theme {
        let ink = 0x2A2620; let hc = self.high_contrast;
        Theme { ink1: rgb(ink), ink2: self.paper_ink2, ink3: rgba(ink, if hc { 0.75 } else { 0.46 }), ink_off: rgba(ink, 0.26), fill0: rgba(ink, 0.06), fill_hover: rgba(ink, 0.1), fill_press: rgba(ink, 0.15), hairline: self.paper_rule,
            accent: if self.accent == rgb(0x8A2B22) { self.accent } else { rgb(ink) }, on_accent: self.paper, good: rgb(0x3F7A4B), warn: rgb(0x8A6A12), bad: rgb(0xB23A28), info: rgb(0x2F6A96), well: rgba(ink, 0.05), ..*self }
    }
    /// Cause mark: always shown as glyph + word + colour.
    pub fn cause(&self, k: CauseKind) -> (Icon, Color) {
        let cv = self.color_vision != ColorVision::Off;
        match k {
            CauseKind::Deed => (Icon::Hand, rgb(if cv { 0xE08A2E } else { 0xD98A5F })), CauseKind::Words => (Icon::Speech, rgb(0x7FB2D9)), CauseKind::Creation => (Icon::Spark, rgb(0xF0B45C)), CauseKind::Neglect => (Icon::Hourglass, rgb(0x9A968C)),
            CauseKind::Belief => (Icon::Temple, rgb(0xD9C98F)), CauseKind::Magic => (Icon::Rune, rgb(if cv { 0x9AD0F0 } else { 0x6FC7B5 })), CauseKind::Director => (Icon::Eye, rgb(0xB79AD6)), CauseKind::Setting => (Icon::Gear, self.ink2), CauseKind::Origin => (Icon::Globe, rgb(0xC9C3B4)),
        }
    }
    /// The same marks in ink that reads on the paper of the History book.
    pub fn cause_paper(&self, k: CauseKind) -> (Icon, Color) {
        let (i, _) = self.cause(k);
        (i, rgb(match k { CauseKind::Deed => 0xA8552B, CauseKind::Words => 0x2F6A96, CauseKind::Creation => 0x9A6A12, CauseKind::Neglect => 0x6B675E, CauseKind::Belief => 0x7C6A1E, CauseKind::Magic => 0x1F7A68, CauseKind::Director => 0x6C4A94, CauseKind::Setting => 0x4A463E, CauseKind::Origin => 0x5A5348 }))
    }
}

pub struct UiOutput<'a> { pub draw: &'a DrawList, /** R8, ATLAS x ATLAS */ pub atlas: &'a [u8], pub wants_pointer: bool, pub wants_keys: bool, pub cursor: Cursor, /** role, label, value to speak */ pub announce: Option<&'a str>, /** text to put on the clipboard */ pub copy: Option<&'a str> }

/// ui.md section 1. Window size in points -> canvas scale.
pub fn ui_scale_for(size: [f32; 2], user: f32) -> f32 {
    let auto = (((1.0 + ((size[0] / 1280.0).min(size[1] / 720.0) - 1.0) / 2.0) * 4.0).floor() / 4.0).clamp(1.0, 2.0);
    (auto * user).min(size[0] / 1024.0).min(size[1] / 576.0).max(0.25)
}
/// The standard sheet (ui.md section 4): centred, `w = min(cw - 128, 1120)`, `h = ch - 96`, header 56, sidebar 240, footer 64.
pub fn sheet_rects(canvas: Rect, sidebar: bool) -> SheetRects {
    let w = (canvas.w - 128.0).min(1120.0); let h = canvas.h - 96.0;
    let outer = Rect::new(((canvas.w - w) * 0.5).round(), 48.0, w, h);
    let (header, rest) = outer.split_top(56.0); let (footer, mid) = rest.split_bottom(64.0);
    let (side, body) = if sidebar { mid.split_left(240.0) } else { (Rect::new(mid.x, mid.y, 0.0, mid.h), mid) };
    SheetRects { outer, header, sidebar: side, body, footer }
}

#[derive(Clone, Copy, PartialEq)] enum Dir { Col, Row, RowRev, Grid }
#[derive(Clone, Copy)] struct Layout { r: Rect, x: f32, y: f32, dir: Dir, gap: f32, cross: f32, /** fixed row height: children centre in it */ fixed_h: f32, cols: u32, cell: [f32; 2], n: u32 }
#[derive(Clone, Copy)] struct Spring { x: f32, v: f32, seen: u32 }
#[derive(Clone, Copy, Default)] pub(crate) struct ScrollState { pub y: f32, pub content: f32, pub seen: u32, pub active: f32, pub ensure: Option<(f32, f32)> }
#[derive(Clone, Copy)] struct Focusable { id: Id, rect: Rect, /** bounds on the canvas */ nav: Rect, m: [f32; 6], radius: f32, layer: u8, scroll: u64 }
#[derive(Clone, Copy, Default)] pub(crate) struct Edit { pub id: Id, pub caret: usize, pub anchor: usize, pub blink: f32, pub scroll: f32 }
struct Toast { text: String, kind: ToastKind, age: f32 }

pub struct Ui {
    pub th: Theme, pub fonts: Fonts,
    pub(crate) a11y: A11y, pub(crate) input: UiInput, canvas: [f32; 2], ui_scale: f32, pub(crate) dt: f32, pub(crate) frame: u32, pub(crate) time: f32,
    pub(crate) mouse: [f32; 2], pub(crate) kind: InputKind, pub(crate) keys: Vec<UiKey>,
    layers: [Vec<Draw>; 5], pub(crate) layer: usize, out: DrawList,
    pub(crate) clip_r: Rect, pub(crate) alpha: f32, pub(crate) m: [f32; 6], layer_m: [[f32; 6]; 5], pub(crate) style: UiStyle, style_changed: bool, pub scribe: Scribe, pub(crate) inks: usize, pub(crate) text_shadow: bool, pub(crate) on_paper: bool,
    pub(crate) ids: Vec<u64>,
    pub(crate) hot: Id, pub(crate) active: Id, pub(crate) focus: [Id; 5], pub(crate) press_at: [f32; 2],
    focusables: Vec<Focusable>, default_focus: [Id; 5], pub(crate) block: usize, pub(crate) prev_block: usize, focus_moved: bool,
    lay: Vec<Layout>, forced: Option<Rect>, next_w: Option<f32>, pub(crate) disabled: u32, disabled_reason: String,
    springs: FxHashMap<u64, Spring>, fades: FxHashMap<u64, (f32, u32)>, pub(crate) scrolls: FxHashMap<u64, ScrollState>, pub(crate) values: FxHashMap<u64, (f32, u32)>,
    pub(crate) cur_scroll: u64, pub(crate) scroll_used: bool,
    pub(crate) edit: Edit, pub(crate) popup: Id, pub(crate) hold: (Id, f32), pub(crate) last: Response, pub(crate) last_id: Id, hover: (Id, f32), tip: String, tip_at: Rect,
    toasts: Vec<Toast>, actions: Vec<UiAction>, announce: String, announced: Id, copy: String, pub(crate) cursor: Cursor, pub(crate) hit_any: bool,
    ring: [f32; 5], pub(crate) tmp: String, pub(crate) lines: Vec<(u32, u32)>, pub(crate) scratch: Vec<Draw>, /** text fields are written in a hand */ pub(crate) hand_text: bool,
}
impl Default for Ui { fn default() -> Self { Self::new() } }

impl Ui {
    pub fn new() -> Ui {
        Ui {
            th: Theme::new(&A11y::default()), fonts: Fonts::new(), a11y: A11y::default(), input: UiInput::default(), canvas: [1280.0, 720.0], ui_scale: 1.0, dt: 1.0 / 60.0, frame: 0, time: 0.0,
            mouse: [-1.0, -1.0], kind: InputKind::Mouse, keys: Vec::new(), layers: Default::default(), layer: 0, out: DrawList { items: Vec::new(), scale: 1.0, atlas_dirty: None },
            clip_r: Rect::EVERYTHING, alpha: 1.0, m: IDENTITY, layer_m: [IDENTITY; 5], style: UiStyle::Valley, style_changed: true, scribe: Scribe::new(), inks: 0, text_shadow: false, on_paper: false, ids: Vec::new(),
            hot: Id(0), active: Id(0), focus: [Id(0); 5], press_at: [0.0; 2], focusables: Vec::new(), default_focus: [Id(0); 5], block: 0, prev_block: 0, focus_moved: false,
            lay: Vec::new(), forced: None, next_w: None, disabled: 0, disabled_reason: String::new(),
            springs: FxHashMap::default(), fades: FxHashMap::default(), scrolls: FxHashMap::default(), values: FxHashMap::default(), cur_scroll: 0, scroll_used: false,
            edit: Edit::default(), popup: Id(0), hold: (Id(0), 0.0), last: Response::default(), last_id: Id(0), hover: (Id(0), 0.0), tip: String::new(), tip_at: Rect::ZERO,
            toasts: Vec::new(), actions: Vec::new(), announce: String::new(), announced: Id(0), copy: String::new(), cursor: Cursor::Default, hit_any: false, ring: [0.0; 5], tmp: String::new(), lines: Vec::new(), scratch: Vec::new(), hand_text: false,
        }
    }

    // ---------- frame ----------
    /// `input.size` and `input.mouse` are window points, `input.scale` the backing factor.
    pub fn begin_frame(&mut self, input: &UiInput, a11y: &A11y) {
        if *a11y != self.a11y || self.frame == 0 || self.style_changed { self.a11y = *a11y; self.th = if self.style == UiStyle::Valley { Theme::valley(a11y) } else { Theme::new(a11y) }; }
        let size = [input.size[0].max(64.0), input.size[1].max(64.0)];
        self.ui_scale = ui_scale_for(size, a11y.ui_scale);
        self.canvas = [size[0] / self.ui_scale, size[1] / self.ui_scale];
        self.dt = input.dt.clamp(0.0, 0.1); self.frame = self.frame.wrapping_add(1); self.time += self.dt;
        let m = [input.mouse[0] / self.ui_scale, input.mouse[1] / self.ui_scale];
        let moved = (m[0] - self.mouse[0]).abs() + (m[1] - self.mouse[1]).abs();
        self.mouse = m;
        // Copy the input without allocating.
        let i = &mut self.input; i.size = size; i.scale = input.scale; i.dt = self.dt; i.mouse = m; i.down = input.down; i.pressed = input.pressed; i.released = input.released; i.scroll = input.scroll; i.shift = input.shift; i.cmd = input.cmd;
        i.text.clear(); i.text.push_str(&input.text);
        self.keys.clear(); self.keys.extend_from_slice(&input.keys);
        if moved > 4.0 || input.pressed.iter().any(|p| *p) { self.kind = InputKind::Mouse; }
        if self.keys.iter().any(|k| matches!(k, UiKey::Up | UiKey::Down | UiKey::Left | UiKey::Right | UiKey::Tab)) && self.kind == InputKind::Mouse { self.kind = InputKind::Keys; }
        if !input.down[0] && !input.released[0] { self.active = Id(0); }
        self.fonts.begin(self.ui_scale * input.scale.max(0.5), a11y.text_scale); self.scribe.begin(self.ui_scale * input.scale.max(0.5)); self.inks = 0; self.layer_m = [IDENTITY; 5];
        for l in &mut self.layers { l.clear(); }
        self.layer = 0; self.clip_r = Rect::EVERYTHING; self.alpha = 1.0; self.m = IDENTITY; self.text_shadow = false; self.on_paper = false;
        self.ids.clear(); self.lay.clear(); self.forced = None; self.next_w = None; self.disabled = 0;
        self.prev_block = self.block; self.block = 0; self.focusables.clear(); self.default_focus = [Id(0); 5];
        self.hot = Id(0); self.cursor = Cursor::Default; self.hit_any = false; self.scroll_used = false; self.cur_scroll = 0; self.tip.clear();
        self.announce.clear(); self.copy.clear(); self.last = Response::default();
        self.edit.blink += self.dt;
        if self.frame.is_multiple_of(600) {
            let f = self.frame; self.springs.retain(|_, s| f.wrapping_sub(s.seen) < 600); self.fades.retain(|_, s| f.wrapping_sub(s.1) < 600);
            self.scrolls.retain(|_, s| f.wrapping_sub(s.seen) < 36_000); self.values.retain(|_, s| f.wrapping_sub(s.1) < 36_000);
        }
    }

    pub fn end_frame(&mut self) -> UiOutput<'_> {
        self.move_focus(); self.draw_ring(); self.draw_tip(); self.draw_toasts();
        if self.input.released[0] { self.active = Id(0); }
        self.out.items.clear();
        for (i, l) in self.layers.iter_mut().enumerate() { if self.layer_m[i] != IDENTITY { l.push(Draw::Transform { m: IDENTITY }); self.layer_m[i] = IDENTITY; } self.out.items.append(l); }
        self.out.scale = self.ui_scale * self.input.scale.max(0.5); let valley = self.style == UiStyle::Valley; self.out.atlas_dirty = if valley { self.scribe.take_dirty() } else { self.fonts.take_dirty() };
        if self.style_changed { self.style_changed = false; self.out.atlas_dirty = Some((0, ATLAS as u32)); }
        UiOutput { draw: &self.out, atlas: if valley { self.scribe.atlas() } else { self.fonts.atlas() }, wants_pointer: self.block > 0 || self.hit_any, wants_keys: self.block > 0 || self.typing(), cursor: self.cursor,
            announce: if self.announce.is_empty() { None } else { Some(&self.announce) }, copy: if self.copy.is_empty() { None } else { Some(&self.copy) } }
    }
    pub fn draw_list(&self) -> &DrawList { &self.out }
    pub(crate) fn mark_style_changed(&mut self) { self.style_changed = true; self.scribe.mark_all_dirty(); }
    /// For tests and tools: what could take focus in the top layer of the frame just built, and what has it.
    pub fn focusables(&self) -> Vec<(Id, Rect)> { let top = self.block.min(4); self.focusables.iter().filter(|f| f.layer as usize == top).map(|f| (f.id, f.nav)).collect() }
    pub fn focused(&self) -> Id { self.focus[self.block.min(4)] }
    pub fn spring_count(&self) -> usize { self.springs.len() }
    pub fn atlas(&self) -> &[u8] { if self.style == UiStyle::Valley { self.scribe.atlas() } else { self.fonts.atlas() } }
    pub fn emit(&mut self, a: UiAction) { self.actions.push(a); }
    pub fn sound(&mut self, key: &str) { self.actions.push(UiAction::Sound(Sym::new(key))); }
    pub fn take_actions(&mut self) -> Vec<UiAction> { std::mem::take(&mut self.actions) }
    pub fn canvas(&self) -> Rect { Rect::new(0.0, 0.0, self.canvas[0], self.canvas[1]) }
    pub fn scale(&self) -> f32 { self.ui_scale }
    pub fn dt(&self) -> f32 { self.dt }
    /// Seconds of UI time; for gentle pulses. Never the sim clock.
    pub fn time(&self) -> f32 { self.time }
    pub fn mouse(&self) -> [f32; 2] { self.mouse }
    pub fn a11y(&self) -> &A11y { &self.a11y }
    pub fn input_kind(&self) -> InputKind { self.kind }
    pub fn set_input_kind(&mut self, k: InputKind) { self.kind = k; }
    pub fn input(&self) -> &UiInput { &self.input }
    /// One device pixel in points.
    pub fn hair(&self) -> f32 { 1.0 / self.fonts.px() }
    /// True and consumed when this key was pressed this frame.
    pub fn key(&mut self, k: UiKey) -> bool { match self.keys.iter().position(|x| *x == k) { Some(i) => { self.keys.remove(i); true } None => false } }
    pub fn has_key(&self, k: UiKey) -> bool { self.keys.contains(&k) }
    /// A text field owns the keyboard: game keys must be ignored.
    pub fn typing(&self) -> bool { self.edit.id.0 != 0 && self.focus[self.prev_block.max(self.block).min(4)] == self.edit.id }
    pub fn copy_text(&mut self, s: &str) { self.copy.clear(); self.copy.push_str(s); }

    // ---------- ids ----------
    pub fn id(&self, key: &str) -> Id { let mut h = rustc_hash::FxHasher::default(); h.write_u64(self.ids.last().copied().unwrap_or(0x9E37_79B9_7F4A_7C15)); h.write(key.as_bytes()); Id(h.finish() | 1) }
    pub fn push_id(&mut self, key: impl Hash, f: impl FnOnce(&mut Ui)) {
        let mut h = rustc_hash::FxHasher::default(); h.write_u64(self.ids.last().copied().unwrap_or(0x9E37_79B9_7F4A_7C15)); key.hash(&mut h);
        self.ids.push(h.finish()); f(self); self.ids.pop();
    }

    // ---------- motion ----------
    pub(crate) fn spring_id(&mut self, id: u64, from: f32, target: f32, response: f32, damping: f32) -> f32 {
        if self.a11y.reduce_motion { return target; }
        let (dt, frame) = (self.dt, self.frame);
        let s = self.springs.entry(id).or_insert(Spring { x: from, v: 0.0, seen: frame });
        if frame.wrapping_sub(s.seen) > 1 { s.x = from; s.v = 0.0; }
        s.seen = frame;
        let k = (std::f32::consts::TAU / response).powi(2); let c = 2.0 * std::f32::consts::TAU * damping / response;
        let mut t = dt;
        while t > 0.0 { let h = t.min(1.0 / 240.0); let a = -k * (s.x - target) - c * s.v; s.v += a * h; s.x += s.v * h; t -= h; }
        if (s.x - target).abs() < 0.0005 && s.v.abs() < 0.01 { s.x = target; s.v = 0.0; }
        s.x
    }
    /// A value that follows `target` like a spring (ui.md section 2). Snaps under Reduce Motion. Starts at the target.
    pub fn spring(&mut self, key: &str, target: f32, response: f32, damping: f32) -> f32 { let id = self.id(key).0; self.spring_id(id, target, target, response, damping) }
    pub(crate) fn presence_id(&mut self, id: u64, open: bool) -> f32 {
        let t = if open { 1.0 } else { 0.0 };
        if self.a11y.reduce_motion {
            let (dt, frame) = (self.dt, self.frame); let e = self.fades.entry(id).or_insert((0.0, frame));
            if frame.wrapping_sub(e.1) > 1 { e.0 = 0.0; }
            e.1 = frame; let step = dt / 0.12; e.0 = if e.0 < t { (e.0 + step).min(t) } else { (e.0 - step).max(t) }; return e.0;
        }
        self.spring_id(id, 0.0, t, if open { 0.32 } else { 0.22 }, 1.0).clamp(0.0, 1.0)
    }
    /// 0..1 as something opens and closes: a spring, or a 120 ms fade under Reduce Motion. Starts closed.
    pub fn presence(&mut self, key: &str, open: bool) -> f32 { let id = self.id(key).0; self.presence_id(id, open) }
    /// A number kept between frames under an id (scroll-free state such as a rotation).
    pub fn value(&mut self, id: Id, init: f32) -> f32 { let f = self.frame; let e = self.values.entry(id.0).or_insert((init, f)); e.1 = f; e.0 }
    pub fn set_value(&mut self, id: Id, v: f32) { let f = self.frame; self.values.insert(id.0, (v, f)); }
    pub fn with_alpha(&mut self, a: f32, f: impl FnOnce(&mut Ui)) { let old = self.alpha; self.alpha *= a.clamp(0.0, 1.0); f(self); self.alpha = old; }
    pub fn with_scale(&mut self, s: f32, origin: [f32; 2], f: impl FnOnce(&mut Ui)) {
        if self.a11y.reduce_motion || (s - 1.0).abs() < 1e-4 { f(self); return; }
        self.with_transform([s, 0.0, 0.0, s, origin[0] * (1.0 - s), origin[1] * (1.0 - s)], f);
    }
    pub fn with_text_shadow(&mut self, f: impl FnOnce(&mut Ui)) { let old = self.text_shadow; self.text_shadow = true; f(self); self.text_shadow = old; }

    // ---------- layers, clip, disabled ----------
    pub fn layer(&mut self, l: Layer, f: impl FnOnce(&mut Ui)) {
        let (old, clip) = (self.layer, self.clip_r); self.layer = l as usize; self.clip_r = Rect::EVERYTHING;
        if l != Layer::Base && l != Layer::Tip { self.block = self.block.max(l as usize); }
        f(self); self.layer = old; self.clip_r = clip;
    }
    pub fn clip(&mut self, r: Rect, f: impl FnOnce(&mut Ui)) { let old = self.clip_r; self.clip_r = old.intersect(r); f(self); self.clip_r = old; }
    pub fn disabled(&mut self, reason: &str, f: impl FnOnce(&mut Ui)) {
        let old = self.alpha; self.alpha *= 0.4; self.disabled += 1; self.disabled_reason.clear(); self.disabled_reason.push_str(reason);
        f(self); self.disabled -= 1; self.alpha = old;
    }
    /// Run `f` disabled only when `off` is true.
    pub fn enabled_if(&mut self, on: bool, reason: &str, f: impl FnOnce(&mut Ui)) { if on { f(self) } else { self.disabled(reason, f) } }

    // ---------- layout ----------
    pub fn put(&mut self, r: Rect) -> &mut Ui { self.forced = Some(r); self }
    pub fn width(&mut self, w: f32) -> &mut Ui { self.next_w = Some(w); self }
    pub fn avail(&self) -> Rect {
        match self.lay.last() { None => self.canvas(), Some(l) => match l.dir { Dir::Row => Rect::new(l.x, l.r.y, (l.r.right() - l.x).max(0.0), l.r.h), Dir::RowRev => Rect::new(l.r.x, l.r.y, (l.x - l.r.x).max(0.0), l.r.h), _ => Rect::new(l.r.x, l.y, l.r.w, (l.r.bottom() - l.y).max(0.0)) } }
    }
    /// Take space from the current layout. `w <= 0` = all the width there is.
    pub fn alloc(&mut self, w: f32, h: f32) -> Rect {
        if let Some(r) = self.forced.take() { self.next_w = None; return r; }
        let w = self.next_w.take().unwrap_or(w);
        let Some(l) = self.lay.last_mut() else { return Rect::new(0.0, 0.0, if w > 0.0 { w } else { self.canvas[0] }, h) };
        match l.dir {
            Dir::Col => { let r = Rect::new(l.r.x, l.y, if w > 0.0 { w.min(l.r.w) } else { l.r.w }, h); l.y += h + l.gap; l.cross = l.cross.max(r.w); r }
            Dir::Row => { let w = if w > 0.0 { w } else { (l.r.right() - l.x).max(0.0) }; let y = if l.fixed_h > 0.0 { l.r.y + ((l.fixed_h - h) * 0.5).round() } else { l.r.y }; let r = Rect::new(l.x, y, w, h); l.x += w + l.gap; l.cross = l.cross.max(h); r }
            Dir::RowRev => { let w = if w > 0.0 { w } else { (l.x - l.r.x).max(0.0) }; let y = if l.fixed_h > 0.0 { l.r.y + ((l.fixed_h - h) * 0.5).round() } else { l.r.y }; l.x -= w; let r = Rect::new(l.x, y, w, h); l.x -= l.gap; l.cross = l.cross.max(h); r }
            Dir::Grid => { let (c, row) = (l.n % l.cols, l.n / l.cols); l.n += 1; let r = Rect::new(l.r.x + c as f32 * (l.cell[0] + l.gap), l.r.y + row as f32 * (l.cell[1] + l.gap), l.cell[0], l.cell[1]); l.y = r.bottom() + l.gap; r }
        }
    }
    pub(crate) fn in_row(&self) -> bool { matches!(self.lay.last().map(|l| l.dir), Some(Dir::Row | Dir::RowRev)) }
    /// Open a column by hand; `end_area` returns the height its content used.
    pub(crate) fn begin_area(&mut self, r: Rect, gap: f32) { self.push_lay(r, Dir::Col, gap); }
    pub(crate) fn end_area(&mut self) -> f32 { self.lay.pop().map(|l| (l.y - l.r.y - l.gap).max(0.0)).unwrap_or(0.0) }
    fn push_lay(&mut self, r: Rect, dir: Dir, gap: f32) { self.lay.push(Layout { r, x: if dir == Dir::RowRev { r.right() } else { r.x }, y: r.y, dir, gap, cross: 0.0, fixed_h: 0.0, cols: 1, cell: [0.0; 2], n: 0 }); }
    /// A column of widgets inside `r` (gap 8).
    pub fn area(&mut self, r: Rect, f: impl FnOnce(&mut Ui)) { self.push_lay(r, Dir::Col, 8.0); f(self); self.lay.pop(); }
    pub fn area_gap(&mut self, r: Rect, gap: f32, f: impl FnOnce(&mut Ui)) { self.push_lay(r, Dir::Col, gap); f(self); self.lay.pop(); }
    fn nested(&mut self, dir: Dir, gap: f32, fixed_h: f32, f: impl FnOnce(&mut Ui)) {
        let a = if let Some(r) = self.forced.take() { r } else { self.avail() };
        self.push_lay(Rect::new(a.x, a.y, a.w, a.h), dir, gap); if let Some(l) = self.lay.last_mut() { l.fixed_h = fixed_h; }
        f(self);
        let Some(l) = self.lay.pop() else { return };
        let used = match dir { Dir::Col => (l.cross, (l.y - l.r.y - l.gap).max(0.0)), _ => ((l.x - l.r.x - l.gap).max(0.0), l.cross.max(fixed_h)) };
        if let Some(p) = self.lay.last_mut() { match p.dir { Dir::Col => { p.y += used.1 + p.gap; } Dir::Row => { p.x += used.0 + p.gap; p.cross = p.cross.max(used.1); } Dir::RowRev => { p.x -= used.0 + p.gap; p.cross = p.cross.max(used.1); } Dir::Grid => {} } }
    }
    pub fn row(&mut self, gap: f32, f: impl FnOnce(&mut Ui)) { self.nested(Dir::Row, gap, 0.0, f) }
    /// A row of fixed height; children are centred vertically in it.
    pub fn row_h(&mut self, h: f32, gap: f32, f: impl FnOnce(&mut Ui)) { self.nested(Dir::Row, gap, h, f) }
    /// Right-aligned row (footers): first child sits at the right edge.
    pub fn row_rev(&mut self, h: f32, gap: f32, f: impl FnOnce(&mut Ui)) { self.nested(Dir::RowRev, gap, h, f) }
    pub fn col(&mut self, gap: f32, f: impl FnOnce(&mut Ui)) { self.nested(Dir::Col, gap, 0.0, f) }
    pub fn grid(&mut self, cols: u32, cell: [f32; 2], gap: f32, f: impl FnOnce(&mut Ui)) {
        let a = self.avail(); self.push_lay(a, Dir::Grid, gap); if let Some(l) = self.lay.last_mut() { l.cols = cols.max(1); l.cell = cell; }
        f(self);
        let Some(l) = self.lay.pop() else { return }; let rows = l.n.div_ceil(l.cols); let h = rows as f32 * (cell[1] + gap) - if rows > 0 { gap } else { 0.0 };
        if let Some(p) = self.lay.last_mut() && p.dir == Dir::Col { p.y += h + p.gap; }
    }
    pub fn space(&mut self, pt: f32) { if let Some(l) = self.lay.last_mut() { match l.dir { Dir::Col | Dir::Grid => l.y += pt, Dir::Row => l.x += pt, Dir::RowRev => l.x -= pt } } }
    pub fn divider(&mut self) { let r = self.alloc(0.0, 1.0); let c = self.th.hairline; self.hline(r.x, r.y, r.w, c); }
    /// Clipped vertical scroller: wheel, rubber band at the ends, follows keyboard focus.
    pub fn scroll(&mut self, key: &str, r: Rect, f: impl FnOnce(&mut Ui)) {
        let id = self.id(key).0; let frame = self.frame;
        let mut st = self.scrolls.get(&id).copied().unwrap_or_default();
        let max = (st.content - r.h).max(0.0);
        let over = r.contains(self.mouse) && self.clip_r.contains(self.mouse) && self.layer >= self.prev_block && self.disabled == 0;
        let wheel = if over && !self.scroll_used { self.input.scroll[1] } else { 0.0 };
        if wheel != 0.0 { self.scroll_used = true; let out = st.y < 0.0 || st.y > max; st.y -= wheel * if out { 0.3 } else { 1.0 }; st.active = 1.2; self.hit_any = true; }
        else { let t = st.y.clamp(0.0, max); if (st.y - t).abs() > 0.01 { st.y += (t - st.y) * (1.0 - (-self.dt * 16.0).exp()); } else { st.y = t; } }
        st.y = st.y.clamp(-64.0, max + 64.0);
        if let Some((a, b)) = st.ensure.take() { if a < st.y { st.y = (a - 8.0).max(0.0); } else if b > st.y + r.h { st.y = (b + 8.0 - r.h).min(max); } st.active = 1.2; }
        st.active = (st.active - self.dt).max(0.0); st.seen = frame;
        let old_clip = self.clip_r; let old_scroll = self.cur_scroll; self.clip_r = old_clip.intersect(r); self.cur_scroll = id;
        let y0 = r.y - st.y.round();
        self.scrolls.insert(id, st);
        self.push_lay(Rect::new(r.x, y0, r.w, 1.0e6), Dir::Col, 8.0);
        f(self);
        let content = self.lay.pop().map(|l| (l.y - y0 - l.gap).max(0.0)).unwrap_or(0.0);
        if let Some(s) = self.scrolls.get_mut(&id) { s.content = content; }
        if content > r.h + 1.0 {
            let show = if over { 1.0 } else { st.active.min(1.0) };
            if show > 0.01 { let th = (r.h * r.h / content).max(24.0); let ty = r.y + (r.h - th) * (st.y / (content - r.h)).clamp(0.0, 1.0); let c = fade(self.th.ink3, show * 0.8); self.fill(Rect::new(r.right() - 5.0, ty + 2.0, 3.0, th - 4.0), 1.5, c); }
        }
        self.clip_r = old_clip; self.cur_scroll = old_scroll;
    }
    /// Current offset of a scroller (for virtual lists) and its viewport height is the rect you gave it.
    pub fn scroll_offset(&self, key: &str) -> f32 { self.scrolls.get(&self.id(key).0).map(|s| s.y).unwrap_or(0.0) }

    // ---------- interaction ----------
    pub fn interact(&mut self, id: Id, r: Rect) -> Response { self.interact_r(id, r, 8.0) }
    /// Register a focusable, hoverable, pressable rect. `radius` shapes the focus ring.
    pub fn interact_r(&mut self, id: Id, r: Rect, radius: f32) -> Response {
        let mut resp = Response { rect: r, ..Default::default() };
        let inside = r.contains(self.mouse) && self.clip_r.contains(self.mouse);
        if self.disabled > 0 { if inside && !self.disabled_reason.is_empty() { self.tip.clear(); let t = std::mem::take(&mut self.disabled_reason); self.tip.push_str(&t); self.disabled_reason = t; self.tip_at = self.to_canvas(r); self.hover = (id, 1.0); } self.last = resp; self.last_id = id; return resp; }
        if self.layer < self.prev_block { self.last = resp; self.last_id = id; return resp; }
        let nav = self.nav_rect(r); self.focusables.push(Focusable { id, rect: r, nav, m: self.m, radius, layer: self.layer as u8, scroll: self.cur_scroll });
        let l = self.layer.min(4);
        resp.hovered = inside && (self.active.0 == 0 || self.active == id);
        if resp.hovered { self.hot = id; self.hit_any = true; }
        if inside && self.input.pressed[0] && self.active.0 == 0 { self.active = id; self.focus[l] = id; self.press_at = self.mouse; }
        if inside && self.input.pressed[1] { resp.secondary = true; }
        resp.held = self.active == id && self.input.down[0];
        if self.active == id && self.input.released[0] && inside { resp.clicked = true; }
        resp.focused = self.focus[l] == id && l >= self.prev_block;
        if resp.focused && self.edit.id != id && self.kind != InputKind::Mouse && (self.key(UiKey::Enter) || self.key(UiKey::Space)) { resp.clicked = true; }
        if resp.clicked { self.hit_any = true; }
        self.last = resp; self.last_id = id; resp
    }
    pub fn focus(&mut self, id: Id) { let l = self.layer.min(4); self.focus[l] = id; }
    /// Focus this if nothing in the layer has focus yet.
    pub fn focus_default(&mut self, id: Id) { let l = self.layer.min(4); self.default_focus[l] = id; }
    pub fn is_focused(&self, id: Id) -> bool { self.focus[self.layer.min(4)] == id }
    /// Say what the focused widget is (Speak Focus).
    pub(crate) fn describe(&mut self, id: Id, role: &str, label: &str, value: &str) {
        if self.is_focused(id) && self.announced != id && self.layer >= self.prev_block { self.announced = id; self.announce.clear(); self.announce.push_str(role); self.announce.push_str(", "); self.announce.push_str(label); if !value.is_empty() { self.announce.push_str(", "); self.announce.push_str(value); } }
    }
    fn move_focus(&mut self) {
        let top = self.block.min(4); let cur = self.focus[top];
        let (mut dx, mut dy, mut tab) = (0i32, 0i32, 0i32);
        if self.key(UiKey::Left) { dx = -1 }
        if self.key(UiKey::Right) { dx = 1 }
        if self.key(UiKey::Up) { dy = -1 }
        if self.key(UiKey::Down) { dy = 1 }
        if self.key(UiKey::Tab) { tab = if self.input.shift { -1 } else { 1 } }
        let cands = |f: &Focusable| f.layer as usize == top || (top == 0 && f.layer == 0);
        let here = self.focusables.iter().position(|f| f.id == cur && cands(f));
        if dx == 0 && dy == 0 && tab == 0 { if here.is_none() && self.kind != InputKind::Mouse && self.default_focus[top].0 != 0 { self.focus[top] = self.default_focus[top]; } return; }
        let Some(hi) = here else {
            let d = self.default_focus[top];
            let pick = self.focusables.iter().find(|f| f.id == d && cands(f)).or_else(|| self.focusables.iter().find(|f| cands(f))).copied();
            if let Some(p) = pick { self.focus[top] = p.id; self.focus_moved = true; self.reveal(p); }
            return;
        };
        let from = self.focusables[hi];
        let pick = if tab != 0 {
            let list: Vec<usize> = (0..self.focusables.len()).filter(|i| cands(&self.focusables[*i])).collect();
            let at = list.iter().position(|i| *i == hi).unwrap_or(0) as i32; let n = list.len() as i32;
            Some(self.focusables[list[((at + tab).rem_euclid(n.max(1))) as usize]])
        } else {
            let c = from.nav.center(); let mut best: Option<(f32, Focusable)> = None;
            for f in self.focusables.iter().filter(|f| cands(f) && f.id != cur) {
                // Distance between the facing edges on the main axis, centre offset (less overlap) on the cross axis.
                let (main, cross) = if dx != 0 {
                    let m = if dx > 0 { f.nav.x - from.nav.right() } else { from.nav.x - f.nav.right() };
                    let o = (f.nav.center()[1] - c[1]).abs() - (f.nav.h + from.nav.h) * 0.5; (m, o.max(0.0) + (f.nav.center()[1] - c[1]).abs() * 0.05)
                } else {
                    let m = if dy > 0 { f.nav.y - from.nav.bottom() } else { from.nav.y - f.nav.bottom() };
                    let o = (f.nav.center()[0] - c[0]).abs() - (f.nav.w + from.nav.w) * 0.5; (m, o.max(0.0) + (f.nav.center()[0] - c[0]).abs() * 0.05)
                };
                if main < -1.0 { continue; }
                let score = main.max(0.0) + 2.0 * cross;
                if best.is_none_or(|b| score < b.0) { best = Some((score, *f)); }
            }
            best.map(|b| b.1)
        };
        if let Some(p) = pick { self.focus[top] = p.id; self.focus_moved = true; self.reveal(p); }
    }
    fn reveal(&mut self, f: Focusable) { if f.scroll != 0 && let Some(s) = self.scrolls.get_mut(&f.scroll) { let base = s.y; s.ensure = Some((f.rect.y + base, f.rect.bottom() + base)); } }
    fn draw_ring(&mut self) {
        let top = self.block.min(4); let cur = self.focus[top];
        let show = self.kind != InputKind::Mouse;
        let Some(f) = self.focusables.iter().find(|f| f.id == cur && (f.layer as usize == top || top == 0)).copied() else { self.ring[4] = 0.0; return };
        if !show || f.radius < 0.0 { self.ring[4] = 0.0; return; }
        let fresh = self.ring[4] == 0.0; let t = [f.rect.x, f.rect.y, f.rect.w, f.rect.h];
        for i in 0..4 { self.ring[i] = if fresh || self.a11y.reduce_motion { t[i] } else { self.ring[i] + (t[i] - self.ring[i]) * (1.0 - (-self.dt * 28.0).exp()) }; }
        self.ring[4] = 1.0;
        let r = Rect::new(self.ring[0], self.ring[1], self.ring[2], self.ring[3]).inset(-3.0);
        let (c, w) = (self.th.accent, self.a11y.ring); let (old, clip, om) = (self.layer, self.clip_r, self.m); self.layer = Layer::Tip as usize; self.clip_r = Rect::EVERYTHING; self.m = f.m;
        if self.style == UiStyle::Valley { self.ink_ring(r, f.radius + 3.0, w); } else { self.stroke(r, f.radius + 3.0, c, w); }
        self.layer = old; self.clip_r = clip; self.m = om;
    }

    // ---------- drawing ----------
    #[inline] fn xr(&self, r: Rect) -> Rect { r }
    #[inline] pub(crate) fn ca(&self, c: Color) -> Color { if self.alpha >= 0.999 { c } else { [c[0], c[1], c[2], (c[3] as f32 * self.alpha).round() as u8] } }
    #[inline] pub(crate) fn vis(&self, r: Rect) -> bool { self.alpha > 0.003 && r.overlaps(self.clip_r) }
    /// The clip rect on the canvas (items carry it untransformed).
    #[inline] pub(crate) fn xclip(&self) -> Rect { if self.m == IDENTITY { self.clip_r } else { self.to_canvas(self.clip_r) } }
    /// Append one item to the current layer, telling the renderer first when the transform changed.
    pub(crate) fn push(&mut self, d: Draw) { let l = self.layer; if self.layer_m[l] != self.m { self.layer_m[l] = self.m; self.layers[l].push(Draw::Transform { m: self.m }); } self.layers[l].push(d); }
    pub fn boxed(&mut self, r: Rect, radius: f32, fill: Color, border: Color, border_w: f32) {
        if !self.vis(r) || (fill[3] == 0 && border[3] == 0) { return; }
        let d = Draw::Box { r: self.xr(r), radius: (radius).min(r.w * 0.5).min(r.h * 0.5).max(0.0), fill: self.ca(fill), fill2: self.ca(fill), border: self.ca(border), border_w, clip: self.xclip() };
        self.push(d);
    }
    pub fn fill(&mut self, r: Rect, radius: f32, color: Color) { self.boxed(r, radius, color, CLEAR, 0.0) }
    pub fn stroke(&mut self, r: Rect, radius: f32, color: Color, w: f32) { self.boxed(r, radius, CLEAR, color, w) }
    /// Vertical gradient, top to bottom.
    pub fn gradient(&mut self, r: Rect, radius: f32, top: Color, bottom: Color) {
        if !self.vis(r) { return; }
        let d = Draw::Box { r: self.xr(r), radius: (radius).min(r.w * 0.5).min(r.h * 0.5), fill: self.ca(top), fill2: self.ca(bottom), border: CLEAR, border_w: 0.0, clip: self.xclip() };
        self.push(d);
    }
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, color: Color) { if !self.vis(r.inset(-blur * 2.0)) { return; } let d = Draw::Shadow { r: self.xr(r), radius, blur, color: self.ca(color), clip: self.xclip() }; self.push(d); }
    pub fn hline(&mut self, x: f32, y: f32, w: f32, color: Color) { let h = self.hair(); self.fill(Rect::new(x, y, w, h), 0.0, color) }
    pub fn vline(&mut self, x: f32, y: f32, h: f32, color: Color) { let w = self.hair(); self.fill(Rect::new(x, y, w, h), 0.0, color) }
    pub fn icon(&mut self, r: Rect, icon: Icon, color: Color) {
        if !self.vis(r) { return; }
        if self.style == UiStyle::Valley { self.ink_icon(r, icon, color); return; }
        let n = self.fonts.quads.len(); self.fonts.icon(icon, r);
        if let Some(q) = self.fonts.quads.get(n).copied() { self.fonts.quads.truncate(n); let d = Draw::Glyph { r: self.xr(q.r), uv: q.uv, color: self.ca(color), clip: self.xclip() }; self.push(d); }
    }
    /// Item, block, creature or spell picture; ws-render draws it from the thing's look.
    pub fn thing(&mut self, r: Rect, thing: Thing, dim: bool) { if !self.vis(r) || thing.key.is_none() { return; } let d = Draw::Icon { r: self.xr(r), thing, dim: dim || self.alpha < 0.6, clip: self.xclip() }; self.push(d); }
    pub fn image(&mut self, r: Rect, id: u64, radius: f32) { if !self.vis(r) { return; } let d = Draw::Image { r: self.xr(r), id, radius, clip: self.xclip() }; self.push(d); }
    pub fn person(&mut self, r: Rect, look: &Appearance, yaw: f32) { if !self.vis(r) { return; } let d = Draw::Person { r: self.xr(r), look: Box::new(look.clone()), yaw, clip: self.xclip() }; self.push(d); }
    /// The material alone: shadow, blurred backdrop + tint (or solid), hairline.
    pub fn surface(&mut self, r: Rect, radius: f32, m: Material) {
        if !self.vis(r.inset(-32.0)) && self.m == IDENTITY { return; }
        if self.style == UiStyle::Valley { self.vp_surface(r, m); return; }
        let hair = self.th.hairline; let hw = self.hair() * if self.th.high_contrast { 2.0 } else { 1.0 };
        match m {
            Material::None => {}
            Material::Paper => { self.shadow(r.offset(0.0, 6.0), radius, 12.0, rgba(0x000000, 0.25)); let (p, rule) = (self.th.paper, self.th.paper_rule); self.boxed(r, radius, p, rule, hw); }
            _ => {
                let tint = match m { Material::Thin => self.th.glass_thin, Material::Regular => self.th.glass_regular, _ => self.th.glass_thick };
                if m != Material::Thin { self.shadow(r.offset(0.0, 6.0), radius, 12.0, rgba(0x000000, 0.25)); }
                if self.th.solid_glass { let s = fade(self.th.solid, if self.th.high_contrast { 1.0 } else { 0.92 }); self.boxed(r, radius, s, hair, hw); }
                else { let d = Draw::Glass { r: self.xr(r), radius, tint: self.ca(tint), clip: self.xclip() }; self.push(d); self.stroke(r, radius, hair, hw); }
            }
        }
    }
    /// Surface plus a column area inset by 24.
    pub fn panel(&mut self, key: &str, r: Rect, m: Material, f: impl FnOnce(&mut Ui)) {
        self.surface(r, 20.0, m); if r.contains(self.mouse) { self.hit_any = true; }
        let id = self.id(key).0; self.ids.push(id); self.area(r.inset(24.0), f); self.ids.pop();
    }
    /// Left-to-right black gradient used by Home and Pause: 45% at the edge to 0 at `w`.
    pub fn scrim_left(&mut self, w: f32) { let h = self.canvas[1]; let px = self.fonts.px(); let n = 96; let edge = |i: i32| (i as f32 / n as f32 * w * px).round() / px; for i in 0..n { let t = (i as f32 + 0.5) / n as f32; let a = 0.45 * (1.0 - t).powf(1.6); self.fill(Rect::new(edge(i), 0.0, edge(i + 1) - edge(i), h), 0.0, rgba(0x000000, a)); } }

    // ---------- text ----------
    pub fn line_h(&mut self, st: TextStyle) -> f32 { self.tline(st) }
    pub fn measure(&mut self, s: &str, st: TextStyle) -> f32 { self.tmeasure(s, st) }
    // One text style, two type systems: the valley's embedded faces, or the system fonts of the Plain style.
    pub(crate) fn tline(&mut self, st: TextStyle) -> f32 { if self.style == UiStyle::Valley { (self.vstyle(st).2 * self.a11y.text_scale).round() } else { self.fonts.metrics(st).line } }
    pub(crate) fn tmeasure(&mut self, s: &str, st: TextStyle) -> f32 { if self.style == UiStyle::Valley { let (f, size, _) = self.vstyle(st); self.scribe.measure(s, f, size * self.a11y.text_scale) } else { self.fonts.measure(s, st) } }
    fn vstyle(&self, st: TextStyle) -> (crate::scribe::Typeface, f32, f32) { if self.hand_text && st == TextStyle::Body { (crate::scribe::Typeface::Hand, 17.5, 21.0) } else { crate::valley::vstyle(st) } }
    fn temit(&mut self, s: &str, st: TextStyle, x: f32, y: f32, max_w: f32) -> f32 {
        if self.style != UiStyle::Valley { return self.fonts.emit(s, st, x, y, max_w); }
        let (f, size, line) = self.vstyle(st); let k = self.a11y.text_scale; let m = self.scribe.metrics(f, size * k);
        let base = y + ((line * k).round() - (m.ascent + m.descent)) * 0.5 + m.ascent; let w = self.scribe.emit(s, f, size * k, x, base, max_w);
        self.fonts.quads.append(&mut self.scribe.quads); w
    }
    fn flush_text(&mut self, from: usize, color: Color) {
        let quads = std::mem::take(&mut self.fonts.quads); let clip = self.xclip(); let c = self.ca(color);
        if self.text_shadow && c[3] > 0 { let o = self.hair(); let sc = [0, 0, 0, (c[3] as f32 * 0.4) as u8]; for q in &quads[from..] { self.push(Draw::Glyph { r: self.xr(q.r.offset(0.0, o)), uv: q.uv, color: sc, clip }); } }
        for q in &quads[from..] { self.push(Draw::Glyph { r: self.xr(q.r), uv: q.uv, color: c, clip }); }
        self.fonts.quads = quads; self.fonts.quads.truncate(from);
    }
    /// One line with its line box at (x, y). Returns the width.
    pub fn text(&mut self, x: f32, y: f32, s: &str, st: TextStyle, color: Color) -> f32 { self.text_max(x, y, s, st, color, f32::MAX) }
    pub fn text_max(&mut self, x: f32, y: f32, s: &str, st: TextStyle, color: Color, max_w: f32) -> f32 {
        if s.is_empty() { return 0.0; }
        let lh = self.tline(st);
        if !self.vis(Rect::new(x - 4.0, y - 4.0, max_w.min(4000.0) + 8.0, lh + 8.0)) { return self.tmeasure(s, st).min(max_w); }
        let n = self.fonts.quads.len(); let w = self.temit(s, st, x, y, max_w); self.flush_text(n, color); w
    }
    /// One line inside `r`: vertically centred, cut with an ellipsis.
    pub fn text_in(&mut self, r: Rect, s: &str, st: TextStyle, color: Color, align: Align) {
        if s.is_empty() { return; }
        let lh = self.tline(st); let y = r.y + ((r.h - lh) * 0.5).round();
        let x = match align { Align::Left => r.x, _ => { let w = self.tmeasure(s, st).min(r.w); if align == Align::Center { r.x + ((r.w - w) * 0.5).round() } else { r.right() - w } } };
        self.text_max(x, y, s, st, color, r.w);
    }
    /// Break `s` into lines of at most `w`. Byte ranges go to `self.lines`.
    pub(crate) fn wrap_lines(&mut self, s: &str, st: TextStyle, w: f32) {
        self.lines.clear();
        let space = self.tmeasure(" ", st);
        let mut line_start = 0usize; let mut pen = 0.0f32; let mut i = 0usize; let b = s.as_bytes(); let mut line_end = 0usize;
        while i <= b.len() {
            // next word [i, j)
            let mut j = i; while j < b.len() && b[j] != b' ' && b[j] != b'\n' { j += 1; }
            if j > i {
                let ww = self.tmeasure(&s[i..j], st);
                if pen > 0.0 && pen + ww > w { self.lines.push((line_start as u32, line_end as u32)); line_start = i; pen = 0.0; }
                if ww > w && pen == 0.0 {
                    // A single word wider than the line: break inside it.
                    let mut a = i;
                    while a < j { let mut e = a; let mut last = a; for (k, ch) in s[a..j].char_indices() { let k2 = a + k + ch.len_utf8(); if self.tmeasure(&s[a..k2], st) > w && last > a { break; } last = k2; e = k2; }
                    if e >= j { break; } self.lines.push((a as u32, e as u32)); a = e; }
                    line_start = a; pen = self.tmeasure(&s[a..j], st) + space; line_end = j;
                } else { pen += ww + space; line_end = j; }
            }
            if j >= b.len() { break; }
            if b[j] == b'\n' { self.lines.push((line_start as u32, line_end.max(line_start) as u32)); line_start = j + 1; line_end = j + 1; pen = 0.0; }
            i = j + 1;
        }
        if line_start < b.len() || self.lines.is_empty() || b.last() == Some(&b'\n') { self.lines.push((line_start as u32, line_end.max(line_start).min(b.len()) as u32)); }
    }
    /// Wrapped text from the top-left of `r` (height of `r` is ignored). Returns the height used.
    pub fn text_wrap(&mut self, r: Rect, s: &str, st: TextStyle, color: Color, max_lines: u32) -> f32 {
        if s.is_empty() { return 0.0; }
        let lh = self.tline(st); self.wrap_lines(s, st, r.w);
        let lines = std::mem::take(&mut self.lines); let n = lines.len().min(max_lines.max(1) as usize);
        for (i, (a, b)) in lines.iter().take(n).enumerate() {
            let y = r.y + i as f32 * lh; let seg = &s[*a as usize..*b as usize];
            if i + 1 == n && lines.len() > n { let ew = self.tmeasure("\u{2026}", st); let w = self.text_max(r.x, y, seg, st, color, r.w - ew); self.text(r.x + w, y, "\u{2026}", st, color); }
            else { self.text_max(r.x, y, seg, st, color, r.w + 0.5); }
        }
        self.lines = lines; n as f32 * lh
    }
    pub fn measure_wrap(&mut self, s: &str, st: TextStyle, w: f32) -> f32 { if s.is_empty() { return 0.0; } let lh = self.tline(st); self.wrap_lines(s, st, w); self.lines.len() as f32 * lh }
    /// Wrapped text where every word gets its own colour and optional highlight behind it. `mark(word, index)`.
    pub fn text_marked(&mut self, r: Rect, s: &str, st: TextStyle, mut mark: impl FnMut(&str, usize) -> (Color, Option<Color>)) -> f32 {
        let lh = self.tline(st); let space = self.tmeasure(" ", st);
        let (mut x, mut y, mut i) = (r.x, r.y, 0usize);
        for word in s.split(' ') {
            if word.is_empty() { continue; }
            let w = self.tmeasure(word, st);
            if x > r.x && x + w > r.right() { x = r.x; y += lh; }
            let (c, bg) = mark(word, i); i += 1;
            if let Some(bg) = bg { self.fill(Rect::new(x - 2.0, y + 1.0, w + 4.0, lh - 2.0), 5.0, bg); }
            self.text_max(x, y, word, st, c, r.w); x += w + space;
        }
        y + lh - r.y
    }
    /// One line taking space from the layout.
    pub fn label(&mut self, text: &str, st: TextStyle, color: Color) {
        let lh = self.line_h(st); let natural = self.tmeasure(text, st);
        let in_row = matches!(self.lay.last().map(|l| l.dir), Some(Dir::Row | Dir::RowRev));
        let r = self.alloc(if in_row { natural.ceil() } else { 0.0 }, lh); self.text_in(r, text, st, color, Align::Left);
    }
    /// Wrapped text taking space from the layout.
    pub fn paragraph(&mut self, text: &str, st: TextStyle, color: Color) {
        let a = self.avail(); let w = self.forced.map(|r| r.w).unwrap_or(a.w); let h = self.measure_wrap(text, st, w);
        let r = self.alloc(0.0, h); self.text_wrap(r, text, st, color, 1000);
    }

    // ---------- tips and toasts ----------
    /// Tooltip for the widget just made. Appears after the pointer rests on it.
    pub fn tooltip(&mut self, text: &str) {
        if !self.last.hovered || self.active.0 != 0 { return; }
        if self.hover.0 != self.last_id { self.hover = (self.last_id, 0.0); }
        self.hover.1 += self.dt;
        if self.hover.1 > 0.55 { self.tip.clear(); self.tip.push_str(text); self.tip_at = self.to_canvas(self.last.rect); }
    }
    fn draw_tip(&mut self) {
        if self.tip.is_empty() { if self.hot != self.hover.0 { self.hover = (Id(0), 0.0); } return; }
        let tip = std::mem::take(&mut self.tip); let w = self.measure(&tip, TextStyle::Caption).min(320.0) + 20.0; let c = self.canvas();
        let x = (self.tip_at.center()[0] - w * 0.5).clamp(8.0, (c.w - w - 8.0).max(8.0)); let mut y = self.tip_at.bottom() + 8.0; if y + 26.0 > c.h { y = self.tip_at.y - 34.0; }
        let r = Rect::new(x.round(), y.round(), w, 26.0); let (old, clip) = (self.layer, self.clip_r); self.layer = Layer::Tip as usize; self.clip_r = Rect::EVERYTHING;
        let ink = self.th.ink1; if self.style == UiStyle::Valley { self.vp_surface(r, Material::Thin); } else { self.shadow(r.offset(0.0, 3.0), 7.0, 8.0, rgba(0x000000, 0.25)); let (s, h) = (rgba(0x26282E, 0.98), self.th.hairline); let hw = self.hair(); self.boxed(r, 7.0, s, h, hw); }
        self.text_in(r.inset_xy(10.0, 0.0), &tip, TextStyle::Caption, ink, Align::Left);
        self.layer = old; self.clip_r = clip; self.tip = tip;
    }
    /// A short message at the bottom of the screen for 3 seconds.
    pub fn toast(&mut self, text: &str, kind: ToastKind) { if self.toasts.len() >= 4 { self.toasts.remove(0); } self.toasts.push(Toast { text: text.to_owned(), kind, age: 0.0 }); }
    fn draw_toasts(&mut self) {
        if self.toasts.is_empty() { return; }
        let dt = self.dt; for t in &mut self.toasts { t.age += dt; } self.toasts.retain(|t| t.age < 3.4);
        let toasts = std::mem::take(&mut self.toasts); let c = self.canvas(); let (old, clip) = (self.layer, self.clip_r); self.layer = Layer::Tip as usize; self.clip_r = Rect::EVERYTHING;
        for (i, t) in toasts.iter().rev().enumerate() {
            let a = (t.age / 0.18).min(1.0) * ((3.4 - t.age) / 0.3).clamp(0.0, 1.0); let w = self.measure(&t.text, TextStyle::Callout).min(520.0) + 48.0;
            let r = Rect::new(((c.w - w) * 0.5).round(), c.h - 112.0 - i as f32 * 40.0, w, 32.0); let old_a = self.alpha; self.alpha = a;
            self.surface(r, 16.0, Material::Thick);
            let (icon, col) = match t.kind { ToastKind::Info => (Icon::Info, self.th.info), ToastKind::Good => (Icon::Check, self.th.good), ToastKind::Warn => (Icon::Warn, self.th.warn), ToastKind::Bad => (Icon::Warn, self.th.bad) };
            self.icon(Rect::new(r.x + 12.0, r.y + 8.0, 16.0, 16.0), icon, col); let ink = self.th.ink1; self.text_in(Rect::new(r.x + 34.0, r.y, r.w - 46.0, r.h), &t.text, TextStyle::Callout, ink, Align::Left);
            self.alpha = old_a;
        }
        self.layer = old; self.clip_r = clip; self.toasts = toasts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_matches_the_design_table() {
        assert_eq!(ui_scale_for([1280.0, 720.0], 1.0), 1.0); assert_eq!(ui_scale_for([1920.0, 1080.0], 1.0), 1.25); assert_eq!(ui_scale_for([2560.0, 1440.0], 1.0), 1.5);
        for (w, h) in [(1024.0, 640.0), (1100.0, 700.0), (1440.0, 900.0), (3840.0, 2160.0), (1024.0, 2000.0)] { for u in [0.8, 1.0, 1.25, 1.5] {
            let s = ui_scale_for([w, h], u); assert!(w / s >= 1023.9 && h / s >= 575.9, "{w}x{h} at {u} -> {s}");
        } }
    }
    /// ui.md test 6: `ink1` and `ink2` keep 4.5:1 on every material over a white and a black world, also in High Contrast.
    /// The backdrop is what ws-render hands the glass: blurred and held to an sRGB-encoded luma of 0.45 at most.
    #[test]
    fn text_keeps_its_contrast_on_every_material() {
        let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        let lum = |c: [f32; 3]| 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
        let over = |under: [f32; 3], c: Color| { let a = c[3] as f32 / 255.0; [under[0] + (c[0] as f32 / 255.0 - under[0]) * a, under[1] + (c[1] as f32 / 255.0 - under[1]) * a, under[2] + (c[2] as f32 / 255.0 - under[2]) * a] };
        let ratio = |a: [f32; 3], b: [f32; 3]| { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) };
        for hc in [false, true] {
            let th = Theme::new(&A11y { high_contrast: hc, reduce_transparency: hc, ..Default::default() });
            for world in [[1.0f32; 3], [0.0; 3]] {
                let backdrop = [world[0].min(0.45), world[1].min(0.45), world[2].min(0.45)];
                for (name, tint) in [("thin", th.glass_thin), ("regular", th.glass_regular), ("thick", th.glass_thick)] {
                    let bg = if th.solid_glass { over(world, fade(th.solid, if hc { 1.0 } else { 0.92 })) } else { over(backdrop, tint) };
                    for (ink_name, ink) in [("ink1", th.ink1), ("ink2", th.ink2)] { let r = ratio(over(bg, ink), bg); assert!(r >= 4.5, "{ink_name} on {name} over {world:?} (high contrast {hc}): {r:.2}"); }
                }
            }
            let paper = over([0.0; 3], th.paper); let p = th.on_paper();
            for (ink_name, ink) in [("paper ink", p.ink1), ("paper ink 2", p.ink2)] { let r = ratio(over(paper, ink), paper); assert!(r >= 4.5, "{ink_name}: {r:.2}"); }
            for k in [CauseKind::Deed, CauseKind::Words, CauseKind::Creation, CauseKind::Neglect, CauseKind::Belief, CauseKind::Magic, CauseKind::Director, CauseKind::Setting, CauseKind::Origin] { let r = ratio(over(paper, th.cause_paper(k).1), paper); assert!(r >= 3.0, "cause mark {k:?} on paper: {r:.2}"); }
        }
    }
    #[test]
    fn sheet_matches_the_design_table() {
        let s = sheet_rects(Rect::new(0.0, 0.0, 1280.0, 720.0), true); assert_eq!(s.outer, Rect::new(80.0, 48.0, 1120.0, 624.0)); assert_eq!(s.header.h, 56.0); assert_eq!(s.footer.h, 64.0); assert_eq!(s.sidebar.w, 240.0);
        let s = sheet_rects(Rect::new(0.0, 0.0, 1536.0, 864.0), false); assert_eq!(s.outer, Rect::new(208.0, 48.0, 1120.0, 768.0));
    }
    #[test]
    fn wraps_and_keeps_every_word() {
        let mut ui = Ui::new(); ui.begin_frame(&UiInput { size: [1280.0, 720.0], scale: 2.0, dt: 0.016, ..Default::default() }, &A11y::default());
        let s = "The wolves of the valley now hunt at night because you killed nine of them by the river";
        ui.wrap_lines(s, TextStyle::Body, 200.0);
        assert!(ui.lines.len() >= 3);
        let joined: Vec<&str> = ui.lines.iter().map(|(a, b)| &s[*a as usize..*b as usize]).collect();
        assert_eq!(joined.join(" "), s);
        for l in &joined { assert!(ui.measure(l, TextStyle::Body) <= 200.5); }
        ui.wrap_lines("one\n\ntwo", TextStyle::Body, 200.0); assert_eq!(ui.lines.len(), 3);
    }
}
