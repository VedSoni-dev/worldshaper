//! Draws a `ws_ui::DrawList`: every `Draw` variant becomes one 128-byte instance of a single pipeline, in painter's order.
//! Clipping, rotation and the current `Draw::Transform` are per instance, so the whole interface is one draw call
//! (plus one per run of a different image). The Valley materials (docs/build/ui-materials.md) are procedural in `ui.wgsl`.
use crate::entities::{buffer, BubbleText};
use crate::icons::{IconAtlas, Previews, PREVIEW_H, PREVIEW_W};
use bytemuck::{Pod, Zeroable};
use rustc_hash::FxHashMap;
use ws_types::Registry;
use ws_ui::{Draw, Fonts, Rect, TextStyle, ATLAS};

pub const KIND_BOX: u32 = 0; pub const KIND_SHADOW: u32 = 1; pub const KIND_GLASS: u32 = 2; pub const KIND_GLYPH: u32 = 3; pub const KIND_GLYPH2: u32 = 4; pub const KIND_ICON: u32 = 5; pub const KIND_IMAGE: u32 = 6; pub const KIND_PERSON: u32 = 7;
pub const KIND_SHEET: u32 = 8; pub const KIND_INK: u32 = 9; pub const KIND_BLOT: u32 = 10; pub const KIND_SEAL: u32 = 11; pub const KIND_VIGNETTE: u32 = 12;
const START_CAP: usize = 8192;

#[repr(C)] #[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct UiInst { /** centre, drawn half size (px) */ pub rect: [f32; 4], pub clip: [f32; 4], /** uv, or per-kind data */ pub a: [f32; 4], pub params: [f32; 4], pub b: [f32; 4], /** transform m0..m3 */ pub xf0: [f32; 4], /** m4, m5 (px), cos and sin of the item's own turn */ pub xf1: [f32; 4], pub fill: u32, /** second colour, or the seed */ pub fill2: u32, pub border: u32, pub kind: u32 }
#[inline] fn col(c: [u8; 4]) -> u32 { u32::from_le_bytes(c) }

struct Image { view: wgpu::TextureView, bind: wgpu::BindGroup, bytes: u64 }

pub struct UiPass {
    pipeline: wgpu::RenderPipeline, layout0: wgpu::BindGroupLayout, layout1: wgpu::BindGroupLayout, uniform: wgpu::Buffer, sampler: wgpu::Sampler, bind0: Option<wgpu::BindGroup>,
    atlas: [wgpu::Texture; 2], atlas_view: [wgpu::TextureView; 2], atlas_loaded: [bool; 2], backdrop: wgpu::TextureView, white: Image, images: FxHashMap<u64, Image>,
    pub icons: IconAtlas, pub previews: Previews,
    inst: Vec<UiInst>, runs: Vec<(u32, u32, u64)>, buf: wgpu::Buffer, cap: usize, glass: bool, target_srgb: bool, time: f32, scale: f32, xf: [f32; 6], /** instances and draw calls of the last `finish` */ pub stats: (u32, u32),
}
impl UiPass {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui"), source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()) });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let layout0 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("ui"), entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            tex_entry(2), tex_entry(3), tex_entry(4), tex_entry(5), tex_entry(6)] });
        let layout1 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("ui image"), entries: &[tex_entry(0)] });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ui"), bind_group_layouts: &[Some(&layout0), Some(&layout1)], immediate_size: 0 });
        const ATTR: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Uint32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some("ui"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 128, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTR })] },
            primitive: wgpu::PrimitiveState::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: target, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("ui"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let mk = |label: &str, w: u32, h: u32, format| { let t = device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None }); let v = t.create_view(&Default::default()); (t, v) };
        let (a0, v0) = mk("glyph atlas", ATLAS as u32, ATLAS as u32, wgpu::TextureFormat::R8Unorm); let (a1, v1) = mk("bubble glyph atlas", ATLAS as u32, ATLAS as u32, wgpu::TextureFormat::R8Unorm);
        let (wt, wv) = mk("ui white", 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb);
        queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &wt, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &[40, 40, 44, 255], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        let white_bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ui white"), layout: &layout1, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&wv) }] });
        let backdrop = wt.create_view(&Default::default());
        let uniform = buffer(device, "ui", 32, wgpu::BufferUsages::UNIFORM);
        let buf = buffer(device, "ui instances", (START_CAP * 128) as u64, wgpu::BufferUsages::VERTEX);
        let mut s = UiPass { pipeline, layout0, layout1, uniform, sampler, bind0: None, atlas: [a0, a1], atlas_view: [v0, v1], atlas_loaded: [false; 2], backdrop, white: Image { view: wv, bind: white_bind, bytes: 4 }, images: FxHashMap::default(),
            icons: IconAtlas::new(device, queue), previews: Previews::new(device, queue), inst: Vec::with_capacity(START_CAP), runs: Vec::with_capacity(32), buf, cap: START_CAP, glass: false, target_srgb: target.has_srgb_suffix(), time: 0.0, scale: 1.0, xf: ws_ui::IDENTITY, stats: (0, 0) };
        s.rebind(device); s
    }
    fn rebind(&mut self, device: &wgpu::Device) {
        fn t(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> { wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) } }
        self.bind0 = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ui"), layout: &self.layout0, entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            t(2, &self.atlas_view[0]), t(3, &self.atlas_view[1]), t(4, &self.icons.view), t(5, &self.previews.view), t(6, &self.backdrop)] }));
    }
    /// The blurred, tonemapped scene that glass panels show. Call again whenever that view is recreated.
    pub fn set_backdrop(&mut self, device: &wgpu::Device, view: &wgpu::TextureView) { self.backdrop = view.clone(); self.rebind(device); }
    /// `Renderer::image`: upload or replace an RGBA8 (sRGB, straight alpha) picture for `Draw::Image`.
    pub fn image(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: u64, w: u32, h: u32, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize { self.images.remove(&id); return; }
        let tex = device.create_texture(&wgpu::TextureDescriptor { label: Some("ui image"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &rgba[..(w * h * 4) as usize], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let view = tex.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ui image"), layout: &self.layout1, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }] });
        self.images.insert(id, Image { view, bind, bytes: (w * h * 4) as u64 });
    }
    pub fn has_image(&self, id: u64) -> bool { self.images.contains_key(&id) }
    /// Upload glyph coverage. `which` 0 = the interface atlas (`FrameInput::atlas`), 1 = the speech bubble atlas. `dirty` = rows changed.
    pub fn upload_atlas(&mut self, queue: &wgpu::Queue, which: usize, atlas: &[u8], dirty: Option<(u32, u32)>) {
        if atlas.len() < ATLAS * ATLAS || which > 1 { return; }
        let (a, b) = if !self.atlas_loaded[which] { (0, ATLAS as u32) } else { match dirty { Some((a, b)) => (a.min(ATLAS as u32), b.min(ATLAS as u32)), None => return } };
        if b <= a { return; }
        self.atlas_loaded[which] = true;
        queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &self.atlas[which], mip_level: 0, origin: wgpu::Origin3d { x: 0, y: a, z: 0 }, aspect: wgpu::TextureAspect::All }, &atlas[a as usize * ATLAS..b as usize * ATLAS],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS as u32), rows_per_image: Some(b - a) }, wgpu::Extent3d { width: ATLAS as u32, height: b - a, depth_or_array_layers: 1 });
    }
    /// Start a frame's list.
    pub fn begin(&mut self, time: f32) { self.inst.clear(); self.runs.clear(); self.glass = false; self.time = time; self.xf = ws_ui::IDENTITY; self.previews.begin(); }
    /// True when a glass panel is in the list (the backdrop blur is only made on demand).
    pub fn wants_blur(&self) -> bool { self.glass }
    fn push(&mut self, i: UiInst, image: u64) {
        let n = self.inst.len() as u32;
        match self.runs.last_mut() { Some(r) if r.2 == image || (i.kind != KIND_IMAGE) => r.1 = n + 1, _ => self.runs.push((n, n + 1, image)) }
        self.inst.push(i);
    }
    /// Append draws. `scale` = device px per canvas pt. `bubble` = glyphs refer to atlas 1. The transform starts as identity.
    pub fn add(&mut self, items: &[Draw], scale: f32, bubble: bool) {
        let s = if scale > 0.0 { scale } else { 1.0 };
        self.scale = s; self.xf = ws_ui::IDENTITY;
        let cl = |r: &Rect| [r.x * s, r.y * s, (r.x + r.w) * s, (r.y + r.h) * s];
        let glyph_kind = if bubble { KIND_GLYPH2 } else { KIND_GLYPH };
        for d in items {
            let m = self.xf; let plain = m == ws_ui::IDENTITY;
            // centre + half size in px, the item's own turn, under the current transform
            let base = |r: &Rect, pad: f32, rot: f32, clip: &Rect, kind: u32| UiInst { rect: [(r.x + r.w * 0.5) * s, (r.y + r.h * 0.5) * s, (r.w * 0.5 + pad) * s, (r.h * 0.5 + pad) * s], clip: cl(clip), a: [0.0; 4], params: [0.0; 4], b: [0.0; 4],
                xf0: [m[0], m[1], m[2], m[3]], xf1: [m[4] * s, m[5] * s, rot.cos(), rot.sin()], fill: 0xFFFF_FFFF, fill2: 0, border: 0, kind };
            match d {
                Draw::Transform { m } => self.xf = *m,
                Draw::Box { r, radius, fill, fill2, border, border_w, clip } => { if r.w <= 0.0 || r.h <= 0.0 || (fill[3] == 0 && fill2[3] == 0 && (border[3] == 0 || *border_w <= 0.0)) { continue; }
                    self.push(UiInst { params: [radius * s, (border_w * s).max(if *border_w > 0.0 { 1.0 } else { 0.0 }), 0.0, 0.0], fill: col(*fill), fill2: col(*fill2), border: col(*border), ..base(r, 0.0, 0.0, clip, KIND_BOX) }, 0) }
                Draw::Shadow { r, radius, blur, color, clip } => { if color[3] == 0 { continue; } self.push(UiInst { a: [r.w * 0.5 * s, r.h * 0.5 * s, 0.0, 0.0], params: [radius * s, 0.0, blur * s, 0.0], fill: col(*color), ..base(r, blur * 1.6 + 1.0, 0.0, clip, KIND_SHADOW) }, 0) }
                Draw::Glass { r, radius, tint, clip } => { self.glass = true; self.push(UiInst { params: [radius * s, 0.0, 0.0, 0.0], fill: col(*tint), ..base(r, 0.0, 0.0, clip, KIND_GLASS) }, 0) }
                Draw::Glyph { r, uv, color, clip } | Draw::Mark { r, uv, color, clip, .. } => { if color[3] == 0 { continue; } let k = 1.0 / ATLAS as f32;
                    let rot = if let Draw::Mark { rot, .. } = d { *rot } else { 0.0 };
                    let mut i = UiInst { a: [uv[0] as f32 * k, uv[1] as f32 * k, (uv[0] + uv[2]) as f32 * k, (uv[1] + uv[3]) as f32 * k], fill: col(*color), ..base(r, 0.0, rot, clip, glyph_kind) };
                    // upright glyphs map 1:1 to device pixels: snap so coverage is never resampled
                    if plain && rot == 0.0 && (r.w * s - uv[2] as f32).abs() <= 0.75 && (r.h * s - uv[3] as f32).abs() <= 0.75 { let (w, h) = (uv[2] as f32 * 0.5, uv[3] as f32 * 0.5); i.rect = [(r.x * s).round() + w, (r.y * s).round() + h, w, h]; }
                    self.push(i, 0) }
                Draw::Icon { r, thing, dim, clip } => { if let Some(uv) = self.icons.uv(*thing) { self.push(UiInst { a: uv, params: [0.0, 0.0, 0.0, *dim as u8 as f32], ..base(r, 0.0, 0.0, clip, KIND_ICON) }, 0) } }
                Draw::Image { r, id, radius, clip } => { let id = if self.images.contains_key(id) { *id } else { 0 }; self.push(UiInst { a: [0.0, 0.0, 1.0, 1.0], params: [radius * s, 0.0, 0.0, 0.0], ..base(r, 0.0, 0.0, clip, KIND_IMAGE) }, id) }
                Draw::Person { r, look, yaw, clip } => { if let Some(uv) = self.previews.request(look, *yaw, self.time) {
                    // fit the 5:8 preview cell inside the rect, standing on its bottom edge
                    let ar = PREVIEW_W as f32 / PREVIEW_H as f32; let (w, h) = if r.w / r.h > ar { (r.h * ar, r.h) } else { (r.w, r.w / ar) };
                    let fit = Rect { x: r.x + (r.w - w) * 0.5, y: r.y + r.h - h, w, h };
                    self.push(UiInst { a: uv, ..base(&fit, 0.0, 0.0, &clip.intersect(*r), KIND_PERSON) }, 0) } }
                Draw::Sheet { r, rot, radius, stuff, edge, sides, seed, tint, lift, thick, curl, clip } => { if r.w <= 0.0 || r.h <= 0.0 || tint[3] == 0 { continue; }
                    let pad = lift.max(0.0) * 2.0 + thick.max(0.0) + 8.0 + 4.0 * curl.max(0.0);
                    self.push(UiInst { a: [r.w * 0.5, r.h * 0.5, lift.max(0.0), thick.max(0.0)], params: [radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0), curl.clamp(0.0, 1.0), *stuff as u8 as f32, *edge as u8 as f32], b: [*sides as f32, 0.0, 0.0, 0.0], fill: col(*tint), fill2: *seed, ..base(r, pad, *rot, clip, KIND_SHEET) }, 0) }
                Draw::Ink { a, c, b, width, color, kind, seed, u, ends, clip } => { if color[3] == 0 || *width <= 0.0 { continue; }
                    let (lo, hi) = ([a[0].min(c[0]).min(b[0]), a[1].min(c[1]).min(b[1])], [a[0].max(c[0]).max(b[0]), a[1].max(c[1]).max(b[1])]);
                    let pad = match kind { ws_ui::InkKind::Wet => width * 10.5 + 2.0, ws_ui::InkKind::Thread | ws_ui::InkKind::Stitch | ws_ui::InkKind::Carve => width + 3.0, _ => width * 0.8 + 1.5 };
                    let r = Rect { x: lo[0], y: lo[1], w: hi[0] - lo[0], h: hi[1] - lo[1] }; let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                    let d2 = |p: &[f32; 2], q: &[f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
                    let len = (2.0 * d2(a, b) + d2(a, c) + d2(c, b)) / 3.0;
                    self.push(UiInst { a: [(a[0] - cx) * s, (a[1] - cy) * s, (c[0] - cx) * s, (c[1] - cy) * s], b: [(b[0] - cx) * s, (b[1] - cy) * s, width * s, len * s], params: [*u, *kind as u8 as f32, *ends as f32, 0.0], fill: col(*color), fill2: *seed, ..base(&r, pad, 0.0, clip, KIND_INK) }, 0) }
                Draw::Blot { r, rot, color, soft, seed, add, clip } => { if color[3] == 0 { continue; } let pad = r.w.max(r.h) * 0.14 + 1.0;
                    self.push(UiInst { a: [r.w * 0.5, r.h * 0.5, 0.0, 0.0], params: [*soft, *add as u8 as f32, 0.0, 0.0], fill: col(*color), fill2: *seed, ..base(r, pad, *rot, clip, KIND_BLOT) }, 0) }
                Draw::Seal { c, radius, color, seed, press, clip } => { if color[3] == 0 || *radius <= 0.0 { continue; } let r = Rect { x: c[0] - radius, y: c[1] - radius, w: radius * 2.0, h: radius * 2.0 };
                    self.push(UiInst { a: [*radius, 0.0, 0.0, 0.0], params: [*press, 0.0, 0.0, 0.0], fill: col(*color), fill2: *seed, ..base(&r, radius * 0.3 + 4.0, 0.0, clip, KIND_SEAL) }, 0) }
                Draw::Vignette { r, color, inner, outer, clip } => { if color[3] == 0 { continue; } self.push(UiInst { params: [*inner, *outer, 0.0, 0.0], fill: col(*color), ..base(r, 0.0, 0.0, clip, KIND_VIGNETTE) }, 0) }
            }
        }
    }
    /// Upload the frame's instances. `size` = target size in px.
    pub fn finish(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32)) {
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&[size.0 as f32, size.1 as f32, self.target_srgb as u8 as f32, self.time, self.scale, 0.0, 0.0, 0.0]));
        if self.inst.len() > self.cap { self.cap = self.inst.len().next_power_of_two(); self.buf = buffer(device, "ui instances", (self.cap * 128) as u64, wgpu::BufferUsages::VERTEX); }
        if !self.inst.is_empty() { queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&self.inst)); }
        self.stats = (self.inst.len() as u32, self.runs.len() as u32);
    }
    /// Render icons and person previews asked for by this frame's list. Encode before the pass that calls `draw`.
    pub fn offscreen(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, reg: &Registry) { self.icons.update(queue, enc, reg); self.previews.update(queue, enc, self.time); }
    /// Record the draws. Does not consume anything: may be called again for a capture.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(b0) = &self.bind0 else { return };
        if self.inst.is_empty() { return; }
        pass.set_pipeline(&self.pipeline); pass.set_bind_group(0, b0, &[]); pass.set_vertex_buffer(0, self.buf.slice(..));
        for &(a, b, image) in &self.runs { pass.set_bind_group(1, &self.images.get(&image).unwrap_or(&self.white).bind, &[]); pass.draw(0..6, a..b); }
    }
    pub fn gpu_bytes(&self) -> u64 { 2 * (ATLAS * ATLAS) as u64 + (self.cap * 128) as u64 + self.images.values().map(|i| i.bytes).sum::<u64>() + self.icons.gpu_bytes() + self.previews.gpu_bytes() }
    /// View of an uploaded image (tests and tools).
    pub fn image_view(&self, id: u64) -> Option<&wgpu::TextureView> { self.images.get(&id).map(|i| &i.view) }
}

/// Speech bubble text through the system fonts of ws-ui, in its own atlas (index 1 of the UI pass).
pub struct FontText { pub fonts: Fonts, line: String, pub style: TextStyle }
impl Default for FontText { fn default() -> Self { Self::new() } }
impl FontText {
    pub fn new() -> Self { FontText { fonts: Fonts::new(), line: String::with_capacity(256), style: TextStyle::Callout } }
    /// Greedy word wrap; calls `f(line, index)` for each line and returns (widest line, line count).
    fn wrap(&mut self, text: &str, max_w: f32, mut f: impl FnMut(&mut Fonts, &str, usize)) -> (f32, usize) {
        let (mut widest, mut n) = (0.0f32, 0usize);
        self.line.clear();
        let mut line = std::mem::take(&mut self.line);
        for word in text.split_whitespace() {
            let keep = line.len();
            if !line.is_empty() { line.push(' '); }
            line.push_str(word);
            if keep > 0 && self.fonts.measure(&line, self.style) > max_w { line.truncate(keep); widest = widest.max(self.fonts.measure(&line, self.style)); f(&mut self.fonts, &line, n); n += 1; line.clear(); line.push_str(word); if n >= 5 { break; } }
        }
        if !line.is_empty() && n < 6 { widest = widest.max(self.fonts.measure(&line, self.style).min(max_w)); f(&mut self.fonts, &line, n); n += 1; }
        line.clear(); self.line = line;
        (widest, n)
    }
}
impl BubbleText for FontText {
    fn measure(&mut self, text: &str, max_w: f32) -> [f32; 2] { let lh = self.fonts.metrics(self.style).line; let (w, n) = self.wrap(text, max_w, |_, _, _| {}); [w.ceil(), n.max(1) as f32 * lh] }
    fn draw(&mut self, text: &str, r: Rect, color: [u8; 4], clip: Rect, out: &mut Vec<Draw>) {
        let st = self.style; let lh = self.fonts.metrics(st).line; let a = self.fonts.quads.len();
        self.wrap(text, r.w + 0.5, |fonts, line, i| { fonts.emit(line, st, r.x, r.y + i as f32 * lh, r.w + 2.0); });
        for q in &self.fonts.quads[a..] { out.push(Draw::Glyph { r: q.r, uv: q.uv, color, clip }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every WGSL file of the extras compiles on the real device; a failure prints the compiler's message.
    #[test] fn shaders_compile() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else { return };
        let Ok((device, _queue)) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) else { return };
        let part = format!("{}{}", include_str!("part.wgsl"), include_str!("part_shadow.wgsl"));
        for (name, src) in [("ui", include_str!("ui.wgsl")), ("particle", include_str!("particle.wgsl")), ("forming", include_str!("forming.wgsl")), ("part + shadow", part.as_str())] {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let _m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(src.into()) });
            if let Some(e) = pollster::block_on(scope.pop()) { panic!("{name}.wgsl: {e}"); }
        }
    }
    #[test] fn instance_is_128_bytes() { assert_eq!(std::mem::size_of::<UiInst>(), 128); }
    #[test] fn wrap_breaks_on_words_and_caps_lines() {
        let mut t = FontText::new(); t.fonts.begin(2.0, 1.0);
        let one = t.measure("Hello", 220.0); let two = t.measure("The moon is a god and the wolves are its teeth, said Tam", 220.0);
        assert!(one[0] > 10.0 && one[0] < 80.0 && one[1] > 10.0); assert!(two[0] <= 220.5 && two[1] >= one[1] * 2.0 && two[1] <= one[1] * 6.0);
        let mut out = Vec::new(); t.draw("Hello there", Rect::new(10.0, 10.0, 200.0, 40.0), [255; 4], Rect::EVERYTHING, &mut out);
        assert_eq!(out.len(), 10);
    }
}
