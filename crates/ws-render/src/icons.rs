//! Icons of things and live person previews, rendered from the real models into atlases the UI pass samples.
//! An icon is drawn once (4x MSAA) and cached until the registry changes or the cell is needed for something else.
use crate::entities::{self, items, person, Builder, PartBatch, PartGpu, PartInst, PartView, Pose, SceneParams, Xf};
use glam::{Mat4, Quat, Vec3};
use rustc_hash::FxHashMap;
use ws_types::{Appearance, Registry, Thing, ThingKind};

pub const ICON_PX: u32 = 80;
pub const ICON_COLS: u32 = 25;
pub const ICON_CELLS: usize = (ICON_COLS * ICON_COLS) as usize;
pub const ICON_ATLAS_PX: u32 = ICON_PX * ICON_COLS;
/// At most this many icons are rendered per frame, so opening a full pack never hitches.
pub const ICONS_PER_FRAME: usize = 12;
pub const PREVIEW_W: u32 = 320; pub const PREVIEW_H: u32 = 512; pub const PREVIEW_COLS: u32 = 4; pub const PREVIEW_CELLS: usize = 8;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const PART_CAP: usize = 4096;

fn tex(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> (wgpu::Texture, wgpu::TextureView) {
    let t = device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None });
    let v = t.create_view(&Default::default()); (t, v)
}
/// A multisampled colour + depth scratch target that resolves into a same-sized texture.
struct Scratch { color: wgpu::TextureView, depth: wgpu::TextureView, resolve_tex: wgpu::Texture, resolve: wgpu::TextureView, w: u32, h: u32 }
impl Scratch {
    fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let (_, color) = tex(device, "icon msaa", w, h, FORMAT, 4, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let (_, depth) = tex(device, "icon depth", w, h, DEPTH, 4, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let (resolve_tex, resolve) = tex(device, "icon resolve", w, h, FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        Scratch { color, depth, resolve_tex, resolve, w, h }
    }
    fn pass<'a>(&'a self, enc: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("icon"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.color, depth_slice: None, resolve_target: Some(&self.resolve), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None })
    }
    fn copy_to(&self, enc: &mut wgpu::CommandEncoder, dst: &wgpu::Texture, x: u32, y: u32) {
        enc.copy_texture_to_texture(wgpu::TexelCopyTextureInfo { texture: &self.resolve_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: dst, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 });
    }
}

#[derive(Clone, Copy)] struct Slot { cell: u16, ver: u32, used: u32, ready: bool, queued: bool }

/// Icon atlas: `ICON_CELLS` cells of `ICON_PX`, premultiplied alpha.
pub struct IconAtlas {
    pub texture: wgpu::Texture, pub view: wgpu::TextureView, scratch: Scratch, gpu: PartGpu, scene: PartView, batch: PartBatch,
    slots: FxHashMap<Thing, Slot>, owner: Vec<Option<Thing>>, pending: Vec<Thing>, parts: Vec<PartInst>, ranges: Vec<(u16, u32, u32)>, frame: u32, ver: u32, /** icons rendered since start */ pub rendered: u64,
}
impl IconAtlas {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let (texture, view) = tex(device, "icon atlas", ICON_ATLAS_PX, ICON_ATLAS_PX, FORMAT, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
        let gpu = PartGpu::new(device, queue, FORMAT, DEPTH, DEPTH, 4, true);
        let scene = gpu.view(device); let batch = gpu.batch(device, PART_CAP);
        // one fixed camera for every icon: straight on, the model's own pose gives the three-quarter view
        let vp = entities::ortho(0.62, 0.62, 0.1, 20.0) * entities::look_at(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO, Vec3::Y);
        scene.set(queue, &SceneParams::studio(vp, Vec3::X, Vec3::Y, 0.0, ICON_PX as f32));
        IconAtlas { texture, view, scratch: Scratch::new(device, ICON_PX, ICON_PX), gpu, scene, batch, slots: FxHashMap::default(), owner: vec![None; ICON_CELLS], pending: Vec::with_capacity(64), parts: Vec::with_capacity(PART_CAP), ranges: Vec::with_capacity(ICONS_PER_FRAME), frame: 1, ver: 0, rendered: 0 }
    }
    /// Definitions changed: every icon is redrawn the next time it is asked for (the old picture shows until then).
    pub fn invalidate(&mut self) { self.ver = self.ver.wrapping_add(1); }
    pub fn clear(&mut self) { self.slots.clear(); self.owner.fill(None); self.pending.clear(); }
    /// Atlas uv `[u0, v0, u1, v1]` of a thing's icon, or None while it has never been drawn (it is queued).
    pub fn uv(&mut self, t: Thing) -> Option<[f32; 4]> {
        let (frame, ver) = (self.frame, self.ver);
        if !self.slots.contains_key(&t) {
            // a free cell, else the one unused for longest (never one used this frame)
            let cell = match self.owner.iter().position(|o| o.is_none()) {
                Some(c) => c,
                None => { let (victim, s) = self.slots.iter().filter(|(_, s)| s.used != frame && !s.queued).min_by_key(|(_, s)| s.used).map(|(k, s)| (*k, *s))?; self.slots.remove(&victim); s.cell as usize }
            };
            self.owner[cell] = Some(t);
            self.slots.insert(t, Slot { cell: cell as u16, ver: ver.wrapping_sub(1), used: frame, ready: false, queued: false });
        }
        let slot = self.slots.get_mut(&t)?;
        slot.used = frame;
        if slot.ver != ver && !slot.queued { slot.queued = true; self.pending.push(t); }
        if !slot.ready { return None; }
        let (cx, cy) = ((slot.cell as u32 % ICON_COLS) as f32, (slot.cell as u32 / ICON_COLS) as f32); let k = 1.0 / ICON_COLS as f32;
        Some([cx * k, cy * k, (cx + 1.0) * k, (cy + 1.0) * k])
    }
    /// Builds the model the icon is drawn from: the same parts as in the world, posed for a square frame and fitted to it,
    /// so a blade of grass fills its slot as well as a boulder does.
    pub fn model(out: &mut Vec<PartInst>, cap: usize, reg: &Registry, t: Thing) {
        let sil = if t.kind == ThingKind::Item { reg.item(t.key).map(items::silhouette).unwrap_or(items::Sil::Lump) } else { items::Sil::Lump };
        let (q, s) = items::icon_pose(t.kind, sil);
        let a = out.len();
        let mut b = Builder::new(out, cap, Xf::ID, 1.0);
        b.at_s(Vec3::ZERO, q, s, |b| items::thing(b, reg, t, sil, entities::hash(t.key.stable_hash() as u32)));
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &out[a..] { let r = glam::Mat3::from_quat(Quat::from_array(p.quat)); let h = Vec3::from(p.half); let e = r.x_axis.abs() * h.x + r.y_axis.abs() * h.y + r.z_axis.abs() * h.z; let c = Vec3::from(p.pos); lo = lo.min(c - e); hi = hi.max(c + e); }
        if hi.x <= lo.x { return; }
        let size = (hi - lo).truncate().max_element().max(0.05); let k = (1.06 / size).min(2.6); let mid = (lo + hi) * 0.5;
        for p in &mut out[a..] { p.pos = ((Vec3::from(p.pos) - Vec3::new(mid.x, mid.y, 0.0)) * k).into(); p.half = (Vec3::from(p.half) * k).into(); }
    }
    /// Render queued icons into the atlas. Call once per frame before the UI is drawn.
    pub fn update(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, reg: &Registry) {
        self.frame = self.frame.wrapping_add(1);
        if self.pending.is_empty() { return; }
        self.parts.clear(); self.ranges.clear();
        let n = self.pending.len().min(ICONS_PER_FRAME);
        for t in self.pending.drain(..n) {
            let Some(slot) = self.slots.get_mut(&t) else { continue };
            slot.queued = false; slot.ver = self.ver; slot.ready = true;
            let a = self.parts.len(); Self::model(&mut self.parts, PART_CAP, reg, t);
            self.ranges.push((slot.cell, a as u32, self.parts.len() as u32));
        }
        self.batch.upload(queue, &self.parts);
        for &(cell, a, b) in &self.ranges {
            { let mut rp = self.scratch.pass(enc); self.gpu.draw(&mut rp, &self.scene, &self.batch, a..b, true); }
            self.scratch.copy_to(enc, &self.texture, (cell as u32 % ICON_COLS) * ICON_PX, (cell as u32 / ICON_COLS) * ICON_PX);
            self.rendered += 1;
        }
    }
    pub fn pending(&self) -> usize { self.pending.len() }
    pub fn gpu_bytes(&self) -> u64 { (ICON_ATLAS_PX * ICON_ATLAS_PX * 4) as u64 + (ICON_PX * ICON_PX * 4 * 9) as u64 + (PART_CAP * 64) as u64 }
}

/// Live person previews (`Draw::Person`): up to `PREVIEW_CELLS` a frame, each redrawn every frame it is requested.
pub struct Previews { pub texture: wgpu::Texture, pub view: wgpu::TextureView, scratch: Scratch, gpu: PartGpu, scenes: Vec<PartView>, batch: PartBatch, parts: Vec<PartInst>, ranges: Vec<(u32, u32, f32)>, empty: Registry }
impl Previews {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let (texture, view) = tex(device, "person previews", PREVIEW_W * PREVIEW_COLS, PREVIEW_H * 2, FORMAT, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
        let gpu = PartGpu::new(device, queue, FORMAT, DEPTH, DEPTH, 4, true);
        let scenes = (0..PREVIEW_CELLS).map(|_| gpu.view(device)).collect(); let batch = gpu.batch(device, PART_CAP);
        Previews { texture, view, scratch: Scratch::new(device, PREVIEW_W, PREVIEW_H), gpu, scenes, batch, parts: Vec::with_capacity(PART_CAP), ranges: Vec::with_capacity(PREVIEW_CELLS), empty: Registry::default() }
    }
    pub fn begin(&mut self) { self.parts.clear(); self.ranges.clear(); }
    /// Queue a preview for this frame; returns its atlas uv, or None when all cells are taken.
    pub fn request(&mut self, look: &Appearance, yaw: f32, time: f32) -> Option<[f32; 4]> {
        let i = self.ranges.len(); if i >= PREVIEW_CELLS { return None; }
        let a = self.parts.len();
        let h = person::height(look);
        let mut b = Builder::new(&mut self.parts, PART_CAP, Xf::new(Quat::from_rotation_y(yaw), Vec3::ZERO), 1.0);
        person::person(&mut b, look, &Pose::still(7, time), None, &self.empty);
        self.ranges.push((a as u32, self.parts.len() as u32, h));
        let (cx, cy) = ((i as u32 % PREVIEW_COLS) as f32, (i as u32 / PREVIEW_COLS) as f32);
        Some([cx / PREVIEW_COLS as f32, cy * 0.5, (cx + 1.0) / PREVIEW_COLS as f32, (cy + 1.0) * 0.5])
    }
    pub fn update(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, time: f32) {
        if self.ranges.is_empty() { return; }
        self.batch.upload(queue, &self.parts);
        for (i, &(a, b, h)) in self.ranges.iter().enumerate() {
            // frame the whole figure with room for a hat; taller people fill more of the cell
            let half_h = 0.98; let half_w = half_h * PREVIEW_W as f32 / PREVIEW_H as f32; let mid = 0.9 + (h - 1.58) * 0.35;
            let vp = entities::ortho(half_w, half_h, 0.1, 20.0) * entities::look_at(Vec3::new(0.0, mid + 0.35, 6.0), Vec3::new(0.0, mid, 0.0), Vec3::Y);
            self.scenes[i].set(queue, &SceneParams::studio(vp, Vec3::X, Vec3::Y, time, PREVIEW_H as f32));
            { let mut rp = self.scratch.pass(enc); self.gpu.draw(&mut rp, &self.scenes[i], &self.batch, a..b, true); }
            self.scratch.copy_to(enc, &self.texture, (i as u32 % PREVIEW_COLS) * PREVIEW_W, (i as u32 / PREVIEW_COLS) * PREVIEW_H);
        }
    }
    pub fn gpu_bytes(&self) -> u64 { (PREVIEW_W * PREVIEW_COLS * PREVIEW_H * 2 * 4) as u64 + (PREVIEW_W * PREVIEW_H * 4 * 9) as u64 }
}
/// View-projection used by callers that render a thing themselves in the icon framing (tests, tools).
pub fn icon_view_proj() -> Mat4 { entities::ortho(0.62, 0.62, 0.1, 20.0) * entities::look_at(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO, Vec3::Y) }
