//! The frame: uploads, culling, shadows, opaque, translucent, post, UI. Design: docs/design/renderer.md; notes: docs/build/renderer.md.
use crate::gpu::{self, Gpu, LDR_FORMAT, SHADOW_RES};
use crate::hooks::*;
use crate::lod::Lod;
use crate::material::{self, MaterialGpu};
use crate::pipes::Pipes;
use crate::sections::{Draw, Sections};
use crate::sky::{self, CLOUD_Y};
use crate::targets::{self, PostLayouts, Targets, BLOOM_LEVELS};
use crate::{Camera, FrameInput, FrameStats};
use glam::{DVec3, IVec3, Mat4, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Instant;
use ws_types::*;
use ws_voxel::{LodTile, MeshOutput};

const NEAR: f32 = 0.05;
/// Cascade half sizes in metres, and how far each is trusted in the shader.
const C0_RADIUS: f32 = 32.0;
const C0_RANGE: f32 = 29.0;
const C1_RADIUS: f32 = 128.0;
const C1_RANGE: f32 = 108.0;
/// The far cascade is centred on a 16 m grid so it survives many frames.
const C1_SNAP: f64 = 16.0;
const LIGHT_DIST: f32 = 300.0;
const MAX_PASSES: usize = 32;
/// Half size of the rain cover map in metres; it is centred on a 4 m grid so it survives small moves.
const RAIN_HALF: f32 = 24.0;
/// A lightning flash lasts this long, and the next cannot start sooner than `FLASH_GAP` after it began (seconds).
const FLASH_TIME: f32 = 0.26;
const FLASH_GAP: f32 = 0.34;
const THUMB: (u32, u32) = (480, 270);
/// Rows of a texture-to-buffer copy must be a multiple of 256 bytes.
const THUMB_ROW: u32 = (THUMB.0 * 4).div_ceil(256) * 256;

/// Where the CPU time of the last frame went, milliseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuSplit {
    pub upload: f32, pub cull: f32, pub shadow_lists: f32, pub hooks: f32, pub encode: f32,
    /// `CommandEncoder::finish`, `Queue::submit` and `Queue::present`, each on its own, and the device poll at the head of the frame.
    pub finish: f32, pub submit: f32, pub present: f32, pub poll: f32,
    /// GPU time of the newest frame read back (not smoothed), for telling a slow GPU from a slow call.
    pub gpu_last: f32,
    /// What was out of the ordinary: bit 0 far shadow cascade redrawn, 1 rain map redrawn, 2 sections uploaded, 3 quad arena grown.
    pub what: u8,
}

/// Per-pass timing for the overlay and the bench file.
#[derive(Clone, Copy, Debug, Default)]
pub struct PassStat { pub name: &'static str, pub gpu_ms: f32 }

struct GpuTimer {
    set: Option<wgpu::QuerySet>,
    resolve: wgpu::Buffer,
    read: [wgpu::Buffer; 3],
    /// 0 free, 1 waiting for the map, 2 mapped
    state: [Arc<AtomicU8>; 3],
    names: [[&'static str; MAX_PASSES]; 3],
    counts: [usize; 3],
    cur: Vec<&'static str>,
    period: f32,
    pub total_ms: f32,
    pub last_ms: f32,
    /// `last_ms` is new since somebody last looked.
    pub fresh: bool,
    pub passes: Vec<PassStat>,
}
impl GpuTimer {
    fn new(gpu: &Gpu) -> Self {
        let size = (MAX_PASSES * 2 * 8) as u64;
        let set = gpu.timestamps.then(|| gpu.device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("pass timers"), ty: wgpu::QueryType::Timestamp, count: (MAX_PASSES * 2) as u32 }));
        let rb = |n: &str| gpu.buffer(n, size, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        GpuTimer { set, resolve: gpu.buffer("timer resolve", size, wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC), read: [rb("timer read 0"), rb("timer read 1"), rb("timer read 2")],
            state: [Arc::new(AtomicU8::new(0)), Arc::new(AtomicU8::new(0)), Arc::new(AtomicU8::new(0))], names: [[""; MAX_PASSES]; 3], counts: [0; 3], cur: Vec::with_capacity(MAX_PASSES),
            period: gpu.queue.get_timestamp_period(), total_ms: 0.0, last_ms: 0.0, fresh: false, passes: Vec::with_capacity(MAX_PASSES) }
    }
    /// Start a frame. The previous frame's queries are resolved here, at the head of the new command buffer: resolving at the
    /// tail of their own buffer reads the last passes before their fragment stage has finished (seen on Metal).
    /// Returns the read-back buffer to map after submit.
    fn begin(&mut self, enc: &mut wgpu::CommandEncoder) -> Option<usize> {
        let n = self.cur.len();
        let mut slot = None;
        if let Some(set) = self.set.as_ref() && n > 0 && let Some(k) = (0..3).find(|&k| self.state[k].load(Ordering::Acquire) == 0) {
            enc.resolve_query_set(set, 0..(n * 2) as u32, &self.resolve, 0);
            enc.copy_buffer_to_buffer(&self.resolve, 0, &self.read[k], 0, Some((n * 16) as u64));
            self.counts[k] = n;
            for (i, name) in self.cur.iter().enumerate() { self.names[k][i] = name; }
            slot = Some(k);
        }
        self.cur.clear();
        slot
    }
    /// Timestamp slots for the next pass.
    fn pass(&mut self, name: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let set = self.set.as_ref()?;
        if self.cur.len() >= MAX_PASSES { return None; }
        let i = self.cur.len() as u32;
        self.cur.push(name);
        Some(wgpu::RenderPassTimestampWrites { query_set: set, beginning_of_pass_write_index: Some(i * 2), end_of_pass_write_index: Some(i * 2 + 1) })
    }
    fn map(&mut self, k: usize) {
        self.state[k].store(1, Ordering::Release);
        let st = self.state[k].clone();
        self.read[k].map_async(wgpu::MapMode::Read, 0..(self.counts[k] * 16) as u64, move |r| st.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
    }
    /// Pick up any finished read-back.
    fn collect(&mut self) {
        for k in 0..3 {
            if self.state[k].load(Ordering::Acquire) != 2 { continue; }
            let n = self.counts[k];
            if let Ok(view) = self.read[k].get_mapped_range(0..(n * 16) as u64) {
                let (mut lo, mut hi) = (u64::MAX, 0u64);
                self.passes.clear();
                for i in 0..n {
                    let a = u64::from_le_bytes(view[i * 16..i * 16 + 8].try_into().unwrap_or([0; 8]));
                    let b = u64::from_le_bytes(view[i * 16 + 8..i * 16 + 16].try_into().unwrap_or([0; 8]));
                    if a == 0 || b < a { continue; }
                    lo = lo.min(a); hi = hi.max(b);
                    self.passes.push(PassStat { name: self.names[k][i], gpu_ms: (b - a) as f32 * self.period / 1.0e6 });
                }
                if hi > lo { let ms = (hi - lo) as f32 * self.period / 1.0e6; self.last_ms = ms; self.fresh = true; self.total_ms = if self.total_ms == 0.0 { ms } else { self.total_ms * 0.9 + ms * 0.1 }; }
            }
            self.read[k].unmap();
            self.state[k].store(0, Ordering::Release);
        }
    }
}

struct Thumb { tex: wgpu::Texture, view: wgpu::TextureView, buf: wgpu::Buffer, requested: bool, state: Arc<AtomicU8>, ready: Option<Vec<u8>> }

/// Features that a quality step takes away or gives back fade over a second instead of blinking.
#[derive(Clone, Copy, PartialEq)]
struct Soft { contact: f32, air: f32, mirrors: f32, far_shadow: f32, shadow: f32, far: f32 }
impl Soft {
    fn of(q: &QualityState) -> Soft { let b = |on: bool| if on { 1.0 } else { 0.0 }; Soft { contact: b(q.contact), air: b(q.air), mirrors: b(q.mirrors), far_shadow: b(q.far_shadows), shadow: b(q.shadows), far: q.far } }
    fn step(&mut self, q: &QualityState, dt: f32) {
        let to = Soft::of(q);
        if !(0.0..=0.5).contains(&dt) { *self = to; return; }
        let go = |a: &mut f32, b: f32| *a += (b - *a).clamp(-dt / 1.2, dt / 1.2);
        go(&mut self.contact, to.contact); go(&mut self.air, to.air); go(&mut self.mirrors, to.mirrors); go(&mut self.far_shadow, to.far_shadow); go(&mut self.shadow, to.shadow);
        self.far += (to.far - self.far).clamp(-160.0 * dt, 160.0 * dt);
    }
}

/// What a frame costs at each quality step, as a share of step 0 (measured, docs/build/renderer.md).
const STEP_COST: [f32; 6] = [1.0, 0.85, 0.64, 0.46, 0.34, 0.34];
/// The best step whose frame fits `budget_ms` when step 0 costs `full_ms`.
fn fitting_step(full_ms: f32, budget_ms: f32) -> u8 { (0..6u8).find(|k| full_ms * STEP_COST[*k as usize] <= budget_ms).unwrap_or(5) }
/// Finds the quality a slower chip should start with. In a window, on Auto, the GPU time of the first forty frames that show land
/// decides at once; after that it changes only when windows of frames agree. The application's own steps (heat, battery, missed
/// frames) come on top: the cheaper of the two counts.
#[derive(Default)]
struct AutoStep { step: u8, ms: Vec<f32>, decided: bool, worse: u8, better: u8 }
impl AutoStep {
    const WINDOW: usize = 40;
    /// Feed one frame drawn at `at`; true when the step has changed.
    fn feed(&mut self, gpu_ms: f32, at: u8, budget_ms: f32) -> bool {
        if gpu_ms <= 0.0 || !gpu_ms.is_finite() { return false; }
        self.ms.push(gpu_ms);
        if self.ms.len() < Self::WINDOW { return false; }
        self.ms.sort_unstable_by(f32::total_cmp);
        let full = self.ms[Self::WINDOW / 2] / STEP_COST[at.min(5) as usize];
        self.ms.clear();
        let fit = fitting_step(full, budget_ms);
        let old = self.step;
        if !self.decided { self.decided = true; self.step = fit; }
        else if fit > self.step { self.better = 0; self.worse += 1; if self.worse >= 3 { self.step += 1; self.worse = 0; } }
        else if fitting_step(full * 1.25, budget_ms) < self.step { self.worse = 0; self.better += 1; if self.better >= 12 { self.step -= 1; self.better = 0; } }
        else { self.worse = 0; self.better = 0; }
        old != self.step
    }
}

#[derive(Clone, Copy)]
struct Last { cam: Camera, cam_block: IVec3, view: Mat4, proj: Mat4, view_proj: Mat4, shadow_vp: [Mat4; 2], time: f32, dt: f32, sky: SkyState }

pub struct Renderer {
    gpu: Gpu,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    shared: Shared,
    lay: PostLayouts,
    pipes: Pipes,
    targets: Targets,
    sections: Sections,
    lod: Lod,
    passes: Vec<Box<dyn Pass>>,
    settings: AppSettings,
    q_step: u8,
    quality: QualityState,
    registry: Option<Arc<Registry>>,
    materials: Vec<MaterialGpu>,
    globals: GlobalsData,
    frame_no: u64,
    out_size: (u32, u32),
    // far cascade cache
    c1_center: DVec3,
    c1_light: Vec3,
    c1_valid: bool,
    c1_age: u32,
    light_prev: Vec3,
    // effects
    shake: f32,
    ripple: Option<(Vec3, f32, [f32; 3])>,
    cloud_off: [f64; 2],
    last: Option<Last>,
    timer: GpuTimer,
    thumb: Thumb,
    stats: FrameStats,
    split: CpuSplit,
    needs_configure: bool,
    rain_center: DVec3,
    rain_valid: bool,
    rain_age: u32,
    bolt: [f32; 3],
    bolt_prev: f32,
    /// When the current flash began (`FrameInput::time`).
    flash_t0: f32,
    hook_error: Option<String>,
    lights: crate::lights::LightSink,
    /// Where the air has got to on its way to what the biome and laws ask for; `None` = take the next frame's as it is.
    mood: Option<sky::Mood>,
    /// Colour and side of lamplight.
    glow: crate::glow::GlowMap,
    land: crate::land::Land,
    grass: crate::grass::Grass,
    /// Where each switched feature is between off and on.
    soft: Soft,
    auto: AutoStep,
    /// Look of the biome named in the snapshot, looked up when the name changes.
    look: (String, crate::looks::Look),
    /// Height the low mist stands on, eased as the player crosses the land.
    mist_floor: Option<f32>,
}

fn quality_of(s: &AppSettings, step: u8) -> QualityState {
    let bias = match s.quality { Quality::Low => 3, Quality::Medium => 1, _ => 0 };
    let step = (step + bias).min(5);
    let (scale, shadows, far_sh, far, particles) = match step { 0 => (1.0, true, true, 512.0, 1.0), 1 => (0.85, true, true, 512.0, 0.75), 2 => (0.75, true, false, 384.0, 0.5), 3 => (0.67, false, false, 256.0, 0.25), _ => (0.5, false, false, 192.0, 0.0) };
    QualityState {
        step, render_scale: (scale * s.render_scale_pct.clamp(25, 100) as f32 / 100.0).clamp(0.25, 1.0), shadows: shadows && s.shadows, far_shadows: far_sh && s.shadows, bloom: step < 4 && s.bloom, contact: step <= 1, mirrors: step <= 1, air: step <= 2, clear_water: step <= 3, clouds: s.clouds,
        particles: particles * s.particles_pct.min(100) as f32 / 100.0, detail_distance: match step { 0 | 1 => 64.0, 2 => 48.0, 3 => 32.0, _ => 24.0 }, far,
    }
}

fn split(p: Vec3) -> (IVec3, Vec3) { let b = p.floor(); (b.as_ivec3(), p - b) }

/// Orthographic light view around `center` (render space). Depth runs 0..1 away from the light.
fn cascade_matrix(center: Vec3, light: Vec3, radius: f32) -> Mat4 {
    let up = if light.y.abs() > 0.97 { Vec3::Z } else { Vec3::Y };
    orthographic(radius, radius, 0.0, LIGHT_DIST * 2.0) * look_to(center + light * LIGHT_DIST, -light, up)
}
/// Snap a world position to multiples of `step` along the two axes of the light plane, so shadow texels stay put.
fn snap_to_light(p: DVec3, light: Vec3, step: f64) -> DVec3 {
    let up = if light.y.abs() > 0.97 { Vec3::Z } else { Vec3::Y };
    let l = light.as_dvec3();
    let right = up.as_dvec3().cross(l).normalize();
    let upv = l.cross(right);
    // along the light too, or a cached cascade would count as moved whenever the camera moves
    let (x, y, z) = (p.dot(right), p.dot(upv), p.dot(l));
    p + right * ((x / step).round() * step - x) + upv * ((y / step).round() * step - y) + l * ((z / step).round() * step - z)
}

/// Run `f`, turning a wgpu validation error or a panic inside it into an error message instead of taking the process down.
fn guarded<T>(gpu: &Gpu, f: impl FnOnce() -> T) -> Result<T, String> {
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let err = pollster::block_on(scope.pop());
    match (out, err) {
        (Ok(v), None) => Ok(v),
        (Ok(_), Some(e)) => Err(e.to_string()),
        (Err(p), e) => {
            let what = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into());
            Err(match e { Some(e) => format!("{what}; {e}"), None => what })
        }
    }
}
fn report_hook_failure(when: &str, e: &str) {
    log::error!("ws-render: {when} the entity/particle/UI passes failed; running without them: {e}");
    eprintln!("ws-render: {when} the entity/particle/UI passes failed; running without them: {e}");
}

impl Renderer {
    /// Cast a moving light at world position `pos`: linear `color` (about 1.0 = a torch), reaching `radius` metres, fading
    /// out over `ttl` seconds (`ttl <= 0`: this frame only). The 32 strongest near the camera light terrain, water and foliage.
    pub fn add_light(&mut self, pos: Vec3, color: [f32; 3], radius: f32, ttl: f32) { self.lights.add(pos, color, radius, ttl); }
    /// Why the entity, particle and UI passes are missing, when they failed to build. The world still renders.
    pub fn hook_error(&self) -> Option<&str> { self.hook_error.as_deref() }
    /// `window` None = offscreen (bots, bench, thumbnails).
    pub fn new(window: Option<Arc<winit::window::Window>>, w: u32, h: u32, s: &AppSettings) -> crate::anyhow_lite::Result<Renderer> { Self::build(window, w, h, s, true) }
    /// Offscreen renderer with terrain, sky, water and post only: no entities, particles or UI passes.
    /// For tests and measurements of the world renderer on its own.
    pub fn new_without_hooks(w: u32, h: u32, s: &AppSettings) -> crate::anyhow_lite::Result<Renderer> { Self::build(None, w, h, s, false) }
    fn build(window: Option<Arc<winit::window::Window>>, w: u32, h: u32, s: &AppSettings, hooks: bool) -> crate::anyhow_lite::Result<Renderer> {
        let offscreen = window.is_none();
        let init = gpu::init(window, w, h)?;
        let gpu = init.gpu;
        if let (Some(surface), Some(config)) = (&init.surface, &init.config) { surface.configure(&gpu.device, config); }
        let (shared, mut glow, land) = targets::make_shared(&gpu);
        let lay = PostLayouts::new(&gpu);
        let sections = Sections::new(&gpu);
        let lod = Lod::new(&gpu);
        let mut grass = crate::grass::Grass::new(&gpu);
        let pipes = Pipes::new(&gpu, &shared, &lay, &sections.layout, &lod.layout, &grass.layout);
        let quality = quality_of(s, 0);
        let out_size = (w.max(1), h.max(1));
        let targets = Targets::new(&gpu, &lay, &shared, out_size, quality.render_scale, offscreen);
        let tv = TargetViews { depth: &targets.depth_view, ui_blur: &targets.ui_blur, render_size: targets.render, out_size };
        // A pass that fails to build (a shader that does not compile, a bad layout) must not take the world renderer with it.
        let (passes, hook_error) = if !hooks { (Vec::new(), None) } else {
            match guarded(&gpu, || { let mut p = crate::hook_list::install(&gpu, &shared); for x in &mut p { x.resize(&gpu, &shared, &tv); } p }) {
                Ok(p) => (p, None),
                Err(e) => { report_hook_failure("building", &e); (Vec::new(), Some(e)) }
            }
        };
        let timer = GpuTimer::new(&gpu);
        let ttex = gpu.texture("thumb", THUMB.0, THUMB.1, 1, 1, LDR_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let thumb = Thumb { view: ttex.create_view(&Default::default()), tex: ttex, buf: gpu.buffer("thumb read", (THUMB_ROW * THUMB.1) as u64, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ), requested: false, state: Arc::new(AtomicU8::new(0)), ready: None };
        let mut materials = Vec::with_capacity(material::MAX_MATERIALS);
        material::build(&Registry::default(), &mut materials);
        gpu.queue.write_buffer(&shared.material_buffer, 0, bytemuck::cast_slice(&materials));
        glow.materials(&materials); grass.materials(&materials);
        log::info!("renderer: {} ({:?}), hdr {:?}, out {:?}, timestamps {}", gpu.info.name, gpu.info.backend, gpu.hdr_format, gpu.out_format, gpu.timestamps);
        Self::personal(s);
        Ok(Renderer { gpu, surface: init.surface, config: init.config, shared, lay, pipes, targets, sections, lod, passes, settings: s.clone(), q_step: 0, quality, registry: None, materials,
            globals: bytemuck::Zeroable::zeroed(), frame_no: 0, out_size, c1_center: DVec3::ZERO, c1_light: Vec3::Y, c1_valid: false, c1_age: 0, light_prev: Vec3::Y, shake: 0.0, ripple: None, cloud_off: [0.0; 2],
            last: None, timer, thumb, stats: FrameStats::default(), split: CpuSplit::default(), needs_configure: false,
            rain_center: DVec3::ZERO, rain_valid: false, rain_age: 0, bolt: [0.0, -1.0, 0.0], bolt_prev: 0.0, flash_t0: -1.0e9, hook_error, lights: crate::lights::LightSink::new(), mood: None, glow, land, grass, soft: Soft::of(&quality), auto: AutoStep::default(), look: (String::new(), crate::looks::HOME), mist_floor: None })
    }

    fn rebuild_targets(&mut self) {
        self.targets = Targets::new(&self.gpu, &self.lay, &self.shared, self.out_size, self.quality.render_scale, self.surface.is_none());
        let tv = TargetViews { depth: &self.targets.depth_view, ui_blur: &self.targets.ui_blur, render_size: self.targets.render, out_size: self.out_size };
        let (gpu, shared, passes) = (&self.gpu, &self.shared, &mut self.passes);
        if let Err(e) = guarded(gpu, || for p in passes.iter_mut() { p.resize(gpu, shared, &tv); }) {
            report_hook_failure("resizing", &e);
            self.passes.clear();
            self.hook_error = Some(e);
        }
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        let size = (w.max(1), h.max(1));
        if size == self.out_size { return; }
        self.out_size = size;
        if let (Some(surface), Some(config)) = (&self.surface, &mut self.config) { config.width = size.0; config.height = size.1; surface.configure(&self.gpu.device, config); }
        self.rebuild_targets();
    }
    fn apply_quality(&mut self) {
        let q = quality_of(&self.settings, self.q_step.max(self.auto.step));
        let rescale = (q.render_scale - self.quality.render_scale).abs() > 1e-3;
        if q.shadows != self.quality.shadows || q.far_shadows != self.quality.far_shadows { self.c1_valid = false; }
        self.quality = q;
        if rescale { self.rebuild_targets(); }
    }
    pub fn settings(&mut self, s: &AppSettings) {
        let vsync_changed = (s.fps_cap == 0) != (self.settings.fps_cap == 0);
        self.settings = s.clone();
        Self::personal(s);
        if vsync_changed && let (Some(surface), Some(config)) = (&self.surface, &mut self.config) {
            config.present_mode = if s.fps_cap == 0 { wgpu::PresentMode::AutoNoVsync } else { wgpu::PresentMode::Fifo };
            surface.configure(&self.gpu.device, config);
        }
        self.apply_quality();
    }
    /// Accessibility switches and the player's own look, which the effect and entity code read as globals.
    fn personal(s: &AppSettings) { crate::vfx::set_access(s.reduce_motion, s.reduce_flashes); crate::entities::set_player_look(&s.profile.look); }
    /// 0 = best .. 5 = cheapest. Called by the governor when hot or slow.
    pub fn quality_step(&mut self, q: u8) { let q = q.min(5); if q != self.q_step { self.q_step = q; self.apply_quality(); } }
    pub fn quality(&self) -> QualityState { self.quality }
    /// Switch single features for measuring what each costs. The next `settings` or change of step puts the usual state back.
    pub fn override_quality(&mut self, q: QualityState) { let r = (q.render_scale - self.quality.render_scale).abs() > 1e-3; self.quality = q; self.c1_valid = false; if r { self.rebuild_targets(); } }
    pub fn registry(&mut self, r: Arc<Registry>) {
        material::build(&r, &mut self.materials);
        self.gpu.queue.write_buffer(&self.shared.material_buffer, 0, bytemuck::cast_slice(&self.materials));
        self.glow.materials(&self.materials); self.grass.materials(&self.materials);
        self.look.0.clear();
        self.land.registry(&r);
        let sea = self.lod.sea_level();
        self.lod.set_world(&r, sea);
        for p in &mut self.passes { p.registry(&self.gpu, &r); }
        self.registry = Some(r);
    }
    pub fn people(&mut self, p: Arc<Vec<Appearance>>) { for x in &mut self.passes { x.people(&self.gpu, &p); } }
    /// Queue a section mesh. Send empty outputs too: their connectivity drives cave culling.
    pub fn mesh(&mut self, m: MeshOutput) { self.glow.section(&m); self.grass.section(&m); self.sections.submit(m); }
    pub fn remove_section(&mut self, p: SectionPos) { self.glow.remove(p); self.grass.remove(p); self.sections.remove(p); }
    pub fn lod(&mut self, t: LodTile) {
        let c = self.last.map(|l| ColumnPos::new(l.cam_block.x >> 5, l.cam_block.z >> 5)).unwrap_or(t.pos);
        self.lod.insert(t, c);
    }
    pub fn clear_world(&mut self) {
        self.sections.clear(); self.lod.clear(); self.c1_valid = false; self.ripple = None; self.shake = 0.0; self.lights.clear(); self.mood = None; self.glow.clear(); self.grass.clear(); self.land.clear(&self.gpu); self.mist_floor = None;
        for p in &mut self.passes { p.clear_world(); }
    }
    /// Which biomes a column lies in, by quarters: (-x -z), (+x -z), (-x +z), (+x +z) as ids of `Registry::biomes`. Greens then
    /// change across a border instead of all at once with the player. Send it for full columns and for distant tiles alike.
    pub fn biomes(&mut self, pos: ColumnPos, ids: [u8; 4]) { self.land.column(&self.gpu, pos, ids); }
    /// Sky, fog and tints ease towards a new biome or law over a few seconds. Call this for a cut (a teleport, a loaded
    /// game, a photo of a state that was just set): the next frame is there at once. `clear_world` does it too.
    pub fn snap_atmosphere(&mut self) { self.mood = None; self.mist_floor = None; }
    /// Fx, Forming, Ripple, Shake, Bubble.
    pub fn event(&mut self, e: &RenderEvent) {
        let now = self.last.map(|l| l.time).unwrap_or(0.0);
        match e {
            RenderEvent::Ripple { at, color } => { let c = material::srgb_to_linear(*color); self.ripple = Some((*at, now, c)); }
            RenderEvent::Shake { at, power } => {
                let d = self.last.map(|l| l.cam.pos.distance(*at)).unwrap_or(0.0);
                self.shake = (self.shake + power / (1.0 + d * 0.08)).min(1.5);
            }
            RenderEvent::Registry(r) => { self.registry(r.clone()); return; }
            RenderEvent::People(p) => { self.people(p.clone()); return; }
            _ => {}
        }
        for p in &mut self.passes { p.event(&self.gpu, e, now); }
    }
    pub fn image(&mut self, id: u64, w: u32, h: u32, rgba: &[u8]) { for p in &mut self.passes { p.image(&self.gpu, id, w, h, rgba); } }
    /// Sections worth meshing first are the ones in view.
    pub fn visible(&self, p: SectionPos) -> bool { self.sections.is_visible(p) }
    /// Meshes queued but not yet on the GPU, and LOD tiles waiting to be meshed.
    pub fn pending_sections(&self) -> usize { self.sections.pending() }
    pub fn pending_uploads(&self) -> usize { self.sections.pending() + self.lod.pending() }
    /// Upload everything that is queued now (captures, benchmarks, loading screens). Not for the game loop.
    pub fn flush_uploads(&mut self) {
        let (cam, now) = self.last.map(|l| (l.cam.pos, l.time)).unwrap_or((Vec3::ZERO, 0.0));
        self.sections.flush(&self.gpu, cam, now - 10.0, usize::MAX, u64::MAX);
        self.glow.update(&self.gpu, BlockPos::from_vec(cam).column(), true);
    }
    /// GPU time of each pass of a recent frame (empty without timestamp queries).
    pub fn pass_stats(&self) -> &[PassStat] { &self.timer.passes }
    pub fn cpu_split(&self) -> CpuSplit { self.split }
    /// Draw calls of the last frame: (opaque + fading, cut-out, water + glass, distant tiles, shadow near, shadow far list).
    pub fn draw_split(&self) -> [usize; 6] { let l = &self.sections.lists; [l.opaque.len() + l.fading.len(), l.cutout.len(), l.water.len() + l.translucent.len(), self.lod.solid.len() + self.lod.fading.len(), self.sections.shadow[0].len(), self.sections.shadow[1].len()] }
    pub fn gpu(&self) -> &Gpu { &self.gpu }
    /// (loaded sections, loaded LOD tiles, quads in the arena, arena capacity in quads).
    pub fn world_stats(&self) -> (usize, usize, u32, u32) { let (u, c) = self.sections.arena_used(); (self.sections.loaded(), self.lod.loaded(), u, c) }

    fn fill_globals(&mut self, f: &FrameInput, cam: &Camera, cam_block: IVec3, cam_frac: Vec3, view_proj: Mat4, shadow_vp: [Mat4; 2], env: &sky::Env, sea: i32) {
        let sky = &f.snap.sky;
        let q = QualityState { far: self.soft.far, ..self.quality };
        let soft = self.soft;
        let (fwd, right, up) = cam.basis();
        let aspect = self.targets.render.0 as f32 / self.targets.render.1 as f32;
        let g = &mut self.globals;
        g.view_proj = view_proj.to_cols_array_2d();
        g.main_view_proj = g.view_proj;
        g.inv_view_proj = view_proj.inverse().to_cols_array_2d();
        g.shadow_vp = [shadow_vp[0].to_cols_array_2d(), shadow_vp[1].to_cols_array_2d()];
        g.cam_block = [cam_block.x, cam_block.y, cam_block.z, (self.frame_no & 0x7FFF_FFFF) as i32];
        g.cam_frac = [cam_frac.x, cam_frac.y, cam_frac.z, f.time];
        g.cam_wrap = [(cam_block.x & 255) as f32 + cam_frac.x, cam.pos.y, (cam_block.z & 255) as f32 + cam_frac.z, sky.time];
        let tan = (cam.fov_deg.clamp(10.0, 150.0).to_radians() * 0.5).tan();
        g.cam_right = right.extend(tan).into();
        g.cam_up = up.extend(aspect).into();
        g.cam_fwd = fwd.extend(NEAR).into();
        env.write(sky, g);
        g.fog_params = [0.011, (cam.pos.y - (sea as f32 + 28.0)).max(-40.0), q.far * 0.74, q.far - 6.0];
        // cloud field position of the camera: world xz plus scroll, wrapped where the cloud noise repeats
        let cloud_at = |i: usize, block: i32, frac: f32| ((block.rem_euclid(1536)) as f64 + frac as f64 + self.cloud_off[i]).rem_euclid(1536.0) as f32;
        g.wind = [sky.wind[0], sky.wind[1], cloud_at(0, cam_block.x, cam_frac.x), cloud_at(1, cam_block.z, cam_frac.z)];
        g.screen = [self.targets.render.0 as f32, self.targets.render.1 as f32, 1.0 / self.targets.render.0 as f32, 1.0 / self.targets.render.1 as f32];
        let far_range = C0_RANGE + (C1_RANGE - C0_RANGE) * soft.far_shadow;
        g.shadow = [C0_RANGE, far_range, 1.0 / SHADOW_RES as f32, soft.shadow];
        g.post = [env.exposure, if q.bloom { 0.55 } else { 0.0 }, if sky.underwater { 1.0 } else { 0.0 }, sky.in_cave.clamp(0.0, 1.0)];
        g.quality = [q.step as f32, if q.step < 4 { 1.0 } else { 0.0 }, q.detail_distance, q.particles];
        g.ripple = [0.0; 4]; g.ripple_color = [0.0; 4];
        if let Some((at, t0, c)) = self.ripple {
            let age = f.time - t0;
            if !(0.0..7.0).contains(&age) { self.ripple = None; } else {
                let r = at - cam.pos;
                g.ripple = [r.x, r.y, r.z, 4.0 + age * 70.0];
                g.ripple_color = [c[0], c[1], c[2], 1.6 * (1.0 - age / 7.0).powi(2)];
            }
        }
        g.target_block = [0.0, 0.0, 0.0, -1.0];
        if let Some((b, _)) = f.snap.player.target {
            let r = (b.ivec() - cam_block).as_vec3() - cam_frac;
            g.target_block = [r.x, r.y, r.z, f.snap.player.dig.clamp(0.0, 1.0)];
        }
        let gamma = 2f32.powf((50.0 - self.settings.brightness_pct.min(100) as f32) / 100.0 * 0.64);
        g.extra = [gamma, sea as f32 - cam.pos.y, if self.gpu.out_srgb { 1.0 } else { 0.0 }, CLOUD_Y - cam.pos.y];
        let (kind, count) = match sky.weather { WeatherKind::Rain | WeatherKind::Storm => (0.0, 9000.0), WeatherKind::Snow => (1.0, 5000.0), WeatherKind::Ash => (2.0, 2500.0), _ => (0.0, 0.0) };
        let n = (count * sky.weather_strength.clamp(0.0, 1.0) * q.particles).floor();
        g.misc = [kind, if sky.underwater || sky.in_cave > 0.97 { 0.0 } else { n }, if q.step < 5 { 1.0 } else { 0.0 }, if q.render_scale < 0.99 { 0.22 } else { 0.0 }];
        g.post2 = [match self.settings.color_vision { ColorVision::Off => 0.0, ColorVision::Protan => 1.0, ColorVision::Deutan => 2.0, ColorVision::Tritan => 3.0 }, soft.contact, soft.air, env.look.open];
    }

    pub fn frame(&mut self, f: &FrameInput) -> FrameStats {
        let t0 = Instant::now();
        self.frame_no += 1;
        let now = f.time;
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        self.timer.collect();
        self.poll_thumb_map();
        let poll_ms = t0.elapsed().as_secs_f32() * 1000.0;
        if self.needs_configure { if let (Some(surface), Some(config)) = (&self.surface, &self.config) { surface.configure(&self.gpu.device, config); } self.needs_configure = false; }

        let sea = f.snap.hud.settings.sea_level as i32;
        if sea != self.lod.sea_level() && let Some(r) = self.registry.clone() { self.lod.set_world(&r, sea); }

        // camera, with shake
        // blows kick it (impact.rs; zero under reduce_motion), slams and storms rattle it
        let mut cam = crate::impact::kicked(f.cam);
        if self.shake > 0.001 && !self.settings.reduce_motion {
            let k = self.shake * self.shake;
            cam.yaw += (now * 37.0).sin() * 0.012 * k;
            cam.pitch += (now * 43.0 + 1.3).sin() * 0.010 * k;
            cam.pos.y += (now * 51.0 + 0.7).sin() * 0.03 * k;
        }
        self.shake = (self.shake - f.dt * 1.8).max(0.0);
        let (cam_block, cam_frac) = split(cam.pos);
        let (fwd, _, up) = cam.basis();
        let view = look_to(Vec3::ZERO, fwd, up);
        let aspect = self.targets.render.0 as f32 / self.targets.render.1 as f32;
        let proj = perspective_reverse(cam.fov_deg.clamp(10.0, 150.0).to_radians(), aspect, NEAR);
        let view_proj = proj * view;
        let frustum = Frustum::from_view_proj(&view_proj);
        // a slower chip finds its own step in the first second of land, then keeps to it
        if self.surface.is_some() && self.gpu.timestamps && self.settings.quality == Quality::Auto && self.stats.sections > 12 {
            let fps = if self.settings.fps_cap == 0 { 60.0 } else { (self.settings.fps_cap as f32).clamp(30.0, 60.0) };
            // not while features still fade: such a frame belongs to neither step
            if self.timer.fresh && self.soft == Soft::of(&self.quality) && self.auto.feed(self.timer.last_ms, self.quality.step, 1000.0 / fps * 0.62) {
                log::info!("quality: step {} fits this machine (gpu {:.1} ms at step {})", self.auto.step, self.timer.last_ms, self.quality.step);
                self.apply_quality();
            }
        }
        self.timer.fresh = false;
        self.soft.step(&self.quality, f.dt);
        // what is drawn this frame: also what is still fading out
        let q = QualityState { contact: self.soft.contact > 0.01, air: self.soft.air > 0.01, mirrors: self.soft.mirrors > 0.01, far_shadows: self.soft.far_shadow > 0.01, shadows: self.soft.shadow > 0.01, far: self.soft.far, ..self.quality };

        // streaming: bounded uploads, nearest first
        let ms = |a: Instant| a.elapsed().as_secs_f32() * 1000.0;
        let mut split = CpuSplit { poll: poll_ms, ..CpuSplit::default() };
        let ta = Instant::now();
        let arena_before = self.sections.arena_used().1;
        let uploaded = self.sections.flush(&self.gpu, cam.pos, now, 12, 3 << 20);
        self.glow.update(&self.gpu, ColumnPos::new(cam_block.x >> 5, cam_block.z >> 5), false);
        split.upload = ms(ta);
        split.what = if uploaded > 0 { 4 } else { 0 } | if self.sections.arena_used().1 != arena_before { 8 } else { 0 };
        let ta = Instant::now();
        let radius = (self.settings.view_chunks.max(2) as i32 * 16 + 31) / 32 + 1;
        self.sections.cull(&self.gpu, cam_block, cam_frac, &frustum, radius, now, true);
        // a burst while the land around a new camera is still empty, then a trickle
        let tiles = if self.lod.pending() > 200 { 14 } else { 6 };
        self.lod.update(&self.gpu, &self.sections, cam_block, cam_frac, &frustum, q.far, now, tiles);
        if !self.sections.outside { self.lod.hide(); }
        split.cull = ms(ta);
        let ta = Instant::now();

        // light and shadows
        // the air eases towards what the biome and the laws ask for; a long gap between frames is a cut anyway
        let biome = f.snap.hud.biome.as_str();
        if self.look.0 != biome || biome.is_empty() {
            let key = self.registry.as_ref().and_then(|r| r.biomes.iter().find(|b| b.name == biome)).map(|b| b.key);
            self.look.1 = key.map(|k| crate::looks::look(k.as_str())).unwrap_or(crate::looks::HOME);
            self.look.0.clear(); self.look.0.push_str(biome);
        }
        let want = sky::Mood::with(&f.snap.sky, self.look.1);
        let mood = match self.mood { Some(mut m) if f.dt > 0.0 && f.dt <= 0.5 => { m.approach(&want, 1.0 - (-f.dt / sky::MOOD_TIME).exp()); m } _ => want };
        self.mood = Some(mood);
        let env = sky::env_mood(&f.snap.sky, &mood);
        let light = env.key_dir;
        let cam_world = cam_block.as_dvec3() + cam_frac.as_dvec3();
        let mut shadow_vp = [Mat4::IDENTITY; 2];
        let mut draw_c = [false; 2];
        if q.shadows {
            let c0 = snap_to_light(cam_world, light, (C0_RADIUS * 2.0 / SHADOW_RES as f32) as f64);
            let c0_rel = (c0 - cam_world).as_vec3();
            shadow_vp[0] = cascade_matrix(c0_rel, light, C0_RADIUS);
            self.sections.shadow_casters(0, cam_block, cam_frac, c0_rel, C0_RADIUS, light);
            draw_c[0] = true;
            if q.far_shadows {
                self.c1_age += 1;
                let want = snap_to_light(cam_world, light, C1_SNAP);
                let moved = (want - self.c1_center).length_squared() > 1e-6;
                let stale = !self.c1_valid || moved || light != self.c1_light || (self.sections.shadow_dirty && self.c1_age >= 4);
                if stale {
                    self.c1_center = want; self.c1_light = light; self.c1_valid = true; self.c1_age = 0;
                    let rel = (want - cam_world).as_vec3();
                    self.sections.shadow_casters(1, cam_block, cam_frac, rel, C1_RADIUS, light);
                    self.sections.shadow_dirty = false;
                    draw_c[1] = true;
                }
                shadow_vp[1] = cascade_matrix((self.c1_center - cam_world).as_vec3(), self.c1_light, C1_RADIUS);
            }
        }
        self.light_prev = light;
        // what is overhead near the camera, so rain and snow stop at roofs and crowns
        let sky = &f.snap.sky;
        let wet_ground = q.mirrors && sky.wetness > 0.05 && !sky.underwater;
        let raining = wet_ground || matches!(sky.weather, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow | WeatherKind::Ash) && sky.weather_strength > 0.0 && q.particles > 0.0 && !sky.underwater;
        let mut rain = [0.0f32; 4];
        let mut rain_vp: Option<Mat4> = None;
        if raining {
            self.rain_age += 1;
            let want = DVec3::new((cam_world.x / 4.0).round() * 4.0, (cam_world.y / 8.0).round() * 8.0, (cam_world.z / 4.0).round() * 4.0);
            if !self.rain_valid || want != self.rain_center || (self.sections.rain_dirty && self.rain_age >= 8) {
                self.rain_center = want; self.rain_valid = true; self.rain_age = 0;
                let rel = (want - cam_world).as_vec3();
                self.sections.shadow_casters(2, cam_block, cam_frac, rel, RAIN_HALF, Vec3::Y);
                self.sections.rain_dirty = false;
                rain_vp = Some(cascade_matrix(rel, Vec3::Y, RAIN_HALF));
            }
            let rel = (self.rain_center - cam_world).as_vec3();
            rain = [rel.x, rel.z, RAIN_HALF, rel.y + LIGHT_DIST];
        } else { self.rain_valid = false; }
        split.shadow_lists = ms(ta);
        split.what |= if draw_c[1] { 1 } else { 0 } | if rain_vp.is_some() { 2 } else { 0 };

        let wind = f.snap.sky.wind;
        for i in 0..2 { self.cloud_off[i] = (self.cloud_off[i] + wind[i] as f64 * f.dt as f64 * 6.0).rem_euclid(1536.0); }
        self.fill_globals(f, &cam, cam_block, cam_frac, view_proj, shadow_vp, &env, sea);
        self.globals.rain = rain;
        // mist lies over the low ground near by; underground it lies at the feet
        let cave = sky.in_cave.clamp(0.0, 1.0);
        let low = self.lod.low_ground(ColumnPos::new(cam_block.x >> 5, cam_block.z >> 5)).unwrap_or(cam.pos.y - 1.6);
        let want = low * (1.0 - cave) + (cam.pos.y - 2.0) * cave;
        let floor = match self.mist_floor { Some(m) if (m - want).abs() < 60.0 => m + (want - m) * (1.0 - (-f.dt / 2.5).exp()), _ => want };
        self.mist_floor = Some(floor);
        let top = env.look.mist_top * (1.0 - 0.7 * cave);
        self.globals.air[1] = floor + top - cam.pos.y;
        self.globals.air[2] = 1.2 + top * 0.5;
        // greens follow the land unless a law or a season has recoloured everything that grows
        let own = self.registry.as_ref().and_then(|r| r.biomes.iter().find(|b| b.name == f.snap.hud.biome)).is_some_and(|b| b.grass_tint == sky.grass_tint);
        self.globals.land = [cam_block.x.rem_euclid(1024) as f32 + cam_frac.x, cam_block.z.rem_euclid(1024) as f32 + cam_frac.z, if self.land.any && own { 1.0 } else { 0.0 }, env.look.grass];
        let see_water = !self.sections.lists.water.is_empty();
        // 0: no picture of the scene to look into. Above that 0.5..1: how strong the mirrors are
        let mirrors = (q.clear_water && see_water) || wet_ground;
        self.globals.mote_color[3] = if mirrors { 0.5 + 0.5 * self.soft.mirrors } else { 0.0 };
        let grass_n = if q.step <= 2 && env.look.grass > 0.0 && !sky.underwater { self.grass.update(&self.gpu, cam.pos) } else { 0 };
        // how many motes: fewer in rain and wind-still caves keep only what lives there
        let live = matches!(env.look.motes, crate::looks::Motes::Spores | crate::looks::Motes::Fireflies | crate::looks::Motes::Embers);
        let motes = if sky.underwater || q.particles <= 0.0 { 0.0 } else { env.look.mote_n * 420.0 * q.particles * (1.0 - env.overcast * 0.8) * if live { 1.0 } else { (1.0 - cave) * (0.25 + 0.75 * env.day) } };
        self.globals.mote[1] = motes.floor();
        // the light the player carries, at chest height a little ahead of the eye
        let pl = &f.snap.player;
        self.globals.held_light = [0.0; 4];
        if pl.glow > 0 && !pl.dead {
            let at = pl.prev.lerp(pl.pos, f.alpha.clamp(0.0, 1.0)) + Vec3::new(0.0, pl.eye * 0.8, 0.0) + Vec3::new(fwd.x, 0.0, fwd.z) * 0.3 - cam.pos;
            self.globals.held_light = [at.x, at.y, at.z, 2.5 + pl.glow.min(15) as f32 * 0.85];
        }
        // Lightning. The sim says when; how it looks is decided here: one brief flash with its own bolt, never more
        // than three a second, and none at all when the player asked for reduced flashes.
        let level = sky.lightning.clamp(0.0, 1.0);
        if level >= 0.25 && self.bolt_prev < 0.25 && !self.settings.reduce_flashes && (now - self.flash_t0).abs() >= FLASH_GAP {
            self.flash_t0 = now;
            let r = ((self.frame_no as f32 * 0.618 + now * 0.37).fract() + 1.0).fract();
            // in view of the player, off to one side
            let a = cam.yaw + (r - 0.5) * 1.3;
            self.bolt = [a.sin(), -a.cos(), r * 37.0];
        }
        self.bolt_prev = level;
        let age = now - self.flash_t0;
        let flash = if self.settings.reduce_flashes || !(0.0..FLASH_TIME).contains(&age) { 0.0 } else { let k = 1.0 - age / FLASH_TIME; k * k };
        self.globals.weather[3] = flash;
        self.globals.bolt = [self.bolt[0], self.bolt[1], self.bolt[2], flash];
        // where the sun is on screen, for the shafts at dawn and dusk
        self.globals.sun_screen = [0.5, 0.5, 0.0, 0.0];
        let sc = view_proj * env.sun_dir.extend(0.0);
        if q.bloom && sc.w > 0.02 {
            let ndc = Vec3::new(sc.x / sc.w, sc.y / sc.w, 0.0);
            let low = { let e = env.sun_dir.y; let up = ((e + 0.06) / 0.09).clamp(0.0, 1.0); let dn = 1.0 - ((e - 0.12) / 0.30).clamp(0.0, 1.0); up * dn };
            let on = 1.0 - ((ndc.x.abs().max(ndc.y.abs()) - 1.0) / 0.8).clamp(0.0, 1.0);
            // thick air already glows on its own: shafts are for clear low sun
            let clear = (1.0 - env.overcast) * (1.0 - ((env.fog_density - 0.0017) / 0.006).clamp(0.0, 1.0));
            self.globals.sun_screen = [0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y, 0.5 * low * on * env.key_vis * clear, 0.0];
        }
        self.gpu.queue.write_buffer(&self.shared.globals_buf[0], 0, bytemuck::bytes_of(&self.globals));
        if let Some(vp) = rain_vp { let mut g = self.globals; g.view_proj = vp.to_cols_array_2d(); self.gpu.queue.write_buffer(&self.shared.globals_buf[3], 0, bytemuck::bytes_of(&g)); }
        for c in 0..2 {
            if draw_c[c] { let mut g = self.globals; g.view_proj = shadow_vp[c].to_cols_array_2d(); self.gpu.queue.write_buffer(&self.shared.globals_buf[c + 1], 0, bytemuck::bytes_of(&g)); }
        }
        self.last = Some(Last { cam, cam_block, view, proj, view_proj, shadow_vp, time: now, dt: f.dt, sky: f.snap.sky });

        // acquire the output
        let mut frame_tex: Option<wgpu::SurfaceTexture> = None;
        let mut frame_view: Option<wgpu::TextureView> = None;
        if let Some(surface) = &self.surface {
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) => { frame_view = Some(t.texture.create_view(&Default::default())); frame_tex = Some(t); }
                wgpu::CurrentSurfaceTexture::Suboptimal(t) => { frame_view = Some(t.texture.create_view(&Default::default())); frame_tex = Some(t); self.needs_configure = true; }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => { self.needs_configure = true; }
                _ => {}
            }
            if frame_view.is_none() { self.stats.cpu_ms = t0.elapsed().as_secs_f32() * 1000.0; return self.stats; }
        }

        // moving lights: whatever was asked for since the last frame (passes add theirs in `prepare`, so those show one
        // frame later), plus everything in the snapshot that glows
        for e in &f.snap.ents {
            if e.glow == 0 { continue; }
            let at = e.prev.lerp(e.pos, f.alpha.clamp(0.0, 1.0)) + Vec3::new(0.0, 0.6 * e.scale.clamp(0.2, 4.0), 0.0);
            let k = e.glow.min(15) as f32 / 15.0;
            let c = if e.tint & 0xFF_FFFF != 0 { let t = material::srgb_to_linear(e.tint); let m = t[0].max(t[1]).max(t[2]).max(0.05); [t[0] / m, t[1] / m, t[2] / m] } else { [1.0, 0.72, 0.42] };
            self.lights.add(at, c.map(|v| v * (0.4 + 1.1 * k)), 2.0 + 9.0 * k, 0.0);
        }
        // mist at the feet of the waterfalls in view
        let mist_n = if q.particles > 0.0 { self.sections.lists.falls.len().min(crate::sections::MAX_MIST) as u32 } else { 0 };
        if mist_n > 0 {
            let mut m = [[0.0f32; 4]; 49];
            m[0][0] = mist_n as f32;
            for (k, fl) in self.sections.lists.falls.iter().take(mist_n as usize).enumerate() { m[1 + k * 2] = [fl[0], fl[1], fl[2], fl[3]]; m[2 + k * 2] = [fl[4], fl[5], 0.0, 0.0]; }
            self.gpu.queue.write_buffer(&self.shared.mist_buf, 0, bytemuck::cast_slice(&m));
        }
        let light_bytes = self.lights.build(cam.pos, f.dt);
        self.gpu.queue.write_buffer(&self.shared.lights_buf, 0, light_bytes);
        let gpu = &self.gpu;
        let ctx = FrameCtx { shared: &self.shared, cam, cam_block, view_proj, view, proj, shadow_vp, frustum, time: now, dt: f.dt, frame: self.frame_no, render_size: self.targets.render, out_size: self.out_size, quality: q,
            sky: &f.snap.sky, globals: &self.globals, lights: &self.lights, visible: &self.sections };
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let timer_slot = self.timer.begin(&mut enc);
        let mut stage_mask = 0u32;
        let mut want_blur = false;
        let ta = Instant::now();
        for p in &mut self.passes { p.prepare(gpu, &mut enc, f, &ctx); }
        split.hooks = ms(ta);
        let ta = Instant::now();
        for p in &self.passes { stage_mask |= p.stages(); want_blur |= p.wants_ui_blur(); }
        let pipes = &self.pipes;
        let t = &self.targets;
        let secs = &self.sections;
        let draw_list = |rp: &mut wgpu::RenderPass<'_>, list: &[Draw]| { for d in list { rp.draw(d.first * 6..(d.first + d.count) * 6, d.slot..d.slot + 1); } };
        let mut draws = 0u32;

        if rain_vp.is_some() {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("rain map"), color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shared.rain_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: self.timer.pass("rain map"), occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&pipes.shadow);
            rp.set_bind_group(0, &self.shared.globals_rain, &[]);
            rp.set_bind_group(2, &secs.bind, &[]);
            draw_list(&mut rp, &secs.shadow[2]); draw_list(&mut rp, &secs.shadow_cut[2]);
            if !secs.shadow_leaf[2].is_empty() { rp.set_pipeline(&pipes.rain_leaf); rp.set_bind_group(1, &self.shared.mat_bind, &[]); draw_list(&mut rp, &secs.shadow_leaf[2]); }
            draws += (secs.shadow[2].len() + secs.shadow_leaf[2].len()) as u32;
        }
        // shadows
        for c in 0..2 {
            if !draw_c[c] { continue; }
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(if c == 0 { "shadow near" } else { "shadow far" }), color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shared.shadow_layers[c], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: self.timer.pass(if c == 0 { "shadow near" } else { "shadow far" }), occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&pipes.shadow);
            rp.set_bind_group(0, &self.shared.globals_shadow[c], &[]);
            rp.set_bind_group(2, &secs.bind, &[]);
            draw_list(&mut rp, &secs.shadow[c]);
            if !secs.shadow_cut[c].is_empty() { rp.set_pipeline(&pipes.shadow_cut); rp.set_bind_group(1, &self.shared.mat_bind, &[]); draw_list(&mut rp, &secs.shadow_cut[c]); }
            if !secs.shadow_leaf[c].is_empty() { rp.set_pipeline(&pipes.shadow_leaf); rp.set_bind_group(1, &self.shared.mat_bind, &[]); draw_list(&mut rp, &secs.shadow_leaf[c]); }
            draws += (secs.shadow[c].len() + secs.shadow_leaf[c].len() + secs.shadow_cut[c].len()) as u32;
            let st = Stage::Shadow(c as u8);
            if stage_mask & st.bit() != 0 { for p in &mut self.passes { if p.stages() & st.bit() != 0 { p.draw(st, &mut rp, &ctx); } } }
        }

        // opaque: terrain, cut-outs, distant terrain, entities, then the sky behind everything
        {
            let hz = self.globals.sky_horizon;
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("opaque"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: hz[0] as f64, g: hz[1] as f64, b: hz[2] as f64, a: 1.0 }), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: self.timer.pass("opaque"), occlusion_query_set: None, multiview_mask: None });
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, &self.shared.scene, &[]);
            rp.set_bind_group(2, &secs.bind, &[]);
            if !secs.lists.opaque.is_empty() { rp.set_pipeline(&pipes.opaque); draw_list(&mut rp, &secs.lists.opaque); }
            if !secs.lists.fading.is_empty() { rp.set_pipeline(&pipes.fade); draw_list(&mut rp, &secs.lists.fading); }
            // Near things first in every list, so the painted front hides what is behind it. A pass of depth alone for everything
            // with holes was tried and cost more than it saved (5.3 against 4.5 ms in the forest).
            if !secs.lists.cutout.is_empty() { rp.set_pipeline(&pipes.cutout); draw_list(&mut rp, &secs.lists.cutout); }
            if !secs.lists.leaves.is_empty() { rp.set_pipeline(&pipes.leaf); draw_list(&mut rp, &secs.lists.leaves); }
            if q.step <= 2 && !secs.lists.shells.is_empty() {
                // near crowns again, twice, lifted off the blocks: slot in the low bits of the instance, layer above
                rp.set_pipeline(&pipes.shell);
                for (list, k) in [(&secs.lists.shells_near, 2u32), (&secs.lists.shells, 1)] { for d in list { let i = d.slot | k << 16; rp.draw(d.first * 6..(d.first + d.count) * 6, i..i + 1); } }
                draws += (secs.lists.shells.len() + secs.lists.shells_near.len()) as u32;
            }
            if grass_n > 0 { rp.set_pipeline(&pipes.grass); rp.set_bind_group(2, &self.grass.bind, &[]); rp.draw(0..(crate::grass::BLADES + 2) * 3, 0..grass_n); draws += 1; }
            if !self.lod.solid.is_empty() || !self.lod.fading.is_empty() {
                rp.set_bind_group(2, &self.lod.bind, &[]);
                if !self.lod.solid.is_empty() { rp.set_pipeline(&pipes.lod); draw_list(&mut rp, &self.lod.solid); }
                if !self.lod.fading.is_empty() { rp.set_pipeline(&pipes.lod_fade); draw_list(&mut rp, &self.lod.fading); }
                if !self.lod.trees_solid.is_empty() { rp.set_pipeline(&pipes.tree); draw_list(&mut rp, &self.lod.trees_solid); }
                if !self.lod.trees_fading.is_empty() { rp.set_pipeline(&pipes.tree_fade); draw_list(&mut rp, &self.lod.trees_fading); }
            }
            draws += (self.lod.solid.len() + self.lod.fading.len() + self.lod.trees_solid.len() + self.lod.trees_fading.len()) as u32;
            if stage_mask & STAGE_OPAQUE != 0 { for p in &mut self.passes { if p.stages() & STAGE_OPAQUE != 0 { p.draw(Stage::Opaque, &mut rp, &ctx); } } }
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, &self.shared.scene, &[]);
            rp.set_pipeline(&pipes.sky);
            rp.draw(0..3, 0..1);
        }

        // between surfaces: contact darkness and lit air, both read the finished depth
        {
            let full = |enc: &mut wgpu::CommandEncoder, timer: &mut GpuTimer, name: &'static str, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup| {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(name),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: None, timestamp_writes: timer.pass(name), occlusion_query_set: None, multiview_mask: None });
                rp.set_pipeline(pipe);
                rp.set_bind_group(0, &self.shared.globals_main, &[]);
                rp.set_bind_group(1, &self.shared.scene, &[]);
                rp.set_bind_group(2, bg, &[]);
                rp.draw(0..3, 0..1);
            };
            if q.contact {
                full(&mut enc, &mut self.timer, "contact", &t.ao_view, &pipes.contact, &t.bg_view_copy);
                full(&mut enc, &mut self.timer, "contact soft", &t.ao_soft_view, &pipes.contact_soft, &t.bg_view_ao);
            }
            if q.air { full(&mut enc, &mut self.timer, "air", &t.air_view, &pipes.air, &t.bg_view_copy); }
            if mirrors { enc.copy_texture_to_texture(t.hdr_tex.as_image_copy(), t.copy_tex.as_image_copy(), wgpu::Extent3d { width: t.render.0, height: t.render.1, depth_or_array_layers: 1 }); }
        }

        // translucent: block highlight, water, glass, clouds, weather, particles
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("translucent"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth_view, depth_ops: None, stencil_ops: None }),
                timestamp_writes: self.timer.pass("translucent"), occlusion_query_set: None, multiview_mask: None });
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, &self.shared.scene, &[]);
            let over = |rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup| { rp.set_pipeline(pipe); rp.set_bind_group(2, bg, &[]); rp.draw(0..3, 0..1); };
            if q.contact { over(&mut rp, &pipes.contact_apply, &t.bg_view_ao_soft); }
            if wet_ground { rp.set_bind_group(3, &self.shared.rain_bind, &[]); over(&mut rp, &pipes.puddles, &t.bg_view_copy); }
            // Clouds only know the opaque scene's depth. Seen from below they are behind everything else that is see-through
            // (water, glass, thin leaves), so they go first; from above the layer they are in front and go last.
            let clouds_on = q.clouds && (self.globals.sky_horizon[3] > 0.01 || self.globals.bolt[3] > 0.02);
            let clouds_first = self.globals.extra[3] >= 0.0;
            let draw_clouds = |rp: &mut wgpu::RenderPass<'_>| { rp.set_pipeline(&pipes.clouds); rp.set_bind_group(2, &t.bg_depth, &[]); rp.draw(0..3, 0..1); };
            if clouds_on && clouds_first { draw_clouds(&mut rp); }
            if self.globals.target_block[3] >= 0.0 { rp.set_pipeline(&pipes.target); rp.draw(0..36, 0..1); }
            if !secs.lists.water.is_empty() {
                rp.set_pipeline(&pipes.water);
                rp.set_bind_group(2, &secs.bind, &[]);
                rp.set_bind_group(3, &t.bg_view_copy, &[]);
                draw_list(&mut rp, &secs.lists.water);
            }
            if !secs.lists.translucent.is_empty() {
                rp.set_pipeline(&pipes.translucent);
                rp.set_bind_group(2, &secs.bind, &[]);
                draw_list(&mut rp, &secs.lists.translucent);
            }
            if clouds_on && !clouds_first { draw_clouds(&mut rp); }
            if mist_n > 0 {
                rp.set_pipeline(&pipes.mist);
                rp.set_bind_group(2, &self.shared.mist_bind, &[]);
                rp.set_bind_group(3, &t.bg_depth, &[]);
                rp.draw(0..mist_n * 40 * 6, 0..1);
            }
            if q.air { over(&mut rp, &pipes.air_apply, &t.bg_view_air); }
            let n = self.globals.mote[1] as u32;
            if n > 0 { rp.set_pipeline(&pipes.mote); rp.draw(0..n * 6, 0..1); }
            let n = self.globals.misc[1] as u32;
            if n > 0 { rp.set_pipeline(&pipes.weather); rp.set_bind_group(2, &self.shared.rain_bind, &[]); rp.draw(0..n * 6, 0..1); }
            if stage_mask & STAGE_TRANSLUCENT != 0 { for p in &mut self.passes { if p.stages() & STAGE_TRANSLUCENT != 0 { p.draw(Stage::Translucent, &mut rp, &ctx); } } }
        }
        draws += secs.lists.draws() + 4;

        // post: one fullscreen triangle per pass
        let post = |enc: &mut wgpu::CommandEncoder, timer: &mut GpuTimer, name: &'static str, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load: bool, timed: bool| {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(name),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: if load { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) }, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: if timed { timer.pass(name) } else { None }, occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, bg, &[]);
            rp.draw(0..3, 0..1);
        };
        if q.bloom {
            for i in 0..BLOOM_LEVELS { post(&mut enc, &mut self.timer, if i == 0 { "bloom" } else { "bloom down" }, &t.bloom_views[i], if i == 0 { &pipes.bloom_first } else { &pipes.bloom_down }, &t.bg_bloom_down[i], false, i == 0); }
            for i in (0..BLOOM_LEVELS - 1).rev() { post(&mut enc, &mut self.timer, "bloom up", &t.bloom_views[i], &pipes.bloom_up, &t.bg_bloom_up[i], true, i == 0); }
        }
        post(&mut enc, &mut self.timer, "tonemap", &t.ldr_view, &pipes.tonemap, &t.bg_tonemap, false, true);
        if want_blur {
            post(&mut enc, &mut self.timer, "ui blur", &t.blur_a, &pipes.copy_ldr, &t.bg_ldr, false, true);
            post(&mut enc, &mut self.timer, "ui blur", &t.blur_b, &pipes.copy_ldr, &t.bg_blur_a, false, false);
            post(&mut enc, &mut self.timer, "ui blur", &t.ui_blur, &pipes.up_ldr, &t.bg_blur_b, false, false);
        }
        if self.thumb.requested && self.thumb.state.load(Ordering::Acquire) == 0 {
            post(&mut enc, &mut self.timer, "thumb", &self.thumb.view, &pipes.copy_ldr, &t.bg_ldr, false, false);
            enc.copy_texture_to_buffer(self.thumb.tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &self.thumb.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(THUMB_ROW), rows_per_image: Some(THUMB.1) } },
                wgpu::Extent3d { width: THUMB.0, height: THUMB.1, depth_or_array_layers: 1 });
        }

        // anti-aliasing straight into the output, then the UI on top
        {
            let Some(out_view) = frame_view.as_ref().or(t.final_view.as_ref()) else { return self.stats };
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("final"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: self.timer.pass("final + ui"), occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&pipes.aa);
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, &t.bg_ldr, &[]);
            rp.draw(0..3, 0..1);
            if stage_mask & STAGE_UI != 0 { for p in &mut self.passes { if p.stages() & STAGE_UI != 0 { p.draw(Stage::Ui, &mut rp, &ctx); } } }
        }
        split.encode = ms(ta);
        let ta = Instant::now();
        let commands = enc.finish();
        split.finish = ms(ta);
        let ta = Instant::now();
        gpu.queue.submit([commands]);
        split.submit = ms(ta);
        if let Some(k) = timer_slot { self.timer.map(k); }
        if self.thumb.requested && self.thumb.state.load(Ordering::Acquire) == 0 {
            self.thumb.requested = false;
            self.thumb.state.store(1, Ordering::Release);
            let st = self.thumb.state.clone();
            self.thumb.buf.map_async(wgpu::MapMode::Read, .., move |r| st.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
        }
        let ta = Instant::now();
        if let Some(tex) = frame_tex { gpu.queue.present(tex); }
        split.present = ms(ta);
        split.gpu_last = self.timer.last_ms;
        self.split = split;

        let mut hook = PassCounts::default();
        let mut bytes = self.targets.bytes + self.sections.gpu_bytes() + self.lod.gpu_bytes() + (2 * SHADOW_RES * SHADOW_RES * 2) as u64 + (material::MAX_MATERIALS * std::mem::size_of::<MaterialGpu>()) as u64 + ((28 * 256 * 256 + 1024 * 1024) * 4 * 4 / 3) as u64 + crate::glow::GlowMap::BYTES + (crate::targets::RAIN_RES * crate::targets::RAIN_RES * 2) as u64;
        for p in &self.passes { let c = p.counts(); hook.draws += c.draws; hook.ents += c.ents; bytes += p.gpu_bytes(); }
        self.stats = FrameStats { cpu_ms: t0.elapsed().as_secs_f32() * 1000.0, gpu_ms: self.timer.total_ms, draws: draws + hook.draws, quads: self.sections.lists.quads + self.lod.quads, sections: self.sections.lists.sections, ents: hook.ents, gpu_mb: bytes as f32 / (1024.0 * 1024.0) };
        self.stats
    }

    fn poll_thumb_map(&mut self) {
        if self.thumb.state.load(Ordering::Acquire) != 2 { return; }
        if let Ok(v) = self.thumb.buf.get_mapped_range(..) {
            let (w, row) = ((THUMB.0 * 4) as usize, THUMB_ROW as usize);
            let mut px = Vec::with_capacity(w * THUMB.1 as usize);
            for y in 0..THUMB.1 as usize { px.extend_from_slice(&v[y * row..y * row + w]); }
            self.thumb.ready = Some(px);
        }
        self.thumb.buf.unmap();
        self.thumb.state.store(0, Ordering::Release);
    }
    /// Starts an async thumbnail (480 x 270 RGBA8 of the scene without UI); poll until Some.
    pub fn request_thumb(&mut self) { self.thumb.requested = true; self.thumb.ready = None; }
    pub fn poll_thumb(&mut self) -> Option<Vec<u8>> {
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        self.poll_thumb_map();
        self.thumb.ready.take()
    }
    pub const THUMB_SIZE: (u32, u32) = THUMB;

    /// RGBA8 of the last frame, scaled. Blocks; not for the game loop.
    pub fn capture(&mut self, w: u32, h: u32) -> Vec<u8> {
        let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
        let gpu = &self.gpu;
        let Some(last) = self.last else { return vec![0; (w * h * 4) as usize] };
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture") });
        // In a window the presented image is gone: replay anti-aliasing and the UI into a copy.
        let replay = if self.targets.bg_final.is_none() {
            let tex = gpu.texture("capture source", self.out_size.0, self.out_size.1, 1, 1, gpu.out_format, rt);
            let view = tex.create_view(&Default::default());
            {
                let ctx = FrameCtx { shared: &self.shared, cam: last.cam, cam_block: last.cam_block, view_proj: last.view_proj, view: last.view, proj: last.proj, shadow_vp: last.shadow_vp, frustum: Frustum::from_view_proj(&last.view_proj),
                    time: last.time, dt: last.dt, frame: self.frame_no, render_size: self.targets.render, out_size: self.out_size, quality: self.quality, sky: &last.sky, globals: &self.globals, lights: &self.lights, visible: &self.sections };
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("capture replay"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                rp.set_pipeline(&self.pipes.aa);
                rp.set_bind_group(0, &self.shared.globals_main, &[]);
                rp.set_bind_group(1, &self.targets.bg_ldr, &[]);
                rp.draw(0..3, 0..1);
                for p in &mut self.passes { if p.stages() & STAGE_UI != 0 { p.draw(Stage::Ui, &mut rp, &ctx); } }
            }
            Some(self.lay.group(gpu, &view, &view, &self.shared.linear_clamp))
        } else { None };
        let Some(src) = replay.as_ref().or(self.targets.bg_final.as_ref()) else { return vec![0; (w * h * 4) as usize] };
        let out = gpu.texture("capture", w, h, 1, 1, LDR_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let out_view = out.create_view(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("capture scale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &out_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&self.pipes.copy_ldr);
            rp.set_bind_group(0, &self.shared.globals_main, &[]);
            rp.set_bind_group(1, src, &[]);
            rp.draw(0..3, 0..1);
        }
        let row = (w * 4).div_ceil(256) * 256;
        let buf = gpu.buffer("capture read", (row * h) as u64, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        enc.copy_texture_to_buffer(out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        gpu.queue.submit([enc.finish()]);
        buf.map_async(wgpu::MapMode::Read, .., |_| {});
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let mut px = vec![0u8; (w * h * 4) as usize];
        if let Ok(v) = buf.get_mapped_range(..) {
            for y in 0..h as usize { let s = y * row as usize; px[y * w as usize * 4..(y + 1) * w as usize * 4].copy_from_slice(&v[s..s + w as usize * 4]); }
        }
        buf.unmap();
        px
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A chip four times slower gets a step that fits within the first forty frames, a fast one stays at the best, and one slow
    /// window (a load, another program) changes nothing.
    #[test]
    fn a_slow_chip_finds_its_step_at_once_and_a_hiccup_does_not_move_it() {
        assert_eq!((fitting_step(4.0, 10.3), fitting_step(12.0, 10.3), fitting_step(16.0, 10.3), fitting_step(200.0, 10.3)), (0, 1, 2, 5));
        let mut a = AutoStep::default();
        let mut first = None;
        for k in 0..400 { let ms = 16.0 * STEP_COST[a.step as usize]; if a.feed(ms, a.step, 10.3) { first.get_or_insert(k); } }
        assert_eq!((a.step, first), (2, Some(39)));
        for _ in 0..40 { a.feed(60.0, a.step, 10.3); }
        assert_eq!(a.step, 2);
        for _ in 0..2000 { a.feed(4.0 * STEP_COST[a.step as usize], a.step, 10.3); }
        assert_eq!(a.step, 0, "and it recovers when the load is gone");
        let mut b = AutoStep::default();
        for _ in 0..400 { b.feed(4.5, b.step, 10.3); }
        assert_eq!(b.step, 0);
    }
    /// Shadows do not shimmer: wherever the camera goes, a cascade moves by whole steps along the light's own axes, and a step
    /// along the light does not make a cached cascade look moved.
    #[test]
    fn cascades_move_in_whole_steps() {
        for time in [0.05f32, 0.13, 0.25, 0.41] {
            let light = sky::env(&SkyState { time, ..SkyState::default() }).key_dir;
            let l = light.as_dvec3();
            let right = Vec3::Y.as_dvec3().cross(l).normalize(); let up = l.cross(right);
            for step in [(C0_RADIUS * 2.0 / SHADOW_RES as f32) as f64, C1_SNAP] {
                let a = snap_to_light(DVec3::new(1000.3, 80.1, -5000.7), light, step);
                let (mut moves, mut last) = (0, a);
                for k in 1..200 {
                    let p = DVec3::new(1000.3 + k as f64 * 0.137, 80.1 + k as f64 * 0.011, -5000.7 - k as f64 * 0.093);
                    let c = snap_to_light(p, light, step);
                    let d = c - a;
                    for axis in [right, up, l] { let n = d.dot(axis) / step; assert!((n - n.round()).abs() < 1.0e-3, "{n} steps at {time}"); }
                    if (c - last).length() > 1.0e-6 { moves += 1; last = c; }
                }
                if step == C1_SNAP { assert!(moves <= 8, "33 m of walking redraws the far cascade {moves} times"); }
            }
        }
    }
}
