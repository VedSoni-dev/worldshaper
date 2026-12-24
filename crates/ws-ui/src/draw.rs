//! What the renderer must draw, in points, painter's order.
use ws_types::*;
/// Canvas points, origin top-left, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub const ZERO: Rect = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
    /// Used as "no clip".
    pub const EVERYTHING: Rect = Rect { x: -1.0e6, y: -1.0e6, w: 2.0e6, h: 2.0e6 };
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
    #[inline] pub fn right(self) -> f32 { self.x + self.w }
    #[inline] pub fn bottom(self) -> f32 { self.y + self.h }
    #[inline] pub fn center(self) -> [f32; 2] { [self.x + self.w * 0.5, self.y + self.h * 0.5] }
    #[inline] pub fn contains(self, p: [f32; 2]) -> bool { p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h }
    /// Shrink on every side (negative grows).
    #[inline] pub fn inset(self, d: f32) -> Rect { self.inset_xy(d, d) }
    #[inline] pub fn inset_xy(self, dx: f32, dy: f32) -> Rect { Rect { x: self.x + dx, y: self.y + dy, w: (self.w - 2.0 * dx).max(0.0), h: (self.h - 2.0 * dy).max(0.0) } }
    #[inline] pub fn offset(self, dx: f32, dy: f32) -> Rect { Rect { x: self.x + dx, y: self.y + dy, ..self } }
    /// (taken, rest)
    #[inline] pub fn split_left(self, w: f32) -> (Rect, Rect) { let w = w.min(self.w); (Rect { w, ..self }, Rect { x: self.x + w, w: self.w - w, ..self }) }
    #[inline] pub fn split_right(self, w: f32) -> (Rect, Rect) { let w = w.min(self.w); (Rect { x: self.x + self.w - w, w, ..self }, Rect { w: self.w - w, ..self }) }
    #[inline] pub fn split_top(self, h: f32) -> (Rect, Rect) { let h = h.min(self.h); (Rect { h, ..self }, Rect { y: self.y + h, h: self.h - h, ..self }) }
    #[inline] pub fn split_bottom(self, h: f32) -> (Rect, Rect) { let h = h.min(self.h); (Rect { y: self.y + self.h - h, h, ..self }, Rect { h: self.h - h, ..self }) }
    #[inline] pub fn intersect(self, o: Rect) -> Rect { let x = self.x.max(o.x); let y = self.y.max(o.y); Rect { x, y, w: (self.right().min(o.right()) - x).max(0.0), h: (self.bottom().min(o.bottom()) - y).max(0.0) } }
    #[inline] pub fn overlaps(self, o: Rect) -> bool { self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom() }
    /// A w x h rect centred in this one.
    #[inline] pub fn centered(self, w: f32, h: f32) -> Rect { Rect { x: self.x + (self.w - w) * 0.5, y: self.y + (self.h - h) * 0.5, w, h } }
}
/// Linear order of drawing. All rects are clipped to `clip`.
#[derive(Clone, Debug)] pub enum Draw {
    /// Rounded box with optional border; colours are premultiplied-free RGBA8. `fill` -> `fill2` is a vertical gradient, top to bottom
    /// (equal = flat). `radius` is already clamped to half the short side. The border is drawn inside the rect.
    Box { r: Rect, radius: f32, fill: [u8; 4], fill2: [u8; 4], border: [u8; 4], border_w: f32, clip: Rect },
    Shadow { r: Rect, radius: f32, blur: f32, color: [u8; 4], clip: Rect },
    /// Blurred copy of the scene behind, tinted.
    Glass { r: Rect, radius: f32, tint: [u8; 4], clip: Rect },
    /// uv = `[x, y, w, h]` in texels of the R8 coverage atlas (`Ui::atlas()`). The rect maps 1:1 to device pixels at `DrawList::scale`,
    /// so sample with nearest or linear, no mips. Text and the vector icons made by ws-ui both arrive like this.
    Glyph { r: Rect, uv: [u16; 4], color: [u8; 4], clip: Rect },
    /// Item, block, creature or spell icon, rendered by ws-render from its look.
    Icon { r: Rect, thing: Thing, dim: bool, clip: Rect },
    /// World thumbnail or other uploaded image by id.
    Image { r: Rect, id: u64, radius: f32, clip: Rect },
    /// Live 3D preview of a person.
    Person { r: Rect, look: Box<Appearance>, yaw: f32, clip: Rect },

    // ---------- art direction v2: things from the valley (docs/ART_UI.md, docs/build/ui-materials.md) ----------
    /// Affine transform for every following item until the next `Transform` (identity at the start of a list):
    /// `x' = m[0] x + m[2] y + m[4]`, `y' = m[1] x + m[3] y + m[5]`. Clip rects stay in canvas space.
    Transform { m: [f32; 6] },
    /// A slab of a material lying on the screen: paper, leather, canvas, wood, stone, hide, brass, cloth.
    /// `rot` turns it about its centre (radians, clockwise). `edge` shapes the sides named in `sides`
    /// (bit 0 top, 1 right, 2 bottom, 3 left); the others are cut straight. `tint` multiplies the material's own colour
    /// (white = natural; alpha = opacity). `lift` = height above what is under it (pt): contact shadow.
    /// `thick` = visible side on the lower right (pt): a page block, a board. `curl` 0..1 = how unflat: waviness, a raised corner.
    Sheet { r: Rect, rot: f32, radius: f32, stuff: Stuff, edge: Edge, sides: u8, seed: u32, tint: [u8; 4], lift: f32, thick: f32, curl: f32, clip: Rect },
    /// One piece of a stroke: a quadratic curve from `a` to `b` bent toward `c` (a straight line when `c` is their midpoint).
    /// `width` in pt. `u` = distance already drawn along the whole stroke at `a`, so texture runs on across pieces.
    /// `ends`: bit 0 = the stroke begins at `a`, bit 1 = it ends at `b` (round cap; ink pools there).
    /// The kind decides how it is laid down: ink pools, pencil is grainy, wet ink runs, thread is a twisted cord.
    /// Self-contained: no shared buffers. One quad per item; a frame holds at most `INK_FRAME_CURVES`.
    Ink { a: [f32; 2], c: [f32; 2], b: [f32; 2], width: f32, color: [u8; 4], kind: InkKind, seed: u32, u: f32, ends: u8, clip: Rect },
    /// A soft-edged stain or wash filling the ellipse of `r` (turned by `rot`): ink soaking in, a pool of shade,
    /// or with `add` a patch of warm light. `soft` 0..1 = how far the edge fades.
    Blot { r: Rect, rot: f32, color: [u8; 4], soft: f32, seed: u32, add: bool, clip: Rect },
    /// A wax seal: an uneven round of wax with a raised rim, lit from the upper left. `press` 0 = a fresh drop, 1 = stamped flat.
    Seal { c: [f32; 2], radius: f32, color: [u8; 4], seed: u32, press: f32, clip: Rect },
    /// A glyph turned about the centre of its rect (handwriting wobble, angry or enchanted letters). Same atlas and `uv` as `Glyph`.
    Mark { r: Rect, rot: f32, uv: [u16; 4], color: [u8; 4], clip: Rect },
    /// Darkening (or tinting) that grows from nothing at `inner` to `color` at `outer`, measured as a fraction of the half-size of `r`
    /// from its centre: closing eyes, a page going dark at the edges.
    Vignette { r: Rect, color: [u8; 4], inner: f32, outer: f32, clip: Rect },
}
/// What a `Sheet` is made of. All generated from noise; the reference is `ws_ui::soft`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)] #[repr(u8)]
pub enum Stuff { #[default] Paper = 0, Leather = 1, Canvas = 2, Wood = 3, Stone = 4, Hide = 5, Brass = 6, Cloth = 7 }
/// How the sides of a `Sheet` end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)] #[repr(u8)]
pub enum Edge { /** cut clean */ #[default] Straight = 0, /** soft feathered hand-made paper */ Deckle = 1, /** torn: rough, the lighter core showing */ Torn = 2, /** torn in anger: sharp teeth */ Jagged = 3,
    /** straight with a row of waxed stitches inside it */ Stitched = 4, /** stone: angular bites */ Chipped = 5, /** a V cut out of the bottom end (ribbon) */ Notched = 6, /** perforated, a row of small bites */ Dotted = 7 }
/// How an `Ink` stroke is laid down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)] #[repr(u8)]
pub enum InkKind { /** soft uneven line that pools at its ends */ #[default] Ink = 0, /** grainy graphite, for uncertain things */ Pencil = 1, /** damp: a halo and short runs downward */ Wet = 2, /** waxy and broken, a child's hand */ Crayon = 3,
    /** a twisted cord, lit from the upper left, with a small shadow */ Thread = 4, /** the same thread as separate stitches */ Stitch = 5, /** metallic ink with bright flecks */ Gold = 6, /** a chiselled groove: dark, with a lit lower lip */ Carve = 7 }
pub const SIDES_ALL: u8 = 15; pub const SIDE_TOP: u8 = 1; pub const SIDE_RIGHT: u8 = 2; pub const SIDE_BOTTOM: u8 = 4; pub const SIDE_LEFT: u8 = 8;
/// Most `Ink` items ws-ui puts in one frame; more are dropped, nothing is reallocated.
pub const INK_FRAME_CURVES: usize = 6000;
/// The identity for `Draw::Transform`.
pub const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
#[derive(Default)] pub struct DrawList { pub items: Vec<Draw>, /** pt -> px */ pub scale: f32, /** glyph atlas rows changed since last frame */ pub atlas_dirty: Option<(u32, u32)> }
/// 8-bit coverage atlas, ATLAS x ATLAS.
pub const ATLAS: usize = 2048;
#[derive(Clone, Debug, Default)] pub struct UiInput { pub size: [f32; 2], pub scale: f32, pub dt: f32, pub mouse: [f32; 2], pub down: [bool; 3], pub pressed: [bool; 3], pub released: [bool; 3], pub scroll: [f32; 2], pub text: String, pub keys: Vec<UiKey>, pub shift: bool, pub cmd: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum UiKey { Enter, Escape, Tab, Backspace, Delete, Left, Right, Up, Down, Home, End, Space, SelectAll, Copy, Paste, Digit(u8), Action(Action) }
/// What the user asked for. ws-app carries it out.
#[derive(Clone, Debug)] pub enum UiAction {
    Play, OpenWorld(String), CreateWorld { name: String, settings: Box<WorldSettings>, words: String }, DeleteWorld(String), RenameWorld(String, String), ForkWorld(String), ExportWorld(String), ImportFile, RevealWorlds,
    Settings(Box<AppSettings>), SetAiKey(String), ClearAiKey, /** "Try it": ask the chosen provider for one line and report time and text in HomeData::ai_test */ TestAi, SaveCreation(Thing), DeleteCreation(Thing), ExportCreation(Thing), BringCreation(Thing), /** from Home: queue it for that world's next load */ BringCreationTo { thing: Thing, world: String }, /** keep these rules as a named bundle (HomeData::presets) */ SavePreset(String, Box<WorldSettings>), Command(Command), Resume, SaveAndQuit, QuitApp, Sound(Sym), Rebind(Action), Screenshot,
}
