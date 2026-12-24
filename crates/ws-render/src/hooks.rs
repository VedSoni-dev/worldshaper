//! The extension point for everything that is not terrain, sky or post: creatures, particles, forming effects, icons, UI.
//! Contract and examples: docs/build/render-hooks.md.
use crate::{gpu::Gpu, Camera, FrameInput};
use glam::{IVec3, Mat4, Vec3, Vec4};
use std::sync::Arc;
use ws_types::{Appearance, Registry, RenderEvent, SectionPos, SkyState};

/// Prepend to a shader to get `G` (group 0) and the shared maths.
pub const GLOBALS_WGSL: &str = include_str!("shaders/globals.wgsl");
/// Prepend after [`GLOBALS_WGSL`] to get group 1 (shadow maps, patterns, noise, material table) and the lighting model.
pub const SCENE_WGSL: &str = include_str!("shaders/scene.wgsl");

/// Where a pass draws. Formats and depth rules per stage are in docs/build/render-hooks.md.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Depth only into cascade 0 (near, every frame) or 1 (far, redrawn only now and then).
    Shadow(u8),
    /// HDR colour + depth write. Sky is drawn after this stage.
    Opaque,
    /// HDR colour, premultiplied alpha, depth test without write. Drawn after water and glass.
    Translucent,
    /// The final image after tonemapping, premultiplied alpha, no depth.
    Ui,
}
pub const STAGE_SHADOW0: u32 = 1;
pub const STAGE_SHADOW1: u32 = 2;
pub const STAGE_OPAQUE: u32 = 4;
pub const STAGE_TRANSLUCENT: u32 = 8;
pub const STAGE_UI: u32 = 16;
impl Stage {
    pub const fn bit(self) -> u32 {
        match self { Stage::Shadow(0) => STAGE_SHADOW0, Stage::Shadow(_) => STAGE_SHADOW1, Stage::Opaque => STAGE_OPAQUE, Stage::Translucent => STAGE_TRANSLUCENT, Stage::Ui => STAGE_UI }
    }
}

/// CPU mirror of `Globals` in globals.wgsl. Field meanings are documented there.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GlobalsData {
    pub view_proj: [[f32; 4]; 4], pub main_view_proj: [[f32; 4]; 4], pub inv_view_proj: [[f32; 4]; 4], pub shadow_vp: [[[f32; 4]; 4]; 2],
    pub cam_block: [i32; 4], pub cam_frac: [f32; 4], pub cam_wrap: [f32; 4], pub cam_right: [f32; 4], pub cam_up: [f32; 4], pub cam_fwd: [f32; 4],
    pub key_dir: [f32; 4], pub key_color: [f32; 4], pub sun_dir: [f32; 4], pub moon_dir: [f32; 4],
    pub sky_zenith: [f32; 4], pub sky_horizon: [f32; 4], pub sky_glow: [f32; 4], pub ambient_sky: [f32; 4], pub ambient_ground: [f32; 4], pub block_light: [f32; 4],
    pub fog_color: [f32; 4], pub fog_params: [f32; 4], pub weather: [f32; 4], pub wind: [f32; 4], pub grass_tint: [f32; 4], pub water_tint: [f32; 4],
    pub screen: [f32; 4], pub shadow: [f32; 4], pub post: [f32; 4], pub quality: [f32; 4], pub ripple: [f32; 4], pub ripple_color: [f32; 4], pub target_block: [f32; 4], pub extra: [f32; 4], pub misc: [f32; 4], pub post2: [f32; 4],
    pub held_light: [f32; 4], pub rain: [f32; 4], pub bolt: [f32; 4], pub sun_screen: [f32; 4],
    pub sky_fx: [f32; 4], pub moons: [[f32; 4]; 4],
    pub grade_lo: [f32; 4], pub grade_hi: [f32; 4], pub air: [f32; 4], pub mote: [f32; 4], pub mote_color: [f32; 4], pub land: [f32; 4], pub bloom: [f32; 4],
}

/// What the quality step and the settings currently allow. Passes should scale their own work with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualityState {
    /// 0 = best .. 5 = cheapest.
    pub step: u8,
    /// Scene resolution relative to the output.
    pub render_scale: f32,
    pub shadows: bool,
    /// Contact darkness, mirrors in water and wet ground, lit air.
    pub contact: bool, pub mirrors: bool, pub air: bool, pub clear_water: bool,
    /// Second cascade in use.
    pub far_shadows: bool,
    pub bloom: bool,
    pub clouds: bool,
    /// 0..1 multiplier for particle counts.
    pub particles: f32,
    /// Small detail (face features, tufts, fine parts) is worth drawing within this many metres.
    pub detail_distance: f32,
    /// Where distant terrain ends, metres.
    pub far: f32,
}

/// Right-handed view matrix looking along `dir` (unit) from `eye`.
pub fn look_to(eye: Vec3, dir: Vec3, up: Vec3) -> Mat4 {
    let s = dir.cross(up).normalize();
    let u = s.cross(dir);
    Mat4::from_cols(Vec4::new(s.x, u.x, -dir.x, 0.0), Vec4::new(s.y, u.y, -dir.y, 0.0), Vec4::new(s.z, u.z, -dir.z, 0.0), Vec4::new(-s.dot(eye), -u.dot(eye), dir.dot(eye), 1.0))
}
/// The scene projection: right-handed, reverse-Z (near = 1, far = 0), infinite far plane.
pub fn perspective_reverse(fov_y: f32, aspect: f32, near: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    Mat4::from_cols(Vec4::new(f / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, f, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0))
}
/// Right-handed orthographic projection with depth 0 (near) .. 1 (far), as the shadow cascades use.
pub fn orthographic(half_w: f32, half_h: f32, near: f32, far: f32) -> Mat4 {
    let d = 1.0 / (far - near);
    Mat4::from_cols(Vec4::new(1.0 / half_w, 0.0, 0.0, 0.0), Vec4::new(0.0, 1.0 / half_h, 0.0, 0.0), Vec4::new(0.0, 0.0, -d, 0.0), Vec4::new(0.0, 0.0, -near * d, 1.0))
}

/// Five planes in render space; a point is inside when `dot(plane.xyz, p) + plane.w >= 0` for all.
#[derive(Clone, Copy, Debug)]
pub struct Frustum { pub planes: [Vec4; 5] }
impl Frustum {
    pub fn from_view_proj(m: &Mat4) -> Self {
        let r = |i: usize| m.row(i);
        // Reverse-Z with infinite far: left, right, bottom, top, near. There is no far plane.
        let mut p = [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(3) - r(2)];
        for q in &mut p { let l = q.truncate().length(); if l > 0.0 { *q /= l; } }
        Frustum { planes: p }
    }
    #[inline] pub fn sphere(&self, c: Vec3, radius: f32) -> bool { self.planes.iter().all(|p| p.truncate().dot(c) + p.w >= -radius) }
    #[inline] pub fn aabb(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|p| { let n = p.truncate(); let v = Vec3::select(n.cmpge(Vec3::ZERO), max, min); n.dot(v) + p.w >= 0.0 })
    }
}

/// Per-frame facts handed to every pass. All positions that go to the GPU are in **render space** = world - `cam.pos`.
pub struct FrameCtx<'a> {
    pub shared: &'a Shared,
    /// The camera actually used this frame (shake applied).
    pub cam: Camera,
    pub cam_block: IVec3,
    /// Render space -> clip, main camera, reverse-Z, infinite far.
    pub view_proj: Mat4,
    pub view: Mat4,
    pub proj: Mat4,
    /// Render space -> clip of each shadow cascade.
    pub shadow_vp: [Mat4; 2],
    pub frustum: Frustum,
    pub time: f32,
    pub dt: f32,
    pub frame: u64,
    /// Scene resolution in px (Shadow/Opaque/Translucent stages).
    pub render_size: (u32, u32),
    /// Output resolution in px (Ui stage).
    pub out_size: (u32, u32),
    pub quality: QualityState,
    pub sky: &'a SkyState,
    /// Everything the shaders see; copy and patch `view_proj` to render your own view (icons, previews).
    pub globals: &'a GlobalsData,
    /// Moving lights: `lights.add(pos, color, radius, ttl)` to cast one, `lights.at(pos)` for the light reaching a point.
    pub lights: &'a crate::lights::LightSink,
    pub(crate) visible: &'a crate::sections::Sections,
}
impl FrameCtx<'_> {
    /// World position -> render space.
    #[inline] pub fn rel(&self, world: Vec3) -> Vec3 { world - self.cam.pos }
    /// False when the section holding `world` was hidden by frustum or cave culling this frame. Unknown sections count as visible.
    pub fn section_visible(&self, world: Vec3) -> bool { self.visible.is_visible(SectionPos::new((world.x.floor() as i32) >> 5, (world.y.floor() as i32) >> 5, (world.z.floor() as i32) >> 5)) }
    /// Sphere in world space against the main frustum.
    #[inline] pub fn sphere_visible(&self, world: Vec3, radius: f32) -> bool { self.frustum.sphere(world - self.cam.pos, radius) }
}

/// Bind group layouts, bind groups and samplers owned by the renderer and usable by any pass.
pub struct Shared {
    /// Group 0: one uniform buffer holding `Globals`.
    pub globals_layout: wgpu::BindGroupLayout,
    /// Group 0 for the main view (Opaque, Translucent, Ui stages).
    pub globals_main: wgpu::BindGroup,
    /// Group 0 for Shadow(0) and Shadow(1): same data with `view_proj` = that cascade.
    pub globals_shadow: [wgpu::BindGroup; 2],
    /// Group 1: shadow maps, patterns, noise, material table. Not available in Shadow stages (the maps are being written).
    pub scene_layout: wgpu::BindGroupLayout,
    pub scene: wgpu::BindGroup,
    pub linear_clamp: wgpu::Sampler,
    pub linear_repeat: wgpu::Sampler,
    pub nearest_clamp: wgpu::Sampler,
    pub shadow_sampler: wgpu::Sampler,
    /// Depth array, 2 layers.
    pub shadow_view: wgpu::TextureView,
    pub material_buffer: wgpu::Buffer,
    /// [main, shadow near, shadow far, rain map]
    pub(crate) globals_buf: [wgpu::Buffer; 4],
    pub(crate) globals_rain: wgpu::BindGroup,
    pub(crate) rain_view: wgpu::TextureView,
    pub(crate) rain_layout: wgpu::BindGroupLayout,
    pub(crate) rain_bind: wgpu::BindGroup,
    /// Group 1 with only the material table, for depth-only passes that must tell leaves from glass.
    pub(crate) mat_layout: wgpu::BindGroupLayout,
    pub(crate) mat_bind: wgpu::BindGroup,
    pub(crate) lights_buf: wgpu::Buffer,
    pub(crate) mist_buf: wgpu::Buffer,
    pub(crate) mist_layout: wgpu::BindGroupLayout,
    pub(crate) mist_bind: wgpu::BindGroup,
    pub(crate) shadow_layers: [wgpu::TextureView; 2],
}
impl Shared {
    /// Group 0 to bind for `stage`.
    pub fn globals(&self, stage: Stage) -> &wgpu::BindGroup { match stage { Stage::Shadow(c) => &self.globals_shadow[(c as usize).min(1)], _ => &self.globals_main } }
}

/// Views that are recreated when the window or the render scale changes. Rebuild bind groups that hold them in [`Pass::resize`].
pub struct TargetViews<'a> {
    /// Scene depth, readable in the Translucent stage (it is bound read-only there).
    pub depth: &'a wgpu::TextureView,
    /// Tonemapped scene, quarter resolution and blurred, linear colour: the backdrop for glass panels. Sample with `linear_clamp`.
    pub ui_blur: &'a wgpu::TextureView,
    pub render_size: (u32, u32),
    pub out_size: (u32, u32),
}

/// What a pass reports for the frame statistics.
#[derive(Clone, Copy, Debug, Default)]
pub struct PassCounts { pub draws: u32, pub ents: u32 }

/// One self-contained piece of the frame. Register it in `hook_list::install`. Every method has a default, implement what you need.
/// Nothing here may allocate per frame once warmed up.
pub trait Pass {
    fn name(&self) -> &'static str;
    /// OR of the `STAGE_*` bits this pass draws in. Read once per frame after `prepare`.
    fn stages(&self) -> u32 { 0 }
    /// True when the Ui stage will sample `TargetViews::ui_blur` this frame; the renderer only fills it on demand.
    fn wants_ui_blur(&self) -> bool { false }
    fn registry(&mut self, _gpu: &Gpu, _reg: &Arc<Registry>) {}
    fn people(&mut self, _gpu: &Gpu, _people: &Arc<Vec<Appearance>>) {}
    /// `now` is the same clock as `FrameInput::time`.
    fn event(&mut self, _gpu: &Gpu, _e: &RenderEvent, _now: f32) {}
    /// `Renderer::image`: an RGBA8 picture for `Draw::Image { id }`.
    fn image(&mut self, _gpu: &Gpu, _id: u64, _w: u32, _h: u32, _rgba: &[u8]) {}
    fn clear_world(&mut self) {}
    /// Called once after creation and again whenever a view in `TargetViews` was recreated.
    fn resize(&mut self, _gpu: &Gpu, _shared: &Shared, _t: &TargetViews) {}
    /// Once per frame, before any scene pass. Interpolate, cull, fill instance buffers with `queue.write_buffer`, and encode any
    /// offscreen passes of your own (icon atlas, previews) into `enc`.
    fn prepare(&mut self, _gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _f: &FrameInput, _ctx: &FrameCtx) {}
    /// Record draws for one stage. The pass already has the right targets and viewport; no pipeline or bind group is set.
    /// May be called again with the same prepared data (captures replay the Ui stage).
    fn draw(&mut self, _stage: Stage, _rp: &mut wgpu::RenderPass<'_>, _ctx: &FrameCtx) {}
    fn counts(&self) -> PassCounts { PassCounts::default() }
    /// Approximate GPU memory held, bytes.
    fn gpu_bytes(&self) -> u64 { 0 }
}
