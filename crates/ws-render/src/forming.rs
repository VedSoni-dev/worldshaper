//! The "forming" animation for anything about to exist (renderer.md 12) and the law ripple. Render-only.
//! Gathering: motes spiral in, a ghost lattice brightens. Resolving (0.4 s): cells fill bottom-up, creatures assemble part by part.
//! Done: ring + glints + a flash. Fizzled: the lattice collapses into grey dust.
use crate::entities::{buffer, depth_state, hash01, lighten, scene_layout, Entities, PartView};
use crate::particles::{self as pt, Particles, Pt};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use ws_types::ThingKind;

pub const MAX_SITES: usize = 32;
pub const RESOLVE_SECS: f32 = 0.4;

#[repr(C)] #[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GhostInst { pub center: [f32; 3], pub progress: f32, pub half: [f32; 3], pub seed: f32, pub color: [u8; 4], /** flash, collapse, unused, unused */ pub state: [f32; 4] }

#[derive(Clone, Copy, Debug, PartialEq)] enum Phase { Gather, Resolve, Fizzle }
#[derive(Clone, Copy, Debug)] struct Site { at: Vec3, size: f32, kind: ThingKind, t0: f32, dur: f32, color: u32, phase: Phase, t_phase: f32, emit: f32, seed: f32 }

#[derive(Default)] pub struct Forming { sites: Vec<Site>, pub ghosts: Vec<GhostInst>, /** finished this frame: (position, kind), for the audio hook and tests */ pub done: Vec<(Vec3, ThingKind)> }
impl Forming {
    pub fn new() -> Self { Forming { sites: Vec::with_capacity(MAX_SITES), ghosts: Vec::with_capacity(MAX_SITES), done: Vec::with_capacity(MAX_SITES) } }
    pub fn clear(&mut self) { self.sites.clear(); self.ghosts.clear(); self.done.clear(); }
    pub fn len(&self) -> usize { self.sites.len() }
    pub fn is_empty(&self) -> bool { self.sites.is_empty() }
    /// `RenderEvent::Forming`. `at` is the centre of the thing; `size` its edge in metres; `ticks` how long until it exists.
    pub fn start(&mut self, at: Vec3, size: f32, kind: ThingKind, ticks: u16, color: u32, now: f32) {
        if self.sites.len() >= MAX_SITES { self.sites.remove(0); }
        let color = if color & 0xFFFFFF == 0 { match kind { ThingKind::Creature => 0xF0B45C, ThingKind::Spell => 0x6FC7B5, ThingKind::Building => 0xD9C7A0, _ => 0x7FB2D9 } } else { color };
        self.sites.push(Site { at, size: size.clamp(0.3, 16.0), kind, t0: now, dur: (ticks as f32 / ws_types::TPS as f32).max(0.3), color, phase: Phase::Gather, t_phase: now, emit: 0.0, seed: hash01((now * 977.0) as u32 ^ at.x.to_bits()) });
    }
    /// A creation failed near `at` (an fx "fizzle" arrives where something was forming). True when a site was cancelled.
    pub fn fizzle(&mut self, at: Vec3, now: f32) -> bool {
        let mut hit = false;
        for s in &mut self.sites { if s.phase == Phase::Gather && s.at.distance_squared(at) < (s.size + 1.5) * (s.size + 1.5) { s.phase = Phase::Fizzle; s.t_phase = now; hit = true; } }
        hit
    }
    /// Gathering progress of the newest site, 0..0.9, for the hum (audio hook).
    pub fn progress(&self, now: f32) -> f32 { self.sites.last().map(|s| gather(s, now)).unwrap_or(0.0) }
    /// A law took hold here: rings run out along the ground, a pillar of light and runes rise.
    pub fn ripple(&mut self, at: Vec3, color: u32, parts: &mut Particles) {
        let c = if color & 0xFFFFFF == 0 { 0xF0B45C } else { color };
        for i in 0..4 { parts.spawn(Pt { pos: at + Vec3::Y * (0.06 + 0.02 * i as f32), age: -(i as f32) * 0.28, life: 2.6, size: 0.5, size_end: 16.0 + 4.0 * i as f32, col: lighten(c, 0.25), col_end: c, alpha: 0.8 - 0.15 * i as f32, shape: pt::RING, flags: pt::FLAT | pt::ADD, stretch: 14 - 3 * i as u8, ..Pt::default() }); }
        parts.spawn(Pt { pos: at + Vec3::Y * 6.0, life: 1.6, size: 0.5, size_end: 1.6, col: lighten(c, 0.5), col_end: c, alpha: 0.7, shape: pt::GLOW, flags: pt::PILLAR | pt::ADD, stretch: 96, ..Pt::default() });
        parts.spawn(Pt { pos: at + Vec3::Y * 0.5, life: 0.5, size: 2.0, size_end: 5.0, col: lighten(c, 0.5), col_end: c, alpha: 0.8, shape: pt::GLOW, flags: pt::ADD, ..Pt::default() });
        for i in 0..18 { let a = i as f32 * 0.349; let r = 1.0 + parts.rnd() * 3.0; let life = 1.6 + parts.rnd() * 1.4; let up = 0.5 + parts.rnd() * 0.9; let delay = parts.rnd() * 0.6;
            parts.spawn(Pt { pos: at + Vec3::new(a.cos() * r, 0.2, a.sin() * r), vel: Vec3::new(a.cos() * 0.6, up, a.sin() * 0.6), age: -delay, life, size: 0.1, size_end: 0.16, col: lighten(c, 0.35), col_end: c, shape: pt::RUNE, flags: pt::ADD, seed: (i * 13) as u8, drag: 0.5, ..Pt::default() }); }
    }
    /// Advance all sites, spawn their particles, and rebuild `ghosts` relative to the camera.
    pub fn update(&mut self, now: f32, dt: f32, cam: Vec3, parts: &mut Particles, ents: &mut Entities) {
        self.ghosts.clear(); self.done.clear();
        let mut i = 0;
        while i < self.sites.len() {
            let s = &mut self.sites[i];
            let half = Vec3::splat(s.size * 0.5);
            let (mut flash, mut collapse, mut progress) = (0.0, 0.0, gather(s, now));
            match s.phase {
                Phase::Gather => {
                    // motes spiral in, more of them as it nears completion
                    s.emit += dt * (10.0 + 50.0 * progress) * s.size.sqrt() * parts.amount;
                    while s.emit >= 1.0 { s.emit -= 1.0; let d = parts.dir(); let r = s.size * 0.5 + 1.2 + parts.rnd() * 1.6; let life = 0.9 + parts.rnd() * 0.6;
                        parts.spawn(Pt { pos: s.at + d * r, vel: Vec3::new(-d.z, 0.3, d.x) * 1.5, life, size: 0.035, size_end: 0.07, col: lighten(s.color, 0.4), col_end: s.color, shape: pt::GLOW, flags: pt::ADD, aim: s.at, pull: 7.0, drag: 1.2, ..Pt::default() }); }
                    if now - s.t0 >= s.dur { s.phase = Phase::Resolve; s.t_phase = now; if s.kind == ThingKind::Creature { ents.assemble_at(s.at, now); } }
                }
                Phase::Resolve => {
                    let k = ((now - s.t_phase) / RESOLVE_SECS).clamp(0.0, 1.0); progress = 0.9 + 0.1 * k; flash = k * k;
                    if k >= 1.0 {
                        let (at, size, c, kind) = (s.at, s.size, s.color, s.kind);
                        parts.spawn(Pt { pos: at - Vec3::Y * (size * 0.5 - 0.05), life: 0.7, size: size * 0.6, size_end: size * 2.6 + 1.0, col: lighten(c, 0.4), col_end: c, alpha: 0.9, shape: pt::RING, flags: pt::FLAT | pt::ADD, stretch: 8, ..Pt::default() });
                        parts.spawn(Pt { pos: at, life: 0.22, size: size * 1.6 + 0.4, size_end: size * 2.4 + 0.8, col: lighten(c, 0.6), col_end: c, alpha: 1.0, shape: pt::GLOW, flags: pt::ADD, ..Pt::default() });
                        for _ in 0..((12.0 * parts.amount) as usize) { let d = parts.dir(); let sp = 1.0 + parts.rnd() * 2.5; let life = 0.5 + parts.rnd() * 0.6; parts.spawn(Pt { pos: at + d * size * 0.4, vel: d * sp + Vec3::Y, life, size: 0.07, size_end: 0.02, col: lighten(c, 0.6), col_end: c, shape: pt::GLINT, flags: pt::ADD, drag: 1.5, gravity: 1.0, ..Pt::default() }); }
                        self.done.push((at, kind)); self.sites.swap_remove(i); continue;
                    }
                }
                Phase::Fizzle => {
                    let k = ((now - s.t_phase) / 0.45).clamp(0.0, 1.0); collapse = k * k;
                    if k >= 1.0 { let at = s.at; parts.fx_str(at, "fizzle", 0, 8); self.sites.swap_remove(i); continue; }
                }
            }
            let c = s.color;
            self.ghosts.push(GhostInst { center: (s.at - cam).into(), progress, half: half.into(), seed: s.seed, color: [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255], state: [flash, collapse, 0.0, 0.0] });
            i += 1;
        }
    }
}
/// `p = 0.9 * (1 - exp(-t / (dur / 2.3)))`: fast at first, never quite done until the thing resolves.
fn gather(s: &Site, now: f32) -> f32 { 0.9 * (1.0 - (-(now - s.t0).max(0.0) / (s.dur / 2.3)).exp()) }

pub struct FormingGpu { pipeline: wgpu::RenderPipeline, buf: wgpu::Buffer, pub len: u32 }
impl FormingGpu {
    pub fn new(device: &wgpu::Device, color: wgpu::TextureFormat, depth: Option<wgpu::TextureFormat>, samples: u32, reverse_z: bool) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("forming"), source: wgpu::ShaderSource::Wgsl(include_str!("forming.wgsl").into()) });
        let layout = scene_layout(device);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("forming"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Unorm8x4, 5 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some("forming"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 52, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTR })] },
            primitive: wgpu::PrimitiveState::default(), depth_stencil: depth.map(|d| depth_state(d, false, reverse_z)), multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: color, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        FormingGpu { pipeline, buf: buffer(device, "forming", (MAX_SITES * 52) as u64, wgpu::BufferUsages::VERTEX), len: 0 }
    }
    pub fn upload(&mut self, queue: &wgpu::Queue, g: &[GhostInst]) { let n = g.len().min(MAX_SITES); self.len = n as u32; if n > 0 { queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&g[..n])); } }
    /// Translucent stage, before particles.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView) {
        if self.len == 0 { return; }
        pass.set_pipeline(&self.pipeline); pass.set_bind_group(0, &view.bind, &[]); pass.set_vertex_buffer(0, self.buf.slice(..)); pass.draw(0..36, 0..self.len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ghost_is_52_bytes() { assert_eq!(std::mem::size_of::<GhostInst>(), 52); }
    // renderer.md test 10
    #[test] fn progress_stays_below_done_then_resolves_with_a_ring() {
        let (mut f, mut p, mut e) = (Forming::new(), Particles::new(), Entities::new());
        f.start(Vec3::new(4.0, 70.0, 4.0), 1.0, ThingKind::Creature, 600, 0, 0.0);
        let mut now = 0.0;
        while now < 29.9 { now += 0.05; f.update(now, 0.05, Vec3::ZERO, &mut p, &mut e); p.update(0.05, [0.0; 2]); assert!(f.ghosts[0].progress <= 0.9); }
        assert!(f.ghosts[0].progress > 0.8 && p.len() > 10 && f.done.is_empty());
        let mut ring = false; let mut resolved_at = 0.0;
        while now < 31.0 { now += 0.05; f.update(now, 0.05, Vec3::ZERO, &mut p, &mut e); if !f.done.is_empty() { resolved_at = now; p.build(Vec3::ZERO); ring = p.inst.iter().any(|i| i.params[0] == pt::RING); break; } }
        assert!(ring && resolved_at - 30.0 <= RESOLVE_SECS + 0.11, "resolved at {resolved_at}"); assert!(f.is_empty());
    }
    #[test] fn fizzle_makes_dust_and_no_flash() {
        let (mut f, mut p, mut e) = (Forming::new(), Particles::new(), Entities::new());
        f.start(Vec3::ZERO, 1.0, ThingKind::Block, 200, 0, 0.0);
        f.update(1.0, 0.05, Vec3::ZERO, &mut p, &mut e); p.clear();
        assert!(f.fizzle(Vec3::new(0.5, 0.0, 0.0), 1.0)); assert!(!f.fizzle(Vec3::new(50.0, 0.0, 0.0), 1.0));
        let mut now = 1.0; while !f.is_empty() && now < 3.0 { now += 0.05; f.update(now, 0.05, Vec3::ZERO, &mut p, &mut e); assert!(f.ghosts.iter().all(|g| g.state[0] == 0.0)); }
        assert!(f.is_empty() && f.done.is_empty()); p.build(Vec3::ZERO); assert!(p.inst.iter().any(|i| i.params[0] == pt::PUFF) && !p.inst.iter().any(|i| i.params[0] == pt::RING));
    }
}
