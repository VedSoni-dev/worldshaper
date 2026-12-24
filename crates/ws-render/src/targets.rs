//! Render targets and the bind groups that read them. Rebuilt only on resize or a render-scale change.
use crate::gpu::*;
use crate::hooks::Shared;
use crate::{material, patterns};

pub const BLOOM_LEVELS: usize = 5;
/// Side of the rain cover map in texels.
pub const RAIN_RES: u32 = 256;

pub(crate) struct Targets {
    pub render: (u32, u32),
    pub hdr_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    pub ldr_view: wgpu::TextureView,
    /// Offscreen mode only: the final image.
    pub final_view: Option<wgpu::TextureView>,
    pub bloom_views: Vec<wgpu::TextureView>,
    pub blur_a: wgpu::TextureView,
    pub blur_b: wgpu::TextureView,
    pub ui_blur: wgpu::TextureView,
    /// Group 1 for post passes: [i] reads what bloom level i is made from (0 = the scene).
    pub bg_bloom_down: Vec<wgpu::BindGroup>,
    /// [i] reads bloom level i + 1, drawn additively into level i.
    pub bg_bloom_up: Vec<wgpu::BindGroup>,
    pub bg_tonemap: wgpu::BindGroup,
    pub bg_ldr: wgpu::BindGroup,
    pub bg_blur_a: wgpu::BindGroup,
    pub bg_blur_b: wgpu::BindGroup,
    pub bg_final: Option<wgpu::BindGroup>,
    /// Scene depth as a texture (water depth, cloud occlusion).
    pub bg_depth: wgpu::BindGroup,
    pub bytes: u64,
}

pub(crate) struct PostLayouts { pub post: wgpu::BindGroupLayout, pub depth: wgpu::BindGroupLayout }
impl PostLayouts {
    pub fn new(gpu: &Gpu) -> Self {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let post = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("post"), entries: &[
            tex_entry(0, fs, wgpu::TextureViewDimension::D2, FLOAT_TEX), tex_entry(1, fs, wgpu::TextureViewDimension::D2, FLOAT_TEX), samp_entry(2, fs, wgpu::SamplerBindingType::Filtering)] });
        let depth = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("scene depth"), entries: &[tex_entry(0, fs, wgpu::TextureViewDimension::D2, wgpu::TextureSampleType::Depth)] });
        PostLayouts { post, depth }
    }
    pub fn group(&self, gpu: &Gpu, a: &wgpu::TextureView, b: &wgpu::TextureView, s: &wgpu::Sampler) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("post"), layout: &self.post, entries: &[bind_tex(0, a), bind_tex(1, b), bind_samp(2, s)] })
    }
}

impl Targets {
    pub fn new(gpu: &Gpu, lay: &PostLayouts, shared: &Shared, out: (u32, u32), scale: f32, offscreen: bool) -> Self {
        let out = (out.0.max(1), out.1.max(1));
        let render = ((((out.0 as f32 * scale).round() as u32).max(16) + 1) & !1, (((out.1 as f32 * scale).round() as u32).max(16) + 1) & !1);
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let mut bytes = 0u64;
        let hdr_bpp = if gpu.hdr_format == wgpu::TextureFormat::Rg11b10Ufloat { 4 } else { 8 };
        let hdr = gpu.texture("hdr", render.0, render.1, 1, 1, gpu.hdr_format, rt);
        let depth = gpu.texture("depth", render.0, render.1, 1, 1, DEPTH_FORMAT, rt);
        let ldr_tex = gpu.texture("ldr", render.0, render.1, 1, 1, LDR_FORMAT, rt);
        bytes += (render.0 * render.1) as u64 * (hdr_bpp + 4 + 4);
        let (hdr_view, depth_view, ldr_view) = (view(&hdr), view(&depth), view(&ldr_tex));
        let mut bloom_views = Vec::with_capacity(BLOOM_LEVELS);
        let (mut bw, mut bh) = (render.0 / 4, render.1 / 4);
        for i in 0..BLOOM_LEVELS {
            let t = gpu.texture(["bloom0", "bloom1", "bloom2", "bloom3", "bloom4"][i], bw, bh, 1, 1, gpu.hdr_format, rt);
            bytes += (bw.max(1) * bh.max(1)) as u64 * hdr_bpp;
            bloom_views.push(view(&t));
            bw = (bw / 2).max(1); bh = (bh / 2).max(1);
        }
        let (qw, qh) = ((out.0 / 4).max(1), (out.1 / 4).max(1));
        let blur_a = view(&gpu.texture("blur a", qw, qh, 1, 1, LDR_FORMAT, rt));
        let blur_b = view(&gpu.texture("blur b", (qw / 2).max(1), (qh / 2).max(1), 1, 1, LDR_FORMAT, rt));
        let ui_blur = view(&gpu.texture("ui blur", qw, qh, 1, 1, LDR_FORMAT, rt));
        bytes += (qw * qh) as u64 * 10;
        let final_view = if offscreen {
            let t = gpu.texture("final", out.0, out.1, 1, 1, gpu.out_format, rt | wgpu::TextureUsages::COPY_SRC);
            bytes += (out.0 * out.1) as u64 * 4;
            Some(view(&t))
        } else { None };
        let s = &shared.linear_clamp;
        let mut bg_bloom_down = Vec::with_capacity(BLOOM_LEVELS);
        for i in 0..BLOOM_LEVELS { let src = if i == 0 { &hdr_view } else { &bloom_views[i - 1] }; bg_bloom_down.push(lay.group(gpu, src, src, s)); }
        let mut bg_bloom_up = Vec::with_capacity(BLOOM_LEVELS - 1);
        for i in 0..BLOOM_LEVELS - 1 { bg_bloom_up.push(lay.group(gpu, &bloom_views[i + 1], &bloom_views[i + 1], s)); }
        let bg_tonemap = lay.group(gpu, &hdr_view, &bloom_views[0], s);
        let bg_ldr = lay.group(gpu, &ldr_view, &ldr_view, s);
        let bg_blur_a = lay.group(gpu, &blur_a, &blur_a, s);
        let bg_blur_b = lay.group(gpu, &blur_b, &blur_b, s);
        let bg_final = final_view.as_ref().map(|v| lay.group(gpu, v, v, s));
        let bg_depth = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene depth"), layout: &lay.depth, entries: &[bind_tex(0, &depth_view)] });
        Targets { render, hdr_view, depth_view, ldr_view, final_view, bloom_views, blur_a, blur_b, ui_blur, bg_bloom_down, bg_bloom_up, bg_tonemap, bg_ldr, bg_blur_a, bg_blur_b, bg_final, bg_depth, bytes }
    }
}

/// Everything in `Shared`: uniform buffers, shadow maps, pattern and noise textures, material table, samplers.
pub(crate) fn make_shared(gpu: &Gpu) -> Shared {
    let d = &gpu.device;
    let all = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let fs = wgpu::ShaderStages::FRAGMENT;
    let globals_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("globals"), entries: &[uniform_entry(0, all)] });
    let gsize = std::mem::size_of::<crate::hooks::GlobalsData>() as u64;
    let gbuf = |n: &str| gpu.buffer(n, gsize, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
    let globals_buf = [gbuf("globals main"), gbuf("globals shadow 0"), gbuf("globals shadow 1"), gbuf("globals rain")];
    let gbind = |b: &wgpu::Buffer| d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("globals"), layout: &globals_layout, entries: &[bind_buf(0, b)] });
    let globals_main = gbind(&globals_buf[0]);
    let globals_shadow = [gbind(&globals_buf[1]), gbind(&globals_buf[2])];
    let globals_rain = gbind(&globals_buf[3]);
    // top-down depth of what is overhead near the camera, read by the weather particles
    let rain_tex = gpu.texture("rain map", RAIN_RES, RAIN_RES, 1, 1, SHADOW_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
    let rain_view = rain_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let rain_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rain map"), entries: &[tex_entry(0, wgpu::ShaderStages::VERTEX, wgpu::TextureViewDimension::D2, wgpu::TextureSampleType::Depth)] });
    let rain_bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("rain map"), layout: &rain_layout, entries: &[bind_tex(0, &rain_view)] });

    let sampler = |label: &str, addr: wgpu::AddressMode, filter: wgpu::FilterMode, mip: wgpu::MipmapFilterMode, aniso: u16, cmp: Option<wgpu::CompareFunction>| d.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label), address_mode_u: addr, address_mode_v: addr, address_mode_w: addr, mag_filter: filter, min_filter: filter, mipmap_filter: mip, lod_min_clamp: 0.0, lod_max_clamp: 32.0, compare: cmp, anisotropy_clamp: aniso, border_color: None });
    let linear_clamp = sampler("linear clamp", wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Nearest, 1, None);
    let linear_repeat = sampler("linear repeat", wgpu::AddressMode::Repeat, wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear, 4, None);
    let nearest_clamp = sampler("nearest clamp", wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest, 1, None);
    let shadow_sampler = sampler("shadow", wgpu::AddressMode::ClampToEdge, wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Nearest, 1, Some(wgpu::CompareFunction::LessEqual));

    let shadow_tex = gpu.texture("shadow maps", SHADOW_RES, SHADOW_RES, 2, 1, SHADOW_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
    let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });

    // patterns: R8 array with a full mip chain
    let ps = patterns::SIZE as u32;
    let pmips = ps.trailing_zeros() + 1;
    let ptex = gpu.texture("patterns", ps, ps, patterns::LAYERS as u32, pmips, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    let pdata = patterns::generate();
    for layer in 0..patterns::LAYERS {
        let l0 = &pdata[layer * patterns::SIZE * patterns::SIZE..(layer + 1) * patterns::SIZE * patterns::SIZE];
        write_tex(gpu, &ptex, 0, layer as u32, ps, 1, l0);
        for (m, data) in patterns::mips(l0, patterns::SIZE, 1).iter().enumerate() { write_tex(gpu, &ptex, m as u32 + 1, layer as u32, ps >> (m + 1), 1, data); }
    }
    let pview = ptex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let ns = patterns::NOISE_SIZE as u32;
    let ntex = gpu.texture("noise", ns, ns, 1, ns.trailing_zeros() + 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    let ndata = patterns::generate_noise();
    write_tex(gpu, &ntex, 0, 0, ns, 4, &ndata);
    for (m, data) in patterns::mips(&ndata, patterns::NOISE_SIZE, 4).iter().enumerate() { write_tex(gpu, &ntex, m as u32 + 1, 0, ns >> (m + 1), 4, data); }
    let nview = ntex.create_view(&wgpu::TextureViewDescriptor::default());

    let material_buffer = gpu.buffer("materials", (material::MAX_MATERIALS * std::mem::size_of::<material::MaterialGpu>()) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
    let lights_buf = gpu.buffer("moving lights", crate::lights::LightSink::GPU_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
    let scene_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("scene"), entries: &[
        tex_entry(0, fs, wgpu::TextureViewDimension::D2Array, wgpu::TextureSampleType::Depth),
        samp_entry(1, fs, wgpu::SamplerBindingType::Comparison),
        tex_entry(2, fs, wgpu::TextureViewDimension::D2Array, FLOAT_TEX),
        samp_entry(3, fs, wgpu::SamplerBindingType::Filtering),
        tex_entry(4, fs, wgpu::TextureViewDimension::D2, FLOAT_TEX),
        storage_entry(5, all),
        storage_entry(6, fs),
    ] });
    let scene = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene"), layout: &scene_layout, entries: &[
        bind_tex(0, &shadow_view), bind_samp(1, &shadow_sampler), bind_tex(2, &pview), bind_samp(3, &linear_repeat), bind_tex(4, &nview), bind_buf(5, &material_buffer), bind_buf(6, &lights_buf)] });
    let mat_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("materials"), entries: &[storage_entry(5, all)] });
    let mat_bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("materials"), layout: &mat_layout, entries: &[bind_buf(5, &material_buffer)] });
    let mist_buf = gpu.buffer("mist emitters", 16 + 48 * 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
    let mist_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("mist"), entries: &[uniform_entry(1, wgpu::ShaderStages::VERTEX)] });
    let mist_bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mist"), layout: &mist_layout, entries: &[bind_buf(1, &mist_buf)] });
    Shared { globals_layout, globals_main, globals_shadow, scene_layout, scene, linear_clamp, linear_repeat, nearest_clamp, shadow_sampler, shadow_view, material_buffer, globals_buf, globals_rain, rain_view, rain_layout, rain_bind, mat_layout, mat_bind, lights_buf, mist_buf, mist_layout, mist_bind,
        shadow_layers: [layer_view(&shadow_tex, 0), layer_view(&shadow_tex, 1)] }
}

fn layer_view(t: &wgpu::Texture, layer: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: layer, array_layer_count: Some(1), ..Default::default() })
}

fn write_tex(gpu: &Gpu, tex: &wgpu::Texture, mip: u32, layer: u32, size: u32, channels: u32, data: &[u8]) {
    let size = size.max(1);
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * channels), rows_per_image: Some(size) },
        wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
    );
}
