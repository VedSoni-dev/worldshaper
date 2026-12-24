//! Renders the Classic valley offscreen at several times of day and writes PNGs, then measures frame cost.
//! `scripts/cargo-lock.sh run --release -p ws-render --example scene -- [out_dir] [--size 1920x1080] [--radius 6] [--only name] [--bench 300] [--pace 8] [--no-hooks]`
use glam::Vec3;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use std::time::Instant;
use ws_gen::Generator;
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;
use ws_voxel::{mesh_section, Column, MeshInput, MeshOutput, MeshScratch};

#[derive(Clone, Copy)]
struct Shot { name: &'static str, time: f32, eye: Vec3, look: Vec3, weather: WeatherKind, strength: f32, cloud: f32, snow: f32, fov: f32, target: Option<(BlockPos, f32)>, underwater: bool }

fn save(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(rgba).expect("png data");
}

fn cam_at(eye: Vec3, look: Vec3, fov: f32) -> Camera {
    let d = (look - eye).normalize();
    Camera { pos: eye, yaw: d.x.atan2(-d.z), pitch: d.y.asin(), fov_deg: fov, third_person: false }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir = std::path::PathBuf::from("target/scene");
    let (mut w, mut h, mut radius, mut bench, mut only) = (1920u32, 1080u32, 6i32, 240usize, None::<String>);
    // milliseconds to sleep between benchmark frames, standing in for vsync (0 = as fast as possible)
    let mut pace = 8u64;
    // --no-hooks leaves out the entity, particle and UI passes
    let mut hooks = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); w = a.parse().expect("w"); h = b.parse().expect("h"); }
            "--radius" => { i += 1; radius = args[i].parse().expect("radius"); }
            "--bench" => { i += 1; bench = args[i].parse().expect("frames"); }
            "--only" => { i += 1; only = Some(args[i].clone()); }
            "--pace" => { i += 1; pace = args[i].parse().expect("ms"); }
            "--no-hooks" => hooks = false,
            s => out_dir = s.into(),
        }
        i += 1;
    }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    if only.as_deref() == Some("patterns") {
        // contact sheet of every generated pattern layer, 5 x 5, each tile shown twice across to reveal seams
        let (n, data) = (ws_render::patterns::SIZE, ws_render::patterns::generate());
        let (cw, ch) = (n * 5, n * 5);
        let mut px = vec![255u8; cw * ch * 4];
        for l in 0..ws_render::patterns::LAYERS { for y in 0..n { for x in 0..n {
            let v = data[l * n * n + ((y * 2) % n) * n + (x * 2) % n];
            let o = (((l / 5) * n + y) * cw + (l % 5) * n + x) * 4;
            px[o] = v; px[o + 1] = v; px[o + 2] = v;
        } } }
        save(&out_dir.join("patterns.png"), cw as u32, ch as u32, &px);
        return;
    }

    let content = ws_content::content();
    let reg = Arc::new(content.registry.clone());
    let settings = WorldSettings::default();
    let generator = Generator::new(&settings, reg.clone());
    let (spawn, _) = generator.spawn();
    let sp = Vec3::new(spawn.x as f32 + 0.5, spawn.y as f32, spawn.z as f32 + 0.5);
    let centre = ColumnPos::new(spawn.x >> 5, (spawn.z - 48) >> 5);
    println!("spawn {spawn:?}, {} blocks in the registry", reg.blocks.len());

    // world: columns in parallel, then every section meshed with its 26 neighbours
    let t0 = Instant::now();
    let mut wanted = Vec::new();
    for dz in -radius..=radius { for dx in -radius..=radius { wanted.push(ColumnPos::new(centre.x + dx, centre.z + dz)); } }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 10);
    let chunk = wanted.len().div_ceil(threads);
    let cols: Vec<Column> = std::thread::scope(|sc| {
        let hs: Vec<_> = wanted.chunks(chunk).map(|part| { let g = &generator; sc.spawn(move || part.iter().map(|p| g.column(*p)).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().expect("gen thread")).collect()
    });
    let gen_ms = t0.elapsed().as_secs_f32() * 1000.0;
    let map: FxHashMap<ColumnPos, &Column> = cols.iter().map(|c| (c.pos, c)).collect();
    let t1 = Instant::now();
    let meshes: Vec<MeshOutput> = std::thread::scope(|sc| {
        let hs: Vec<_> = cols.chunks(chunk).map(|part| { let (map, reg) = (&map, &reg); sc.spawn(move || {
            let mut scratch = MeshScratch::default();
            let mut outs = Vec::new();
            for col in part { for sy in 0..8i32 {
                let mut input = MeshInput { pos: col.pos.section(sy), version: 1, sections: std::array::from_fn(|_| None), light: std::array::from_fn(|_| None), detail: true };
                for dy in -1..=1i32 { for dz in -1..=1i32 { for dx in -1..=1i32 {
                    let y = sy + dy;
                    if !(0..8).contains(&y) { continue; }
                    if let Some(c) = map.get(&ColumnPos::new(col.pos.x + dx, col.pos.z + dz)) {
                        let k = ((dx + 1) + (dz + 1) * 3 + (dy + 1) * 9) as usize;
                        input.sections[k] = Some(c.sections[y as usize].clone());
                        input.light[k] = Some(c.light[y as usize].clone());
                    }
                } } }
                let mut out = MeshOutput::default();
                mesh_section(&input, reg, &mut scratch, &mut out);
                outs.push(out);
            } }
            outs
        }) }).collect();
        hs.into_iter().flat_map(|h| h.join().expect("mesh thread")).collect()
    });
    let mesh_ms = t1.elapsed().as_secs_f32() * 1000.0;
    let quads: usize = meshes.iter().map(|m| m.quad_count()).sum();
    println!("{} columns in {:.0} ms, {} sections meshed in {:.0} ms, {} quads ({:.1} MB)", cols.len(), gen_ms, meshes.len(), mesh_ms, quads, quads as f32 * 12.0 / 1048576.0);

    let app = AppSettings::default();
    let tr = Instant::now();
    let mut r = if hooks { Renderer::new(None, w, h, &app) } else { Renderer::new_without_hooks(w, h, &app) }.expect("renderer");
    println!("renderer created in {:.0} ms", tr.elapsed().as_secs_f32() * 1000.0);
    r.registry(reg.clone());
    for m in meshes { r.mesh(m); }
    let t2 = Instant::now();
    let mut tiles = 0;
    for dz in -16..=16i32 { for dx in -16..=16i32 {
        if dx.abs() < radius && dz.abs() < radius { continue; }
        r.lod(generator.lod_tile(ColumnPos::new(centre.x + dx, centre.z + dz)));
        tiles += 1;
    } }
    println!("{tiles} LOD tiles in {:.0} ms", t2.elapsed().as_secs_f32() * 1000.0);

    let gy = |x: i32, z: i32| generator.ground_y(x, z) as f32 + 1.0;
    let eye = sp + Vec3::new(0.0, 1.62, 0.0);
    let village = Vec3::new(-10.0, gy(-10, -82) + 3.0, -82.0);
    // deepest water near the village, for the underwater shot: eye half a metre under the surface
    let mut wet = eye;
    let mut depth = 0;
    for z in -60..0 { for x in -40..40 { let g = generator.ground(x, z); if g.water - g.y > depth { depth = g.water - g.y; wet = Vec3::new(x as f32 + 0.5, g.water as f32 + 0.3, z as f32 + 0.5); } } }
    println!("underwater shot at {wet:?}, {depth} m of water");
    let shots = [
        Shot { name: "01_sunrise_spawn", time: 0.035, eye, look: eye + Vec3::new(0.05, -0.10, -1.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.35, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "02_morning_valley", time: 0.12, eye: sp + Vec3::new(34.0, 30.0, 52.0), look: sp + Vec3::new(-10.0, -6.0, -70.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 65.0, target: None, underwater: false },
        Shot { name: "03_noon_village", time: 0.25, eye: village + Vec3::new(26.0, 9.0, 30.0), look: village, weather: WeatherKind::Clear, strength: 0.0, cloud: 0.25, snow: 0.0, fov: 70.0, target: None, underwater: false },
        Shot { name: "04_noon_ground", time: 0.22, eye: Vec3::new(8.5, gy(8, -30) + 1.62, -30.5), look: Vec3::new(-10.0, gy(-10, -80) + 2.0, -80.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.4, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "05_golden_hour", time: 0.44, eye: sp + Vec3::new(-30.0, 14.0, 10.0), look: sp + Vec3::new(-120.0, -2.0, -40.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.45, snow: 0.0, fov: 70.0, target: None, underwater: false },
        Shot { name: "06_sunset", time: 0.495, eye: sp + Vec3::new(20.0, 6.0, -20.0), look: sp + Vec3::new(-100.0, 4.0, -50.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.5, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "07_night_moon", time: 0.72, eye: village + Vec3::new(18.0, 4.0, 22.0), look: village + Vec3::new(0.0, 4.0, 0.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.2, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "08_rain", time: 0.3, eye: village + Vec3::new(22.0, 5.0, 26.0), look: village, weather: WeatherKind::Storm, strength: 0.9, cloud: 0.9, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "09_snow", time: 0.18, eye: sp + Vec3::new(10.0, 8.0, 14.0), look: sp + Vec3::new(-30.0, -4.0, -60.0), weather: WeatherKind::Snow, strength: 0.8, cloud: 0.8, snow: 0.85, fov: 75.0, target: None, underwater: false },
        Shot { name: "10_high_far", time: 0.3, eye: sp + Vec3::new(60.0, 110.0, 120.0), look: sp + Vec3::new(-20.0, -10.0, -90.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.4, snow: 0.0, fov: 70.0, target: None, underwater: false },
        Shot { name: "11_dig_target", time: 0.2, eye: Vec3::new(20.5, gy(20, 12) + 1.62, 12.5), look: Vec3::new(18.5, gy(18, 9) - 0.5, 9.5), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 70.0,
            target: Some((BlockPos::new(18, generator.ground_y(18, 9), 9), 0.65)), underwater: false },
        Shot { name: "12_moonrise", time: 0.62, eye: village + Vec3::new(-20.0, 6.0, -26.0), look: village + Vec3::new(10.0, 22.0, -6.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.25, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "13_dawn_mist", time: 0.012, eye: sp + Vec3::new(-14.0, 5.0, -30.0), look: sp + Vec3::new(60.0, 2.0, -50.0), weather: WeatherKind::Fog, strength: 0.45, cloud: 0.3, snow: 0.0, fov: 70.0, target: None, underwater: false },
        Shot { name: "14_underwater", time: 0.25, eye: wet, look: wet + Vec3::new(-6.0, 0.5, -1.2), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 75.0, target: None, underwater: true },
        Shot { name: "15_canopy_clouds", time: 0.25, eye: village + Vec3::new(31.0, 3.0, 25.0), look: village + Vec3::new(25.0, 13.0, 10.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.8, snow: 0.0, fov: 75.0, target: None, underwater: false },
        Shot { name: "16_tower_clouds", time: 0.25, eye: village + Vec3::new(14.0, 1.0, 16.0), look: village + Vec3::new(0.0, 14.0, 0.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.8, snow: 0.0, fov: 75.0, target: None, underwater: false },
    ];
    let mut snap = Snapshot::default();
    let mut clock = 100.0f32;
    let run = |r: &mut Renderer, snap: &mut Snapshot, s: &Shot, frames: usize, clock: &mut f32| -> ws_render::FrameStats {
        snap.player.target = s.target.map(|t| (t.0, Face::PosY));
        snap.player.dig = s.target.map(|t| t.1).unwrap_or(0.0);
        snap.sky = SkyState { time: s.time, underwater: s.underwater, weather: s.weather, weather_strength: s.strength, cloud: s.cloud, snow: s.snow, wetness: if s.weather == WeatherKind::Storm { 0.9 } else { 0.0 }, moon_phase: 0.42, wind: [0.9, 0.35], ..SkyState::default() };
        let cam = cam_at(s.eye, s.look, s.fov);
        let mut st = ws_render::FrameStats::default();
        for _ in 0..frames {
            *clock += 1.0 / 60.0;
            st = r.frame(&FrameInput { snap, alpha: 1.0, cam, time: *clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true });
        }
        st
    };
    // settle: upload everything, let fades finish
    run(&mut r, &mut snap, &shots[0], 2, &mut clock);
    r.flush_uploads();
    clock += 5.0;
    while r.pending_uploads() > 0 { run(&mut r, &mut snap, &shots[0], 4, &mut clock); }
    let ws = r.world_stats();
    println!("on the GPU: {} sections, {} LOD tiles, {} of {} quads in the arena", ws.0, ws.1, ws.2, ws.3);

    for s in &shots {
        if let Some(o) = &only && !s.name.contains(o.as_str()) { continue; }
        let st = run(&mut r, &mut snap, s, 40, &mut clock);
        let px = r.capture(w, h);
        let path = out_dir.join(format!("{}.png", s.name));
        save(&path, w, h, &px);
        println!("{:<20} draws {:>5} quads {:>8} sections {:>4} cpu {:.2} ms gpu {:.2} ms  -> {}", s.name, st.draws, st.quads, st.sections, st.cpu_ms, st.gpu_ms, path.display());
    }

    if bench > 0 {
        // fly a slow circle over the valley so culling and shadow updates are exercised
        let mut cpu = Vec::with_capacity(bench);
        let mut sum = ws_render::CpuSplit::default();
        let mut worst = (0.0f32, ws_render::CpuSplit::default(), 0u32);
        let mut gpu_ms = 0.0;
        let mut last = ws_render::FrameStats::default();
        snap.sky = SkyState { time: 0.2, cloud: 0.35, wind: [0.9, 0.35], ..SkyState::default() };
        let wall = Instant::now();
        for k in 0..bench {
            clock += 1.0 / 60.0;
            let a = k as f32 / bench as f32 * std::f32::consts::TAU;
            let e = sp + Vec3::new(a.cos() * 40.0, 14.0, a.sin() * 40.0 - 40.0);
            let cam = cam_at(e, sp + Vec3::new(0.0, 4.0, -60.0), 75.0);
            last = r.frame(&FrameInput { snap: &snap, alpha: 1.0, cam, time: clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true });
            cpu.push(last.cpu_ms);
            if pace > 0 { std::thread::sleep(std::time::Duration::from_millis(pace)); }
            let sp = r.cpu_split();
            sum.upload += sp.upload; sum.cull += sp.cull; sum.shadow_lists += sp.shadow_lists; sum.hooks += sp.hooks; sum.encode += sp.encode; sum.submit += sp.submit;
            if last.cpu_ms > worst.0 { worst = (last.cpu_ms, sp, last.draws); }
            gpu_ms = last.gpu_ms;
        }
        let _ = r.capture(8, 8);
        let total = wall.elapsed().as_secs_f32() * 1000.0;
        cpu.sort_by(|a, b| a.total_cmp(b));
        println!("bench {bench} frames at {w}x{h}: cpu median {:.2} ms, p99 {:.2} ms; gpu {:.2} ms (timestamp EMA); wall {:.2} ms/frame; draws {}, quads {}, sections {}, gpu mem {:.0} MB",
            cpu[cpu.len() / 2], cpu[(cpu.len() * 99 / 100).min(cpu.len() - 1)], gpu_ms, total / bench as f32, last.draws, last.quads, last.sections, last.gpu_mb);
        let n = bench as f32;
        println!("  cpu mean: upload {:.3} cull {:.3} shadow lists {:.3} hooks {:.3} encode {:.3} submit {:.3}", sum.upload / n, sum.cull / n, sum.shadow_lists / n, sum.hooks / n, sum.encode / n, sum.submit / n);
        println!("  worst frame {:.2} ms with {} draws: {:?}", worst.0, worst.2, worst.1);
        println!("  draws [opaque, cutout, water+glass, lod, shadow near, shadow far]: {:?}", r.draw_split());
        for p in r.pass_stats() { println!("  {:<14} {:.3} ms", p.name, p.gpu_ms); }
    }
}
