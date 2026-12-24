//! `worldshaper icon --out <dir>`: draws the app icon (and the document icon) in code and writes the
//! PNG sizes `iconutil` expects. Original art: a small floating island under two moons, one block mid-change.
use crate::game::write_png;
use crate::Args;
use ws_types::rng::hash2;

type Rgb = [f32; 3];
const fn hex(c: u32) -> Rgb { [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let t = t.clamp(0.0, 1.0); [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Inside a convex quad?
fn in_quad(q: &[[f32; 2]; 4], p: [f32; 2]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let c = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if c.abs() < 1e-9 { continue; }
        if sign == 0.0 { sign = c.signum(); } else if c.signum() != sign { return false; }
    }
    true
}

struct Cube { x: f32, y: f32, z: f32, top: Rgb, left: Rgb, right: Rgb, glow: f32 }

/// Isometric projection into icon space (0..1, y down).
fn iso(x: f32, y: f32, z: f32) -> [f32; 2] { const A: f32 = 0.118; [0.5 + (x - z) * A, 0.60 + (x + z) * A * 0.5 - y * A * 1.08] }

fn faces(c: &Cube) -> [([[f32; 2]; 4], Rgb); 3] {
    let p = |dx: f32, dy: f32, dz: f32| iso(c.x + dx, c.y + dy, c.z + dz);
    [
        ([p(0.0, 1.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, 1.0, 1.0), p(0.0, 1.0, 1.0)], c.top),
        ([p(0.0, 1.0, 1.0), p(1.0, 1.0, 1.0), p(1.0, 0.0, 1.0), p(0.0, 0.0, 1.0)], c.left),
        ([p(1.0, 1.0, 0.0), p(1.0, 1.0, 1.0), p(1.0, 0.0, 1.0), p(1.0, 0.0, 0.0)], c.right),
    ]
}

fn scene() -> Vec<Cube> {
    let (turf, turf_l, turf_r) = (hex(0x8FA86A), hex(0x7A6A4E), hex(0x5E513E));
    let (stone, stone_l, stone_r) = (hex(0xB9B3A6), hex(0x8F897E), hex(0x6F6A62));
    let (leaf, leaf_l, leaf_r) = (hex(0x6F9468), hex(0x557A55), hex(0x40604A));
    let (bark_l, bark_r) = (hex(0x7B5E45), hex(0x5C4636));
    let mut v = Vec::new();
    // Drawn back to front: larger x + z is nearer.
    for (x, z) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)] { v.push(Cube { x, y: -1.0, z, top: turf, left: turf_l, right: turf_r, glow: 0.0 }); }
    v.push(Cube { x: -1.0, y: -2.0, z: -1.0, top: stone, left: stone_l, right: stone_r, glow: 0.0 });
    v.push(Cube { x: -0.5, y: -2.0, z: -0.5, top: stone, left: stone_l, right: stone_r, glow: 0.0 });
    v.sort_by(|a, b| (a.y, a.x + a.z).partial_cmp(&(b.y, b.x + b.z)).unwrap());
    // A small tree at the back, a stone at the side, and the block that is changing in front.
    v.push(Cube { x: -1.0, y: 0.0, z: -1.0, top: bark_l, left: bark_l, right: bark_r, glow: 0.0 });
    v.push(Cube { x: -1.0, y: 1.0, z: -1.0, top: leaf, left: leaf_l, right: leaf_r, glow: 0.0 });
    v.push(Cube { x: 0.0, y: 0.0, z: -1.0, top: stone, left: stone_l, right: stone_r, glow: 0.0 });
    v.push(Cube { x: 0.0, y: 0.55, z: 0.0, top: hex(0xFFE2A0), left: hex(0xF2B25C), right: hex(0xD98B3E), glow: 1.0 });
    v
}

fn squircle(u: f32, v: f32) -> f32 {
    // Superellipse on the 824/1024 icon grid; returns coverage 0..1.
    let (x, y) = ((u - 0.5) / 0.402, (v - 0.5) / 0.402);
    let d = (x.abs().powf(5.0) + y.abs().powf(5.0)).powf(0.2);
    1.0 - smooth(0.992, 1.004, d)
}

/// Colour and alpha of the app icon at (u, v) in 0..1.
fn app_pixel(u: f32, v: f32, cubes: &[Cube]) -> ([f32; 3], f32) {
    let a = squircle(u, v);
    if a <= 0.0 { return ([0.0; 3], 0.0); }
    // Dusk sky: slate blue down to warm peach, with a low sun glow.
    let mut c = mix(hex(0x34495C), hex(0x6E7F8E), smooth(0.08, 0.5, v));
    c = mix(c, hex(0xE9B58C), smooth(0.42, 0.96, v));
    let sun = ((u - 0.22).powi(2) + (v - 0.86).powi(2)).sqrt();
    c = mix(c, hex(0xFFD9A8), 0.55 * (1.0 - smooth(0.0, 0.42, sun)));
    // Two moons: the world's rules have already shifted.
    for (mx, my, r, col) in [(0.72, 0.26, 0.085, hex(0xF4ECD6)), (0.585, 0.185, 0.034, hex(0xE7D9C4))] {
        let d = ((u - mx).powi(2) + (v - my).powi(2)).sqrt();
        c = mix(c, col, 0.18 * (1.0 - smooth(r, r * 2.4, d)));
        c = mix(c, col, 1.0 - smooth(r - 0.004, r + 0.004, d));
    }
    // Ripple of a new law around the island.
    let (ex, ey) = ((u - 0.5) / 0.37, (v - 0.665) / 0.135);
    let ring = (ex * ex + ey * ey).sqrt();
    c = mix(c, hex(0xFFF1D0), 0.55 * (1.0 - smooth(0.0, 0.035, (ring - 1.0).abs())) * smooth(0.60, 0.70, v + 0.03 * ex.abs()).max(0.35));
    // Soft shadow under the island.
    c = mix(c, hex(0x2B3A46), 0.28 * (1.0 - smooth(0.2, 1.0, (((u - 0.5) / 0.26).powi(2) + ((v - 0.83) / 0.05).powi(2)).sqrt())));
    for cube in cubes {
        if cube.glow > 0.0 { let g = iso(cube.x + 0.5, cube.y + 0.5, cube.z + 0.5); let d = ((u - g[0]).powi(2) + (v - g[1]).powi(2)).sqrt(); c = mix(c, hex(0xFFD98A), 0.5 * (1.0 - smooth(0.05, 0.24, d))); }
        for (quad, col) in faces(cube) { if in_quad(&quad, [u, v]) { c = col; } }
    }
    // Gouache grain.
    let n = (hash2((u * 4096.0) as u64, (v * 4096.0) as u64) & 0xFFFF) as f32 / 65535.0 - 0.5;
    for ch in &mut c { *ch = (*ch + n * 0.022).clamp(0.0, 1.0); }
    // Thin inner highlight at the top edge.
    let edge = squircle(u, v - 0.006);
    c = mix(c, [1.0; 3], 0.10 * (a - edge).max(0.0));
    (c, a)
}

/// Document icon: a sheet of paper with a folded corner and the island on it.
fn doc_pixel(u: f32, v: f32, cubes: &[Cube], creation: bool) -> ([f32; 3], f32) {
    let (l, r, t, b, fold) = (0.19, 0.81, 0.07, 0.93, 0.17);
    let inside = u >= l && u <= r && v >= t && v <= b && !(u > r - fold && v < t + fold && (u - (r - fold)) > (v - t));
    let folded = u > r - fold && v < t + fold && (u - (r - fold)) <= (v - t) && u <= r && v >= t;
    if !inside && !folded { let sh = (1.0 - smooth(0.0, 0.03, ((u.clamp(l, r) - u).powi(2) + (v.clamp(t + 0.01, b + 0.012) - v).powi(2)).sqrt())) * 0.22; return ([0.0; 3], sh); }
    if folded { return (mix(hex(0xD9D2C2), hex(0xF4EFE2), (v - t) / fold), 1.0); }
    let mut c = mix(hex(0xFBF8F0), hex(0xEDE6D6), v);
    // The app art, smaller, in the lower two thirds.
    let (au, av) = ((u - 0.5) / 0.60 + 0.5, (v - 0.60) / 0.60 + 0.5);
    let (ac, aa) = app_pixel(au, av, cubes);
    c = mix(c, ac, aa);
    if creation { let d = ((u - 0.33).powi(2) + (v - 0.2).powi(2)).sqrt(); c = mix(c, hex(0xE8A44C), 1.0 - smooth(0.045, 0.055, d)); }
    else { for i in 0..3 { let y = 0.15 + i as f32 * 0.035; if (v - y).abs() < 0.008 && u > 0.27 && u < 0.27 + 0.26 - i as f32 * 0.06 { c = mix(c, hex(0x9AA3A8), 0.8); } } }
    (c, 1.0)
}

fn render(size: u32, f: &dyn Fn(f32, f32) -> ([f32; 3], f32)) -> Vec<u8> {
    const SS: u32 = 3;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size { for x in 0..size {
        let (mut rgb, mut a) = ([0.0f32; 3], 0.0f32);
        for sy in 0..SS { for sx in 0..SS {
            let (u, v) = ((x as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32, (y as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32);
            let (c, ca) = f(u, v);
            for i in 0..3 { rgb[i] += c[i] * ca; }
            a += ca;
        } }
        let i = ((y * size + x) * 4) as usize;
        if a > 0.0 { for k in 0..3 { out[i + k] = ((rgb[k] / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8; } }
        out[i + 3] = ((a / (SS * SS) as f32).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    } }
    out
}

/// Box filter by an integer factor, alpha-weighted.
fn shrink(src: &[u8], size: u32, to: u32) -> Vec<u8> {
    let k = (size / to) as usize;
    let mut out = vec![0u8; (to * to * 4) as usize];
    for y in 0..to as usize { for x in 0..to as usize {
        let (mut rgb, mut a) = ([0u32; 3], 0u32);
        for sy in 0..k { for sx in 0..k {
            let i = ((y * k + sy) * size as usize + x * k + sx) * 4;
            let al = src[i + 3] as u32;
            for c in 0..3 { rgb[c] += src[i + c] as u32 * al; }
            a += al;
        } }
        let o = (y * to as usize + x) * 4;
        if a > 0 { for c in 0..3 { out[o + c] = (rgb[c] / a) as u8; } }
        out[o + 3] = (a / (k * k) as u32) as u8;
    } }
    out
}

fn write_set(dir: &std::path::Path, master: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (name, px) in [("icon_16x16", 16), ("icon_16x16@2x", 32), ("icon_32x32", 32), ("icon_32x32@2x", 64), ("icon_128x128", 128), ("icon_128x128@2x", 256), ("icon_256x256", 256), ("icon_256x256@2x", 512), ("icon_512x512", 512), ("icon_512x512@2x", 1024)] {
        let img = if px == 1024 { master.to_vec() } else { shrink(master, 1024, px) };
        write_png(&dir.join(format!("{name}.png")), px, px, &img)?;
    }
    Ok(())
}

pub fn run(args: &Args) -> i32 {
    let Some(out) = args.path("--out") else { eprintln!("icon: --out <dir> is required"); return 2; };
    let cubes = scene();
    let sets: [(&str, Box<dyn Fn(f32, f32) -> ([f32; 3], f32) + '_>); 3] = [
        ("Worldshaper.iconset", Box::new(|u, v| app_pixel(u, v, &cubes))),
        ("World.iconset", Box::new(|u, v| doc_pixel(u, v, &cubes, false))),
        ("Creation.iconset", Box::new(|u, v| doc_pixel(u, v, &cubes, true))),
    ];
    for (name, f) in &sets {
        let master = render(1024, f.as_ref());
        if let Err(e) = write_set(&out.join(name), &master) { eprintln!("icon: {e}"); return 1; }
    }
    println!("{}", out.display());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_has_transparent_corners_an_opaque_centre_and_more_than_one_colour() {
        let cubes = scene();
        let img = render(64, &|u, v| app_pixel(u, v, &cubes));
        let at = |x: usize, y: usize| &img[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(32, 32)[3], 255);
        let mut colours: Vec<[u8; 3]> = (0..64 * 64).map(|i| [img[i * 4] >> 4, img[i * 4 + 1] >> 4, img[i * 4 + 2] >> 4]).collect();
        colours.sort(); colours.dedup();
        assert!(colours.len() > 40, "icon is nearly flat: {} colours", colours.len());
        assert_eq!(shrink(&img, 64, 16).len(), 16 * 16 * 4);
    }
}
