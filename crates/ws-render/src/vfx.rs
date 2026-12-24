//! Drawn effects: a fixed pool of brush strokes, arcs, sigils, bursts, sky marks and marks projected on the ground.
//! Render-only, driven by `RenderEvent`s and by what the snapshot shows; nothing here allocates after start.
//! Events -> effects live in `vfx_events.rs` and `spellfx.rs`, tumbling parts in `vfx_parts.rs`, titles in `vfx_title.rs`,
//! the full-screen impact frame and camera feel in `impact.rs`. Notes: docs/build/vfx.md.
use crate::entities::{buffer, hash};
use crate::gpu::{bind_buf, bind_tex, tex_entry, uniform_entry, Gpu};
use crate::hooks::{FrameCtx, Shared};
use crate::DEPTH_FORMAT;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const MAX_FX: usize = 768;
pub const MAX_STROKES: usize = 4096;
pub const MAX_DECALS: usize = 256;

// stroke kinds (vfx.wgsl `fs`)
pub const RIBBON: u8 = 0; pub const ARC: u8 = 1; pub const SIGIL: u8 = 2; pub const SKY: u8 = 3; pub const BURST: u8 = 4;
/// CPU only: a path sampled into ribbons.
pub const CURVE: u8 = 16;
// ground marks (vfx.wgsl `fs_decal`)
pub const D_DISC: u8 = 0; pub const D_CONE: u8 = 1; pub const D_LANE: u8 = 2; pub const D_SPLAT: u8 = 3; pub const D_CRACK: u8 = 4; pub const D_WAVE: u8 = 5; pub const D_SIGIL: u8 = 6;
// flags
/// Adds light instead of covering.
pub const ADD: u8 = 1;
/// `a`, `b`, `c` are in camera space (x right, y up, z forward): first-person strokes.
pub const CAM: u8 = 2;
/// Faces the camera; only the lengths of `b` and `c` are used.
pub const BILL: u8 = 4;
// paths for CURVE
pub const P_LINE: u8 = 0; pub const P_BEZ: u8 = 1; pub const P_HELIX: u8 = 2; pub const P_ZIG: u8 = 3; pub const P_WAVE: u8 = 4; pub const P_ORBIT: u8 = 5;

/// Near-black ink and the paper it is drawn on (docs/ART_UI.md).
pub const INK: u32 = 0x1C1A26; pub const PAPER: u32 = 0xEFE6D2;

static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);
static REDUCE_FLASHES: AtomicBool = AtomicBool::new(false);
/// `AppSettings::reduce_motion` / `reduce_flashes`. Call whenever settings change (`Renderer::settings`).
pub fn set_access(reduce_motion: bool, reduce_flashes: bool) { REDUCE_MOTION.store(reduce_motion, Ordering::Relaxed); REDUCE_FLASHES.store(reduce_flashes, Ordering::Relaxed); }
pub fn reduce_motion() -> bool { REDUCE_MOTION.load(Ordering::Relaxed) }
pub fn reduce_flashes() -> bool { REDUCE_FLASHES.load(Ordering::Relaxed) }

static STATS: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
/// CPU time of the drawn effects on the last frame, milliseconds.
pub fn cpu_ms() -> f32 { f32::from_bits(STATS[0].load(Ordering::Relaxed)) }
/// (strokes, ground marks) on the last frame.
pub fn counts() -> (usize, usize) { (STATS[1].load(Ordering::Relaxed) as usize, STATS[2].load(Ordering::Relaxed) as usize) }
pub(crate) fn note_stats(ms: f32, strokes: usize, marks: usize) { STATS[0].store(ms.to_bits(), Ordering::Relaxed); STATS[1].store(strokes as u32, Ordering::Relaxed); STATS[2].store(marks as u32, Ordering::Relaxed); }

/// 96 bytes, shared by strokes and ground marks.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct VfxInst { pub a: [f32; 4], pub b: [f32; 4], pub c: [f32; 4], pub p: [f32; 4], pub q: [f32; 4], pub col: [u8; 4], pub col2: [u8; 4], pub k: [u8; 4], pub pad: u32 }

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct VfxU { view_proj: [[f32; 4]; 4], inv_view_proj: [[f32; 4]; 4], cam_right: [f32; 4], cam_up: [f32; 4], cam_fwd: [f32; 4], screen: [f32; 4], tone: [f32; 4], fog: [f32; 4] }

/// One pooled effect. World space unless `CAM`. Everything about its life is a few numbers, so thousands cost nothing.
#[derive(Clone, Copy, Debug)]
pub struct Fx {
    pub kind: u8, pub flags: u8, pub seed: u8, pub decal: bool,
    /// Start (seconds on the frame clock; later than now = waits) and length of life.
    pub t0: f32, pub life: f32,
    /// Ribbon: from `a` to `b`. Arc, sigil, burst, mark: centre `a`, the two radius vectors `b` and `c`. Sky: `a` = direction.
    pub a: Vec3, pub b: Vec3, pub c: Vec3,
    /// Ribbon half-widths at `a` and `b`; marks: `w[0]` = half height of the volume.
    pub w: [f32; 2],
    pub p: [f32; 4],
    pub col: u32, pub col2: u32, pub alpha: f32,
    /// The pen reaches the end at this fraction of life (0 = drawn whole from the start).
    pub head: f32,
    /// The tail starts eating the stroke at `tail[0]` of life and has eaten it all at `tail[1]`.
    pub tail: [f32; 2],
    /// Size at birth and at death, eased out.
    pub grow: [f32; 2],
    /// Runs dry from this fraction of life on.
    pub fade: f32,
    pub vel: Vec3,
    /// Radians per second about its own normal (sigils, sky marks).
    pub spin: f32,
    /// Entity it rides on (0 = none): `a` is then relative to that entity's feet.
    pub follow: u32,
}
impl Fx {
    pub const fn base(kind: u8) -> Fx {
        Fx { kind, flags: 0, seed: 0, decal: false, t0: 0.0, life: 0.5, a: Vec3::ZERO, b: Vec3::X, c: Vec3::Z, w: [0.1, 0.1], p: [0.0; 4], col: INK, col2: PAPER, alpha: 1.0, head: 0.0, tail: [1.0, 1.0], grow: [1.0, 1.0], fade: 0.7, vel: Vec3::ZERO, spin: 0.0, follow: 0 }
    }
    /// A crescent in the plane of `u` and `v` (the radius vectors at 0 and 90 degrees), from angle `a0` to `a1`. `width` is a fraction of the radius.
    pub fn arc(centre: Vec3, u: Vec3, v: Vec3, a0: f32, a1: f32, width: f32) -> Fx { Fx { a: centre, b: u, c: v, p: [a0, a1, width, 0.0], head: 0.35, tail: [0.3, 0.95], ..Fx::base(ARC) } }
    /// A whole ring of even width.
    pub fn ring(centre: Vec3, u: Vec3, v: Vec3, width: f32) -> Fx { Fx { a: centre, b: u, c: v, p: [0.0, std::f32::consts::TAU, width, 1.0], ..Fx::base(ARC) } }
    pub fn ribbon(a: Vec3, b: Vec3, w0: f32, w1: f32) -> Fx { Fx { a, b, w: [w0, w1], head: 0.3, tail: [0.35, 1.0], ..Fx::base(RIBBON) } }
    /// A path from `a` to `b` drawn as one stroke. `c` is the control point (P_BEZ), the axis (P_ORBIT) or unused.
    pub fn curve(path: u8, a: Vec3, b: Vec3, c: Vec3, amp: f32, freq: f32, width: f32) -> Fx { Fx { a, b, c, w: [width, width], p: [path as f32, amp, freq, 10.0], head: 0.4, tail: [0.45, 1.0], ..Fx::base(CURVE) } }
    pub fn sigil(centre: Vec3, u: Vec3, v: Vec3, verb: u8, form: u8, subj: u8) -> Fx { Fx { a: centre, b: u, c: v, p: [verb as f32, form as f32, subj as f32, 0.0], head: 0.7, fade: 0.85, ..Fx::base(SIGIL) } }
    /// An ink star facing the camera that opens into a ring of spikes.
    pub fn burst(centre: Vec3, radius: f32, spikes: f32) -> Fx { Fx { a: centre, b: Vec3::X * radius, c: Vec3::Y * radius, flags: BILL, p: [spikes, 0.0, 0.2, 0.0], life: 0.16, grow: [0.6, 1.25], fade: 0.9, ..Fx::base(BURST) } }
    pub fn sky(dir: Vec3, verb: u8, form: u8, subj: u8, size: f32) -> Fx { Fx { a: dir, p: [verb as f32, form as f32, subj as f32, size], head: 0.3, fade: 0.75, life: 5.0, ..Fx::base(SKY) } }
    /// A mark projected on the ground under a box: centre, the two half-axes on the ground, half height.
    pub fn mark(kind: u8, centre: Vec3, u: Vec3, v: Vec3, half_h: f32) -> Fx { Fx { decal: true, a: centre, b: u, c: v, w: [half_h, 0.0], fade: 0.8, ..Fx::base(kind) } }
    /// Flat on the ground, facing north: the usual mark.
    pub fn ground(kind: u8, centre: Vec3, r: f32) -> Fx { Fx::mark(kind, centre, Vec3::X * r, Vec3::Z * r, (r * 0.6).clamp(0.6, 3.0)) }
    #[inline] pub fn col(mut self, c: u32, c2: u32) -> Fx { self.col = c; self.col2 = c2; self }
    #[inline] pub fn life(mut self, l: f32) -> Fx { self.life = l.max(0.01); self }
    #[inline] pub fn at(mut self, t0: f32) -> Fx { self.t0 = t0; self }
    #[inline] pub fn head(mut self, h: f32) -> Fx { self.head = h; self }
    #[inline] pub fn tail(mut self, a: f32, b: f32) -> Fx { self.tail = [a, b.max(a + 1e-3)]; self }
    #[inline] pub fn grow(mut self, a: f32, b: f32) -> Fx { self.grow = [a, b]; self }
    #[inline] pub fn fade(mut self, f: f32) -> Fx { self.fade = f; self }
    #[inline] pub fn alpha(mut self, a: f32) -> Fx { self.alpha = a; self }
    #[inline] pub fn fl(mut self, f: u8) -> Fx { self.flags |= f; self }
    #[inline] pub fn vel(mut self, v: Vec3) -> Fx { self.vel = v; self }
    #[inline] pub fn spin(mut self, s: f32) -> Fx { self.spin = s; self }
    #[inline] pub fn follow(mut self, id: u32) -> Fx { self.follow = id; self }
    #[inline] pub fn seed(mut self, s: u32) -> Fx { self.seed = (hash(s) & 255) as u8; self }
    #[inline] pub fn p(mut self, i: usize, v: f32) -> Fx { self.p[i] = v; self }
}

#[inline] fn rgba(c: u32, a: f32) -> [u8; 4] { [(c >> 16) as u8, (c >> 8) as u8, c as u8, (a.clamp(0.0, 1.0) * 255.0) as u8] }
#[inline] fn ease_out(x: f32) -> f32 { let k = 1.0 - x.clamp(0.0, 1.0); 1.0 - k * k * k }
#[inline] fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
/// Any unit vector at right angles to `n`.
pub fn perp(n: Vec3) -> Vec3 { let a = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }; n.cross(a).normalize_or(Vec3::X) }

/// Where a path is at `s` (0..1).
pub fn path_at(path: u8, a: Vec3, b: Vec3, c: Vec3, amp: f32, freq: f32, seed: f32, s: f32) -> Vec3 {
    let base = a.lerp(b, s);
    let axis = (b - a).normalize_or(Vec3::Y);
    let bell = (s * std::f32::consts::PI).sin();
    match path {
        P_BEZ => { let k = 1.0 - s; a * (k * k) + c * (2.0 * k * s) + b * (s * s) }
        P_HELIX => { let u = perp(axis); let v = axis.cross(u); let ang = s * freq * std::f32::consts::TAU + seed * 6.283; base + (u * ang.cos() + v * ang.sin()) * amp * (0.35 + 0.65 * bell) }
        P_ZIG => { let u = perp(axis); let v = axis.cross(u); let x = s * freq + seed * 7.0; let tri = (x.fract() - 0.5).abs() * 4.0 - 1.0; let y = ((x * 1.7).fract() - 0.5).abs() * 4.0 - 1.0; base + (u * tri + v * y * 0.5) * amp * bell }
        P_WAVE => { let u = perp(axis); base + (u * (s * freq * std::f32::consts::TAU + seed * 6.283).sin() + Vec3::Y * 0.4 * (s * freq * 4.1 + seed).cos()) * amp * bell }
        P_ORBIT => { let n = c.normalize_or(Vec3::Y); let r = b - a; let ang = s * freq * std::f32::consts::TAU; let (sn, cs) = ang.sin_cos(); a + r * cs + n.cross(r) * sn + n * n.dot(r) * (1.0 - cs) + n * amp * s }
        _ => base,
    }
}

/// The pool, and this frame's instances.
pub struct Vfx {
    pub(crate) fx: Vec<Fx>, pub strokes: Vec<VfxInst>, pub decals: Vec<VfxInst>, pub(crate) rng: u32,
    /// Feet of followed entities, refreshed each frame by the caller: (id, world position).
    pub(crate) anchors: [(u32, Vec3); 16],
    pub(crate) ev: crate::vfx_events::EventState, pub(crate) spells: crate::spellfx::SpellState, pub(crate) bits: crate::vfx_parts::Bits, pub title: crate::vfx_title::Titles, pub impact: crate::impact::ImpactState,
}
impl Default for Vfx { fn default() -> Self { Self::new() } }
impl Vfx {
    pub fn new() -> Self {
        Vfx { fx: Vec::with_capacity(MAX_FX), strokes: Vec::with_capacity(MAX_STROKES), decals: Vec::with_capacity(MAX_DECALS), rng: 0x51ED_270B, anchors: [(0, Vec3::ZERO); 16],
            ev: Default::default(), spells: Default::default(), bits: crate::vfx_parts::Bits::new(), title: Default::default(), impact: Default::default() }
    }
    pub fn clear(&mut self) { self.fx.clear(); self.strokes.clear(); self.decals.clear(); self.ev = Default::default(); self.spells = Default::default(); self.bits.clear(); self.title.clear(); self.impact = Default::default(); }
    pub fn len(&self) -> usize { self.fx.len() }
    pub fn is_empty(&self) -> bool { self.fx.is_empty() }
    #[inline] pub fn rnd(&mut self) -> f32 { self.rng = self.rng.wrapping_add(0x9E37_79B9); (hash(self.rng) >> 8) as f32 / 16_777_216.0 }
    #[inline] pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.rnd() }
    /// Uniform direction on the sphere.
    pub fn dir(&mut self) -> Vec3 { let z = self.rnd() * 2.0 - 1.0; let a = self.rnd() * std::f32::consts::TAU; let r = (1.0 - z * z).max(0.0).sqrt(); Vec3::new(r * a.cos(), z, r * a.sin()) }
    /// Add one effect. When the pool is full the one nearest its end makes room.
    pub fn add(&mut self, mut f: Fx) {
        if f.seed == 0 { f.seed = (self.rnd() * 254.0) as u8 + 1; }
        if self.fx.len() >= MAX_FX {
            let mut worst = 0; let mut left = f32::MAX;
            for (i, o) in self.fx.iter().enumerate() { let l = o.t0 + o.life; if l < left { left = l; worst = i; } }
            self.fx[worst] = f;
        } else { self.fx.push(f); }
    }
    pub(crate) fn anchor(&self, id: u32) -> Option<Vec3> { self.anchors.iter().find(|a| a.0 == id).map(|a| a.1) }
    /// Ids the pool wants positions for this frame (at most 16); the caller answers with `set_anchor`.
    pub(crate) fn wanted(&self, out: &mut [u32; 16]) -> usize {
        let mut n = 0;
        for f in &self.fx { if f.follow != 0 && !out[..n].contains(&f.follow) && n < 16 { out[n] = f.follow; n += 1; } }
        n
    }
    pub(crate) fn set_anchor(&mut self, i: usize, id: u32, at: Vec3) { if i < 16 { self.anchors[i] = (id, at); } }

    /// Drop what has ended and write this frame's instances, relative to the camera.
    pub fn build(&mut self, now: f32, cam: Vec3, basis: (Vec3, Vec3, Vec3)) {
        self.strokes.clear(); self.decals.clear();
        let (fwd, right, up) = basis;
        let calm = reduce_motion();
        let mut i = 0;
        while i < self.fx.len() {
            let f = self.fx[i];
            let age = now - f.t0;
            if age >= f.life { self.fx.swap_remove(i); continue; }
            i += 1;
            if age < 0.0 { continue; }
            let k = age / f.life;
            // marks that count down (telegraphs) and anything with a negative `head` fill at an even pace
            let even = f.head < 0.0 || (f.decal && f.kind <= D_LANE);
            let head = if f.head == 0.0 { 1.0 } else if even { (k / f.head.abs()).min(1.0) } else { ease_out(k / f.head) };
            let tail = if k <= f.tail[0] { 0.0 } else { smooth((k - f.tail[0]) / (f.tail[1] - f.tail[0])) };
            let g = f.grow[0] + (f.grow[1] - f.grow[0]) * ease_out(k);
            let dry = if k > f.fade { (k - f.fade) / (1.0 - f.fade).max(1e-3) } else { 0.0 };
            let mut org = f.a + f.vel * age;
            if f.follow != 0 { match self.anchor(f.follow) { Some(p) => org += p, None => continue } }
            let cs = f.flags & CAM != 0;
            let tv = |v: Vec3| if cs { right * v.x + up * v.y + fwd * v.z } else { v };
            let tp = |p: Vec3| if cs { right * p.x + up * p.y + fwd * p.z } else { p - cam };
            let kk = [f.kind, f.flags & (ADD | BILL), f.seed, 0];
            let (col, col2) = (rgba(f.col, f.alpha), rgba(f.col2, f.alpha));
            if f.decal {
                if self.decals.len() >= MAX_DECALS { continue; }
                let a = tp(org);
                let mut p = f.p;
                // a telegraph burns white in its last moments
                if f.kind <= D_LANE { let h = f.head.abs().max(1e-3); p[1] = ((k - h * 0.82) / (h * 0.18)).clamp(0.0, 1.0) * (0.6 + 0.4 * ((now * 38.0).sin() * 0.5 + 0.5)); }
                self.decals.push(VfxInst { a: [a.x, a.y, a.z, f.w[0]], b: (f.b * g).extend(0.0).into(), c: (f.c * g).extend(head).into(), p, q: [tail, dry, f.spin * age, k], col, col2, k: kk, pad: 0 });
                continue;
            }
            match f.kind {
                CURVE => {
                    let n = (f.p[3] as usize).clamp(2, 24);
                    if head <= tail { continue; }
                    let seed = f.seed as f32 / 255.0;
                    let (b, c) = (f.b + f.vel * age, f.c);
                    let mut prev = tp(path_at(f.p[0] as u8, org, b, c, f.p[1] * g, f.p[2], seed, 0.0));
                    let mut u = 0.0;
                    for j in 0..n {
                        let (s0, s1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
                        let next = tp(path_at(f.p[0] as u8, org, b, c, f.p[1] * g, f.p[2], seed, s1));
                        let len = prev.distance(next) / f.w[0].max(1e-3);
                        if s1 > tail && s0 < head && self.strokes.len() < MAX_STROKES {
                            let ds = s1 - s0; let span = (head - tail).max(1e-3);
                            // taper along the whole stroke, not per piece: q.w = place of this piece's start, p.w = how much it spans
                            self.strokes.push(VfxInst { a: prev.extend(f.w[0]).into(), b: next.extend(f.w[1]).into(), c: [0.0, 0.0, 0.0, ((head - s0) / ds).min(1.0)], p: [0.0, 0.0, 0.0, ds / span],
                                q: [((tail - s0) / ds).max(0.0), dry, u, (s0 - tail) / span], col, col2, k: [RIBBON, f.flags & ADD, f.seed, 0], pad: 0 });
                        }
                        u += len * 2.0; prev = next;
                    }
                }
                RIBBON => {
                    if self.strokes.len() >= MAX_STROKES || head <= tail { continue; }
                    let span = (head - tail).max(1e-3);
                    let (a, b) = (tp(org), tp(f.b + f.vel * age + if f.follow != 0 { org - f.a - f.vel * age } else { Vec3::ZERO }));
                    self.strokes.push(VfxInst { a: a.extend(f.w[0] * g).into(), b: b.extend(f.w[1] * g).into(), c: [0.0, 0.0, 0.0, head], p: [if calm { 0.0 } else { f.p[0] }, if calm { 0.0 } else { f.p[1] }, f.p[2], 1.0 / span], q: [tail, dry, 0.0, -tail / span], col, col2, k: kk, pad: 0 });
                }
                SKY => {
                    if self.strokes.len() >= MAX_STROKES { continue; }
                    self.strokes.push(VfxInst { a: f.a.extend(0.0).into(), b: [0.0; 4], c: [0.0, 0.0, 0.0, head], p: [f.p[0], f.p[1], f.p[2], f.p[3] * g], q: [tail, dry, f.spin * age, k], col, col2, k: kk, pad: 0 });
                }
                _ => {
                    if self.strokes.len() >= MAX_STROKES { continue; }
                    let a = tp(org);
                    let mut p = f.p;
                    if f.kind == BURST { p[1] = (k * 1.15 - 0.15).max(0.0).sqrt(); }
                    // sigils turn about their own normal
                    let (mut b, mut c) = (tv(f.b) * g, tv(f.c) * g);
                    if f.kind == SIGIL && f.spin != 0.0 { let (sn, cs2) = (f.spin * age).sin_cos(); let (b0, c0) = (b, c); b = b0 * cs2 + c0 * sn; c = c0 * cs2 - b0 * sn; }
                    self.strokes.push(VfxInst { a: a.extend(0.0).into(), b: b.extend(0.0).into(), c: c.extend(head).into(), p, q: [tail, dry, 0.0, k], col, col2, k: kk, pad: 0 });
                }
            }
        }
    }
}

/// Pipelines, the uniform and the two instance buffers.
pub struct VfxGpu { strokes: wgpu::RenderPipeline, decals: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout, ubuf: wgpu::Buffer, bind: Option<wgpu::BindGroup>, sbuf: wgpu::Buffer, dbuf: wgpu::Buffer, pub n_strokes: u32, pub n_decals: u32 }
impl VfxGpu {
    pub fn new(gpu: &Gpu) -> Self {
        let d = &gpu.device;
        let module = gpu.shader("vfx", &[include_str!("vfx.wgsl")]);
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("vfx"), entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT), tex_entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::TextureViewDimension::D2, wgpu::TextureSampleType::Depth)] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("vfx"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        const ATTR: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Uint8x4];
        let make = |label: &str, vs: &str, fs: &str, cull: Option<wgpu::Face>, compare: wgpu::CompareFunction| d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(label), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 96, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTR })] },
            primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: Some(false), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(gpu.hdr_blend_target())] }), multiview_mask: None, cache: None });
        let strokes = make("vfx strokes", "vs", "fs", None, wgpu::CompareFunction::GreaterEqual);
        // marks draw the far side of their box and find the ground in the depth buffer, so they also work with the camera inside
        let decals = make("vfx marks", "vs_decal", "fs_decal", Some(wgpu::Face::Front), wgpu::CompareFunction::Always);
        VfxGpu { strokes, decals, ubuf: buffer(d, "vfx uniform", std::mem::size_of::<VfxU>() as u64, wgpu::BufferUsages::UNIFORM), bind: None, layout,
            sbuf: buffer(d, "vfx strokes", (MAX_STROKES * 96) as u64, wgpu::BufferUsages::VERTEX), dbuf: buffer(d, "vfx marks", (MAX_DECALS * 96) as u64, wgpu::BufferUsages::VERTEX), n_strokes: 0, n_decals: 0 }
    }
    /// The scene depth view changed (start, resize, render scale).
    pub fn resize(&mut self, gpu: &Gpu, depth: &wgpu::TextureView) {
        self.bind = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("vfx"), layout: &self.layout, entries: &[bind_buf(0, &self.ubuf), bind_tex(1, depth)] }));
    }
    pub fn upload(&mut self, gpu: &Gpu, vfx: &Vfx, ctx: &FrameCtx, _shared: &Shared) {
        let g = ctx.globals; let q = &gpu.queue;
        let flashes = reduce_flashes();
        let fc = g.fog_color; let hz = g.sky_horizon;
        let u = VfxU { view_proj: ctx.view_proj.to_cols_array_2d(), inv_view_proj: ctx.view_proj.inverse().to_cols_array_2d(),
            cam_right: [g.cam_right[0], g.cam_right[1], g.cam_right[2], ctx.time], cam_up: [g.cam_up[0], g.cam_up[1], g.cam_up[2], 1.0 / g.post[0].max(0.05)],
            cam_fwd: [g.cam_fwd[0], g.cam_fwd[1], g.cam_fwd[2], if flashes { 0.35 } else { 1.0 }], screen: [ctx.render_size.0 as f32, ctx.render_size.1 as f32, 1.0 / ctx.render_size.0.max(1) as f32, 1.0 / ctx.render_size.1.max(1) as f32],
            tone: [1.0, fc[3], 0.0, 0.0], fog: [hz[0] * fc[0], hz[1] * fc[1], hz[2] * fc[2], 0.0] };
        q.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
        self.n_strokes = vfx.strokes.len().min(MAX_STROKES) as u32; self.n_decals = vfx.decals.len().min(MAX_DECALS) as u32;
        if self.n_strokes > 0 { q.write_buffer(&self.sbuf, 0, bytemuck::cast_slice(&vfx.strokes[..self.n_strokes as usize])); }
        if self.n_decals > 0 { q.write_buffer(&self.dbuf, 0, bytemuck::cast_slice(&vfx.decals[..self.n_decals as usize])); }
    }
    /// Translucent stage. Marks first (they lie on the ground), strokes over them. Returns draw calls.
    pub fn draw(&self, rp: &mut wgpu::RenderPass<'_>) -> u32 {
        let Some(bind) = &self.bind else { return 0 };
        let mut n = 0;
        if self.n_decals > 0 { rp.set_pipeline(&self.decals); rp.set_bind_group(0, bind, &[]); rp.set_vertex_buffer(0, self.dbuf.slice(..)); rp.draw(0..36, 0..self.n_decals); n += 1; }
        if self.n_strokes > 0 { rp.set_pipeline(&self.strokes); rp.set_bind_group(0, bind, &[]); rp.set_vertex_buffer(0, self.sbuf.slice(..)); rp.draw(0..6, 0..self.n_strokes); n += 1; }
        n
    }
    pub fn gpu_bytes(&self) -> u64 { ((MAX_STROKES + MAX_DECALS) * 96) as u64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn instance_is_96_bytes() { assert_eq!(std::mem::size_of::<VfxInst>(), 96); assert_eq!(std::mem::size_of::<VfxU>(), 224); }
    #[test] fn pool_is_fixed_and_everything_ends() {
        let mut v = Vfx::new(); let (cf, cs, cd) = (v.fx.capacity(), v.strokes.capacity(), v.decals.capacity());
        for i in 0..3000u32 {
            let at = Vec3::new(i as f32 * 0.01, 1.0, 0.0);
            v.add(Fx::arc(at, Vec3::X, Vec3::Y, -1.0, 1.0, 0.3).life(0.3).at(i as f32 * 0.001));
            v.add(Fx::curve(P_HELIX, at, at + Vec3::Y * 3.0, Vec3::ZERO, 0.4, 3.0, 0.05).life(0.6));
            v.add(Fx::ground(D_WAVE, at, 3.0).life(0.5));
        }
        assert_eq!(v.fx.len(), MAX_FX);
        let basis = (Vec3::NEG_Z, Vec3::X, Vec3::Y);
        let mut t = 0.0; while t < 5.0 { v.build(t, Vec3::ZERO, basis); assert!(v.strokes.len() <= MAX_STROKES && v.decals.len() <= MAX_DECALS);
            for s in v.strokes.iter().chain(v.decals.iter()) { assert!(s.a.iter().chain(s.b.iter()).chain(s.c.iter()).chain(s.q.iter()).all(|x| x.is_finite())); }
            t += 1.0 / 60.0; }
        assert_eq!(v.fx.len(), 0, "an effect never ended");
        assert_eq!((v.fx.capacity(), v.strokes.capacity(), v.decals.capacity()), (cf, cs, cd));
    }
    #[test] fn paths_start_and_end_where_asked() {
        let (a, b) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 3.0, -2.0));
        for p in [P_LINE, P_BEZ, P_ZIG, P_WAVE] { assert!(path_at(p, a, b, Vec3::Y * 5.0, 0.5, 3.0, 0.3, 0.0).distance(a) < 0.01, "{p}"); assert!(path_at(p, a, b, Vec3::Y * 5.0, 0.5, 3.0, 0.3, 1.0).distance(b) < 0.01, "{p}"); }
        for k in 0..=10 { let s = k as f32 / 10.0; assert!((path_at(P_ORBIT, a, a + Vec3::X * 2.0, Vec3::Y, 0.0, 1.0, 0.0, s).distance(a) - 2.0).abs() < 1e-3); }
    }
}
