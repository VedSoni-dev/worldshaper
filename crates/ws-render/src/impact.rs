//! Impact frames and camera feel. A heavy blow freezes attacker and victim for 40 to 90 ms (in `entities`), kicks the camera,
//! and for the last one to three frames of that freeze the picture turns into stark ink (`impact.wgsl`).
//! All of it is presentation: the sim never pauses. `reduce_flashes` removes the ink frames, `reduce_motion` the kick and shake.
use crate::entities::{buffer, hash, hash01};
use crate::gpu::{bind_buf, bind_samp, bind_tex, samp_entry, tex_entry, uniform_entry, Gpu, FLOAT_TEX};
use crate::hooks::{FrameCtx, Shared, TargetViews};
use crate::vfx::{reduce_flashes, reduce_motion, INK, PAPER};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

/// Least time between two runs of ink frames, seconds: never more than two flashes a second.
pub const FRAME_GAP: f32 = 0.5;

/// What the camera should add this frame. Apply to the `Camera` before `Renderer::frame` (or inside it, next to the shake).
#[derive(Clone, Copy, Debug)]
pub struct CamKick { /** world space */ pub pos: Vec3, pub yaw: f32, pub pitch: f32, /** multiply the field of view */ pub fov_mul: f32 }
impl Default for CamKick { fn default() -> Self { CamKick { pos: Vec3::ZERO, yaw: 0.0, pitch: 0.0, fov_mul: 1.0 } } }
static CAM: parking_lot::Mutex<CamKick> = parking_lot::Mutex::new(CamKick { pos: Vec3::ZERO, yaw: 0.0, pitch: 0.0, fov_mul: 1.0 });
/// The kick, recoil and shake from blows, as of the last frame drawn. All zero under `reduce_motion`.
pub fn camera_feel() -> CamKick { *CAM.lock() }
/// `cam` with the kick applied.
pub fn kicked(mut cam: crate::Camera) -> crate::Camera { let k = camera_feel(); cam.pos += k.pos; cam.yaw += k.yaw; cam.pitch = (cam.pitch + k.pitch).clamp(-1.55, 1.55); cam.fov_deg *= k.fov_mul; cam }

#[derive(Clone, Copy, Debug)]
pub struct ImpactState {
    /// The run of ink frames: starts at `at`, `left` frames still to draw out of `total`.
    at: f32, left: u8, total: u8, focus: Vec3, dir: Vec3, accent: u32, seed: u32, reach: f32, last: f32, three_tone: bool,
    // camera springs, view space (x right, y up, z forward)
    kick: Vec3, kick_v: Vec3, rot: Vec2, rot_v: Vec2, fov: f32, fov_v: f32, shake: f32,
    /// Ink frames drawn since start, for tests and the statistics line.
    pub drawn: u32,
}
impl Default for ImpactState {
    fn default() -> Self { ImpactState { at: -9.0, left: 0, total: 0, focus: Vec3::ZERO, dir: Vec3::X, accent: 0, seed: 1, reach: 2.0, last: -9.0, three_tone: false, kick: Vec3::ZERO, kick_v: Vec3::ZERO, rot: Vec2::ZERO, rot_v: Vec2::ZERO, fov: 0.0, fov_v: 0.0, shake: 0.0, drawn: 0 } }
}
impl ImpactState {
    /// Ask for `frames` (1..=3) ink frames starting at `start`. `accent` 0 = paper and ink only. Refused when one ran less than `FRAME_GAP` ago
    /// or when flashes are reduced; returns whether it will happen.
    pub fn frames(&mut self, start: f32, frames: u8, focus: Vec3, dir: Vec3, reach: f32, accent: u32, now: f32) -> bool {
        if reduce_flashes() || reduce_motion() || start - self.last < FRAME_GAP || now < self.last { return false; }
        self.at = start; self.left = frames.clamp(1, 3); self.total = self.left; self.focus = focus; self.dir = dir; self.reach = reach.clamp(1.2, 8.0); self.accent = accent; self.three_tone = accent & 0xFF_FFFF != 0;
        self.seed = hash(self.seed ^ (now * 1000.0) as u32); self.last = start;
        true
    }
    /// A shove along `dir` (world) of strength `power` 0..1: the view is pushed, punches in and rattles.
    pub fn kick(&mut self, dir: Vec3, power: f32, basis: (Vec3, Vec3, Vec3)) {
        let (fwd, right, up) = basis;
        let v = Vec3::new(dir.dot(right), dir.dot(up), dir.dot(fwd));
        self.kick_v += v * (0.9 + 2.2 * power);
        let s = if hash01(self.seed ^ 77) > 0.5 { 1.0 } else { -1.0 };
        self.rot_v += Vec2::new(v.x * 0.7 + s * 0.12, 0.35 + 0.25 * v.y.abs()) * power * 1.2;
        self.fov_v -= 1.1 * power;
        self.shake = (self.shake + power * 0.9).min(1.6);
    }
    /// A rattle with no direction: a tree landing, a slam nearby.
    pub fn shake(&mut self, power: f32) { self.shake = (self.shake + power).min(1.6); }
    pub fn active(&self, now: f32) -> bool { self.left > 0 && now >= self.at }
    /// True while a run of ink frames is waiting or showing: other effects hold their brightest moment for after it.
    pub fn pending(&self) -> bool { self.left > 0 }
    /// Once per frame: springs, and the kick published for the camera.
    pub fn update(&mut self, now: f32, dt: f32, basis: (Vec3, Vec3, Vec3)) -> CamKick {
        let h = dt.min(0.033);
        let (fwd, right, up) = basis;
        // stiff, a little under-damped: out fast, back with one small overshoot
        self.kick_v += (-260.0 * self.kick - 21.0 * self.kick_v) * h; self.kick += self.kick_v * h;
        self.rot_v += (-240.0 * self.rot - 20.0 * self.rot_v) * h; self.rot += self.rot_v * h;
        self.fov_v += (-300.0 * self.fov - 22.0 * self.fov_v) * h; self.fov += self.fov_v * h;
        self.shake = (self.shake - dt * 3.2).max(0.0);
        let mut out = CamKick::default();
        if !reduce_motion() {
            let k = self.shake * self.shake;
            let j = Vec3::new((now * 61.0).sin() + (now * 97.0 + 1.0).sin() * 0.5, (now * 71.0 + 2.0).sin() + (now * 113.0).sin() * 0.5, 0.0) * 0.012 * k;
            let v = (self.kick + j).clamp_length_max(0.35);
            out.pos = right * v.x + up * v.y + fwd * v.z;
            out.yaw = (self.rot.x * 0.05 + (now * 53.0).sin() * 0.006 * k).clamp(-0.08, 0.08);
            out.pitch = (self.rot.y * 0.05 + (now * 67.0 + 0.5).sin() * 0.005 * k).clamp(-0.08, 0.08);
            out.fov_mul = (1.0 + self.fov * 0.6).clamp(0.9, 1.06);
        }
        *CAM.lock() = out;
        out
    }
    /// End of the frame: one ink frame has been shown.
    pub fn shown(&mut self, now: f32) { if self.active(now) { self.left -= 1; self.drawn += 1; } }
}

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct ImpactU { inv_view_proj: [[f32; 4]; 4], focus: [f32; 4], focus_px: [f32; 4], paper: [f32; 4], ink: [f32; 4], accent: [f32; 4], misc: [f32; 4], size: [f32; 4] }
fn lin(c: u32) -> [f32; 3] { let f = |s: u32| (((c >> s) & 255) as f32 / 255.0).powf(2.2); [f(16), f(8), f(0)] }

pub struct ImpactGpu { pipeline: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout, ubuf: wgpu::Buffer, bind: Option<wgpu::BindGroup>, on: bool, srgb: bool }
impl ImpactGpu {
    pub fn new(gpu: &Gpu) -> Self {
        let d = &gpu.device; let fs = wgpu::ShaderStages::FRAGMENT;
        let module = gpu.shader("impact", &[include_str!("impact.wgsl")]);
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("impact"), entries: &[uniform_entry(0, fs), tex_entry(1, fs, wgpu::TextureViewDimension::D2, wgpu::TextureSampleType::Depth), tex_entry(2, fs, wgpu::TextureViewDimension::D2, FLOAT_TEX), samp_entry(3, fs, wgpu::SamplerBindingType::Filtering)] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("impact"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some("impact"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(gpu.ui_target())] }), multiview_mask: None, cache: None });
        ImpactGpu { pipeline, layout, ubuf: buffer(d, "impact uniform", std::mem::size_of::<ImpactU>() as u64, wgpu::BufferUsages::UNIFORM), bind: None, on: false, srgb: gpu.out_srgb }
    }
    pub fn resize(&mut self, gpu: &Gpu, shared: &Shared, t: &TargetViews) {
        self.bind = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("impact"), layout: &self.layout, entries: &[bind_buf(0, &self.ubuf), bind_tex(1, t.depth), bind_tex(2, t.ui_blur), bind_samp(3, &shared.linear_clamp)] }));
    }
    /// True when this frame is an ink frame: the pass then needs the blurred scene.
    pub fn on(&self) -> bool { self.on }
    pub fn prepare(&mut self, gpu: &Gpu, st: &ImpactState, ctx: &FrameCtx) {
        self.on = st.active(ctx.time) && self.bind.is_some();
        if !self.on { return; }
        let focus = ctx.rel(st.focus);
        let clip = ctx.view_proj * focus.extend(1.0);
        let mut px = if clip.w > 0.05 { Vec2::new(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5) } else { Vec2::splat(0.5) };
        px = px.clamp(Vec2::splat(0.08), Vec2::splat(0.92));
        let tip = ctx.view_proj * (focus + st.dir).extend(1.0);
        let mut sd = if tip.w > 0.05 && clip.w > 0.05 { Vec2::new(tip.x / tip.w - clip.x / clip.w, clip.y / clip.w - tip.y / tip.w) } else { Vec2::X };
        if sd.length_squared() < 1e-6 { sd = Vec2::X; }
        let frame = (st.total - st.left) as f32;
        let (p, i, a) = (lin(PAPER), lin(INK), lin(if st.three_tone { st.accent } else { 0xC8402E }));
        let u = ImpactU { inv_view_proj: ctx.view_proj.inverse().to_cols_array_2d(), focus: [focus.x, focus.y, focus.z, st.reach], focus_px: [px.x, px.y, sd.x, sd.y],
            paper: [p[0], p[1], p[2], 1.0], ink: [i[0], i[1], i[2], 1.0], accent: [a[0], a[1], a[2], if st.three_tone { 1.0 } else { 0.0 }],
            misc: [frame, (st.seed & 1023) as f32 / 1023.0, ctx.out_size.0 as f32 / ctx.out_size.1.max(1) as f32, if self.srgb { 0.0 } else { 1.0 }],
            size: [ctx.out_size.0 as f32, ctx.out_size.1 as f32, ctx.render_size.0 as f32, ctx.render_size.1 as f32] };
        gpu.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
    }
    /// Ui stage, before the interface.
    pub fn draw(&self, rp: &mut wgpu::RenderPass<'_>) -> u32 {
        let (true, Some(bind)) = (self.on, &self.bind) else { return 0 };
        rp.set_pipeline(&self.pipeline); rp.set_bind_group(0, bind, &[]); rp.draw(0..3, 0..1);
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const B: (Vec3, Vec3, Vec3) = (Vec3::NEG_Z, Vec3::X, Vec3::Y);
    #[test] fn ink_frames_run_one_to_three_frames_and_never_strobe() {
        let mut s = ImpactState::default();
        assert!(s.frames(1.0, 9, Vec3::ZERO, Vec3::X, 2.0, 0, 0.95));
        let (mut shown, mut t) = (0, 0.9f32);
        while t < 1.3 { if s.active(t) { shown += 1; } s.shown(t); t += 1.0 / 60.0; }
        assert_eq!(shown, 3);
        // a second blow straight after is refused; half a second later it is allowed
        assert!(!s.frames(1.2, 2, Vec3::ZERO, Vec3::X, 2.0, 0, 1.2));
        assert!(s.frames(1.0 + FRAME_GAP + 0.01, 1, Vec3::ZERO, Vec3::X, 2.0, 0xFF8800, 1.5));
        let mut n = 0; let mut t = 1.4f32; while t < 2.0 { if s.active(t) { n += 1; } s.shown(t); t += 1.0 / 60.0; }
        assert_eq!(n, 1);
    }
    #[test] fn the_kick_goes_out_and_comes_home() {
        let mut s = ImpactState::default();
        s.kick(Vec3::NEG_Z, 1.0, B);
        let (mut far, mut t) = (0.0f32, 0.0f32);
        let mut k = CamKick::default();
        while t < 1.5 { k = s.update(t, 1.0 / 60.0, B); far = far.max(k.pos.length()); assert!(k.pos.length() < 0.36 && k.yaw.abs() <= 0.08 && k.pitch.abs() <= 0.08 && (0.9..=1.06).contains(&k.fov_mul)); t += 1.0 / 60.0; }
        assert!(far > 0.03, "no kick: {far}"); assert!(k.pos.length() < 0.004 && (k.fov_mul - 1.0).abs() < 0.004, "did not settle: {k:?}");
    }
}
