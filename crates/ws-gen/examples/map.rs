//! Renders maps of generated terrain to PNG so the shape can be judged by eye.
//!   cargo run --release -p ws-gen --example map -- <out_dir> [key=value ...]
//! Keys: style (classic, rolling, jagged, flat, archipelago, floating, canyon, hollow), mix, size, seed, sea, x, z (centre),
//! scale (blocks per pixel of the top view), px (image size), fixture (1 = built-in test registry instead of shipped content), valley (1 = with the Classic valley), full (1 = all passes in sections).
//! Writes top.png (hill-shaded top view), climate.png (biomes), section.png (a west-east cut through the centre).
use std::{collections::HashMap, fs::File, io::BufWriter, path::Path};
use ws_gen::*;
use ws_types::*;

fn rgb(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn save(path: &Path, w: usize, h: usize, px: &[u8]) {
    let mut e = png::Encoder::new(BufWriter::new(File::create(path).expect("create png")), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().expect("png header").write_image_data(px).expect("png data");
}
fn pick<T: Copy + 'static>(all: &'static [T], label: impl Fn(T) -> String, want: &str) -> T {
    all.iter().copied().find(|v| label(*v).to_lowercase().starts_with(&want.to_lowercase())).unwrap_or(all[0])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or("."));
    let kv: HashMap<&str, &str> = args.iter().skip(1).filter_map(|a| a.split_once('=')).collect();
    let num = |k: &str, d: i64| kv.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(d);
    let mut st = WorldSettings { classic_valley: num("valley", 0) == 1, ..Default::default() };
    st.seed = num("seed", st.seed as i64) as u64;
    st.sea_level = num("sea", 96) as u8;
    if let Some(v) = kv.get("style") { st.terrain = pick(TerrainStyle::ALL, |s| format!("{s:?}"), v); }
    if let Some(v) = kv.get("mix") { st.biomes = pick(BiomeMix::ALL, |s| format!("{s:?}"), v); }
    if let Some(v) = kv.get("size") { st.size = pick(WorldSize::ALL, |s| format!("{s:?}"), v); }
    let reg = if num("fixture", 0) == 1 { std::sync::Arc::new(fixture::registry()) } else { fixture::best_registry() };
    let g = Generator::new(&st, reg.clone());
    let (cx, cz, scale, px) = (num("x", 0) as i32, num("z", 0) as i32, num("scale", 2) as i32, num("px", 768) as usize);
    let color = |b: BlockId| rgb(reg.block(b).look.base);

    // Top view.
    let t0 = std::time::Instant::now();
    let at = |i: usize| cx + (i as i32 - px as i32 / 2) * scale;
    let atz = |j: usize| cz + (j as i32 - px as i32 / 2) * scale;
    let mut grounds = Vec::with_capacity(px * px);
    for j in 0..px { for i in 0..px { grounds.push(g.surface(at(i), atz(j))); } }
    let per = t0.elapsed().as_secs_f64() * 1e6 / (px * px) as f64;
    let sea = g.sea_y();
    let mut top = vec![0u8; px * px * 3]; let mut clim = vec![0u8; px * px * 3];
    let mut counts = vec![0usize; reg.biomes.len().max(1)];
    let (mut lo, mut hi, mut wet) = (255, 0, 0usize);
    for j in 0..px { for i in 0..px {
        let s = grounds[j * px + i];
        let gr = g.ground(at(i), atz(j));
        counts[s.biome as usize] += 1; lo = lo.min(s.y); hi = hi.max(s.y); wet += s.water as usize;
        let hgt = |k: usize| { let q = grounds[k]; if q.water { g.ground(at(k % px), atz(k / px)).water } else { q.y + q.canopy as i32 / 2 } } as f32;
        let (l, r, u, d) = (hgt(j * px + i.saturating_sub(1)), hgt(j * px + (i + 1).min(px - 1)), hgt(j.saturating_sub(1) * px + i), hgt((j + 1).min(px - 1) * px + i));
        // Light from the north-west.
        let shade = (1.0 + ((l - r) + (u - d)) * 0.22 / scale as f32).clamp(0.45, 1.5);
        let tint = reg.biomes.get(s.biome as usize).map(|b| b.grass_tint).unwrap_or(0);
        let mut c = color(s.top);
        if tint != 0 && reg.block(s.top).tags.iter().any(|t| t.as_str() == "soil" || t.as_str() == "grass") && s.top != g.ids.mud && s.top != g.ids.snow { c = mix(c, rgb(tint), 0.45); }
        if s.canopy > 0 { c = mix(c, [52.0, 84.0, 50.0], 0.75); }
        let mut c = [c[0] * shade, c[1] * shade, c[2] * shade];
        if s.water { let depth = (gr.water - s.y) as f32; c = mix(mix(color(s.top), [78.0, 134.0, 168.0], 0.55), [24.0, 52.0, 96.0], (depth / 26.0).min(1.0)); if gr.water > sea { c = mix(c, [120.0, 190.0, 200.0], 0.35); } }
        else { let alt = ((s.y - sea) as f32 / 110.0).clamp(0.0, 1.0); c = mix(c, [c[0] * 1.12, c[1] * 1.1, c[2] * 1.1], alt); }
        for k in 0..3 { top[(j * px + i) * 3 + k] = c[k].clamp(0.0, 255.0) as u8; }
        let bc = rgb(if tint != 0 { tint } else { 0x808080 });
        let bc = if s.water { mix(bc, [40.0, 70.0, 120.0], 0.6) } else { bc };
        for k in 0..3 { clim[(j * px + i) * 3 + k] = bc[k] as u8; }
    } }
    save(&out.join("top.png"), px, px, &top);
    save(&out.join("climate.png"), px, px, &clim);

    // West-east section through the centre: 1 block = 2 pixels.
    let cols = (px / 64).max(4) as i32;
    let (w, hpx) = (cols as usize * 64, 512usize);
    let mut sec = vec![0u8; w * hpx * 3];
    let full = num("full", 1) == 1;
    let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
    let t1 = std::time::Instant::now();
    for c in 0..cols {
        let pos = ColumnPos::new((cx >> 5) - cols / 2 + c, cz >> 5);
        if full { g.fill(pos, &mut buf); } else { buf.reset(pos); terrain::fill(&g, &mut buf); }
        let lz = (cz & 31) as usize;
        for lx in 0..32usize { for y in 0..256usize {
            let cell = buf.local(lx, y, lz);
            let sky = mix([196.0, 214.0, 226.0], [150.0, 180.0, 214.0], y as f32 / 255.0);
            let mut col = if cell.is_air() { sky } else { color(cell.block()) };
            if cell.block() == g.ids.water { col = [70.0, 120.0, 165.0]; }
            if !cell.is_air() && cell.block() != g.ids.water { let dark = 0.72 + 0.28 * (y as f32 / 200.0).min(1.0); col = [col[0] * dark, col[1] * dark, col[2] * dark]; }
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let o = ((hpx - 1 - (y * 2 + dy)) * w + (c as usize * 32 + lx) * 2 + dx) * 3;
                for k in 0..3 { sec[o + k] = col[k] as u8; }
            }
        } }
    }
    let col_ms = t1.elapsed().as_secs_f64() * 1000.0 / cols as f64;
    save(&out.join("section.png"), w, hpx, &sec);

    println!("{:?} {:?} {:?} seed {} | y {}..{} | water {:.0}% | surface() {:.2} us | column {:.2} ms", st.terrain, st.biomes, st.size, st.seed, lo, hi, wet as f64 * 100.0 / (px * px) as f64, per, col_ms);
    let total = (px * px) as f64;
    let mut list: Vec<(usize, usize)> = counts.iter().copied().enumerate().filter(|c| c.1 > 0).collect();
    list.sort_by_key(|c| std::cmp::Reverse(c.1));
    for (i, n) in list { println!("  {:>5.1}%  {}", n as f64 * 100.0 / total, reg.biomes.get(i).map(|b| b.key.as_str()).unwrap_or("-")); }
    println!("spawn {:?}", g.spawn());
}
