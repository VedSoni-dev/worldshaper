//! Raises 30 described buildings on real valley ground, draws each one whole and cut open, and walks in from outside.
//!   scripts/cargo-lock.sh run --release -p ws-create --example raise -- <out_dir> [px=4] [seed=N] [words ...]
//! Each building is stamped the way the game does it (corner on the ground the player points at, layers sunk by
//! `sink`), then checked: can someone on foot get under its roof, does any of it float, is the door buried.
//! Writes sheet_<n>.png (five buildings a sheet) and prints one line per building.
use std::{collections::{HashMap, VecDeque}, path::Path, sync::Arc};
use ws_gen::{ColumnBuf, Generator};
use ws_types::*;

const PROMPTS: [&str; 30] = [
    "a small stone house with a red roof and a chimney", "a tiny wooden hut", "a big barn", "a tall tower made of glass", "a lighthouse",
    "a windmill", "a huge castle with a moat and flags", "a temple", "a pyramid of sand", "an igloo",
    "a tent", "a tomb", "a hedge maze", "a small garden with a fence", "a bridge of ice",
    "a stone wall with turrets", "a well", "a fountain", "a statue of a wolf made of gold", "a stone circle",
    "a brick house with a garden and a fence", "a wizard tower with a pointed roof and a bell", "a wide wooden house without windows", "a snow castle", "a tall lighthouse made of brick",
    "an arch", "a grand staircase", "a ship", "a pillar", "a cottage made of mossy stone with a bed and a hearth",
];

struct Land { g: Generator, cols: HashMap<(i32, i32), Vec<Cell>>, buf: ColumnBuf }
impl Land {
    fn cell(&mut self, x: i32, y: i32, z: i32) -> Cell {
        if !(0..WORLD_HEIGHT).contains(&y) { return Cell::AIR; }
        let k = (x >> 5, z >> 5);
        if !self.cols.contains_key(&k) { self.g.fill(ColumnPos::new(k.0, k.1), &mut self.buf); self.cols.insert(k, self.buf.cells.clone()); }
        self.cols[&k][(x & 31) as usize | ((z & 31) as usize) << 5 | (y as usize) << 10]
    }
}
/// A box of the world with a building stamped into it.
struct Plot { sx: i32, sy: i32, sz: i32, cells: Vec<Cell>, /** cells the stamp wrote */ built: Vec<bool> }
impl Plot {
    fn ix(&self, x: i32, y: i32, z: i32) -> Option<usize> { if x >= 0 && y >= 0 && z >= 0 && x < self.sx && y < self.sy && z < self.sz { Some((x + z * self.sx + y * self.sx * self.sz) as usize) } else { None } }
    fn get(&self, x: i32, y: i32, z: i32) -> Cell { self.ix(x, y, z).map_or(Cell::AIR, |i| self.cells[i]) }
}
fn solid(reg: &Registry, c: Cell) -> bool { !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) >= 50 && !matches!(reg.block(c.block()).shape, Shape::Door | Shape::Ladder) && reg.block(c.block()).role != BlockRole::Door }

fn iso(p: &Plot, reg: &Registry, u: i32, cut: Option<i32>) -> (usize, usize, Vec<u8>) {
    let (sx, sy, sz) = (p.sx, p.sy, p.sz);
    let (pw, ph) = (((sx + sz) * u + 4) as usize, ((sx + sz) * u / 2 + sy * u + 6) as usize);
    let mut px = vec![236u8; pw * ph * 3];
    let zmax = cut.map_or(sz, |c| c.clamp(0, sz));
    let open = |x: i32, y: i32, z: i32| -> bool { if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= zmax { return true; } let c = p.get(x, y, z); c.is_air() || !matches!(reg.block(c.block()).shape, Shape::Cube) || reg.bprops(c.block()).get(Prop::Opaque) < 50 };
    let mut put = |x: i32, y: i32, c: [f32; 3], f: f32| { if x >= 0 && y >= 0 && (x as usize) < pw && (y as usize) < ph { let o = (y as usize * pw + x as usize) * 3; for q in 0..3 { px[o + q] = (c[q] * f).min(255.0) as u8; } } };
    for d in 0..sx + zmax - 1 { for x in (d - zmax + 1).max(0)..sx.min(d + 1) {
        let z = d - x;
        for y in 0..sy {
            let c = p.get(x, y, z); if c.is_air() { continue; }
            let def = reg.block(c.block());
            let rgb = |v: u32| [(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32];
            let (side, top) = (rgb(def.look.base), rgb(if def.look.top != 0 { def.look.top } else { def.look.base }));
            let glow = if reg.bprops(c.block()).get(Prop::Glow) > 0 { 1.25 } else { 1.0 };
            let (ox, oy) = ((x - z + sz) * u, (x + z) * u / 2 + (sy - y) * u);
            let thin = !matches!(def.shape, Shape::Cube | Shape::Liquid | Shape::Slab | Shape::Stairs | Shape::Door | Shape::Pane);
            let hh = if matches!(def.shape, Shape::Slab | Shape::Liquid | Shape::Lump | Shape::Carpet) { u / 2 } else { u };
            let (t, so, ea) = (open(x, y + 1, z), open(x, y, z + 1), open(x + 1, y, z));
            if !(t || so || ea) { continue; }
            for i in 0..u { if thin && !(u / 3 <= i && i < u - u / 3 + 1) { continue; } for j in 0..hh { if so { put(ox - u + i, oy - hh + j + i / 2 + u / 2, side, 0.72 * glow); }
                if ea { put(ox + i, oy - hh + j + (u - 1 - i) / 2 + u / 2, side, 0.86 * glow); } } }
            if t { for i in -u..u { let k = ((u as f32 - (i as f32 + 0.5).abs()) / 2.0) as i32; for j in -k..=k { if thin && (i.abs() > u / 3 || j.abs() > u / 4) { continue; } put(ox + i, oy - hh + u / 2 + j, top, 1.04 * glow); } } }
        }
    } }
    (pw, ph, px)
}

/// Cells under a roof of the building that someone walking in from the edge of the plot can stand in.
fn walk_in(p: &Plot, reg: &Registry, lo: (i32, i32, i32), hi: (i32, i32, i32)) -> (u32, u32) {
    let free = |x: i32, y: i32, z: i32| !solid(reg, p.get(x, y, z));
    let ladder = |x: i32, y: i32, z: i32| { let c = p.get(x, y, z); !c.is_air() && reg.block(c.block()).shape == Shape::Ladder };
    let stand = |x: i32, y: i32, z: i32| p.ix(x, y, z).is_some() && y >= 1 && free(x, y, z) && free(x, y + 1, z) && (solid(reg, p.get(x, y - 1, z)) || ladder(x, y, z) || ladder(x, y - 1, z));
    let roofed = |x: i32, y: i32, z: i32| x > lo.0 && x < hi.0 && z > lo.2 && z < hi.2 && (y + 2..=hi.1 + 1).any(|yy| p.ix(x, yy, z).is_some_and(|i| p.built[i] && solid(reg, p.cells[i])));
    let mut seen = vec![false; p.cells.len()]; let mut q = VecDeque::new();
    for z in 0..p.sz { for x in 0..p.sx { if x == 0 || z == 0 || x == p.sx - 1 || z == p.sz - 1 { for y in 1..p.sy - 2 { if stand(x, y, z) && !roofed(x, y, z) { let i = p.ix(x, y, z).unwrap(); if !seen[i] { seen[i] = true; q.push_back((x, y, z)); } } } } } }
    let (mut inside, mut total) = (0u32, 0u32);
    for z in lo.2 + 1..hi.2 { for x in lo.0 + 1..hi.0 { for y in lo.1..=hi.1 { if stand(x, y, z) && roofed(x, y, z) { total += 1; } } } }
    while let Some((x, y, z)) = q.pop_front() {
        if roofed(x, y, z) { inside += 1; }
        let mut go = |nx: i32, ny: i32, nz: i32, q: &mut VecDeque<(i32, i32, i32)>| { if stand(nx, ny, nz) { let i = p.ix(nx, ny, nz).unwrap(); if !seen[i] { seen[i] = true; q.push_back((nx, ny, nz)); } } };
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { for dy in [0, 1, -1, -2, -3] { if dy == 1 && !free(x, y + 2, z) { continue; }
            if dy < 0 && !(free(x + dx, y, z + dz) && free(x + dx, y + 1, z + dz)) { continue; } go(x + dx, y + dy, z + dz, &mut q); } }
        if ladder(x, y, z) || ladder(x, y + 1, z) { go(x, y + 1, z, &mut q); }
            if ladder(x, y - 1, z) { go(x, y - 1, z, &mut q); }
    }
    (inside, total)
}

fn save(path: &Path, w: usize, h: usize, px: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or(".")); std::fs::create_dir_all(out).unwrap();
    let mut u = 4; let mut settings = WorldSettings::default(); let mut words: Vec<String> = Vec::new(); let mut plans: Vec<(String, StructureDef)> = Vec::new();
    for a in args.iter().skip(1) { match a.split_once('=') { Some(("px", v)) => u = v.parse().unwrap_or(4), Some(("seed", v)) => settings.seed = v.parse().unwrap_or(settings.seed), Some(("plans", v)) => plans = postcard::from_bytes(&std::fs::read(v).unwrap()).unwrap(), _ => words.push(a.clone()) } }
    if !plans.is_empty() { words = plans.iter().map(|p| p.0.clone()).collect(); }
    let prompts: Vec<String> = if words.is_empty() { PROMPTS.iter().map(|s| s.to_string()).collect() } else { words };
    let reg = Arc::new(ws_content::content().registry.clone());
    let mut land = Land { g: Generator::new(&settings, reg.clone()), cols: HashMap::new(), buf: ColumnBuf::new(ColumnPos::new(0, 0)) };
    // Building sites: dry ground on a widening ring round the origin, gentle and steep alike.
    let mut sites: Vec<(i32, i32)> = Vec::new(); let mut r = 40;
    while sites.len() < prompts.len() && r < 4000 { for k in 0..12 { let a = k as f32 / 12.0 * std::f32::consts::TAU + r as f32 * 0.37; let (x, z) = ((a.cos() * r as f32) as i32, (a.sin() * r as f32) as i32); let g = land.g.ground(x, z); if g.water < 0 && sites.len() < prompts.len() && !sites.iter().any(|s| (s.0 - x).abs() < 60 && (s.1 - z).abs() < 60) { sites.push((x, z)); } } r += 45; }
    let mut pics: Vec<(usize, usize, Vec<u8>)> = Vec::new(); let (mut entered, mut interiors, mut floaters) = (0, 0, 0);
    for (n, (words, (ax, az))) in prompts.iter().zip(sites).enumerate() {
        let made = if let Some(p) = plans.iter().find(|p| p.0 == *words) { Ok(ws_create::Made { creation: Creation::Building(p.1.clone()), instability: 0, color: 0, notes: vec![], words: vec![], found: vec![] }) } else { ws_create::describe(words, &reg) };
        let made = match made { Ok(m) => m, Err(e) => { println!("{:2}. \"{words}\" !! {e}", n + 1); continue } };
        let Creation::Building(def) = &made.creation else { println!("{:2}. \"{words}\" !! not a building: {}", n + 1, made.creation.name()); continue };
        let (bx, by, bz) = (def.size.0 as i32, def.size.1 as i32, def.size.2 as i32);
        let ay = land.g.ground_y(ax, az) + 1;
        let m = 6; let (x0, y0, z0) = (ax - m, ay - def.sink as i32 - 5, az - m);
        let mut p = Plot { sx: bx + 2 * m, sy: by + 9, sz: bz + 2 * m, cells: vec![], built: vec![] };
        p.cells = vec![Cell::AIR; (p.sx * p.sy * p.sz) as usize]; p.built = vec![false; p.cells.len()];
        land.cols.clear();
        for y in 0..p.sy { for z in 0..p.sz { for x in 0..p.sx { let i = p.ix(x, y, z).unwrap(); p.cells[i] = land.cell(x0 + x, y0 + y, z0 + z); } } }
        // Slope under the footprint, before anything is built.
        let hs: Vec<i32> = (0..bz).flat_map(|z| (0..bx).map(move |x| (x, z))).map(|(x, z)| land.g.ground_y(ax + x, az + z)).collect();
        let slope = hs.iter().max().unwrap() - hs.iter().min().unwrap();
        // Stamp as the game does: layers bottom up, '.' leaves, "air" clears, unknown keys are skipped.
        let mut missing = 0;
        for (ly, layer) in def.layers.iter().enumerate() { for (lz, row) in layer.iter().enumerate() { for (lx, ch) in row.bytes().enumerate() {
            let slot = match ch { b'a'..=b'z' => (ch - b'a') as usize + 1, b'A'..=b'Z' => (ch - b'A') as usize + 27, _ => continue };
            let Some(key) = def.palette.get(slot) else { continue };
            let cell = if key.as_str() == "air" { Cell::AIR } else if let Some(id) = reg.block_ix.get(key) { Cell::new(*id) } else { missing += 1; continue };
            if let Some(i) = p.ix(m + lx as i32, 5 + ly as i32, m + lz as i32) { p.cells[i] = cell; p.built[i] = true; }
        } } }
        let (lo, hi) = ((m - 1, 5, m - 1), (m + bx, 5 + by - 1, m + bz));
        let (inside, total) = walk_in(&p, &reg, lo, hi);
        // Built blocks hanging over nothing at the bottom of the building.
        let mut floating = 0; for z in 0..bz { for x in 0..bx { if let Some(y) = (0..by).find(|y| p.ix(m + x, 5 + y, m + z).is_some_and(|i| p.built[i] && solid(&reg, p.cells[i]))) && y <= def.sink as i32 + 1 && p.get(m + x, 5 + y - 1, m + z).is_air() { floating += 1; } } }
        let verdict = if total == 0 { "open to the sky".to_string() } else if inside > 0 { entered += 1; interiors += 1; format!("walk in: yes ({inside} of {total} roofed cells)") } else { interiors += 1; format!("walk in: NO (0 of {total})") };
        if floating > 0 { floaters += 1; }
        println!("{:2}. \"{words}\"\n    {} {}x{}x{} sink {} at {ax},{ay},{az} slope {slope}: {verdict}; floating {floating}{}", n + 1, def.name, bx, by, bz, def.sink, if missing > 0 { format!("; {missing} cells of unknown blocks") } else { String::new() });
        // Doors face north, the camera looks from the south: turn the plot round so the way in shows.
        let mut v = Plot { sx: p.sx, sy: p.sy, sz: p.sz, cells: p.cells.clone(), built: vec![] };
        for y in 0..p.sy { for z in 0..p.sz { for x in 0..p.sx { let i = v.ix(x, y, z).unwrap(); v.cells[i] = p.get(p.sx - 1 - x, y, p.sz - 1 - z); } } }
        let a = iso(&v, &reg, u, None); let b = iso(&v, &reg, u, Some(m + bz / 2 + 1));
        let (pw, ph) = (a.0 + b.0 + 8, a.1.max(b.1)); let mut px = vec![236u8; pw * ph * 3];
        for (off, q) in [(0usize, &a), (a.0 + 8, &b)] { for y in 0..q.1 { px[(y * pw + off) * 3..(y * pw + off + q.0) * 3].copy_from_slice(&q.2[y * q.0 * 3..(y + 1) * q.0 * 3]); } }
        pics.push((pw, ph, px));
    }
    for (s, group) in pics.chunks(5).enumerate() {
        let pw = group.iter().map(|g| g.0).max().unwrap_or(1); let ph: usize = group.iter().map(|g| g.1 + 6).sum();
        let mut px = vec![255u8; pw * ph * 3]; let mut y0 = 0;
        for g in group { for y in 0..g.1 { px[((y0 + y) * pw) * 3..((y0 + y) * pw + g.0) * 3].copy_from_slice(&g.2[y * g.0 * 3..(y + 1) * g.0 * 3]); } y0 += g.1 + 6; }
        save(&out.join(format!("sheet_{}.png", s + 1)), pw, ph, &px);
    }
    println!("\n{} buildings; {entered} of {interiors} with a roof can be walked into; {floaters} have something floating", pics.len());
}
