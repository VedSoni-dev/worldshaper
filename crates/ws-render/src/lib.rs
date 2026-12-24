//! wgpu renderer. Design: docs/design/renderer.md.
pub mod entities; pub mod forming; pub mod gpu; pub mod hooks; pub mod icons; mod hook_list; mod sections;
mod arena; mod glow; mod grass; mod land; pub mod lights; pub mod looks; mod lod; pub mod material; pub mod patterns; mod pipes; mod renderer; pub mod sky; mod targets; pub mod particles; pub mod ui_pass;
pub mod impact; pub mod spellfx; pub mod vfx; pub mod vfx_events; pub mod vfx_parts; pub mod vfx_swing; pub mod vfx_title;
pub use gpu::{Gpu, DEPTH_FORMAT, LDR_FORMAT, SHADOW_FORMAT, SHADOW_RES};
pub use hooks::*;
pub use renderer::{CpuSplit, PassStat, Renderer};
use glam::Vec3; use ws_types::*; use ws_ui::DrawList;
/// `pos` is the eye. Yaw 0 looks north (-Z), positive yaw turns towards east (+X); pitch is positive upwards. Radians.
#[derive(Clone, Copy, Debug)] pub struct Camera { pub pos: Vec3, pub yaw: f32, pub pitch: f32, pub fov_deg: f32, pub third_person: bool }
impl Camera {
    pub fn forward(&self) -> Vec3 { let (sy, cy) = self.yaw.sin_cos(); let (sp, cp) = self.pitch.clamp(-1.553, 1.553).sin_cos(); Vec3::new(sy * cp, sp, -cy * cp) }
    /// (forward, right, up), orthonormal.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) { let f = self.forward(); let r = f.cross(Vec3::Y).normalize(); (f, r, r.cross(f)) }
}
pub struct FrameInput<'a> { pub snap: &'a Snapshot, /** 0..1 between prev and pos */ pub alpha: f32, pub cam: Camera, pub time: f32, pub dt: f32, pub ui: Option<&'a DrawList>, pub atlas: &'a [u8], pub hide_hand: bool }
#[derive(Clone, Copy, Debug, Default)] pub struct FrameStats { pub cpu_ms: f32, pub gpu_ms: f32, pub draws: u32, pub quads: u32, pub sections: u32, pub ents: u32, pub gpu_mb: f32 }
pub mod anyhow_lite { pub type Result<T> = std::result::Result<T, String>; }
