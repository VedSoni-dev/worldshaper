//! Device, queue, formats and small helpers shared by every pass.
use std::sync::Arc;

/// Scene depth: reverse-Z (near = 1, far = 0), infinite far plane. Clear to 0, compare `GreaterEqual`.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Shadow cascades: ordinary 0..1 depth, compare `LessEqual`.
pub const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
/// Side of one cascade layer in texels.
pub const SHADOW_RES: u32 = 2048;
/// Tonemapped scene before anti-aliasing, and the blurred copy the UI samples for glass.
pub const LDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    pub features: wgpu::Features,
    /// Scene colour target. `Rg11b10Ufloat` when renderable, else `Rgba16Float`.
    pub hdr_format: wgpu::TextureFormat,
    /// Final target (window surface or offscreen texture). The UI stage draws into this.
    pub out_format: wgpu::TextureFormat,
    /// True when `out_format` is an sRGB format, so shaders write linear colour.
    pub out_srgb: bool,
    pub timestamps: bool,
}

pub(crate) struct GpuInit {
    pub gpu: Gpu,
    pub surface: Option<wgpu::Surface<'static>>,
    pub config: Option<wgpu::SurfaceConfiguration>,
}

pub(crate) fn init(window: Option<Arc<winit::window::Window>>, w: u32, h: u32) -> Result<GpuInit, String> {
    // Windows has two backends (Vulkan first, then DirectX 12): WGPU_BACKEND=dx12 or =vulkan picks one when a driver misbehaves.
    #[cfg(windows)]
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    #[cfg(not(windows))]
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let surface = match window {
        Some(w) => Some(instance.create_surface(w).map_err(|e| format!("surface: {e}"))?),
        None => None,
    };
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: surface.as_ref(),
        ..Default::default()
    }))
    .map_err(|e| format!("no graphics adapter: {e}"))?;
    let have = adapter.features();
    let mut want = wgpu::Features::empty();
    for f in [wgpu::Features::TIMESTAMP_QUERY, wgpu::Features::RG11B10UFLOAT_RENDERABLE, wgpu::Features::DEPTH_CLIP_CONTROL] {
        if have.contains(f) { want |= f; }
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("worldshaper"),
        required_features: want,
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .map_err(|e| format!("device: {e}"))?;
    let hdr_format = if want.contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) { wgpu::TextureFormat::Rg11b10Ufloat } else { wgpu::TextureFormat::Rgba16Float };
    let (config, out_format) = match &surface {
        Some(s) => {
            let caps = s.get_capabilities(&adapter);
            let f = caps.formats.iter().copied().find(|f| f.has_srgb_suffix()).or(caps.formats.first().copied()).ok_or("surface has no formats")?;
            let mut c = s.get_default_config(&adapter, w.max(1), h.max(1)).ok_or("surface is not supported by the adapter")?;
            c.format = f;
            c.present_mode = wgpu::PresentMode::Fifo;
            c.desired_maximum_frame_latency = 2;
            (Some(c), f)
        }
        None => (None, wgpu::TextureFormat::Rgba8UnormSrgb),
    };
    let gpu = Gpu { info: adapter.get_info(), features: want, hdr_format, out_format, out_srgb: out_format.has_srgb_suffix(), timestamps: want.contains(wgpu::Features::TIMESTAMP_QUERY), device, queue };
    Ok(GpuInit { gpu, surface, config })
}

impl Gpu {
    /// Depth state for the Opaque stage (`write = true`) and the Translucent stage (`write = false`).
    pub fn depth_state(&self, write: bool) -> wgpu::DepthStencilState {
        wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: Some(write), depth_compare: Some(wgpu::CompareFunction::GreaterEqual), stencil: Default::default(), bias: Default::default() }
    }
    /// Depth state for the Shadow stages.
    pub fn shadow_depth_state(&self) -> wgpu::DepthStencilState {
        wgpu::DepthStencilState { format: SHADOW_FORMAT, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } }
    }
    /// Colour target of the Opaque stage.
    pub fn hdr_target(&self) -> wgpu::ColorTargetState { wgpu::ColorTargetState { format: self.hdr_format, blend: None, write_mask: wgpu::ColorWrites::ALL } }
    /// Colour target of the Translucent stage: premultiplied alpha. Output `vec4(rgb * a, a)`; `a = 0` gives additive light.
    pub fn hdr_blend_target(&self) -> wgpu::ColorTargetState { wgpu::ColorTargetState { format: self.hdr_format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL } }
    /// Colour target of the Ui stage: premultiplied alpha over the final image.
    pub fn ui_target(&self) -> wgpu::ColorTargetState { wgpu::ColorTargetState { format: self.out_format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL } }
    /// WGSL module made of `parts` joined in order (put [`crate::GLOBALS_WGSL`] and [`crate::SCENE_WGSL`] first to use the shared bindings).
    pub fn shader(&self, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
        let src = parts.concat();
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.as_str().into()) });
        if let Some(e) = pollster::block_on(scope.pop()) {
            // Say where: the default panic only names the module.
            let info = pollster::block_on(module.get_compilation_info());
            let mut text = String::new();
            for m in &info.messages {
                let (line, col) = m.location.map(|l| (l.line_number, l.line_position)).unwrap_or((0, 0));
                let src_line = src.lines().nth(line.saturating_sub(1) as usize).unwrap_or("");
                text.push_str(&format!("\n  {label}:{line}:{col}: {}\n    {}", m.message, src_line.trim()));
            }
            panic!("shader '{label}' failed to compile: {e}{text}");
        }
        module
    }
    pub(crate) fn texture(&self, label: &str, w: u32, h: u32, layers: u32, mips: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: layers.max(1) }, mip_level_count: mips.max(1), sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None })
    }
    pub(crate) fn buffer(&self, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
    }
}

pub(crate) fn uniform_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }
}
pub(crate) fn storage_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None }
}
pub(crate) fn tex_entry(binding: u32, vis: wgpu::ShaderStages, dim: wgpu::TextureViewDimension, ty: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: ty, view_dimension: dim, multisampled: false }, count: None }
}
pub(crate) fn samp_entry(binding: u32, vis: wgpu::ShaderStages, ty: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Sampler(ty), count: None }
}
pub(crate) const FLOAT_TEX: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };
pub(crate) fn bind_buf(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> { wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() } }
pub(crate) fn bind_tex(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> { wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) } }
pub(crate) fn bind_samp(binding: u32, s: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> { wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) } }
