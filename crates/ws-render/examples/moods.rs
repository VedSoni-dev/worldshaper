//! Moods: every biome shot from the ground at four times of day in a world made of that biome alone, the story places and boss
//! arenas, the best caves near the valley, and what laws do to the sky. `WS_SHADERS=crates/ws-render/src/shaders` reads shaders from disk.
//! `scripts/cargo-lock.sh run --release -p ws-render --example moods -- target/moods [--only name] [--time noon] [--biomes] [--laws] [--places] [--caves] [--borders] [--pairs] [--seed n] [--radius 4] [--size 1920x1080]`
//! Writes one png per shot and contact sheets (`sheet_0.png`.., `places.png`, `caves.png`, `laws.png`, `change_*.png`).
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

/// Free distance along a ray through the blocks, up to `max` metres, and whether it ended on a leaf or a trunk.
fn free(c: &world::Cols, reg: &Registry, from: Vec3, dir: Vec3, max: f32) -> f32 {
    let mut t = 0.4;
    while t < max {
        let p = from + dir * t;
        let cell = c.cell(BlockPos::from_vec(p));
        if !cell.is_air() { let d = reg.block(cell.block()); if d.shape == Shape::Cube || t < 2.2 { return t; } }
        t += 0.5;
    }
    max
}

/// Eyes and view directions within `reach` of a middle, scored by what is seen: open in front, things of interest at 8 to 45 m,
/// nothing in the face. `want` = a compass direction to stay near (radians, 0 = east, half pi = south), `slack` how near.
fn vantage(c: &world::Cols, reg: &Registry, mid: BlockPos, reach: i32, want: Option<(f32, f32)>) -> (Vec3, Vec3) {
    let leaf = Sym::new("leaf");
    let mut best = (f32::MIN, Vec3::ZERO, Vec3::NEG_Z);
    for dz in (-reach..=reach).step_by(5) { for dx in (-reach..=reach).step_by(5) {
        let (x, z) = (mid.x + dx, mid.z + dz);
        // the ground: the highest solid cube that is no leaf, with nothing over it for a few metres
        let Some(col) = c.0.get(&ColumnPos::new(x >> 5, z >> 5)) else { continue };
        let mut y = col.height[((x & 31) | (z & 31) << 5) as usize] as i32;
        while y > 1 { let k = c.cell(BlockPos::new(x, y, z)); if !k.is_air() { let d = reg.block(k.block()); if d.shape == Shape::Cube && !d.tags.contains(&leaf) || d.shape == Shape::Liquid { break; } } y -= 1; }
        if reg.block(c.cell(BlockPos::new(x, y, z)).block()).shape == Shape::Liquid { continue; }
        if (1..=4).any(|k| { let q = c.cell(BlockPos::new(x, y + k, z)); !q.is_air() && (k > 1 || reg.block(q.block()).shape == Shape::Cube) }) { continue; }
        let eye = Vec3::new(x as f32 + 0.5, y as f32 + 1.0 + 1.62, z as f32 + 0.5);
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            if let Some((w, slack)) = want { let d = (a - w + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; if d.abs() > slack { continue; } }
            let mut score = -0.05 * ((dx * dx + dz * dz) as f32).sqrt();
            for j in -4..=4 {
                let b = a + j as f32 * 0.13;
                for e in [-0.10f32, 0.02, 0.16] {
                    let d = free(c, reg, eye, Vec3::new(b.cos() * e.cos(), e.sin(), b.sin() * e.cos()), 56.0);
                    score += if d < 5.0 { -10.0 } else if d < 9.0 { -2.0 } else if d < 46.0 { 2.2 } else { 1.2 };
                }
            }
            if score > best.0 { best = (score, eye, Vec3::new(a.cos(), -0.03, a.sin())); }
        }
    } }
    (best.1, best.1 + best.2 * 40.0)
}

/// Underground: floor underfoot, head room, the longest way to look, and as much glow in view as there is.
fn cave_vantage(c: &world::Cols, reg: &Registry, mid: BlockPos, reach: i32, y_max: i32) -> Option<(Vec3, Vec3)> {
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for dz in (-reach..=reach).step_by(3) { for dx in (-reach..=reach).step_by(3) {
        let (x, z) = (mid.x + dx, mid.z + dz);
        let Some(col) = c.0.get(&ColumnPos::new(x >> 5, z >> 5)) else { continue };
        let roof = (col.height[((x & 31) | (z & 31) << 5) as usize] as i32 - 12).min(y_max);
        for y in 6..roof {
            if c.cell(BlockPos::new(x, y - 1, z)).is_air() || (0..3).any(|k| !c.cell(BlockPos::new(x, y + k, z)).is_air()) { continue; }
            if col.light_raw(BlockPos::new(x, y + 1, z)) >> 4 > 2 { continue; }
            let eye = Vec3::new(x as f32 + 0.5, y as f32 + 1.62, z as f32 + 0.5);
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU;
                let mut score = 0.0;
                for j in -3..=3 { for e in [-0.25f32, 0.0, 0.25] {
                    let b = a + j as f32 * 0.17;
                    let dir = Vec3::new(b.cos() * e.cos(), e.sin(), b.sin() * e.cos());
                    let d = free(c, reg, eye, dir, 34.0);
                    score += if d < 3.0 { -6.0 } else { d.min(26.0) * 0.12 };
                    let hit = c.cell(BlockPos::from_vec(eye + dir * (d - 0.6)));
                    score += (c.0.get(&BlockPos::from_vec(eye + dir * d).column()).map(|q| q.light_raw(BlockPos::from_vec(eye + dir * (d - 0.8))) & 15).unwrap_or(0)) as f32 * 0.16;
                    let _ = hit;
                } }
                if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, eye, eye + Vec3::new(a.cos(), -0.03, a.sin()) * 10.0)); }
            }
        }
    } }
    best.map(|b| (b.1, b.2))
}

/// The camera around a place built by hand: from a ring of points outside it, the one that sees most of its middle.
fn orbit(c: &world::Cols, reg: &Registry, at: BlockPos, size: i32, height: f32, under: bool) -> (Vec3, Vec3) {
    let look = Vec3::new(at.x as f32 + 0.5, at.y as f32 + height, at.z as f32 + 0.5);
    let mut best = (f32::MIN, look + Vec3::new(20.0, 10.0, 20.0));
    for ring in [0.45f32, 0.62, 0.85, 1.1] { for up in [2.0f32, 4.0, 8.0, 13.0] { for k in 0..24 {
        if under && ring > 0.7 { continue; }
        let a = k as f32 / 24.0 * std::f32::consts::TAU;
        let eye = Vec3::new(at.x as f32 + a.cos() * size as f32 * ring, at.y as f32 + up, at.z as f32 + a.sin() * size as f32 * ring);
        if !c.cell(BlockPos::from_vec(eye)).is_air() || !c.cell(BlockPos::from_vec(eye - Vec3::Y)).is_air() { continue; }
        let to = look - eye; let dist = to.length();
        let mut score = -ring * 2.0 - if up > 10.0 { 6.0 } else { 0.0 } + if under { 0.0 } else { ring * 6.0 };
        let right = to.cross(Vec3::Y).normalize();
        for i in -4..=4 { for j in -2..=3 {
            let d = (to / dist + right * i as f32 * 0.11 + Vec3::Y * j as f32 * 0.09).normalize();
            let f = free(c, reg, eye, d, dist + 10.0);
            score += if f < 3.0 { -5.0 } else { (f / dist).min(1.0) * 1.5 };
        } }
        if score > best.0 { best = (score, eye); }
    } } }
    (best.1, look)
}

/// The five cameras of the before and after pairs: (name, eye, look, sky, biome). Found by searching the world, so they stay put
/// as long as the world does.
fn first_hit(c: &world::Cols, from: Vec3, dir: Vec3, max: f32) -> (f32, BlockPos, Cell) {
    let mut t = 0.3;
    while t < max { let p = BlockPos::from_vec(from + dir * t); let k = c.cell(p); if !k.is_air() { return (t, p, k); } t += 0.3; }
    (max, BlockPos::from_vec(from + dir * max), Cell::AIR)
}
/// `kind` 0 = across water to lamps, 1 = a lit room with much in it, 2 = a street between lit houses.
fn find_view(c: &world::Cols, reg: &Registry, mid: BlockPos, reach: i32, kind: u8) -> (Vec3, Vec3) {
    let light = |p: BlockPos| c.0.get(&p.column()).map(|q| q.light_raw(p)).unwrap_or(0);
    let mut best = (f32::MIN, Vec3::ZERO, Vec3::NEG_Z);
    for dz in (-reach..=reach).step_by(2) { for dx in (-reach..=reach).step_by(2) { for y in mid.y - 14..mid.y + 14 {
        let p = BlockPos::new(mid.x + dx, y, mid.z + dz);
        let floor = c.cell(p.offset(0, -1, 0));
        if floor.is_air() || reg.block(floor.block()).shape != Shape::Cube || !c.cell(p).is_air() && reg.block(c.cell(p).block()).shape == Shape::Cube || !c.cell(p.offset(0, 1, 0)).is_air() || !c.cell(p.offset(0, 2, 0)).is_air() { continue; }
        let l = light(p.offset(0, 1, 0));
        let roofed = c.0.get(&p.column()).is_none_or(|q| q.height[((p.x & 31) | (p.z & 31) << 5) as usize] as i32 > y + 2);
        if roofed != (kind == 1) || kind == 1 && l & 15 < 7 { continue; }
        let eye = Vec3::new(p.x as f32 + 0.5, y as f32 + 1.62, p.z as f32 + 0.5);
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            let mut score = 0.0;
            let mut seen: Vec<u16> = Vec::new();
            for i in -4..=4 { for e in [-0.42f32, -0.26, -0.14, -0.02, 0.10, 0.24] {
                let b = a + i as f32 * 0.14;
                let dir = Vec3::new(b.cos() * e.cos(), e.sin(), b.sin() * e.cos());
                let (t, hp, cell) = first_hit(c, eye, dir, 60.0);
                if t < 1.6 || kind == 2 && t < 5.0 && e > -0.3 { score -= 8.0; continue; }
                if cell.is_air() { score -= 0.3; continue; }
                let id = cell.block().0; if !seen.contains(&id) { seen.push(id); }
                let wet = reg.block(cell.block()).shape == Shape::Liquid;
                let lit = (light(BlockPos::from_vec(eye + dir * (t - 0.6))) & 15) as f32;
                score += match kind { 0 => if wet && e < -0.1 { 2.0 } else if !wet && e > -0.2 && t > 6.0 && t < 50.0 { lit * 0.5 } else { 0.0 }, 1 => if t > 3.0 && t < 11.0 { 0.7 } else { 0.0 }, _ => if wet { -1.0 } else { lit * 0.22 + if t > 7.0 && t < 34.0 { 0.6 } else { 0.0 } } };
            } }
            score += seen.len() as f32 * if kind == 1 { 2.2 } else { 0.5 };
            if score > best.0 { best = (score, eye, Vec3::new(a.cos(), -0.06, a.sin())); }
        }
    } } }
    println!("view {kind}: score {:.1} at {:?}", best.0, best.1);
    (best.1, best.1 + best.2 * 20.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir = std::path::PathBuf::from("target/moods");
    let mut views_asked: Vec<String> = Vec::new();
    let (mut w, mut h, mut radius, mut only) = (1920u32, 1080u32, 4i32, None::<String>);
    let (mut biomes, mut laws, mut places, mut caves, mut pairs, mut borders, mut time_only, mut seed) = (false, false, false, false, false, false, None::<String>, WorldSettings::default().seed);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); w = a.parse().expect("w"); h = b.parse().expect("h"); }
            "--radius" => { i += 1; radius = args[i].parse().expect("radius"); }
            "--only" => { i += 1; only = Some(args[i].clone()); }
            "--biomes" => biomes = true,
            "--laws" => laws = true,
            "--places" => places = true,
            "--caves" => caves = true,
            "--borders" => borders = true,
            "--pairs" => pairs = true,
            "--view" => { i += 1; pairs = true; views_asked.push(args[i].clone()); }
            "--time" => { i += 1; time_only = Some(args[i].clone()); }
            "--seed" => { i += 1; seed = args[i].parse().expect("seed"); }
            s => out_dir = s.into(),
        }
        i += 1;
    }
    if !biomes && !laws && !places && !caves && !pairs && !borders { biomes = true; laws = true; places = true; caves = true; }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let reg = Arc::new(ws_content::content().registry.clone());
    let mut r = Renderer::new_without_hooks(w, h, &AppSettings::default()).expect("renderer");
    r.registry(reg.clone());
    let mut snap = Snapshot::default();
    let mut clock = 100.0f32;
    let step = |r: &mut Renderer, snap: &Snapshot, cam: Camera, frames: usize, clock: &mut f32| {
        let mut st = ws_render::FrameStats::default();
        for _ in 0..frames { *clock += 1.0 / 60.0; st = r.frame(&FrameInput { snap, alpha: 1.0, cam, time: *clock, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true }); }
        st
    };
    let wanted = |name: &str| only.as_deref().is_none_or(|o| name.contains(o));

    const TIMES: [(&str, f32); 4] = [("1morning", 0.045), ("2noon", 0.19), ("3dusk", 0.478), ("4night", 0.70)];
    if biomes {
        let mut sheets: Vec<Sheet> = (0..8).map(|_| Sheet::new(w, h, 4, 4, 4)).collect();
        for (i, b) in reg.biomes.iter().enumerate() {
            let name = format!("{:02}_{}", i, b.key);
            if !wanted(&name) { continue; }
            let st = WorldSettings { seed: 7, classic_valley: false, biomes: BiomeMix::Single, single_biome: i as u8, ..WorldSettings::default() };
            let generator = ws_gen::Generator::new(&st, reg.clone());
            let (spawn, _) = generator.spawn();
            let centre = ColumnPos::new(spawn.x >> 5, spawn.z >> 5);
            let (wd, cols) = world::build_at(generator, reg.clone(), spawn, centre, radius, 12);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            for t in wd.tiles { r.lod(t); }
            let mid = BlockPos::new(centre.x * 32 + 16, 0, centre.z * 32 + 16);
            let mut views: Vec<(Vec3, Vec3)> = Vec::new();
            for (k, (_, time)) in TIMES.iter().enumerate() {
                let env = ws_render::sky::env(&SkyState { time: *time, ..SkyState::default() });
                let to = if k == 3 { env.moon_dir } else { env.sun_dir };
                let az = to.z.atan2(to.x);
                let v = if b.cave { cave_vantage(&cols, &reg, mid, 40, 200) } else { None };
                views.push(v.unwrap_or_else(|| match k { 0 | 2 | 3 => vantage(&cols, &reg, mid, 40, Some((az, 0.9))), _ => vantage(&cols, &reg, mid, 40, None) }));
            }
            // as the sim fills the snapshot for a player standing in this biome
            let hud = HudView { biome: b.name.clone(), ..(*snap.hud).clone() };
            snap.hud = Arc::new(hud);
            for (k, (tn, time)) in TIMES.iter().enumerate() {
                if let Some(o) = &time_only && !tn.contains(o.as_str()) { continue; }
                let (eye, look) = views[k];
                snap.sky = SkyState { time: *time, cloud: 0.3, wind: [0.9, 0.35], moon_phase: 0.42, sky_tint: b.sky_tint, grass_tint: b.grass_tint, fog_tint: b.fog_tint, in_cave: if b.cave { 1.0 } else { 0.0 }, ..SkyState::default() };
                snap.player.glow = if b.cave && k > 1 { 11 } else { 0 };
                snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
                let cam = cam_at(eye, look, 75.0);
                r.snap_atmosphere();
                step(&mut r, &snap, cam, 2, &mut clock);
                r.flush_uploads();
                clock += 5.0;
                step(&mut r, &snap, cam, 30, &mut clock);
                while r.pending_uploads() > 0 { step(&mut r, &snap, cam, 4, &mut clock); }
                step(&mut r, &snap, cam, 6, &mut clock);
                let px = r.capture(w, h);
                save(&out_dir.join(format!("{name}_{tn}.png")), w, h, &px);
                sheets[i / 4].add(&px);
                println!("{name:<24} {tn:<9} eye {eye:?}");
            }
        }
        for (i, s) in sheets.iter().enumerate() { s.save(&out_dir.join(format!("sheet_{i}.png"))); }
    }

    if places {
        let st = WorldSettings { seed, ..WorldSettings::default() };
        let mut sheet = Sheet::new(w, h, 4, 4, 6);
        let list = ws_gen::Generator::new(&st, reg.clone()).story_places();
        for (key, at) in list {
            let key = key.as_str();
            if key.starts_with("clue_") || !wanted(key) { continue; }
            let generator = ws_gen::Generator::new(&st, reg.clone());
            let def = reg.structures.iter().find(|s| s.key.as_str() == key).expect("structure");
            let size = def.size.0.max(def.size.2) as i32;
            let (spawn, _) = generator.spawn();
            let (wd, cols) = world::build_at(generator, reg.clone(), spawn, at.column(), radius.min(4), 12);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            for t in wd.tiles { r.lod(t); }
            let top = cols.0.get(&at.column()).map(|c| c.light_raw(BlockPos::new(at.x, at.y + 2, at.z)) >> 4).unwrap_or(15);
            let ground = wd.generator.ground_y(at.x, at.z);
            let under = at.y < ground - 8;
            let (eye, look) = orbit(&cols, &reg, at, size, (def.size.1 as f32 * 0.35).min(9.0), under);
            let b = &reg.biomes[cols.biome(at.x, at.z) as usize];
            snap.hud = Arc::new(HudView { biome: b.name.clone(), ..(*snap.hud).clone() });
            println!("{key:<22} at {at:?} size {size} ground {ground} sky light {top} biome {} eye {eye:?}", b.name);
            for (k, (tn, time)) in TIMES.iter().enumerate() {
                if let Some(o) = &time_only && !tn.contains(o.as_str()) { continue; }
                if time_only.is_none() && k != (if under { 1 } else { 2 }) { continue; }
                snap.sky = SkyState { time: *time, cloud: 0.35, wind: [0.9, 0.35], moon_phase: 0.42, sky_tint: b.sky_tint, grass_tint: b.grass_tint, fog_tint: b.fog_tint, in_cave: if under { 1.0 } else { 0.0 }, ..SkyState::default() };
                snap.player.glow = if under { 8 } else { 0 };
                snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
                let cam = cam_at(eye, look, 75.0);
                r.snap_atmosphere();
                step(&mut r, &snap, cam, 2, &mut clock);
                r.flush_uploads();
                clock += 5.0;
                step(&mut r, &snap, cam, 30, &mut clock);
                while r.pending_uploads() > 0 { step(&mut r, &snap, cam, 4, &mut clock); }
                step(&mut r, &snap, cam, 6, &mut clock);
                let px = r.capture(w, h);
                save(&out_dir.join(format!("place_{key}_{tn}.png")), w, h, &px);
                sheet.add(&px);
            }
        }
        sheet.save(&out_dir.join("places.png"));
    }

    if borders {
        // where two lands meet: walk the wild world until the ground changes biome under open sky
        let st = WorldSettings { seed: 7, classic_valley: false, biomes: BiomeMix::Strange, ..WorldSettings::default() };
        let probe = ws_gen::Generator::new(&st, reg.clone());
        let mut n = 0; let mut k = 0i32;
        while n < 4 && k < 4000 {
            k += 1;
            let (x, z) = ((k % 60 - 30) * 48, (k / 60) * 64);
            let (a, b) = (probe.ground(x, z), probe.ground(x + 40, z));
            if a.biome == b.biome || a.water > a.y || b.water > b.y || (a.y - b.y).abs() > 8 || reg.biomes[a.biome as usize].grass_tint == reg.biomes[b.biome as usize].grass_tint { continue; }
            n += 1; k += 7;
            let mid = BlockPos::new(x + 20, a.y, z);
            let generator = ws_gen::Generator::new(&st, reg.clone());
            let (wd, cols) = world::build_at(generator, reg.clone(), mid, mid.column(), 4, 12);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            for t in &wd.tiles { let g = |dx: i32, dz: i32| wd.generator.ground(t.pos.x * 32 + dx, t.pos.z * 32 + dz).biome; r.biomes(t.pos, [g(8, 8), g(24, 8), g(8, 24), g(24, 24)]); }
            for t in wd.tiles { r.lod(t); }
            let here = &reg.biomes[a.biome as usize];
            snap.hud = Arc::new(HudView { biome: here.name.clone(), ..(*snap.hud).clone() });
            snap.sky = SkyState { time: 0.16, cloud: 0.3, sky_tint: here.sky_tint, grass_tint: here.grass_tint, fog_tint: here.fog_tint, ..SkyState::default() };
            let _ = cols;
            let eye = Vec3::new(x as f32 - 6.0, a.y as f32 + 13.0, z as f32 + 24.0);
            let cam = cam_at(eye, Vec3::new(x as f32 + 30.0, a.y as f32, z as f32 - 6.0), 75.0);
            r.snap_atmosphere();
            step(&mut r, &snap, cam, 2, &mut clock);
            r.flush_uploads();
            clock += 5.0;
            while r.pending_uploads() > 0 { step(&mut r, &snap, cam, 4, &mut clock); }
            step(&mut r, &snap, cam, 30, &mut clock);
            save(&out_dir.join(format!("border_{n}.png")), w, h, &r.capture(w, h));
            println!("border_{n}: {} | {}", here.name, reg.biomes[b.biome as usize].name);
        }
    }

    if caves {
        // the Classic world round the valley, looking for the brightest and the widest places under the ground
        let st = WorldSettings { seed, ..WorldSettings::default() };
        let mut sheet = Sheet::new(w, h, 4, 4, 3);
        let probe = ws_gen::Generator::new(&st, reg.clone());
        let mut found: Vec<(i32, ColumnPos, u8)> = Vec::new();
        for dz in -24..=24i32 { for dx in -24..=24i32 {
            let c = ColumnPos::new(dx, dz);
            if (dx + dz) % 2 != 0 { continue; }
            let col = probe.column(c);
            let mut lit = 0; 
            for y in (4..96).step_by(2) { for i in 0..64 { let p = BlockPos::new(c.x * 32 + (i % 8) * 4 + 1, y, c.z * 32 + (i / 8) * 4 + 1); let l = col.light_raw(p); if col.get(p).is_air() && l >> 4 < 2 { lit += (l & 15) as i32; } } }
            found.push((lit, c, 0));
        } }
        found.sort_by_key(|f| -f.0);
        let mut taken: Vec<ColumnPos> = Vec::new();
        for (lit, c, _) in found {
            if taken.len() >= 8 { break; }
            if taken.iter().any(|t| t.dist2(c) < 40) { continue; }
            let name = format!("cave_{}", taken.len());
            taken.push(c);
            if !wanted(&name) { continue; }
            let generator = ws_gen::Generator::new(&st, reg.clone());
            let (spawn, _) = generator.spawn();
            let (wd, cols) = world::build_at(generator, reg.clone(), spawn, c, 2, 4);
            let mid = BlockPos::new(c.x * 32 + 16, 0, c.z * 32 + 16);
            let Some((eye, look)) = cave_vantage(&cols, &reg, mid, 22, 100) else { continue };
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            let grotto = reg.biomes.iter().find(|b| b.key.as_str() == if eye.y > 34.0 { "lumen_grotto" } else { "keening_hollows" }).expect("grotto");
            snap.hud = Arc::new(HudView { biome: grotto.name.clone(), ..(*snap.hud).clone() });
            snap.sky = SkyState { time: 0.2, sky_tint: grotto.sky_tint, grass_tint: grotto.grass_tint, fog_tint: grotto.fog_tint, in_cave: 1.0, ..SkyState::default() };
            snap.player.glow = 5;
            snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
            let cam = cam_at(eye, look, 80.0);
            r.snap_atmosphere();
            step(&mut r, &snap, cam, 2, &mut clock);
            r.flush_uploads();
            clock += 5.0;
            step(&mut r, &snap, cam, 40, &mut clock);
            let px = r.capture(w, h);
            save(&out_dir.join(format!("{name}.png")), w, h, &px);
            sheet.add(&px);
            println!("{name} column {c:?} glow {lit} eye {eye:?} look {:?}", (look - eye).normalize());
        }
        sheet.save(&out_dir.join("caves.png"));
    }

    if pairs {
        let valley = WorldSettings::default();
        let shoot = |r: &mut Renderer, snap: &mut Snapshot, clock: &mut f32, name: &str, eye: Vec3, look: Vec3, sky: SkyState, biome: &BiomeDef, glow: u8| {
            snap.hud = Arc::new(HudView { biome: biome.name.clone(), ..(*snap.hud).clone() });
            snap.sky = SkyState { sky_tint: biome.sky_tint, grass_tint: biome.grass_tint, fog_tint: biome.fog_tint, wind: [0.5, 0.2], moon_phase: 0.42, ..sky };
            snap.player.glow = glow;
            snap.player.pos = eye - Vec3::new(0.0, 1.62, 0.0); snap.player.prev = snap.player.pos; snap.player.eye = 1.62;
            let cam = cam_at(eye, look, 70.0);
            r.snap_atmosphere();
            step(r, snap, cam, 2, clock);
            r.flush_uploads();
            *clock += 5.0;
            step(r, snap, cam, 30, clock);
            while r.pending_uploads() > 0 { step(r, snap, cam, 4, clock); }
            step(r, snap, cam, 60, clock);
            let mut times: Vec<f32> = (0..90).map(|_| { step(r, snap, cam, 1, clock); r.cpu_split().gpu_last }).collect();
            times.sort_by(f32::total_cmp);
            let gpu = step(r, snap, cam, 1, clock);
            save(&out_dir.join(format!("{name}.png")), w, h, &r.capture(w, h));
            let passes: Vec<String> = r.pass_stats().iter().map(|p| format!("{} {:.2}", p.name, p.gpu_ms)).collect();
            println!("{name:<18} gpu best {:.2} median {:.2} ms, cpu {:.2} ms: {}", times[4], times[45], gpu.cpu_ms, passes.join(", "));
        };
        let biome = |key: &str| reg.biomes.iter().find(|b| b.key.as_str() == key).expect("biome");
        let generator = ws_gen::Generator::new(&valley, reg.clone());
        let (spawn, _) = generator.spawn();
        let (wd, cols) = world::build_at(generator, reg.clone(), spawn, ColumnPos::new(spawn.x >> 5, (spawn.z - 48) >> 5), 5, 14);
        r.clear_world();
        for m in wd.meshes { r.mesh(m); }
        for t in wd.tiles { r.lod(t); }
        let mid = BlockPos::new(-10, wd.generator.ground_y(-10, -82) + 1, -82);
        let village = Vec3::new(mid.x as f32, mid.y as f32, mid.z as f32);
        // `--view name:x,y,z:x,y,z:time:wetness` = any picture of the valley: eye, look, hour, how wet
        for v in &views_asked {
            let f: Vec<&str> = v.split(':').collect();
            let p = |s: &str| { let n: Vec<f32> = s.split(',').map(|x| x.parse().expect("number")).collect(); Vec3::new(n[0], n[1], n[2]) };
            shoot(&mut r, &mut snap, &mut clock, f[0], p(f[1]), p(f[2]), SkyState { time: f[3].parse().expect("time"), wetness: f[4].parse().expect("wet"), cloud: 0.25, ..SkyState::default() }, biome("home_valley"), 0);
        }
        if !views_asked.is_empty() { return; }
        if wanted("village_dusk") { let (e, l) = find_view(&cols, &reg, mid, 40, 2); shoot(&mut r, &mut snap, &mut clock, "village_dusk", e, l, SkyState { time: 0.515, wetness: 0.9, cloud: 0.45, ..SkyState::default() }, biome("home_valley"), 0); }
        if wanted("river_night") { let (e, l) = (Vec3::new(-14.0, 99.0, -43.0), Vec3::new(-44.0, 101.0, -38.0)); shoot(&mut r, &mut snap, &mut clock, "river_night", e, l, SkyState { time: 0.58, cloud: 0.25, ..SkyState::default() }, biome("home_valley"), 0); }
        if wanted("village_night") { let e = village + Vec3::new(20.0, 7.0, 24.0); shoot(&mut r, &mut snap, &mut clock, "village_night", e, village + Vec3::new(0.0, 2.0, 0.0), SkyState { time: 0.64, wetness: 0.8, cloud: 0.2, ..SkyState::default() }, biome("home_valley"), 0); }
        if wanted("workshop") { let (e, l) = find_view(&cols, &reg, mid, 40, 1); shoot(&mut r, &mut snap, &mut clock, "workshop", e, l, SkyState { time: 0.2, in_cave: 0.4, ..SkyState::default() }, biome("home_valley"), 0); }
        if wanted("forest_noon") {
            let i = reg.biomes.iter().position(|b| b.key.as_str() == "paleleaf_wood").expect("wood");
            let st = WorldSettings { seed: 7, classic_valley: false, biomes: BiomeMix::Single, single_biome: i as u8, ..WorldSettings::default() };
            let generator = ws_gen::Generator::new(&st, reg.clone());
            let (spawn, _) = generator.spawn();
            let c = ColumnPos::new(spawn.x >> 5, spawn.z >> 5);
            let (wd, cols) = world::build_at(generator, reg.clone(), spawn, c, 5, 12);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            for t in wd.tiles { r.lod(t); }
            let sun = ws_render::sky::sun_direction(0.17);
            let (e, l) = vantage(&cols, &reg, BlockPos::new(c.x * 32 + 16, 0, c.z * 32 + 16), 40, Some((sun.z.atan2(sun.x), 0.6)));
            shoot(&mut r, &mut snap, &mut clock, "forest_noon", e, l + Vec3::Y * 4.0, SkyState { time: 0.17, cloud: 0.25, ..SkyState::default() }, biome("paleleaf_wood"), 0);
        }
        if wanted("lumen_cave") {
            let generator = ws_gen::Generator::new(&valley, reg.clone());
            let c = ColumnPos::new(14, 12);
            let (wd, _) = world::build_at(generator, reg.clone(), spawn, c, 2, 2);
            r.clear_world();
            for m in wd.meshes { r.mesh(m); }
            let e = Vec3::new(478.5, 44.62, 399.5);
            shoot(&mut r, &mut snap, &mut clock, "lumen_cave", e, e + Vec3::new(-0.4997754, -0.029986449, -0.86563575) * 10.0, SkyState { time: 0.2, in_cave: 1.0, ..SkyState::default() }, biome("lumen_grotto"), 4);
        }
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
