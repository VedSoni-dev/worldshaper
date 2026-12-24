//! Renders the cast to PNG files so the look can be judged without the game:
//!   scripts/cargo-lock.sh run --release -p ws-render --example lineup -- <out dir>
//! Writes creatures_N.png and creatures_alive_N.png (eight species a strip), villagers.png, villagers_alive.png, hand.png, fx.png,
//! forming.png, ui.png, icons.png and ingame.png, then prints CPU timings.
//! Everything but ingame.png uses only the entity / particle / forming / icon / UI modules on its own headless device;
//! ingame.png goes through the real `Renderer` and its pass hooks.
use glam::{Mat4, Vec3};
use ws_render::entities::{self, bx, BubbleText, Bubbles, Builder, Entities, EntityFrame, PartBatch, PartGpu, PartInst, PartView, SceneParams, Xf};
use ws_render::forming::{Forming, FormingGpu};
use ws_render::particles::{ParticleGpu, Particles, FX_KEYS};
use ws_render::ui_pass::{FontText, UiPass};
use ws_types::*;
use ws_ui::{Draw, Rect};

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct Gfx { device: wgpu::Device, queue: wgpu::Queue }
fn texture(g: &Gfx, w: u32, h: u32, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    g.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None })
}
fn read(g: &Gfx, tex: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
    let stride = (w * 4).div_ceil(256) * 256;
    let buf = g.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = g.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    g.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    g.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = buf.slice(..).get_mapped_range().expect("range");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { out.extend_from_slice(&data[(y * stride) as usize..(y * stride + w * 4) as usize]); }
    out
}
fn save(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).expect("create png")), w, h);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().expect("png header").write_image_data(rgba).expect("png data");
    println!("wrote {}", path.display());
}

/// A little studio: ground, sky, parts, blob shadows, ghosts and particles into a 4x MSAA sRGB image.
struct Studio { parts: PartGpu, particles: ParticleGpu, forming: FormingGpu, view: PartView, batch: PartBatch, blobs: PartBatch }
impl Studio {
    fn new(g: &Gfx) -> Self { let parts = PartGpu::new(&g.device, &g.queue, SRGB, DEPTH, DEPTH, 4, true); Studio { view: parts.view(&g.device), batch: parts.batch(&g.device, entities::MAX_PARTS), blobs: parts.batch(&g.device, entities::MAX_BLOBS), parts, particles: ParticleGpu::new(&g.device, SRGB, Some(DEPTH), 4, true), forming: FormingGpu::new(&g.device, SRGB, Some(DEPTH), 4, true) } }
    fn shoot(&mut self, g: &Gfx, w: u32, h: u32, scene: &SceneParams, parts: &[PartInst], blobs: &[PartInst], fx: Option<(&Particles, &Forming)>) -> Vec<u8> {
        let color = texture(g, w, h, SRGB, 4, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let depth = texture(g, w, h, DEPTH, 4, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let resolve = texture(g, w, h, SRGB, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let rv = resolve.create_view(&Default::default());
        self.view.set(&g.queue, scene); self.batch.upload(&g.queue, parts); self.blobs.upload(&g.queue, blobs);
        if let Some((p, f)) = fx { self.particles.upload(&g.queue, &p.inst); self.forming.upload(&g.queue, &f.ghosts); }
        // the sky is the fog colour, tonemapped the way the shader does it
        let t = |x: f32| (if x < 0.8 { x } else { 0.8 + 0.2 * (1.0 - (-(x - 0.8) / 0.2).exp()) }).clamp(0.0, 1.0) as f64;
        let sky = wgpu::Color { r: t(scene.fog_col[0]), g: t(scene.fog_col[1]), b: t(scene.fog_col[2]), a: 1.0 };
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &color, depth_slice: None, resolve_target: Some(&rv), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(sky), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            self.parts.draw(&mut rp, &self.view, &self.batch, 0..self.batch.len, true);
            self.parts.draw_blobs(&mut rp, &self.view, &self.blobs, 0..self.blobs.len);
            if fx.is_some() { self.forming.draw(&mut rp, &self.view); self.particles.draw(&mut rp, &self.view); }
        }
        g.queue.submit([enc.finish()]);
        read(g, &resolve, w, h)
    }
}

struct Cam { eye: Vec3, at: Vec3, fov: f32 }
impl Cam {
    fn view_proj(&self, aspect: f32) -> Mat4 { entities::perspective(self.fov.to_radians(), aspect, 0.1) * entities::look_at(Vec3::ZERO, self.at - self.eye, Vec3::Y) }
    fn scene(&self, aspect: f32, sky: &SkyState, time: f32, h: f32) -> SceneParams {
        let f = (self.at - self.eye).normalize(); let r = f.cross(Vec3::Y).normalize(); let u = r.cross(f);
        let mut s = SceneParams::from_sky(self.view_proj(aspect), r, u, sky, time, h).tonemapped();
        s.fog_col[3] = 0.006; s
    }
}
fn ground(parts: &mut Vec<PartInst>, cam: Vec3) {
    let mut b = Builder::new(parts, usize::MAX, Xf::new(glam::Quat::IDENTITY, -cam), 1.0);
    b.flags = entities::F_NO_SHADOW;
    b.put(bx([0.0, -0.5, 0.0], [600.0, 1.0, 600.0], 0x7E9A5B).r(0.0).pat(Pattern::Moss, 0x6C8A4E, 45));
}
fn ent(id: u32, kind: EntKind, def: u16, look: u16, pos: Vec3, yaw: f32, anim: Anim, mood: Mood, k: u8) -> EntView {
    let speed = match anim { Anim::Walk => 1.6, Anim::Run => 4.5, Anim::Swim | Anim::Fly => 2.0, _ => 0.0 };
    EntView { light: 0xF0, glow: 0, look_at: EntityId::NONE, id: EntityId(id), def, kind, prev: pos, pos, yaw_prev: yaw, yaw, head_pitch: 0.0, scale: 1.0, speed, anim, mood, mood_strength: k, flags: 0, tint: 0, hurt: 255, look, thing: Thing::default() }
}
/// Run the entity builder for a second and a half so gaits and blends settle, then return its lists.
fn settle(ents: &mut Entities, snap: &Snapshot, reg: &Registry, people: &[Appearance], cam: Vec3, until: f32) {
    let light = |_: Vec3| (15u8, 0u8); let visible = |_: Vec3, _: f32| true;
    let mut t = 0.0;
    while t < until { t += 1.0 / 60.0; ents.build(&EntityFrame { snap, alpha: 1.0, cam, time: t, dt: 1.0 / 60.0, registry: reg, people, light: &light, visible: &visible, part_cap: entities::MAX_PARTS, detail: 96.0 }); }
}

fn villagers() -> Vec<Appearance> {
    let skins = [0xF2D0B0, 0xE0AC84, 0xC98E68, 0xA86E4B, 0x7A4E36, 0x5A3A2A]; let hairs = [0x2A2220, 0x5A3A22, 0x8A5A2E, 0xC9A45A, 0xB5532E, 0xD8D4CC, 0x6E6A70];
    let tops = [0x54718A, 0x8A5A54, 0x6B8A5A, 0xB58A4A, 0x7A6A9A, 0x4A7A78, 0xA86A6A, 0x5A6470]; let bottoms = [0x4A4640, 0x5A4A3A, 0x3E4A5A, 0x6A5A48]; let accents = [0xD9A441, 0xC9584A, 0x6FB5A0, 0xE8D9B0, 0x8A6ABF, 0x4F8FBF];
    let beards = [0, 2, 0, 0, 3, 0, 1, 0, 4, 0, 0, 2]; let hats = [0, 1, 0, 3, 0, 2, 6, 0, 4, 5, 7, 8]; let cloaks = [0, 0, 1, 0, 3, 0, 0, 2, 0, 0, 3, 1];
    (0..12usize).map(|i| Appearance { height_pct: [100, 92, 108, 86, 104, 96, 112, 78, 100, 94, 106, 98][i], build_pct: [100, 118, 88, 100, 125, 92, 104, 96, 82, 112, 100, 90][i], skin: skins[(i * 5 + 1) % 6], hair: hairs[(i * 3 + 2) % 7], eyes: [0x3E5C52, 0x5A4632, 0x4A6A8A, 0x6A5A3A][i % 4],
        top: tops[i % 8], bottom: bottoms[i % 4], accent: accents[(i * 5) % 6], shoes: 0x33291F, face: (i % 8) as u8, hair_style: ((i * 5 + 1) % 9) as u8, beard: beards[i], outfit: (i % 8) as u8, hat: hats[i], cloak: cloaks[i] }).collect()
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "target/lineup".into()));
    std::fs::create_dir_all(&out).expect("out dir");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let g = Gfx { device, queue };
    let content = ws_content::content();
    let reg = &content.registry;
    if !content.errors.is_empty() { println!("{} content errors (first: {})", content.errors.len(), content.errors[0]); }
    let people = villagers();
    let mut studio = Studio::new(&g);
    let sky = SkyState { time: 0.13, ..SkyState::default() };

    // ---- creatures: seven to a strip beside a 1.75 m villager, at the scale the sim gives them (Size prop), standing and acting ----
    let n = reg.species.len(); let cols = 7usize;
    let (w, h) = (2400u32, 800u32);
    let acts = [(Anim::Walk, Mood::Content), (Anim::Eat, Mood::Content), (Anim::Run, Mood::Joy), (Anim::Sleep, Mood::Content), (Anim::Attack, Mood::Anger), (Anim::Idle, Mood::Fear), (Anim::Sit, Mood::Curiosity), (Anim::Fly, Mood::Content), (Anim::Idle, Mood::Sorrow), (Anim::Swim, Mood::Content), (Anim::Idle, Mood::Joy), (Anim::Worship, Mood::Awe), (Anim::Talk, Mood::Content), (Anim::Dead, Mood::Content), (Anim::Idle, Mood::Anger), (Anim::Walk, Mood::Curiosity)];
    let sim_scale = |i: usize| { let size = reg.eff_species.get(i).map(|p| p.get(Prop::Size)).unwrap_or(0) as f32; if size > 0.0 { 0.25 + 3.75 * size / 100.0 } else { 1.0 } };
    for alive in [false, true] { for strip in 0..n.div_ceil(cols) {
        let ids: Vec<usize> = (strip * cols..((strip + 1) * cols).min(n)).collect();
        // spacing and camera follow the biggest animal of the strip
        let widths: Vec<f32> = ids.iter().map(|&i| { let d = ws_render::entities::body::dims(&reg.species[i].body) * sim_scale(i); d.x.max(d.z).max(0.6) + 0.7 }).collect();
        let tallest = ids.iter().map(|&i| ws_render::entities::body::dims(&reg.species[i].body).y * sim_scale(i)).fold(1.9f32, f32::max);
        let total: f32 = widths.iter().sum::<f32>() + 1.4;
        let dist = (total * 0.5 / ((10.5f32).to_radians().tan() * w as f32 / h as f32)).max(tallest * 0.62 / (10.5f32).to_radians().tan()) + 1.0;
        let cam = Cam { eye: Vec3::new(total * 0.03, tallest * 0.5 + dist * 0.1, dist), at: Vec3::new(0.0, tallest * 0.42, 0.0), fov: 21.0 };
        let mut snap = Snapshot::default(); let mut x = -total * 0.5;
        snap.ents.push(ent(1, EntKind::Villager, 0, 0, Vec3::new(x + 0.5, 0.0, 0.0), 3.3, Anim::Idle, Mood::Content, 0)); x += 1.4;
        for (k, &i) in ids.iter().enumerate() { let (a, m) = if alive { acts[(i + strip * 3) % acts.len()] } else { (Anim::Idle, Mood::Content) };
            let pos = Vec3::new(x + widths[k] * 0.5, if a == Anim::Fly { 0.6 } else { 0.0 }, 0.0); x += widths[k];
            snap.ents.push(EntView { scale: sim_scale(i), ..ent(10 + i as u32, EntKind::Creature, i as u16, 0, pos, 3.65, a, m, if m == Mood::Content { 0 } else { 100 }) }); }
        let mut ents = Entities::new(); settle(&mut ents, &snap, reg, &people, cam.eye, 1.45);
        let mut parts = Vec::new(); ground(&mut parts, cam.eye); parts.extend_from_slice(&ents.parts);
        let img = studio.shoot(&g, w, h, &cam.scene(w as f32 / h as f32, &sky, 1.45, h as f32), &parts, &ents.blobs, None);
        let name = format!("creatures{}_{}.png", if alive { "_alive" } else { "" }, strip + 1);
        save(&out.join(&name), w, h, &img);
        println!("{name}: {}", ids.iter().map(|&i| format!("{} {:.2}m", reg.species[i].key, ws_render::entities::body::dims(&reg.species[i].body).y * sim_scale(i))).collect::<Vec<_>>().join(", "));
    } }

    // ---- villagers ----
    let vcam = Cam { eye: Vec3::new(0.8, 2.3, 13.5), at: Vec3::new(0.0, 0.95, 0.0), fov: 26.0 };
    let (vw, vh) = (2400u32, 900u32);
    let vacts = [(Anim::Walk, Mood::Content), (Anim::Talk, Mood::Joy), (Anim::Work, Mood::Content), (Anim::Worship, Mood::Awe), (Anim::Sit, Mood::Content), (Anim::Eat, Mood::Content), (Anim::Run, Mood::Fear), (Anim::Idle, Mood::Anger), (Anim::Idle, Mood::Sorrow), (Anim::Attack, Mood::Anger), (Anim::Sleep, Mood::Content), (Anim::Idle, Mood::Joy)];
    let mut ui_scene: Option<(Vec<u8>, Entities, Mat4)> = None;
    for (name, alive) in [("villagers.png", false), ("villagers_alive.png", true)] {
        let mut snap = Snapshot::default();
        for i in 0..12usize { let (a, m) = if alive { vacts[i] } else { (Anim::Idle, Mood::Content) };
            let mut e = ent(100 + i as u32, EntKind::Villager, 0, i as u16, Vec3::new((i as f32 - 5.5) * 1.12, 0.0, if i % 2 == 0 { 0.0 } else { -0.5 }), 3.3 + (i as f32 - 5.5) * 0.03, a, m, if m == Mood::Content { 0 } else { 100 });
            if !alive && i % 3 == 1 { e.thing = [Thing::item(Sym::new("axe")), Thing::item(Sym::new("bread")), Thing::block(Sym::new("lantern")), Thing::item(Sym::new("history_book"))][(i / 3) % 4]; }
            snap.ents.push(e); }
        let mut ents = Entities::new(); settle(&mut ents, &snap, reg, &people, vcam.eye, 1.45);
        let mut parts = Vec::new(); ground(&mut parts, vcam.eye); parts.extend_from_slice(&ents.parts);
        let img = studio.shoot(&g, vw, vh, &vcam.scene(vw as f32 / vh as f32, &sky, 1.45, vh as f32), &parts, &ents.blobs, None);
        save(&out.join(name), vw, vh, &img);
        println!("{name}: {} parts", ents.parts.len());
        if !alive { ui_scene = Some((img, ents, vcam.view_proj(vw as f32 / vh as f32))); }
    }

    // ---- first-person hand: empty, tool, block, food ----
    {
        let mut ents = Entities::new(); let (hw, hh) = (1200u32, 675u32);
        let mut sheet = vec![0u8; (hw * 2 * hh * 2 * 4) as usize]; let mut hand = Vec::new();
        let light = |_: Vec3| (15u8, 0u8); let visible = |_: Vec3, _: f32| true;
        let snap = Snapshot::default();
        let held = [Thing::default(), Thing::item(Sym::new("pick")), Thing::block(Sym::new("meadow_turf")), Thing::item(Sym::new("bread"))];
        let vp = entities::hand_proj(hw as f32 / hh as f32);
        let mut s = SceneParams::from_sky(vp, Vec3::X, Vec3::Y, &sky, 0.0, hh as f32).tonemapped(); s.fog_col = [0.45, 0.6, 0.42, 0.0];
        for (i, t) in held.into_iter().enumerate() {
            for k in 0..30 { ents.build_hand(&mut hand, &EntityFrame { snap: &snap, alpha: 1.0, cam: Vec3::ZERO, time: k as f32 / 30.0 + i as f32 * 3.0, dt: 1.0 / 30.0, registry: reg, people: &people, light: &light, visible: &visible, part_cap: 4096, detail: 96.0 }, &people[i * 3], t, true); }
            let img = studio.shoot(&g, hw, hh, &s, &hand, &[], None);
            let (ox, oy) = ((i as u32 % 2) * hw, (i as u32 / 2) * hh);
            for y in 0..hh { let d = (((oy + y) * hw * 2 + ox) * 4) as usize; let a = (y * hw * 4) as usize; sheet[d..d + (hw * 4) as usize].copy_from_slice(&img[a..a + (hw * 4) as usize]); }
        }
        save(&out.join("hand.png"), hw * 2, hh * 2, &sheet);
    }

    // ---- effects: every fx key in two rows, then forming and the law ripple ----
    {
        let (fw, fh) = (2400u32, 1000u32); let fcam = Cam { eye: Vec3::new(0.0, 4.2, 15.5), at: Vec3::new(0.0, 1.0, 0.0), fov: 30.0 };
        let dusk = SkyState { time: 0.47, ..SkyState::default() };
        let mut p = Particles::new(); let mut f = Forming::new(); let mut ents = Entities::new();
        let cell = |i: usize| Vec3::new(((i % 11) as f32 - 5.0) * 2.1, 0.7, (i / 11) as f32 * -4.5 + 2.0);
        let mut t = 0.0;
        while t < 1.0 { t += 1.0 / 60.0;
            // staggered so each effect is caught mid-flight
            for (i, k) in FX_KEYS.iter().enumerate() { let at = 1.0 - 0.22 - (i % 3) as f32 * 0.1; if t >= at && t - 1.0 / 60.0 < at { p.fx_str(cell(i), k, if matches!(*k, "dust" | "crumble" | "leaves" | "petals" | "glow_motes" | "ripple") { [0xB8A27A, 0x8D8579, 0x6F9A54, 0xF0A8B8, 0xF4E08A, 0x6FC7B5][i % 6] } else { 0 }, 12); } }
            p.update(1.0 / 60.0, [0.4, 0.1]); }
        p.build(fcam.eye);
        let mut parts = Vec::new(); ground(&mut parts, fcam.eye);
        { let mut b = Builder::new(&mut parts, usize::MAX, Xf::new(glam::Quat::IDENTITY, -fcam.eye), 1.0); for i in 0..22 { let c = cell(i); b.put(bx([c.x, 0.05, c.z], [0.5, 0.1, 0.5], 0x6A6860).r(0.5)); } }
        let img = studio.shoot(&g, fw, fh, &fcam.scene(fw as f32 / fh as f32, &dusk, t, fh as f32), &parts, &[], Some((&p, &f)));
        save(&out.join("fx.png"), fw, fh, &img);
        println!("fx.png: {} particles; front row then back row, left to right: {:?}", p.len(), FX_KEYS);
        // forming: a block half gathered, a creature resolving, one fizzling, and a law ripple behind
        p.clear();
        f.start(Vec3::new(-4.0, 0.6, 2.0), 1.0, ThingKind::Block, 60, 0, 0.0); f.start(Vec3::new(0.0, 0.8, 2.0), 1.4, ThingKind::Creature, 23, 0, 0.0); f.start(Vec3::new(4.0, 0.6, 2.0), 1.0, ThingKind::Spell, 60, 0, 0.0);
        let mut t = 0.0; let mut rippled = false;
        while t < 1.35 { t += 1.0 / 60.0; if t > 0.25 && !rippled { rippled = true; f.ripple(Vec3::new(0.0, 0.0, -9.0), 0, &mut p); }
            if t > 1.2 { f.fizzle(Vec3::new(4.0, 0.6, 2.0), t); }
            f.update(t, 1.0 / 60.0, fcam.eye, &mut p, &mut ents); p.update(1.0 / 60.0, [0.4, 0.1]); }
        p.build(fcam.eye);
        let mut parts = Vec::new(); ground(&mut parts, fcam.eye);
        let img = studio.shoot(&g, fw, fh, &fcam.scene(fw as f32 / fh as f32, &dusk, t, fh as f32), &parts, &[], Some((&p, &f)));
        save(&out.join("forming.png"), fw, fh, &img);
        println!("forming.png: {} particles, {} sites", p.len(), f.len());
    }

    // ---- interface: icons, glass, shadows, glyphs, person previews and bubbles over the villagers ----
    let (bg, ents, vp) = ui_scene.expect("villagers rendered");
    let scale = 2.0f32; let (cw, ch) = (vw as f32 / scale, vh as f32 / scale);
    let mut ui = UiPass::new(&g.device, &g.queue, SRGB);
    ui.image(&g.device, &g.queue, 1, vw, vh, &bg);
    // a cheap blur of the scene stands in for the renderer's backdrop
    let (bw, bh) = (vw / 16, vh / 16); let mut small = vec![0u8; (bw * bh * 4) as usize];
    for y in 0..bh { for x in 0..bw { let mut acc = [0u32; 3]; for dy in 0..16 { for dx in 0..16 { let i = (((y * 16 + dy) * vw + x * 16 + dx) * 4) as usize; for c in 0..3 { acc[c] += bg[i + c] as u32; } } } let o = ((y * bw + x) * 4) as usize; for c in 0..3 { small[o + c] = (acc[c] / 256) as u8; } small[o + 3] = 255; } }
    let blur = texture(&g, bw, bh, SRGB, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    g.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &blur, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &small, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bw * 4), rows_per_image: Some(bh) }, wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 });
    ui.set_backdrop(&g.device, &blur.create_view(&Default::default()));
    let mut text = FontText::new(); let mut bubbles = Bubbles::default();
    for (i, (line, mood)) in [("Morning! The woolbacks got into the gourds again.", Mood::Joy), ("...", Mood::Content), ("The moon is a god. Tam said so.", Mood::Awe), ("Who took my axe?", Mood::Anger), ("I miss the old well.", Mood::Sorrow)].into_iter().enumerate() { bubbles.say(EntityId(100 + [1, 3, 5, 8, 10][i] as u32), line, mood); }
    let all: Vec<Thing> = reg.items.iter().map(|d| Thing::item(d.key)).chain(reg.blocks.iter().skip(1).filter(|d| d.key.is_some()).map(|d| Thing::block(d.key))).chain(reg.species.iter().map(|d| Thing::creature(d.key))).chain(reg.spells.iter().map(|d| Thing::spell(d.key))).chain(reg.structures.iter().take(1).map(|d| Thing { kind: ThingKind::Building, key: d.key })).collect();
    let target = texture(&g, vw, vh, SRGB, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
    let tv = target.create_view(&Default::default());
    let every = Rect::EVERYTHING;
    // two frames: icons are queued on the first and drawn from the second
    for frame in 0..3 {
        let mut list: Vec<Draw> = Vec::new();
        list.push(Draw::Image { r: Rect::new(0.0, 0.0, cw, ch), id: 1, radius: 0.0, clip: every });
        text.fonts.begin(scale, 1.0);
        bubbles.draw(if frame == 0 { 0.5 } else { 0.0 }, &ents, vcam.eye, vp, [cw, ch], &mut text, &mut list);
        // hotbar
        let (sx, sy) = (cw * 0.5 - 9.0 * 26.0, ch - 68.0);
        list.push(Draw::Shadow { r: Rect::new(sx - 8.0, sy - 6.0, 9.0 * 52.0 + 12.0, 64.0), radius: 14.0, blur: 12.0, color: [0, 0, 0, 64], clip: every });
        list.push(Draw::Glass { r: Rect::new(sx - 8.0, sy - 8.0, 9.0 * 52.0 + 12.0, 64.0), radius: 14.0, tint: [20, 22, 26, 140], clip: every });
        for i in 0..9usize { let r = Rect::new(sx + i as f32 * 52.0, sy, 48.0, 48.0);
            list.push(Draw::Box { r, radius: 10.0, fill: [255, 255, 255, if i == 2 { 40 } else { 20 }], fill2: [255, 255, 255, if i == 2 { 40 } else { 20 }], border: if i == 2 { [240, 180, 92, 255] } else { [255, 255, 255, 26] }, border_w: if i == 2 { 2.0 } else { 1.0 }, clip: every });
            if let Some(t) = all.get(i * 7 % all.len().max(1)) { list.push(Draw::Icon { r: r.inset(4.0), thing: *t, dim: i == 7, clip: every }); }
            text.draw(&format!("{}", (i * 13 + 3) % 64 + 1), Rect::new(r.x + 28.0, r.y + 30.0, 20.0, 16.0), [244, 241, 234, 255], every, &mut list); }
        // a sheet with the player preview
        let panel = Rect::new(24.0, 24.0, 300.0, 250.0);
        list.push(Draw::Shadow { r: panel.offset(0.0, 4.0), radius: 20.0, blur: 12.0, color: [0, 0, 0, 64], clip: every });
        list.push(Draw::Glass { r: panel, radius: 20.0, tint: [20, 22, 26, 184], clip: every });
        list.push(Draw::Box { r: panel, radius: 20.0, fill: [0; 4], fill2: [0; 4], border: [255, 255, 255, 26], border_w: 1.0, clip: every });
        text.draw("Wanderer", Rect::new(48.0, 40.0, 200.0, 20.0), [244, 241, 234, 255], every, &mut list);
        for i in 0..3usize { let r = Rect::new(40.0 + i as f32 * 92.0, 66.0, 84.0, 150.0); list.push(Draw::Box { r, radius: 12.0, fill: [255, 255, 255, 20], fill2: [255, 255, 255, 8], border: [255, 255, 255, 26], border_w: 1.0, clip: every }); list.push(Draw::Person { r: r.inset(4.0), look: Box::new(people[i * 4 + 2].clone()), yaw: -0.5 + i as f32 * 0.5, clip: every }); }
        let btn = Rect::new(40.0, 226.0, 120.0, 36.0);
        list.push(Draw::Box { r: btn, radius: 8.0, fill: [240, 180, 92, 255], fill2: [240, 180, 92, 255], border: [0; 4], border_w: 0.0, clip: every }); text.draw("Play", Rect::new(btn.x + 46.0, btn.y + 9.0, 60.0, 18.0), [26, 20, 8, 255], every, &mut list);
        let b2 = Rect::new(168.0, 226.0, 140.0, 36.0);
        list.push(Draw::Box { r: b2, radius: 8.0, fill: [255, 255, 255, 20], fill2: [255, 255, 255, 20], border: [255, 255, 255, 26], border_w: 1.0, clip: every }); text.draw("Change look", Rect::new(b2.x + 30.0, b2.y + 9.0, 100.0, 18.0), [244, 241, 234, 255], Rect::new(b2.x, b2.y, 96.0, 36.0), &mut list);
        ui.begin(1.2);
        let dirty = text.fonts.take_dirty(); ui.upload_atlas(&g.queue, 1, text.fonts.atlas(), dirty);
        ui.add(&list, scale, true); ui.finish(&g.device, &g.queue, (vw, vh));
        let mut enc = g.device.create_command_encoder(&Default::default());
        ui.offscreen(&g.queue, &mut enc, reg);
        { let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &tv, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None }); ui.draw(&mut rp); }
        g.queue.submit([enc.finish()]);
        if frame == 2 { println!("ui.png: {} instances in {} draw calls, {} bubbles", ui.stats.0, ui.stats.1, bubbles.len()); }
    }
    save(&out.join("ui.png"), vw, vh, &read(&g, &target, vw, vh));

    // ---- icon sheet: everything the registry holds ----
    let t0 = std::time::Instant::now();
    let mut frames = 0;
    loop { for t in &all { ui.icons.uv(*t); } if ui.icons.pending() == 0 { break; } let mut enc = g.device.create_command_encoder(&Default::default()); ui.icons.update(&g.queue, &mut enc, reg); g.queue.submit([enc.finish()]); frames += 1; if frames > 200 { break; } }
    g.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let atlas_px = ws_render::icons::ICON_ATLAS_PX; let px = ws_render::icons::ICON_PX; let colsn = ws_render::icons::ICON_COLS as usize;
    let atlas = read(&g, &ui.icons.texture, atlas_px, atlas_px);
    println!("icons: {} things, {} rendered in {} frames, {:.1} ms total", all.len(), ui.icons.rendered, frames, t0.elapsed().as_secs_f64() * 1000.0);
    let rows_used = all.len().div_ceil(colsn).max(1) as u32; let (sw, sh) = (atlas_px, rows_used * px);
    let mut sheet = vec![0u8; (sw * sh * 4) as usize];
    let to_srgb = |v: f32| (v.max(0.0).powf(1.0 / 2.2) * 255.0).min(255.0) as u8; let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
    for (i, t) in all.iter().enumerate() {
        let Some(uv) = ui.icons.uv(*t) else { continue };
        let (ax, ay) = ((uv[0] * atlas_px as f32).round() as u32, (uv[1] * atlas_px as f32).round() as u32); let (dx, dy) = ((i % colsn) as u32 * px, (i / colsn) as u32 * px);
        for y in 0..px { for x in 0..px { let s = (((ay + y) * atlas_px + ax + x) * 4) as usize; let d = (((dy + y) * sw + dx + x) * 4) as usize;
            // premultiplied over a slot-coloured checker so both light and dark icons can be judged
            let a = atlas[s + 3] as f32 / 255.0; let bgc = if ((i % colsn) + (i / colsn)).is_multiple_of(2) { [0x24u8, 0x26, 0x2C] } else { [0x2E, 0x31, 0x38] };
            for c in 0..3 { sheet[d + c] = to_srgb(lin(atlas[s + c]) + lin(bgc[c]) * (1.0 - a)); } sheet[d + 3] = 255; } }
    }
    save(&out.join("icons.png"), sw, sh, &sheet);
    materials(&g, &out);
    drop(ui); drop(studio);
    ingame(&out, &people);
    bench(&people);
}

/// The same pieces inside the real frame: the renderer's own targets, lighting, shadow stage, post and UI stage.
fn ingame(out: &std::path::Path, people: &[Appearance]) {
    let (w, h) = (1600u32, 900u32);
    let mut r = match ws_render::Renderer::new(None, w, h, &AppSettings::default()) { Ok(r) => r, Err(e) => { println!("ingame.png skipped: {e}"); return; } };
    let reg = std::sync::Arc::new(ws_content::content().registry.clone());
    r.registry(reg.clone()); r.people(std::sync::Arc::new(people.to_vec()));
    let eye = Vec3::new(0.5, 121.7, 0.5);
    let feet = eye - Vec3::Y * 1.6;
    let mut snap = Snapshot { sky: SkyState { time: 0.12, ..SkyState::default() }, player: PlayerView { pos: feet, prev: feet, eye: 1.6, on_ground: true, ..PlayerView::default() }, ..Snapshot::default() };
    snap.hud = std::sync::Arc::new(HudView { slots: vec![ItemStack::new(Thing::item(Sym::new("pick")), 1)], ..HudView::default() });
    let n = reg.species.len().min(7);
    for i in 0..n { snap.ents.push(ent(10 + i as u32, EntKind::Creature, i as u16, 0, Vec3::new((i as f32 - 3.0) * 2.2, 120.1, -9.0), 3.5, [Anim::Idle, Anim::Walk, Anim::Eat][i % 3], Mood::Content, 0)); }
    for i in 0..5usize { snap.ents.push(ent(100 + i as u32, EntKind::Villager, 0, i as u16, Vec3::new((i as f32 - 2.0) * 1.3, 120.1, -5.0), 3.4, if i == 1 { Anim::Talk } else { Anim::Idle }, if i == 3 { Mood::Joy } else { Mood::Content }, 100)); }
    snap.ents.push(EntView { thing: Thing::item(Sym::new("bread")), ..ent(200, EntKind::Item, 0, 0, Vec3::new(1.5, 120.1, -3.0), 0.0, Anim::Idle, Mood::Content, 0) });
    snap.ents.push(EntView { thing: Thing::block(Sym::new("plank")), ..ent(201, EntKind::FallingBlock, 0, 0, Vec3::new(-2.5, 120.6, -3.5), 0.0, Anim::Idle, Mood::Content, 0) });
    r.event(&RenderEvent::Bubble { who: EntityId(101), text: "Are you a statue?".into(), mood: Mood::Curiosity });
    let mut text = FontText::new();
    let mut stats = Default::default();
    for frame in 0..90 {
        let t = frame as f32 / 60.0;
        if frame == 40 { r.event(&RenderEvent::Fx { at: Vec3::new(1.5, 120.8, -3.0), fx: Sym::new("hearts"), color: 0, n: 8 }); r.event(&RenderEvent::Forming { at: Vec3::new(3.0, 120.7, -4.0), size: 1.0, kind: ThingKind::Block, ticks: 40, color: 0 }); r.event(&RenderEvent::Fx { at: Vec3::new(-2.5, 120.3, -3.5), fx: Sym::new("crumble"), color: 0x8A6A45, n: 8 }); }
        let scale = 1.25; text.fonts.begin(scale, 1.0);
        let mut list = ws_ui::DrawList { items: Vec::new(), scale, atlas_dirty: None };
        let (cw, ch) = (w as f32 / scale, h as f32 / scale); let every = Rect::EVERYTHING;
        let bar = Rect::new(cw * 0.5 - 150.0, ch - 60.0, 300.0, 44.0);
        list.items.push(Draw::Glass { r: bar, radius: 12.0, tint: [20, 22, 26, 140], clip: every });
        for i in 0..5usize { let s = Rect::new(bar.x + 8.0 + i as f32 * 58.0, bar.y + 4.0, 36.0, 36.0); list.items.push(Draw::Box { r: s, radius: 10.0, fill: [255, 255, 255, 20], fill2: [255, 255, 255, 20], border: [255, 255, 255, 26], border_w: 1.0, clip: every }); if let Some(d) = reg.items.get(i * 9) { list.items.push(Draw::Icon { r: s.inset(3.0), thing: Thing::item(d.key), dim: false, clip: every }); } }
        text.draw("Wrenfold, day 1", Rect::new(16.0, 12.0, 200.0, 20.0), [244, 241, 234, 255], every, &mut list.items);
        list.atlas_dirty = text.fonts.take_dirty();
        stats = r.frame(&ws_render::FrameInput { snap: &snap, alpha: 1.0, cam: ws_render::Camera { pos: eye, yaw: 0.0, pitch: -0.12, fov_deg: 75.0, third_person: false }, time: t, dt: 1.0 / 60.0, ui: Some(&list), atlas: text.fonts.atlas(), hide_hand: false });
    }
    let img = r.capture(w, h);
    if img.len() == (w * h * 4) as usize { save(&out.join("ingame.png"), w, h, &img); } else { println!("ingame.png: capture returned {} bytes", img.len()); }
    println!("ingame: {stats:?}");
    for p in r.pass_stats() { println!("  {:>12}: {:.3} ms gpu", p.name, p.gpu_ms); }
}

/// CPU cost of the per-frame work, worst case sizes.
fn bench(people: &[Appearance]) {
    let reg = &ws_content::content().registry; let n = reg.species.len().max(1);
    let mut snap = Snapshot::default();
    for i in 0..600usize { snap.ents.push(ent(1000 + i as u32, EntKind::Creature, (i % n) as u16, 0, Vec3::new((i % 30) as f32 * 2.0 - 30.0, 0.0, (i / 30) as f32 * -2.0), i as f32, [Anim::Walk, Anim::Idle, Anim::Run, Anim::Eat][i % 4], Mood::Content, 0)); }
    for i in 0..64usize { snap.ents.push(ent(5000 + i as u32, EntKind::Villager, 0, (i % people.len()) as u16, Vec3::new(i as f32 - 32.0, 0.0, 4.0), 3.0, Anim::Walk, Mood::Joy, 80)); }
    let light = |_: Vec3| (15u8, 0u8); let visible = |_: Vec3, _: f32| true;
    let mut ents = Entities::new(); let cam = Vec3::new(0.0, 6.0, 14.0);
    let frame = |ents: &mut Entities, t: f32| ents.build(&EntityFrame { snap: &snap, alpha: 0.5, cam, time: t, dt: 1.0 / 60.0, registry: reg, people, light: &light, visible: &visible, part_cap: entities::MAX_PARTS, detail: 48.0 });
    for i in 0..30 { frame(&mut ents, i as f32 / 60.0); }
    let t0 = std::time::Instant::now(); for i in 0..200 { frame(&mut ents, 0.5 + i as f32 / 60.0); }
    println!("bench entities: 600 creatures + 64 villagers -> {} parts, {:.3} ms per frame", ents.parts.len(), t0.elapsed().as_secs_f64() * 1000.0 / 200.0);
    let mut p = Particles::new(); let mut i = 0; while p.len() < ws_render::particles::MAX_PARTICLES { p.fx_str(Vec3::new((i % 50) as f32, 1.0, 0.0), FX_KEYS[i % FX_KEYS.len()], 0, 32); i += 1; }
    let t0 = std::time::Instant::now(); for k in 0..200 { if p.len() < 15_000 { for j in 0..40 { p.fx_str(Vec3::new(j as f32, 1.0, k as f32 * 0.1), "confetti", 0, 32); } } p.update(1.0 / 60.0, [0.4, 0.1]); p.build(cam); }
    println!("bench particles: {} live, update + build {:.3} ms per frame", p.len(), t0.elapsed().as_secs_f64() * 1000.0 / 200.0);
}

/// Every Valley material, edge, ink and mark of docs/build/ui-materials.md on one board.
fn materials(g: &Gfx, out: &std::path::Path) {
    use ws_ui::{Edge, InkKind, Stuff, SIDES_ALL};
    let (w, h) = (2400u32, 1500u32); let scale = 2.0f32; let every = Rect::EVERYTHING;
    let mut ui = UiPass::new(&g.device, &g.queue, SRGB); let mut text = FontText::new(); text.fonts.begin(scale, 1.0);
    let mut list: Vec<Draw> = Vec::new();
    list.push(Draw::Box { r: Rect::new(0.0, 0.0, 1200.0, 750.0), radius: 0.0, fill: [86, 104, 84, 255], fill2: [58, 72, 66, 255], border: [0; 4], border_w: 0.0, clip: every });
    let stuffs = [Stuff::Paper, Stuff::Leather, Stuff::Canvas, Stuff::Wood, Stuff::Stone, Stuff::Hide, Stuff::Brass, Stuff::Cloth];
    let edges = [Edge::Deckle, Edge::Stitched, Edge::Stitched, Edge::Straight, Edge::Chipped, Edge::Torn, Edge::Straight, Edge::Notched];
    for (i, (st, ed)) in stuffs.into_iter().zip(edges).enumerate() {
        let r = Rect::new(30.0 + (i % 4) as f32 * 290.0, 30.0 + (i / 4) as f32 * 190.0, 250.0, 150.0);
        let r = if st == Stuff::Cloth { Rect::new(r.x + 90.0, r.y, 60.0, 150.0) } else { r };
        list.push(Draw::Sheet { r, rot: (i as f32 - 3.5) * 0.012, radius: if st == Stuff::Brass { 12.0 } else { 4.0 }, stuff: st, edge: ed, sides: SIDES_ALL, seed: 11 + i as u32 * 7, tint: if st == Stuff::Cloth { [178, 58, 52, 255] } else { [255; 4] }, lift: 4.0, thick: if matches!(st, Stuff::Wood | Stuff::Stone) { 7.0 } else if st == Stuff::Paper { 5.0 } else { 0.0 }, curl: if st == Stuff::Paper { 0.8 } else { 0.2 }, clip: every });
        let dark = matches!(st, Stuff::Leather | Stuff::Stone);
        text.draw(&format!("{st:?}, {ed:?}"), Rect::new(r.x + 16.0, r.y + 14.0, 200.0, 20.0), if dark { [240, 232, 214, 255] } else { [42, 38, 32, 255] }, every, &mut list);
    }
    // edges on paper
    for (i, ed) in [Edge::Straight, Edge::Deckle, Edge::Torn, Edge::Jagged, Edge::Stitched, Edge::Chipped, Edge::Notched, Edge::Dotted].into_iter().enumerate() {
        let r = Rect::new(30.0 + i as f32 * 145.0, 420.0, 125.0, 70.0);
        list.push(Draw::Sheet { r, rot: 0.0, radius: 2.0, stuff: if ed == Edge::Chipped { Stuff::Stone } else if ed == Edge::Stitched { Stuff::Canvas } else { Stuff::Paper }, edge: ed, sides: SIDES_ALL, seed: 40 + i as u32, tint: [255; 4], lift: 2.5, thick: 0.0, curl: 0.3, clip: every });
        text.draw(&format!("{ed:?}"), Rect::new(r.x + 12.0, r.y + 12.0, 110.0, 20.0), if ed == Edge::Chipped { [236, 230, 214, 255] } else { [42, 38, 32, 255] }, every, &mut list);
    }
    // inks on a page
    let page = Rect::new(30.0, 520.0, 700.0, 205.0);
    list.push(Draw::Sheet { r: page, rot: 0.0, radius: 2.0, stuff: Stuff::Paper, edge: Edge::Deckle, sides: SIDES_ALL, seed: 3, tint: [255; 4], lift: 3.0, thick: 0.0, curl: 0.4, clip: every });
    for (i, kind) in [InkKind::Ink, InkKind::Pencil, InkKind::Wet, InkKind::Crayon, InkKind::Thread, InkKind::Stitch, InkKind::Gold, InkKind::Carve].into_iter().enumerate() {
        let (x0, y0) = (page.x + 24.0 + (i % 2) as f32 * 340.0, page.y + 30.0 + (i / 2) as f32 * 44.0); let mut u = 0.0;
        let col = match kind { InkKind::Thread | InkKind::Stitch => [176, 52, 46, 255], InkKind::Gold => [196, 150, 52, 255], InkKind::Crayon => [52, 96, 150, 255], _ => [42, 38, 32, 255] };
        for k in 0..6 { let (xa, xb) = (x0 + 80.0 + k as f32 * 38.0, x0 + 80.0 + (k + 1) as f32 * 38.0); let up = if k % 2 == 0 { -9.0 } else { 9.0 };
            list.push(Draw::Ink { a: [xa, y0], c: [(xa + xb) * 0.5, y0 + up], b: [xb, y0], width: if matches!(kind, InkKind::Thread | InkKind::Stitch | InkKind::Carve | InkKind::Crayon) { 3.0 } else { 1.8 }, color: col, kind, seed: 9 + i as u32, u, ends: (k == 0) as u8 | (((k == 5) as u8) << 1), clip: every }); u += 40.0; }
        text.draw(&format!("{kind:?}"), Rect::new(x0, y0 - 9.0, 80.0, 20.0), [42, 38, 32, 255], every, &mut list);
    }
    // blots, seals, a turned mark, a board under a transform, a vignette
    list.push(Draw::Sheet { r: Rect::new(760.0, 520.0, 410.0, 205.0), rot: 0.0, radius: 2.0, stuff: Stuff::Paper, edge: Edge::Torn, sides: SIDES_ALL, seed: 21, tint: [255; 4], lift: 3.0, thick: 0.0, curl: 0.4, clip: every });
    list.push(Draw::Blot { r: Rect::new(785.0, 545.0, 80.0, 56.0), rot: 0.3, color: [42, 38, 32, 210], soft: 0.15, seed: 4, add: false, clip: every });
    list.push(Draw::Blot { r: Rect::new(880.0, 540.0, 90.0, 70.0), rot: 0.0, color: [90, 110, 150, 90], soft: 0.8, seed: 5, add: false, clip: every });
    list.push(Draw::Blot { r: Rect::new(985.0, 545.0, 70.0, 60.0), rot: 0.0, color: [255, 214, 140, 200], soft: 0.9, seed: 6, add: true, clip: every });
    for (i, press) in [0.0f32, 0.5, 1.0].into_iter().enumerate() { list.push(Draw::Seal { c: [810.0 + i as f32 * 70.0, 668.0], radius: 22.0, color: [[168, 44, 40, 255], [52, 86, 140, 255], [58, 110, 70, 255]][i], seed: 31 + i as u32 * 9, press, clip: every }); }
    list.push(Draw::Transform { m: [0.985, 0.174, -0.174, 0.985, 180.0, -150.0] });
    list.push(Draw::Sheet { r: Rect::new(1010.0, 640.0, 150.0, 44.0), rot: 0.0, radius: 3.0, stuff: Stuff::Wood, edge: Edge::Straight, sides: SIDES_ALL, seed: 77, tint: [255; 4], lift: 3.0, thick: 5.0, curl: 0.0, clip: every });
    text.draw("New World", Rect::new(1030.0, 652.0, 120.0, 20.0), [52, 34, 22, 255], every, &mut list);
    list.push(Draw::Transform { m: ws_ui::IDENTITY });
    list.push(Draw::Vignette { r: Rect::new(0.0, 0.0, 1200.0, 750.0), color: [12, 10, 16, 150], inner: 0.75, outer: 1.35, clip: every });
    let target = texture(g, w, h, SRGB, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC); let tv = target.create_view(&Default::default());
    ui.begin(0.0); let dirty = text.fonts.take_dirty(); ui.upload_atlas(&g.queue, 1, text.fonts.atlas(), dirty); ui.add(&list, scale, true); ui.finish(&g.device, &g.queue, (w, h));
    let mut enc = g.device.create_command_encoder(&Default::default());
    { let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &tv, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None }); ui.draw(&mut rp); }
    g.queue.submit([enc.finish()]);
    save(&out.join("materials.png"), w, h, &read(g, &target, w, h));
    println!("materials.png: {} instances, {} draw call(s)", ui.stats.0, ui.stats.1);
}
