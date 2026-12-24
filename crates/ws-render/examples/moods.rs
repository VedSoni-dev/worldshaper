//! Moods: every biome shot from the ground in a world made of that biome alone, and what laws do to the sky.
//! `scripts/cargo-lock.sh run --release -p ws-render --example moods -- target/moods [--only name] [--biomes] [--laws] [--radius 4] [--size 1920x1080]`
//! Writes one png per shot and contact sheets (`biomes_1.png`, `biomes_2.png`, `laws.png`, `change.png`).
use glam::Vec3;
use std::sync::Arc;
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;

#[path = "shared/world.rs"] mod world;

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

/// Pictures side by side, each shrunk by `k`.
struct Sheet { px: Vec<u8>, w: usize, h: usize, k: usize, cols: usize, rows: usize, n: usize }
impl Sheet {
    fn new(w: u32, h: u32, k: usize, cols: usize, rows: usize) -> Sheet {
        let (tw, th) = (w as usize / k, h as usize / k);
        Sheet { px: vec![255; tw * cols * th * rows * 4], w: w as usize, h: h as usize, k, cols, rows, n: 0 }
    }
    fn add(&mut self, rgba: &[u8]) {
        if self.n >= self.cols * self.rows { return; }
        let (k, tw, th) = (self.k, self.w / self.k, self.h / self.k);
        let (cx, cy) = (self.n % self.cols, self.n / self.cols);
        for y in 0..th { for x in 0..tw {
            let mut sum = [0u32; 3];
            for j in 0..k { for i in 0..k { let o = ((y * k + j) * self.w + x * k + i) * 4; for c in 0..3 { sum[c] += rgba[o + c] as u32; } } }
            let o = ((cy * th + y) * tw * self.cols + cx * tw + x) * 4;
            for c in 0..3 { self.px[o + c] = (sum[c] / (k * k) as u32) as u8; }
        } }
        self.n += 1;
    }
    fn save(&self, path: &std::path::Path) {
        if self.n == 0 { return; }
        save(path, (self.w / self.k * self.cols) as u32, (self.h / self.k * self.rows) as u32, &self.px);
        println!("sheet -> {}", path.display());
    }
}

/// A place to stand in the open and the way to look: a rise near the middle, facing where the land falls gently away.
fn vantage(g: &ws_gen::Generator, centre: ColumnPos) -> (Vec3, Vec3) {
    let (cx, cz) = (centre.x * 32 + 16, centre.z * 32 + 16);
    let top = |x: i32, z: i32| { let s = g.surface(x, z); let gr = g.ground(x, z); (s.y.max(gr.water), s.canopy as i32, gr.water > gr.y) };
    let mut best: Option<(i32, i32, i32)> = None;
    for dz in (-28..=28).step_by(4) { for dx in (-28..=28).step_by(4) {
        let (x, z) = (cx + dx, cz + dz);
        let (y, canopy, wet) = top(x, z);
        // not in water, not inside a crown, nor right beside one
        if wet || canopy > 0 || top(x + 2, z).1 > 0 || top(x - 2, z).1 > 0 || top(x, z + 2).1 > 0 || top(x, z - 2).1 > 0 { continue; }
        if best.is_none_or(|b| y > b.0) { best = Some((y, x, z)); }
    } }
    let (y, x, z) = best.unwrap_or_else(|| (top(cx, cz).0 + 1, cx, cz));
    let eye = Vec3::new(x as f32 + 0.5, y as f32 + 1.0 + 1.7, z as f32 + 0.5);
    let (mut dir, mut dir_score) = (Vec3::NEG_Z, f32::MIN);
    for k in 0..16 {
        let a = k as f32 / 16.0 * std::f32::consts::TAU;
        let mut score = 0.0;
        for rad in [10.0f32, 20.0, 36.0, 56.0, 84.0, 112.0] {
            let (t, canopy, _) = top(x + (a.cos() * rad) as i32, z + (a.sin() * rad) as i32);
            // land a little below the eye reads best: neither a wall nor a void
            let drop = eye.y - (t + canopy) as f32;
            score -= (drop - 2.0 - rad * 0.06).abs().min(16.0);
        }
        if score > dir_score { dir_score = score; dir = Vec3::new(a.cos(), -0.04, a.sin()); }
    }
    (eye, eye + dir * 40.0)
}

/// A place to stand underground in the middle column: floor underfoot, head room, and the longest way to look.
fn cave_vantage(g: &ws_gen::Generator, centre: ColumnPos) -> Option<(Vec3, Vec3)> {
    let mut buf = ws_gen::ColumnBuf::new(centre);
    g.fill(centre, &mut buf);
    let (ox, oz) = buf.origin();
    const DIRS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let mut best: Option<(i32, Vec3, Vec3)> = None;
    for lz in 3..29 { for lx in 3..29 {
        let (x, z) = (ox + lx, oz + lz);
        let roof = buf.ground_at(x, z).unwrap_or(0);
        for y in 6..(roof - 6).max(6) {
            if !buf.get(x, y, z).is_air() || !buf.get(x, y + 1, z).is_air() || buf.get(x, y - 1, z).is_air() { continue; }
            let (mut total, mut far, mut far_dir) = (0, 0, DIRS[0]);
            for d in DIRS {
                let mut n = 0;
                while n < 30 && buf.contains(x + d.0 * (n + 1), z + d.1 * (n + 1)) && buf.get(x + d.0 * (n + 1), y + 1, z + d.1 * (n + 1)).is_air() { n += 1; }
                total += n.min(10);
                if n > far { far = n; far_dir = d; }
            }
            let score = total + far * 2;
            if best.as_ref().is_none_or(|b| score > b.0) {
                let eye = Vec3::new(x as f32 + 0.5, y as f32 + 1.62, z as f32 + 0.5);
                best = Some((score, eye, eye + Vec3::new(far_dir.0 as f32, -0.08, far_dir.1 as f32) * 10.0));
            }
        }
    } }
    best.filter(|b| b.0 >= 24).map(|b| (b.1, b.2))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir = std::path::PathBuf::from("target/moods");
    let (mut w, mut h, mut radius, mut only) = (1920u32, 1080u32, 4i32, None::<String>);
    let (mut biomes, mut laws) = (false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); w = a.parse().expect("w"); h = b.parse().expect("h"); }
            "--radius" => { i += 1; radius = args[i].parse().expect("radius"); }
            "--only" => { i += 1; only = Some(args[i].clone()); }
            "--biomes" => biomes = true,
            "--laws" => laws = true,
            s => out_dir = s.into(),
        }
        i += 1;
    }
    if !biomes && !laws { biomes = true; laws = true; }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let reg = Arc::new(ws_content::content().registry.clone());
    let mut r = Renderer::new_without_hooks(w, h, &AppSettings::default()).expect("renderer");
    r.registry(reg.clone());
    let mut snap = Snapshot::default();
    let mut clock = 100.0f32;
    let mut step = |r: &mut Renderer, snap: &Snapshot, cam: Camera, frames: usize, clock: &mut f32| {
        for _ in 0..frames { *clock += 1.0 / 60.0; r.frame(&FrameInput { snap, alpha: 1.0, cam, time: *clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true }); }
    };
    let wanted = |name: &str| only.as_deref().is_none_or(|o| name.contains(o));

    if biomes {
        let mut sheets = [Sheet::new(w, h, 4, 4, 4), Sheet::new(w, h, 4, 4, 4)];
        for (i, b) in reg.biomes.iter().enumerate() {
            let name = format!("{:02}_{}", i, b.name.to_lowercase().replace([' ', '\''], "_"));
            if !wanted(&name) { continue; }
            let st = WorldSettings { seed: 7, classic_valley: false, biomes: BiomeMix::Single, single_biome: i as u8, ..WorldSettings::default() };
            let wd = world::build_in(&st, reg.clone(), radius, 10);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            for t in wd.tiles { r.lod(t); }
            // as the sim fills the sky for a player standing in this biome
            snap.sky = SkyState { time: 0.17, cloud: 0.3, wind: [0.9, 0.35], moon_phase: 0.42, sky_tint: b.sky_tint, grass_tint: b.grass_tint, fog_tint: b.fog_tint, ..SkyState::default() };
            snap.player.glow = 0;
            let cave = if b.cave { cave_vantage(&wd.generator, wd.centre) } else { None };
            let (eye, look) = match cave {
                Some(v) => { snap.sky.in_cave = 1.0; snap.player.glow = 13; v }
                None => vantage(&wd.generator, wd.centre),
            };
            snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
            let cam = cam_at(eye, look, 75.0);
            step(&mut r, &snap, cam, 2, &mut clock);
            r.flush_uploads();
            clock += 5.0;
            step(&mut r, &snap, cam, 30, &mut clock);
            let px = r.capture(w, h);
            let path = out_dir.join(format!("biome_{name}.png"));
            save(&path, w, h, &px);
            sheets[(i / 16).min(1)].add(&px);
            println!("{name:<28} sky {:06X} fog {:06X} grass {:06X}{} eye {eye:?} -> {}", b.sky_tint, b.fog_tint, b.grass_tint, if cave.is_some() { " (underground)" } else { "" }, path.display());
        }
        sheets[0].save(&out_dir.join("biomes_1.png"));
        sheets[1].save(&out_dir.join("biomes_2.png"));
    }

    if laws {
        let wd = world::build(radius.max(5));
        let sp = Vec3::new(wd.spawn.x as f32 + 0.5, wd.spawn.y as f32, wd.spawn.z as f32 + 0.5);
        r.clear_world();
        for m in wd.meshes { r.mesh(m); }
        for t in wd.tiles { r.lod(t); }
        let eye = sp + Vec3::new(-14.0, 9.0, -30.0);
        snap.player.glow = 0;
        snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
        let base = SkyState { time: 0.2, cloud: 0.3, wind: [0.9, 0.35], moon_phase: 0.42, ..SkyState::default() };
        let day_look = sp + Vec3::new(-60.0, 6.0, -90.0);
        // towards the first moon, kept low enough that the land stays in the picture
        let moon_look = |s: &SkyState, lift: f32| { let m = ws_render::sky::env(s).moon_dir; let flat = Vec3::new(m.x, 0.0, m.z).normalize(); eye + flat * 60.0 + Vec3::Y * 60.0 * lift };
        let night = SkyState { time: 0.56, cloud: 0.15, ..base };
        let shots: Vec<(&str, SkyState, f32, f32)> = vec![
            ("law_00_as_it_was", base, 75.0, -1.0),
            ("law_01_red_sky", SkyState { sky_tint: 0xC8402C, ..base }, 75.0, -1.0),
            ("law_02_green_sky_violet_grass", SkyState { sky_tint: 0x7FD8A0, grass_tint: 0x9A60D0, ..base }, 75.0, -1.0),
            ("law_03_gold_water_rose_grass", SkyState { water_tint: 0xE0B030, grass_tint: 0xD890A0, ..base }, 75.0, -1.0),
            ("law_04_night_as_it_was", night, 80.0, 0.30),
            ("law_05_great_moon", SkyState { moon_size: 4.5, ..night }, 80.0, 0.30),
            ("law_06_five_moons", SkyState { moons: 5, moon_size: 1.6, ..night }, 100.0, 0.42),
            ("law_07_no_moon_crowded_stars", SkyState { moons: 0, stars: 4.0, ..night }, 90.0, 0.50),
            ("law_08_three_moons_violet_night", SkyState { moons: 3, moon_size: 2.2, sky_tint: 0xB090E0, stars: 2.0, ..night }, 90.0, 0.36),
            ("law_09_thick_air", SkyState { fog: 3.0, ..base }, 75.0, -1.0),
            ("law_10_clear_air_no_stars", SkyState { fog: 0.3, stars: 0.0, time: 0.56, ..base }, 80.0, 0.30),
            ("law_11_black_sky_day", SkyState { sky_tint: 0x101018, ..base }, 75.0, -1.0),
        ];
        let mut sheet = Sheet::new(w, h, 4, 4, 3);
        let first = cam_at(eye, day_look, 75.0);
        snap.sky = base;
        step(&mut r, &snap, first, 2, &mut clock);
        r.flush_uploads();
        clock += 5.0;
        for (name, sky, fov, lift) in &shots {
            if !wanted(name) { continue; }
            snap.sky = *sky;
            let cam = cam_at(eye, if *lift < 0.0 { day_look } else { moon_look(sky, *lift) }, *fov);
            // a photo of a state that was just set, not of the change
            r.snap_atmosphere();
            step(&mut r, &snap, cam, 30, &mut clock);
            let px = r.capture(w, h);
            let path = out_dir.join(format!("{name}.png"));
            save(&path, w, h, &px);
            sheet.add(&px);
            println!("{name:<34} -> {}", path.display());
        }
        sheet.save(&out_dir.join("laws.png"));

        // a law taking hold, watched: the same view 0, 0.5, 1.5, 3, 6 and 12 seconds after the sky state changes
        if wanted("change") {
            for (name, from, to, lift, fov) in [("change_day", base, SkyState { sky_tint: 0xC8402C, grass_tint: 0x9A60D0, water_tint: 0xE0B030, fog: 2.0, ..base }, -1.0, 75.0),
                ("change_night", night, SkyState { moons: 5, moon_size: 2.4, stars: 3.5, sky_tint: 0xB090E0, ..night }, 0.42, 100.0)] {
                let mut sheet = Sheet::new(w, h, 3, 3, 2);
                snap.sky = from;
                let cam = cam_at(eye, if lift < 0.0 { day_look } else { moon_look(&from, lift) }, fov);
                r.snap_atmosphere();
                step(&mut r, &snap, cam, 30, &mut clock);
                snap.sky = to;
                let mut at = 0;
                for frames in [0usize, 30, 90, 180, 360, 720] {
                    step(&mut r, &snap, cam, frames - at, &mut clock);
                    at = frames;
                    sheet.add(&r.capture(w, h));
                }
                sheet.save(&out_dir.join(format!("{name}.png")));
            }
        }
    }
}
