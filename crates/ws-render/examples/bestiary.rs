//! Contact sheets of creatures, each fitted to its own tile, by day or by night, so a model can be judged one at a time:
//!   scripts/cargo-lock.sh run --release -p ws-render --example bestiary -- <out dir> [--plans] [--ron <creatures file>]... [--keys a,b] [--night] [--act]
//! `--plans`: the fourteen newer body plans in a few proportions. `--ron`: reads the species straight from the file, so an edit
//! shows without a rebuild. `--act`: everyone does something. `--poses`: each one standing, walking, running, sitting, asleep, glad,
//! angry, afraid, eating, curious. A villager stands beside each for scale (`--solo`: not). Names whatever floats or sinks. Prints which creature is in which tile, and its part count.
use glam::{Mat4, Quat, Vec3};
use ws_render::entities::{self, body, bx, Builder, Entities, EntityFrame, PartGpu, PartInst, SceneParams, Xf};
use ws_types::*;

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const TILE: u32 = 448; const COLS: usize = 5; const ROWS: usize = 3;

fn plans() -> Vec<SpeciesDef> {
    let sp = |key: &str, body: BodyDef, base: u32, accent: u32, top: u32, pattern: Pattern, props: &[(Prop, u8)]| SpeciesDef { key: Sym::new(key), body, look: Look { base, accent, pattern, contrast: 35, top }, props: Props::of(props), ..Default::default() };
    let mut v = Vec::new();
    for (i, plan) in [BodyPlan::Stalker, BodyPlan::Spider, BodyPlan::Centipede, BodyPlan::Tentacled, BodyPlan::Mask, BodyPlan::Treant, BodyPlan::Golem, BodyPlan::Dragon, BodyPlan::Jelly, BodyPlan::Swarm, BodyPlan::Centaur, BodyPlan::Worm, BodyPlan::Skeletal, BodyPlan::Shade].into_iter().enumerate() {
        let c = [(0x6E6A72, 0xB9AFA2, 0x5A5660), (0x5B4A40, 0xC98E5A, 0x4A3C36), (0x8A5A44, 0xD9A86A, 0x744A3A), (0x7A6E9A, 0xE0B8C0, 0x6A5E8A), (0xE6DCC6, 0xB5533E, 0xCFC2A8), (0x7A6248, 0x8FA868, 0x6F8F5A), (0x8D8A82, 0x7E9A5B, 0x7A776F)][i % 7];
        let c = if i >= 7 { [(0x7E9A8A, 0xD9B48A, 0x5E7A70), (0xB8C9DC, 0xE7C6DA, 0xD8E2EC), (0xD9A24A, 0x5A4632, 0xEFE6D2), (0x8A6A4E, 0xC9A45A, 0xD0A680), (0xC09A86, 0x9A6E62, 0xAE8272), (0xE6DEC8, 0xBCA98A, 0xD6CCB2), (0x4E5266, 0x8E90B0, 0x40445A)][i - 7] } else { c };
        let gentle: &[(Prop, u8)] = if plan == BodyPlan::Jelly { &[(Prop::Glow, 45)] } else { &[] };
        v.push(sp(plan.label(), BodyDef { plan, ..Default::default() }, c.0, c.1, c.2, Pattern::Grain, gentle));
    }
    for (i, plan) in [BodyPlan::Stalker, BodyPlan::Spider, BodyPlan::Centipede, BodyPlan::Tentacled, BodyPlan::Mask, BodyPlan::Treant, BodyPlan::Golem, BodyPlan::Dragon, BodyPlan::Jelly, BodyPlan::Swarm, BodyPlan::Centaur, BodyPlan::Worm, BodyPlan::Skeletal, BodyPlan::Shade].into_iter().enumerate() {
        let carry = ["lantern", "", "bell", "crown", "", "antler_tree", "chains", "", "candle", "", "umbrella", "", "scythe", "cage"][i];
        v.push(sp(&format!("{}_dressed", plan.label()), BodyDef { plan, horns: [2, 0, 0, 0, 4, 0, 0, 3, 0, 0, 5, 0, 2, 0][i], ears: [0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 2, 0, 0, 0][i], heads: [0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0][i], veil: [60, 0, 0, 0, 40, 50, 0, 0, 0, 0, 0, 0, 30, 0][i], glow_eyes: i % 2 == 0, mouth: (i % 4) as u8, carry: Sym::new(carry), ..Default::default() }, 0x54607A, 0xE0B070, 0x46526C, Pattern::Moss, &[(Prop::Dread, 60)]));
    }
    v
}

fn mix_z(a: f32, b: f32) -> f32 { a + (b - a) * 0.35 }
/// One villager standing at the origin.
fn villager(reg: &Registry) -> Vec<PartInst> { let e = EntView { light: 0xF0, glow: 0, look_at: EntityId::NONE, id: EntityId(5), def: 0, kind: EntKind::Villager, prev: Vec3::ZERO, pos: Vec3::ZERO, yaw_prev: 3.4, yaw: 3.4, head_pitch: 0.0, scale: 1.0, speed: 0.0, anim: Anim::Idle, mood: Mood::Content, mood_strength: 0, flags: 0, tint: 0, hurt: 255, look: 0, thing: Thing::default() }; let snap = Snapshot { ents: vec![e], ..Snapshot::default() }; let mut ents = Entities::new(); let light = |_: Vec3| (15u8, 0u8); let visible = |_: Vec3, _: f32| true; for i in 0..60 { ents.build(&EntityFrame { snap: &snap, alpha: 1.0, cam: Vec3::ZERO, time: 1.0 + i as f32 / 60.0, dt: 1.0 / 60.0, registry: reg, people: &[Appearance::default()], light: &light, visible: &visible, part_cap: 4096, detail: 96.0 }); } ents.parts }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let mut out = std::path::PathBuf::from("target/bestiary"); let (mut night, mut act, mut poses, mut solo) = (false, false, false, false); let mut defs: Vec<SpeciesDef> = Vec::new(); let mut keys: Vec<String> = Vec::new(); let mut name = String::from("all"); let mut i = 0;
    while i < args.len() { match args[i].as_str() { "--night" => night = true, "--act" => act = true, "--poses" => poses = true, "--solo" => solo = true, "--plans" => { defs.extend(plans()); name = "plans".into(); }
        "--ron" => { i += 1; let p = std::path::PathBuf::from(&args[i]); let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())); defs.extend(ws_content::parse_list::<SpeciesDef>(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))); name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("ron").into(); }
        "--keys" => { i += 1; keys = args[i].split(',').map(str::to_string).collect(); name = format!("{name}_some"); }
        s => out = s.into() } i += 1; }
    std::fs::create_dir_all(&out).expect("out dir");
    if defs.is_empty() { defs = ws_content::content().registry.species.clone(); }
    if !keys.is_empty() { defs.retain(|d| keys.iter().any(|k| *k == d.key.as_str())); }
    const SAY: [(Anim, Mood); 10] = [(Anim::Idle, Mood::Content), (Anim::Walk, Mood::Content), (Anim::Run, Mood::Content), (Anim::Sit, Mood::Content), (Anim::Sleep, Mood::Content), (Anim::Idle, Mood::Joy), (Anim::Idle, Mood::Anger), (Anim::Idle, Mood::Fear), (Anim::Eat, Mood::Content), (Anim::Idle, Mood::Curiosity)];
    if poses { defs = defs.iter().flat_map(|d| (0..SAY.len()).map(move |i| SpeciesDef { key: Sym::new(&format!("{}_{i}", d.key)), ..d.clone() })).collect(); name += "_poses"; }
    let mut reg = Registry::default(); for d in &defs { reg.insert(Creation::Species(d.clone()), false); } reg.rebuild(&[]);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let parts_gpu = PartGpu::new(&device, &queue, SRGB, DEPTH, DEPTH, 4, true); let view = parts_gpu.view(&device); let mut batch = parts_gpu.batch(&device, entities::MAX_PARTS); let mut blobs = parts_gpu.batch(&device, entities::MAX_BLOBS);
    let sky = SkyState { time: if night { 0.72 } else { 0.13 }, ..SkyState::default() }; entities::set_darkness(if night { 1.0 } else { 0.0 });
    let acts = [(Anim::Walk, Mood::Content), (Anim::Attack, Mood::Anger), (Anim::Run, Mood::Joy), (Anim::Sleep, Mood::Content), (Anim::Fly, Mood::Content), (Anim::Idle, Mood::Fear), (Anim::Eat, Mood::Content), (Anim::Sit, Mood::Curiosity)];
    let tex = |w: u32, h: u32, format, samples, usage| device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None });
    let color = tex(TILE, TILE, SRGB, 4, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()); let depth = tex(TILE, TILE, DEPTH, 4, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
    let resolve = tex(TILE, TILE, SRGB, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC); let rv = resolve.create_view(&Default::default());
    let stride = (TILE * 4).div_ceil(256) * 256;
    let per = COLS * ROWS; let man = if solo { Vec::new() } else { villager(&reg) };
    for (page, chunk) in reg.species.chunks(per).enumerate() {
        let rows = chunk.len().div_ceil(COLS) as u32; let (sw, sh) = (TILE * COLS as u32, TILE * rows); let mut sheet = vec![30u8; (sw * sh * 4) as usize]; let mut names = Vec::new();
        for (k, d) in chunk.iter().enumerate() {
            let ix = page * per + k; let size = d.props.get(Prop::Size) as f32; let scale = if size > 0.0 { 0.25 + 3.75 * size / 100.0 } else { 1.0 };
            let (anim, mood) = if poses { SAY[ix % SAY.len()] } else if act { acts[ix % acts.len()] } else { (Anim::Idle, Mood::Content) }; let speed = match anim { Anim::Walk => 1.6, Anim::Run => 4.5, Anim::Fly => 2.0, _ => 0.0 };
            let e = EntView { light: if night { 0xF1 } else { 0xF0 }, glow: 0, look_at: EntityId::NONE, id: EntityId(10 + ix as u32), def: ix as u16, kind: EntKind::Creature, prev: Vec3::ZERO, pos: Vec3::ZERO, yaw_prev: 3.72, yaw: 3.72, head_pitch: 0.0, scale, speed, anim, mood, mood_strength: 100, flags: 0, tint: 0, hurt: 255, look: 0, thing: Thing::default() };
            let snap = Snapshot { ents: vec![e], ..Snapshot::default() }; let mut ents = Entities::new(); let light = |_: Vec3| (15u8, 0u8); let visible = |_: Vec3, _: f32| true; let mut t = 0.0;
            while t < 1.45 { t += 1.0 / 60.0; ents.build(&EntityFrame { snap: &snap, alpha: 1.0, cam: Vec3::ZERO, time: t, dt: 1.0 / 60.0, registry: &reg, people: &[], light: &light, visible: &visible, part_cap: entities::MAX_PARTS, detail: 96.0 }); }
            // fit the camera to what was really built, antlers, wings and lanterns included
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); for p in &ents.parts { let (c, r) = (Vec3::from(p.pos), Vec3::from(p.half).length() * 0.7); lo = lo.min(c - r); hi = hi.max(c + r); }
            // a villager of 1.75 m beside it; the small ones only see the legs
            let tall = hi.y; let stand = Vec3::new(lo.x - 0.42, 0.0, mix_z(lo.z, hi.z)); if tall > 0.75 && !solo { lo.x -= 0.75; hi.y = hi.y.max(1.8); }
            let low = ents.parts.iter().filter(|q| q.flags & 255 == 0).map(|q| { let r = Quat::from_array(q.quat).inverse() * Vec3::Y; q.pos[1] - (r.abs() * Vec3::from(q.half)).element_sum() * 0.92 }).fold(f32::MAX, f32::min); let flies = d.props.get(Prop::Flying) >= 15 || d.habitat.in_water || d.body.hover > 0 || matches!(d.body.plan, BodyPlan::Mask | BodyPlan::Jelly | BodyPlan::Swarm | BodyPlan::Wisp | BodyPlan::Ray | BodyPlan::Fish); if (low < -0.05 * scale.max(0.6)) || (low > 0.07 * scale.max(0.6) && !flies) { println!("  !! {} {}: lowest part at {low:.2} m", d.key, if low < 0.0 { "sinks" } else { "floats" }); }
            let mid = (lo + hi) * 0.5; let ext = ((hi - lo).x.max((hi - lo).y)).max(0.3); let fov = 24.0f32; let dist = ext * 0.56 / (fov * 0.5).to_radians().tan() + (hi.z - mid.z) * 0.7; let eye = Vec3::new(mid.x + dist * 0.1, mid.y + dist * 0.2, mid.z + dist); let at = Vec3::new(mid.x, mid.y, mid.z);
            ents.build(&EntityFrame { snap: &snap, alpha: 1.0, cam: eye, time: t, dt: 1.0 / 60.0, registry: &reg, people: &[], light: &light, visible: &visible, part_cap: entities::MAX_PARTS, detail: 96.0 });
            let mut parts: Vec<PartInst> = Vec::new(); { let mut b = Builder::new(&mut parts, usize::MAX, Xf::new(glam::Quat::IDENTITY, -eye), 1.0); b.flags = entities::F_NO_SHADOW; b.put(bx([0.0, -0.5, 0.0], [600.0, 1.0, 600.0], 0x7E9A5B).r(0.0).pat(Pattern::Moss, 0x6C8A4E, 45)); }
            // a metre stick with a mark every quarter
            { let mut b = Builder::new(&mut parts, usize::MAX, Xf::new(glam::Quat::IDENTITY, Vec3::new(lo.x - 0.06 * ext, 0.0, mid.z) - eye), 1.0); let n = if ext > 2.0 { 4 } else { 1 }; for q in 0..4 * n { b.put(bx([0.0, 0.125 + 0.25 * q as f32, 0.0], [0.02 * ext, 0.25, 0.02 * ext], if q % 2 == 0 { 0xE8E0D0 } else { 0xB5533E }).r(0.0)); } }
            parts.extend_from_slice(&ents.parts); parts.extend_from_slice(&man.iter().map(|q| { let mut q = *q; q.pos = (Vec3::from(q.pos) + stand - eye).into(); q }).collect::<Vec<_>>());
            let vp: Mat4 = entities::perspective(fov.to_radians(), 1.0, 0.1) * entities::look_at(Vec3::ZERO, at - eye, Vec3::Y); let f = (at - eye).normalize(); let r = f.cross(Vec3::Y).normalize(); let u = r.cross(f);
            let mut s = SceneParams::from_sky(vp, r, u, &sky, 1.45, TILE as f32).tonemapped(); s.fog_col[3] = 0.004;
            view.set(&queue, &s); batch.upload(&queue, &parts); blobs.upload(&queue, &ents.blobs);
            let c = wgpu::Color { r: s.fog_col[0].clamp(0.0, 1.0) as f64, g: s.fog_col[1].clamp(0.0, 1.0) as f64, b: s.fog_col[2].clamp(0.0, 1.0) as f64, a: 1.0 };
            let buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * TILE) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut enc = device.create_command_encoder(&Default::default());
            { let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &color, depth_slice: None, resolve_target: Some(&rv), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Discard } })], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
              parts_gpu.draw(&mut rp, &view, &batch, 0..batch.len, true); parts_gpu.draw_blobs(&mut rp, &view, &blobs, 0..blobs.len); }
            enc.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo { texture: &resolve, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(TILE) } }, wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 });
            queue.submit([enc.finish()]); buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map")); device.poll(wgpu::PollType::wait_indefinitely()).expect("poll"); let data = buf.slice(..).get_mapped_range().expect("range");
            let (ox, oy) = ((k % COLS) as u32 * TILE, (k / COLS) as u32 * TILE); for y in 2..TILE - 2 { let (a, b) = ((y * stride + 8) as usize, (((oy + y) * sw + ox + 2) * 4) as usize); let n = ((TILE - 4) * 4) as usize; sheet[b..b + n].copy_from_slice(&data[a..a + n]); }
            names.push(format!("{} ({:.2} m, {} parts)", d.key, body::dims(&d.body).y * scale, ents.parts.len()));
        }
        let path = out.join(format!("{name}{}{}_{}.png", if night { "_night" } else { "" }, if act { "_act" } else { "" }, page + 1));
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path).expect("png")), sw, sh); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.write_header().expect("head").write_image_data(&sheet).expect("data");
        println!("{}", path.display()); for (r, n) in names.chunks(COLS).enumerate() { println!("  row {}: {}", r + 1, n.join(" | ")); }
    }
}
