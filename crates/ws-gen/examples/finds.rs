//! Pictures of generated structures where the world really puts them, to judge by eye whether one floats, sinks or looks wrong.
//!   cargo run --release -p ws-gen --example finds -- <out_dir> [px=5] [seed=N] [key ...]
//! For every key (default: every spawn rule) the site nearest the origin is generated with the ground around it and drawn twice:
//! whole, and with the south half cut away. Writes <key>.png and prints where each site is and what its crates hold.
use std::{collections::HashMap, path::Path};
use ws_gen::{structures, ColumnBuf, Generator};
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
}
/// Isometric picture of a box of the world, looking north-west. `cut`: leave out everything south of that z.
#[allow(clippy::too_many_arguments)]
fn iso(w: &mut World, x0: i32, y0: i32, z0: i32, sx: i32, sy: i32, sz: i32, u: i32, cut: Option<i32>) -> (usize, usize, Vec<u8>) {
    let (pw, ph) = (((sx + sz) * u + 4) as usize, ((sx + sz) * u / 2 + sy * u + 6) as usize);
    let mut px = vec![236u8; pw * ph * 3];
    let n = (sx * sy * sz) as usize;
    let mut cells = vec![Cell::AIR; n];
    let ix = |x: i32, y: i32, z: i32| (x + z * sx + y * sx * sz) as usize;
    for y in 0..sy { for z in 0..sz { for x in 0..sx { cells[ix(x, y, z)] = w.cell(x0 + x, y0 + y, z0 + z); } } }
    let reg = w.g.reg.clone();
    let zmax = cut.map_or(sz, |c| (c - z0 + 1).clamp(0, sz));
    let open = |x: i32, y: i32, z: i32| -> bool {
        if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= zmax { return true; }
        let c = cells[ix(x, y, z)];
        c.is_air() || !matches!(reg.block(c.block()).shape, Shape::Cube) || reg.bprops(c.block()).get(Prop::Opaque) < 50
    };
    let mut put = |x: i32, y: i32, c: [f32; 3], f: f32| { if x >= 0 && y >= 0 && (x as usize) < pw && (y as usize) < ph { let o = (y as usize * pw + x as usize) * 3; for q in 0..3 { px[o + q] = (c[q] * f).min(255.0) as u8; } } };
    for d in 0..sx + zmax - 1 { for x in (d - zmax + 1).max(0)..sx.min(d + 1) {
        let z = d - x;
        for y in 0..sy {
            let c = cells[ix(x, y, z)];
            if c.is_air() { continue; }
            let def = reg.block(c.block());
            let rgb = |v: u32| [(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32];
            let (side, top) = (rgb(def.look.base), rgb(if def.look.top != 0 { def.look.top } else { def.look.base }));
            let glow = if reg.bprops(c.block()).get(Prop::Glow) > 0 { 1.25 } else { 1.0 };
            let (ox, oy) = ((x - z + sz) * u, (x + z) * u / 2 + (sy - y) * u);
            match def.shape {
                Shape::Cube | Shape::Liquid | Shape::Slab | Shape::Stairs | Shape::Door | Shape::Pane | Shape::Fence | Shape::Post | Shape::Hanging | Shape::Ladder | Shape::Lump | Shape::Crystal => {
                    let thin = matches!(def.shape, Shape::Fence | Shape::Post | Shape::Ladder | Shape::Hanging | Shape::Lump | Shape::Crystal);
                    let hh = if matches!(def.shape, Shape::Slab | Shape::Liquid | Shape::Lump) { u / 2 } else { u };
                    let (t, so, ea) = (open(x, y + 1, z), open(x, y, z + 1), open(x + 1, y, z));
                    if !(t || so || ea) { continue; }
                    for i in 0..u {
                        if thin && !(u / 3 <= i && i < u - u / 3 + 1) { continue; }
                        for j in 0..hh {
                            if so { put(ox - u + i, oy - hh + j + i / 2 + u / 2, side, 0.72 * glow); }
                            if ea { put(ox + i, oy - hh + j + (u - 1 - i) / 2 + u / 2, side, 0.86 * glow); }
                        }
                    }
                    if t { for i in -u..u {
                        let k = ((u as f32 - (i as f32 + 0.5).abs()) / 2.0) as i32;
                        for j in -k..=k { if thin && (i.abs() > u / 3 || j.abs() > u / 4) { continue; } put(ox + i, oy - hh + u / 2 + j, top, 1.04 * glow); }
                    } }
                }
                _ => { for j in 0..=u / 2 { put(ox, oy - j + u / 2, side, 1.0 * glow); put(ox - 1, oy - j + u / 2, side, 0.85 * glow); } }
            }
        }
    } }
    (pw, ph, px)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or("."));
    std::fs::create_dir_all(out).unwrap();
    let mut u = 5; let mut settings = WorldSettings::default(); let mut keys: Vec<&str> = Vec::new();
    for a in args.iter().skip(1) { match a.split_once('=') { Some(("px", v)) => u = v.parse().unwrap_or(5), Some(("seed", v)) => settings.seed = v.parse().unwrap_or(settings.seed), _ => keys.push(a) } }
    let content = ws_content::content();
    for e in &content.errors { println!("content error: {e}"); }
    let reg = std::sync::Arc::new(content.registry.clone());
    let g = Generator::new(&settings, reg.clone());
    let mut w = World { g, cols: HashMap::new(), buf: ColumnBuf::new(ColumnPos::new(0, 0)) };
    let (mut found, mut missing) = (0, Vec::new());
    for (si, sp) in reg.structure_spawns.iter().enumerate() {
        if !keys.is_empty() && !keys.contains(&sp.structure.as_str()) { continue; }
        // Nearest site: grid cells in growing rings round the origin, out to about 12 km.
        let spacing = (sp.spacing as i32).max(48);
        let reach = (12_000 / spacing).max(6);
        let mut best: Option<(i64, structures::Site)> = None;
        for gz in -reach..reach { for gx in -reach..reach {
            if let Some(s) = structures::site(&w.g, si, gx, gz) { let d = s.anchor.x as i64 * s.anchor.x as i64 + s.anchor.z as i64 * s.anchor.z as i64; if best.is_none_or(|b| d < b.0) { best = Some((d, s)); } }
        } }
        let Some((_, s)) = best else { missing.push(sp.structure.as_str()); continue };
        found += 1;
        let def = &reg.structures[s.def as usize];
        let (fx, fz) = structures::rot_size(def, s.rot);
        let m = 6;
        let (x0, z0, sx, sz) = (s.origin.x - m, s.origin.z - m, fx + 2 * m, fz + 2 * m);
        let (y0, sy) = (s.origin.y - 2, def.size.1 as i32 + 6);
        w.cols.clear();
        let a = iso(&mut w, x0, y0, z0, sx, sy, sz, u, None);
        let b = iso(&mut w, x0, y0, z0, sx, sy, sz, u, Some(s.origin.z + fz / 2));
        let (pw, ph) = (a.0 + b.0 + 8, a.1.max(b.1));
        let mut px = vec![236u8; pw * ph * 3];
        for (off, p) in [(0usize, &a), (a.0 + 8, &b)] { for y in 0..p.1 { px[(y * pw + off) * 3..(y * pw + off + p.0) * 3].copy_from_slice(&p.2[y * p.0 * 3..(y + 1) * p.0 * 3]); } }
        save(&out.join(format!("{}.png", def.key)), pw, ph, &px);
        // Crates: where, and what the first opening gives.
        let mut crates = Vec::new();
        for ly in 0..def.size.1 as i32 { for lz in 0..def.size.2 as i32 { for lx in 0..def.size.0 as i32 {
            let (rx, rz) = structures::rot_point(def, s.rot, lx, lz);
            let p = BlockPos::new(s.origin.x + rx, s.origin.y + ly, s.origin.z + rz);
            let c = w.cell(p.x, p.y, p.z);
            if !c.is_air() && reg.block(c.block()).role == BlockRole::Crate && w.g.structure_at(p) == Some(def.key) { crates.push(p); }
        } } }
        let ground = w.g.ground(s.anchor.x, s.anchor.z);
        let biome = reg.biomes.get(ground.biome as usize).map_or("?", |b| b.key.as_str());
        println!("{:<26} at {:>6},{:>3},{:>6} rot {} ground {} {} crates {}", def.key, s.anchor.x, s.anchor.y, s.anchor.z, s.rot, ground.y, biome, crates.len());
        for p in crates.iter().take(3) {
            let l = w.g.crate_loot(*p);
            println!("      {}", l.iter().map(|s| format!("{} x{}", s.thing.key, s.count)).collect::<Vec<_>>().join(", "));
        }
    }
    println!("{found} drawn; no site within reach: {missing:?}");
}
