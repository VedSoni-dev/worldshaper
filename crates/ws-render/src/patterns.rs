//! Code-generated surface patterns: one 8-bit layer per `ws_types::Pattern` plus a shared brush-stroke layer, all tileable.
//! Sampled with trilinear filtering over 2..4 m per tile, so they read as paint, never as pixels.
use ws_types::Pattern;

pub const SIZE: usize = 256;
pub const LAYERS: usize = 25;
pub const LAYER_BRUSH: usize = 24;
pub const NOISE_SIZE: usize = 256;

#[inline] fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15; h = h.wrapping_mul(0x2c1b_3c6d); h ^= h >> 12; h = h.wrapping_mul(0x297a_2d39); h ^ (h >> 15)
}
#[inline] fn h01(x: i32, y: i32, seed: u32) -> f32 { (hash(x, y, seed) >> 8) as f32 / 16_777_216.0 }
#[inline] fn smooth(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }
#[inline] fn sstep(a: f32, b: f32, x: f32) -> f32 { smooth(((x - a) / (b - a)).clamp(0.0, 1.0)) }
#[inline] fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// Value noise that tiles every `px` x `py` lattice cells. `x`, `y` in lattice units.
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (xi, yi) = (xf as i32, yf as i32);
    let (tx, ty) = (smooth(x - xf), smooth(y - yf));
    let w = |i: i32, j: i32| h01(i.rem_euclid(px), j.rem_euclid(py), seed);
    lerp(lerp(w(xi, yi), w(xi + 1, yi), tx), lerp(w(xi, yi + 1), w(xi + 1, yi + 1), tx), ty)
}
/// Fractal noise over the unit tile. `fx`, `fy` = lattice cells across the tile for the first octave.
fn fbm(u: f32, v: f32, fx: i32, fy: i32, octaves: u32, seed: u32) -> f32 {
    let (mut a, mut sum, mut norm) = (0.5f32, 0.0f32, 0.0f32);
    let (mut px, mut py) = (fx, fy);
    for o in 0..octaves {
        sum += a * vnoise(u * px as f32, v * py as f32, px, py, seed.wrapping_add(o * 131));
        norm += a; a *= 0.5; px *= 2; py *= 2;
    }
    sum / norm
}
/// Tileable cellular noise: distance to the nearest and second nearest feature point, and the nearest cell's hash.
fn worley(u: f32, v: f32, cx: i32, cy: i32, seed: u32) -> (f32, f32, f32) {
    let (x, y) = (u * cx as f32, v * cy as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0.0f32);
    for j in -1..=1 { for i in -1..=1 {
        let (gx, gy) = (xi + i, yi + j);
        let (wx, wy) = (gx.rem_euclid(cx), gy.rem_euclid(cy));
        let px = gx as f32 + 0.15 + 0.7 * h01(wx, wy, seed);
        let py = gy as f32 + 0.15 + 0.7 * h01(wx, wy, seed ^ 0x9e37);
        let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
        if d < f1 { f2 = f1; f1 = d; id = h01(wx, wy, seed ^ 0x51ed); } else if d < f2 { f2 = d; }
    } }
    (f1, f2, id)
}

fn sample(p: usize, u: f32, v: f32) -> f32 {
    use std::f32::consts::TAU;
    let s = p as u32 * 977 + 13;
    let val = match p {
        x if x == Pattern::Flat as usize => 0.42 + 0.16 * fbm(u, v, 4, 4, 3, s),
        x if x == Pattern::Grain as usize => 0.25 + 0.5 * fbm(u, v, 6, 24, 4, s) + 0.18 * (fbm(u, v, 3, 3, 2, s + 5) - 0.5),
        x if x == Pattern::Strata as usize => {
            let w = v * 9.0 + 1.6 * fbm(u, v, 3, 3, 3, s) + 0.4 * fbm(u, v, 12, 4, 2, s + 3);
            let band = h01(w.floor() as i32 % 9, 0, s);
            let edge = sstep(0.0, 0.12, w.fract()) * (1.0 - sstep(0.9, 1.0, w.fract()) * 0.6);
            lerp(0.75, 0.2 + 0.55 * band, edge)
        }
        x if x == Pattern::Planks as usize => {
            let row = (v * 4.0).floor() as i32; let fy = (v * 4.0).fract();
            let off = h01(row, 7, s) * 0.5;
            let ux = (u + off).fract() * 2.0; let col = ux.floor() as i32; let fx = ux.fract();
            let tone = h01(row, col, s + 1);
            let grain = fbm(u + off, v, 3, 40, 3, s + 2 + row as u32);
            let gap = (1.0 - sstep(0.0, 0.07, fy.min(1.0 - fy))).max(1.0 - sstep(0.0, 0.025, fx.min(1.0 - fx)));
            (0.18 + 0.3 * tone + 0.35 * grain).max(gap * 0.95)
        }
        x if x == Pattern::Weave as usize => {
            let (a, b) = (u * 8.0, v * 8.0);
            let over = ((a.floor() + b.floor()) as i32) & 1 == 0;
            let (fa, fb) = (a.fract() - 0.5, b.fract() - 0.5);
            let strand = if over { 1.0 - (fb * 2.0).abs() } else { 1.0 - (fa * 2.0).abs() };
            0.2 + 0.6 * (1.0 - smooth(strand.clamp(0.0, 1.0))) + 0.12 * (fbm(u, v, 16, 16, 2, s) - 0.5)
        }
        x if x == Pattern::Speckle as usize => {
            let (f1, _, id) = worley(u, v, 14, 14, s);
            let dot = 1.0 - sstep(0.08 + 0.2 * id, 0.2 + 0.25 * id, f1);
            0.22 + 0.16 * fbm(u, v, 5, 5, 3, s + 9) + 0.6 * dot * if id > 0.35 { 1.0 } else { 0.0 }
        }
        x if x == Pattern::Cracks as usize => {
            let wu = u + 0.03 * (fbm(u, v, 6, 6, 2, s) - 0.5); let wv = v + 0.03 * (fbm(u, v, 6, 6, 2, s + 1) - 0.5);
            let (f1, f2, id) = worley(wu, wv, 6, 6, s + 2);
            let line = 1.0 - sstep(0.0, 0.09, f2 - f1);
            0.2 + 0.2 * id + 0.6 * line
        }
        x if x == Pattern::Scales as usize => {
            let row = (v * 8.0).floor(); let fy = (v * 8.0).fract();
            let fx = (u * 8.0 + if (row as i32) & 1 == 0 { 0.0 } else { 0.5 }).fract() - 0.5;
            let d = (fx * fx + (fy - 1.0) * (fy - 1.0) * 0.8).sqrt();
            0.2 + 0.65 * sstep(0.42, 0.62, d) + 0.1 * (1.0 - fy)
        }
        x if x == Pattern::Veins as usize => {
            let n = fbm(u, v, 4, 4, 4, s); let n2 = fbm(u, v, 3, 3, 3, s + 4);
            let line = 1.0 - sstep(0.0, 0.035, (n - 0.5).abs()); let line2 = 1.0 - sstep(0.0, 0.02, (n2 - 0.52).abs());
            0.18 + 0.12 * fbm(u, v, 8, 8, 2, s + 8) + 0.7 * line.max(line2 * 0.7)
        }
        x if x == Pattern::Bricks as usize => {
            let row = (v * 8.0).floor() as i32; let fy = (v * 8.0).fract();
            let ux = u * 4.0 + if row & 1 == 0 { 0.0 } else { 0.5 }; let col = ux.floor() as i32; let fx = ux.fract();
            let tone = h01(row, col.rem_euclid(4), s);
            let mortar = (1.0 - sstep(0.03, 0.11, fy.min(1.0 - fy))).max(1.0 - sstep(0.015, 0.055, fx.min(1.0 - fx)));
            lerp(0.12 + 0.36 * tone + 0.12 * fbm(u, v, 20, 20, 2, s + 3), 0.92, mortar)
        }
        x if x == Pattern::Rings as usize => {
            let (cu, cv) = ((u * 2.0).fract() - 0.5, (v * 2.0).fract() - 0.5);
            let r = (cu * cu + cv * cv).sqrt() * 18.0 + 1.5 * fbm(u, v, 4, 4, 3, s);
            0.25 + 0.5 * (0.5 + 0.5 * (r * TAU * 0.5).sin()) * sstep(0.0, 0.25, 0.5 - (cu.abs().max(cv.abs()))) + 0.25 * (1.0 - sstep(0.0, 0.04, 0.5 - cu.abs().max(cv.abs())))
        }
        x if x == Pattern::Moss as usize => {
            let n = fbm(u, v, 5, 5, 4, s); let fine = fbm(u, v, 24, 24, 2, s + 6);
            sstep(0.38, 0.62, n + 0.18 * (fine - 0.5)) * 0.8 + 0.1 + 0.1 * fine
        }
        x if x == Pattern::Frost as usize => {
            let (f1, f2, id) = worley(u, v, 9, 9, s);
            let spike = 1.0 - sstep(0.0, 0.06, f2 - f1);
            (0.15 + 0.5 * spike + 0.35 * sstep(0.2, 0.0, f1) + 0.15 * id * fbm(u, v, 16, 16, 2, s + 1)).min(1.0)
        }
        x if x == Pattern::Ripples as usize => {
            let w = v * 10.0 + 0.9 * (u * TAU * 2.0 + 2.5 * fbm(u, v, 3, 3, 2, s)).sin() * 0.35 + 1.2 * fbm(u, v, 4, 4, 2, s + 2);
            0.3 + 0.4 * (0.5 + 0.5 * (w * TAU).sin())
        }
        x if x == Pattern::Pores as usize => {
            let (f1, _, id) = worley(u, v, 11, 11, s);
            let hole = 1.0 - sstep(0.05 + 0.1 * id, 0.14 + 0.16 * id, f1);
            0.2 + 0.15 * fbm(u, v, 6, 6, 3, s + 3) + 0.65 * hole
        }
        x if x == Pattern::Facets as usize => {
            let (f1, f2, id) = worley(u, v, 5, 5, s);
            let edge = 1.0 - sstep(0.0, 0.05, f2 - f1);
            (0.15 + 0.6 * id + 0.12 * f1).min(0.9) * (1.0 - 0.5 * edge) + 0.5 * edge * 0.2
        }
        x if x == Pattern::Ash as usize => {
            let n = fbm(u, v, 4, 4, 5, s);
            let (f1, _, id) = worley(u, v, 18, 18, s + 2);
            0.3 + 0.3 * n + if id > 0.7 { 0.35 * (1.0 - sstep(0.05, 0.16, f1)) } else { 0.0 }
        }
        x if x == Pattern::Bark as usize => {
            let wu = u * 7.0 + 0.8 * fbm(u, v, 2, 5, 3, s);
            let ridge = (wu.fract() - 0.5).abs() * 2.0;
            let groove = sstep(0.55, 0.95, ridge);
            0.18 + 0.2 * fbm(u, v, 10, 30, 2, s + 4) + 0.6 * groove
        }
        x if x == Pattern::Leaves as usize => {
            // Small pointed leaves, two per cell at random angles; bright = leaf (tone varies per leaf), dark = the gap between.
            // The same layer cuts foliage silhouettes: thresholds pick out all leaves, or only the brighter ones.
            const N: i32 = 6;
            let (gx, gy) = (u * N as f32, v * N as f32);
            let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
            let mut best = 0.0f32;
            for dj in -1..=1 { for di in -1..=1 { for k in 0..2u32 {
                let (wi, wj) = ((ci + di).rem_euclid(N), (cj + dj).rem_euclid(N));
                let h = hash(wi, wj, s + k * 7919);
                let cx = (ci + di) as f32 + 0.5 + ((h & 255) as f32 / 255.0 - 0.5) * 0.9;
                let cy = (cj + dj) as f32 + 0.5 + (((h >> 8) & 255) as f32 / 255.0 - 0.5) * 0.9;
                let ang = ((h >> 16) & 255) as f32 / 255.0 * TAU;
                let (sn, cs) = ang.sin_cos();
                let (px, py) = (gx - cx, gy - cy);
                let (a, b) = (px * cs + py * sn, -px * sn + py * cs);
                let len = 0.62 + 0.2 * ((h >> 24) & 15) as f32 / 15.0;
                let t = a / len;
                if t.abs() >= 1.0 { continue; }
                // pointed at both ends, widest a little behind the middle
                let half = 0.30 * (1.0 - t * t) * (1.0 + 0.25 * t);
                let edge = half - b.abs();
                if edge <= 0.0 { continue; }
                let tone = 0.32 + 0.66 * ((h >> 28) & 15) as f32 / 15.0;
                let rib = 1.0 - 0.22 * (1.0 - sstep(0.0, 0.05, b.abs()));
                best = best.max(tone * rib * sstep(0.0, 0.05, edge).max(0.9));
            } } }
            0.05 + 0.95 * best
        }
        x if x == Pattern::Fur as usize => 0.2 + 0.6 * fbm(u, v, 40, 6, 3, s) + 0.15 * (fbm(u, v, 4, 4, 2, s + 1) - 0.5),
        x if x == Pattern::Runes as usize => {
            let (a, b) = (u * 4.0, v * 4.0); let (ci, cj) = (a.floor() as i32, b.floor() as i32); let (fa, fb) = (a.fract(), b.fract());
            let mut ink = 0.0f32;
            for k in 0..4u32 {
                let h = hash(ci, cj, s + k * 17);
                if h & 3 == 0 { continue; }
                let (x0, y0) = (0.25 + 0.25 * ((h >> 2) & 2) as f32 * 0.5 + 0.0, 0.25 + 0.25 * ((h >> 4) & 2) as f32);
                let (x1, y1) = (0.25 + 0.25 * ((h >> 6) & 3) as f32 * 0.66, 0.25 + 0.25 * ((h >> 8) & 3) as f32 * 0.66);
                let (dx, dy) = (x1 - x0, y1 - y0); let l2 = (dx * dx + dy * dy).max(1e-4);
                let t = (((fa - x0) * dx + (fb - y0) * dy) / l2).clamp(0.0, 1.0);
                let d = ((fa - x0 - dx * t).powi(2) + (fb - y0 - dy * t).powi(2)).sqrt();
                ink = ink.max(1.0 - sstep(0.03, 0.07, d));
            }
            0.2 + 0.1 * fbm(u, v, 8, 8, 2, s + 90) + 0.7 * ink
        }
        x if x == Pattern::Swirl as usize => {
            let a = fbm(u, v, 3, 3, 3, s) * TAU * 2.0;
            let n = fbm((u + 0.08 * a.cos()).rem_euclid(1.0), (v + 0.08 * a.sin()).rem_euclid(1.0), 5, 5, 3, s + 7);
            0.15 + 0.7 * (0.5 + 0.5 * (n * 14.0).sin())
        }
        x if x == Pattern::Dots as usize => {
            let (fa, fb) = ((u * 8.0).fract() - 0.5, (v * 8.0).fract() - 0.5);
            0.2 + 0.7 * (1.0 - sstep(0.2, 0.28, (fa * fa + fb * fb).sqrt()))
        }
        x if x == Pattern::Tiles as usize => {
            let (a, b) = (u * 4.0, v * 4.0); let (fa, fb) = (a.fract(), b.fract());
            let tone = h01(a.floor() as i32, b.floor() as i32, s);
            let grout = 1.0 - sstep(0.02, 0.06, fa.min(1.0 - fa).min(fb.min(1.0 - fb)));
            lerp(0.15 + 0.35 * tone + 0.1 * fbm(u, v, 12, 12, 2, s + 1), 0.9, grout)
        }
        _ => {
            // Brush: long diagonal strokes with soft ends.
            let (a, b) = ((u + v).rem_euclid(1.0), (u - v).rem_euclid(1.0));
            0.5 + 0.9 * (fbm(a, b, 3, 28, 3, 4242) - 0.5) + 0.5 * (fbm(u, v, 3, 3, 2, 4243) - 0.5)
        }
    };
    val.clamp(0.0, 1.0)
}

/// All layers, mip 0 only: `LAYERS * SIZE * SIZE` bytes, layer-major.
pub fn generate() -> Vec<u8> {
    let mut out = vec![0u8; LAYERS * SIZE * SIZE];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chunk = LAYERS.div_ceil(threads);
    std::thread::scope(|sc| {
        for (t, part) in out.chunks_mut(chunk * SIZE * SIZE).enumerate() {
            sc.spawn(move || {
                for (k, layer) in part.chunks_mut(SIZE * SIZE).enumerate() {
                    let p = t * chunk + k;
                    for y in 0..SIZE { for x in 0..SIZE {
                        let (u, v) = ((x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
                        layer[y * SIZE + x] = (sample(p, u, v) * 255.0 + 0.5) as u8;
                    } }
                }
            });
        }
    });
    out
}

/// RGBA noise: R broad fbm, G second fbm, B billowy cells, A fine fbm. Tiles.
pub fn generate_noise() -> Vec<u8> {
    let n = NOISE_SIZE;
    let mut out = vec![0u8; n * n * 4];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let rows = n.div_ceil(threads);
    std::thread::scope(|sc| {
        for (t, part) in out.chunks_mut(rows * n * 4).enumerate() {
            sc.spawn(move || {
                for (k, px) in part.chunks_mut(4).enumerate() {
                    let (x, y) = (k % n, t * rows + k / n);
                    let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
                    let r = fbm(u, v, 4, 4, 5, 11);
                    let g = fbm(u, v, 6, 6, 4, 23);
                    let (f1, _, _) = worley(u + 0.05 * (r - 0.5), v + 0.05 * (g - 0.5), 7, 7, 31);
                    let b = (1.0 - f1 * 1.25).clamp(0.0, 1.0) * 0.7 + 0.3 * fbm(u, v, 12, 12, 3, 37);
                    let a = fbm(u, v, 24, 24, 3, 41);
                    let st = |x: f32| ((((x - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                    px[0] = st(r); px[1] = st(g); px[2] = (b * 255.0 + 0.5) as u8; px[3] = st(a);
                }
            });
        }
    });
    out
}

/// Box-filtered mip chain for `channels` interleaved 8-bit channels. Returns each level after level 0.
pub fn mips(level0: &[u8], size: usize, channels: usize) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut s = size;
    while s > 1 {
        let prev: &[u8] = out.last().map(|v| v.as_slice()).unwrap_or(level0);
        let h = s / 2;
        let mut m = vec![0u8; h * h * channels];
        for y in 0..h { for x in 0..h { for c in 0..channels {
            let at = |xx: usize, yy: usize| prev[(yy * s + xx) * channels + c] as u32;
            m[(y * h + x) * channels + c] = ((at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1) + 2) / 4) as u8;
        } } }
        out.push(m);
        s = h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layers_tile_and_have_contrast() {
        let data = generate();
        assert_eq!(data.len(), LAYERS * SIZE * SIZE);
        for p in 0..LAYERS {
            let l = &data[p * SIZE * SIZE..(p + 1) * SIZE * SIZE];
            let (mn, mx) = l.iter().fold((255u8, 0u8), |(a, b), &v| (a.min(v), b.max(v)));
            assert!(mx - mn > 20, "layer {p} is flat: {mn}..{mx}");
            // Wrap seam: the step across the tile edge is no rougher than the roughest steps inside the tile.
            let step = |x0: usize, x1: usize| (0..SIZE).map(|y| (l[y * SIZE + x0] as i32 - l[y * SIZE + x1] as i32).unsigned_abs()).sum::<u32>();
            let seam = step(0, SIZE - 1).max((0..SIZE).map(|x| (l[x] as i32 - l[(SIZE - 1) * SIZE + x] as i32).unsigned_abs()).sum::<u32>());
            // (patterns with hard cell borders have such steps inside too, so compare with the largest)
            let rows = |y0: usize, y1: usize| (0..SIZE).map(|x| (l[y0 * SIZE + x] as i32 - l[y1 * SIZE + x] as i32).unsigned_abs()).sum::<u32>();
            let inner = (1..SIZE).map(|x| step(x, x - 1).max(rows(x, x - 1))).max().unwrap_or(0);
            assert!(seam <= inner + inner / 4 + 300, "layer {p} seam {seam} vs largest inner step {inner}");
        }
    }
    #[test]
    fn mip_chain_is_complete() {
        let m = mips(&vec![128u8; 64 * 64], 64, 1);
        assert_eq!(m.len(), 6);
        assert_eq!(m.last().unwrap(), &vec![128u8]);
    }
}
