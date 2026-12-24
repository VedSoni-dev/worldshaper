//! What the frightening ones look like where they are met: at night, in fog, with one lantern in the hand, through the real renderer.
//!   scripts/cargo-lock.sh run --release -p ws-render --example dread -- <out dir> [--ron <creatures file>]... [--keys a,b] [--clear] [--act]
//! One row per creature: 20 m, 10 m and 5 m away, then 5 m half a minute later (they move when they should not). Each tile is the
//! middle of a 1280 x 800 frame at one pixel to one, so this is the size it has on the player's screen.
use glam::Vec3;
use std::sync::Arc;
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;
#[path = "shared/world.rs"] mod world;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let mut out = std::path::PathBuf::from("target/dread"); let mut defs: Vec<SpeciesDef> = Vec::new(); let mut keys: Vec<String> = Vec::new(); let (mut clear, mut act) = (false, false); let mut name = String::from("all"); let mut i = 0;
    while i < args.len() { match args[i].as_str() { "--clear" => clear = true, "--act" => act = true,
        "--ron" => { i += 1; let p = std::path::PathBuf::from(&args[i]); let t = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())); defs.extend(ws_content::parse_list::<SpeciesDef>(&t).unwrap_or_else(|e| panic!("{}: {e}", p.display()))); name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("ron").into(); }
        "--keys" => { i += 1; keys = args[i].split(',').map(str::to_string).collect(); } s => out = s.into() } i += 1; }
    std::fs::create_dir_all(&out).expect("out dir");
    let world::World { reg, generator, spawn, meshes, tiles, .. } = world::build(2);
    let mut reg = (*reg).clone(); for d in &defs { reg.insert(Creation::Species(d.clone()), true); } reg.rebuild(&[]); let reg = Arc::new(reg);
    let cast: Vec<u16> = if defs.is_empty() { keys.iter().filter_map(|k| reg.species_ix.get(&Sym::new(k)).copied()).collect() } else { defs.iter().filter(|d| keys.is_empty() || keys.iter().any(|k| *k == d.key.as_str())).map(|d| reg.species_ix[&d.key]).collect() };
    let (w, h, t) = (1280u32, 800u32, 400u32); let mut r = Renderer::new(None, w, h, &AppSettings::default()).expect("renderer"); r.registry(reg.clone()); for m in meshes { r.mesh(m); } for q in tiles { r.lod(q); } r.flush_uploads();
    // level ground: the flattest 24 m run toward the north near the spawn
    let gy = |x: i32, z: i32| generator.ground_y(x, z); let mut best = (i32::MAX, spawn.x, spawn.z); let mut cols = std::collections::HashMap::new();
    let mut open = |x: i32, y: i32, z: i32| { let c = cols.entry((x >> 5, z >> 5)).or_insert_with(|| generator.column(ColumnPos::new(x >> 5, z >> 5))); (1..4).all(|k| reg.bprops(c.get(BlockPos::new(x, y + k, z)).block()).get(Prop::Solid) < 50) };
    for dz in (-60..50).step_by(4) { for dx in (-60..60).step_by(4) { let (x, z) = (spawn.x + dx, spawn.z + dz); let (mut lo, mut hi) = (i32::MAX, i32::MIN); for s in 0..=24 { for sx in -1..=1 { let g = generator.ground(x + sx, z - s); let y = if g.water > g.y || !open(x + sx, g.y, z - s) { 999 } else { g.y }; lo = lo.min(y); hi = hi.max(y); } } if hi - lo < best.0 { best = (hi - lo, x, z); } } }
    let feet = Vec3::new(best.1 as f32 + 0.5, gy(best.1, best.2) as f32 + 1.0, best.2 as f32 + 0.5); println!("standing at {feet:?}, height spread {}", best.0);
    let sky = SkyState { time: 0.74, moon_phase: 0.1, cloud: 0.6, weather: if clear { WeatherKind::Clear } else { WeatherKind::Fog }, fog: if clear { 1.0 } else { 1.8 }, weather_strength: if clear { 0.0 } else { 1.0 }, wind: [0.3, 0.1], ..SkyState::default() };
    for (page, chunk) in cast.chunks(4).enumerate() {
        let (sw, sh) = (t * 4, t * chunk.len() as u32); let mut sheet = vec![20u8; (sw * sh * 4) as usize]; let mut names = Vec::new();
        for (row, &def) in chunk.iter().enumerate() { let d = &reg.species[def as usize]; names.push(d.key.as_str().to_string()); let size = d.props.get(Prop::Size) as f32; let scale = 0.25 + 3.75 * size / 100.0;
            for (col, dist) in [20.0f32, 10.0, 5.0, 5.0].into_iter().enumerate() {
                let (x, z) = (feet.x, feet.z - dist); let lift = if d.props.get(Prop::Flying) >= 15 { 0.6 } else { 0.0 }; let pos = Vec3::new(x, gy(x.floor() as i32, z.floor() as i32) as f32 + 1.0 + lift, z);
                let anim = if act && col == 3 { Anim::Walk } else { Anim::Idle };
                let e = EntView { light: 0xF0, glow: 0, look_at: EntityId::PLAYER, id: EntityId(50 + row as u32 * 8 + col as u32 / 3), def, kind: EntKind::Creature, prev: pos, pos, yaw_prev: std::f32::consts::PI, yaw: std::f32::consts::PI, head_pitch: 0.0, scale, speed: if anim == Anim::Walk { 1.2 } else { 0.0 }, anim, mood: Mood::Content, mood_strength: 0, flags: 0, tint: 0, hurt: 255, look: 0, thing: Thing::default() };
                let snap = Snapshot { sky, ents: vec![e], player: PlayerView { pos: feet, prev: feet, eye: 1.62, glow: 15, on_ground: true, ..PlayerView::default() }, ..Snapshot::default() };
                let eye = feet + Vec3::Y * 1.62; let tall = (scale * 1.1).min(3.0); let look = (pos + Vec3::Y * tall * 0.55 - eye).normalize(); let cam = Camera { pos: eye, yaw: look.x.atan2(-look.z), pitch: look.y.asin(), fov_deg: 75.0, third_person: false };
                let t0 = if col == 3 { 40.0 } else { 8.0 + row as f32 }; for f in 0..70 { r.frame(&FrameInput { snap: &snap, alpha: 1.0, cam, time: t0 + f as f32 / 60.0, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true }); }
                let img = r.capture(w, h); let (ox, oy) = (col as u32 * t, row as u32 * t); for y in 2..t - 2 { let a = (((h - t) / 2 + y) * w + (w - t) / 2 + 2) as usize * 4; let b = ((oy + y) * sw + ox + 2) as usize * 4; let n = (t - 4) as usize * 4; sheet[b..b + n].copy_from_slice(&img[a..a + n]); }
            } }
        let path = out.join(format!("dread_{name}_{}.png", page + 1)); let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path).expect("png")), sw, sh); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.write_header().expect("head").write_image_data(&sheet).expect("data");
        println!("{}: {}", path.display(), names.join(", "));
    }
}
