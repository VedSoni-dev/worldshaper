//! Renders the Classic valley offscreen at several times of day and writes PNGs, then measures frame cost.
//! `scripts/cargo-lock.sh run --release -p ws-render --example scene -- [out_dir] [--size 1920x1080] [--radius 6] [--only name] [--bench 300] [--pace 8] [--no-hooks]`
use glam::Vec3;
use std::time::Instant;
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;

#[path = "shared/world.rs"] mod world;

#[derive(Clone, Copy)]
struct Shot { name: &'static str, time: f32, eye: Vec3, look: Vec3, weather: WeatherKind, strength: f32, cloud: f32, snow: f32, fov: f32, target: Option<(BlockPos, f32)>, underwater: bool, lightning: f32, glow: u8, lights: u8 }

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
    // --lights N: that many moving lights in the benchmark; --quality: the same two views at every quality step
    let (mut bench_lights, mut quality) = (0u32, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); w = a.parse().expect("w"); h = b.parse().expect("h"); }
            "--radius" => { i += 1; radius = args[i].parse().expect("radius"); }
            "--bench" => { i += 1; bench = args[i].parse().expect("frames"); }
            "--only" => { i += 1; only = Some(args[i].clone()); }
            "--pace" => { i += 1; pace = args[i].parse().expect("ms"); }
            "--no-hooks" => hooks = false,
            "--lights" => { i += 1; bench_lights = args[i].parse().expect("lights"); }
            "--quality" => quality = true,
            s => out_dir = s.into(),
        }
        i += 1;
    }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    if only.as_deref() == Some("patterns") {
        // contact sheet of every generated pattern layer, 5 x 5, each tile shown twice across to reveal seams
        let tp = Instant::now();
        let (n, data) = (ws_render::patterns::SIZE, ws_render::patterns::generate());
        println!("patterns generated in {:.0} ms", tp.elapsed().as_secs_f32() * 1000.0);
        let tp = Instant::now();
        let noise = ws_render::patterns::generate_noise();
        let m = ws_render::patterns::mips(&data[..n * n], n, 1);
        println!("noise in {:.0} ms ({} bytes, {} mip levels per layer)", tp.elapsed().as_secs_f32() * 1000.0, noise.len(), m.len());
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

    let world::World { reg, generator, spawn, centre: _, meshes, tiles, .. } = world::build(radius);
    let sp = Vec3::new(spawn.x as f32 + 0.5, spawn.y as f32, spawn.z as f32 + 0.5);

    let app = AppSettings::default();
    let tr = Instant::now();
    let mut r = if hooks { Renderer::new(None, w, h, &app) } else { Renderer::new_without_hooks(w, h, &app) }.expect("renderer");
    println!("renderer created in {:.0} ms", tr.elapsed().as_secs_f32() * 1000.0);
    r.registry(reg.clone());
    for m in meshes { r.mesh(m); }
    // distant tiles everywhere, also under the loaded columns, as the game sends them
    for t in tiles { r.lod(t); }

    let gy = |x: i32, z: i32| generator.ground_y(x, z) as f32 + 1.0;
    let eye = sp + Vec3::new(0.0, 1.62, 0.0);
    let village = Vec3::new(-10.0, gy(-10, -82) + 3.0, -82.0);
    // deepest water near the village, for the underwater shot: eye half a metre under the surface
    let mut wet = eye;
    let mut depth = 0;
    for z in -60..0 { for x in -40..40 { let g = generator.ground(x, z); if g.water - g.y > depth { depth = g.water - g.y; wet = Vec3::new(x as f32 + 0.5, g.water as f32 + 0.3, z as f32 + 0.5); } } }
    println!("underwater shot at {wet:?}, {depth} m of water");
    // Glasswater Falls: stand at the lowest ground within reach and look back up at it
    let falls = Vec3::new(117.5, 0.0, 84.5);
    let (mut low, mut low_at, mut high) = (i32::MAX, falls, i32::MIN);
    for k in 0..48 { for rad in [14.0f32, 20.0, 26.0, 32.0] {
        let a = k as f32 / 48.0 * std::f32::consts::TAU;
        let (x, z) = ((falls.x + a.cos() * rad) as i32, (falls.z + a.sin() * rad) as i32);
        let g = generator.ground(x, z);
        let y = g.y.max(g.water);
        high = high.max(y);
        if y < low { low = y; low_at = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5); }
    } }
    let falls_mid = Vec3::new(falls.x, (low + high) as f32 * 0.5, falls.z);
    println!("falls: low ground {low} at {low_at:?}, high {high}");
    // a second look from a third of the way in, standing on whatever ground is there
    let fx = low_at.lerp(Vec3::new(falls.x, low_at.y, 64.5), 0.4);
    let falls_near = Vec3::new(fx.x, gy(fx.x as i32, fx.z as i32).max(generator.ground(fx.x as i32, fx.z as i32).water as f32 + 1.0) + 1.7, fx.z);
    let shots = [
        Shot { name: "01_sunrise_spawn", time: 0.035, eye, look: eye + Vec3::new(0.05, -0.10, -1.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.35, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "02_morning_valley", time: 0.08, eye: sp + Vec3::new(34.0, 30.0, 52.0), look: sp + Vec3::new(-10.0, -6.0, -70.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 65.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "03_noon_village", time: 0.25, eye: village + Vec3::new(26.0, 9.0, 30.0), look: village, weather: WeatherKind::Clear, strength: 0.0, cloud: 0.25, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "04_noon_ground", time: 0.22, eye: Vec3::new(8.5, gy(8, -30) + 1.62, -30.5), look: Vec3::new(-10.0, gy(-10, -80) + 2.0, -80.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.4, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "05_golden_hour", time: 0.44, eye: sp + Vec3::new(-30.0, 14.0, 10.0), look: sp + Vec3::new(-120.0, -2.0, -40.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.45, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "06_sunset", time: 0.495, eye: sp + Vec3::new(20.0, 6.0, -20.0), look: sp + Vec3::new(-100.0, 4.0, -50.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.5, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "07_night_moon", time: 0.72, eye: village + Vec3::new(18.0, 4.0, 22.0), look: village + Vec3::new(0.0, 4.0, 0.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.2, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "08_rain", time: 0.3, eye: village + Vec3::new(22.0, 5.0, 26.0), look: village, weather: WeatherKind::Storm, strength: 0.9, cloud: 0.9, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "09_snow", time: 0.18, eye: sp + Vec3::new(10.0, 8.0, 14.0), look: sp + Vec3::new(-30.0, -4.0, -60.0), weather: WeatherKind::Snow, strength: 0.8, cloud: 0.8, snow: 0.85, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "10_high_far", time: 0.3, eye: sp + Vec3::new(60.0, 110.0, 120.0), look: sp + Vec3::new(-20.0, -10.0, -90.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.4, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "11_dig_target", time: 0.2, eye: Vec3::new(20.5, gy(20, 12) + 1.62, 12.5), look: Vec3::new(18.5, gy(18, 9) - 0.5, 9.5), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 70.0,
            target: Some((BlockPos::new(18, generator.ground_y(18, 9), 9), 0.65)), underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "12_moonrise", time: 0.62, eye: village + Vec3::new(-20.0, 6.0, -26.0), look: village + Vec3::new(10.0, 22.0, -6.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.25, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "13_dawn_mist", time: 0.012, eye: sp + Vec3::new(-14.0, 5.0, -30.0), look: sp + Vec3::new(60.0, 2.0, -50.0), weather: WeatherKind::Fog, strength: 0.45, cloud: 0.3, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "14_underwater", time: 0.25, eye: wet, look: wet + Vec3::new(-6.0, 0.5, -1.2), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 75.0, target: None, underwater: true, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "15_canopy_clouds", time: 0.25, eye: village + Vec3::new(31.0, 3.0, 25.0), look: village + Vec3::new(25.0, 13.0, 10.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.5, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "17_foliage", time: 0.2, eye: village + Vec3::new(13.0, 10.0, 15.0), look: village + Vec3::new(6.0, 13.0, 6.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 60.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "18_storm_bolt", time: 0.3, eye: village + Vec3::new(24.0, 8.0, 28.0), look: village + Vec3::new(0.0, 12.0, 0.0), weather: WeatherKind::Storm, strength: 1.0, cloud: 0.95, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.9, glow: 0, lights: 0 },
        Shot { name: "19_torch_night", time: 0.78, eye: Vec3::new(20.5, gy(20, 12) + 1.62, 12.5), look: Vec3::new(14.0, gy(14, 6) + 1.0, 6.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.2, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 14, lights: 0 },
        Shot { name: "20_first_minute", time: 0.004, eye, look: eye + Vec3::new(0.05, -0.08, -1.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.35, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "21_falls", time: 0.22, eye: low_at + Vec3::new(0.0, 5.0, 0.0), look: falls_mid, weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "22_falls_close", time: 0.22, eye: falls_near, look: Vec3::new(falls.x, falls_near.y + 6.0, 66.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 70.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "23_trees_mid", time: 0.2, eye: sp + Vec3::new(10.0, 12.0, 30.0), look: sp + Vec3::new(-40.0, 4.0, -60.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.3, snow: 0.0, fov: 60.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
        Shot { name: "24_lights", time: 0.76, eye: village + Vec3::new(20.0, 7.0, 24.0), look: village + Vec3::new(0.0, 2.0, 0.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.2, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 32 },
        Shot { name: "16_tower_clouds", time: 0.25, eye: village + Vec3::new(14.0, 1.0, 16.0), look: village + Vec3::new(0.0, 14.0, 0.0), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.5, snow: 0.0, fov: 75.0, target: None, underwater: false, lightning: 0.0, glow: 0, lights: 0 },
    ];
    let mut snap = Snapshot::default();
    let mut clock = 100.0f32;
    let run = |r: &mut Renderer, snap: &mut Snapshot, s: &Shot, frames: usize, clock: &mut f32| -> ws_render::FrameStats {
        snap.player.target = s.target.map(|t| (t.0, Face::PosY));
        snap.player.dig = s.target.map(|t| t.1).unwrap_or(0.0);
        snap.player.glow = s.glow;
        snap.player.pos = s.eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
        snap.sky = SkyState { time: s.time, lightning: 0.0, underwater: s.underwater, weather: s.weather, weather_strength: s.strength, cloud: s.cloud, snow: s.snow, wetness: if s.weather == WeatherKind::Storm { 0.9 } else { 0.0 }, moon_phase: 0.42, wind: [0.9, 0.35], ..SkyState::default() };
        let cam = cam_at(s.eye, s.look, s.fov);
        let mut st = ws_render::FrameStats::default();
        for k in 0..frames {
            *clock += 1.0 / 60.0;
            // lightning strikes three frames before the picture is taken
            if k + 3 >= frames { snap.sky.lightning = s.lightning; }
            // a ring of coloured lights around the look-at point, re-added every frame, and one flash that is fading
            for i in 0..s.lights {
                let a = i as f32 / s.lights.max(1) as f32 * std::f32::consts::TAU;
                let rad = 6.0 + 9.0 * ((i * 7) % 5) as f32 / 4.0;
                let at = Vec3::new(s.look.x + a.cos() * rad, 0.0, s.look.z + a.sin() * rad);
                let col = [[2.4, 0.5, 0.3], [0.3, 1.2, 2.6], [0.5, 2.2, 0.7], [2.2, 1.6, 0.4], [1.6, 0.4, 2.2]][i as usize % 5];
                r.add_light(Vec3::new(at.x, s.look.y + 0.8 + (i % 3) as f32, at.z), col, 5.0 + (i % 4) as f32 * 1.5, 0.0);
            }
            st = r.frame(&FrameInput { snap, alpha: 1.0, cam, time: *clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true });
        }
        st
    };
    // 160 frames as fast as they go: (last stats, the best tenth's GPU time, wall time per frame)
    let cost = |r: &mut Renderer, snap: &mut Snapshot, s: &Shot, clock: &mut f32| -> (ws_render::FrameStats, f32, f32) {
        let _ = r.capture(8, 8);
        let t = Instant::now();
        let mut ms = Vec::with_capacity(160);
        let mut st = ws_render::FrameStats::default();
        for _ in 0..160 { st = run(r, snap, s, 1, clock); ms.push(r.cpu_split().gpu_last); }
        let _ = r.capture(8, 8);
        let wall = t.elapsed().as_secs_f32() * 1000.0 / 160.0;
        ms.sort_by(f32::total_cmp);
        (st, ms[16], wall)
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

    if quality {
        // What each step looks like and costs: two views, uncapped so the GPU runs at full clock, 150 frames each so the
        // smoothed GPU time has settled. Render size, GPU time, draw calls, quads, then the passes.
        for (view, vi) in [(1usize, "valley"), (3usize, "ground")] {
            let s = &shots[view];
            for step in 0..=5u8 {
                r.quality_step(step);
                run(&mut r, &mut snap, s, 130, &mut clock); // features fade over 1.2 s, the far edge over 2
                let (st, best, wall) = cost(&mut r, &mut snap, s, &mut clock);
                let q = r.quality();
                let px = r.capture(w, h);
                let path = out_dir.join(format!("q{step}_{vi}.png"));
                save(&path, w, h, &px);
                let passes: Vec<String> = r.pass_stats().iter().map(|p| format!("{} {:.2}", p.name, p.gpu_ms)).collect();
                println!("quality {step} {vi:<7} scale {:.2} ({}x{}) shadows {}/{} bloom {} far {:.0} m: best {best:.2}, frame {wall:.2} ms, gpu {:.2} ms, draws {}, quads {}, draws by kind {:?}\n    {}",
                    q.render_scale, (w as f32 * q.render_scale) as u32, (h as f32 * q.render_scale) as u32, q.shadows, q.far_shadows, q.bloom, q.far, st.gpu_ms, st.draws, st.quads, r.draw_split(), passes.join(", "));
            }
        }
        r.quality_step(0);
        // what single features cost at full resolution: the same view with each one off
        for (view, vi) in [(3usize, "ground"), (22usize, "lights at night")] {
            let s = &shots[view];
            let full = { r.quality_step(1); r.quality_step(0); r.quality() };
            for (what, q) in [("everything", full), ("no contact", ws_render::QualityState { contact: false, ..full }), ("no lit air", ws_render::QualityState { air: false, ..full }), ("no mirrors", ws_render::QualityState { mirrors: false, ..full }),
                ("no far shadow", ws_render::QualityState { far_shadows: false, ..full }), ("no shadow", ws_render::QualityState { far_shadows: false, shadows: false, ..full }), ("no bloom", ws_render::QualityState { bloom: false, ..full }), ("everything", full)] {
                r.override_quality(q);
                run(&mut r, &mut snap, s, 130, &mut clock);
                let (_, best, wall) = cost(&mut r, &mut snap, s, &mut clock);
                println!("feature {vi:<16} {what:<14} best {best:.2} ms, frame {wall:.2} ms");
            }
        }
        r.quality_step(1); r.quality_step(0);
    }

    if bench > 0 {
        // fly a slow circle over the valley so culling and shadow updates are exercised
        let mut cpu = Vec::with_capacity(bench);
        let mut sum = ws_render::CpuSplit::default();
        let mut worst = (0.0f32, ws_render::CpuSplit::default(), 0u32);
        // every frame's split, to see afterwards what the slow ones had in common
        let mut all: Vec<(usize, f32, ws_render::CpuSplit, f32)> = Vec::with_capacity(bench);
        let mut prev_end = Instant::now();
        let mut gpu_ms = 0.0;
        let mut last = ws_render::FrameStats::default();
        snap.sky = SkyState { time: 0.2, cloud: 0.35, wind: [0.9, 0.35], ..SkyState::default() };
        let wall = Instant::now();
        for k in 0..bench {
            clock += 1.0 / 60.0;
            let a = k as f32 / bench as f32 * std::f32::consts::TAU;
            let e = sp + Vec3::new(a.cos() * 40.0, 14.0, a.sin() * 40.0 - 40.0);
            let cam = cam_at(e, sp + Vec3::new(0.0, 4.0, -60.0), 75.0);
            // lights wandering over the ground in front of the camera
            for i in 0..bench_lights {
                let b = i as f32 * 2.399 + clock * (0.3 + (i % 5) as f32 * 0.07);
                let rad = 5.0 + (i % 7) as f32 * 4.0;
                let (x, z) = (sp.x + b.cos() * rad, sp.z - 50.0 + b.sin() * rad);
                let col = [[2.4, 0.5, 0.3], [0.3, 1.2, 2.6], [0.5, 2.2, 0.7], [2.2, 1.6, 0.4], [1.6, 0.4, 2.2]][i as usize % 5];
                r.add_light(Vec3::new(x, gy(x as i32, z as i32) + 1.5, z), col, 5.0 + (i % 4) as f32 * 1.5, 0.0);
            }
            last = r.frame(&FrameInput { snap: &snap, alpha: 1.0, cam, time: clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true });
            cpu.push(last.cpu_ms);
            let slept = Instant::now();
            if pace > 0 { std::thread::sleep(std::time::Duration::from_millis(pace)); }
            // how much longer than asked the sleep took: a busy machine shows up here first
            let late = slept.elapsed().as_secs_f32() * 1000.0 - pace as f32;
            let sp = r.cpu_split();
            all.push((k, last.cpu_ms, sp, late));
            let _ = prev_end; prev_end = Instant::now();
            sum.upload += sp.upload; sum.cull += sp.cull; sum.shadow_lists += sp.shadow_lists; sum.hooks += sp.hooks; sum.encode += sp.encode; sum.finish += sp.finish; sum.submit += sp.submit; sum.poll += sp.poll;
            if last.cpu_ms > worst.0 { worst = (last.cpu_ms, sp, last.draws); }
            gpu_ms = last.gpu_ms;
        }
        let _ = r.capture(8, 8);
        let total = wall.elapsed().as_secs_f32() * 1000.0;
        cpu.sort_by(|a, b| a.total_cmp(b));
        println!("bench {bench} frames at {w}x{h}: cpu median {:.2} ms, p99 {:.2} ms; gpu {:.2} ms (timestamp EMA); wall {:.2} ms/frame; draws {}, quads {}, sections {}, gpu mem {:.0} MB",
            cpu[cpu.len() / 2], cpu[(cpu.len() * 99 / 100).min(cpu.len() - 1)], gpu_ms, total / bench as f32, last.draws, last.quads, last.sections, last.gpu_mb);
        let n = bench as f32;
        println!("  cpu mean: poll {:.3} upload {:.3} cull {:.3} shadow lists {:.3} hooks {:.3} encode {:.3} finish {:.3} submit {:.3}", sum.poll / n, sum.upload / n, sum.cull / n, sum.shadow_lists / n, sum.hooks / n, sum.encode / n, sum.finish / n, sum.submit / n);
        println!("  worst frame {:.2} ms with {} draws: {:?}", worst.0, worst.2, worst.1);
        // the slowest frames, and how often the far cascade was redrawn on slow and on ordinary frames
        let median = cpu[cpu.len() / 2];
        let (mut slow, mut slow_far, mut far) = (0, 0, 0);
        for a in &all { if a.2.what & 1 != 0 { far += 1; } if a.1 > median * 3.0 + 1.0 { slow += 1; if a.2.what & 1 != 0 { slow_far += 1; } } }
        println!("  {slow} frames over {:.2} ms; far cascade redrawn on {slow_far} of them and on {far} of all {bench}; {} lights", median * 3.0 + 1.0, bench_lights);
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (k, ms, sp, late) in all.iter().take(8) {
            println!("    frame {k:>5}: {ms:>6.2} ms = poll {:.2} upload {:.2} cull {:.2} lists {:.2} hooks {:.2} encode {:.2} finish {:.2} submit {:.2}; gpu {:.2} ms; flags {:04b}; sleep ran {late:.2} ms over",
                sp.poll, sp.upload, sp.cull, sp.shadow_lists, sp.hooks, sp.encode, sp.finish, sp.submit, sp.gpu_last, sp.what);
        }
        println!("  draws [opaque, cutout, water+glass, lod, shadow near, shadow far]: {:?}", r.draw_split());
        for p in r.pass_stats() { println!("  {:<14} {:.3} ms", p.name, p.gpu_ms); }
    }
}
