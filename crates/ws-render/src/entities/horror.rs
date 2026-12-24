//! The frightening versions of the stranger plans: what a body looks like when nothing about it means well. `body::creature`
//! picks them for species with Dread or a temper, or with a body that says so (bones, twitch, a wide mouth, no eyes).
//! Rules of this file: nothing symmetrical, nothing round, no smile and no blush; it holds perfectly still and then it has
//! moved; the face is the last thing you make out. No blood, no wounds.
use super::body::*;
use super::monsters::{chain, down};
use super::*;
use std::f32::consts::{PI, TAU};

const VOID: u32 = 0x07060A; const TOOTH: u32 = 0xD9CFB2;
#[inline] fn mixf(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// -1..1, held dead still and then somewhere else within a tenth of a second. `rate` = moves a second.
pub fn held(p: &Pose, salt: u32, rate: f32) -> f32 {
    let x = p.t * rate + hash01(p.seed ^ salt) * 7.0; let c = x.floor(); let u = ((x - c) / (rate * 0.1)).min(1.0); let u = u * u * (3.0 - 2.0 * u);
    let h = |c: f32| hash01((c as i32 as u32).wrapping_mul(0x9E37) ^ salt ^ p.seed) * 2.0 - 1.0; mixf(h(c - 1.0), h(c), u)
}
/// A shiver that comes over it now and then and is gone.
fn shiver(p: &Pose, salt: u32) -> f32 { let c = (p.t * 0.8) as u32; if hash01(c ^ p.seed ^ salt) > 0.8 { (p.t * 71.0).sin() * 0.02 } else { 0.0 } }
fn rate(d: &BodyDef) -> f32 { 0.22 + d.twitch as f32 * 0.018 }
/// How much pale things give back of what light there is: nothing up close, enough at twenty metres of dark and fog for a shape.
fn glim(b: &Builder) -> u8 { (b.shine * ((b.root.t.length() - 7.0) / 11.0).clamp(0.0, 1.0) * 34.0) as u8 }
/// One number per species, so that its deformities are always the same ones.
fn kind(d: &BodyDef) -> u32 { hash(u32::from_le_bytes([d.leg_pct, d.arm_pct, d.head_pct, d.girth_pct]) ^ ((d.eyes as u32) << 3) ^ ((d.veil as u32) << 11) ^ d.plan as u32) }

/// Eyes that are wrong: pinpricks at the bottom of holes, one bigger than the other, too far apart, or only one of the two at home.
pub fn eyes(b: &mut Builder, d: &BodyDef, pal: &Pal, y: f32, z: f32, gap: f32, r: f32) {
    b.face = Some((b.frame(), [y, z, gap, r])); let k = kind(d);
    let shine = if d.glow_eyes { 1.0 } else { b.shine }; let light = if d.glow_eyes { mix(pal.glow_col, 0xFFF3D0, 0.5) } else { 0xE6E0CC }; let em = if d.glow_eyes { 210 } else { (18.0 + 120.0 * shine) as u8 };
    if b.lod >= 1 { if d.eyes == 0 || shine < 0.3 { return; } for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() { if d.eyes == 1 && i == 1 { break; } let x = if d.eyes == 1 { 0.0 } else { s * gap * 1.2 }; b.put(bx([x, y + s * r * 0.25, z + 0.01], [r * 0.55, r * 0.55, 0.02], light).r(1.0).em(em).fl(F_NO_SHADOW)); } return; }
    let hole = |b: &mut Builder, x: f32, y: f32, w: f32, h: f32, dark: u32| b.put(dc([x, y, z], w, h, SH_DISC, dark));
    // a pinprick never gets smaller than the eye can catch: far off, two points are all there is
    let least = b.root.t.length() * 0.0013 / (b.scl.x * b.frame().s).max(0.05); let pin = |b: &mut Builder, x: f32, y: f32, s: f32| { let s = s.max(least.min(r * 0.8)); b.put(dc([x, y, z + 0.0016], s, s, SH_DISC, light).em(em)); };
    if d.eyes == 0 { for s in [-1.0f32, 1.0] { hole(b, s * gap, y - r * 0.1 * s, r * 1.1, r * 1.5, darken(pal.body, 0.42)); } return; } // skin where eyes should be
    if d.eyes == 1 { hole(b, 0.0, y, r * 1.9, r * 2.2, VOID); pin(b, r * 0.2, y - r * 0.2, r * 0.3); return; }
    let beast = matches!(d.plan, BodyPlan::Dragon | BodyPlan::Quadruped | BodyPlan::Bird | BodyPlan::Blob | BodyPlan::Golem | BodyPlan::Giant); let r = if beast { r * 0.6 } else { r }; let style = if beast { 0 } else { k % 4 }; let gx = gap * [1.15, 1.0, 1.55, 1.1][style as usize];
    match style {
        1 => { hole(b, -gx, y + r * 0.15, r * 1.5, r * 1.75, VOID); b.put(dc([-gx, y + r * 0.15, z + 0.001], r * 1.12, r * 1.25, SH_DISC, mix(0xCFC8B4, pal.body, 0.2)).em((shine * 26.0) as u8)); b.put(dc([-gx + r * 0.3, y - r * 0.1, z + 0.002], r * 0.17, r * 0.17, SH_DISC, VOID)); hole(b, gx, y - r * 0.35, r * 0.7, r * 0.8, VOID); pin(b, gx, y - r * 0.35, r * 0.18); }
        2 => for s in [-1.0f32, 1.0] { hole(b, s * gx, y + s * r * 0.3, r * 0.75, r * 1.0, VOID); pin(b, s * gx - s * r * 0.15, y + s * r * 0.3, r * 0.2); },
        3 => { hole(b, -gx, y, r * 1.35, r * 1.9, VOID); hole(b, gx, y + r * 0.2, r * 1.2, r * 1.5, VOID); pin(b, gx, y + r * 0.05, r * 0.24); }
        _ => for s in [-1.0f32, 1.0] { hole(b, s * gx, y - s * r * 0.15, r * 1.3, r * 1.65, VOID); pin(b, s * gx - s * r * 0.2, y - r * 0.3, r * 0.2); },
    }
    for i in 2..d.eyes.min(8) as u32 { let (hx, hy) = (hash01(k ^ (i * 7)) * 2.0 - 1.0, hash01(k ^ (i * 13))); let s = r * (0.28 + 0.4 * hash01(k ^ (i * 29))); let (x, yy) = (hx * gap * 1.9, y + r * (1.5 + 2.0 * hy)); hole(b, x, yy, s * 1.4, s * 1.6, VOID); pin(b, x, yy, s * 0.42); }
}

/// Mouths by `BodyDef::mouth`: 0 none, 1 a small round hole, 2 a crooked slit that goes on too long, 3 a grin that reaches round
/// the head, 4 the face opens down the middle, 5 elsewhere (`maw`). `c` = middle, `w` = what a normal mouth would be.
pub fn mouth(b: &mut Builder, kind: u8, f: &Face, c: [f32; 3], w: f32) {
    let gape = f.open.clamp(0.0, 1.0);
    match kind {
        1 => b.put(dc(c, w * (0.42 + 0.3 * gape), w * (0.55 + 0.9 * gape), SH_DISC, VOID)),
        2 => { for i in 0..5 { let k = i as f32 / 2.0 - 1.0; b.put(bx([c[0] + k * w * 1.55, c[1] + w * (0.1 * k + 0.12 * (k * 5.0).sin()) - gape * w * 0.3 * (1.0 - k * k), c[2] - k * k * w * 0.35], [w * 0.95, w * (0.12 + 0.9 * gape * (1.0 - k * k)), 0.012], VOID).r(0.8).rot(ry(k * 0.5)).fl(F_NO_SHADOW)); } }
        3 => { let n = 13; for i in 0..n { let k = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0; let a = k.abs(); let g = w * (0.62 + 0.9 * gape) * (1.0 - 0.72 * a * a); let at = v3(c[0] + k * w * 2.9, c[1] + a.powf(1.7) * w * 1.7 - gape * w * 0.4, c[2] - a.powf(2.4) * w * 1.6 + 0.004);
            b.at(at, ry(k * 1.05) * rz(k * 0.75), |b| { b.put(bx([0.0, 0.0, 0.0], [w * 0.56, g, 0.016], VOID).r(0.4).fl(F_NO_SHADOW)); let h = hash01(i * 31 + 7); let em = (b.shine * 34.0) as u8;
                b.put(bx([w * 0.04 * (h - 0.5), g * 0.27, 0.01], [w * (0.24 + 0.12 * h), g * (0.42 + 0.3 * h), 0.02], darken(TOOTH, 0.25 * h)).r(0.3).tp(2.6, AX_Y).rot(rz((h - 0.5) * 0.3)).em(em)); b.put(bx([w * 0.1 * (0.5 - h), -g * 0.27, 0.009], [w * (0.36 - 0.12 * h), g * (0.62 - 0.26 * h), 0.02], darken(TOOTH, 0.1 + 0.2 * h)).r(0.3).tp(0.38, AX_Y).rot(rz((0.5 - h) * 0.35)).em(em)); }); } }
        4 => { let n = 8; for i in 0..n { let k = (i as f32 + 0.5) / n as f32; let y = c[1] - w * 0.7 + k * w * 6.2; let g = w * (0.5 + 1.1 * gape) * (0.35 + (k * PI).sin()); let h = hash01(i * 17 + 3); let em = (b.shine * 30.0) as u8;
            b.put(bx([c[0] + w * 0.08 * (k * 9.0).sin(), y, c[2] + 0.004], [g, w * 0.86, 0.016], VOID).r(0.4).fl(F_NO_SHADOW));
            for s in [-1.0f32, 1.0] { b.put(bx([c[0] + s * g * 0.42, y + w * 0.2 * s * h, c[2] + 0.012], [g * (0.4 + 0.2 * h), w * 0.24, 0.02], darken(TOOTH, 0.25 * h)).r(0.3).tp(0.2, AX_X).rot(if s > 0.0 { ry(PI) } else { Quat::IDENTITY }).em(em)); } } }
        _ => {}
    }
}
/// A mouth where there should be a stomach: a dark hole with teeth all the way round, breathing.
fn maw(b: &mut Builder, r: f32, p: &Pose) {
    let o = 0.75 + 0.12 * (p.t * 0.9).sin() + 0.5 * p.mv.wind.max(p.strike()); b.put(bx([0.0, 0.0, 0.0], [r * 1.6, r * 2.1 * o, r * 0.3], VOID).r(1.0));
    for i in 0..12u32 { let a = i as f32 / 12.0 * TAU; let h = hash01(i * 11 + 2); b.at(v3(a.sin() * r * 0.78, a.cos() * r * 1.02 * o, r * 0.12), rz(-a), |b| b.put(bx([0.0, -r * 0.22, 0.0], [r * (0.16 + 0.1 * h), r * (0.45 + 0.35 * h), r * 0.12], darken(TOOTH, 0.3 * h)).r(0.3).tp(2.8, AX_Y).em((b.shine * 22.0) as u8))); }
}
/// Hanging rags: strips of cloth, skin or weed of no two lengths.
fn rags(b: &mut Builder, p: &Pose, n: u32, len: f32, w: f32, col: u32, salt: u32, place: &dyn Fn(f32) -> (Vec3, f32)) {
    for i in 0..n { let h = hash01(i * 37 + salt); let (at, yaw) = place(i as f32 / n as f32); let l = len * (0.45 + 0.85 * h); let c = darken(col, 0.3 * hash01(i * 5 + salt));
        b.at(at, ry(yaw), |b| chain(b, 0, 3, l / 3.0, w * (0.7 + 0.6 * h), w * 0.16, &|_| bx([0.0; 3], [0.1; 3], c).r(0.3), &|k| rx(-0.05 + 0.05 * (p.t * 0.8 + i as f32 * 1.9 - k as f32 * 0.8).sin() + 0.22 * p.stride) * rz(0.04 * (p.t * 0.6 + i as f32).cos()))); }
}
/// A hand of long fingers at the end of the current frame, hanging down.
fn fingers(b: &mut Builder, n: u32, len: f32, th: f32, spread: f32, curl: f32, col: u32) {
    for i in 0..n { let k = if n > 1 { i as f32 / (n - 1) as f32 * 2.0 - 1.0 } else { 0.0 }; let l = len * (1.0 - 0.22 * k * k) * (0.9 + 0.25 * hash01(i * 3 + 1));
        b.at(v3(k * th * 1.6, 0.0, 0.0), rz(k * spread) * rx(-0.12), |b| { b.put(bx([0.0, -l * 0.25, 0.0], [th * 0.62, l * 0.54, th * 0.62], col).r(0.5)); b.at(v3(0.0, -l * 0.5, 0.0), rx(-curl), |b| b.put(bx([0.0, -l * 0.25, 0.0], [th * 0.5, l * 0.54, th * 0.5], col).r(0.4).tp(2.6, AX_Y))); }); }
}
/// Upper arm, forearm, hand. The elbow is too low and the hand is too long.
fn arm(b: &mut Builder, at: Vec3, side: f32, len: f32, th: f32, swing: f32, bend: f32, spread: f32, col: u32, hand: u32) {
    // however long it is, the hand trails on the ground and not under it
    let x = b.frame(); let high = (x.t + x.q * (at * x.s)).y / x.s; let len = len.min(((high - 0.03) / 1.2).max(0.6));
    b.at(at, rz(side * spread) * rx(-swing), |b| { b.put(bx([0.0, -len * 0.26, 0.0], [th, len * 0.56, th], col).r(0.4).tp(1.15, AX_Y)); b.put(bx([0.0, -len * 0.52, 0.0], [th * 1.3, th * 1.5, th * 1.3], col).r(0.7));
        b.at(v3(0.0, -len * 0.52, 0.0), rx(-bend), |b| { b.put(bx([0.0, -len * 0.23, 0.0], [th * 0.78, len * 0.48, th * 0.78], col).r(0.4)); b.at(v3(0.0, -len * 0.46, 0.0), rx(bend * 0.5), |b| fingers(b, 4, len * 0.3, th * 0.62, 0.13, 0.25, hand)); }); });
}
/// Leg that bends at a knee and again at a long ankle, always a little.
fn shank(b: &mut Builder, at: Vec3, len: f32, th: f32, swing: f32, knee: f32, splay: f32, col: u32) {
    b.at(at, rz(splay) * rx(swing - 0.2), |b| { b.put(bx([0.0, -len * 0.25, 0.0], [th, len * 0.54, th], col).r(0.4).tp(1.3, AX_Y)); b.at(v3(0.0, -len * 0.5, 0.0), rx(0.42 + knee), |b| { b.put(bx([0.0, -len * 0.25, 0.0], [th * 0.72, len * 0.54, th * 0.72], col).r(0.4)); b.at(v3(0.0, -len * 0.5, 0.0), rx(-0.22 - knee * 0.6), |b| b.put(bx([0.0, -th * 0.1, th * 0.9], [th * 0.9, th * 0.5, th * 3.0], col).r(0.4).tp(0.6, AX_Z))); }); });
}
/// The head they share: long, hollow in the cheek, the crown a little crushed. Neck at the origin, face toward +Z.
fn head(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, hs: f32) {
    let f = face(p); let k = kind(d); let lop = (hash01(k ^ 77) - 0.5) * 0.12; let split = d.mouth == 4;
    b.put(pal.skin(bx([lop * hs, hs * 0.72, -hs * 0.04], [hs * 0.76, hs * 0.66, hs * 0.84], pal.body).r(0.9))); b.put(pal.skin(bx([0.0, hs * 0.3, hs * 0.06], [hs * 0.6, hs * 0.86, hs * 0.66], pal.body).r(0.7).tp(1.42, AX_Y)));
    b.put(pal.skin(bx([0.0, hs * 0.78, hs * 0.25], [hs * 0.66, hs * 0.16, hs * 0.32], pal.top).r(0.8).rot(rz(lop * 1.5)))); // brow that shades the eyes
    for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.17, hs * 0.26, hs * 0.392], hs * 0.07, hs * 0.17, SH_DISC, darken(pal.body, 0.38))); }
    if !split { eyes(b, d, pal, hs * 0.56, hs * 0.424, hs * 0.18, hs * 0.1); } else { eyes(b, d, pal, hs * 0.6, hs * 0.424, hs * 0.25, hs * 0.075); }
    if d.mouth != 5 { mouth(b, d.mouth, &f, [0.0, hs * 0.1, hs * if d.mouth == 3 { 0.41 } else { 0.4 }], hs * 0.13); }
    horns(b, d, pal, hs, hs * 0.95);
}
/// Neck that comes forward and down out of the shoulders, with the head hung from it and turned up to look.
fn hung_head(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, len: f32, hs: f32, lean: f32) {
    let rt = rate(d); let tilt = held(p, 11, rt) * 0.75 + shiver(p, 5); let yaw = p.head_yaw + held(p, 23, rt * 0.7) * 0.2; let drop = 0.95;
    fn seg(b: &mut Builder, i: u32, n: u32, len: f32, w: f32, bend: f32, pal: &Pal, end: &mut dyn FnMut(&mut Builder)) { b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, len, 0.0) }, rx(bend), |b| if i < n { b.put(pal.skin(bx([0.0, len * 0.5, 0.0], [w, len * 1.25, w], if i.is_multiple_of(2) { pal.body } else { pal.top }).r(0.7))); seg(b, i + 1, n, len, w * 0.94, bend, pal, end); } else { end(b); }); }
    seg(b, 0, 3, len / 3.0, hs * 0.27, drop / 4.0, pal, &mut |b| b.at(v3(0.0, -hs * 0.12, 0.0), rx(-drop - lean - p.head_pitch) * ry(yaw) * rz(tilt), |b| head(b, d, pal, p, hs)));
}

/// Too tall, and folded over so as not to look it. The hands reach the ground first.
pub fn stalker(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, hd, g, ak) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.head_pct), pc(d.girth_pct), if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }); let dn = down(p); let st = p.strike().max(p.mv.wind); let leg_l = 1.0 * lg; let hip = leg_l * 0.93 * (1.0 - 0.75 * dn) + (p.phase * 2.0).sin().abs() * 0.03 * p.stride;
    for s in [-1.0f32, 1.0] { let ph = p.phase + if s > 0.0 { PI } else { 0.0 }; shank(b, v3(s * 0.085 * g, hip, 0.0), leg_l, 0.06 * g, ph.sin() * 0.5 * p.stride, ph.cos().max(0.0) * 0.5 * p.stride + 0.9 * dn, s * 0.05, pal.body); }
    let bend = 0.2 + 0.1 * p.stride + 0.12 * dn; let sway = held(p, 3, rate(d) * 0.6) * 0.05;
    b.at(v3(0.0, hip, 0.0), rx(0.1) * rz(sway), |b| {
        b.put(pal.skin(bx([0.0, 0.02, 0.0], [0.19 * g, 0.12, 0.12 * g], pal.body).r(0.6)));
        fn back(b: &mut Builder, i: u32, bend: f32, g: f32, pal: &Pal, end: &mut dyn FnMut(&mut Builder)) { b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, 0.17, 0.0) }, rx(bend * (0.5 + 0.35 * i as f32)), |b| if i < 4 { let w = [0.12, 0.15, 0.22, 0.27][i as usize] * g; b.put(pal.skin(bx([0.0, 0.09, 0.0], [w, 0.2, w * 0.66], if i.is_multiple_of(2) { pal.body } else { pal.top }).r(0.7))); b.put(bx([0.0, 0.09, -w * 0.36], [0.03, 0.07, 0.05], darken(pal.top, 0.2)).r(0.4)); // the spine shows
            if i > 1 { for s in [-1.0f32, 1.0] { b.put(bx([s * w * 0.27, 0.06 + 0.01 * s, w * 0.33], [w * 0.4, 0.016, 0.014], darken(pal.body, 0.35)).r(0.5).rot(rz(-s * 0.35)).det()); } } back(b, i + 1, bend, g, pal, end); } else { end(b); }); }
        back(b, 0, bend, g, pal, &mut |b| {
            let lean = 0.1 + bend * 4.6; // everything hung from here is turned back upright
            b.put(pal.skin(bx([0.0, 0.0, -0.01], [0.42 * g, 0.075, 0.1 * g], pal.top).r(0.7).rot(rz(0.1))));
            for s in [-1.0f32, 1.0] { let len = 1.18 * ak * if s > 0.0 { 1.12 } else { 0.96 }; let ph = p.phase + if s > 0.0 { 0.0 } else { PI }; let sw = 0.1 + 0.25 * ph.sin() * p.stride + held(p, 40 + s as i32 as u32, rate(d) * 0.5) * 0.12 + st * if s > 0.0 { 1.5 } else { 0.9 };
                b.at(v3(s * 0.21 * g, 0.021 * s, 0.0), rx(-lean), |b| { arm(b, Vec3::ZERO, s, len, 0.052, sw, 0.12 + 0.5 * st, 0.05 + 0.25 * st, pal.body, darken(pal.body, 0.15)); }); }
            b.at(Vec3::ZERO, rx(-lean), |b| rags(b, p, if d.veil > 0 { 5 + d.veil as u32 / 10 } else { 4 }, 0.55 + 0.6 * pc(d.veil), 0.075, darken(pal.top, 0.1), 7, &|k| { let a = (k - 0.5) * 1.5 + PI; (v3(a.sin() * 0.2 * g, 0.02, a.cos() * 0.08), a) }));
            b.at(v3(0.0, 0.02, 0.02), rx(-lean * 0.55), |b| hung_head(b, d, pal, p, 0.3 * nk.max(0.45), 0.27 * hd.powf(0.7), lean * 0.45));
        });
        if d.mouth == 5 { b.at(v3(0.0, 0.22, 0.1 * g), rx(0.2), |b| maw(b, 0.1 * g, p)); }
    });
}

/// Somebody, once. Put back together by feel.
pub fn skeletal(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }); let dn = down(p); let st = p.strike().max(p.mv.wind); let k = kind(d); let leg_l = 0.52 * lg; let rt = rate(d); let gl = glim(b); let pale = 1.0 - ((pal.body >> 16 & 255) + (pal.body >> 8 & 255) + (pal.body & 255)) as f32 / 460.0; let far = Pal { body: lighten(pal.body, 0.6 * pale.max(0.0) * gl as f32 / 34.0), ..*pal }; let pal = &far; let hip = leg_l * 0.95 * (1.0 - 0.85 * dn);
    for s in [-1.0f32, 1.0] { let ph = p.phase + if s > 0.0 { PI } else { 0.0 }; shank(b, v3(s * 0.085, hip, 0.0), leg_l * if s > 0.0 { 1.0 } else { 0.97 }, 0.042, ph.sin() * 0.55 * p.stride, ph.cos().max(0.0) * 0.6 * p.stride + 0.8 * dn, s * 0.1, pal.body); }
    b.at(v3(shiver(p, 1), hip, 0.0), rx(0.12 + 0.7 * dn) * rz(0.07 + 0.05 * held(p, 9, rt)), |b| {
        for s in [-1.0f32, 1.0] { b.put(bx([s * 0.065 * g, 0.03, 0.0], [0.11 * g, 0.11, 0.07], pal.body).r(0.9).rot(rz(s * 0.35))); }
        let spine = |i: f32| v3(0.018 * (i * 1.3).sin(), 0.06 + 0.085 * i, -0.02 - 0.012 * i * i * 0.4 + 0.004 * i); for i in 0..6 { let c = spine(i as f32); b.put(bx([c.x, c.y, c.z], [0.05, 0.062, 0.055], if i % 2 == 0 { pal.body } else { pal.top }).r(0.5).rot(rx(0.08 * i as f32))); }
        // ribs: five pairs, none quite matching, one hanging
        for i in 0..5u32 { let c = spine(2.0 + i as f32 * 0.8); let w = (0.13 + 0.012 * (3.0 - (i as f32 - 2.0).abs())) * g; for s in [-1.0f32, 1.0] { let gone = (i * 2 + (s > 0.0) as u32) == k % 10; let droop = if (i * 2 + (s > 0.0) as u32) == (k >> 4) % 10 { 0.9 } else { 0.22 + 0.2 * hash01(k ^ i) };
            b.at(c, rz(-s * droop), |b| { b.put(bx([s * w * 0.55, 0.0, 0.0], [w * 1.1, 0.026, 0.03], pal.body).r(0.6).em(gl)); if !gone { b.at(v3(s * w * 1.05, 0.0, 0.0), ry(-s * 0.2), |b| b.put(bx([0.0, -0.012, 0.075], [0.028, 0.026, 0.16], pal.body).r(0.6).rot(rx(0.18)))); } }); } }
        let top = v3(0.0, 0.53, -0.045); b.put(bx([0.0, top.y, top.z], [0.42 * g, 0.045, 0.06], pal.top).r(0.7).rot(rz(-0.12)).em(gl));
        for s in [-1.0f32, 1.0] { let ph = p.phase + if s > 0.0 { 0.0 } else { PI }; let sw = 0.12 + 0.35 * ph.sin() * p.stride + held(p, 60 + (s > 0.0) as u32, rt) * 0.16 + st * if s > 0.0 { 1.9 } else { 0.5 }; arm(b, top + v3(s * 0.22 * g, -s * 0.026, 0.0), s, 0.66 * ak * if s > 0.0 { 1.12 } else { 0.95 }, 0.04, sw, 0.2 + 0.4 * st, 0.13, pal.body, pal.body); }
        if d.mouth == 5 { b.at(v3(0.0, 0.2, 0.05), Quat::IDENTITY, |b| maw(b, 0.1 * g, p)); }
        rags(b, p, 5 + d.veil as u32 / 9, 0.34 + 0.4 * pc(d.veil), 0.085 * g, mix(darken(pal.accent, 0.5), 0x3E3B36, 0.6), 3, &|q| { let a = q * TAU + 0.4; if q < 0.5 { (v3(a.sin() * 0.13 * g, 0.03, a.cos() * 0.06), a) } else { (v3(a.sin() * 0.17 * g, 0.52, a.cos() * 0.05 - 0.06), a) } });
        // the skull hangs in front of the chest; the jaw has come loose on one side
        let hs = 0.35 * hd.powf(0.7); let f = face(p); let tilt = held(p, 71, rt) * 0.55 + 0.12; b.put(bx([0.0, 0.575, 0.0], [0.04, 0.12, 0.04], pal.body).r(0.6).rot(rx(0.7)));
        b.at(v3(0.0, 0.58, 0.07), rx(-0.02 - p.head_pitch) * ry(p.head_yaw + held(p, 72, rt * 0.6) * 0.25) * rz(tilt), |b| {
            b.put(bx([0.0, hs * 0.62, -hs * 0.1], [hs * 0.74, hs * 0.72, hs * 0.92], pal.body).r(0.95).em(gl)); b.put(bx([0.0, hs * 0.3, hs * 0.16], [hs * 0.5, hs * 0.52, hs * 0.44], pal.body).r(0.6).tp(1.25, AX_Y).em(gl)); b.put(bx([0.0, hs * 0.68, hs * 0.28], [hs * 0.66, hs * 0.13, hs * 0.2], pal.top).r(0.8));
            b.put(dc([0.0, hs * 0.31, hs * 0.386], hs * 0.055, hs * 0.1, SH_TRI, VOID));
            let z = hs * 0.392; for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.165, hs * (0.52 + 0.02 * s), z - 0.004], hs * 0.145, hs * 0.165, SH_DISC, VOID)); }
            if d.eyes > 0 { eyes(b, d, pal, hs * 0.51, z, hs * 0.15, hs * 0.075); } else { b.face = Some((b.frame(), [hs * 0.51, z, hs * 0.15, hs * 0.075])); }
            if d.mouth == 4 { mouth(b, 4, &f, [0.0, hs * 0.05, hs * 0.4], hs * 0.12); }
            for i in 0..5 { let x = (i as f32 - 2.0) * hs * 0.085; b.put(bx([x, hs * 0.045, hs * 0.35], [hs * 0.055, hs * (0.11 + 0.05 * hash01(k ^ i as u32)), hs * 0.05], darken(TOOTH, 0.15)).r(0.3).det()); }
            let jaw = 0.32 + 0.1 * held(p, 73, rt * 1.4) + 0.5 * st + 0.3 * f.open; b.at(v3(0.0, hs * 0.18, -hs * 0.12), rx(jaw) * rz(0.16), |b| { b.put(bx([0.0, -hs * 0.2, hs * 0.26], [hs * 0.44, hs * 0.12, hs * 0.5], pal.body).r(0.5)); for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.2, -hs * 0.06, 0.02], [hs * 0.07, hs * 0.3, hs * 0.13], pal.body).r(0.5)); } for i in 0..4 { b.put(bx([(i as f32 - 1.5) * hs * 0.09, -hs * 0.1, hs * 0.46], [hs * 0.05, hs * 0.11, hs * 0.04], darken(TOOTH, 0.2)).r(0.3).tp(0.5, AX_Y).det()); } });
            horns(b, d, pal, hs, hs * 0.95);
        });
    });
}

/// An upright piece of the dark with hands. The hood is empty most of the way back.
pub fn shade(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (hd, g, ak) = (pc(d.head_pct), pc(d.girth_pct), if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }); let dn = down(p); let st = p.strike().max(p.mv.wind); let rt = rate(d); let gw = 0.45 + 0.55 * g; let drop = 0.45 * dn;
    b.at(v3(0.0, 0.02, 0.0), rx(0.05 + 0.1 * p.stride) * rz(0.03 * held(p, 2, rt * 0.6)), |b| {
        b.put(pal.skin(bx([0.0, 0.4 - drop * 0.5, 0.0], [0.27 * gw, 0.84 - drop, 0.2 * g], darken(pal.body, 0.35)).r(0.6).tp(0.72, AX_Y))); b.put(pal.skin(bx([0.0, 0.78 - drop, -0.015], [0.4 * gw, 0.17, 0.21 * g.max(0.4)], pal.body).r(0.8).tp(0.55, AX_Y).rot(rz(-0.07))));
        // the shroud: long strips off the shoulders, the hem in tatters
        let n = 17 + d.veil as u32 / 12; for i in 0..n { let a = i as f32 / n as f32 * TAU + 0.15; let h = hash01(i * 19 + 5); let c = if i % 3 == 0 { pal.top } else { darken(pal.body, 0.22 * h) }; let len = (0.8 - drop) * (0.86 + 0.2 * h); let (sx, sz) = (a.sin() * 0.165 * gw, a.cos() * 0.095 * g.max(0.4));
            b.at(v3(sx, 0.8 - drop, sz), ry(a), |b| chain(b, 0, 3, len / 3.0, (0.085 + 0.045 * h) * gw, 0.035, &|_| pal.skin(bx([0.0; 3], [0.1; 3], c).r(0.12)), &|k| rx(-0.1 + if k == 0 { -0.03 } else { 0.045 } + 0.025 * (p.t * 0.7 + i as f32 * 1.3 - k as f32).sin() + 0.12 * p.stride))); }
        let hs = 0.29 * hd.powf(0.7); let tilt = held(p, 31, rt) * 0.4;
        b.at(v3(0.0, 0.88 - drop, 0.05), ry(p.head_yaw) * rx(0.2 - p.head_pitch + 0.25 * st) * rz(tilt), |b| {
            // hood: a pointed arch in front, falling to a long tail behind
            b.put(pal.skin(bx([0.0, hs * 0.42, -hs * 0.18], [hs * 0.9, hs * 1.08, hs * 0.76], pal.body).r(0.95).tp(0.72, AX_Y))); b.put(pal.skin(bx([0.0, hs * 0.86, -hs * 0.36], [hs * 0.5, hs * 0.8, hs * 0.5], pal.body).r(0.9).tp(0.2, AX_Y).rot(rx(-1.0))));
            for s in [-1.0f32, 1.0] { b.put(pal.skin(bx([s * hs * 0.32, hs * 0.34, hs * 0.2], [hs * 0.17, hs * 1.02, hs * 0.34], pal.top).r(0.8).rot(rz(s * 0.2)))); b.put(pal.skin(bx([s * hs * 0.15, hs * 0.86, hs * 0.2], [hs * 0.36, hs * 0.18, hs * 0.38], pal.top).r(0.8).rot(rz(-s * 0.7)))); }
            b.put(bx([0.0, hs * 0.38, hs * 0.13], [hs * 0.66, hs * 0.92, hs * 0.24], VOID).r(1.0).tp(0.55, AX_Y)); let f = face(p);
            if d.eyes > 0 { eyes(b, d, pal, hs * 0.48, hs * 0.265, hs * 0.13, hs * 0.075); } else { b.face = Some((b.frame(), [hs * 0.48, hs * 0.265, hs * 0.15, hs * 0.08])); }
            if d.mouth > 0 && d.mouth != 5 { mouth(b, d.mouth, &f, [0.0, hs * 0.16, hs * 0.265], hs * 0.09); } horns(b, d, pal, hs, hs * 0.9);
        });
        // hands folded and waiting, unless it reaches; a twitching one lets them hang
        let fold = if d.twitch < 30 { (1.0 - st * 1.6 - p.stride).clamp(0.0, 1.0) } else { 0.0 }; let hand = mix(mix(pal.bone, pal.body, 0.45), 0x5E5A56, 0.35);
        for s in [-1.0f32, 1.0] { let up = 0.18 + 1.25 * st + 0.75 * fold; b.at(v3(s * 0.17 * gw, 0.77 - drop, 0.03), rz(s * (0.12 - 0.52 * fold + 0.2 * st)) * rx(-up), |b| { b.put(pal.skin(bx([0.0, -0.16 * ak, 0.0], [0.085, 0.36 * ak, 0.09], pal.body).r(0.5).tp(0.62, AX_Y))); b.at(v3(0.0, -0.33 * ak, 0.0), rx(0.75 * fold) * rz(s * (0.42 - 0.12 * s) * fold), |b| fingers(b, 4, (0.24 - 0.06 * fold) * ak.max(0.8), 0.02, 0.1 - 0.07 * fold, 0.12 + 0.2 * st, hand)); }); }
        if d.mouth == 5 { b.at(v3(0.0, 0.42, 0.12 * g), Quat::IDENTITY, |b| maw(b, 0.1, p)); }
    });
}

/// A face, and hair, and nothing they belong to.
pub fn mask(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let hs = 0.42 * pc(d.head_pct); let f = face(p); let st = p.strike().max(p.mv.wind); let dead = p.a(Anim::Dead); let rt = rate(d); let y = hs * 1.12 - hs * 0.9 * dead + 0.02 * (p.t * 0.7).sin();
    b.at(v3(0.0, y, 0.2 * st), ry(p.head_yaw * 1.3) * rx(-p.head_pitch - 1.4 * dead + 0.06) * rz(0.1 + held(p, 17, rt) * 0.42 + shiver(p, 4)), |b| {
        // an oval cut from something pale, a little longer on one side (a taper narrows depth as well as width)
        b.put(pal.skin(bx([0.0, 0.06 * hs, 0.0], [hs * 0.92, hs * 0.5, hs * 0.13], pal.body).r(1.0))); b.put(pal.skin(bx([-0.01 * hs, hs * 0.42, 0.0], [hs * 0.92, hs * 0.62, hs * 0.13], pal.body).r(0.9).tp(0.56, AX_Y))); b.put(pal.skin(bx([0.015 * hs, -hs * 0.42, 0.0], [hs * 0.46, hs * 0.74, hs * 0.066], pal.body).r(0.9).tp(1.95, AX_Y)));
        let z = hs * 0.068; let one = d.eyes == 1;
        for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.27, -hs * 0.2, z - 0.001], hs * 0.07, hs * 0.2, SH_DISC, darken(pal.body, 0.25))); } if !one { b.put(bx([0.0, hs * 0.02, z], [hs * 0.05, hs * 0.26, hs * 0.05], pal.body).r(0.8)); }
        if one { let blink = (1.0 - p.blink).max(0.1); b.face = Some((b.frame(), [0.0, z, hs * 0.2, hs * 0.2])); for (r, c, e) in [(0.42f32, darken(pal.accent, 0.5), 0u8), (0.36, 0xF1E6CC, 70), (0.2, pal.accent, 60), (0.07, VOID, 0)] { b.put(dc([0.0, hs * 0.04, z + 0.004 * (0.45 - r)], hs * r, hs * r * if r > 0.3 { 0.8 * blink } else { blink }, SH_DISC, c).em(e)); }
            for i in 0..14u32 { let a = i as f32 / 14.0 * TAU + p.t * 0.05; let l = hs * (0.28 + 0.2 * hash01(i * 3)); b.at(v3(a.sin() * hs * 0.52, a.cos() * hs * 0.74, -hs * 0.08), rz(-a), |b| b.put(bx([0.0, l * 0.5, 0.0], [hs * 0.07, l, hs * 0.03], pal.accent).r(0.3).tp(0.15, AX_Y).em(pal.glow / 6))); } }
        else { eyes(b, d, pal, hs * 0.16, z + 0.003, hs * 0.2, hs * 0.105); }
        if d.mouth != 5 { mouth(b, d.mouth, &f, [0.0, -hs * if d.mouth == 4 { 0.42 } else { 0.32 }, z + 0.002], hs * 0.13); }
        // cracks
        for (x, yy, a, l) in [(-0.2f32, 0.44f32, 0.5f32, 0.36f32), (-0.31, 0.27, -0.2, 0.2), (0.24, -0.42, 0.9, 0.24)] { b.put(bx([x * hs, yy * hs, z + 0.001], [hs * 0.016, hs * l, 0.006], darken(pal.body, 0.6)).r(0.0).rot(rz(a)).fl(F_NO_SHADOW).det()); }
        horns(b, d, pal, hs, hs * 0.62);
        if !one { let hair = mix(darken(pal.accent, 0.55), VOID, 0.4); for i in 0..13u32 { let k = i as f32 / 12.0 * 2.0 - 1.0; let h = hash01(i * 23 + 9); let len = hs * (1.25 + 0.9 * h) * if k.abs() < 0.3 { 0.75 } else { 1.0 }; b.at(v3(k * hs * 0.47, hs * 0.62 * (1.0 - k * k).max(0.05).sqrt(), -hs * 0.09), rz(-k * 0.12), |b| chain(b, 0, 4, len / 4.0, hs * 0.13, hs * 0.02, &|q| bx([0.0; 3], [0.1; 3], darken(hair, 0.1 * q as f32)).r(0.4), &|q| rx(0.05 + 0.04 * (p.t * 0.9 + i as f32 - q as f32 * 0.7).sin() + 0.3 * p.stride))); } }
    });
}

/// It walks on hands. The face at the front is a face.
pub fn centipede(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let n = (8.0 * tl).clamp(6.0, 10.0) as u32; let dead = p.a(Anim::Dead); let st = p.strike().max(p.mv.wind); let rt = rate(d); let seg = 0.2f32; let w = 0.2 * g; let y0 = 0.2 * lg.max(0.5) * (1.0 - 0.7 * dead); let ak = if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct).min(1.8) }; let rear = 1.0 + 0.3 * st - 0.55 * p.stride; let gl = glim(b);
    // the spine between the plates, where the front of it stands up
    let at = |i: u32| { let k = i as f32; let front = (1.0 - k / 4.2).max(0.0); (y0 + rear * 0.78 * front.powf(1.5) * (1.0 - dead), 0.42 - k * seg - 0.5 * rear * front * front) };
    for i in 1..5u32 { let (a, c) = (at(i), at(i - 1)); let (dy, dz) = (c.0 - a.0, c.1 - a.1); b.put(bx([0.0, (a.0 + c.0) * 0.5, (a.1 + c.1) * 0.5], [w * 0.36, w * 0.36, dy.hypot(dz)], darken(pal.body, 0.2)).r(0.7).rot(rx((-dy).atan2(dz)))); }
    for i in 0..n { let k = i as f32; let front = (1.0 - k / 4.2).max(0.0); let wave = held(p, 90 + i / 3, rt * 0.7) * 0.035 + (p.phase * 0.8 - k * 0.7).sin() * 0.06 * p.stride; let y = y0 + rear * 0.78 * front.powf(1.5) * (1.0 - dead);
        b.at(v3(wave, y, 0.42 - k * seg - 0.5 * rear * front * front), rx(-1.25 * rear * front) * rz(dead * 2.4 + held(p, 95 + i, rt) * 0.06), |b| { let s = 1.0 - 0.5 * (k / n as f32).powi(3);
            b.put(pal.skin(bx([0.0, 0.0, 0.0], [w * s, 0.13 * g * s, seg * 1.05], if i % 2 == 0 { pal.body } else { pal.top }).r(0.7).tp(0.86, AX_Y))); b.put(bx([0.0, 0.085 * g * s, 0.0], [0.028, 0.07, 0.07], darken(pal.body, 0.3)).r(0.4).tp(0.4, AX_Y));
            for sd in [-1.0f32, 1.0] { let h = hash01(i * 2 + (sd > 0.0) as u32); let step = (p.phase * 2.0 + k * 0.9 + if sd > 0.0 { PI } else { 0.0 }).sin(); let idle = held(p, 100 + i * 2 + (sd > 0.0) as u32, rt * 0.8) * 0.12; let reach = if i < 4 { 0.75 * front.sqrt() } else { 0.0 }; let l = if i < 4 { 0.26 } else { 0.2 } * ak * (0.85 + 0.35 * h) * s.max(0.7);
                b.at(v3(sd * w * 0.45 * s, 0.02, 0.0), ry(sd * (step * 0.45 * p.stride + idle - reach * 0.9)) * rz(sd * (0.55 + 0.25 * step.max(0.0) * p.stride)), |b| { b.put(bx([sd * l * 0.5, 0.0, 0.0], [l, 0.036, 0.036], pal.body).r(0.5).em(gl));
                    b.at(v3(sd * l, 0.0, 0.0), rz(-sd * (0.55 + 0.3 * h)) * rx(-reach), |b| { let down_l = y0 + l * 0.62; b.put(bx([0.0, -down_l * 0.42, 0.0], [0.026, down_l * 0.9, 0.026], pal.top).r(0.5)); b.at(v3(0.0, -down_l * 0.82, 0.0), rz(sd * 0.3), |b| for f in 0..3 { let q = f as f32 - 1.0; b.put(bx([q * 0.02, -0.035, 0.012], [0.012, 0.09, 0.012], darken(pal.body, 0.1)).r(0.4).tp(2.2, AX_Y).rot(rz(q * 0.35))); }); }); }); }
            if i == 0 { let hs = 0.36 * hd.powf(0.7); b.at(v3(0.0, 0.02, seg * 0.55), rx(1.25 * rear - 0.1 - p.head_pitch) * ry(p.head_yaw) * rz(held(p, 120, rt) * 0.9 + 0.2), |b| b.at(v3(0.0, -hs * 0.45, hs * 0.2), Quat::IDENTITY, |b| { let n0 = b.out.len(); head(b, d, &Pal { body: lighten(pal.body, 0.22), top: lighten(pal.body, 0.1), ..*pal }, p, hs); for q in &mut b.out[n0..] { q.light = (q.light & !0x00FF_0000) | ((q.light >> 16 & 255).max(if q.flags & 255 == 0 { gl as u32 * 5 / 4 } else { 0 }) << 16); } })); }
        });
    }
}

/// Knees above its back, no two legs the same length, and a head that has been put on by somebody in a hurry.
pub fn spider(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let dn = down(p); let dead = p.a(Anim::Dead); let st = p.strike().max(p.mv.wind); let rt = rate(d); let gl = glim(b); let y = (0.46 * lg.sqrt()) * (1.0 - 0.7 * dn); let rear = 0.35 * p.mv.wind;
    b.at(v3(0.0, y + 0.02 * held(p, 6, rt), st * 0.1), rx(-rear) * rz(dead * PI * 0.98 + shiver(p, 8)), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.03], [0.17 * g, 0.14 * g, 0.26], pal.body).r(0.8))); for i in 0..3 { b.put(bx([0.0, 0.085 * g, 0.1 - 0.08 * i as f32], [0.025, 0.05, 0.05], darken(pal.top, 0.25)).r(0.4)); }
        b.at(v3(0.0, 0.03, -0.1), rx(0.5 - 0.3 * held(p, 14, rt * 0.5)), |b| { b.put(pal.skin(bx([0.0, 0.02, -0.24 * tl], [0.27 * g, 0.27 * g, 0.46 * tl], pal.top).r(0.95).tp(1.25, AX_Z))); for i in 0..4 { b.put(bx([0.0, 0.03 + 0.12 * g, (-0.1 - 0.09 * i as f32) * tl], [(0.13 * g - 0.02 * i as f32).max(0.004), 0.014, 0.022], pal.accent).r(0.5).det()); }
            if d.mouth == 5 { b.at(v3(0.0, -0.1 * g, -0.16 * tl), rx(PI * 0.5 + 0.25), |b| maw(b, 0.12 * g, p)); } });
        if d.mouth == 5 { b.at(v3(0.0, -0.05 * g, 0.17), rx(0.5), |b| maw(b, 0.06 * g, p)); }
        // the head hangs from a thin neck and rolls right over to look at you
        let hs = 0.3 * hd.powf(0.7); b.at(v3(0.0, 0.03, 0.15), ry(p.head_yaw) * rx(0.35), |b| { b.put(bx([0.0, 0.0, 0.05], [0.05, 0.05, 0.14], pal.body).r(0.6)); b.at(v3(0.0, 0.0, 0.13), rx(-0.35 - p.head_pitch - 0.1) * rz(held(p, 15, rt) * 1.2 + 0.4), |b| b.at(v3(0.0, -hs * 0.45, 0.0), Quat::IDENTITY, |b| head(b, &BodyDef { mouth: if d.mouth == 5 { 0 } else { d.mouth }, ..*d }, pal, p, hs))); });
        for i in 0..8u32 { let s = if i % 2 == 0 { -1.0f32 } else { 1.0 }; let q = (i / 2) as f32; let h = hash01(i * 13 + 4); let l = lg * (0.82 + 0.4 * h); let gait = (p.phase * 1.6 + q * PI * 0.5 + if s > 0.0 { PI } else { 0.0 }).sin(); let feel = held(p, 130 + i, rt * 0.7); let raised = if i < 2 { 0.75 * st + 0.35 * feel.max(0.0) } else { 0.06 * feel };
            let up = 0.98 + 0.15 * h + gait.max(0.0) * 0.3 * p.stride + raised * 0.5 - 1.2 * dead; let yaw = s * (0.95 - q * 0.62) + gait * 0.2 * p.stride + 0.06 * feel;
            b.at(v3(s * 0.07 * g, 0.02, 0.12 - 0.075 * q), ry(-yaw) * rz(s * up), |b| { let fl = 0.44 * l; b.put(bx([s * fl * 0.5, 0.0, 0.0], [fl, 0.042, 0.042], pal.body).r(0.4));
                b.at(v3(s * fl, 0.0, 0.0), rz(-s * (up + 1.12 - 0.5 * raised - 0.1 * h + 0.8 * dead)), |b| { let tl = (y + (up).sin() * fl) * 1.0; b.put(bx([s * tl * 0.48, 0.0, 0.0], [tl * 1.02, 0.032, 0.032], darken(pal.accent, 0.2)).r(0.3).em(gl).tp(0.25, AX_X).rot(if s < 0.0 { ry(PI) } else { Quat::IDENTITY })); for m in 0..2 { b.put(bx([s * tl * (0.25 + 0.3 * m as f32), 0.022, 0.0], [0.012, 0.05, 0.012], pal.accent).r(0.2).tp(0.2, AX_Y).det()); } }); }); }
    });
}

/// No leaves. A hollow where a face might be, if you were tired.
pub fn treant(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }); let st = p.strike().max(p.mv.wind); let dead = p.a(Anim::Dead); let rt = rate(d) * 0.6; let y = 0.34 * lg; let f = face(p);
    for i in 0..6u32 { let a = i as f32 / 6.0 * TAU + 0.3; let h = hash01(i * 7 + 1); let w = (p.phase + i as f32 * 1.05).sin() * p.stride; b.at(v3(a.sin() * 0.12 * g, y, a.cos() * 0.12 * g), ry(a) * rx(-0.6 - 0.35 * w), |b| chain(b, 0, 3, (0.17 + 0.06 * h) * lg, 0.13 * g, 0.03, &|_| pal.skin(bx([0.0; 3], [0.1; 3], darken(pal.body, 0.2 * h)).r(0.4)), &|k| if k == 0 { Quat::IDENTITY } else { rx(0.5) })); }
    b.at(v3(0.0, y, 0.0), rx(0.12 + 0.12 * p.stride + 1.4 * dead) * rz(0.08), |b| {
        b.put(pal.skin(bx([0.0, 0.26, 0.0], [0.34 * g, 0.62, 0.3 * g], pal.body).r(0.4).tp(0.8, AX_Y))); b.put(pal.skin(bx([0.1 * g, 0.2, -0.02], [0.16 * g, 0.5, 0.28 * g], darken(pal.body, 0.15)).r(0.4)));
        b.at(v3(0.0, 0.5, 0.0), rx(0.2) * rz(-0.2 + held(p, 7, rt) * 0.04), |b| { b.put(pal.skin(bx([0.0, 0.2, 0.0], [0.27 * g, 0.52, 0.25 * g], pal.body).r(0.4).tp(0.85, AX_Y)));
            let z = 0.128 * g; b.put(dc([-0.055 * g, 0.24, z], 0.036, 0.058, SH_DISC, VOID)); b.put(dc([0.06 * g, 0.21, z], 0.028, 0.042, SH_DISC, VOID)); if d.eyes > 0 { eyes(b, d, pal, 0.225, z + 0.002, 0.057 * g, 0.03 * hd); } b.put(dc([0.005, 0.07, z], 0.034 + 0.02 * f.open, 0.085 + 0.05 * f.open, SH_DISC, VOID)); if d.mouth >= 2 && d.mouth != 5 { mouth(b, d.mouth, &f, [0.0, 0.05, z + 0.003], 0.05); }
            for s in [-1.0f32, 1.0] { let sw = 0.06 + 0.2 * (p.phase + s).sin() * p.stride + 1.5 * st + held(p, 44 + (s > 0.0) as u32, rt) * 0.06; arm(b, v3(s * 0.13 * g, 0.3 + 0.05 * s, 0.0), s, 0.92 * ak * if s > 0.0 { 1.0 } else { 1.12 }, 0.075, sw - 0.3, 0.2 + 0.3 * st, 0.32 - 0.2 * st, pal.body, darken(pal.body, 0.15)); }
            // bare branches, forking
            for i in 0..7u32 { let a = i as f32 * 2.4; let h = hash01(i * 11 + 3); let l = 0.3 + 0.22 * h; b.at(v3(a.sin() * 0.07 * g, 0.42, a.cos() * 0.06 * g), ry(a) * rx(0.35 + 0.35 * h), |b| { b.put(pal.skin(bx([0.0, l * 0.5, 0.0], [0.05, l, 0.05], pal.body).r(0.3).tp(0.45, AX_Y))); for (yy, r, m) in [(0.55f32, 0.7f32, 0.55f32), (0.78, -0.6, 0.4)] { b.at(v3(0.0, l * yy, 0.0), rz(r) * rx(0.25), |b| b.put(bx([0.0, l * m * 0.5, 0.0], [0.024, l * m, 0.024], darken(pal.body, 0.12)).r(0.3).tp(0.3, AX_Y))); } }); }
            if d.veil > 0 { rags(b, p, 6, 0.5, 0.05, pal.accent, 21, &|q| { let a = q * TAU; (v3(a.sin() * 0.2 * g, 0.5, a.cos() * 0.16 * g), a) }); }
        });
    });
}

/// Many small ones agreeing to be a person. They have the outline; they have not understood the rest.
pub fn swarm(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let g = pc(d.girth_pct); let dead = p.a(Anim::Dead); let st = p.strike().max(p.mv.wind); let n = 52u32; let burst = (held(p, 5, 0.3).max(0.55) - 0.55) * 0.5 + 0.25 * p.stride;
    for i in 0..n { let (h1, h2, h3) = (hash01(p.seed ^ (i * 7 + 1)), hash01(p.seed ^ (i * 13 + 5)), hash01(p.seed ^ (i * 31 + 9))); let s = if i % 2 == 0 { -1.0f32 } else { 1.0 };
        // head, trunk, arms, legs: where this one stands in the crowd
        let (c, r) = match i { 0..=10 => (v3(0.0, 0.9, 0.0), 0.07), 11..=28 => (v3(0.0, 0.42 + 0.34 * h1, 0.0), 0.09), 29..=39 => { let k = h1; (v3(s * (0.15 + 0.05 * k), 0.72 - 0.42 * k * (1.0 - st), 0.4 * k * st), 0.03) } _ => { let k = h1; let sw = (p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.2 * p.stride; (v3(s * 0.07, 0.38 - 0.36 * k, sw * k), 0.03) } };
        let a = h2 * TAU + p.t * (0.5 + 2.2 * h3); let o = v3(a.sin(), (a * 0.7 + h1 * 9.0).sin(), a.cos()) * (r + burst * (0.3 + h3)) * g; let at = (c + o) * v3(1.0, 1.0 - 0.93 * dead, 1.0);
        b.at(at, ry(a * 1.7) * rx(0.5 * (h2 - 0.5)), |b| { let z = 0.04 + 0.02 * h3; b.put(bx([0.0, 0.0, 0.0], [z * 0.7, z * 0.6, z * 1.6], darken(pal.body, 0.35 * h2)).r(0.8)); let fl = if (p.t * 0.6 + h1 * 5.0).sin() > 0.2 { (p.t * 31.0 + a * 9.0).sin() * 0.7 } else { 0.9 }; for q in [-1.0f32, 1.0] { b.put(bx([q * z * 1.1, z * 0.3, 0.0], [z * 2.0, 0.006, z * 1.7], if i % 3 == 0 { pal.accent } else { darken(pal.accent, 0.35) }).r(0.6).rot(rz(q * fl))); } }); }
    if d.eyes > 0 { b.at(v3(0.0, 0.87 * (1.0 - 0.9 * dead), 0.1), rz(held(p, 12, 0.4) * 0.3), |b| { b.put(dc([0.0, 0.0, 0.008], 0.075, 0.055, SH_DISC, VOID)); eyes(b, d, pal, 0.0, 0.0125, 0.033, 0.018); }); }
}

/// A chandelier of faces under a dark cap, all singing the one note. Threads hang from it, and hands on some of the threads.
pub fn jelly(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let beat = (p.t * 0.7).sin(); let w = 0.56 * g * hd.powf(0.4); let dn = down(p); let gl = glim(b).max((pal.glow / 24).min(8)); let rt = rate(d) * 0.7;
    b.at(v3(0.0, 0.5 * (1.0 - 0.7 * dn) + 0.02 * beat, 0.0), rx(0.15 * p.stride) * rz(0.07 * held(p, 21, rt)), |b| {
        let cap = darken(pal.top, 0.62); b.put(pal.skin(bx([0.0, 0.3, 0.0], [w * 1.0, 0.16, w * 1.0], cap).r(1.0))); b.put(pal.skin(bx([0.02, 0.39, -0.02], [w * 0.62, 0.2, w * 0.62], darken(cap, 0.2)).r(1.0))); b.put(bx([0.0, 0.08, 0.0], [w * 0.5, 0.42, w * 0.5], darken(pal.body, 0.8)).r(1.0));
        // three rings of faces, long and pale, each hung a little crooked; the jaws fall together and not quite together
        for i in 0..13u32 { let (row, n, k) = if i < 6 { (0, 6, i) } else if i < 11 { (1, 5, i - 6) } else { (2, 2, i - 11) }; let h = hash01(i * 7 + 2); let a = k as f32 / n as f32 * TAU + [0.0, 0.5, 0.9][row]; let r = w * [0.42, 0.36, 0.2][row]; let s = 0.074 * g.sqrt() * (0.9 + 0.35 * h); let sing = 0.45 + 0.55 * (0.5 + 0.5 * (p.t * 0.9 + (i % 3) as f32 * 0.5).sin()); let skin = mix(mix(pal.body, 0xB9B4A6, 0.6), 0x6A7378, 0.35 * hash01(i * 3));
            b.at(v3(a.sin() * r, [0.2, 0.02, -0.15][row] + 0.03 * h, a.cos() * r), ry(a) * rx([-0.2, 0.05, 0.3][row]) * rz((h - 0.5) * 0.7 + 0.12 * held(p, 150 + i, rt)), |b| {
                b.put(bx([0.0, s * 0.35, 0.0], [s * 1.5, s * 1.7, s * 0.8], skin).r(1.0).em(gl)); b.put(bx([0.0, -s * (0.65 + 0.35 * sing), -s * 0.05], [s * 1.0, s * (1.5 + 0.7 * sing), s * 0.66], skin).r(1.0).tp(1.3, AX_Y).em(gl)); let z = s * 0.405;
                for q in [-1.0f32, 1.0] { b.put(dc([q * s * 0.33, s * 0.42 + q * s * 0.05, z], s * 0.23, s * 0.3, SH_DISC, VOID)); } b.put(dc([0.0, -s * (0.55 + 0.25 * sing), z], s * (0.26 + 0.06 * sing), s * (0.3 + 0.6 * sing), SH_DISC, VOID)); }); }
        b.face = Some((b.frame(), [0.05, w * 0.5, w * 0.16, w * 0.08])); if d.eyes > 0 { eyes(b, d, pal, 0.3, w * 0.5, w * 0.16, w * 0.07); }
        for i in 0..12u32 { let a = i as f32 / 12.0 * TAU + 0.2; let r = w * (0.12 + 0.3 * hash01(i)); let l = 0.15 * tl * (0.7 + 0.8 * hash01(i * 5 + 1)); b.at(v3(a.sin() * r, -0.12, a.cos() * r), Quat::IDENTITY, |b| { let sway = |k: u32| rx((p.t * 0.6 - k as f32 * 0.5 + i as f32).sin() * 0.07 + 0.2 * p.stride) * rz((p.t * 0.45 - k as f32 * 0.4 + i as f32 * 2.0).cos() * 0.06); chain(b, 0, 4, l, 0.026, 0.01, &|_| bx([0.0; 3], [0.1; 3], darken(pal.accent, 0.45)).r(0.5), &sway); if i.is_multiple_of(4) { b.at(v3(0.0, -l * 3.9, 0.0), sway(4), |b| fingers(b, 4, 0.12, 0.018, 0.2, 0.3, mix(pal.body, 0xC9C4B4, 0.4))); } }); }
    });
}

/// Hair, and a white face in it, and too many wet arms.
pub fn tentacled(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct)); let ak = if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }; let dn = down(p); let st = p.strike().max(p.mv.wind); let rt = rate(d); let lift = 0.34 * lg * (1.0 - 0.7 * dn);
    for i in 0..9u32 { let a = (i as f32 + 0.5) / 9.0 * TAU; let h = hash01(i * 17 + 3); let front = a.cos() > 0.35; let reach = if front { 1.2 * st + 0.25 * held(p, 140 + i, rt).max(0.0) } else { 0.0 }; let l = 0.17 * lg * (0.8 + 0.6 * h) * if front { ak.sqrt() } else { 1.0 };
        b.at(v3(a.sin() * 0.1 * g, lift, a.cos() * 0.1 * g), ry(a), |b| { let ph = p.t * 0.7 + p.phase * 0.6 + i as f32 * 1.9; chain(b, 0, 6, l, 0.085 * g, 0.014, &|k| pal.skin(bx([0.0; 3], [0.1; 3], if k % 2 == 0 { pal.body } else { pal.top })).r(0.8), &|k| rx(if k == 0 { -1.05 - reach * 0.6 } else if k < 3 { 0.34 } else { -0.3 } + (ph - k as f32 * 0.7).sin() * (0.09 + 0.14 * p.stride) - reach * 0.1) * rz((ph * 0.6 - k as f32).cos() * 0.13)); }); }
    b.at(v3(0.0, lift, 0.0), rx(0.16) * rz(held(p, 4, rt) * 0.05), |b| { b.put(pal.skin(bx([0.0, 0.16, -0.02], [0.24 * g, 0.44, 0.2 * g], pal.body).r(0.8).tp(0.62, AX_Y))); for s in [-1.0f32, 1.0] { arm(b, v3(s * 0.12 * g, 0.33, 0.02), s, 0.5 * ak, 0.036, 0.15 + 1.5 * st + 0.1 * held(p, 50 + (s > 0.0) as u32, rt), 0.35, 0.16, pal.body, darken(pal.body, 0.1)); }
        let hs = 0.27 * hd.powf(0.6); let pale = Pal { body: mix(pal.accent, 0xDCDCD0, 0.45), top: mix(pal.accent, 0xB8BCB2, 0.4), pat: Pattern::Flat, ..*pal };
        b.at(v3(0.0, 0.38, 0.05), rx(0.12 - p.head_pitch) * ry(p.head_yaw) * rz(held(p, 13, rt) * 0.5), |b| { head(b, d, &pale, p, hs); let hair = darken(pal.top, 0.45); b.put(bx([0.0, hs * 0.86, -hs * 0.16], [hs * 0.9, hs * 0.5, hs * 0.86], hair).r(0.95)); for i in 0..12u32 { let a = (i as f32 / 11.0 - 0.5) * 4.7 + PI; let h = hash01(i * 3 + 8); b.at(v3(a.sin() * hs * 0.4, hs * 0.92, a.cos() * hs * 0.4 - hs * 0.06), ry(a), |b| chain(b, 0, 4, hs * (0.4 + 0.25 * h), hs * 0.26, hs * 0.05, &|k| bx([0.0; 3], [0.1; 3], darken(hair, 0.08 * k as f32)).r(0.4), &|k| rx(if k == 0 { -0.1 } else { 0.03 } + 0.03 * (p.t * 0.8 + i as f32 - k as f32).sin()))); } }); });
}

/// Half of it is a horse's idea of a man.
pub fn centaur(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, hd, g, ak) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.head_pct), pc(d.girth_pct), if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) }); let dn = down(p); let st = p.strike().max(p.mv.wind); let rt = rate(d) * 0.7; let leg_l = 0.62 * lg; let y = leg_l * 0.95 * (1.0 - 0.8 * dn) + (p.phase * 2.0).sin() * 0.02 * p.stride;
    b.at(v3(0.0, y, 0.0), rx(-0.3 * p.mv.wind * (p.mv.kind == 2) as u32 as f32) * rz(1.4 * p.a(Anim::Dead)), |b| {
        b.put(pal.skin(bx([0.0, 0.06, 0.1], [0.24 * g, 0.26 * g, 0.3], pal.body).r(0.7))); b.put(pal.skin(bx([0.0, 0.03, -0.12], [0.15 * g, 0.17 * g, 0.3], pal.top).r(0.7))); b.put(pal.skin(bx([0.0, 0.08, -0.34], [0.21 * g, 0.2 * g, 0.22], pal.body).r(0.7)));
        for i in 0..6 { b.put(bx([0.0, 0.17 * g + 0.02 * ((i as f32) * 1.1).sin(), 0.2 - 0.11 * i as f32], [0.022, 0.06, 0.05], darken(pal.top, 0.2)).r(0.4)); } for i in 0..4 { for s in [-1.0f32, 1.0] { b.put(bx([s * 0.112 * g, 0.03, 0.14 - 0.075 * i as f32], [0.02, 0.2 * g, 0.02], darken(pal.body, 0.3)).r(0.5).rot(rx(0.25)).det()); } }
        for (i, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() { let ph = p.phase + if i == 0 || i == 3 { 0.0 } else { PI }; shank(b, v3(sx * 0.09 * g, 0.0, -0.1 + sz * 0.25), leg_l, 0.052 * g.sqrt(), ph.sin() * 0.5 * p.stride, ph.cos().max(0.0) * 0.5 * p.stride + 0.9 * dn, sx * 0.03, pal.body); }
        rags(b, p, 4 + d.veil as u32 / 9, 0.3 + 0.35 * pc(d.veil), 0.09, darken(pal.accent, 0.3), 31, &|q| { let a = q * TAU + 0.5; (v3(a.sin() * 0.13 * g, 0.12, a.cos() * 0.28 - 0.1), a) }); b.at(v3(0.0, 0.1, -0.45), Quat::IDENTITY, |b| rags(b, p, 5, 0.5, 0.04, pal.dark, 33, &|q| (v3((q - 0.4) * 0.08, 0.0, 0.0), PI)));
        b.at(v3(0.0, 0.14, 0.2), rx(0.22 + 0.1 * p.stride) * rz(0.05 * held(p, 3, rt)), |b| { for i in 0..4 { let w = [0.13, 0.15, 0.2, 0.24][i] * g; b.put(pal.skin(bx([0.0, 0.07 + 0.12 * i as f32, 0.012 * (i * i) as f32], [w, 0.15, w * 0.62], if i % 2 == 0 { pal.body } else { pal.top }).r(0.7))); }
            for s in [-1.0f32, 1.0] { let ph = p.phase + if s > 0.0 { PI } else { 0.0 }; arm(b, v3(s * 0.15 * g, 0.48 + 0.012 * s, 0.1), s, 0.78 * ak * if s > 0.0 { 1.1 } else { 0.96 }, 0.045, 0.3 + 0.15 * ph.sin() * p.stride + 1.5 * st * if s > 0.0 { 1.0 } else { 0.5 }, 0.25, 0.09, pal.body, darken(pal.body, 0.12)); }
            b.at(v3(0.0, 0.52, 0.11), rx(-0.3), |b| hung_head(b, d, pal, p, 0.26 * nk.max(0.4), 0.27 * hd.powf(0.7), 0.0)); });
    });
}
