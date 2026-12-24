//! Everything alive, held, dropped or thrown, drawn as instanced rounded boxes ("parts").
//! Self-contained: owns its pipelines and buffers; the frame graph only calls `build` and `draw*`.
//! Notes for the renderer lead: docs/build/render-entities.md.
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3};
use rustc_hash::FxHashMap;
use std::ops::Range;
use ws_types::*;
use ws_ui::{Draw, Rect};

#[path = "entities/body.rs"] pub mod body;
#[path = "entities/items.rs"] pub mod items;
#[path = "entities/monsters.rs"] pub mod monsters;
#[path = "entities/horror.rs"] pub mod horror;
#[path = "entities/beasts.rs"] pub mod beasts;
#[path = "entities/person.rs"] pub mod person;

/// Hard cap on parts per frame (renderer.md 5).
pub const MAX_PARTS: usize = 16_384;
pub const MAX_BLOBS: usize = 1024;

// ---------- conventions ----------
/// Yaw 0 looks along -Z (north), positive turns right (towards +X). The one place to change if the sim disagrees.
#[inline] pub fn yaw_quat(yaw: f32) -> Quat { Quat::from_rotation_y(std::f32::consts::PI - yaw) }
#[inline] pub fn yaw_forward(yaw: f32) -> Vec3 { Vec3::new(yaw.sin(), 0.0, -yaw.cos()) }

// ---------- instance ----------
/// 64 bytes. Models are built facing +Z, Y up; `quat` turns them into the camera-relative world.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct PartInst {
    /// Centre, relative to the camera.
    pub pos: [f32; 3],
    /// Low 16: taper * 4096 (cross-section scale at the + end of the taper axis). High 16: roundness 0..65535.
    pub tr: u32,
    pub quat: [f32; 4],
    pub half: [f32; 3],
    /// Four signed bytes of decal parameters.
    pub params: u32,
    /// r | g << 8 | b << 16, sRGB. Alpha = blob shadow strength for blobs.
    pub color: u32,
    /// Accent colour; alpha = pattern contrast.
    pub color2: u32,
    pub flags: u32,
    /// sky | block << 8 | emissive << 16 | fade << 24, each 0..255.
    pub light: u32,
}
pub const F_FUR: u32 = 1 << 10; pub const F_UNLIT: u32 = 1 << 11; pub const F_NO_SHADOW: u32 = 1 << 25; pub const F_GLOSS: u32 = 1 << 26;
pub const AX_Y: u8 = 0; pub const AX_Z: u8 = 1; pub const AX_X: u8 = 2;
pub const SH_BOX: u8 = 0; pub const SH_DISC: u8 = 1; pub const SH_EYE: u8 = 2; pub const SH_EYE_IRIS: u8 = 3; pub const SH_ARC: u8 = 4; pub const SH_MOUTH: u8 = 5;
pub const SH_BLUSH: u8 = 6; pub const SH_HEART: u8 = 7; pub const SH_STAR: u8 = 8; pub const SH_RING: u8 = 9; pub const SH_RUNE: u8 = 10; pub const SH_TRI: u8 = 11; pub const SH_LEAF: u8 = 12;

/// 0xRRGGBB -> shader byte order.
#[inline] pub fn rgb(c: u32) -> u32 { ((c >> 16) & 255) | (c & 0xFF00) | ((c & 255) << 16) | 0xFF00_0000 }
/// Blend two 0xRRGGBB colours, t 0..1.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t).round().clamp(0.0, 255.0) as u32) << s };
    f(16) | f(8) | f(0)
}
pub fn lighten(c: u32, t: f32) -> u32 { mix(c, 0xFFF6E8, t) }
pub fn darken(c: u32, t: f32) -> u32 { mix(c, 0x1C1A26, t) }
pub fn mul(c: u32, tint: u32) -> u32 { if tint & 0xFFFFFF == 0 { return c; } let f = |s: u32| ((((c >> s) & 255) * ((tint >> s) & 255)) / 255) << s; f(16) | f(8) | f(0) }
#[inline] pub fn hash(mut x: u32) -> u32 { x ^= x >> 16; x = x.wrapping_mul(0x7FEB_352D); x ^= x >> 15; x = x.wrapping_mul(0x846C_A68B); x ^ (x >> 16) }
#[inline] pub fn hash01(x: u32) -> f32 { (hash(x) >> 8) as f32 / 16_777_216.0 }

// ---------- scene uniform ----------
/// Lighting and camera for one view. Shared by parts, particles and the forming effect.
#[repr(C)] #[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneParams {
    /// Camera-relative (no translation), reverse-Z unless the pipelines were made with `reverse_z = false`.
    pub view_proj: [[f32; 4]; 4],
    /// Towards the key light.
    pub sun_dir: [f32; 4], pub sun_col: [f32; 4], pub sky_col: [f32; 4], pub bounce_col: [f32; 4], pub block_col: [f32; 4],
    /// rgb, a = density per metre.
    pub fog_col: [f32; 4],
    /// xyz, w = time in seconds.
    pub cam_right: [f32; 4],
    /// xyz, w = 1 to tonemap in the shader (LDR sRGB targets: icons, previews, examples).
    pub cam_up: [f32; 4],
    /// night floor, exposure, viewport height px, unused.
    pub misc: [f32; 4],
    /// Render space -> clip of the two sun shadow cascades (only read by pipelines made with shadow maps).
    pub shadow_vp: [[[f32; 4]; 4]; 2],
    /// cascade 0 radius, cascade 1 radius, 1 / shadow texels, 1 = shadows on.
    pub shadow: [f32; 4],
}
impl SceneParams {
    /// Sun, moon and ambient from the sky state (renderer.md 1 and 13).
    pub fn from_sky(view_proj: Mat4, cam_right: Vec3, cam_up: Vec3, sky: &SkyState, time: f32, viewport_h: f32) -> Self {
        let a = sky.time * std::f32::consts::TAU;
        let sun = Vec3::new(a.cos(), a.sin(), 0.28).normalize();
        let day = (sun.y * 4.0 + 0.25).clamp(0.0, 1.0);
        let low = 1.0 - (sun.y.abs() * 3.0).clamp(0.0, 1.0);
        let key = if sun.y > -0.05 { sun } else { -sun };
        let key = Vec3::new(key.x, key.y.max(0.12), key.z).normalize();
        let warm = Vec3::new(1.0, 0.93 - 0.25 * low, 0.80 - 0.45 * low) * (0.80 * day * (1.0 - 0.6 * sky.cloud * sky.weather_strength));
        let moon = Vec3::new(0.30, 0.38, 0.62) * (0.3 * (1.0 - day));
        let sun_col = warm + moon;
        let sky_col = Vec3::new(0.55, 0.68, 0.95) * (0.10 + 0.90 * day) * 0.60;
        let bounce = Vec3::new(0.60, 0.52, 0.42) * (0.08 + 0.92 * day) * 0.62;
        let fog_rgb = if sky.fog_tint & 0xFFFFFF != 0 { srgb(sky.fog_tint) } else { Vec3::new(0.62, 0.74, 0.90) * (0.04 + 0.96 * day) + Vec3::new(0.5, 0.25, 0.1) * low * day };
        let dens = match sky.weather { WeatherKind::Rain => 0.006, WeatherKind::Storm => 0.012, WeatherKind::Fog => 0.02, _ => 0.0022 } * sky.fog.max(0.0) * if sky.underwater { 50.0 } else { 1.0 };
        SceneParams { view_proj: view_proj.to_cols_array_2d(), sun_dir: key.extend(0.0).into(), sun_col: sun_col.extend(1.0).into(), sky_col: sky_col.extend(1.0).into(), bounce_col: bounce.extend(1.0).into(),
            block_col: [1.0, 0.72, 0.42, 1.0], fog_col: fog_rgb.extend(dens).into(), cam_right: cam_right.extend(time).into(), cam_up: cam_up.extend(0.0).into(), misc: [0.03, 1.0, viewport_h, 0.0], shadow_vp: [[[0.0; 4]; 4]; 2], shadow: [0.0; 4] }
    }
    /// Neutral three-quarter light for icons and person previews; tonemapped in the shader.
    pub fn studio(view_proj: Mat4, cam_right: Vec3, cam_up: Vec3, time: f32, viewport_h: f32) -> Self {
        SceneParams { view_proj: view_proj.to_cols_array_2d(), sun_dir: Vec3::new(-0.45, 0.75, 0.55).normalize().extend(0.0).into(), sun_col: [0.70, 0.66, 0.58, 1.0], sky_col: [0.40, 0.45, 0.56, 1.0],
            bounce_col: [0.46, 0.42, 0.38, 1.0], block_col: [1.0, 0.72, 0.42, 1.0], fog_col: [0.0; 4], cam_right: cam_right.extend(time).into(), cam_up: cam_up.extend(1.0).into(), misc: [0.0, 1.0, viewport_h, 0.0], shadow_vp: [[[0.0; 4]; 4]; 2], shadow: [0.0; 4] }
    }
    pub fn tonemapped(mut self) -> Self { self.cam_up[3] = 1.0; self }
}
pub fn srgb(c: u32) -> Vec3 { Vec3::new(((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32).map(|v| (v / 255.0).powf(2.2)) }
/// Reverse-Z infinite perspective, right-handed, looking down -Z.
pub fn perspective(fov_y: f32, aspect: f32, near: f32) -> Mat4 { let f = 1.0 / (fov_y * 0.5).tan(); Mat4::from_cols_array(&[f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, near, 0.0]) }
/// Reverse-Z orthographic.
pub fn ortho(half_w: f32, half_h: f32, near: f32, far: f32) -> Mat4 { let r = 1.0 / (far - near); Mat4::from_cols_array(&[1.0 / half_w, 0.0, 0.0, 0.0, 0.0, 1.0 / half_h, 0.0, 0.0, 0.0, 0.0, r, 0.0, 0.0, 0.0, r * far, 1.0]) }
/// Right-handed view matrix looking from `eye` to `target`.
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 { let f = (target - eye).normalize(); let s = f.cross(up).normalize(); let u = s.cross(f); Mat4::from_cols(s.extend(0.0), u.extend(0.0), (-f).extend(0.0), glam::Vec4::W).transpose() * Mat4::from_translation(-eye) }

// ---------- GPU side ----------
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct MeshVert { corner: [i8; 4], normal: [i8; 4] }
/// Rounded box: 7 normals per octant. Returns (verts, indices, hi range, lo range).
fn rounded_box() -> (Vec<MeshVert>, Vec<u16>, Range<u32>, Range<u32>) {
    const K: [[f32; 3]; 7] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [1., 1., 0.], [0., 1., 1.], [1., 0., 1.], [1., 1., 1.]];
    let mut verts = Vec::with_capacity(56); let mut pos = Vec::with_capacity(56); let mut nrm = Vec::with_capacity(56);
    for o in 0..8 {
        let s = Vec3::new(if o & 1 != 0 { 1.0 } else { -1.0 }, if o & 2 != 0 { 1.0 } else { -1.0 }, if o & 4 != 0 { 1.0 } else { -1.0 });
        for k in K { let n = (Vec3::from(k) * s).normalize(); verts.push(MeshVert { corner: [s.x as i8 * 127, s.y as i8 * 127, s.z as i8 * 127, 0], normal: [(n.x * 127.0).round() as i8, (n.y * 127.0).round() as i8, (n.z * 127.0).round() as i8, 0] }); pos.push(s * 0.5 + n * 0.5); nrm.push(n); }
    }
    let v = |o: usize, k: usize| (o * 7 + k) as u16;
    let mid = |a: usize, b: usize| match (a.min(b), a.max(b)) { (0, 1) => 3, (1, 2) => 4, _ => 5 };
    let tri = |out: &mut Vec<u16>, a: u16, b: u16, c: u16| {
        let (pa, pb, pc) = (pos[a as usize], pos[b as usize], pos[c as usize]);
        let g = (pb - pa).cross(pc - pa); let n = nrm[a as usize] + nrm[b as usize] + nrm[c as usize];
        if g.dot(n) >= 0.0 { out.extend([a, b, c]) } else { out.extend([a, c, b]) }
    };
    let build = |hi: bool| {
        let mut ix = Vec::new();
        for a in 0..3 { let (b, c) = ((a + 1) % 3, (a + 2) % 3); for sa in 0..2usize {
            let o = |sb: usize, sc: usize| (sa << a) | (sb << b) | (sc << c);
            let q = [v(o(0, 0), a), v(o(1, 0), a), v(o(1, 1), a), v(o(0, 1), a)];
            tri(&mut ix, q[0], q[1], q[2]); tri(&mut ix, q[0], q[2], q[3]);
        } }
        for o in 0..8usize { for d in 0..3usize { if o & (1 << d) != 0 { continue; } let o2 = o | (1 << d); let (b, c) = ((d + 1) % 3, (d + 2) % 3);
            if hi { let m = mid(b, c);
                for (p, q) in [(b, m), (m, c)] { tri(&mut ix, v(o, p), v(o, q), v(o2, q)); tri(&mut ix, v(o, p), v(o2, q), v(o2, p)); }
            } else { tri(&mut ix, v(o, b), v(o, c), v(o2, c)); tri(&mut ix, v(o, b), v(o2, c), v(o2, b)); }
        } }
        for o in 0..8usize {
            if hi { for (p, q) in [(0, 3), (3, 1), (1, 4), (4, 2), (2, 5), (5, 0)] { tri(&mut ix, v(o, 6), v(o, p), v(o, q)); } } else { tri(&mut ix, v(o, 0), v(o, 1), v(o, 2)); }
        }
        ix
    };
    let mut ix = build(true); let hi = 0..ix.len() as u32; let lo_ix = build(false); let lo = ix.len() as u32..(ix.len() + lo_ix.len()) as u32; ix.extend(lo_ix);
    (verts, ix, hi, lo)
}

/// Pipelines and mesh for one target configuration.
pub struct PartGpu { pipeline: wgpu::RenderPipeline, shadow: wgpu::RenderPipeline, blob: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout, vbuf: wgpu::Buffer, ibuf: wgpu::Buffer, hi: Range<u32>, lo: Range<u32>, maps: Option<wgpu::BindGroup> }
const NO_SHADOW_WGSL: &str = "fn sun_shadow(rel: vec3<f32>, n: vec3<f32>) -> f32 { return 1.0; }\n";
/// One camera + lighting set (main view, shadow cascade, first-person hand, icon, preview).
pub struct PartView { buf: wgpu::Buffer, pub bind: wgpu::BindGroup }
/// A GPU instance buffer.
pub struct PartBatch { buf: wgpu::Buffer, cap: u32, pub len: u32 }

pub(crate) fn scene_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("scene"), entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] })
}
pub(crate) fn depth_state(format: wgpu::TextureFormat, write: bool, reverse_z: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState { format, depth_write_enabled: Some(write), depth_compare: Some(if reverse_z { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual }), stencil: Default::default(), bias: Default::default() }
}
pub(crate) fn buffer(device: &wgpu::Device, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}
const ALPHA_OVER: wgpu::BlendState = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add } };

impl PartGpu {
    /// `shadow_depth`: format of the shadow cascades (depth only, ordinary 0..1 depth, `LessEqual`).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, color: wgpu::TextureFormat, depth: wgpu::TextureFormat, shadow_depth: wgpu::TextureFormat, samples: u32, reverse_z: bool) -> Self { Self::with_shadows(device, queue, color, depth, shadow_depth, samples, reverse_z, None) }
    /// `maps` = the renderer's sun shadow cascades (depth 2D array, 2 layers) and its comparison sampler: parts then receive shadows.
    /// Fill `SceneParams::shadow_vp` and `shadow` on every view drawn with `draw`.
    pub fn with_shadows(device: &wgpu::Device, queue: &wgpu::Queue, color: wgpu::TextureFormat, depth: wgpu::TextureFormat, shadow_depth: wgpu::TextureFormat, samples: u32, reverse_z: bool, maps: Option<(&wgpu::TextureView, &wgpu::Sampler)>) -> Self {
        let shader = |tail: &str| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("part"), source: wgpu::ShaderSource::Wgsl(format!("{}{}", include_str!("part.wgsl"), tail).into()) });
        let plain = shader(NO_SHADOW_WGSL);
        let layout = scene_layout(device);
        let pl_plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("part"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let lit = maps.map(|(view, sampler)| {
            let l1 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("part shadow maps"), entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None }] });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("part shadow maps"), layout: &l1, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }] });
            (shader(include_str!("part_shadow.wgsl")), device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("part lit"), bind_group_layouts: &[Some(&layout), Some(&l1)], immediate_size: 0 }), bind)
        });
        const INST: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x4, 3 => Float32x3, 4 => Uint32, 5 => Uint32x4];
        const MESH: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![6 => Snorm8x4, 7 => Snorm8x4];
        let buffers = [Some(wgpu::VertexBufferLayout { array_stride: 64, step_mode: wgpu::VertexStepMode::Instance, attributes: &INST }), Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &MESH })];
        let make = |module: &wgpu::ShaderModule, pl: &wgpu::PipelineLayout, label: &str, vs: &str, fs: Option<&str>, fmt: Option<wgpu::TextureFormat>, dfmt: wgpu::TextureFormat, write: bool, blend: wgpu::BlendState, samples: u32, cull: Option<wgpu::Face>, bias: i32, rev: bool| {
            let targets = [fmt.map(|format| wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })];
            let mut ds = depth_state(dfmt, write, rev); ds.bias = wgpu::DepthBiasState { constant: bias, slope_scale: bias as f32, clamp: 0.0 };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(label), layout: Some(pl),
                vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() }, depth_stencil: Some(ds), multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module, entry_point: Some(f), compilation_options: Default::default(), targets: if fmt.is_some() { &targets } else { &[] } }), multiview_mask: None, cache: None })
        };
        let (m_main, pl_main) = match &lit { Some((m, pl, _)) => (m, pl), None => (&plain, &pl_plain) };
        let pipeline = make(m_main, pl_main, "part", "vs", Some("fs"), Some(color), depth, true, ALPHA_OVER, samples, Some(wgpu::Face::Back), 0, reverse_z);
        let shadow = make(&plain, &pl_plain, "part shadow", "vs_shadow", None, None, shadow_depth, true, ALPHA_OVER, 1, None, 2, false);
        let blob = make(&plain, &pl_plain, "part blob", "vs", Some("fs_blob"), Some(color), depth, false, wgpu::BlendState::ALPHA_BLENDING, samples, Some(wgpu::Face::Back), 0, reverse_z);
        let (verts, ix, hi, lo) = rounded_box();
        let vbuf = buffer(device, "part mesh", (verts.len() * 8) as u64, wgpu::BufferUsages::VERTEX);
        let ibuf = buffer(device, "part index", (ix.len() * 2) as u64, wgpu::BufferUsages::INDEX);
        queue.write_buffer(&vbuf, 0, bytemuck::cast_slice(&verts)); queue.write_buffer(&ibuf, 0, bytemuck::cast_slice(&ix));
        PartGpu { pipeline, shadow, blob, layout, vbuf, ibuf, hi, lo, maps: lit.map(|l| l.2) }
    }
    pub fn view(&self, device: &wgpu::Device) -> PartView {
        let buf = buffer(device, "scene", std::mem::size_of::<SceneParams>() as u64, wgpu::BufferUsages::UNIFORM);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene"), layout: &self.layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
        PartView { buf, bind }
    }
    pub fn batch(&self, device: &wgpu::Device, cap: usize) -> PartBatch { PartBatch { buf: buffer(device, "parts", (cap * 64) as u64, wgpu::BufferUsages::VERTEX), cap: cap as u32, len: 0 } }
    fn bind(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView, batch: &PartBatch) {
        pass.set_bind_group(0, &view.bind, &[]); pass.set_vertex_buffer(0, batch.buf.slice(..)); pass.set_vertex_buffer(1, self.vbuf.slice(..)); pass.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint16);
    }
    /// Opaque pass. `range` = instances of the batch; `hi` = smooth 108-triangle box, else the 44-triangle one.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView, batch: &PartBatch, range: Range<u32>, hi: bool) {
        if range.is_empty() { return; }
        pass.set_pipeline(&self.pipeline); self.bind(pass, view, batch); if let Some(m) = &self.maps { pass.set_bind_group(1, m, &[]); }
        pass.draw_indexed(if hi { self.hi.clone() } else { self.lo.clone() }, 0, range);
    }
    /// Depth-only, into a shadow cascade. `view` holds the light's view-projection.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView, batch: &PartBatch, range: Range<u32>) {
        if range.is_empty() { return; }
        pass.set_pipeline(&self.shadow); self.bind(pass, view, batch); pass.draw_indexed(self.lo.clone(), 0, range);
    }
    /// Soft contact shadows; draw after opaque geometry in the same colour + depth pass.
    pub fn draw_blobs(&self, pass: &mut wgpu::RenderPass<'_>, view: &PartView, batch: &PartBatch, range: Range<u32>) {
        if range.is_empty() { return; }
        pass.set_pipeline(&self.blob); self.bind(pass, view, batch); pass.draw_indexed(self.lo.clone(), 0, range);
    }
}
/// A scene uniform usable with every pipeline of this crate that takes a `PartView`.
pub fn scene_view(device: &wgpu::Device) -> PartView {
    let buf = buffer(device, "scene", std::mem::size_of::<SceneParams>() as u64, wgpu::BufferUsages::UNIFORM);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene"), layout: &scene_layout(device), entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
    PartView { buf, bind }
}
impl PartView { pub fn set(&self, queue: &wgpu::Queue, s: &SceneParams) { queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(s)); } }
impl PartBatch {
    /// Copies as many parts as fit; never reallocates.
    pub fn upload(&mut self, queue: &wgpu::Queue, parts: &[PartInst]) { let n = parts.len().min(self.cap as usize); self.len = n as u32; if n > 0 { queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&parts[..n])); } }
}

// ---------- model building ----------
#[derive(Clone, Copy, Debug)] pub struct Xf { pub q: Quat, pub t: Vec3, pub s: f32 }
impl Xf { pub const ID: Xf = Xf { q: Quat::IDENTITY, t: Vec3::ZERO, s: 1.0 }; #[inline] pub fn new(q: Quat, t: Vec3) -> Xf { Xf { q, t, s: 1.0 } } #[inline] pub fn then(self, o: Xf) -> Xf { Xf { q: self.q * o.q, t: self.t + self.q * (o.t * self.s), s: self.s * o.s } } }
#[inline] pub fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
#[inline] pub fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
#[inline] pub fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }
#[inline] pub fn v3(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }

/// One box, in the frame of the current transform.
#[derive(Clone, Copy, Debug)]
pub struct P { pub c: Vec3, pub h: Vec3, pub q: Quat, pub col: u32, pub col2: u32, pub round: f32, pub taper: f32, pub flags: u32, pub params: [i8; 4], pub emis: u8, pub contrast: u8, pub detail: bool }
/// Box by centre and full size, colour 0xRRGGBB.
#[inline] pub fn bx(c: [f32; 3], size: [f32; 3], col: u32) -> P { P { c: c.into(), h: Vec3::from(size) * 0.5, q: Quat::IDENTITY, col, col2: col, round: 0.3, taper: 1.0, flags: 0, params: [0; 4], emis: 0, contrast: 0, detail: false } }
/// Flat decal facing +Z: centre, half width, half height.
#[inline] pub fn dc(c: [f32; 3], hw: f32, hh: f32, shape: u8, col: u32) -> P { P { c: c.into(), h: Vec3::new(hw, hh, 0.003), q: Quat::IDENTITY, col, col2: 0xFFFFFF, round: 0.0, taper: 1.0, flags: shape as u32 | F_NO_SHADOW, params: [0; 4], emis: 0, contrast: 0, detail: true } }
impl P {
    #[inline] pub fn r(mut self, round: f32) -> P { self.round = round; self }
    /// Scale of the cross-section at the + end of `axis` (below 1 narrows, above 1 flares).
    #[inline] pub fn tp(mut self, taper: f32, axis: u8) -> P { self.taper = taper; self.flags = (self.flags & !(3 << 8)) | ((axis as u32) << 8); self }
    #[inline] pub fn rot(mut self, q: Quat) -> P { self.q = q; self }
    #[inline] pub fn pat(mut self, p: Pattern, col2: u32, contrast: u8) -> P { self.flags = (self.flags & !(31 << 12)) | ((p as u32 & 31) << 12); self.col2 = col2; self.contrast = contrast; self }
    #[inline] pub fn c2(mut self, col2: u32) -> P { self.col2 = col2; self }
    #[inline] pub fn fl(mut self, f: u32) -> P { self.flags |= f; self }
    #[inline] pub fn em(mut self, e: u8) -> P { self.emis = e; self }
    #[inline] pub fn det(mut self) -> P { self.detail = true; self }
    #[inline] pub fn pr(mut self, a: f32, b: f32, c: f32, d: f32) -> P { let f = |v: f32| (v.clamp(-1.0, 1.0) * 127.0) as i8; self.params = [f(a), f(b), f(c), f(d)]; self }
}

/// Immediate-mode model writer with a small transform stack. Never allocates.
pub struct Builder<'a> {
    pub out: &'a mut Vec<PartInst>, pub cap: usize, st: [Xf; 32], top: usize, base: usize,
    /// Entity frame -> camera-relative world.
    pub root: Xf,
    /// Entity-space scale (size, squash and stretch).
    pub scl: Vec3,
    /// 0 full, 1 no detail parts, 2 no small parts.
    pub lod: u8,
    pub sky: u8, pub block: u8, pub fade: u8, pub flash: u8, pub tint: u32, pub glow: u8,
    /// Parts beyond this count are hidden; the last one pops in (the "assembled out of pieces" look).
    pub reveal: f32,
    /// Extra flags on every part.
    pub flags: u32,
    /// Face rules for the body being built: mouth kind (`BodyDef::mouth`), eye shine 0..1 (darkness), and where the face is
    /// (frame, eye height, face plane z, half eye gap, eye radius), noted by `body::eyes` for the trims that hang off a head.
    pub mouth: u8, pub shine: f32, pub face: Option<(Xf, [f32; 4])>,
    /// The body being built is one of the frightening ones (`body::grim`): `horror.rs` draws its face.
    pub grim: bool,
}
impl<'a> Builder<'a> {
    pub fn new(out: &'a mut Vec<PartInst>, cap: usize, root: Xf, scale: f32) -> Self { let base = out.len(); Builder { out, cap, st: [Xf::ID; 32], top: 0, base, root, scl: Vec3::splat(scale), lod: 0, sky: 255, block: 0, fade: 255, flash: 0, tint: 0, glow: 0, reveal: f32::MAX, flags: 0, mouth: 0, shine: 0.0, face: None, grim: false } }
    pub fn count(&self) -> usize { self.out.len() - self.base }
    /// Run `f` inside a child frame.
    #[inline] pub fn at(&mut self, t: Vec3, q: Quat, f: impl FnOnce(&mut Self)) { self.at_s(t, q, 1.0, f) }
    /// Child frame with its own uniform scale (held things, icons).
    #[inline] pub fn at_s(&mut self, t: Vec3, q: Quat, s: f32, f: impl FnOnce(&mut Self)) { if self.top + 1 >= self.st.len() { return; } self.st[self.top + 1] = self.st[self.top].then(Xf { q, t, s }); self.top += 1; f(self); self.top -= 1; }
    /// Current frame in entity space.
    pub fn frame(&self) -> Xf { self.st[self.top] }
    /// Entity-space point -> camera-relative world.
    pub fn world(&self, p: Vec3) -> Vec3 { let x = self.st[self.top]; self.root.t + self.root.q * ((x.t + x.q * (p * x.s)) * self.scl) }
    pub fn put(&mut self, p: P) {
        if (p.detail && self.lod >= 1) || self.out.len() >= self.cap { return; }
        let uni = self.scl.x == self.scl.y && self.scl.y == self.scl.z;
        let x = self.st[self.top];
        if self.lod >= 2 && p.h.max_element() * self.scl.x * x.s < 0.06 { return; }
        let i = (self.out.len() - self.base) as f32;
        if i >= self.reveal { return; }
        let pop = if i + 1.0 > self.reveal { let k = self.reveal - i; 1.0 + 0.35 * (k * 3.2).sin() * (1.0 - k) - (1.0 - k).powi(3) } else { 1.0 };
        let qe = x.q * p.q;
        let pos = self.root.t + self.root.q * ((x.t + x.q * (p.c * x.s)) * self.scl);
        let q = (self.root.q * qe).normalize();
        let s = self.scl;
        let half = if uni { p.h * s.x } else { Vec3::new(((qe * Vec3::X) * s).length(), ((qe * Vec3::Y) * s).length(), ((qe * Vec3::Z) * s).length()) * p.h } * (pop.max(0.0) * x.s);
        let emis = p.emis.max(if p.emis > 0 { self.glow } else { 0 });
        self.out.push(PartInst { pos: pos.into(), tr: ((p.taper.clamp(0.0, 15.9) * 4096.0) as u32) | (((p.round.clamp(0.0, 1.0) * 65535.0) as u32) << 16), quat: q.into(), half: half.into(), params: u32::from_le_bytes(p.params.map(|v| v as u8)),
            color: rgb(mul(p.col, self.tint)), color2: (rgb(mul(p.col2, self.tint)) & 0xFF_FFFF) | ((p.contrast as u32 * 255 / 100).min(255) << 24), flags: p.flags | self.flags | ((self.flash as u32) << 17),
            light: self.sky as u32 | (self.block as u32) << 8 | (emis as u32) << 16 | (self.fade as u32) << 24 });
    }
}

// ---------- animation ----------
pub const ANIMS: usize = 13;
/// Everything a body builder needs to pose itself this frame.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Seconds, offset per entity so a herd never moves in sync.
    pub t: f32,
    /// Gait cycle in radians.
    pub phase: f32,
    /// 0 standing .. 1 full run.
    pub stride: f32,
    /// Smoothed weight of each `Anim`.
    pub w: [f32; ANIMS],
    pub mood: Mood, pub mood_k: f32,
    /// 0 open .. 1 closed.
    pub blink: f32,
    pub head_pitch: f32, pub head_yaw: f32, pub seed: u32,
    /// A move being telegraphed or just released (`RenderEvent::Telegraph`), and how dark it is around the body.
    pub mv: monsters::Tell,
    /// Weapon arm and off arm of a person when something drives them (a weapon string, a gesture): shoulder pitch, spread, elbow, weight 0..1.
    pub arm: [f32; 4], pub off: [f32; 4],
    /// Strike pulse set by a weapon string: -0.3 rearing back .. 1 at contact. Below -1 = none, the old pulse runs.
    pub atk: f32,
}
impl Pose {
    #[inline] pub fn a(&self, a: Anim) -> f32 { self.w[a as usize] }
    #[inline] pub fn m(&self, m: Mood) -> f32 { if self.mood == m { self.mood_k } else { 0.0 } }
    /// Standing still, eyes open: icons and previews.
    pub fn still(seed: u32, t: f32) -> Pose { let mut w = [0.0; ANIMS]; w[0] = 1.0; Pose { mv: monsters::Tell::default(), t, phase: 0.0, stride: 0.0, w, mood: Mood::Content, mood_k: 0.0, blink: 0.0, head_pitch: 0.0, head_yaw: 0.0, seed, arm: [0.0; 4], off: [0.0; 4], atk: -9.0 } }
    pub fn with(mut self, a: Anim) -> Pose { self.w = [0.0; ANIMS]; self.w[a as usize] = 1.0; if matches!(a, Anim::Walk | Anim::Run | Anim::Swim | Anim::Fly) { self.stride = if a == Anim::Walk { 0.55 } else { 1.0 }; } self }
    pub fn feel(mut self, m: Mood, k: f32) -> Pose { self.mood = m; self.mood_k = k; self }
    /// Attack pulse 0..1: quick strike, slow recover.
    pub fn strike(&self) -> f32 { if self.atk > -1.0 { return self.atk; } let c = (self.t * 2.6).fract(); (if c < 0.18 { c / 0.18 } else { 1.0 - (c - 0.18) / 0.82 }).powi(2) * self.a(Anim::Attack) }
    pub fn breath(&self) -> f32 { (self.t * (1.9 - 0.8 * self.a(Anim::Sleep))).sin() }
}
/// Expression, derived from pose and mood. Shared by people and creatures so that every face reads the same way.
#[derive(Clone, Copy, Debug, Default)]
pub struct Face { /** 0 open .. 1 shut */ pub lid: f32, /** + = angry slant, - = sad */ pub tilt: f32, pub smile: f32, /** mouth open 0..1 */ pub open: f32, pub look: Vec2, /** 0 eyes drawn, 1 sleeping arc, 2 happy arc */ pub closed: u8, /** eye scale */ pub wide: f32 }
pub fn face(p: &Pose) -> Face {
    let (joy, anger, fear, sorrow, awe, disgust, cur) = (p.m(Mood::Joy), p.m(Mood::Anger), p.m(Mood::Fear), p.m(Mood::Sorrow), p.m(Mood::Awe), p.m(Mood::Disgust), p.m(Mood::Curiosity));
    let asleep = p.a(Anim::Sleep).max(p.a(Anim::Dead));
    let talk = p.a(Anim::Talk) * (0.5 + 0.5 * (p.t * 11.0).sin() * (p.t * 3.7).sin().abs());
    let eat = p.a(Anim::Eat) * (0.5 + 0.5 * (p.t * 9.0).sin());
    let lid = p.blink.max(0.35 * sorrow).max(0.3 * disgust).max(0.25 * anger);
    let closed = if asleep > 0.5 { 1 } else if joy > 0.6 || (p.blink > 0.6) { if joy > 0.6 { 2 } else { 1 } } else { 0 };
    let drift = Vec2::new((p.t * 0.43 + p.seed as f32).sin() * (p.t * 0.17).cos(), (p.t * 0.31).sin() * 0.4) * 0.5;
    Face { lid, tilt: 0.55 * anger - 0.45 * sorrow - 0.2 * fear, smile: (0.45 + 0.55 * joy - 1.2 * sorrow - 1.0 * anger - 0.9 * disgust - 0.6 * fear).clamp(-1.0, 1.0) * (1.0 - 0.7 * asleep),
        open: talk.max(eat).max(0.8 * awe).max(0.7 * fear).max(p.strike()).max(0.5 * joy), look: drift * (1.0 - fear) + Vec2::new(p.head_yaw * 0.6, 0.3 * awe + 0.15 * cur), closed, wide: 1.0 + 0.18 * fear + 0.14 * awe + 0.08 * cur }
}

#[derive(Clone, Copy)]
struct St { seen: u32, born: f32, phase: f32, w: [f32; ANIMS], blink_at: f32, squash: f32, squash_v: f32, mood_k: f32, vy: f32, turn: f32, hurt: u8, assemble: f32, top: Vec3, sky: f32, blk: f32, head: f32,
    /** feet, yaw and height as last drawn */ at: Vec3, yaw: f32, tall: f32, /** its parts in `Entities::parts` last frame */ n0: u32, n1: u32, fx: Feel }
impl St {
    fn new(time: f32, pos: Vec3, w: [f32; ANIMS], phase: f32, blink_at: f32, sky: u8, blk: u8) -> St {
        St { seen: 0, born: time, phase, w, blink_at, squash: 0.0, squash_v: 0.0, mood_k: 0.0, vy: 0.0, turn: 0.0, hurt: 255, assemble: -1.0, top: pos, sky: sky as f32 * 17.0, blk: blk as f32 * 17.0, head: 0.0, at: pos, yaw: 0.0, tall: 1.0, n0: 0, n1: 0, fx: FEEL }
    }
}
/// Presentation-only reaction to blows: hit-stop, recoil, stagger, the running weapon string. The sim knows none of it.
#[derive(Clone, Copy)]
struct Feel { /** frozen until then */ stop_until: f32, held: bool, hold: Vec3, /** offset still to make up after a freeze */ catch: Vec3, catch_t: f32, /** seconds this entity's own clock has lost to freezes */ pause: f32,
    dir: Vec3, power: f32, lean: f32, lean_v: f32, sw_t0: f32, sw_class: u8, sw_step: u8, /** hidden until then: it broke into pieces */ gone_until: f32, gone_at: f32 }
const FEEL: Feel = Feel { stop_until: -1.0, held: false, hold: Vec3::ZERO, catch: Vec3::ZERO, catch_t: -9.0, pause: 0.0, dir: Vec3::X, power: 0.0, lean: 0.0, lean_v: 0.0, sw_t0: -9.0, sw_class: 0, sw_step: 0, gone_until: -1.0, gone_at: -9.0 };
/// A body caught at the moment it was struck down: its parts, world space, ready to fly apart.
#[derive(Clone, Copy, Debug)]
pub struct Shatter { pub start: u32, pub len: u32, pub origin: Vec3, pub dir: Vec3, pub power: f32, /** the pieces hang still until then (hit-stop) */ pub release: f32, pub tall: f32 }
/// A blow the hand or body has started, for whoever draws the stroke in the air.
#[derive(Clone, Copy, Debug)]
pub struct SwingOut { pub by: EntityId, pub class: u8, pub step: u8, pub first_person: bool, pub held: Thing }

/// What the frame graph passes in each frame.
pub struct EntityFrame<'a> {
    pub snap: &'a Snapshot, /** 0..1 between prev and pos */ pub alpha: f32, /** camera world position */ pub cam: Vec3, pub time: f32, pub dt: f32,
    pub registry: &'a Registry, pub people: &'a [Appearance],
    /// World position -> (sky, block) light 0..=15, for the player and the hand (entities carry their own in `EntView::light`).
    pub light: &'a dyn Fn(Vec3) -> (u8, u8),
    /// World-space sphere test against the frustum and cave culling.
    pub visible: &'a dyn Fn(Vec3, f32) -> bool,
    pub part_cap: usize,
    /// Face features and other fine parts are drawn within this many metres (`QualityState::detail_distance`).
    pub detail: f32,
}
/// CPU side: animation state per entity and the part lists of this frame.
pub struct Entities { tells: FxHashMap<u32, (u8, f32, f32)>, pub parts: Vec<PartInst>, pub blobs: Vec<PartInst>, st: FxHashMap<u32, St>, frame: u32, sil: FxHashMap<Sym, items::Sil>, sites: Vec<(Vec3, f32)>, /** entities drawn last frame */ pub drawn: u32, swing_at: f32, swing_last: u8, hand_item: Thing, hand_swap: f32,
    /// Bodies struck down since the last drain: `shattered[run.start..][..run.len]` are their parts in world space.
    pub shattered: Vec<PartInst>, pub shatter_runs: Vec<Shatter>,
    /// Blows the player started by hand since the last drain, and dig strokes that landed (world position of the block face).
    pub swings: Vec<SwingOut>, pub dig_hits: Vec<Vec3>,
    last_cam: Vec3, hand: HandState }
#[derive(Clone, Copy)]
struct HandState { t0: f32, class: u8, step: u8, pause: f32, stop_until: f32, /** the sim sends Slash for the player: stop guessing from the swing counter */ told: bool, dig_t0: f32, dig_n: u32, kick: f32 }
impl Default for Entities { fn default() -> Self { Self::new() } }
impl Entities {
    pub fn new() -> Self { Entities { tells: FxHashMap::default(), parts: Vec::with_capacity(MAX_PARTS), blobs: Vec::with_capacity(MAX_BLOBS), st: FxHashMap::default(), frame: 0, sil: FxHashMap::default(), sites: Vec::with_capacity(16), drawn: 0, swing_at: -10.0, swing_last: 0, hand_item: Thing::default(), hand_swap: 1.0,
        shattered: Vec::with_capacity(2048), shatter_runs: Vec::with_capacity(32), swings: Vec::with_capacity(8), dig_hits: Vec::with_capacity(8), last_cam: Vec3::ZERO,
        hand: HandState { t0: -9.0, class: 0, step: 0, pause: 0.0, stop_until: -1.0, told: false, dig_t0: 0.0, dig_n: 0, kick: 0.0 } } }
    /// Forget all animation state (world closed).
    pub fn reset(&mut self) { self.st.clear(); self.sites.clear(); self.sil.clear(); self.parts.clear(); self.blobs.clear(); self.shattered.clear(); self.shatter_runs.clear(); self.swings.clear(); self.dig_hits.clear(); self.hand.told = false; }
    /// Definitions changed: silhouettes are looked up again.
    pub fn registry_changed(&mut self) { self.sil.clear(); }
    /// A creature finished forming here: the next entity that appears nearby is assembled part by part.
    pub fn assemble_at(&mut self, at: Vec3, time: f32) { if self.sites.len() >= 16 { self.sites.remove(0); } self.sites.push((at, time)); }
    /// World position just above an entity's head, for speech bubbles and name tags. None when not drawn recently.
    pub fn anchor(&self, id: EntityId) -> Option<Vec3> { self.st.get(&id.0).filter(|s| self.frame.wrapping_sub(s.seen) <= 2).map(|s| s.top) }
    pub fn silhouette(&mut self, reg: &Registry, t: Thing) -> items::Sil { if t.kind != ThingKind::Item { return items::Sil::Lump; } *self.sil.entry(t.key).or_insert_with(|| reg.item(t.key).map(items::silhouette).unwrap_or(items::Sil::Lump)) }

    /// Feet, yaw and height of an entity as last drawn (the player in third person included). None when not drawn recently.
    pub fn body(&self, id: EntityId) -> Option<(Vec3, f32, f32)> { self.st.get(&id.0).filter(|s| self.frame.wrapping_sub(s.seen) <= 2).map(|s| (s.at, s.yaw, s.tall)) }
    /// A blow landed on `who`, dealt by `by` (`RenderEvent::Impact`). `power` 0..1. `stop` seconds of hit-stop freeze both of them
    /// (presentation only); the victim then recoils, leans away and staggers. A killing blow breaks the body into its parts:
    /// they wait in `shattered` for whoever makes them tumble, and the body itself is no longer drawn.
    pub fn hit(&mut self, who: EntityId, by: EntityId, dir: Vec3, power: f32, stop: f32, kill: bool, now: f32) {
        let frame = self.frame; let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
        if let Some(s) = self.st.get_mut(&who.0) {
            if stop > 0.0 { s.fx.stop_until = now + stop; }
            s.fx.dir = flat; s.fx.power = power; s.fx.lean_v += 2.0 + 6.0 * power; s.squash_v -= 2.0 + 5.0 * power;
            if kill && frame.wrapping_sub(s.seen) <= 2 && s.n1 > s.n0 && s.n1 as usize <= self.parts.len() && self.shatter_runs.len() < 32 && self.shattered.len() + (s.n1 - s.n0) as usize <= 2048 {
                let start = self.shattered.len() as u32;
                for p in &self.parts[s.n0 as usize..s.n1 as usize] { let mut q = *p; q.pos = (Vec3::from(q.pos) + self.last_cam).into(); self.shattered.push(q); }
                self.shatter_runs.push(Shatter { start, len: s.n1 - s.n0, origin: s.at, dir: flat, power, release: now + stop, tall: s.tall });
                s.fx.gone_until = now + 4.0; s.fx.gone_at = now;
            }
        }
        if stop > 0.0 {
            if let Some(s) = self.st.get_mut(&by.0) { s.fx.stop_until = now + stop; s.fx.dir = -flat; s.fx.power = power * 0.35; }
            if by == EntityId::PLAYER || who == EntityId::PLAYER { self.hand.stop_until = now + stop; }
        }
        if who == EntityId::PLAYER { self.hand.kick = (self.hand.kick + power).min(1.5); }
    }
    /// `by` starts blow `step` of a weapon string (`RenderEvent::Slash`).
    pub fn swing(&mut self, by: EntityId, class: u8, step: u8, now: f32) {
        if let Some(s) = self.st.get_mut(&by.0) { s.fx.sw_t0 = now - s.fx.pause; s.fx.sw_class = class; s.fx.sw_step = step % 3; }
        if by == EntityId::PLAYER { self.hand.told = true; self.hand.t0 = now - self.hand.pause; self.hand.class = class; self.hand.step = step % 3; }
    }
    /// A soft squash kick: the law ripple passing, a block set down beside it, a nuzzle.
    /// A move is coming (`RenderEvent::Telegraph`): the body winds up for `ticks`, then releases. `mv` is the `MoveKind` name.
    pub fn telegraph(&mut self, id: EntityId, mv: &str, ticks: u16, now: f32) { if self.tells.len() > 256 { self.tells.clear(); } self.tells.insert(id.0, (monsters::move_index(mv), now, (ticks as f32 / TPS as f32).max(0.1))); }
    pub fn pop(&mut self, id: EntityId, k: f32) { if let Some(s) = self.st.get_mut(&id.0) { s.squash_v += 5.0 * k; } }
    /// Take what `hit` and the hand have queued. The buffers keep their capacity.
    pub fn drained(&mut self) { self.shattered.clear(); self.shatter_runs.clear(); self.swings.clear(); self.dig_hits.clear(); }
    /// The player's own blows when the sim does not announce them: a change of the swing counter starts the next blow of the string.
    fn player_swing(&mut self, f: &EntityFrame, held: Thing, sil: items::Sil, first_person: bool) {
        let pv = &f.snap.player;
        let stopped = f.time < self.hand.stop_until;
        if stopped && !crate::vfx::reduce_motion() { self.hand.pause += f.dt; }
        let ht = f.time - self.hand.pause;
        if pv.swing != self.swing_last {
            self.swing_last = pv.swing; self.swing_at = f.time;
            if !self.hand.told {
                let class = crate::vfx_swing::class_of_sil(held.kind, sil, held.key.is_some());
                let since = ht - self.hand.t0;
                self.hand.step = if since < 1.1 && since > 0.12 && class == self.hand.class { (self.hand.step + 1) % 3 } else { 0 };
                self.hand.class = class; self.hand.t0 = ht;
                if self.swings.len() < 8 { self.swings.push(SwingOut { by: EntityId::PLAYER, class, step: self.hand.step, first_person, held }); }
                if let Some(s) = self.st.get_mut(&EntityId::PLAYER.0) { s.fx.sw_t0 = f.time - s.fx.pause; s.fx.sw_class = class; s.fx.sw_step = self.hand.step; }
            }
        }
        // digging has a beat: wind, strike, recover; each strike that lands is reported once
        if pv.dig > 0.0 && !pv.dead {
            if self.hand.dig_n == 0 { self.hand.dig_t0 = ht; self.hand.dig_n = 1; }
            let beat = ((ht - self.hand.dig_t0) / DIG_BEAT + 0.38).floor() as u32 + 1;
            if beat > self.hand.dig_n { self.hand.dig_n = beat;
                if let Some((bp, face)) = pv.target && self.dig_hits.len() < 8 { let n = face.dir().as_vec3(); self.dig_hits.push(Vec3::new(bp.x as f32 + 0.5, bp.y as f32 + 0.5, bp.z as f32 + 0.5) + n * 0.5); } }
        } else { self.hand.dig_n = 0; }
        self.hand.kick = (self.hand.kick - f.dt * 5.0).max(0.0);
    }

    /// Fills `parts` and `blobs` for every visible entity of the snapshot.
    pub fn build(&mut self, f: &EntityFrame) {
        self.parts.clear(); self.blobs.clear(); self.frame = self.frame.wrapping_add(1); self.drawn = 0; self.last_cam = f.cam;
        let cap = f.part_cap.min(MAX_PARTS); let calm = crate::vfx::reduce_motion(); let soft = crate::vfx::reduce_flashes();
        for e in &f.snap.ents {
            let pos = e.prev.lerp(e.pos, f.alpha);
            let scale = if e.scale > 0.01 { e.scale } else { 1.0 };
            let rad = 1.6 * scale.max(1.0);
            let dist = pos.distance(f.cam) / scale.max(1.0);
            if dist > 256.0 || !(f.visible)(pos + Vec3::Y * rad * 0.5, rad) { continue; }
            let lod = if dist < f.detail.clamp(8.0, 96.0) { 0 } else if dist < 96.0 { 1 } else if dist < 160.0 { 2 } else { 3 };
            // the sim samples voxel light where the entity stands; things that glow light themselves a little
            let mut blk = (e.light & 15).max(e.glow.min(15)); let sky = e.light >> 4;
            // and the light the player carries falls on whoever comes near it, as it does on the ground
            let pl = &f.snap.player; if pl.glow > 0 && !pl.dead && e.id != EntityId::PLAYER { let reach = 2.5 + pl.glow.min(15) as f32 * 0.85; let k = 1.0 - pos.distance(pl.pos) / reach; if k > 0.0 { blk = blk.max((k * 9.0) as u8); } }
            let seed = hash(e.id.0);
            let dy = (e.yaw - e.yaw_prev + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let yaw = e.yaw_prev + dy * f.alpha;
            let st = self.st.entry(e.id.0).or_insert_with(|| { let mut w = [0.0; ANIMS]; w[e.anim as usize] = 1.0; St::new(f.time, pos, w, hash01(seed ^ 9) * std::f32::consts::TAU, f.time + 1.0 + hash01(seed) * 4.0, sky, blk) });
            if st.seen == 0 { for s in &self.sites { if f.time - s.1 < 1.5 && s.0.distance_squared(pos) < 16.0 { st.assemble = f.time; } } }
            st.seen = self.frame;
            // struck down and broken into pieces: the pieces are drawn elsewhere, the body stays away while it lies dead
            if f.time < st.fx.gone_until { if e.anim == Anim::Dead || f.time - st.fx.gone_at < 0.7 { st.n0 = 0; st.n1 = 0; continue; } st.fx.gone_until = -1.0; }
            // hit-stop: this body's own clock stands still and it is held where it was struck; afterwards it snaps to where the sim has it
            let stopped = f.time < st.fx.stop_until && !calm;
            if stopped { if !st.fx.held { st.fx.held = true; st.fx.hold = pos; } st.fx.pause += f.dt; }
            else if st.fx.held { st.fx.held = false; st.fx.catch = st.fx.hold - pos; st.fx.catch_t = f.time; }
            let adt = if stopped { 0.0 } else { f.dt };
            let pos = if stopped { st.fx.hold + st.fx.dir * ((f.time * 95.0).sin() * 0.022 * st.fx.power) } else { let c = f.time - st.fx.catch_t; if c < 0.3 { pos + st.fx.catch * (-c * 24.0).exp() } else { pos } };
            // stagger: the body leans away from the blow and rocks back
            { let h = adt.min(0.033); st.fx.lean_v += (-150.0 * st.fx.lean - 9.5 * st.fx.lean_v) * h; st.fx.lean = (st.fx.lean + st.fx.lean_v * h).clamp(-0.7, 0.7); }
            // gait
            let k = 1.0 - (-adt * 9.0).exp();
            // light follows the voxel under the feet without popping when a block boundary is crossed
            st.sky += (sky as f32 * 17.0 - st.sky) * k; st.blk += (blk as f32 * 17.0 - st.blk) * k;
            for (i, w) in st.w.iter_mut().enumerate() { *w += ((i == e.anim as usize) as u8 as f32 - *w) * k; }
            let moving = st.w[Anim::Walk as usize] + st.w[Anim::Run as usize] + st.w[Anim::Swim as usize] + st.w[Anim::Fly as usize];
            let stride_len = 0.55 + 0.75 * scale;
            let cadence = if e.speed > 0.05 { e.speed / stride_len } else { 1.1 + 0.9 * st.w[Anim::Run as usize] };
            st.phase = (st.phase + cadence * adt * std::f32::consts::TAU * moving.clamp(0.0, 1.0)).rem_euclid(std::f32::consts::TAU * 64.0);
            let stride = (0.55 * st.w[Anim::Walk as usize] + st.w[Anim::Run as usize] + 0.7 * st.w[Anim::Swim as usize] + 0.8 * st.w[Anim::Fly as usize]).min(1.0);
            // squash and stretch: kicked by hits and landings, render-only
            let vy = (e.pos.y - e.prev.y) * TPS as f32;
            if st.vy < -4.0 && vy > -0.5 { st.squash_v -= 3.0; }
            st.vy = vy;
            if e.hurt < st.hurt && e.hurt < 3 { st.squash_v -= 4.0; }
            st.hurt = e.hurt;
            st.squash_v += (-180.0 * st.squash - 14.0 * st.squash_v) * f.dt.min(0.033); st.squash = (st.squash + st.squash_v * f.dt.min(0.033)).clamp(-0.35, 0.35);
            st.mood_k += (e.mood_strength as f32 / 100.0 - st.mood_k).clamp(-1.0, 1.0) * k;
            st.turn += (dy * TPS as f32 - st.turn) * k;
            if f.time > st.blink_at + 0.16 { st.blink_at = f.time + 2.0 + hash01(seed ^ (f.time * 10.0) as u32) * 4.0; }
            let blink = if f.time >= st.blink_at { 1.0 } else { 0.0 };
            let mut pose = Pose { mv: monsters::Tell::default(), t: f.time - st.fx.pause + hash01(seed ^ 5) * 20.0, phase: st.phase, stride, w: st.w, mood: e.mood, mood_k: st.mood_k.min(1.0), blink, head_pitch: e.head_pitch, head_yaw: 0.0, seed, arm: [0.0; 4], off: [0.0; 4], atk: -9.0 };
            // a running weapon string drives the arms, the strike pulse, a twist and a step in
            let blow = crate::vfx_swing::body_pose(st.fx.sw_class, st.fx.sw_step, f.time - st.fx.pause - st.fx.sw_t0);
            if let Some(bp) = blow { pose.arm = bp.arm; pose.off = bp.off; pose.atk = bp.atk; }
            else if e.kind == EntKind::Villager && st.w[Anim::Talk as usize] > 0.3 { let (a, o) = gesture(pose.t, seed, st.w[Anim::Talk as usize]); pose.arm = a; pose.off = o; }
            // the head turns to what the sim says it is looking at, else it leads into turns
            let target = if e.look_at == EntityId::PLAYER { Some(f.snap.player.pos + Vec3::Y * f.snap.player.eye) } else if e.look_at.is_none() { None } else { f.snap.ents.iter().find(|o| o.id == e.look_at).map(|o| o.pos + Vec3::Y * 0.8) };
            let want = match target { Some(t) if t.distance_squared(pos) > 0.04 => { let d = t - pos; let h = yaw - d.x.atan2(-d.z); let h = (h + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; pose.head_pitch += (((d.y - 1.0 * scale) / d.length().max(0.5)).clamp(-0.6, 0.6) - pose.head_pitch) * 0.6; h.clamp(-1.2, 1.2) } _ => (st.turn * 0.25).clamp(-0.9, 0.9) };
            st.head += (want - st.head) * (1.0 - (-f.dt * 7.0).exp()); pose.head_yaw = st.head;
            // the move it is winding up for, and how dark it is where it stands (eye shine)
            let dark = (darkness().max(1.0 - sky as f32 / 15.0) * (1.0 - blk as f32 / 15.0 * 0.7)).clamp(0.0, 1.0);
            pose.mv = match self.tells.get(&e.id.0) { Some(&(k, t0, dur)) if f.time - t0 < dur + 1.2 => { let x = (f.time - t0) / dur; monsters::Tell { kind: k, wind: if x < 1.0 { x * x * (3.0 - 2.0 * x) } else { (1.0 - (x - 1.0) * dur * 5.0).max(0.0) }, act: if x < 1.0 { 0.0 } else { (-(f.time - t0 - dur) * 5.0).exp() }, dark } } _ => monsters::Tell { dark, ..Default::default() } };
            let (tq, tp, ts, tfade) = monsters::tell_root(&pose.mv, pose.t);
            let st = *st;
            // mood tells at the root (renderer.md 11)
            let (fear, anger, joy) = (pose.m(Mood::Fear), pose.m(Mood::Anger), pose.m(Mood::Joy));
            let sq = st.squash;
            let mut scl = Vec3::new(1.0 - sq * 0.5, 1.0 + sq, 1.0 - sq * 0.5) * scale * (1.0 + 0.08 * anger); scl.y *= 1.0 - 0.13 * fear;
            let mut p = pos - f.cam;
            scl *= ts; p += yaw_quat(yaw) * (tp * scale);
            let (mut yaw, lean) = (yaw, st.fx.lean);
            if let Some(bp) = blow { yaw += bp.twist; p += yaw_forward(yaw) * bp.lunge * scale; }
            p.x += (pose.t * 75.0).sin() * 0.01 * fear; p.y += (pose.t * 7.0).sin().abs() * 0.09 * joy * scale * (1.0 - pose.a(Anim::Sleep));
            let n0 = self.parts.len();
            let lean_q = if lean.abs() > 1e-3 || blow.is_some() { Quat::from_axis_angle(Vec3::Y.cross(st.fx.dir).normalize_or(Vec3::X), lean) * Quat::from_axis_angle(Vec3::Y.cross(yaw_forward(yaw)).normalize_or(Vec3::X), blow.map(|b| b.lean).unwrap_or(0.0)) } else { Quat::IDENTITY };
            let mut b = Builder::new(&mut self.parts, cap, Xf::new(lean_q * yaw_quat(yaw) * tq, p), 1.0);
            b.shine = dark; b.fade = tfade;
            // under a giant's belly its body would be the whole view: it thins out while the eye is inside it
            if scale > 2.0 { let d = pos - f.cam; let dy = (-d.y).clamp(0.0, e.scale) + d.y; let k = ((Vec3::new(d.x, dy, d.z).length() / scale - 0.12) / 0.2).clamp(0.0, 1.0); b.fade = (b.fade as f32 * (0.45 + 0.55 * k)) as u8; }
            b.scl = scl; b.lod = lod; b.sky = st.sky as u8; b.block = st.blk as u8; b.tint = e.tint;
            // a small thing lights up whole; on a giant the same flash would be the whole view, and hide what it is about to do
            let big = 1.0 - 0.75 * ((scale - 1.5) / 2.5).clamp(0.0, 1.0);
            b.flash = ((if stopped { if soft { 90.0 } else { 255.0 } } else if e.hurt < 6 { (255 - e.hurt * 42) as f32 } else { 0.0 }) * big) as u8;
            if st.assemble >= 0.0 { b.reveal = (f.time - st.assemble) / 0.07; } else if f.time - st.born < 0.25 { b.fade = (((f.time - st.born) / 0.25) * 255.0) as u8; }
            if pose.a(Anim::Dead) > 0.5 { b.fade = b.fade.min(200); }
            let mut top = 1.0; let mut blob = 0.4;
            match e.kind {
                EntKind::Creature => if let Some(d) = f.registry.species.get(e.def as usize) {
                    let pal = body::Pal::of(d, f.registry.eff_species.get(e.def as usize).unwrap_or(&d.props));
                    b.glow = pal.glow;
                    let dims = body::dims(&d.body);
                    top = dims.y; blob = dims.x.max(dims.z) * 0.6;
                    if lod >= 3 { b.put(bx([0.0, dims.y * 0.5, 0.0], dims.into(), pal.body).r(0.4)); } else { body::creature(&mut b, &d.body, &pal, &pose); }
                },
                EntKind::Villager => {
                    let look = f.people.get(e.look as usize).cloned().unwrap_or_default();
                    top = person::height(&look); blob = 0.3;
                    if lod >= 3 { b.put(bx([0.0, top * 0.5, 0.0], [0.4, top, 0.3], look.top).r(0.4)); } else {
                        let held = if e.thing.key.is_some() { Some((e.thing, self.sil.get(&e.thing.key).copied().unwrap_or_else(|| f.registry.item(e.thing.key).map(items::silhouette).unwrap_or(items::Sil::Lump)))) } else { None };
                        person::person(&mut b, &look, &pose, held, f.registry);
                    }
                },
                EntKind::Item => {
                    let sil = if e.thing.kind == ThingKind::Item { f.registry.item(e.thing.key).map(items::silhouette).unwrap_or(items::Sil::Lump) } else { items::Sil::Lump };
                    let bob = 0.22 + (pose.t * 2.2).sin() * 0.05;
                    b.at_s(v3(0.0, bob, 0.0), ry(pose.t * 1.3) * rz(0.25), 0.34, |b| items::thing(b, f.registry, e.thing, sil, seed));
                    top = 0.5; blob = 0.16;
                },
                EntKind::Projectile => {
                    let v = e.pos - e.prev; let sil = if e.thing.kind == ThingKind::Item { f.registry.item(e.thing.key).map(items::silhouette).unwrap_or(items::Sil::Arrow) } else { items::Sil::Lump };
                    let dir = if v.length_squared() > 1e-6 { v.normalize() } else { yaw_forward(yaw) };
                    b.root.q = Quat::from_rotation_arc(Vec3::Y, dir);
                    let spin = if matches!(sil, items::Sil::Arrow | items::Sil::Spear | items::Sil::Blade) { Quat::IDENTITY } else { rx(pose.t * 9.0) };
                    b.at_s(Vec3::ZERO, spin, 0.4, |b| items::thing(b, f.registry, e.thing, sil, seed));
                    top = 0.3; blob = 0.0;
                },
                EntKind::FallingBlock => { b.root.q = Quat::IDENTITY; b.at(v3(0.0, 0.5, 0.0), Quat::IDENTITY, |b| items::thing(b, f.registry, e.thing, items::Sil::Lump, seed)); top = 1.0; blob = 0.55; },
                EntKind::Orb => {
                    let c = if e.tint & 0xFFFFFF != 0 { e.tint } else { 0xF0D27A }; b.tint = 0;
                    let s = 0.5 + 0.5 * (pose.t * 5.0).sin();
                    b.at(v3(0.0, 0.2 + s * 0.04, 0.0), ry(pose.t * 2.0) * rx(0.6), |b| { b.put(bx([0.0; 3], [0.13; 3], lighten(c, 0.5)).r(1.0).em(140)); b.put(bx([0.0; 3], [0.2, 0.02, 0.2], c).r(1.0).em(60).det()); });
                    top = 0.4; blob = 0.1;
                },
            }
            if self.parts.len() > n0 { self.drawn += 1; }
            let n1 = self.parts.len();
            if let Some(s) = self.st.get_mut(&e.id.0) { s.top = pos + Vec3::Y * (top * scale + 0.25); s.at = pos; s.yaw = yaw; s.tall = top * scale; s.n0 = n0 as u32; s.n1 = n1 as u32; }
            let flying = st.w[Anim::Fly as usize] > 0.5;
            if blob > 0.0 && !flying && dist < 64.0 && self.blobs.len() < MAX_BLOBS {
                let r = blob * scale * (1.0 + sq.abs());
                self.blobs.push(PartInst { pos: (pos - f.cam + Vec3::Y * 0.02).into(), tr: 4096, quat: [0.0, 0.0, 0.0, 1.0], half: [r, 0.01, r], params: 0, color: 0xFF00_0000u32 & (((140.0 * (1.0 - dist / 64.0)) as u32) << 24), color2: 0, flags: 0, light: (st.sky as u32) | 0xFF00_0000 });
            }
        }
        if self.frame.is_multiple_of(256) { let fr = self.frame; self.st.retain(|_, s| fr.wrapping_sub(s.seen) < 600); }
    }

    /// The player in third person. `yaw` is the body yaw; pass the same frame as `build`.
    pub fn add_player(&mut self, f: &EntityFrame, look: &Appearance, held: Thing, yaw: f32, pitch: f32) {
        let pv = &f.snap.player; let pos = pv.prev.lerp(pv.pos, f.alpha);
        let (sky, blk) = (f.light)(pos + Vec3::Y * 0.9);
        let mut w = [0.0; ANIMS];
        let a = if pv.dead { Anim::Dead } else if pv.in_water { Anim::Swim } else if pv.flying && pv.speed > 1.0 { Anim::Fly } else if pv.speed > 5.0 { Anim::Run } else if pv.speed > 0.3 { Anim::Walk } else if pv.dig > 0.0 { Anim::Work } else { Anim::Idle };
        let sil = self.silhouette(f.registry, held);
        self.player_swing(f, held, sil, false);
        let calm = crate::vfx::reduce_motion();
        let st = self.st.entry(EntityId::PLAYER.0).or_insert(St::new(f.time - 1.0, pos, w, 0.0, f.time + 2.0, sky, blk));
        let stopped = f.time < st.fx.stop_until && !calm;
        if stopped { st.fx.pause += f.dt; }
        let adt = if stopped { 0.0 } else { f.dt };
        { let h = adt.min(0.033); st.fx.lean_v += (-150.0 * st.fx.lean - 9.5 * st.fx.lean_v) * h; st.fx.lean = (st.fx.lean + st.fx.lean_v * h).clamp(-0.7, 0.7); st.squash_v += (-180.0 * st.squash - 14.0 * st.squash_v) * h; st.squash = (st.squash + st.squash_v * h).clamp(-0.35, 0.35); }
        let k = 1.0 - (-adt * 9.0).exp();
        for (i, x) in st.w.iter_mut().enumerate() { *x += ((i == a as usize) as u8 as f32 - *x) * k; }
        st.phase = (st.phase + pv.speed / 1.5 * adt * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU * 64.0);
        if f.time > st.blink_at + 0.16 { st.blink_at = f.time + 2.0 + hash01((f.time * 10.0) as u32) * 4.0; }
        st.seen = self.frame; w = st.w; st.top = pos + Vec3::Y * (person::height(look) + 0.25);
        let mut pose = Pose { mv: monsters::Tell::default(), t: f.time - st.fx.pause, phase: st.phase, stride: (0.55 * w[Anim::Walk as usize] + w[Anim::Run as usize] + 0.7 * w[Anim::Swim as usize]).min(1.0), w, mood: Mood::Content, mood_k: 0.0, blink: (f.time >= st.blink_at) as u8 as f32, head_pitch: pitch, head_yaw: 0.0, seed: 1, arm: [0.0; 4], off: [0.0; 4], atk: -9.0 };
        let blow = crate::vfx_swing::body_pose(st.fx.sw_class, st.fx.sw_step, f.time - st.fx.pause - st.fx.sw_t0);
        let (mut yaw, mut root) = (yaw, pos - f.cam);
        if let Some(bp) = blow { pose.arm = bp.arm; pose.off = bp.off; pose.atk = bp.atk; yaw += bp.twist; root += yaw_forward(yaw) * bp.lunge; }
        let lean_q = Quat::from_axis_angle(Vec3::Y.cross(st.fx.dir).normalize_or(Vec3::X), st.fx.lean) * Quat::from_axis_angle(Vec3::Y.cross(yaw_forward(yaw)).normalize_or(Vec3::X), blow.map(|b| b.lean).unwrap_or(0.0));
        let (sq, flash_stop) = (st.squash, stopped);
        st.at = pos; st.yaw = yaw; st.tall = person::height(look);
        let n0 = self.parts.len();
        let mut b = Builder::new(&mut self.parts, f.part_cap.min(MAX_PARTS), Xf::new(lean_q * yaw_quat(yaw), root), 1.0);
        b.scl = Vec3::new(1.0 - sq * 0.5, 1.0 + sq, 1.0 - sq * 0.5);
        b.sky = sky * 17; b.block = blk * 17; b.flash = if flash_stop { if crate::vfx::reduce_flashes() { 90 } else { 255 } } else { (pv.hurt_flash.clamp(0.0, 1.0) * 255.0) as u8 };
        person::person(&mut b, look, &pose, if held.key.is_some() { Some((held, sil)) } else { None }, f.registry);
        let n1 = self.parts.len();
        if let Some(s) = self.st.get_mut(&EntityId::PLAYER.0) { s.n0 = n0 as u32; s.n1 = n1 as u32; }
        if self.blobs.len() < MAX_BLOBS && pv.on_ground { self.blobs.push(PartInst { pos: (pos - f.cam + Vec3::Y * 0.02).into(), tr: 4096, quat: [0.0, 0.0, 0.0, 1.0], half: [0.32, 0.01, 0.32], params: 0, color: 140 << 24, color2: 0, flags: 0, light: (sky as u32 * 17) | 0xFF00_0000 }); }
    }

    /// First-person arm and held thing, in view space (camera at the origin looking down -Z). Draw with `hand_proj`.
    pub fn build_hand(&mut self, out: &mut Vec<PartInst>, f: &EntityFrame, look: &Appearance, held: Thing, bob: bool) {
        out.clear();
        let pv = &f.snap.player;
        if pv.dead { return; }
        if held != self.hand_item { self.hand_item = held; self.hand_swap = 0.0; }
        self.hand_swap = (self.hand_swap + f.dt * 5.0).min(1.0);
        let sil = self.silhouette(f.registry, held);
        self.player_swing(f, held, sil, true);
        let ht = f.time - self.hand.pause;
        let (sky, blk) = (f.light)(pv.pos + Vec3::Y * pv.eye);
        // the blow of the weapon string in progress, else the dig beat, else rest
        let (mut d_off, mut d_rot) = (Vec3::ZERO, Quat::IDENTITY);
        if let Some((o, q)) = crate::vfx_swing::hand_pose(self.hand.class, self.hand.step, ht - self.hand.t0) { d_off = o; d_rot = q; }
        else if pv.dig > 0.0 {
            // wind up over most of the beat, come down in three frames, rebound
            let c = ((ht - self.hand.dig_t0) / DIG_BEAT).rem_euclid(1.0);
            let h = if c < 0.5 { -0.35 * (1.0 - (1.0 - c / 0.5).powi(2)) } else if c < 0.62 { -0.35 + 1.35 * ((c - 0.5) / 0.12).powi(2) } else { let x = (c - 0.62) / 0.38; (1.0 - x) * (1.0 - x) * (1.0 + 0.25 * (x * 9.0).sin()) };
            d_off = v3(-h * 0.14, -h * 0.1 + h.min(0.0) * -0.2, -h * 0.2); d_rot = rx(-h * 1.05) * rz(h * 0.25);
        }
        let walk = if bob && pv.on_ground { (pv.speed / 4.3).min(1.3) } else { 0.0 };
        let ph = f.time * 8.5;
        // being struck knocks the hand down and back for a moment
        let kick = self.hand.kick * self.hand.kick;
        let off = v3(0.33 + ph.cos() * 0.01 * walk, -0.3 - (ph * 2.0).sin().abs() * 0.012 * walk - (1.0 - self.hand_swap).powi(2) * 0.4 + (f.time * 1.3).sin() * 0.003 - kick * 0.08, -0.6 + kick * 0.05);
        let mut b = Builder::new(out, 256, Xf::new(ry(-0.12) * rx(0.12), off), 0.85);
        b.sky = sky * 17; b.block = blk * 17; b.flash = (pv.hurt_flash.clamp(0.0, 1.0) * 120.0) as u8; b.flags = F_NO_SHADOW;
        b.at(d_off, d_rot, |b| person::first_person_arm(b, look, held, sil, f.registry));
    }
}
/// Seconds per dig stroke.
pub const DIG_BEAT: f32 = 0.42;
/// What a talking villager does with their hands: a new gesture every second and a half, eased in and out.
/// Returns the weapon arm and the off arm as (shoulder pitch, spread, elbow, weight).
fn gesture(t: f32, seed: u32, talk: f32) -> ([f32; 4], [f32; 4]) {
    let slot = (t / 1.5).floor(); let x = (t / 1.5).fract();
    let w = (x * 5.0).min(1.0).min((1.0 - x) * 4.0).clamp(0.0, 1.0); let w = w * w * (3.0 - 2.0 * w) * talk;
    let beat = (t * 6.0).sin() * 0.12;
    match hash(seed ^ (slot as i64 as u32).wrapping_mul(0x9E37_79B9)) % 7 {
        0 => ([-1.1 + beat, 0.55, 0.9, w], [-1.0 - beat, 0.55, 0.9, w]),                       // both hands open: "so there it is"
        1 => ([-1.45, 0.1, 0.25 + beat.abs(), w], [-0.15, 0.1, 0.5, w * 0.5]),                  // pointing
        2 => ([-0.7, 0.75, 1.9, w], [-0.7, 0.75, 1.9, w]),                                     // shrug
        3 => ([-1.0 + beat * 2.0, 0.15, 1.5, w], [-0.2, 0.05, 0.4, w * 0.4]),                   // chopping the air to the beat
        4 => ([-0.9, -0.35, 2.2, w], [-0.5, -0.3, 1.6, w]),                                    // hand to chin
        5 => ([-2.5 + beat, 0.5, 0.3, w], [-0.3, 0.2, 0.6, w * 0.5]),                           // arm thrown up
        _ => ([-0.95 + beat, 0.25, 1.2 + beat, w * 0.8], [-0.2, 0.0, 0.6, w * 0.3]),            // small talk
    }
}
/// Projection for the first-person hand: same reverse-Z convention, squeezed into the nearest tenth of the depth range so it never clips into the world.
pub fn hand_proj(aspect: f32) -> Mat4 { let p = perspective(60f32.to_radians(), aspect, 0.05); Mat4::from_cols_array(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.9, 1.0]).transpose() * p }

/// Voxel light around the camera for everything that is not terrain: one byte per block, sky light in the high nibble, block light in the low.
/// Whoever holds the light data (the renderer, from the columns it is given) refills it when the camera moves a few blocks or light changes.
pub struct LightGrid { origin: glam::IVec3, size: glam::IVec3, data: Vec<u8>, /** bumped by every fill */ pub version: u32 }
impl LightGrid {
    pub const fn new() -> Self { LightGrid { origin: glam::IVec3::ZERO, size: glam::IVec3::ZERO, data: Vec::new(), version: 0 } }
    /// Replace the contents: `f(x, y, z)` in world blocks returns `sky << 4 | block`. Reuses the allocation when the size is unchanged.
    pub fn fill(&mut self, origin: glam::IVec3, size: glam::IVec3, mut f: impl FnMut(i32, i32, i32) -> u8) {
        let size = size.clamp(glam::IVec3::ZERO, glam::IVec3::splat(128)); let n = (size.x * size.y * size.z) as usize;
        self.data.clear(); self.data.reserve(n);
        for y in 0..size.y { for z in 0..size.z { for x in 0..size.x { self.data.push(f(origin.x + x, origin.y + y, origin.z + z)); } } }
        self.origin = origin; self.size = size; self.version = self.version.wrapping_add(1);
    }
    /// Same, from bytes already in x-fastest, then z, then y order.
    pub fn set_raw(&mut self, origin: glam::IVec3, size: glam::IVec3, bytes: &[u8]) { if bytes.len() == (size.x.max(0) * size.y.max(0) * size.z.max(0)) as usize && size.max_element() <= 128 { self.data.clear(); self.data.extend_from_slice(bytes); self.origin = origin; self.size = size; self.version = self.version.wrapping_add(1); } }
    pub fn clear(&mut self) { self.size = glam::IVec3::ZERO; self.data.clear(); self.version = self.version.wrapping_add(1); }
    pub fn is_empty(&self) -> bool { self.data.is_empty() }
    #[inline] fn cell(&self, p: glam::IVec3) -> Option<u8> { let q = p - self.origin; if q.cmplt(glam::IVec3::ZERO).any() || q.cmpge(self.size).any() { None } else { self.data.get((q.x + q.z * self.size.x + q.y * self.size.x * self.size.z) as usize).copied() } }
    /// (sky, block) 0..=15 at a world position; None outside the grid. Takes the brighter of the cell and the one above, so feet sunk in a slab or snow are not black.
    pub fn sample(&self, p: Vec3) -> Option<(u8, u8)> { let c = p.floor().as_ivec3(); let a = self.cell(c)?; let b = self.cell(c + glam::IVec3::Y).unwrap_or(a); Some(((a >> 4).max(b >> 4), (a & 15).max(b & 15))) }
}
impl Default for LightGrid { fn default() -> Self { Self::new() } }
static LIGHT_GRID: parking_lot::Mutex<LightGrid> = parking_lot::Mutex::new(LightGrid::new());
/// The process-wide grid read by the entity pass each frame.
pub fn light_grid() -> &'static parking_lot::Mutex<LightGrid> { &LIGHT_GRID }

static DARK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// How much of the sky's light is gone, 0 noon .. 1 night. Set once a frame; eyes shine by it.
pub fn set_darkness(d: f32) { DARK.store(d.clamp(0.0, 1.0).to_bits(), std::sync::atomic::Ordering::Relaxed); }
pub fn darkness() -> f32 { f32::from_bits(DARK.load(std::sync::atomic::Ordering::Relaxed)) }

static PLAYER_LOOK: parking_lot::Mutex<Option<Appearance>> = parking_lot::Mutex::new(None);
/// The player's own look (`AppSettings::profile.look`), used for the third-person body and the first-person arm.
pub fn set_player_look(a: &Appearance) { *PLAYER_LOOK.lock() = Some(a.clone()); }
pub fn player_look() -> Appearance { PLAYER_LOOK.lock().clone().unwrap_or_default() }

// ---------- speech bubbles ----------
/// Text measuring and glyph output, implemented by whoever owns the font atlas (ws-ui through ws-app, or `ui_pass::TinyFont`).
pub trait BubbleText { /** size in points of `text` wrapped to `max_w` */ fn measure(&mut self, text: &str, max_w: f32) -> [f32; 2]; fn draw(&mut self, text: &str, r: Rect, color: [u8; 4], clip: Rect, out: &mut Vec<Draw>); }
struct Bubble { who: EntityId, text: String, mood: Mood, age: f32, dur: f32, seed: u32 }
/// Speech held up beside the speaker: scraps of torn paper (docs/ART_UI.md "Speech"), never app bubbles.
/// The shape carries the feeling; words write themselves in; far away only scribble shows. Outputs ordinary `ws_ui::Draw` items.
#[derive(Default)] pub struct Bubbles { list: Vec<Bubble>, order: Vec<(f32, usize)> }
impl Bubbles {
    /// "..." shows a scrap with wet ink dots until replaced.
    pub fn say(&mut self, who: EntityId, text: &str, mood: Mood) {
        let n = text.chars().count() as f32;
        let dur = if text == "..." { 4.0 } else { (2.4 + n * 0.09).min(9.0) };
        let seed = hash(who.0 ^ (n as u32).wrapping_mul(977) ^ text.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)));
        if let Some(b) = self.list.iter_mut().find(|b| b.who == who) { b.text.clear(); b.text.push_str(text); b.mood = mood; b.dur = dur; b.age = 0.0; b.seed = seed; return; }
        if self.list.len() >= 24 { self.list.remove(0); }
        self.list.push(Bubble { who, text: text.to_owned(), mood, age: 0.0, dur, seed });
    }
    pub fn clear(&mut self) { self.list.clear(); }
    pub fn len(&self) -> usize { self.list.len() }
    pub fn is_empty(&self) -> bool { self.list.is_empty() }
    /// Advance and emit through the shared layout of ws-ui (`Scribe::speech_scrap`), so speech in the world and on the Talk screen
    /// look the same. Call `scribe.begin(px_per_pt)` first. `view_proj` is camera-relative; `canvas` is the UI canvas in points.
    pub fn draw_scraps(&mut self, dt: f32, ents: &Entities, cam: Vec3, view_proj: Mat4, canvas: [f32; 2], scribe: &mut ws_ui::Scribe, out: &mut Vec<Draw>) {
        for b in &mut self.list { b.age += dt; }
        self.list.retain(|b| b.age < b.dur);
        self.order.clear();
        for (i, b) in self.list.iter().enumerate() { if let Some(a) = ents.anchor(b.who) { self.order.push((a.distance(cam), i)); } }
        self.order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(dist, i) in &self.order {
            let b = &self.list[i];
            let Some(a) = ents.anchor(b.who) else { continue };
            // the anchor floats above the head; the mouth is a little lower
            let c = view_proj * (a - Vec3::Y * 0.4 - cam).extend(1.0);
            if c.w <= 0.05 || dist > 44.0 { continue; }
            let mouth = [(c.x / c.w * 0.5 + 0.5) * canvas[0], (0.5 - c.y / c.w * 0.5) * canvas[1]];
            if mouth[0] < -200.0 || mouth[0] > canvas[0] + 200.0 || mouth[1] < -100.0 || mouth[1] > canvas[1] + 300.0 { continue; }
            let chars = b.text.chars().count().max(1) as f32;
            let alpha = (b.age / 0.16).min(1.0) * ((b.dur - b.age) / 0.35).clamp(0.0, 1.0) * (1.0 - ((dist - 34.0) / 10.0).clamp(0.0, 1.0));
            if alpha <= 0.0 { continue; }
            scribe.speech_scrap(&ws_ui::Scrap { text: &b.text, mood: b.mood, progress: (b.age / (0.2 + chars * 0.035)).min(1.0), distance: dist, seed: b.seed, kind: ws_ui::ScrapKind::Said, age: b.age, alpha }, mouth, canvas, out);
        }
    }
    /// The same scraps laid out here with any text source (used before the shared layout existed and by tools without the embedded fonts).
    pub fn draw(&mut self, dt: f32, ents: &Entities, cam: Vec3, view_proj: Mat4, canvas: [f32; 2], text: &mut dyn BubbleText, out: &mut Vec<Draw>) {
        use ws_ui::{Edge, InkKind, Stuff, IDENTITY, SIDES_ALL};
        for b in &mut self.list { b.age += dt; }
        self.list.retain(|b| b.age < b.dur);
        self.order.clear();
        for (i, b) in self.list.iter().enumerate() { if let Some(a) = ents.anchor(b.who) { self.order.push((a.distance(cam), i)); } }
        self.order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let clip = Rect { x: 0.0, y: 0.0, w: canvas[0], h: canvas[1] };
        let line_h = text.measure("A", 1000.0)[1].max(8.0);
        for &(dist, i) in &self.order {
            let b = &self.list[i];
            let Some(a) = ents.anchor(b.who) else { continue };
            let c = view_proj * (a - cam).extend(1.0);
            if c.w <= 0.05 || dist > 44.0 { continue; }
            let (sx, sy) = ((c.x / c.w * 0.5 + 0.5) * canvas[0], (0.5 - c.y / c.w * 0.5) * canvas[1]);
            let dots = b.text == "...";
            let (joy, anger, fear, sorrow, awe) = (b.mood == Mood::Joy, b.mood == Mood::Anger, b.mood == Mood::Fear, b.mood == Mood::Sorrow, b.mood == Mood::Awe);
            // legible within 6 m, pure scribble beyond 14 m
            let far = ((dist - 6.0) / 8.0).clamp(0.0, 1.0);
            let chars = b.text.chars().count().max(1) as f32;
            let write = if dots { 1.0 } else { (b.age / (0.2 + chars * 0.035)).min(1.0) };
            let tin = (b.age / 0.16).min(1.0);
            let fade = tin * ((b.dur - b.age) / 0.35).clamp(0.0, 1.0) * (1.0 - ((dist - 34.0) / 10.0).clamp(0.0, 1.0));
            if fade <= 0.0 { continue; }
            let a8 = |v: f32| (v * fade).clamp(0.0, 255.0) as u8;
            let ts = if dots { [30.0, line_h] } else { text.measure(&b.text, if fear { 150.0 } else { 200.0 }) };
            let (pad_x, pad_y) = if fear { (8.0, 5.0) } else { (12.0, 8.0) };
            let (w, h) = (ts[0] + pad_x * 2.0, ts[1] + pad_y * 2.0);
            let r1 = hash01(b.seed) - 0.5; let r2 = hash01(b.seed ^ 77) - 0.5;
            // up and a little to one side of the head; joy bounces, a fresh scrap drops into place
            let side = if r1 > 0.0 { 1.0 } else { -1.0 };
            let x = (sx - w * 0.5 + side * (10.0 + w * 0.12)).clamp(6.0, (canvas[0] - w - 6.0).max(6.0));
            let y = sy - h - 18.0 - if joy { (b.age * 7.0).sin().abs() * 3.0 } else { 0.0 } + (1.0 - tin).powi(2) * 8.0;
            if y + h < 0.0 || y > canvas[1] || sx < -w || sx > canvas[0] + w { continue; }
            let r = Rect { x, y, w, h };
            let rot = r2 * 0.07 + if anger { (b.age * 42.0).sin() * 0.07 * (-b.age * 6.0).exp() } else { 0.0 } + if fear { (b.age * 9.0).sin() * 0.012 } else { 0.0 };
            let (cx, cy) = (x + w * 0.5, y + h * 0.5); let (sn, cs) = rot.sin_cos();
            out.push(Draw::Transform { m: [cs, sn, -sn, cs, cx - cs * cx + sn * cy, cy - sn * cx - cs * cy] });
            let (paper, ink): ([u8; 3], [u8; 3]) = if awe { ([52, 70, 120], [236, 204, 120]) } else if sorrow { ([226, 232, 236], [52, 58, 78]) } else if anger { ([255, 246, 238], [34, 18, 16]) } else if b.mood == Mood::Disgust { ([226, 228, 214], [52, 54, 44]) } else { ([255, 255, 255], [42, 38, 32]) };
            let edge = if anger { Edge::Jagged } else if fear { Edge::Deckle } else { Edge::Torn };
            // the sliver that points at the mouth
            let tx = (sx - 3.0).clamp(x + 8.0, x + w - 14.0);
            out.push(Draw::Sheet { r: Rect { x: tx, y: y + h - 4.0, w: 7.0, h: (sy - 4.0 - (y + h - 4.0)).clamp(8.0, 18.0), }, rot: (sx - (tx + 3.5)).clamp(-12.0, 12.0) * -0.03, radius: 1.0, stuff: Stuff::Paper, edge: Edge::Torn, sides: SIDES_ALL, seed: b.seed ^ 5, tint: [paper[0], paper[1], paper[2], a8(255.0)], lift: 1.5, thick: 0.0, curl: 0.0, clip });
            out.push(Draw::Sheet { r, rot: 0.0, radius: 1.5, stuff: Stuff::Paper, edge, sides: SIDES_ALL, seed: b.seed, tint: [paper[0], paper[1], paper[2], a8(255.0)], lift: 3.0, thick: 0.0, curl: 0.5, clip });
            if sorrow { for k in 0..3u32 { let (u, v) = (hash01(b.seed ^ (k * 13 + 1)), hash01(b.seed ^ (k * 29 + 2))); out.push(Draw::Blot { r: Rect { x: x + u * w * 0.8, y: y + v * h * 0.6, w: 14.0 + 12.0 * v, h: 10.0 + 8.0 * u }, rot: u * 3.0, color: [90, 110, 140, a8(46.0)], soft: 0.25, seed: b.seed ^ k, add: false, clip }); } }
            let ink_a = |v: f32| [ink[0], ink[1], ink[2], a8(v)];
            if dots {
                for j in 0..3 { let k = ((b.age * 5.0 - j as f32 * 0.9).sin() * 0.5 + 0.5) * 1.6; out.push(Draw::Blot { r: Rect { x: cx + (j as f32 - 1.0) * 9.0 - 2.4 - k * 0.5, y: cy - 2.4 - k * 0.5, w: 4.8 + k, h: 4.8 + k }, rot: 0.0, color: ink_a(230.0), soft: 0.35, seed: b.seed ^ j, add: false, clip }); }
            } else {
                let lines = (ts[1] / line_h).round().max(1.0); let cur = write * lines; let full = cur.floor();
                let (tx0, ty0) = (x + pad_x, y + pad_y);
                if far < 1.0 {
                    // whole lines already written, then the line under the pen
                    let tr = Rect { x: tx0, y: ty0, w: ts[0], h: ts[1] }; let col = ink_a(255.0 * (1.0 - far));
                    if full > 0.0 { text.draw(&b.text, tr, col, Rect { x: 0.0, y: 0.0, w: canvas[0], h: ty0 + full * line_h }.intersect(clip), out); }
                    if full < lines { text.draw(&b.text, tr, col, Rect { x: 0.0, y: ty0 + full * line_h, w: tx0 + (cur - full) * (ts[0] + 4.0), h: line_h }.intersect(clip), out); }
                }
                if far > 0.0 {
                    // too far to read: the same lines as a scribble
                    for l in 0..lines as u32 { let lw = ts[0] * if l + 1 == lines as u32 { 0.45 + 0.5 * hash01(b.seed ^ l) } else { 1.0 }; let n = ((lw / 9.0) as u32).clamp(1, 24); let by = ty0 + (l as f32 + 0.58) * line_h; let mut u = 0.0;
                        for k in 0..n { if (l as f32 + (k + 1) as f32 / n as f32) > cur { break; } let (x0, x1) = (tx0 + lw * k as f32 / n as f32, tx0 + lw * (k + 1) as f32 / n as f32); let up = if k % 2 == 0 { -1.0 } else { 1.0 } * (1.6 + 2.2 * hash01(b.seed ^ (l * 31 + k)));
                            let gap = hash01(b.seed ^ (l * 57 + k * 3)) > 0.82;
                            if !gap { out.push(Draw::Ink { a: [x0, by], c: [(x0 + x1) * 0.5, by + up * 2.0], b: [x1, by], width: if anger { 1.5 } else { 1.1 }, color: ink_a(235.0 * far), kind: if awe { InkKind::Gold } else { InkKind::Ink }, seed: b.seed ^ k, u, ends: (k == 0) as u8 | (((k + 1 == n) as u8) << 1), clip }); }
                            u += x1 - x0; } }
                }
                if sorrow && far < 0.6 { out.push(Draw::Ink { a: [tx0, ty0 + ts[1] + 1.0], c: [tx0 + ts[0] * 0.25, ty0 + ts[1] + 1.6], b: [tx0 + ts[0] * 0.5 * write, ty0 + ts[1] + 1.0], width: 0.9, color: ink_a(120.0), kind: InkKind::Wet, seed: b.seed, u: 0.0, ends: 3, clip }); }
                if anger && far < 0.6 && write >= 1.0 { out.push(Draw::Ink { a: [tx0, ty0 + ts[1] + 1.5], c: [tx0 + ts[0] * 0.5, ty0 + ts[1] + 3.0], b: [tx0 + ts[0], ty0 + ts[1] + 1.0], width: 1.8, color: ink_a(240.0), kind: InkKind::Ink, seed: b.seed, u: 0.0, ends: 3, clip }); }
            }
            out.push(Draw::Transform { m: IDENTITY });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn instance_is_64_bytes() { assert_eq!(std::mem::size_of::<PartInst>(), 64); assert_eq!(std::mem::size_of::<SceneParams>(), 64 + 9 * 16 + 128 + 16); }
    #[test] fn mesh_is_closed_and_outward() {
        let (v, ix, hi, lo) = rounded_box(); assert_eq!(v.len(), 56); assert_eq!(hi.len(), 108 * 3); assert_eq!(lo.len(), 44 * 3);
        // every edge of each range is shared by exactly two triangles, in opposite directions
        for r in [hi, lo] { let mut e = FxHashMap::default(); let t = &ix[r.start as usize..r.end as usize];
            for c in t.chunks(3) { for k in 0..3 { *e.entry((c[k], c[(k + 1) % 3])).or_insert(0) += 1; } }
            for (&(a, b), &n) in &e { assert_eq!(n, 1); assert_eq!(e.get(&(b, a)), Some(&1), "open edge {a}-{b}"); } }
    }
    #[test] fn builder_respects_cap_and_reveal() {
        let mut out = Vec::new(); let mut b = Builder::new(&mut out, 3, Xf::ID, 2.0);
        for _ in 0..5 { b.put(bx([0.0, 1.0, 0.0], [1.0; 3], 0xFF0000)); }
        assert_eq!(out.len(), 3); assert_eq!(out[0].pos, [0.0, 2.0, 0.0]); assert_eq!(out[0].half, [1.0; 3]); assert_eq!(out[0].color & 0xFFFFFF, 0x0000FF);
        let mut out = Vec::new(); let mut b = Builder::new(&mut out, 99, Xf::ID, 1.0); b.reveal = 1.5;
        for _ in 0..5 { b.put(bx([0.0; 3], [1.0; 3], 0)); }
        assert_eq!(out.len(), 2);
    }
    #[test] fn yaw_convention() { let f = yaw_quat(0.7) * Vec3::Z; assert!((f - yaw_forward(0.7)).length() < 1e-5); }
    #[test] fn every_mood_has_a_distinct_face() {
        let base = Pose::still(1, 0.0); let mut seen: Vec<(i32, i32, i32, u8)> = Vec::new();
        for m in [Mood::Content, Mood::Joy, Mood::Anger, Mood::Fear, Mood::Sorrow, Mood::Awe, Mood::Disgust] { let f = face(&base.feel(m, 1.0)); let k = ((f.smile * 10.0) as i32, (f.tilt * 10.0) as i32, (f.open * 10.0) as i32, f.closed); assert!(!seen.contains(&k), "{m:?} looks like another mood"); seen.push(k); }
    }
}
