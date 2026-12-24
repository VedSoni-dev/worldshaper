//! Deterministic noise. Only + - * / sqrt and floor are used, so results are bit-identical on every machine
//! (no sin, exp or powf: their last bit differs between libms). Coordinates are f64 so the far edge of the
//! world is as smooth as the origin; values are f32.

#[inline] pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
#[inline] pub fn clamp01(t: f32) -> f32 { t.clamp(0.0, 1.0) }
/// 0 at `a`, 1 at `b`, smooth between. Works with a > b (falling edge).
#[inline] pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 { let t = clamp01((x - a) / (b - a)); t * t * (3.0 - 2.0 * t) }
#[inline] fn fade(t: f32) -> f32 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }

/// Integer lattice hash.
#[inline] pub fn hash2(seed: u32, x: i32, z: i32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^ (h >> 15)
}
#[inline] pub fn hash3(seed: u32, x: i32, y: i32, z: i32) -> u32 { hash2(seed ^ (y as u32).wrapping_mul(0xC2B2_AE3D).rotate_left(13), x, z) }
/// 0..1 from a hash.
#[inline] pub fn unit(h: u32) -> f32 { (h >> 8) as f32 * (1.0 / 16_777_216.0) }
/// Fold a 64-bit world seed and a purpose into a noise seed.
#[inline] pub fn seed32(seed: u64, salt: u32) -> u32 { let h = ws_types::rng::hash2(seed, salt as u64); (h ^ (h >> 32)) as u32 }

const G2: [(f32, f32); 16] = [
    (1.0, 0.0), (0.923_879_5, 0.382_683_43), (0.707_106_77, 0.707_106_77), (0.382_683_43, 0.923_879_5),
    (0.0, 1.0), (-0.382_683_43, 0.923_879_5), (-0.707_106_77, 0.707_106_77), (-0.923_879_5, 0.382_683_43),
    (-1.0, 0.0), (-0.923_879_5, -0.382_683_43), (-0.707_106_77, -0.707_106_77), (-0.382_683_43, -0.923_879_5),
    (0.0, -1.0), (0.382_683_43, -0.923_879_5), (0.707_106_77, -0.707_106_77), (0.923_879_5, -0.382_683_43),
];
#[inline] fn g2(h: u32, x: f32, z: f32) -> f32 { let g = G2[(h >> 28) as usize]; g.0 * x + g.1 * z }

/// Gradient noise, about -1..1 (rarely beyond 0.9), 0 on average.
#[inline] pub fn noise2(seed: u32, x: f64, z: f64) -> f32 {
    let (xf, zf) = (x.floor(), z.floor());
    let (xi, zi) = (xf as i64 as i32, zf as i64 as i32);
    let (fx, fz) = ((x - xf) as f32, (z - zf) as f32);
    let (u, v) = (fade(fx), fade(fz));
    let a = g2(hash2(seed, xi, zi), fx, fz);
    let b = g2(hash2(seed, xi.wrapping_add(1), zi), fx - 1.0, fz);
    let c = g2(hash2(seed, xi, zi.wrapping_add(1)), fx, fz - 1.0);
    let d = g2(hash2(seed, xi.wrapping_add(1), zi.wrapping_add(1)), fx - 1.0, fz - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * 1.414
}
/// Sum of octaves, -1..1. Each octave is shifted so that no position is special.
#[inline] pub fn fbm2(seed: u32, x: f64, z: f64, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0f32, 1.0f32, 0.0f32, 1.0f64);
    for o in 0..octaves {
        let s = seed.wrapping_add(o.wrapping_mul(0x632B_E5AB));
        sum += amp * noise2(s, x * f + 17.31 + o as f64 * 5.77, z * f - 41.73 + o as f64 * 9.13);
        norm += amp; amp *= 0.5; f *= 2.0;
    }
    sum / norm
}
/// Ridged multifractal, 0..1: sharp crests, smooth valleys. Good for mountain ranges.
#[inline] pub fn ridged2(seed: u32, x: f64, z: f64, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f, mut w) = (0.0f32, 1.0f32, 0.0f32, 1.0f64, 1.0f32);
    for o in 0..octaves {
        let s = seed.wrapping_add(o.wrapping_mul(0x632B_E5AB));
        let n = 1.0 - noise2(s, x * f + 3.7 + o as f64 * 11.1, z * f + 91.3 - o as f64 * 7.9).abs().min(1.0);
        let n = n * n * w;
        sum += n * amp; norm += amp;
        w = clamp01(n * 1.6); amp *= 0.5; f *= 2.07;
    }
    sum / norm
}
/// Smooth value noise along one axis, 0..1.
#[inline] pub fn value1(seed: u32, x: f32) -> f32 {
    let xf = x.floor(); let i = xf as i32; let t = x - xf; let t = t * t * (3.0 - 2.0 * t);
    lerp(unit(hash2(seed, i, 0)), unit(hash2(seed, i.wrapping_add(1), 0)), t)
}

#[inline] fn g3(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h >> 28 {
        0 => x + y, 1 => -x + y, 2 => x - y, 3 => -x - y, 4 => x + z, 5 => -x + z, 6 => x - z, 7 => -x - z,
        8 => y + z, 9 => -y + z, 10 => y - z, 11 => -y - z, 12 => x + y, 13 => -x + y, 14 => -y + z, _ => -y - z,
    }
}
/// 3D gradient noise, about -1..1. For caves and anything else with real volume.
#[inline] pub fn noise3(seed: u32, x: f64, y: f64, z: f64) -> f32 {
    let (xf, yf, zf) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (xf as i64 as i32, yf as i64 as i32, zf as i64 as i32);
    let (fx, fy, fz) = ((x - xf) as f32, (y - yf) as f32, (z - zf) as f32);
    let (u, v, w) = (fade(fx), fade(fy), fade(fz));
    let (x1, y1, z1) = (xi.wrapping_add(1), yi.wrapping_add(1), zi.wrapping_add(1));
    let a = lerp(g3(hash3(seed, xi, yi, zi), fx, fy, fz), g3(hash3(seed, x1, yi, zi), fx - 1.0, fy, fz), u);
    let b = lerp(g3(hash3(seed, xi, y1, zi), fx, fy - 1.0, fz), g3(hash3(seed, x1, y1, zi), fx - 1.0, fy - 1.0, fz), u);
    let c = lerp(g3(hash3(seed, xi, yi, z1), fx, fy, fz - 1.0), g3(hash3(seed, x1, yi, z1), fx - 1.0, fy, fz - 1.0), u);
    let d = lerp(g3(hash3(seed, xi, y1, z1), fx, fy - 1.0, fz - 1.0), g3(hash3(seed, x1, y1, z1), fx - 1.0, fy - 1.0, fz - 1.0), u);
    lerp(lerp(a, b, v), lerp(c, d, v), w)
}
#[inline] pub fn fbm3(seed: u32, x: f64, y: f64, z: f64, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0f32, 1.0f32, 0.0f32, 1.0f64);
    for o in 0..octaves {
        let s = seed.wrapping_add(o.wrapping_mul(0x632B_E5AB));
        sum += amp * noise3(s, x * f + 7.1 + o as f64 * 3.3, y * f + 13.7, z * f - 29.9 + o as f64 * 6.1);
        norm += amp; amp *= 0.5; f *= 2.0;
    }
    sum / norm
}
/// Piecewise-linear curve through points sorted by x; flat outside.
#[inline] pub fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    if x <= points[0].0 { return points[0].1; }
    for w in points.windows(2) { if x <= w[1].0 { return lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0)); } }
    points[points.len() - 1].1
}
