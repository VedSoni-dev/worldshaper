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
}
#[derive(Default)] pub struct DrawList { pub items: Vec<Draw>, /** pt -> px */ pub scale: f32, /** glyph atlas rows changed since last frame */ pub atlas_dirty: Option<(u32, u32)> }
/// 8-bit coverage atlas, ATLAS x ATLAS.
pub const ATLAS: usize = 2048;
#[derive(Clone, Debug, Default)] pub struct UiInput { pub size: [f32; 2], pub scale: f32, pub dt: f32, pub mouse: [f32; 2], pub down: [bool; 3], pub pressed: [bool; 3], pub released: [bool; 3], pub scroll: [f32; 2], pub text: String, pub keys: Vec<UiKey>, pub shift: bool, pub cmd: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum UiKey { Enter, Escape, Tab, Backspace, Delete, Left, Right, Up, Down, Home, End, Space, SelectAll, Copy, Paste, Digit(u8), Action(Action) }
/// What the user asked for. ws-app carries it out.
#[derive(Clone, Debug)] pub enum UiAction {
    Play, OpenWorld(String), CreateWorld { name: String, settings: Box<WorldSettings>, words: String }, DeleteWorld(String), RenameWorld(String, String), ForkWorld(String), ExportWorld(String), ImportFile, RevealWorlds,
    Settings(Box<AppSettings>), SetAiKey(String), ClearAiKey, SaveCreation(Thing), DeleteCreation(Thing), ExportCreation(Thing), BringCreation(Thing), Command(Command), Resume, SaveAndQuit, QuitApp, Sound(Sym), Rebind(Action), Screenshot,
}
