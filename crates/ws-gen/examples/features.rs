//! Check images for the feature passes (valley, caves, ores, trees, structures).
//!   scripts/cargo-lock.sh run --release -p ws-gen --example features -- <out_dir> [what ...]
//! what = valley village sections caves trees wild (default: all). Uses shipped content.
use std::{collections::HashMap, path::Path, sync::Arc};
use ws_gen::{trees, ColumnBuf, Generator};
use ws_types::*;

fn save(path: &Path, w: usize, h: usize, px: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
    println!("wrote {}", path.display());
}
struct World { g: Generator, cols: HashMap<(i32, i32), Vec<Cell>>, buf: ColumnBuf }
impl World {
    fn col(&mut self, cx: i32, cz: i32) -> &Vec<Cell> {
        if !self.cols.contains_key(&(cx, cz)) { self.g.fill(ColumnPos::new(cx, cz), &mut self.buf); self.cols.insert((cx, cz), self.buf.cells.clone()); }
        &self.cols[&(cx, cz)]
    }
    fn get(&mut self, x: i32, y: i32, z: i32) -> BlockId {
        if !(0..256).contains(&y) { return BlockId::AIR; }
        self.col(x >> 5, z >> 5)[(x & 31) as usize | ((z & 31) as usize) << 5 | (y as usize) << 10].block()
    }
    fn top(&mut self, x: i32, z: i32) -> (i32, BlockId) { let mut y = 255; loop { let b = self.get(x, y, z); if !b.is_air() || y == 0 { return (y, b); } y -= 1; } }
    fn color(&self, b: BlockId) -> [f32; 3] { let l = self.g.reg.block(b).look; let c = if l.top != 0 { l.top } else { l.base }; [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
    /// Top view: x0..x0+w, z0..z0+h blocks at `s` pixels per block, hill-shaded; water shows the bed darkened.
    fn top_view(&mut self, path: &Path, x0: i32, z0: i32, w: i32, h: i32, s: usize) {
        let water = self.g.ids.water;
        let mut px = vec![0u8; (w * h) as usize * s * s * 3];
        for z in 0..h { for x in 0..w {
            let (y, b) = self.top(x0 + x, z0 + z);
            let mut c = self.color(b);
            let (yw, _) = self.top(x0 + x - 1, z0 + z - 1);
            let shade = (1.0 + (y - yw) as f32 * 0.09).clamp(0.6, 1.35) * (0.8 + (y as f32 - 96.0) / 400.0);
            if b == water { c = [70.0, 120.0, 150.0]; } else { for v in &mut c { *v *= shade; } }
            for j in 0..s { for i in 0..s { let o = ((z as usize * s + j) * w as usize * s + x as usize * s + i) * 3; for k in 0..3 { px[o + k] = c[k].clamp(0.0, 255.0) as u8; } } }
        } }
        save(path, w as usize * s, h as usize * s, &px);
    }
    /// Vertical cut. `along_x`: x runs across the image at fixed z = `at`; otherwise z runs at fixed x = `at`.
    #[allow(clippy::too_many_arguments)]
    fn section(&mut self, path: &Path, along_x: bool, at: i32, a0: i32, len: i32, y0: i32, y1: i32, s: usize) {
        let hgt = y1 - y0;
        let mut px = vec![0u8; (len * hgt) as usize * s * s * 3];
        for a in 0..len { for y in y0..y1 {
            let b = if along_x { self.get(a0 + a, y, at) } else { self.get(at, y, a0 + a) };
            let c = if b.is_air() { if y > 100 { [205.0, 220.0, 230.0] } else { [24.0, 22.0, 30.0] } } else { self.color(b) };
            let row = (y1 - 1 - y) as usize;
            for j in 0..s { for i in 0..s { let o = ((row * s + j) * len as usize * s + a as usize * s + i) * 3; for k in 0..3 { px[o + k] = c[k] as u8; } } }
        } }
        save(path, len as usize * s, hgt as usize * s, &px);
    }
    /// Elevation: what you see standing south of the box and looking north (`from_south`) or standing east and looking west. Far things fade.
    #[allow(clippy::too_many_arguments)]
    fn elevation(&mut self, path: &Path, from_south: bool, a0: i32, len: i32, near: i32, depth: i32, y0: i32, y1: i32, s: usize) {
        let hgt = y1 - y0;
        let mut px = vec![0u8; (len * hgt) as usize * s * s * 3];
        for a in 0..len { for y in y0..y1 {
            let mut c = [205.0, 220.0, 230.0];
            for d in 0..depth {
                let b = if from_south { self.get(a0 + a, y, near - d) } else { self.get(near - d, y, a0 + len - 1 - a) };
                if !b.is_air() { let f = 1.0 - 0.55 * d as f32 / depth as f32; let k = self.color(b); c = [205.0 + (k[0] - 205.0) * f, 220.0 + (k[1] - 220.0) * f, 230.0 + (k[2] - 230.0) * f]; break; }
            }
            let row = (y1 - 1 - y) as usize;
            for j in 0..s { for i in 0..s { let o = ((row * s + j) * len as usize * s + a as usize * s + i) * 3; for k in 0..3 { px[o + k] = c[k] as u8; } } }
        } }
        save(path, len as usize * s, hgt as usize * s, &px);
    }
    /// Horizontal slice at one height.
    fn slice(&mut self, path: &Path, x0: i32, z0: i32, w: i32, h: i32, y: i32, s: usize) {
        let mut px = vec![0u8; (w * h) as usize * s * s * 3];
        for z in 0..h { for x in 0..w {
            let b = self.get(x0 + x, y, z0 + z);
            let c = if b.is_air() { [24.0, 22.0, 30.0] } else { self.color(b) };
            for j in 0..s { for i in 0..s { let o = ((z as usize * s + j) * w as usize * s + x as usize * s + i) * 3; for k in 0..3 { px[o + k] = c[k] as u8; } } }
        } }
        save(path, w as usize * s, h as usize * s, &px);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or("."));
    std::fs::create_dir_all(out).unwrap();
    let want = |k: &str| args.len() <= 1 || args[1..].iter().any(|a| a == k);
    let c = ws_content::content();
    for e in c.errors.iter().take(8) { println!("content: {e}"); }
    let reg = Arc::new(c.registry.clone());
    let g = Generator::new(&WorldSettings::default(), reg.clone());
    let mut w = World { g, cols: HashMap::new(), buf: ColumnBuf::new(ColumnPos::new(0, 0)) };
    if want("valley") { w.top_view(&out.join("valley_top.png"), -448, -448, 896, 896, 1); w.elevation(&out.join("from_count_hill_west.png"), false, -300, 600, 70, 420, 90, 190, 2); w.elevation(&out.join("from_south_rim_north.png"), true, -400, 800, 150, 500, 90, 190, 2); w.elevation(&out.join("from_far_east_west.png"), false, -448, 896, 448, 500, 80, 200, 2); }
    if want("village") { w.top_view(&out.join("village_top.png"), -60, -130, 120, 100, 8); w.top_view(&out.join("knoll_top.png"), -60, -50, 120, 80, 8); }
    if want("ground") {
        w.elevation(&out.join("village_from_south.png"), true, -48, 96, -46, 80, 96, 124, 10);
        w.elevation(&out.join("green_from_south.png"), true, -13, 27, -63, 50, 98, 120, 16);
        w.elevation(&out.join("west_row_from_green.png"), false, -104, 56, -13, 12, 98, 112, 16);
        w.elevation(&out.join("hut_from_south.png"), true, -80, 36, -100, 30, 118, 148, 14);
        w.elevation(&out.join("east_row_from_green.png"), true, -40, 70, -62, 12, 98, 114, 14);
        w.elevation(&out.join("falls_from_north.png"), true, 90, 60, 40, 45, 90, 140, 8);
        w.elevation(&out.join("knoll_view_north.png"), true, -110, 220, -6, 240, 92, 150, 5);
    }
    if want("sections") {
        w.section(&out.join("section_village_z-78.png"), true, -78, -64, 128, 86, 126, 6);
        w.section(&out.join("section_west_row_x-19.png"), false, -19, -116, 72, 92, 118, 8);
        w.section(&out.join("section_spawn_north_x0.png"), false, 0, -210, 300, 80, 170, 3);
        w.section(&out.join("section_yawn_x18.png"), false, 18, 60, 112, 80, 150, 6);
        w.section(&out.join("section_hut_z-117.png"), true, -117, -100, 80, 95, 145, 6);
        w.section(&out.join("section_valley_z0.png"), true, 0, -320, 640, 0, 180, 2);
    }
    if want("caves") {
        w.section(&out.join("caves_section.png"), true, -1000, -1500, 640, 0, 180, 2);
        w.slice(&out.join("caves_slice_y40.png"), -1500, -1300, 640, 640, 40, 2);
        w.slice(&out.join("caves_slice_y12.png"), -1500, -1300, 640, 640, 12, 2);
    }
    if want("wild") { w.top_view(&out.join("wild_top.png"), -1500, -1300, 512, 512, 2); }
    if want("trees") {
        // Every shape, side view, four seeds each.
        let shapes = TreeShape::ALL;
        let (cw, ch, s) = (36usize, 40usize, 6usize);
        let (wpx, hpx) = (cw * 4 * s, ch * shapes.len().div_ceil(3) * s);
        let wpx = wpx * 3;
        let mut px = vec![232u8; wpx * hpx * 3];
        for (si, shape) in shapes.iter().enumerate() {
            for k in 0..4usize {
                let base = reg.trees.iter().find(|t| t.shape == *shape).cloned().unwrap_or_else(|| { let mut d = reg.trees[si % reg.trees.len()].clone(); d.shape = *shape; if *shape == TreeShape::Giant { d.h_min = 16; d.h_max = 22; d.crown = 6; } d });
                let t = trees::grow(&reg, &base, BlockPos::new(0, 0, 0), 1000 + si as u64 * 17 + k as u64);
                let (ox, oy) = ((si % 3) * cw * 4 + k * cw + cw / 2, (si / 3) * ch + ch - 2);
                // Painter's order: far z first.
                let mut all: Vec<(BlockPos, BlockId)> = t.leaves.iter().chain(t.trunk.iter()).copied().collect();
                all.sort_by_key(|b| b.0.z);
                for (p, b) in all {
                    let (ix, iy) = (ox as i32 + p.x, oy as i32 - p.y);
                    if ix < 0 || iy < 0 || ix as usize >= wpx / s || iy as usize >= hpx / s { continue; }
                    let c = w.color(b); let shade = 0.8 + 0.05 * p.z.clamp(-4, 4) as f32;
                    for j in 0..s { for i in 0..s { let o = ((iy as usize * s + j) * wpx + ix as usize * s + i) * 3; for q in 0..3 { px[o + q] = (c[q] * shade).clamp(0.0, 255.0) as u8; } } }
                }
            }
            println!("{:?}", shape);
        }
        save(&out.join("trees.png"), wpx, hpx, &px);
    }
    // Numbers for the notes.
    let t = std::time::Instant::now();
    let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
    let mut n = 0;
    for cz in 20..28 { for cx in 20..28 { w.g.fill(ColumnPos::new(cx, cz), &mut buf); n += 1; } }
    println!("wild columns: {:.2} ms each", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    let t = std::time::Instant::now();
    for cz in -4..4 { for cx in -4..4 { w.g.fill(ColumnPos::new(cx, cz), &mut buf); } }
    println!("valley columns: {:.2} ms each", t.elapsed().as_secs_f64() * 1000.0 / 64.0);
}
