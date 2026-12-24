//! Code-generated surface patterns: one layer per `ws_types::Pattern` plus a few of our own (brush, straw, cobble, needles), all
//! tileable. `generate` makes the tone; `relief` turns tone into tone + slopes + hollows, which is what the GPU gets, so light
//! catches grain, joints and chips. `generate_paint` makes the shared sheet of brush dabs every ground is painted with.
//! Sampled with trilinear filtering over 2..4 m per tile, so they read as paint, never as pixels.
use ws_types::Pattern;

pub const SIZE: usize = 256;
pub const LAYERS: usize = 28;
pub const LAYER_BRUSH: usize = 24;
/// Thatch: long straws in ragged courses.
pub const LAYER_STRAW: usize = 25;
/// Round stones of many sizes bedded in earth or mortar.
pub const LAYER_COBBLE: usize = 26;
/// Conifer foliage: sprays of needles. Same meaning as the Leaves layer: bright = needle, dark = the gap between.
pub const LAYER_NEEDLES: usize = 27;
/// Side of the paint sheet in texels.
pub const PAINT_SIZE: usize = 1024;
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
            // boards a quarter metre wide with open joints, long grain, a knot here and there and two nails at each end
            let row = (v * 8.0).floor() as i32; let fy = (v * 8.0).fract();
            let off = h01(row, 7, s);
            let ux = (u + off).fract(); let fx = ux.min(1.0 - ux);
            let tone = h01(row, 3, s + 1);
            let (kx, ky) = (0.2 + 0.6 * h01(row, 11, s), 0.35 + 0.3 * h01(row, 12, s));
            let knot = ((ux - kx) * 16.0).powi(2) + ((fy - ky) * 3.2).powi(2);
            let bend = 0.10 / (1.0 + knot * 1.2);
            let grain = fbm(u + off, v + bend * 0.12, 4, 88, 3, s + 2 + row as u32);
            let ring = if knot < 1.0 && h01(row, 13, s) > 0.45 { 0.5 + 0.5 * (knot.sqrt() * 16.0).cos() } else { 0.0 };
            let gap = (1.0 - sstep(0.015, 0.085, fy.min(1.0 - fy))).max(1.0 - sstep(0.0008, 0.006, fx));
            let nail = [(0.022f32, 0.25f32), (0.022, 0.75), (0.978, 0.25), (0.978, 0.75)].iter().map(|n| 1.0 - sstep(0.35, 0.6, (((ux - n.0) * 64.0).powi(2) + ((fy - n.1) * 8.0).powi(2)).sqrt())).fold(0.0, f32::max);
            (0.10 + 0.22 * tone + 0.44 * sstep(0.32, 0.72, grain) + 0.26 * ring).max(gap).max(nail * 0.8)
        }
        x if x == Pattern::Weave as usize => {
            let (a, b) = (u * 8.0, v * 8.0);
            let over = ((a.floor() + b.floor()) as i32) & 1 == 0;
            let (fa, fb) = (a.fract() - 0.5, b.fract() - 0.5);
            let strand = if over { 1.0 - (fb * 2.0).abs() } else { 1.0 - (fa * 2.0).abs() };
            0.2 + 0.6 * (1.0 - smooth(strand.clamp(0.0, 1.0))) + 0.12 * (fbm(u, v, 16, 16, 2, s) - 0.5)
        }
        x if x == Pattern::Speckle as usize => {
            // flecks and grit of three sizes with uneven outlines
            let (wu, wv) = (u + 0.018 * (fbm(u, v, 12, 12, 2, s + 21) - 0.5), v + 0.018 * (fbm(u, v, 12, 12, 2, s + 22) - 0.5));
            let mut t = 0.26 + 0.22 * fbm(u, v, 5, 5, 4, s + 9);
            for (k, (n, amp)) in [(11i32, 0.34f32), (23, 0.26), (47, 0.18)].into_iter().enumerate() {
                let (f1, _, id) = worley(wu, wv, n, n, s + 31 * k as u32);
                let r = 0.08 + 0.24 * id;
                // soft-edged, so they read as pebbles and stains and not as rings
                if id > 0.45 { t += amp * (1.0 - sstep(0.0, r, f1)) * if id > 0.72 { 1.0 } else { -0.6 }; }
            }
            t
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
            // courses 17 cm high, bricks a third of a metre long, chipped at the corners
            let (wu, wv) = (u + 0.006 * (fbm(u, v, 24, 24, 2, s + 11) - 0.5), v + 0.006 * (fbm(u, v, 24, 24, 2, s + 12) - 0.5));
            let row = (wv * 12.0).floor() as i32; let fy = (wv * 12.0).rem_euclid(1.0);
            let ux = wu * 6.0 + if row & 1 == 0 { 0.0 } else { 0.5 }; let col = ux.floor() as i32; let fx = ux.rem_euclid(1.0);
            let tone = h01(row.rem_euclid(12), col.rem_euclid(6), s);
            let (dx, dy) = (fx.min(1.0 - fx) * 2.0, fy.min(1.0 - fy));
            let chip = 0.10 * fbm(u, v, 40, 40, 2, s + 6);
            let d = if dx < 0.22 && dy < 0.22 { 0.22 - ((0.22 - dx).powi(2) + (0.22 - dy).powi(2)).sqrt() } else { dx.min(dy) };
            let mortar = 1.0 - sstep(0.055 + chip, 0.125 + chip, d);
            lerp(0.10 + 0.34 * tone + 0.30 * fbm(u, v, 22, 22, 3, s + 3), 0.92, mortar)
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
            // pitted stone: a few hollows, many pinholes, a worn bloom between
            let (wu, wv) = (u + 0.03 * (fbm(u, v, 9, 9, 2, s + 21) - 0.5), v + 0.03 * (fbm(u, v, 9, 9, 2, s + 22) - 0.5));
            let (f1, _, id) = worley(wu, wv, 9, 9, s);
            let (g1, _, jd) = worley(wu, wv, 29, 29, s + 5);
            let hole = if id > 0.55 { 1.0 - sstep(0.04 + 0.10 * id, 0.12 + 0.16 * id, f1) } else { 0.0 };
            let pin = if jd > 0.5 { 1.0 - sstep(0.10, 0.10 + 0.22 * jd, g1) } else { 0.0 };
            0.18 + 0.34 * fbm(u, v, 5, 5, 4, s + 3) + (0.42 * hole).max(0.30 * pin)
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
            // plates between forking furrows
            let wu = u + 0.05 * (fbm(u, v, 3, 6, 3, s) - 0.5);
            let (f1, f2, id) = worley(wu, v + 0.03 * (fbm(u, v, 9, 9, 2, s + 8) - 0.5), 14, 3, s + 1);
            let ridge = fbm(wu, v, 34, 5, 3, s + 4);
            let furrow = (1.0 - sstep(0.0, 0.26, f2 - f1)) * (0.35 + 0.65 * sstep(0.35, 0.6, fbm(u, v, 6, 6, 2, s + 6)));
            (0.14 + 0.14 * id + 0.46 * sstep(0.30, 0.75, ridge)).max(furrow * 0.90)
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
        LAYER_STRAW => {
            // straws hanging in courses a quarter metre deep, each course ragged along its lower edge
            let mut best = (f32::MIN, 0.5f32);
            for k in 0..2i32 {
                let course = (v * 8.0 + k as f32 * 0.5).floor() as i32;
                let fy = (v * 8.0 + k as f32 * 0.5).fract();
                let lean = 0.03 * (h01(course.rem_euclid(8), k, s) - 0.5) * fy;
                let x = (u + lean) * 90.0;
                let c = (x.floor() as i32).rem_euclid(90);
                let id = h01(c, course.rem_euclid(8) + k * 17, s + 2);
                let len = 0.55 + 0.45 * h01(c / 3, course.rem_euclid(8) + k * 29, s + 5);
                let depth = if fy < len { fy + 0.3 * id } else { -1.0 - fy };
                let round = 1.0 - (x.fract() * 2.0 - 1.0).powi(2);
                let tip = sstep(len, len - 0.12, fy);
                if depth > best.0 { best = (depth, 0.72 - 0.40 * round * (0.55 + 0.45 * id) - 0.20 * tip * fy + 0.25 * (1.0 - fy).powi(4)); }
            }
            best.1
        }
        LAYER_COBBLE => {
            let (wu, wv) = (u + 0.03 * (fbm(u, v, 8, 8, 2, s + 1) - 0.5), v + 0.03 * (fbm(u, v, 8, 8, 2, s + 2) - 0.5));
            let (f1, f2, id) = worley(wu, wv, 7, 7, s + 3);
            let edge = f2 - f1;
            let dome = sstep(0.03, 0.34, edge);
            lerp(0.95, 0.12 + 0.34 * id + 0.24 * fbm(u, v, 24, 24, 3, s + 4), dome * (0.75 + 0.25 * sstep(0.2, 0.6, edge)))
        }
        LAYER_NEEDLES => {
            // short sprays: needles fanned from a twig, two sprays per cell
            const N: i32 = 5;
            let (gx, gy) = (u * N as f32, v * N as f32);
            let (ci, cj) = (gx.floor() as i32, gy.floor() as i32);
            let mut best = 0.0f32;
            for dj in -1..=1 { for di in -1..=1 { for k in 0..3u32 {
                let h = hash((ci + di).rem_euclid(N), (cj + dj).rem_euclid(N), s + k * 7919);
                let r = |b: u32| ((h >> b) & 255) as f32 / 255.0;
                let (px, py) = (gx - (ci + di) as f32 - 0.5 - (r(0) - 0.5) * 0.9, gy - (cj + dj) as f32 - 0.5 - (r(8) - 0.5) * 0.9);
                // sprays hang: mostly pointing down the wall (+v)
                let ang = 1.57 + (r(16) - 0.5) * 2.2;
                let (sn, cs) = ang.sin_cos();
                let (a, b) = (px * cs + py * sn, -px * sn + py * cs);
                if !(-0.75..0.75).contains(&a) || b.abs() > 0.42 { continue; }
                // needles leave the twig forward, closely set
                let t = (a - b.abs() * 0.9) * 13.0;
                let needle = 1.0 - ((t - t.floor()) * 2.0 - 1.0).abs();
                let reach = 0.40 * (1.0 - (a / 0.75).powi(2));
                if b.abs() > reach { continue; }
                let tone = 0.34 + 0.60 * ((h >> 27) & 31) as f32 / 31.0;
                let on = sstep(0.18, 0.42, needle).max(1.0 - sstep(0.015, 0.04, b.abs()));
                best = best.max(tone * on * (1.0 - 0.35 * b.abs() / 0.42));
            } } }
            0.05 + 0.95 * best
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

/// Tone -> what the shaders read, 4 bytes a texel: R tone, G and B the slope of the surface along u and v (0.5 = level, steepness
/// x 3 per texel), A how exposed the texel is against its surroundings (0.5 = level, dark = in a joint or a pit). Where a
/// pattern's accent is a joint or a pit, high tone is low ground; leaves and sprays stand up instead.
pub fn relief(layer: usize, tone: &[u8]) -> Vec<u8> {
    let up = if layer == ws_types::Pattern::Leaves as usize || layer == LAYER_NEEDLES { 1.0 } else { -1.0 };
    let n = SIZE;
    let h = |x: usize, y: usize| tone[(y % n) * n + x % n] as f32 / 255.0 * up;
    // surroundings: a wrapped box blur, 9 texels a side, in two passes
    let mut row = vec![0.0f32; n * n];
    for y in 0..n { for x in 0..n { row[y * n + x] = (0..9).map(|k| h(x + n + k - 4, y)).sum::<f32>() / 9.0; } }
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n { for x in 0..n {
        let around = (0..9).map(|k| row[(y + n + k - 4) % n * n + x]).sum::<f32>() / 9.0;
        let (sx, sy) = ((h(x + 1, y) - h(x + n - 1, y)) * 0.5, (h(x, y + 1) - h(x, y + n - 1)) * 0.5);
        let o = (y * n + x) * 4;
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        out[o] = tone[y * n + x]; out[o + 1] = b(0.5 + sx * 3.0); out[o + 2] = b(0.5 + sy * 3.0); out[o + 3] = b(0.5 + (h(x, y) - around) * 0.9);
    } }
    out
}

/// The paint sheet, RGBA, 4 m a side, tiles: R short dabs like blades of grass, G broad flat strokes, B small round daubs, A dry
/// bristle marks. Every channel is a tone per stroke with crisp edges, mean about 0.5. Strokes are laid one over the other.
pub fn generate_paint() -> Vec<u8> {
    let n = PAINT_SIZE;
    // (strokes, half length, half width, main direction, spread, taper, seed), sizes in texels (256 to the metre)
    let kinds: [(u32, f32, f32, f32, f32, f32, u32); 4] = [(15_000, 26.0, 5.0, 1.57, 1.15, 1.0, 71), (2_400, 74.0, 17.0, 0.5, 0.75, 0.35, 72), (15_000, 10.0, 8.0, 0.0, 3.1, 0.2, 73), (5_200, 60.0, 3.2, 0.5, 0.35, 0.8, 74)];
    let mut planes: Vec<Vec<u8>> = Vec::with_capacity(4);
    std::thread::scope(|sc| {
        let hs: Vec<_> = kinds.iter().map(|&(count, len, wid, dir, spread, taper, seed)| sc.spawn(move || {
            let mut px = vec![128u8; n * n];
            for i in 0..count as i32 {
                let r = |k: i32| h01(i, k, seed);
                let (cx, cy) = (r(1) * n as f32, r(2) * n as f32);
                let (l, w) = (len * (0.65 + 0.7 * r(3)), wid * (0.7 + 0.6 * r(4)));
                let (sn, cs) = (dir + (r(5) - 0.5) * 2.0 * spread).sin_cos();
                let tone = 0.5 + (r(6) - 0.5) * 0.9;
                let curve = (r(7) - 0.5) * 0.5 / l;
                let ragged = r(8) * 100.0;
                let ext = l.max(w) as i32 + 2;
                for dy in -ext..=ext { for dx in -ext..=ext {
                    let a = dx as f32 * cs + dy as f32 * sn;
                    if a.abs() >= l { continue; }
                    let b = -(dx as f32) * sn + dy as f32 * cs + curve * a * a;
                    let t = a / l;
                    // thick where the brush lands, thinning to where it lifts
                    let half = w * (1.0 - t * t).sqrt() * (1.0 - taper * 0.75 * (t * 0.5 + 0.5));
                    if b.abs() >= half { continue; }
                    // bristles: the tone varies across the stroke and breaks up towards its end
                    let br = h01((b * 0.7 + ragged) as i32, i & 15, seed + 9) - 0.5;
                    if t > 0.45 && br > 0.62 - t * 0.5 { continue; }
                    let v = tone + br * 0.10 + 0.05 * (b / half);
                    let (x, y) = ((cx as i32 + dx).rem_euclid(n as i32) as usize, (cy as i32 + dy).rem_euclid(n as i32) as usize);
                    px[y * n + x] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                } }
            }
            px
        })).collect();
        for h in hs { planes.push(h.join().unwrap_or_else(|_| vec![128; n * n])); }
    });
    let mut out = vec![0u8; n * n * 4];
    for (i, p) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() { for c in 0..4 { p[c] = planes[c][i]; } }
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
    fn relief_points_away_from_a_joint_and_level_ground_is_level() {
        let flat = relief(3, &vec![90; SIZE * SIZE]);
        assert!(flat.chunks(4).all(|p| p[1] == 128 && p[2] == 128 && p[3] == 128));
        // one dark groove across: the ground falls towards it from both sides, and it lies low
        let mut t = vec![60u8; SIZE * SIZE];
        for x in 0..SIZE { t[100 * SIZE + x] = 250; }
        let r = relief(3, &t);
        let at = |y: usize, c: usize| r[(y * SIZE + 7) * 4 + c];
        assert!(at(99, 2) < 128 && at(101, 2) > 128 && at(100, 3) < 100 && at(50, 3) == 128);
    }
    #[test]
    fn paint_is_balanced_and_tiles() {
        let p = generate_paint();
        let n = PAINT_SIZE;
        for c in 0..4 {
            let mean = p.iter().skip(c).step_by(4).map(|&v| v as f64).sum::<f64>() / (n * n) as f64;
            assert!((110.0..146.0).contains(&mean), "channel {c} mean {mean}");
            let col = |x0: usize, x1: usize| (0..n).map(|y| (p[(y * n + x0) * 4 + c] as i32 - p[(y * n + x1) * 4 + c] as i32).abs()).sum::<i32>();
            assert!(col(0, n - 1) < col(300, 301) * 2 + 4000, "channel {c} seam");
        }
    }
    #[test]
    fn mip_chain_is_complete() {
        let m = mips(&vec![128u8; 64 * 64], 64, 1);
        assert_eq!(m.len(), 6);
        assert_eq!(m.last().unwrap(), &vec![128u8]);
    }
}
