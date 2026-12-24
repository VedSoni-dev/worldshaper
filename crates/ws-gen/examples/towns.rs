//! Settlements seen the way a player meets them: an overview and two views from eye height, drawn on the CPU from generated columns.
//!   cargo run --release -p ws-gen --example towns -- <out_dir> [n=6] [r=4000] [seed=N] [culture ...]
//! Lists every settlement within r of the origin, then draws the n nearest (or the nearest of each culture named):
//! <name>_top.png (isometric, whole settlement), <name>_street.png (standing at a door, looking at the square),
//! <name>_roof.png (from a roof beside the square). Also prints the cost of a column inside and outside settlements.
use std::{collections::HashMap, path::Path};
use ws_gen::{settlements, ColumnBuf, Generator};
use ws_types::*;

fn save(path: &Path, w: usize, h: usize, px: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
}
struct World { g: Generator, cols: HashMap<(i32, i32), Vec<Cell>>, buf: ColumnBuf }
impl World {
    fn cell(&mut self, x: i32, y: i32, z: i32) -> Cell {
        if !(0..WORLD_HEIGHT).contains(&y) { return Cell::AIR; }
        let k = (x >> 5, z >> 5);
        if !self.cols.contains_key(&k) { self.g.fill(ColumnPos::new(k.0, k.1), &mut self.buf); self.cols.insert(k, self.buf.cells.clone()); }
        self.cols[&k][(x & 31) as usize | ((z & 31) as usize) << 5 | (y as usize) << 10]
    }
    /// A box of the world as one array (x, z, y order inside).
    fn grab(&mut self, x0: i32, y0: i32, z0: i32, sx: i32, sy: i32, sz: i32) -> Vec<Cell> {
        let mut v = vec![Cell::AIR; (sx * sy * sz) as usize];
        for y in 0..sy { for z in 0..sz { for x in 0..sx { v[(x + z * sx + y * sx * sz) as usize] = self.cell(x0 + x, y0 + y, z0 + z); } } }
        v
    }
}
fn rgb(v: u32) -> [f32; 3] { [(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32] }

/// Isometric picture of a box, looking north-west.
fn iso(w: &mut World, x0: i32, y0: i32, z0: i32, sx: i32, sy: i32, sz: i32, u: i32) -> (usize, usize, Vec<u8>) {
    let cells = w.grab(x0, y0, z0, sx, sy, sz);
    let reg = w.g.reg.clone();
    let (pw, ph) = (((sx + sz) * u + 4) as usize, ((sx + sz) * u / 2 + sy * u + 6) as usize);
    let mut px = vec![236u8; pw * ph * 3];
    let ix = |x: i32, y: i32, z: i32| (x + z * sx + y * sx * sz) as usize;
    let open = |x: i32, y: i32, z: i32| -> bool { if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz { return true; } let c = cells[ix(x, y, z)]; c.is_air() || !matches!(reg.block(c.block()).shape, Shape::Cube) || reg.bprops(c.block()).get(Prop::Opaque) < 50 };
    let mut put = |x: i32, y: i32, c: [f32; 3], f: f32| { if x >= 0 && y >= 0 && (x as usize) < pw && (y as usize) < ph { let o = (y as usize * pw + x as usize) * 3; for q in 0..3 { px[o + q] = (c[q] * f).min(255.0) as u8; } } };
    for d in 0..sx + sz - 1 { for x in (d - sz + 1).max(0)..sx.min(d + 1) {
        let z = d - x;
        for y in 0..sy {
            let c = cells[ix(x, y, z)];
            if c.is_air() { continue; }
            let def = reg.block(c.block());
            let (side, top) = (rgb(def.look.base), rgb(if def.look.top != 0 { def.look.top } else { def.look.base }));
            let (ox, oy) = ((x - z + sz) * u, (x + z) * u / 2 + (sy - y) * u);
            let thin = !matches!(def.shape, Shape::Cube | Shape::Liquid | Shape::Slab | Shape::Stairs | Shape::Door | Shape::Pane);
            let hh = if matches!(def.shape, Shape::Slab | Shape::Liquid | Shape::Carpet) { (u / 2).max(1) } else { u };
            if matches!(def.shape, Shape::Cross | Shape::Tuft | Shape::Crop | Shape::Carpet | Shape::Mushroom | Shape::Torch) { put(ox, oy, side, 1.0); put(ox - 1, oy, side, 0.85); continue; }
            let (t, so, ea) = (open(x, y + 1, z), open(x, y, z + 1), open(x + 1, y, z));
            if !(t || so || ea) { continue; }
            for i in 0..u {
                if thin && (i < u / 3 || i > u - u / 3) { continue; }
                for j in 0..hh {
                    if so { put(ox - u + i, oy - hh + j + i / 2 + u / 2, side, 0.72); }
                    if ea { put(ox + i, oy - hh + j + (u - 1 - i) / 2 + u / 2, side, 0.86); }
                }
            }
            if t { for i in -u..u { let k = ((u as f32 - (i as f32 + 0.5).abs()) / 2.0) as i32; for j in -k..=k { if thin && (i.abs() > u / 3 || j.abs() > u / 4) { continue; } put(ox + i, oy - hh + u / 2 + j, top, 1.04); } } }
        }
    } }
    (pw, ph, px)
}

/// What a person standing at `eye` sees looking at `look`: one ray per pixel through the voxels, flat shading, distance haze.
fn view(w: &mut World, eye: [f32; 3], look: [f32; 3], pw: usize, ph: usize) -> Vec<u8> {
    const R: i32 = 112;
    let (x0, y0, z0) = (eye[0] as i32 - R, (eye[1] as i32 - 28).max(0), eye[2] as i32 - R);
    let (sx, sy, sz) = (2 * R, 76, 2 * R);
    let cells = w.grab(x0, y0, z0, sx, sy, sz);
    let reg = w.g.reg.clone();
    // Per block: 0 skipped by the eye (small plants), 1 drawn as a full cell, and its colours.
    let kind: Vec<(u8, [f32; 3], [f32; 3])> = reg.blocks.iter().map(|b| {
        let see = !matches!(b.shape, Shape::Cross | Shape::Tuft | Shape::Crop | Shape::Carpet | Shape::Mushroom | Shape::Torch);
        (see as u8, rgb(b.look.base), rgb(if b.look.top != 0 { b.look.top } else { b.look.base }))
    }).collect();
    let f = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
    let fl = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    let f = [f[0] / fl, f[1] / fl, f[2] / fl];
    let r = { let l = (f[0] * f[0] + f[2] * f[2]).sqrt().max(1e-4); [-f[2] / l, 0.0, f[0] / l] };
    let up = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    let tan = (72.0f32.to_radians() / 2.0).tan();
    let sky = [[168.0, 196.0, 214.0], [226.0, 226.0, 212.0]];
    let mut px = vec![0u8; pw * ph * 3];
    for py in 0..ph { for pxl in 0..pw {
        let (u, v) = ((pxl as f32 + 0.5) / pw as f32 * 2.0 - 1.0, 1.0 - (py as f32 + 0.5) / ph as f32 * 2.0);
        let d = [f[0] + r[0] * u * tan * pw as f32 / ph as f32 + up[0] * v * tan, f[1] + up[1] * v * tan, f[2] + r[2] * u * tan * pw as f32 / ph as f32 + up[2] * v * tan];
        let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let d = [d[0] / dl, d[1] / dl, d[2] / dl];
        let t_sky = (d[1] * 1.6 + 0.35).clamp(0.0, 1.0);
        let mut col = [sky[1][0] + (sky[0][0] - sky[1][0]) * t_sky, sky[1][1] + (sky[0][1] - sky[1][1]) * t_sky, sky[1][2] + (sky[0][2] - sky[1][2]) * t_sky];
        // Walk the grid.
        let mut p = [eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32];
        let step = [if d[0] > 0.0 { 1 } else { -1 }, if d[1] > 0.0 { 1 } else { -1 }, if d[2] > 0.0 { 1 } else { -1 }];
        let inv = [1.0 / d[0].abs().max(1e-6), 1.0 / d[1].abs().max(1e-6), 1.0 / d[2].abs().max(1e-6)];
        let mut tm = [0.0f32; 3];
        for a in 0..3 { let fr = eye[a] - eye[a].floor(); tm[a] = if d[a] > 0.0 { 1.0 - fr } else { fr } * inv[a]; }
        let mut t = 0.0f32;
        while t < 108.0 {
            let a = if tm[0] < tm[1] && tm[0] < tm[2] { 0 } else if tm[1] < tm[2] { 1 } else { 2 };
            t = tm[a]; tm[a] += inv[a]; p[a] += step[a]; let face = a;
            let (lx, ly, lz) = (p[0] - x0, p[1] - y0, p[2] - z0);
            if lx < 0 || ly < 0 || lz < 0 || lx >= sx || ly >= sy || lz >= sz { break; }
            let c = cells[(lx + lz * sx + ly * sx * sz) as usize];
            if c.is_air() { continue; }
            let k = &kind[c.block().0 as usize];
            if k.0 == 0 { continue; }
            let shade = match face { 1 => if step[1] < 0 { 1.0 } else { 0.55 }, 0 => 0.82, _ => 0.68 };
            let base = if face == 1 && step[1] < 0 { k.2 } else { k.1 };
            // A little grain so big flat walls read as blocks.
            let grain = 0.96 + ((p[0] * 7 + p[1] * 13 + p[2] * 5).rem_euclid(9)) as f32 * 0.01;
            let fog = (t / 108.0).powf(1.6);
            for q in 0..3 { col[q] = base[q] * shade * grain * (1.0 - fog) + col[q] * fog; }
            break;
        }
        let o = (py * pw + pxl) * 3;
        for q in 0..3 { px[o + q] = col[q].clamp(0.0, 255.0) as u8; }
    } }
    px
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or("."));
    std::fs::create_dir_all(out).unwrap();
    let (mut n, mut r) = (6usize, 4000); let mut settings = WorldSettings::default(); let mut want: Vec<&str> = Vec::new(); let mut story: Option<&str> = None; let mut valley = false;
    for a in args.iter().skip(1) { match a.split_once('=') { Some(("story", v)) => story = Some(v), Some(("valley", _)) => valley = true, Some(("n", v)) => n = v.parse().unwrap_or(6), Some(("r", v)) => r = v.parse().unwrap_or(4000), Some(("seed", v)) => settings.seed = v.parse().unwrap_or(settings.seed), _ => want.push(a) } }
    let reg = std::sync::Arc::new(ws_content::content().registry.clone());
    let g = Generator::new(&settings, reg.clone());
    let all = g.settlements_near(0, 0, r);
    let mut by: std::collections::BTreeMap<&str, (usize, usize, usize)> = Default::default();
    for s in &all { let e = by.entry(s.culture.as_str()).or_default(); e.0 += 1; e.1 += s.homes.len(); e.2 += s.works.len(); }
    println!("{} settlements within {r}: {:?}", all.len(), by);
    let mut w = World { g, cols: HashMap::new(), buf: ColumnBuf::new(ColumnPos::new(0, 0)) };
    let pick: Vec<&settlements::Settlement> = if want.is_empty() { all.iter().take(n).collect() } else { want.iter().filter_map(|c| all.iter().find(|s| s.culture.as_str() == *c || (*c == "abandoned" && s.abandoned))).collect() };
    for s in pick {
        w.cols.clear();
        let file = format!("{}_{}", s.culture, s.name.to_lowercase());
        let c = s.center;
        println!("{:<14} {:<11}{} at {:>6},{:>3},{:>6}  beds {:>2} jobs {:>2}  {}", s.name, s.culture.as_str(), if s.abandoned { " (abandoned)" } else { "" }, c.x, c.y, c.z, s.homes.len(), s.works.len(),
            s.works.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" "));
        let m = settlements::REACH - 8;
        let (pw, ph, px) = iso(&mut w, c.x - m, c.y - 6, c.z - m, 2 * m, 34, 2 * m, 3);
        save(&out.join(format!("{file}_top.png")), pw, ph, &px);
        // From a door, at eye height, looking at the square.
        let door = s.homes.first().map(|h| h.1).unwrap_or(BlockPos::new(c.x + 26, c.y, c.z + 22));
        // Step out of the doorway, a third of the way to the square, so the wall is not half the picture.
        let (ex, ez) = (door.x + (c.x - door.x) / 3, door.z + (c.z - door.z) / 3);
        let ey = w.g.ground_y(ex, ez);
        let eye = [ex as f32 + 0.5, ey as f32 + 2.62, ez as f32 + 0.5];
        save(&out.join(format!("{file}_street.png")), 640, 360, &view(&mut w, eye, [c.x as f32 + 0.5, c.y as f32 + 2.0, c.z as f32 + 0.5], 640, 360));
        let mut eye = [c.x as f32 - 17.0, c.y as f32 + 8.5, c.z as f32 + 19.0];
        while eye[1] < c.y as f32 + 40.0 && (0..3).any(|k| !w.cell(eye[0] as i32, eye[1] as i32 + k - 1, eye[2] as i32).is_air()) { eye[1] += 1.0; }
        save(&out.join(format!("{file}_roof.png")), 640, 360, &view(&mut w, eye, [c.x as f32 + 4.0, c.y as f32 + 1.0, c.z as f32 - 6.0], 640, 360));
    }
    // The one-of-a-kind places: story=all lists them, story=prefix (leaf_, clue_, arena_, or a key) draws them from above and from the ground.
    if let Some(sel) = story {
        let t = std::time::Instant::now();
        let places = w.g.story_places();
        println!("{} unique places (found in {:.0} ms)", places.len(), t.elapsed().as_secs_f64() * 1000.0);
        for (key, at) in &places {
            let d = ((at.x as f64).powi(2) + (at.z as f64).powi(2)).sqrt();
            let gr = w.g.ground(at.x, at.z);
            println!("  {:<24} {:>6},{:>3},{:>6}  {:>5.0} m  {}", key.as_str(), at.x, at.y, at.z, d, reg.biomes.get(gr.biome as usize).map_or("?", |b| b.key.as_str()));
            if sel == "all" || !key.as_str().starts_with(sel) { continue; }
            let def = reg.structure(*key).unwrap();
            let half = (def.size.0.max(def.size.2) as i32) / 2 + 8;
            w.cols.clear();
            let (pw, ph, px) = iso(&mut w, at.x - half, at.y - 4 - def.sink as i32, at.z - half, 2 * half, def.size.1 as i32 + 10, 2 * half, 4);
            save(&out.join(format!("{key}_top.png")), pw, ph, &px);
            // Walk up to it: from outside the footprint at eye height, and from the middle looking out.
            let (ex, ez) = (at.x + half - 2, at.z + half - 4);
            let under = at.y < w.g.ground_y(at.x, at.z) - 6;
            let eye = if under { [at.x as f32 + 3.5, at.y as f32 + 2.62, at.z as f32 + (def.size.2 as f32) * 0.3] } else { [ex as f32 + 0.5, w.g.ground_y(ex, ez).max(at.y) as f32 + 2.62, ez as f32 + 0.5] };
            save(&out.join(format!("{key}_walk.png")), 640, 360, &view(&mut w, eye, [at.x as f32 + 0.5, at.y as f32 + (def.size.1 as f32 - def.sink as f32) * 0.45, at.z as f32 + 0.5], 640, 360));
        }
    }
    if valley {
        w.cols.clear();
        let (pw, ph, px) = iso(&mut w, -50, 90, -420, 120, 60, 200, 3); save(&out.join("valley_gap_road.png"), pw, ph, &px);
        w.cols.clear();
        let (pw, ph, px) = iso(&mut w, 70, 86, -70, 360, 50, 150, 3); save(&out.join("valley_river_road.png"), pw, ph, &px);
        let eye = [10.5, w.g.ground_y(10, -236) as f32 + 2.62, -236.5];
        save(&out.join("valley_gap_walk.png"), 640, 360, &view(&mut w, eye, [11.0, eye[1] - 1.0, -300.0], 640, 360));
        for road in w.g.roads_near(0, 0, 450) { println!("valley road: {:?} ... {:?} ({} points)", road[0], road[road.len() - 1], road.len()); }
    }
    // A road where it crosses water, if any is near: the bridge and what stands beside it.
    let roads = w.g.roads_near(0, 0, r.min(3000));
    println!("{} roads with an end within {}", roads.len(), r.min(3000));
    'find: for road in &roads {
        for p in road.iter().skip(6).take(road.len().saturating_sub(12)) {
            let gr = w.g.ground(p.0, p.1);
            if gr.water > gr.y {
                w.cols.clear();
                let (pw, ph, px) = iso(&mut w, p.0 - 44, gr.water - 8, p.1 - 44, 88, 26, 88, 5);
                save(&out.join("road_bridge.png"), pw, ph, &px);
                println!("bridge at {},{}", p.0, p.1);
                break 'find;
            }
        }
    }
    if let Some(road) = roads.first() { let p = road[road.len() / 2]; let gy = w.g.ground_y(p.0, p.1); w.cols.clear(); let (pw, ph, px) = iso(&mut w, p.0 - 44, gy - 8, p.1 - 44, 88, 30, 88, 5); save(&out.join("road_mid.png"), pw, ph, &px); }
    // Cost: columns through the nearest settlement, and the usual wild patch.
    let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
    if let Some(s) = all.first() {
        let (cx, cz) = (s.center.x >> 5, s.center.z >> 5);
        let t = std::time::Instant::now();
        for z in -3..=3 { for x in -3..=3 { w.g.fill(ColumnPos::new(cx + x, cz + z), &mut buf); } }
        println!("columns in and round {}: {:.2} ms each", s.name, t.elapsed().as_secs_f64() * 1000.0 / 49.0);
    }
    let t = std::time::Instant::now();
    for cz in 20..28 { for cx in 20..28 { w.g.fill(ColumnPos::new(cx, cz), &mut buf); } }
    println!("wild columns: {:.2} ms each", t.elapsed().as_secs_f64() * 1000.0 / 64.0);
}
