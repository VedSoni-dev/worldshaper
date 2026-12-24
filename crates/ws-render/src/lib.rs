//! wgpu renderer. Design: docs/design/renderer.md.
pub mod entities; pub mod forming; pub mod gpu; pub mod hooks; mod hook_list; mod sections; pub mod particles;
pub use gpu::{Gpu, DEPTH_FORMAT, LDR_FORMAT, SHADOW_FORMAT, SHADOW_RES};
pub use hooks::*;
use glam::Vec3; use std::sync::Arc; use ws_types::*; use ws_ui::DrawList; use ws_voxel::{LodTile, MeshOutput};
#[derive(Clone, Copy, Debug)] pub struct Camera { pub pos: Vec3, pub yaw: f32, pub pitch: f32, pub fov_deg: f32, pub third_person: bool }
pub struct FrameInput<'a> { pub snap: &'a Snapshot, /** 0..1 between prev and pos */ pub alpha: f32, pub cam: Camera, pub time: f32, pub dt: f32, pub ui: Option<&'a DrawList>, pub atlas: &'a [u8], pub hide_hand: bool }
#[derive(Clone, Copy, Debug, Default)] pub struct FrameStats { pub cpu_ms: f32, pub gpu_ms: f32, pub draws: u32, pub quads: u32, pub sections: u32, pub ents: u32, pub gpu_mb: f32 }
pub struct Renderer {}
impl Renderer {
    /// `window` None = offscreen (bots, bench, thumbnails).
    pub fn new(_window: Option<Arc<winit::window::Window>>, _w: u32, _h: u32, _s: &AppSettings) -> anyhow_lite::Result<Renderer> { Ok(Renderer {}) }
    pub fn resize(&mut self, _w: u32, _h: u32) {}
    pub fn settings(&mut self, _s: &AppSettings) {}
    /// 0 = best .. 5 = cheapest. Called by the governor when hot or slow.
    pub fn quality_step(&mut self, _q: u8) {}
    pub fn registry(&mut self, _r: Arc<Registry>) {}
    pub fn people(&mut self, _p: Arc<Vec<Appearance>>) {}
    pub fn mesh(&mut self, _m: MeshOutput) {}
    pub fn remove_section(&mut self, _p: SectionPos) {}
    pub fn lod(&mut self, _t: LodTile) {}
    pub fn clear_world(&mut self) {}
    /// Fx, Forming, Ripple, Shake, Bubble.
    pub fn event(&mut self, _e: &RenderEvent) {}
    pub fn image(&mut self, _id: u64, _w: u32, _h: u32, _rgba: &[u8]) {}
    /// Sections worth meshing first are the ones in view.
    pub fn visible(&self, _p: SectionPos) -> bool { true }
    pub fn frame(&mut self, _f: &FrameInput) -> FrameStats { FrameStats::default() }
    /// RGBA8 of the last frame, scaled. Blocks; not for the game loop.
    pub fn capture(&mut self, _w: u32, _h: u32) -> Vec<u8> { vec![] }
    /// Starts an async thumbnail; poll until Some.
    pub fn request_thumb(&mut self) {} pub fn poll_thumb(&mut self) -> Option<Vec<u8>> { None }
}
pub mod anyhow_lite { pub type Result<T> = std::result::Result<T, String>; }
