//! Reference rasteriser for `DrawList`: every `Draw` variant, pixel by pixel, on the CPU.
//! This is the normative look of the materials (docs/build/ui-materials.md): the WGSL UI pass ports these functions.
//! It is also what `examples/shots.rs` uses to make pictures of every screen without the game.
//! Not fast and not meant to be: one closure call per covered pixel.
use crate::draw::*;
use ws_types::*;

pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<[f32; 3]> }
type M = [f32; 6];
/// Toward the light: upper left.
pub const LIGHT: [f32; 2] = [-0.53, -0.848];

// ---------- noise ----------
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B) ^ seed.wrapping_mul(0xC2B2_AE35); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; (h & 0xFF_FFFF) as f32 / 16_777_215.0 }
pub fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor()); let (fx, fy) = (x - ix, y - iy); let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy)); let (ix, iy) = (ix as i32, iy as i32);
    let (a, b, c, d) = (hash2(ix, iy, seed), hash2(ix + 1, iy, seed), hash2(ix, iy + 1, seed), hash2(ix + 1, iy + 1, seed));
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}
pub fn fbm(x: f32, y: f32, seed: u32) -> f32 { let (mut s, mut a, mut f) = (0.0, 0.5, 1.0); for i in 0..4 { s += a * vnoise(x * f, y * f, seed.wrapping_add(i * 131)); a *= 0.5; f *= 2.0; } s / 0.9375 }
/// Distance to the nearest cell point (cells of size 1).
pub fn cell(x: f32, y: f32, seed: u32) -> f32 { let (ix, iy) = (x.floor() as i32, y.floor() as i32); let mut best = 9.0f32; for j in -1..=1 { for i in -1..=1 { let (cx, cy) = (ix + i, iy + j); let (px, py) = (cx as f32 + hash2(cx, cy, seed), cy as f32 + hash2(cx, cy, seed ^ 0x5bd1)); best = best.min((px - x).hypot(py - y)); } } best }
fn sat(x: f32) -> f32 { x.clamp(0.0, 1.0) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = sat((x - a) / (b - a)); t * t * (3.0 - 2.0 * t) }
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0] }
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn mul3(a: [f32; 3], k: f32) -> [f32; 3] { [a[0] * k, a[1] * k, a[2] * k] }
fn col8(c: [u8; 4]) -> ([f32; 3], f32) { ([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0], c[3] as f32 / 255.0) }
pub fn sd_round_box(p: [f32; 2], h: [f32; 2], r: f32) -> f32 { let r = r.min(h[0]).min(h[1]); let (dx, dy) = (p[0].abs() - h[0] + r, p[1].abs() - h[1] + r); dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - r }
fn apply(m: &M, p: [f32; 2]) -> [f32; 2] { [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]] }
fn invert(m: &M) -> M { let det = m[0] * m[3] - m[1] * m[2]; let i = if det.abs() < 1e-9 { 0.0 } else { 1.0 / det }; [m[3] * i, -m[1] * i, -m[2] * i, m[0] * i, (m[2] * m[5] - m[3] * m[4]) * i, (m[1] * m[4] - m[0] * m[5]) * i] }

// ---------- materials ----------
/// The colour of a material at local point `p` (pt from the sheet's centre), before tint and light. `h` = half size.
pub fn albedo(stuff: Stuff, p: [f32; 2], h: [f32; 2], seed: u32) -> [f32; 3] {
    let (x, y) = (p[0] + (seed % 977) as f32 * 3.1, p[1] + (seed % 593) as f32 * 2.3);
    match stuff {
        Stuff::Paper => {
            let n = 0.5 * fbm(x * 0.9, y * 0.9, seed) + 0.5 * vnoise(x * 0.15, y * 2.2, seed ^ 7); let m = fbm(x * 0.03, y * 0.03, seed ^ 11);
            let mut c = mul3(hex(0xEFE6D2), 1.0 + 0.035 * (2.0 * n - 1.0)); c = mix3(c, hex(0xE6D8B8), 0.22 * sat(m * 1.6 - 0.5));
            if hash2((x * 0.7).floor() as i32, (y * 0.7).floor() as i32, seed) > 0.985 { c = mul3(c, 0.94); } c
        }
        Stuff::Leather => {
            let pore = cell(x * 0.55, y * 0.55, seed); let crease = (fbm(x * 0.05, y * 0.05, seed ^ 3) - 0.5).abs() * 2.0;
            let mut c = mul3(hex(0x5A2E22), (0.9 + 0.2 * crease) * if pore < 0.18 { 0.82 } else { 1.0 });
            let corner = ((h[0] - p[0].abs()).hypot(h[1] - p[1].abs()) / 14.0).min(1.0); let edge = ((h[0] - p[0].abs()).min(h[1] - p[1].abs()) / 3.0).min(1.0);
            let wear = (1.0 - corner).max(0.6 * (1.0 - edge)) * (0.35 + 0.65 * fbm(x * 0.2, y * 0.2, seed ^ 5)); c = mix3(c, hex(0x9A6A4E), 0.35 * sat(wear)); c
        }
        Stuff::Canvas => { let w = 0.5 + 0.5 * (std::f32::consts::PI * x / 0.8).sin() * (std::f32::consts::PI * y / 0.8).sin(); let s = vnoise(x * 0.08, y * 1.5, seed) + vnoise(x * 1.5, y * 0.08, seed ^ 9) - 1.0; mul3(hex(0xCDBE9C), (0.90 + 0.14 * w) * (1.0 + 0.05 * s)) }
        Stuff::Wood => {
            let g = fbm(x * 0.02, y * 0.6, seed); let ring = ((y + 8.0 * g) * 0.9).sin(); let plank = fbm(x * 0.006, y * 0.05, seed ^ 2) - 0.5;
            let tool = if ((x + y) / 9.0).fract().abs() < 0.06 { 0.98 } else { 1.0 }; mul3(hex(0xB58D5C), (0.92 + 0.08 * ring) * (1.0 + 0.10 * plank) * tool)
        }
        Stuff::Stone => { let l = fbm(x * 0.08, y * 0.08, seed) - 0.5; let sp = vnoise(x * 1.7, y * 1.7, seed ^ 4) - 0.5; let streak = if vnoise(x * 0.01, y * 0.9, seed ^ 6) > 0.86 { 1.06 } else { 1.0 }; mul3(hex(0x5B6166), (1.0 + 0.16 * l) * (1.0 + 0.10 * sp) * streak) }
        Stuff::Hide => { let b = fbm(x * 0.02, y * 0.02, seed); let e = sat(1.0 - (h[0] - p[0].abs()).min(h[1] - p[1].abs()) / 20.0); let mut c = mix3(hex(0xD9C49A), hex(0xC2A878), sat(b * 1.5 - 0.3)); c = mul3(c, (1.0 - 0.12 * e * e) * (1.0 + 0.03 * (vnoise(x * 2.0, y * 2.0, seed ^ 8) - 0.5))); c }
        Stuff::Brass => { let br = vnoise(x * 0.05, y * 3.0, seed) - 0.5; let band = smooth(0.2, -0.6, (p[0] / h[0].max(1.0) + p[1] / h[1].max(1.0)) * 0.5); mul3(hex(0xB8923A), (1.0 + 0.2 * br) * (0.92 + 0.3 * band)) }
        Stuff::Cloth => { let s = (std::f32::consts::PI * (p[0] / (2.0 * h[0].max(0.5)) + 0.5)).sin(); let rib = if (y / 0.8).fract() < 0.3 { 0.97 } else { 1.0 }; [(0.85 + 0.25 * s * s) * rib; 3] }
    }
}
fn bevel(stuff: Stuff) -> (f32, f32) { match stuff { Stuff::Paper => (0.7, 0.10), Stuff::Leather => (2.4, 0.30), Stuff::Canvas => (1.6, 0.16), Stuff::Wood => (1.6, 0.22), Stuff::Stone => (2.2, 0.28), Stuff::Hide => (1.0, 0.12), Stuff::Brass => (1.4, 0.50), Stuff::Cloth => (0.8, 0.14) } }
/// Which side of the box `q` is nearest: bit as in `sides`, and the coordinate along it.
fn side_of(q: [f32; 2], h: [f32; 2]) -> (u8, f32, f32) { let (dx, dy) = (h[0] - q[0].abs(), h[1] - q[1].abs()); if dx < dy { (if q[0] > 0.0 { SIDE_RIGHT } else { SIDE_LEFT }, q[1], dx) } else { (if q[1] > 0.0 { SIDE_BOTTOM } else { SIDE_TOP }, q[0], dy) } }
/// Signed distance to the sheet's outline: the plain rounded box `d0`, and with its edge treatment `d`.
pub fn sheet_shape(edge: Edge, q: [f32; 2], h: [f32; 2], radius: f32, sides: u8, seed: u32) -> (f32, f32) {
    let d0 = sd_round_box(q, h, radius); let (side, u, inside) = side_of(q, h);
    if sides & side == 0 { return (d0, d0); }
    let (x, y) = (q[0] + (seed % 811) as f32, q[1] + (seed % 389) as f32); let us = u + (seed % 677) as f32 + side as f32 * 37.0;
    let d = match edge {
        Edge::Straight | Edge::Stitched => d0,
        Edge::Deckle => d0 + 1.2 * (2.0 * fbm(x * 0.35, y * 0.35, seed) - 1.0),
        Edge::Torn => d0 + 2.6 * (2.0 * fbm(x * 0.22, y * 0.22, seed) - 1.0) + 0.8 * (2.0 * vnoise(x * 1.3, y * 1.3, seed ^ 1) - 1.0),
        Edge::Jagged => d0 + 4.5 * (2.0 * ((us * 0.09 + vnoise(us * 0.05, 0.0, seed)).fract() - 0.5).abs() - 0.5) + 1.5 * (2.0 * vnoise(us * 0.6, 0.0, seed ^ 2) - 1.0),
        Edge::Chipped => d0 + (12.0 * (vnoise(us * 0.11, 0.0, seed) - 0.62)).max(0.0),
        Edge::Notched => if side == SIDE_BOTTOM || q[1] > 0.0 { let depth = 1.2 * h[0]; let cut = q[1] - (h[1] - depth * (1.0 - q[0].abs() / h[0].max(0.01))); d0.max(cut / (1.0 + (depth / h[0].max(0.01)).powi(2)).sqrt()) } else { d0 },
        Edge::Dotted => { let uk = ((u / 5.0).floor() + 0.5) * 5.0; d0.max(1.7 - (u - uk).hypot(inside)) }
    };
    (d0, d)
}

// ---------- the rasteriser ----------
fn paint(fb: &mut Canvas, scale: f32, m: &M, clip: Rect, b: Rect, mut f: impl FnMut([f32; 2], f32) -> ([f32; 3], f32, bool)) {
    let cs = [apply(m, [b.x, b.y]), apply(m, [b.right(), b.y]), apply(m, [b.x, b.bottom()]), apply(m, [b.right(), b.bottom()])];
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN); for c in cs { x0 = x0.min(c[0]); y0 = y0.min(c[1]); x1 = x1.max(c[0]); y1 = y1.max(c[1]); }
    let (x0, y0) = ((x0.max(clip.x) * scale).floor().max(0.0), (y0.max(clip.y) * scale).floor().max(0.0)); let (x1, y1) = ((x1.min(clip.right()) * scale).ceil().min(fb.w as f32), (y1.min(clip.bottom()) * scale).ceil().min(fb.h as f32));
    if x1 <= x0 || y1 <= y0 { return; }
    let inv = invert(m); let k = scale * (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    for y in y0 as usize..y1 as usize { for x in x0 as usize..x1 as usize {
        let p = apply(&inv, [(x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale]); let (rgb, a, add) = f(p, k); if a <= 0.0 { continue; }
        let d = &mut fb.px[y * fb.w + x]; if add { for i in 0..3 { d[i] += rgb[i] * a; } } else { let a = a.min(1.0); for i in 0..3 { d[i] += (rgb[i] - d[i]) * a; } }
    } }
}
/// Source over a premultiplied accumulator.
fn over(acc: &mut ([f32; 3], f32), rgb: [f32; 3], a: f32) { let a = sat(a); for i in 0..3 { acc.0[i] = rgb[i] * a + acc.0[i] * (1.0 - a); } acc.1 = a + acc.1 * (1.0 - a); }

#[allow(clippy::too_many_arguments)]
fn sheet(fb: &mut Canvas, scale: f32, m: &M, r: Rect, rot: f32, radius: f32, stuff: Stuff, edge: Edge, sides: u8, seed: u32, tint: [u8; 4], lift: f32, thick: f32, curl: f32, clip: Rect) {
    let h = [r.w * 0.5, r.h * 0.5]; let c = r.center(); let (sn, cs) = rot.sin_cos(); let (tint, ta) = col8(tint); let (bw, gain) = bevel(stuff);
    let grow = lift * 2.5 + thick + 10.0; let reach = h[0].hypot(h[1]) + grow; let bounds = Rect::new(c[0] - reach, c[1] - reach, reach * 2.0, reach * 2.0);
    let fold_x = (hash2(seed as i32, 3, 17) - 0.5) * 0.6 * h[0]; let (bw, gain) = if edge == Edge::Chipped { (bw * 2.0, gain) } else { (bw, gain) };
    let light_stuff = matches!(stuff, Stuff::Paper | Stuff::Canvas | Stuff::Hide | Stuff::Cloth);
    paint(fb, scale, m, clip, bounds, |p, k| {
        let d = [p[0] - c[0], p[1] - c[1]]; let q = [d[0] * cs + d[1] * sn, -d[0] * sn + d[1] * cs];
        let mut acc = ([0.0; 3], 0.0);
        let corner = sat((q[0] / h[0].max(1.0) + q[1] / h[1].max(1.0) - (2.0 - 0.5 * curl)) / (0.5 * curl).max(0.01)) * if curl > 0.0 { 1.0 } else { 0.0 };
        if lift > 0.0 || thick > 0.0 {
            let l = lift + 4.0 * curl * corner; let so = [0.4 * l + 0.45 * thick, 0.8 * l + thick]; let (_, ds) = sheet_shape(edge, [q[0] - so[0], q[1] - so[1]], h, radius, sides, seed);
            let blur = 1.0 + 0.9 * l; let t = sat(0.5 - ds / (2.0 * blur)); over(&mut acc, hex(0x1A120A), t * t * (3.0 - 2.0 * t) * if lift > 6.0 { 0.4 } else { 0.3 });
        }
        if thick > 0.0 {
            let (_, dd) = sheet_shape(edge, [q[0] - 0.45 * thick, q[1] - thick], h, radius, sides, seed); let sa = sat(0.5 - dd * k);
            if sa > 0.0 { let base = mul3(albedo(stuff, q, h, seed), 1.0); let side = if stuff == Stuff::Paper { mul3(base, 0.86 * if ((q[1] - q[0] * 0.3) / 1.1).fract().abs() < 0.35 { 0.9 } else { 1.0 }) } else { mul3(base, 0.6) }; over(&mut acc, [side[0] * tint[0], side[1] * tint[1], side[2] * tint[2]], sa); }
        }
        let (d0, dd) = sheet_shape(edge, q, h, radius, sides, seed); let soft = if edge == Edge::Deckle { 1.0 + k } else { 1.0 }; let mut a = sat(0.5 - dd * k / soft);
        if a > 0.0 {
            let mut col = albedo(stuff, q, h, seed);
            if matches!(edge, Edge::Torn | Edge::Jagged) && sides & side_of(q, h).0 != 0 { col = mix3(col, hex(0xFBF7EC), 0.55 * sat(1.0 + dd / 2.2)); }
            if edge == Edge::Deckle { a *= sat(0.55 + (-dd / 1.5) + 0.6 * (vnoise(q[0] * 1.9, q[1] * 1.9, seed ^ 21) - 0.5)); }
            col = [col[0] * tint[0], col[1] * tint[1], col[2] * tint[2]];
            // light on the edge
            let e = 0.5; let gx = sd_round_box([q[0] + e, q[1]], h, radius) - sd_round_box([q[0] - e, q[1]], h, radius); let gy = sd_round_box([q[0], q[1] + e], h, radius) - sd_round_box([q[0], q[1] - e], h, radius); let gl = gx.hypot(gy).max(1e-4);
            let n = [(gx * cs - gy * sn) / gl, (gx * sn + gy * cs) / gl]; let kk = sat(1.0 + d0 / bw); col = mul3(col, 1.0 + gain * (n[0] * LIGHT[0] + n[1] * LIGHT[1]) * kk * kk);
            if curl > 0.0 { col = mul3(col, 1.0 + 0.06 * curl * (2.0 * fbm(q[0] * 0.012 + seed as f32 * 0.01, q[1] * 0.012, seed ^ 31) - 1.0)); col = mul3(col, 1.0 + 0.10 * curl * (corner * (1.0 - corner) * 4.0 - corner * corner * 0.6)); }
            if stuff == Stuff::Paper && h[0] > 40.0 { let fx = q[0] - fold_x; col = mul3(col, 1.0 - 0.022 * (-fx * fx / 3.0).exp() + 0.012 * (-(fx + 2.4) * (fx + 2.4) / 5.0).exp()); }
            if edge == Edge::Stitched {
                let st = |q: [f32; 2]| -> (f32, f32) { let (_, u, inside) = side_of(q, h); let t = (inside - 4.5) / 0.65; let dash = (u / 7.0).rem_euclid(1.0); (sat((1.0 - t.abs()) * 0.65 * k + 0.5) * sat((0.5 - (dash - 2.0 / 7.0).abs() * 7.0 / 4.0) * 4.0 * k / 2.0 + 0.5).min(1.0) * if dash < 4.0 / 7.0 { 1.0 } else { 0.0 }, t) };
                let (cov, t) = st(q); let (sh, _) = st([q[0] - 0.4, q[1] - 0.7]);
                if sh > cov { col = mul3(col, 1.0 - 0.3 * (sh - cov)); }
                if cov > 0.0 { let thread = if light_stuff { hex(0x6B5238) } else { hex(0xE9DFC8) }; let (side, _, _) = side_of(q, h); let nrm = match side { SIDE_TOP => [0.0, -1.0], SIDE_BOTTOM => [0.0, 1.0], SIDE_LEFT => [-1.0, 0.0], _ => [1.0, 0.0] }; let lit = -t * (nrm[0] * LIGHT[0] + nrm[1] * LIGHT[1]) * -1.0; col = mix3(col, mul3(thread, 1.0 + 0.22 * lit), cov); }
            }
            over(&mut acc, col, a);
        }
        if acc.1 <= 0.0 { return ([0.0; 3], 0.0, false); }
        (mul3(acc.0, 1.0 / acc.1), acc.1 * ta, false)
    });
}

/// Nearest point on the quadratic `a c b`: (distance, t, signed side, tangent). Flattened: 12 pieces are exact enough at UI sizes.
fn near_curve(p: [f32; 2], a: [f32; 2], c: [f32; 2], b: [f32; 2]) -> (f32, f32, f32, [f32; 2]) {
    let at = |t: f32| { let u = 1.0 - t; [u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]] };
    let n = 12; let mut best = (f32::MAX, 0.0, 0.0, [1.0, 0.0]); let mut p0 = a;
    for i in 1..=n { let t1 = i as f32 / n as f32; let p1 = at(t1); let (ex, ey) = (p1[0] - p0[0], p1[1] - p0[1]); let l2 = (ex * ex + ey * ey).max(1e-9); let s = sat(((p[0] - p0[0]) * ex + (p[1] - p0[1]) * ey) / l2);
        let (cx, cy) = (p0[0] + ex * s - p[0], p0[1] + ey * s - p[1]); let d = cx.hypot(cy); if d < best.0 { let l = l2.sqrt(); best = (d, (i as f32 - 1.0 + s) / n as f32, if ex * cy - ey * cx > 0.0 { -1.0 } else { 1.0 }, [ex / l, ey / l]); } p0 = p1; }
    best
}
#[allow(clippy::too_many_arguments)]
fn ink(fb: &mut Canvas, scale: f32, m: &M, a: [f32; 2], c: [f32; 2], b: [f32; 2], width: f32, color: [u8; 4], kind: InkKind, seed: u32, u0: f32, ends: u8, clip: Rect) {
    let (col, ca) = col8(color); let len = { let mut l = 0.0; let mut p0 = a; for i in 1..=8 { let t = i as f32 / 8.0; let u = 1.0 - t; let p1 = [u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]; l += (p1[0] - p0[0]).hypot(p1[1] - p0[1]); p0 = p1; } l };
    let wet = kind == InkKind::Wet; let pad = width * if wet { 3.0 } else { 1.2 } + 2.0; let drop = if wet { width * 11.0 } else { 0.0 };
    let (x0, x1) = (a[0].min(b[0]).min(c[0]) - pad, a[0].max(b[0]).max(c[0]) + pad); let (y0, y1) = (a[1].min(b[1]).min(c[1]) - pad, a[1].max(b[1]).max(c[1]) + pad + drop);
    let sf = (seed % 4099) as f32;
    paint(fb, scale, m, clip, Rect::new(x0, y0, x1 - x0, y1 - y0), |p, k| {
        let (dist, t, side, tan) = near_curve(p, a, c, b); let s = u0 + t * len; let mut wmul = 0.82 + 0.30 * vnoise(s * 0.18 + sf, 0.5, seed);
        let from_start = if ends & 1 != 0 { t * len } else { f32::MAX }; let from_end = if ends & 2 != 0 { (1.0 - t) * len } else { f32::MAX }; let near_end = from_start.min(from_end) < 1.5 * width;
        let mut alpha = ca; let mut rgb = col;
        match kind {
            InkKind::Ink | InkKind::Wet | InkKind::Gold => { alpha *= 0.86 + 0.14 * vnoise(s * 0.5 + sf, 1.5, seed); if near_end { wmul *= 1.15; alpha = (alpha * 1.1).min(1.0); } if kind == InkKind::Gold { let f = sat((vnoise(s * 0.9 + sf, 2.5, seed) - 0.6) / 0.4); rgb = mix3(rgb, [1.0, 0.97, 0.82], 0.45 * f); } }
            InkKind::Pencil => { wmul *= 0.8; alpha *= 0.55; }
            _ => {}
        }
        let w = 0.5 * width * wmul; let mut cov = sat(0.5 - (dist - w) * k);
        match kind {
            InkKind::Pencil => cov *= if vnoise(p[0] * 2.2 + sf, p[1] * 2.2, seed) > 0.35 { 1.0 } else { 0.25 },
            InkKind::Crayon => { let rough = 0.2 * width * (vnoise(p[0] * 0.9 + sf, p[1] * 0.9, seed ^ 5) - 0.5) * 2.0; cov = sat(0.5 - (dist - w - rough) * k) * smooth(0.25, 0.6, vnoise(p[0] * 1.4 + sf, p[1] * 1.4, seed)); }
            InkKind::Thread | InkKind::Stitch => {
                let n = [-tan[1] * side, tan[0] * side]; let across = sat(dist / w.max(0.01)); let lit = across * (n[0] * LIGHT[0] + n[1] * LIGHT[1]);
                let twist = ((s + side * dist) * std::f32::consts::TAU / (1.6 * width)).sin(); rgb = mul3(rgb, (1.0 + 0.25 * lit) * (1.0 + 0.12 * twist));
                let mut under = 0.0;
                if kind == InkKind::Stitch { let period = 5.4 * width; let ph = s.rem_euclid(period); let dash = 3.2 * width; let edge_d = (ph - dash * 0.5).abs() - (dash * 0.5 - w); let in_dash = if edge_d <= 0.0 { dist - w } else { edge_d.hypot(dist) - w }; cov = sat(0.5 - in_dash * k) * if ph < dash + w { 1.0 } else { 0.0 };
                    let hole = (ph.min((ph - dash).abs())).hypot(dist) - 0.45 * width; under = 0.5 * sat(0.5 - hole * k); }
                // a small shadow to the lower right
                let (d2, ..) = near_curve([p[0] - 0.4, p[1] - 0.7], a, c, b); let sh = 0.35 * sat(0.5 - (d2 - w) * k / 1.6) * if kind == InkKind::Stitch { 0.6 } else { 1.0 };
                let mut acc = ([0.0; 3], 0.0); over(&mut acc, [0.08, 0.05, 0.03], sh.max(under)); over(&mut acc, rgb, cov * alpha); if acc.1 <= 0.0 { return ([0.0; 3], 0.0, false); } return (mul3(acc.0, 1.0 / acc.1), acc.1, false);
            }
            InkKind::Carve => { let n = [-tan[1] * side, tan[0] * side]; let facing = n[0] * LIGHT[0] + n[1] * LIGHT[1]; let inner = sat(dist / w.max(0.01)); if facing > 0.0 { rgb = mul3(rgb, 1.0 - 0.2 * inner * facing); }
                let lip = sat(0.5 - ((dist - w - 0.3).abs() - 0.3) * k) * sat(-facing) * 0.3; if lip > cov * alpha { return ([1.0, 0.98, 0.92], lip * (1.0 - cov), false); } }
            InkKind::Wet => {
                let halo = 0.25 * ca * (1.0 - smooth(w, 2.5 * width * 0.5 + w, dist)); let mut run = 0.0;
                // runs: short lines straight down from seeded places on the stroke
                let cell_s = 6.0; let i0 = (u0 / cell_s).floor() as i32; let i1 = ((u0 + len) / cell_s).ceil() as i32;
                for i in i0..=i1 { if hash2(i, 7, seed) <= 0.8 { continue; } let sc = (i as f32 + 0.5) * cell_s; let tt = (sc - u0) / len.max(0.01); if !(0.0..=1.0).contains(&tt) { continue; } let u = 1.0 - tt; let o = [u * u * a[0] + 2.0 * u * tt * c[0] + tt * tt * b[0], u * u * a[1] + 2.0 * u * tt * c[1] + tt * tt * b[1]];
                    let l = width * (4.0 + 6.0 * hash2(i, 9, seed)); let dy = p[1] - o[1]; if dy < 0.0 || dy > l { continue; } let dx = (p[0] - o[0]).abs(); run = f32::max(run, sat(0.5 - (dx - 0.3 * width * (1.0 - dy / l).max(0.2)) * k) * (1.0 - dy / l) * 0.7 * ca); }
                let top = cov * alpha; return (rgb, top.max(halo).max(run), false);
            }
            _ => {}
        }
        (rgb, cov * alpha, false)
    });
}
fn blot(fb: &mut Canvas, scale: f32, m: &M, r: Rect, rot: f32, color: [u8; 4], soft: f32, seed: u32, add: bool, clip: Rect) {
    let h = [r.w * 0.5, r.h * 0.5]; let c = r.center(); let (sn, cs) = rot.sin_cos(); let (col, ca) = col8(color); let reach = h[0].max(h[1]) * 1.3 + 2.0;
    paint(fb, scale, m, clip, Rect::new(c[0] - reach, c[1] - reach, reach * 2.0, reach * 2.0), |p, _| {
        let d = [p[0] - c[0], p[1] - c[1]]; let q = [d[0] * cs + d[1] * sn, -d[0] * sn + d[1] * cs]; let mut e = (q[0] / h[0].max(0.01)).hypot(q[1] / h[1].max(0.01));
        let soft = soft.clamp(0.02, 1.0); e += 0.18 * (1.0 - 0.8 * soft) * (2.0 * fbm(q[0] * 0.08 + seed as f32 * 0.37, q[1] * 0.08, seed) - 1.0);
        let mut a = ca * (1.0 - smooth(1.0 - soft, 1.0, e)) * (0.85 + 0.3 * (fbm(q[0] * 0.2, q[1] * 0.2 + seed as f32 * 0.11, seed ^ 3) - 0.5) * 2.0 * 0.5);
        if soft < 0.3 && e > 0.92 - soft && e < 1.0 { a = (a * 1.2).max(ca * 0.2 * (1.0 - smooth(0.97, 1.0, e))); }
        (col, a, add)
    });
}
fn seal(fb: &mut Canvas, scale: f32, m: &M, c: [f32; 2], radius: f32, color: [u8; 4], seed: u32, press: f32, clip: Rect) {
    let (col, ca) = col8(color); let reach = radius * 1.35 + 3.0; let drips = [hash2(seed as i32, 1, 5) * std::f32::consts::TAU, hash2(seed as i32, 2, 5) * std::f32::consts::TAU];
    let outline = |q: [f32; 2]| -> f32 { let ang = q[1].atan2(q[0]); let mut r = radius * (1.0 + 0.08 * (2.0 * fbm(ang * 2.2 + seed as f32, 0.3, seed) - 1.0)); for d in drips { let da = ((ang - d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs(); r += 0.12 * radius * (1.0 - smooth(0.0, 0.45, da)); } q[0].hypot(q[1]) - r };
    let height = |q: [f32; 2]| -> f32 { let d = outline(q); if d > 0.0 { return 0.0; } let rr = q[0].hypot(q[1]) / radius; let rim = smooth(0.0, 0.14, -d / radius) * (1.0 - 0.75 * press * smooth(0.86, 0.66, rr)); let dome = (1.0 - rr * rr).max(0.0).sqrt() * 0.35 * (1.0 - press); rim + dome + 0.03 * fbm(q[0] * 0.7, q[1] * 0.7, seed ^ 9) };
    paint(fb, scale, m, clip, Rect::new(c[0] - reach, c[1] - reach, reach * 2.0, reach * 2.0 + 3.0), |p, k| {
        let q = [p[0] - c[0], p[1] - c[1]]; let d = outline(q); let cov = sat(0.5 - d * k); let mut acc = ([0.0; 3], 0.0);
        let ds = outline([q[0] - 0.8, q[1] - 1.5]); over(&mut acc, [0.1, 0.05, 0.03], 0.35 * sat(0.5 - ds / 3.0));
        if cov > 0.0 { let e = 0.6; let (hx, hy) = (height([q[0] + e, q[1]]) - height([q[0] - e, q[1]]), height([q[0], q[1] + e]) - height([q[0], q[1] - e])); let nl = -(hx * LIGHT[0] + hy * LIGHT[1]) * radius * 0.9;
            let mut rgb = mul3(col, (0.86 + 0.5 * nl).clamp(0.45, 1.5)); let spec = sat((nl - 0.55) * 3.0); rgb = mix3(rgb, [1.0, 0.95, 0.9], 0.5 * spec * spec); over(&mut acc, rgb, cov); }
        if acc.1 <= 0.0 { return ([0.0; 3], 0.0, false); } (mul3(acc.0, 1.0 / acc.1), acc.1 * ca, false)
    });
}
fn glyph(fb: &mut Canvas, scale: f32, m: &M, r: Rect, rot: f32, uv: [u16; 4], color: [u8; 4], atlas: &[u8], clip: Rect) {
    let (col, ca) = col8(color); let c = r.center(); let (sn, cs) = rot.sin_cos(); let reach = if rot == 0.0 { 0.0 } else { r.w.max(r.h) * 0.3 }; let (kx, ky) = (uv[2] as f32 / r.w.max(0.01), uv[3] as f32 / r.h.max(0.01));
    paint(fb, scale, m, clip, r.inset(-reach - 0.5), |p, _| {
        let d = [p[0] - c[0], p[1] - c[1]]; let q = [d[0] * cs + d[1] * sn + r.w * 0.5, -d[0] * sn + d[1] * cs + r.h * 0.5]; let (u, v) = (q[0] * kx - 0.5, q[1] * ky - 0.5);
        if u < -0.5 || v < -0.5 || u > uv[2] as f32 - 0.5 || v > uv[3] as f32 - 0.5 { return ([0.0; 3], 0.0, false); }
        let (ix, iy) = (u.floor(), v.floor()); let (fx, fy) = (u - ix, v - iy);
        let t = |i: f32, j: f32| -> f32 { let (a, b) = (ix + i, iy + j); if a < 0.0 || b < 0.0 || a >= uv[2] as f32 || b >= uv[3] as f32 { 0.0 } else { atlas[(uv[1] as usize + b as usize) * ATLAS + uv[0] as usize + a as usize] as f32 / 255.0 } };
        let cov = (t(0.0, 0.0) * (1.0 - fx) + t(1.0, 0.0) * fx) * (1.0 - fy) + (t(0.0, 1.0) * (1.0 - fx) + t(1.0, 1.0) * fx) * fy; (col, cov * ca, false)
    });
}
/// A stand-in for the pictures ws-render makes of things (`Draw::Icon`): flat gouache shapes from the registry's look.
fn thing_icon(fb: &mut Canvas, scale: f32, m: &M, r: Rect, thing: Thing, dim: bool, reg: &Registry, clip: Rect) {
    let look = reg.look(thing); let (base, acc) = (hex(look.base), hex(look.accent)); let top = if look.top != 0 { hex(look.top) } else { mix3(base, [1.0; 3], 0.18) }; let al = if dim { 0.35 } else { 1.0 }; let tool = thing.key.as_str().len().is_multiple_of(2);
    paint(fb, scale, m, clip, r, |p, k| {
        let (u, v) = ((p[0] - r.x) / r.w * 2.0 - 1.0, (p[1] - r.y) / r.h * 2.0 - 1.0); let aa = 2.0 / (r.w * k).max(1.0);
        let (col, cov) = match thing.kind {
            ThingKind::Block => { let ax = u.abs(); let inside = v > -0.92 + ax * 0.5 && v < 0.92 - ax * 0.5 && ax < 0.84; let c = if v < -0.02 - ax * 0.5 + 0.44 * 0.0 && v < 0.0 - ax * 0.5 + 0.0 { top } else if v < -ax * 0.5 + 0.0 { top } else if u < 0.0 { base } else { mix3(base, acc, 0.55) };
                let n = (hash2((u * 6.0).floor() as i32, (v * 6.0).floor() as i32, 3) - 0.5) * 0.05 * look.contrast as f32 / 50.0; ([c[0] + n, c[1] + n, c[2] + n], if inside { 1.0 } else { 0.0 }) }
            ThingKind::Creature => { let body = ((u / 0.78).powi(2) + ((v - 0.2) / 0.5).powi(2)).sqrt(); let head = ((u + 0.45) / 0.36).hypot((v + 0.3) / 0.36); let eye = (u + 0.56).hypot(v + 0.36) < 0.07; (if eye { [0.08; 3] } else if head < 1.0 { mix3(base, acc, 0.3) } else { base }, sat((1.0 - body.min(head)) / aa)) }
            ThingKind::Spell => { let d = (u.abs().powf(0.6) + v.abs().powf(0.6)).powf(1.0 / 0.6); (base, sat((0.85 - d) / aa)) }
            _ => { let kk = std::f32::consts::FRAC_1_SQRT_2; let (a, b) = ((u + v) * kk, (u - v) * kk); let d = (a.abs() - 0.78).max(0.0).hypot((b.abs() - 0.02).max(0.0)) - 0.2; let round = u.hypot(v) - 0.62;
                if tool { (if a > 0.25 { acc } else { base }, sat(-d / aa)) } else { (mix3(base, acc, sat((u - v) * 0.5 + 0.5) * 0.6), sat(-round / aa)) } }
        };
        (col, cov * al, false)
    });
}

/// Draw a whole list over `fb`. `blur` is the blurred, darkened copy of `fb` that `Glass` shows (quarter size); `atlas` the R8 glyph atlas.
pub fn render(fb: &mut Canvas, blur: &Canvas, list: &DrawList, atlas: &[u8], reg: &Registry) {
    let s = list.scale; let mut m: M = IDENTITY;
    for d in &list.items {
        match d {
            Draw::Transform { m: n } => m = *n,
            Draw::Box { r, radius, fill, fill2, border, border_w, clip } => { let h = [r.w * 0.5, r.h * 0.5]; let c = r.center(); let (f1, a1) = col8(*fill); let (f2, a2) = col8(*fill2); let (bc, ba) = col8(*border);
                paint(fb, s, &m, *clip, r.inset(-1.0), |p, k| { let dist = sd_round_box([p[0] - c[0], p[1] - c[1]], h, *radius); let outer = sat(0.5 - dist * k); if outer <= 0.0 { return ([0.0; 3], 0.0, false); }
                    let inner = if ba > 0.0 && *border_w > 0.0 { sat(0.5 - (dist + border_w) * k) } else { outer }; let t = sat((p[1] - r.y) / r.h.max(0.01)); let mut acc = ([0.0; 3], 0.0);
                    over(&mut acc, mix3(f1, f2, t), (a1 + (a2 - a1) * t) * inner); let mut top = ([0.0; 3], 0.0); over(&mut top, bc, ba * (outer - inner));
                    let a = top.1 + acc.1 * (1.0 - top.1); if a <= 0.0 { return ([0.0; 3], 0.0, false); } ([(top.0[0] + acc.0[0] * (1.0 - top.1)) / a, (top.0[1] + acc.0[1] * (1.0 - top.1)) / a, (top.0[2] + acc.0[2] * (1.0 - top.1)) / a], a, false) }); }
            Draw::Shadow { r, radius, blur: b, color, clip } => { let h = [r.w * 0.5, r.h * 0.5]; let c = r.center(); let (col, ca) = col8(*color); let b = b.max(0.5);
                paint(fb, s, &m, *clip, r.inset(-b * 2.0), |p, _| { let t = sat(0.5 - sd_round_box([p[0] - c[0], p[1] - c[1]], h, *radius) / (2.0 * b)); (col, ca * t * t * (3.0 - 2.0 * t), false) }); }
            Draw::Glass { r, radius, tint, clip } => { let h = [r.w * 0.5, r.h * 0.5]; let c = r.center(); let (tc, ta) = col8(*tint);
                paint(fb, s, &m, *clip, r.inset(-1.0), |p, k| { let cov = sat(0.5 - sd_round_box([p[0] - c[0], p[1] - c[1]], h, *radius) * k); if cov <= 0.0 { return ([0.0; 3], 0.0, false); }
                    let dp = apply(&m, p); let (bx, by) = ((dp[0] * s / 4.0 - 0.5).clamp(0.0, blur.w as f32 - 1.001), (dp[1] * s / 4.0 - 0.5).clamp(0.0, blur.h as f32 - 1.001)); let (ix, iy, fx, fy) = (bx as usize, by as usize, bx.fract(), by.fract());
                    let g = |i: usize, j: usize| blur.px[(iy + j).min(blur.h - 1) * blur.w + (ix + i).min(blur.w - 1)]; let under = mix3(mix3(g(0, 0), g(1, 0), fx), mix3(g(0, 1), g(1, 1), fx), fy); (mix3(under, tc, ta), cov, false) }); }
            Draw::Glyph { r, uv, color, clip } => glyph(fb, s, &m, *r, 0.0, *uv, *color, atlas, *clip),
            Draw::Mark { r, rot, uv, color, clip } => glyph(fb, s, &m, *r, *rot, *uv, *color, atlas, *clip),
            Draw::Icon { r, thing, dim, clip } => thing_icon(fb, s, &m, *r, *thing, *dim, reg, *clip),
            Draw::Image { r, id, radius, clip } => { let h = [r.w * 0.5, r.h * 0.5]; let c = r.center();
                paint(fb, s, &m, *clip, *r, |p, k| { let cov = sat(0.5 - sd_round_box([p[0] - c[0], p[1] - c[1]], h, *radius) * k); let (u, v) = ((p[0] - r.x) / r.w, (p[1] - r.y) / r.h); let hill = 0.6 + 0.08 * (u * 7.0 + *id as f32).sin(); (if v > hill { hex(0x6F9070) } else { mix3(hex(0x8FB6CF), hex(0xF1DDBB), v / hill) }, cov, false) }); }
            Draw::Person { r, look, clip, .. } => { let (cx, sx) = (r.x + r.w * 0.5, r.h.min(r.w * 2.0));
                paint(fb, s, &m, *clip, *r, |p, k| { let (u, v) = ((p[0] - cx) / sx, (p[1] - (r.y + r.h * 0.5)) / sx); let aa = 1.0 / (sx * k).max(1.0); let mut acc = ([0.0; 3], 0.0);
                    over(&mut acc, hex(look.bottom), sat(-sd_round_box([u, v - 0.23], [0.09, 0.13], 0.04) / aa)); over(&mut acc, hex(look.top), sat(-sd_round_box([u, v + 0.035], [0.11, 0.135], 0.05) / aa));
                    if v < -0.3 { over(&mut acc, hex(look.hair), sat(-(u.hypot(v + 0.3) - 0.09) / aa)); } over(&mut acc, hex(look.skin), sat(-(u.hypot(v + 0.27) - 0.085) / aa));
                    if acc.1 <= 0.0 { ([0.0; 3], 0.0, false) } else { (mul3(acc.0, 1.0 / acc.1), acc.1, false) } }); }
            Draw::Sheet { r, rot, radius, stuff, edge, sides, seed, tint, lift, thick, curl, clip } => sheet(fb, s, &m, *r, *rot, *radius, *stuff, *edge, *sides, *seed, *tint, *lift, *thick, *curl, *clip),
            Draw::Ink { a, c, b, width, color, kind, seed, u, ends, clip } => ink(fb, s, &m, *a, *c, *b, *width, *color, *kind, *seed, *u, *ends, *clip),
            Draw::Blot { r, rot, color, soft, seed, add, clip } => blot(fb, s, &m, *r, *rot, *color, *soft, *seed, *add, *clip),
            Draw::Seal { c, radius, color, seed, press, clip } => seal(fb, s, &m, *c, *radius, *color, *seed, *press, *clip),
            Draw::Vignette { r, color, inner, outer, clip } => { let (col, ca) = col8(*color); let c = r.center(); let h = [r.w * 0.5, r.h * 0.5];
                paint(fb, s, &m, *clip, *r, |p, _| (col, ca * smooth(*inner, *outer, ((p[0] - c[0]) / h[0].max(0.01)).hypot((p[1] - c[1]) / h[1].max(0.01))), false)); }
        }
    }
}
/// The quarter-size blurred copy `Glass` needs, with its sRGB-encoded luma held under 0.45.
pub fn blurred(src: &Canvas) -> Canvas {
    let (w, h) = ((src.w / 4).max(1), (src.h / 4).max(1)); let mut a = vec![[0.0f32; 3]; w * h];
    for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for j in 0..4 { for i in 0..4 { let p = src.px[((y * 4 + j).min(src.h - 1)) * src.w + (x * 4 + i).min(src.w - 1)]; for k in 0..3 { s[k] += p[k] / 16.0; } } } a[y * w + x] = s; } }
    let r = (w / 48).max(4) as i32;
    for _ in 0..3 {
        let mut b = a.clone();
        for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for i in -r..=r { let p = a[y * w + (x as i32 + i).clamp(0, w as i32 - 1) as usize]; for k in 0..3 { s[k] += p[k]; } } for k in 0..3 { b[y * w + x][k] = s[k] / (2 * r + 1) as f32; } } }
        for y in 0..h { for x in 0..w { let mut s = [0.0; 3]; for i in -r..=r { let p = b[(y as i32 + i).clamp(0, h as i32 - 1) as usize * w + x]; for k in 0..3 { s[k] += p[k]; } } for k in 0..3 { a[y * w + x][k] = s[k] / (2 * r + 1) as f32; } } }
    }
    for p in &mut a { let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]; if l > 0.45 { let k = 0.45 / l; for c in p.iter_mut() { *c *= k; } } }
    Canvas { w, h, px: a }
}
