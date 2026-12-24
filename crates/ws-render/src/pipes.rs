//! Every pipeline the lead's passes use. All are created once at start-up.
use crate::gpu::{Gpu, LDR_FORMAT};
use crate::hooks::{Shared, GLOBALS_WGSL, SCENE_WGSL};
use crate::targets::PostLayouts;

pub(crate) struct Pipes {
    pub opaque: wgpu::RenderPipeline,
    pub fade: wgpu::RenderPipeline,
    pub cutout: wgpu::RenderPipeline,
    pub shell: wgpu::RenderPipeline,
    pub leaf: wgpu::RenderPipeline,
    pub shadow_leaf: wgpu::RenderPipeline,
    pub shadow_cut: wgpu::RenderPipeline,
    pub rain_leaf: wgpu::RenderPipeline,
    pub grass: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub water: wgpu::RenderPipeline,
    pub translucent: wgpu::RenderPipeline,
    pub lod: wgpu::RenderPipeline,
    pub lod_fade: wgpu::RenderPipeline,
    pub tree: wgpu::RenderPipeline,
    pub tree_fade: wgpu::RenderPipeline,
    pub contact: wgpu::RenderPipeline,
    pub contact_soft: wgpu::RenderPipeline,
    pub contact_apply: wgpu::RenderPipeline,
    pub air: wgpu::RenderPipeline,
    pub air_apply: wgpu::RenderPipeline,
    pub puddles: wgpu::RenderPipeline,
    pub mote: wgpu::RenderPipeline,
    pub sky: wgpu::RenderPipeline,
    pub clouds: wgpu::RenderPipeline,
    pub target: wgpu::RenderPipeline,
    pub weather: wgpu::RenderPipeline,
    pub mist: wgpu::RenderPipeline,
    pub bloom_first: wgpu::RenderPipeline,
    pub bloom_down: wgpu::RenderPipeline,
    pub bloom_up: wgpu::RenderPipeline,
    pub tonemap: wgpu::RenderPipeline,
    pub aa: wgpu::RenderPipeline,
    pub copy_ldr: wgpu::RenderPipeline,
    pub up_ldr: wgpu::RenderPipeline,
}

struct Desc<'a> {
    label: &'a str,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
    vs: &'a str,
    fs: Option<&'a str>,
    target: Option<wgpu::ColorTargetState>,
    depth: Option<wgpu::DepthStencilState>,
    cull: Option<wgpu::Face>,
}

fn make(gpu: &Gpu, d: Desc) -> wgpu::RenderPipeline {
    let targets = [d.target];
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.label),
        layout: Some(d.layout),
        vertex: wgpu::VertexState { module: d.module, entry_point: Some(d.vs), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, front_face: wgpu::FrontFace::Ccw, cull_mode: d.cull, ..Default::default() },
        depth_stencil: d.depth,
        multisample: wgpu::MultisampleState::default(),
        fragment: d.fs.map(|fs| wgpu::FragmentState { module: d.module, entry_point: Some(fs), compilation_options: Default::default(), targets: if targets[0].is_some() { &targets } else { &[] } }),
        multiview_mask: None,
        cache: None,
    })
}

/// Shader text by file name. `WS_SHADERS=<dir>` reads the files from disk instead, so a look can be tuned without compiling.
fn source(name: &str, built_in: &'static str) -> std::borrow::Cow<'static, str> {
    match std::env::var_os("WS_SHADERS").map(|d| std::fs::read_to_string(std::path::Path::new(&d).join(name))) { Some(Ok(s)) => s.into(), _ => built_in.into() }
}

impl Pipes {
    pub fn new(gpu: &Gpu, shared: &Shared, post: &PostLayouts, sections: &wgpu::BindGroupLayout, lod: &wgpu::BindGroupLayout, grass: &wgpu::BindGroupLayout) -> Self {
        let dev = &gpu.device;
        let layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 });
        let (g, s) = (Some(&shared.globals_layout), Some(&shared.scene_layout));
        let l_terrain = layout("terrain", &[g, s, Some(sections)]);
        let l_water = layout("water", &[g, s, Some(sections), Some(&post.view)]);
        let l_view = layout("view", &[g, s, Some(&post.view)]);
        let l_puddles = layout("puddles", &[g, s, Some(&post.view), Some(&shared.rain_layout)]);
        let l_shadow = layout("terrain shadow", &[g, None, Some(sections)]);
        let l_shadow_leaf = layout("leaf shadow", &[g, Some(&shared.mat_layout), Some(sections)]);
        let l_lod = layout("lod", &[g, s, Some(lod)]);
        let l_scene = layout("scene", &[g, s]);
        let l_grass = layout("grass", &[g, s, Some(grass)]);
        let grass_m = gpu.shader("grass", &[&source("globals.wgsl", GLOBALS_WGSL), &source("scene.wgsl", SCENE_WGSL), &source("grass.wgsl", include_str!("shaders/grass.wgsl"))]);
        let l_weather = layout("weather", &[g, s, Some(&shared.rain_layout)]);
        let l_mist = layout("mist", &[g, s, Some(&shared.mist_layout), Some(&post.depth)]);
        let l_clouds = layout("clouds", &[g, s, Some(&post.depth)]);
        let l_post = layout("post", &[g, Some(&post.post)]);

        let (globals, scene) = (source("globals.wgsl", GLOBALS_WGSL), source("scene.wgsl", SCENE_WGSL));
        let terrain = gpu.shader("terrain", &[&globals, &scene, &source("terrain.wgsl", include_str!("shaders/terrain.wgsl")), &source("mirror.wgsl", include_str!("shaders/mirror.wgsl"))]);
        let air = gpu.shader("air", &[&globals, &scene, &source("air.wgsl", include_str!("shaders/air.wgsl")), &source("mirror.wgsl", include_str!("shaders/mirror.wgsl"))]);
        let lod_m = gpu.shader("lod", &[&globals, &scene, &source("lod.wgsl", include_str!("shaders/lod.wgsl"))]);
        let sky = gpu.shader("sky", &[&globals, &scene, &source("sky.wgsl", include_str!("shaders/sky.wgsl"))]);
        let fx = gpu.shader("fx", &[&globals, &scene, &source("fx.wgsl", include_str!("shaders/fx.wgsl"))]);
        let post_m = gpu.shader("post", &[&globals, &source("post.wgsl", include_str!("shaders/post.wgsl"))]);

        let hdr = Some(gpu.hdr_target());
        let hdr_blend = Some(gpu.hdr_blend_target());
        let back = Some(wgpu::Face::Back);
        let additive = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE };
        let plain = |f: wgpu::TextureFormat| Some(wgpu::ColorTargetState { format: f, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let sky_depth = wgpu::DepthStencilState { depth_write_enabled: Some(false), ..gpu.depth_state(false) };
        let post_pipe = |label: &str, fs: &str, target: Option<wgpu::ColorTargetState>| make(gpu, Desc { label, layout: &l_post, module: &post_m, vs: "vs_post", fs: Some(fs), target, depth: None, cull: None });

        let one = |label: &str, layout: &wgpu::PipelineLayout, fs: &str, target: wgpu::ColorTargetState, depth: Option<wgpu::DepthStencilState>| make(gpu, Desc { label, layout, module: &air, vs: "vs_air", fs: Some(fs), target: Some(target), depth, cull: None });
        let r8 = wgpu::ColorTargetState { format: wgpu::TextureFormat::R8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL };
        let over = || Some(wgpu::DepthStencilState { depth_compare: Some(wgpu::CompareFunction::Always), ..gpu.depth_state(false) });
        // dst x src: what the pass writes darkens what is there
        let multiply = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Dst, dst_factor: wgpu::BlendFactor::Zero, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE };
        Pipes {
            contact: one("contact", &l_view, "fs_contact", r8.clone(), None),
            contact_soft: one("contact soft", &l_view, "fs_contact_soft", r8, None),
            contact_apply: one("contact apply", &l_view, "fs_contact_apply", wgpu::ColorTargetState { format: gpu.hdr_format, blend: Some(multiply), write_mask: wgpu::ColorWrites::ALL }, over()),
            air: one("air", &l_view, "fs_air", wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba16Float, blend: None, write_mask: wgpu::ColorWrites::ALL }, None),
            air_apply: one("air apply", &l_view, "fs_air_apply", gpu.hdr_blend_target(), over()),
            puddles: one("puddles", &l_puddles, "fs_puddles", gpu.hdr_blend_target(), over()),
            tree: make(gpu, Desc { label: "far trees", layout: &l_lod, module: &lod_m, vs: "vs_tree", fs: Some("fs_tree"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: None }),
            tree_fade: make(gpu, Desc { label: "far trees fade", layout: &l_lod, module: &lod_m, vs: "vs_tree", fs: Some("fs_tree_fade"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: None }),
            mote: make(gpu, Desc { label: "motes", layout: &l_scene, module: &fx, vs: "vs_mote", fs: Some("fs_mote"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: None }),
            opaque: make(gpu, Desc { label: "terrain opaque", layout: &l_terrain, module: &terrain, vs: "vs_main", fs: Some("fs_main"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: back }),
            fade: make(gpu, Desc { label: "terrain fade", layout: &l_terrain, module: &terrain, vs: "vs_main", fs: Some("fs_cutout"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: back }),
            cutout: make(gpu, Desc { label: "terrain cutout", layout: &l_terrain, module: &terrain, vs: "vs_cutout", fs: Some("fs_cutout"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: None }),
            leaf: make(gpu, Desc { label: "thin leaves", layout: &l_terrain, module: &terrain, vs: "vs_leaf", fs: Some("fs_cutout"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: None }),
            shadow_cut: make(gpu, Desc { label: "crown shadow", layout: &l_shadow_leaf, module: &terrain, vs: "vs_shadow_cut", fs: Some("fs_shadow_cut"), target: None, depth: Some(gpu.shadow_depth_state()), cull: None }),
            rain_leaf: make(gpu, Desc { label: "leaf rain", layout: &l_shadow_leaf, module: &terrain, vs: "vs_shadow_leaf", fs: None, target: None, depth: Some(gpu.shadow_depth_state()), cull: None }),
            grass: make(gpu, Desc { label: "grass", layout: &l_grass, module: &grass_m, vs: "vs_grass", fs: Some("fs_grass"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: None }),
            shadow_leaf: make(gpu, Desc { label: "leaf shadow", layout: &l_shadow_leaf, module: &terrain, vs: "vs_shadow_leaf_open", fs: Some("fs_shadow_cut"), target: None, depth: Some(gpu.shadow_depth_state()), cull: None }),
            shell: make(gpu, Desc { label: "foliage shell", layout: &l_terrain, module: &terrain, vs: "vs_shell", fs: Some("fs_shell"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: back }),
            shadow: make(gpu, Desc { label: "terrain shadow", layout: &l_shadow, module: &terrain, vs: "vs_shadow", fs: None, target: None, depth: Some(gpu.shadow_depth_state()), cull: None }),
            water: make(gpu, Desc { label: "water", layout: &l_water, module: &terrain, vs: "vs_water", fs: Some("fs_water"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: None }),
            translucent: make(gpu, Desc { label: "translucent", layout: &l_terrain, module: &terrain, vs: "vs_glass", fs: Some("fs_translucent"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: None }),
            lod: make(gpu, Desc { label: "lod", layout: &l_lod, module: &lod_m, vs: "vs_lod", fs: Some("fs_lod"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: back }),
            lod_fade: make(gpu, Desc { label: "lod fade", layout: &l_lod, module: &lod_m, vs: "vs_lod", fs: Some("fs_lod_fade"), target: hdr.clone(), depth: Some(gpu.depth_state(true)), cull: back }),
            sky: make(gpu, Desc { label: "sky", layout: &l_scene, module: &sky, vs: "vs_sky", fs: Some("fs_sky"), target: hdr.clone(), depth: Some(sky_depth), cull: None }),
            clouds: make(gpu, Desc { label: "clouds", layout: &l_clouds, module: &sky, vs: "vs_clouds", fs: Some("fs_clouds"), target: hdr_blend.clone(), depth: Some(wgpu::DepthStencilState { depth_compare: Some(wgpu::CompareFunction::Always), ..gpu.depth_state(false) }), cull: None }),
            target: make(gpu, Desc { label: "target block", layout: &l_scene, module: &fx, vs: "vs_target", fs: Some("fs_target"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: back }),
            weather: make(gpu, Desc { label: "weather", layout: &l_weather, module: &fx, vs: "vs_weather", fs: Some("fs_weather"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: None }),
            mist: make(gpu, Desc { label: "mist", layout: &l_mist, module: &fx, vs: "vs_mist", fs: Some("fs_mist"), target: hdr_blend.clone(), depth: Some(gpu.depth_state(false)), cull: None }),
            bloom_first: post_pipe("bloom first", "fs_bloom_first", plain(gpu.hdr_format)),
            bloom_down: post_pipe("bloom down", "fs_down", plain(gpu.hdr_format)),
            bloom_up: post_pipe("bloom up", "fs_up", Some(wgpu::ColorTargetState { format: gpu.hdr_format, blend: Some(additive), write_mask: wgpu::ColorWrites::ALL })),
            tonemap: post_pipe("tonemap", "fs_tonemap", plain(LDR_FORMAT)),
            aa: post_pipe("aa", "fs_aa", plain(gpu.out_format)),
            copy_ldr: post_pipe("copy", "fs_copy", plain(LDR_FORMAT)),
            up_ldr: post_pipe("blur up", "fs_up", plain(LDR_FORMAT)),
        }
    }
}
