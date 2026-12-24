//! What the renderer must draw, in points, painter's order.
use ws_types::*;
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
/// Linear order of drawing. All rects are clipped to `clip`.
#[derive(Clone, Debug)] pub enum Draw {
    /// Rounded box with optional border; colours are premultiplied-free RGBA8.
    Box { r: Rect, radius: f32, fill: [u8; 4], fill2: [u8; 4], border: [u8; 4], border_w: f32, clip: Rect },
    Shadow { r: Rect, radius: f32, blur: f32, color: [u8; 4], clip: Rect },
    /// Blurred copy of the scene behind, tinted.
    Glass { r: Rect, radius: f32, tint: [u8; 4], clip: Rect },
    /// uv in atlas texels of the R8 glyph atlas.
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
