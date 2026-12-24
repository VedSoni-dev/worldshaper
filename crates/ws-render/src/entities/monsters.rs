//! The fourteen stranger body plans, the trims every plan may wear (extra heads, bones, veil, carried things) and the
//! whole-body part of a move's wind-up. Models face +Z with their feet at y = 0, like `body.rs`.
use super::body::*;
use super::*;
use std::f32::consts::{PI, TAU};

/// The move being telegraphed: `wind` rises 0..1 through the tell, `act` jumps to 1 when it lands and dies away.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tell { pub kind: u8, pub wind: f32, pub act: f32, /** 0..1, how dark it is where the creature stands */ pub dark: f32 }

const MOVES: [&str; 16] = ["charge", "slam", "sweep", "leap", "beam", "volley", "burrow", "summon", "grab", "roar", "spin", "trail", "shockwave", "blink", "shield", "enrage"];
/// 1-based; 0 = no known move.
pub fn move_index(mv: &str) -> u8 { MOVES.iter().position(|m| *m == mv).map_or(0, |i| i as u8 + 1) }

/// Root pose of a tell: rotation, offset (metres at scale 1), squash and opacity. Every move has its own silhouette before it lands.
pub fn tell_root(m: &Tell, t: f32) -> (Quat, Vec3, Vec3, u8) {
    let (w, a) = (m.wind, m.act); let (mut q, mut p, mut s, mut fade) = (Quat::IDENTITY, Vec3::ZERO, Vec3::ONE, 255u8);
    let shake = (t * 55.0).sin() * 0.02 * w;
    match m.kind {
        1 => { q = rx(-0.16 * w + 0.22 * a); p = v3(shake, 0.0, -0.22 * w + 0.4 * a); }              // charge: rock back
        2 | 13 => { q = rx(-0.3 * w + 0.45 * a); p.y = 0.16 * w; s = v3(1.0 - 0.08 * w + 0.16 * a, 1.0 + 0.16 * w - 0.24 * a, 1.0 - 0.08 * w + 0.16 * a); } // slam: rear up
        3 => q = ry(0.75 * w - 1.3 * a),                                                                 // sweep: coil sideways
        4 => { s = v3(1.0 + 0.14 * w, 1.0 - 0.28 * w + 0.2 * a, 1.0 + 0.14 * w); p.y = 0.25 * a; }       // leap: crouch
        5 | 6 => { q = rx(-0.2 * w + 0.16 * a); p.z = -0.1 * w; }                                        // beam, volley: draw breath
        7 => { p.y = -0.35 * w; q = rx(0.35 * w); p.x = shake * 2.0; }                                   // burrow: sink
        8 => { p.y = 0.12 * w; q = ry((t * 2.0).sin() * 0.12 * w); }                                     // summon: rise
        9 => { q = rx(0.16 * w); p.z = 0.35 * a; }                                                       // grab: reach
        10 | 16 => { q = rx(-0.22 * w); s = Vec3::splat(1.0 + 0.1 * w + 0.08 * a); p.x = shake * 1.5; }  // roar, enrage: swell
        11 => q = ry(0.5 * w * w - a * (t * 16.0).rem_euclid(TAU)),                                      // spin
        14 => { fade = (255.0 * (1.0 - 0.75 * w)) as u8; s = v3(1.0 - 0.2 * w, 1.0 + 0.2 * w, 1.0 - 0.2 * w); } // blink: thin out
        15 => { s = v3(1.0 + 0.08 * w, 1.0 - 0.14 * w, 1.0); q = rx(0.12 * w); }                         // shield: hunker
        _ => {}
    }
    (q, p, s, fade)
}

#[inline] fn pc(v: u8) -> f32 { v as f32 / 100.0 }
/// 0 = the plan's own arm length.
#[inline] fn arm_k(d: &BodyDef) -> f32 { if d.arm_pct == 0 { 1.0 } else { pc(d.arm_pct) } }
#[inline] fn down(p: &Pose) -> f32 { p.a(Anim::Dead).max(p.a(Anim::Sleep) * 0.8) }

pub fn build(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    match d.plan {
        BodyPlan::Stalker => stalker(b, d, pal, p), BodyPlan::Skeletal => skeletal(b, d, pal, p), BodyPlan::Shade => shade(b, d, pal, p), BodyPlan::Spider => spider(b, d, pal, p),
        BodyPlan::Centipede => centipede(b, d, pal, p), BodyPlan::Worm => worm(b, d, pal, p), BodyPlan::Tentacled => tentacled(b, d, pal, p), BodyPlan::Jelly => jelly(b, d, pal, p),
        BodyPlan::Mask => mask(b, d, pal, p), BodyPlan::Swarm => swarm(b, d, pal, p), BodyPlan::Treant => treant(b, d, pal, p), BodyPlan::Golem => golem(b, d, pal, p),
        BodyPlan::Dragon => dragon(b, d, pal, p), BodyPlan::Centaur => centaur(b, d, pal, p), _ => {}
    }
}

/// A chain of boxes, each hung on the end of the last. `f(i)` = rotation of joint i.
fn chain(b: &mut Builder, i: u32, n: u32, len: f32, w0: f32, w1: f32, col: &dyn Fn(u32) -> P, f: &dyn Fn(u32) -> Quat) {
    if i >= n { return; }
    let w = w0 + (w1 - w0) * i as f32 / (n - 1).max(1) as f32;
    b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, -len, 0.0) }, f(i), |b| {
        let mut q = col(i); q.c = v3(0.0, -len * 0.5, 0.0); q.h = v3(w * 0.5, len * 0.58, w * 0.5); b.put(q);
        chain(b, i + 1, n, len, w0, w1, col, f);
    });
}
/// Two-part arm with long fingers, hanging from the shoulder.
fn long_arm(b: &mut Builder, at: Vec3, side: f32, len: f32, th: f32, swing: f32, bend: f32, spread: f32, col: u32, claw: u32) {
    b.at(at, rz(side * spread) * rx(-swing), |b| {
        b.put(bx([0.0, -len * 0.25, 0.0], [th, len * 0.54, th], col).r(0.6));
        b.at(v3(0.0, -len * 0.5, 0.0), rx(-bend), |b| {
            b.put(bx([0.0, -len * 0.24, 0.0], [th * 0.8, len * 0.5, th * 0.8], col).r(0.6).tp(1.25, AX_Y));
            for k in [-1.0f32, 0.0, 1.0] { b.put(bx([k * th * 0.55, -len * 0.56, th * 0.15], [th * 0.26, len * 0.2, th * 0.26], claw).r(0.3).tp(2.4, AX_Y).rot(rz(k * 0.16) * rx(-0.25)).det()); }
        });
    });
}
fn head(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, hs: f32, tilt: f32) {
    let f = face(p);
    b.at(Vec3::ZERO, ry(p.head_yaw) * rx(-p.head_pitch) * rz(tilt), |b| {
        b.put(pal.skin(bx([0.0, hs * 0.45, 0.0], [hs * 0.84, hs, hs * 0.86], pal.body).r(0.6)));
        eyes(b, d, pal, &f, hs * 0.55, hs * 0.432, hs * 0.2, hs * 0.11);
        mouth(b, &f, [0.0, hs * 0.2, hs * 0.436], hs * 0.16, pal.dark);
        horns(b, d, pal, hs, hs * 0.92); ears(b, d, pal, p, hs, hs * 0.9);
    });
}

/// Too tall, too thin. The hands drag; the head tilts further than a head should.
fn stalker(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let leg_l = 1.05 * lg; let dn = down(p); let st = p.strike();
    let hip = leg_l * (1.0 - 0.8 * dn) + (p.phase * 2.0).sin().abs() * 0.03 * p.stride; let lean = 0.22 + 0.25 * p.stride + 0.5 * dn;
    for s in [-1.0f32, 1.0] { leg(b, v3(s * 0.1 * g, hip, 0.0), leg_l, 0.075 * g, (p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.55 * p.stride, 0.25, pal.body, pal.dark, s * 0.04); }
    b.at(v3(0.0, hip, 0.0), rx(lean), |b| {
        b.put(pal.skin(bx([0.0, 0.2, 0.0], [0.2 * g, 0.44, 0.15 * g], pal.body).r(0.7)));
        b.put(pal.skin(bx([0.0, 0.56, -0.03], [0.34 * g, 0.42, 0.2 * g], pal.top).r(0.7).tp(0.8, AX_Y)));
        for i in 0..3 { b.put(bx([0.0, 0.42 + 0.1 * i as f32, 0.085 * g], [0.25 * g, 0.022, 0.03], pal.accent).r(0.5).det()); }
        let al = 1.25 * ak;
        for s in [-1.0f32, 1.0] { let sw = (p.phase + if s > 0.0 { 0.0 } else { PI }).sin() * 0.3 * p.stride + 0.25 + st * 1.5 + 0.9 * p.mv.wind; long_arm(b, v3(s * 0.19 * g, 0.7, 0.0), s, al, 0.06, sw, 0.2 + 0.3 * (p.t * 0.7 + s).sin().abs(), 0.08 + 0.2 * p.mv.wind, pal.body, pal.dark); }
        // the slow wrong tilt
        let tilt = ((p.t * 0.23 + hash01(p.seed) * 6.0).sin()).powi(3) * 0.9;
        b.at(v3(0.0, 0.8, 0.05), rx(-lean), |b| { b.put(bx([0.0, 0.04, 0.0], [0.07, 0.2, 0.07], pal.body).r(0.7)); b.at(v3(0.0, 0.13, 0.0), Quat::IDENTITY, |b| head(b, d, pal, p, 0.3 * hd.powf(0.7), tilt)); });
    });
}

fn skeletal(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let leg_l = 0.5 * lg; let dn = p.a(Anim::Dead); let st = p.strike();
    let hip = leg_l * (1.0 - 0.9 * dn) + (p.phase * 2.0).sin() * 0.02 * p.stride; let rattle = (p.t * 31.0).sin() * 0.012 * (p.stride + p.mv.wind);
    for s in [-1.0f32, 1.0] { leg(b, v3(s * 0.09, hip, 0.0), leg_l, 0.055, (p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.6 * p.stride, 0.15, pal.body, pal.body, 0.0); }
    b.at(v3(rattle, hip, 0.0), rx(0.08 + 0.7 * dn), |b| {
        b.put(bx([0.0, 0.03, 0.0], [0.24 * g, 0.09, 0.13], pal.body).r(0.6));
        b.put(bx([0.0, 0.26, -0.03], [0.05, 0.5, 0.05], pal.body).r(0.5));
        for i in 0..4 { let w = 0.3 - 0.03 * i as f32; b.put(bx([0.0, 0.44 - 0.075 * i as f32, 0.0], [w * g, 0.032, 0.17], pal.body).r(0.7)); }
        b.put(bx([0.0, 0.5, 0.0], [0.36 * g, 0.05, 0.07], pal.top).r(0.7));
        for s in [-1.0f32, 1.0] { let sw = -(p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.5 * p.stride + if s > 0.0 { st * 2.0 + 1.6 * p.mv.wind } else { 0.3 * st }; long_arm(b, v3(s * 0.19 * g, 0.49, 0.0), s, 0.5 * ak, 0.045, sw, 0.3, 0.08, pal.body, pal.body); }
        let hs = 0.27 * hd.powf(0.7); let f = face(p); let jaw = 0.25 * (p.t * 9.0).sin().max(0.0) * p.a(Anim::Talk) + 0.4 * st + 0.35 * p.mv.wind;
        b.at(v3(rattle, 0.56, 0.02), ry(p.head_yaw) * rx(-p.head_pitch), |b| {
            b.put(bx([0.0, hs * 0.58, 0.0], [hs * 0.9, hs * 0.82, hs], pal.body).r(0.75));
            for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.21, hs * 0.55, hs * 0.47], [hs * 0.26, hs * 0.26, hs * 0.1], 0x15131C).r(0.9)); }
            eyes(b, &BodyDef { glow_eyes: true, ..*d }, pal, &f, hs * 0.55, hs * 0.53, hs * 0.21, hs * 0.06);
            b.at(v3(0.0, hs * 0.2, -hs * 0.2), rx(jaw), |b| { b.put(bx([0.0, -hs * 0.04, hs * 0.38], [hs * 0.6, hs * 0.2, hs * 0.62], pal.body).r(0.5)); b.put(bx([0.0, hs * 0.07, hs * 0.66], [hs * 0.5, hs * 0.06, hs * 0.05], 0x15131C).det()); });
            horns(b, d, pal, hs, hs * 0.95);
        });
    });
}

/// Mostly cloth, mostly absence.
fn shade(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (hd, g, ak) = (pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let dn = down(p); let st = p.strike(); let sway = (p.t * 0.9).sin() * 0.05;
    b.at(v3(0.0, 0.08 + 0.05 * (p.t * 1.1).sin() - 0.05 * dn, 0.0), rx(0.12 * p.stride + 0.2 * st) * rz(sway), |b| {
        for i in 0..5u32 { let k = i as f32 / 4.0; let w = (0.62 - 0.3 * k) * g; let o = (p.t * 1.4 - i as f32 * 0.7).sin() * 0.035 * (1.0 - k);
            b.put(pal.skin(bx([o, 0.12 + 0.17 * i as f32 * (1.0 - 0.6 * dn), -0.04 * p.stride * (1.0 - k)], [w, 0.24, w * 0.72], if i % 2 == 0 { pal.body } else { darken(pal.body, 0.18) }).r(0.75).tp(0.86, AX_Y))); }
        for i in 0..9u32 { let a = i as f32 / 9.0 * TAU; let r = 0.3 * g; b.put(bx([a.sin() * r, 0.02 + 0.03 * (p.t * 2.0 + i as f32 * 1.7).sin(), a.cos() * r * 0.72], [0.09, 0.2, 0.05], darken(pal.body, 0.25)).r(0.5).tp(2.0, AX_Y).rot(ry(a)).det()); }
        let hs = 0.3 * hd.powf(0.7); let f = face(p);
        b.at(v3(0.0, 0.92 - 0.5 * dn, 0.03), ry(p.head_yaw) * rx(-p.head_pitch + 0.12), |b| {
            b.put(pal.skin(bx([0.0, 0.0, -0.02], [hs * 1.12, hs * 1.15, hs * 1.05], pal.body).r(0.85)));
            b.put(bx([0.0, -hs * 0.04, hs * 0.43], [hs * 0.72, hs * 0.78, hs * 0.2], 0x0C0B12).r(0.85));
            eyes(b, d, pal, &f, 0.0, hs * 0.55, hs * 0.17, hs * 0.075); horns(b, d, pal, hs, hs * 0.5);
        });
        for s in [-1.0f32, 1.0] { b.at(v3(s * 0.2 * g, 0.72 - 0.4 * dn, 0.04), rz(s * (0.35 + 0.5 * p.mv.wind)) * rx(-0.35 - st * 1.2 - 0.9 * p.mv.wind), |b| {
            b.put(pal.skin(bx([0.0, -0.16 * ak, 0.0], [0.13, 0.36 * ak, 0.13], pal.body).r(0.7).tp(0.6, AX_Y)));
            for k in [-1.0f32, 0.0, 1.0] { b.put(bx([k * 0.03, -0.4 * ak, 0.0], [0.016, 0.16, 0.016], pal.bone).r(0.4).rot(rz(k * 0.15)).det()); }
        }); }
    });
}

fn spider(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let dn = down(p); let dead = p.a(Anim::Dead); let st = p.strike(); let y = (0.3 * lg) * (1.0 - 0.7 * dn) + 0.02 * p.breath();
    b.at(v3(0.0, y, st * 0.12), rx(-0.35 * p.mv.wind) * rz(dead * PI * 0.98), |b| {
        b.put(pal.skin(bx([0.0, 0.02, 0.02], [0.24 * g, 0.18 * g, 0.28], pal.body).r(0.8)));
        b.put(pal.skin(bx([0.0, 0.1 * tl, -0.32 * tl.max(0.5)], [0.4 * g, 0.36 * g, 0.44 * tl], pal.top).r(0.95)));
        for i in 0..3 { b.put(bx([0.0, 0.1 * tl + 0.18 * g, (-0.2 - 0.1 * i as f32) * tl], [0.1 - 0.02 * i as f32, 0.02, 0.06], pal.accent).r(0.6).em(pal.glow).det()); }
        let hs = 0.2 * hd; let f = face(p);
        b.at(v3(0.0, 0.01, 0.16), ry(p.head_yaw) * rx(-p.head_pitch), |b| {
            b.put(pal.skin(bx([0.0, 0.0, 0.06], [hs, hs * 0.8, hs * 0.8], pal.body).r(0.8))); eyes(b, d, pal, &f, hs * 0.14, 0.06 + hs * 0.41, hs * 0.2, hs * 0.12);
            for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.24, -hs * 0.46, 0.06 + hs * 0.34], [hs * 0.16, hs * 0.42, hs * 0.16], pal.dark).r(0.4).tp(2.6, AX_Y).rot(rx(0.35 - 0.6 * st) * rz(-s * 0.2))); }
        });
        for i in 0..8u32 { let s = if i % 2 == 0 { -1.0f32 } else { 1.0 }; let r = (i / 2) as f32; let gait = (p.phase * 1.6 + r * PI * 0.5 + if s > 0.0 { PI } else { 0.0 }).sin();
            let lift = gait.max(0.0) * 0.4 * p.stride + if i < 2 { 0.9 * p.mv.wind + 0.8 * st } else { 0.0 }; let yaw = s * (0.75 - r * 0.5) + gait * 0.22 * p.stride; let curl = 1.1 * dead;
            b.at(v3(s * 0.1 * g, 0.02, 0.1 - 0.07 * r), ry(-yaw) * rz(s * (0.62 + lift * 0.5 - curl)), |b| {
                b.put(bx([s * 0.17 * lg, 0.0, 0.0], [0.36 * lg, 0.05, 0.05], pal.body).r(0.5));
                b.at(v3(s * 0.34 * lg, 0.0, 0.0), rz(-s * (1.72 + curl * 0.6 - 0.25 * lift)), |b| { b.put(bx([s * 0.24 * lg, 0.0, 0.0], [0.5 * lg, 0.038, 0.038], pal.accent).r(0.5).tp(if s > 0.0 { 0.4 } else { 2.5 }, AX_X)); });
            });
        }
    });
}

/// Body along -Z; the wave of the legs runs down it.
fn centipede(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let n = (8.0 * tl).clamp(5.0, 14.0) as u32; let dead = p.a(Anim::Dead); let st = p.strike(); let rear = 0.75 * p.mv.wind + 0.5 * st;
    let seg = 0.17f32; let w = 0.24 * g; let f = face(p); let y0 = 0.13 * lg * (1.0 - 0.6 * dead);
    for i in 0..n { let k = i as f32; let front = (1.0 - k / 4.0).max(0.0); let y = y0 + rear * 0.42 * front * front; let x = (p.phase * 0.8 + p.t * 0.6 - k * 0.55).sin() * (0.04 + 0.05 * p.stride) * (k / n as f32 + 0.3);
        b.at(v3(x, y, 0.35 - k * seg), rx(-rear * 0.5 * front) * rz(dead * 2.6), |b| { let s = 1.0 - 0.45 * (k / n as f32).powi(3);
            b.put(pal.skin(bx([0.0, 0.0, 0.0], [w * s, 0.13 * g * s, seg * 1.12], if i % 2 == 0 { pal.body } else { pal.top }).r(0.7)));
            b.put(bx([0.0, 0.07 * g * s, 0.0], [w * s * 0.8, 0.03, seg * 0.8], pal.accent).r(0.6).em(pal.glow / 2).det());
            if d.spikes { b.put(bx([0.0, 0.12 * g, 0.0], [0.03, 0.12, 0.05], pal.dark).r(0.3).tp(0.2, AX_Y).det()); }
            for sd in [-1.0f32, 1.0] { let a = (p.phase * 2.2 + k * 0.7 + if sd > 0.0 { 0.6 } else { 0.0 }).sin(); let idle = (p.t * 1.5 - k * 0.6).sin() * 0.06;
                b.at(v3(sd * w * 0.45 * s, 0.0, 0.0), ry(sd * (a * 0.5 * p.stride + idle)) * rz(-sd * (0.45 - a.max(0.0) * 0.4 * p.stride)), |b| b.put(bx([sd * 0.11 * lg, 0.0, 0.0], [0.24 * lg, 0.028, 0.032], pal.accent).r(0.5).tp(if sd > 0.0 { 0.4 } else { 2.5 }, AX_X))); }
            if i == 0 { let hs = 0.24 * hd; b.at(v3(0.0, 0.02, seg * 0.7), ry(p.head_yaw) * rx(-p.head_pitch), |b| {
                b.put(pal.skin(bx([0.0, 0.0, hs * 0.3], [hs * 1.05, hs * 0.66, hs * 0.8], pal.dark).r(0.75))); eyes(b, d, pal, &f, hs * 0.12, hs * 0.71, hs * 0.26, hs * 0.11); mouth(b, &f, [0.0, -hs * 0.14, hs * 0.71], hs * 0.2, 0x15131C);
                for sd in [-1.0f32, 1.0] { b.put(bx([sd * hs * 0.5, -hs * 0.1, hs * 0.75], [hs * 0.12, hs * 0.14, hs * 0.6], pal.bone).r(0.4).tp(0.2, AX_Z).rot(ry(-sd * (0.55 - 0.4 * st - 0.3 * p.mv.wind)))); b.put(bx([sd * hs * 0.35, hs * 0.4, hs * 0.8], [0.018, 0.018, hs * 1.3], pal.accent).r(0.5).rot(rx(-0.6) * ry(sd * (0.35 + 0.15 * (p.t * 3.0 + sd).sin()))).det()); }
            }); }
        });
    }
}

fn worm(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let n = (9.0 * tl).clamp(6.0, 14.0) as u32; let dead = p.a(Anim::Dead); let st = p.strike(); let f = face(p); let r = 0.17 * g;
    let up = (0.3 + 0.7 * p.mv.wind + 0.3 * st) * (1.0 - dead) * (1.0 - p.a(Anim::Sleep));
    for i in 0..n { let k = i as f32; let front = (1.0 - k / 5.0).max(0.0); let hump = ((p.phase * 0.9 + p.t * 0.5 - k * 0.8).sin() * 0.5 + 0.5) * (0.08 + 0.12 * p.stride) * (1.0 - front); let pulse = 1.0 + 0.1 * (p.t * 3.0 - k * 0.9).sin(); let s = (1.0 - 0.6 * (k / n as f32).powi(2)) * pulse;
        b.at(v3((p.t * 0.7 - k * 0.5).sin() * 0.04, r + hump + up * 0.62 * front * front, 0.4 - k * 0.17 - 0.16 * up * front), rx(-0.95 * up * front), |b| {
            b.put(pal.skin(bx([0.0, 0.0, 0.0], [r * 2.0 * s, r * 2.0 * s, 0.24], if i % 3 == 2 { pal.accent } else { pal.body }).r(0.95)));
            if i == 0 { let open = (f.open + 0.8 * st + 0.9 * p.mv.wind + 0.15).min(1.0); let hs = r * 2.1 * hd;
                b.put(bx([0.0, 0.0, 0.1], [hs * 0.86, hs * 0.86, 0.06], 0x2A1420).r(1.0)); eyes(b, d, pal, &f, hs * 0.5, 0.06, hs * 0.3, hs * 0.08);
                for q in 0..6u32 { let a = q as f32 / 6.0 * TAU; b.at(v3(a.sin() * hs * 0.4, a.cos() * hs * 0.4, 0.1), rz(-a) * rx(-(0.15 + 0.85 * open)), |b| { b.put(pal.skin(bx([0.0, 0.0, 0.11], [hs * 0.42, hs * 0.13, 0.24], pal.top).r(0.7).tp(0.4, AX_Z))); b.put(bx([0.0, -hs * 0.09, 0.14], [0.03, 0.07, 0.03], pal.bone).r(0.3).tp(2.4, AX_Y).det()); }); } }
        });
    }
}

fn tentacled(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct)); let dn = down(p); let st = p.strike(); let f = face(p); let n = 8u32; let lift = (0.42 * lg) * (1.0 - 0.7 * dn); let br = 1.0 + 0.04 * p.breath(); let hs = 0.5 * hd.powf(0.6) * g.powf(0.5);
    for i in 0..n { let a = (i as f32 + 0.5) / n as f32 * TAU; let front = a.cos() > 0.3; let reach = if front { 1.4 * p.mv.wind + 1.2 * st } else { 0.0 };
        b.at(v3(a.sin() * 0.16 * g, lift, a.cos() * 0.16 * g), ry(a), |b| { let ph = p.t * 1.7 + p.phase * 0.7 + i as f32 * 1.3;
            chain(b, 0, 5, 0.17 * lg, 0.12 * g, 0.035, &|k| { let mut q = pal.skin(bx([0.0; 3], [0.1; 3], if k % 2 == 0 { pal.body } else { pal.top })).r(0.85); if k == 4 { q = q.em(pal.glow); } q },
                &|k| rx(if k == 0 { -0.95 - reach * 0.7 } else if k < 3 { 0.28 + 0.3 * dn } else { -0.32 } + (ph - k as f32 * 0.8).sin() * (0.14 + 0.16 * p.stride) - reach * 0.12) * rz((ph * 0.7 - k as f32).cos() * 0.12)); }); }
    b.at(v3(0.0, lift + hs * 0.42, 0.0), ry(p.head_yaw * 0.7) * rx(-p.head_pitch * 0.5 - 0.12), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs, hs * 0.92 * br, hs * 0.95], pal.body).r(0.95))); b.put(pal.skin(bx([0.0, hs * 0.36, -hs * 0.22], [hs * 0.86 * br, hs * 0.8, hs * 0.9], pal.top).r(1.0)));
        eyes(b, d, pal, &f, -hs * 0.02, hs * 0.482, hs * 0.25, hs * 0.14); mouth(b, &f, [0.0, -hs * 0.27, hs * 0.48], hs * 0.16, pal.dark); horns(b, d, pal, hs, hs * 0.5);
        for i in 0..4 { b.put(dc([hs * (0.32 - 0.21 * i as f32), hs * 0.3 + 0.03 * (i % 2) as f32, hs * 0.475], hs * 0.05, hs * 0.05, 1, pal.accent).em(pal.glow)); }
    });
}

fn jelly(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let beat = (p.t * 2.1).sin(); let sq = 1.0 + 0.13 * beat; let w = 0.5 * g * hd.powf(0.4); let f = face(p); let dn = down(p);
    b.at(v3(0.0, (0.55 + 0.05 * (p.t * 2.1 - 0.8).sin()) * (1.0 - 0.7 * dn), 0.0), rx(0.3 * p.stride) * rz((p.t * 0.6).sin() * 0.08), |b| {
        b.put(pal.skin(bx([0.0, 0.05, 0.0], [w * sq, 0.24 / sq, w * sq], pal.body).r(1.0).em(pal.glow))); b.put(bx([0.0, 0.14, 0.0], [w * 0.7 * sq, 0.2, w * 0.7 * sq], lighten(pal.top, 0.15)).r(1.0).em(pal.glow));
        eyes(b, d, pal, &f, 0.04, w * 0.5 * sq, w * 0.18, w * 0.08); mouth(b, &f, [0.0, -0.03, w * 0.5 * sq], w * 0.1, pal.dark);
        for i in 0..8u32 { let a = i as f32 / 8.0 * TAU + 0.2; let r = w * 0.36 * sq; let long = i % 2 == 0; b.at(v3(a.sin() * r, -0.05, a.cos() * r), Quat::IDENTITY, |b| chain(b, 0, if long { 5 } else { 3 }, 0.13 * tl, if long { 0.05 } else { 0.09 }, 0.02, &|k| bx([0.0; 3], [0.1; 3], if k % 2 == 0 { pal.accent } else { pal.body }).r(0.9).em(pal.glow / 2), &|k| rx((p.t * 1.9 - k as f32 * 0.7 + i as f32).sin() * 0.24 + 0.2 * p.stride) * rz((p.t * 1.5 - k as f32 * 0.6 + i as f32 * 2.0).cos() * 0.2 - a.sin() * 0.5 * p.mv.wind))); }
    });
}

/// A face and nothing behind it. It always turns toward what it looks at.
fn mask(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let hs = 0.42 * pc(d.head_pct); let f = face(p); let st = p.strike(); let dead = p.a(Anim::Dead); let y = 0.95 + 0.07 * (p.t * 1.2).sin() - 0.75 * dead;
    b.at(v3(0.0, y, 0.25 * st), ry(p.head_yaw * 1.3) * rx(-p.head_pitch - 1.4 * dead) * rz((p.t * 0.5).sin() * 0.1 + p.mv.wind * 0.5), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs, hs * 1.28, hs * 0.2], pal.body).r(0.7))); b.put(pal.skin(bx([0.0, hs * 0.38, hs * 0.05], [hs * 0.9, hs * 0.42, hs * 0.2], pal.top).r(0.7))); b.put(bx([0.0, -hs * 0.02, hs * 0.15], [hs * 0.13, hs * 0.34, hs * 0.14], pal.body).r(0.6).tp(0.6, AX_Y));
        b.put(bx([0.0, 0.0, -hs * 0.12], [hs * 0.86, hs * 1.1, hs * 0.06], 0x100E16).r(0.7));
        eyes(b, d, pal, &f, hs * 0.13, hs * 0.115, hs * 0.23, hs * 0.13); mouth(b, &f, [0.0, -hs * 0.34, hs * 0.112], hs * 0.2, pal.dark); horns(b, d, pal, hs, hs * 0.6);
        for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.3, -hs * 0.14, hs * 0.112], hs * 0.035, hs * 0.13, 1, pal.accent).em(pal.glow)); }
        for i in 0..5u32 { let x = hs * (-0.4 + 0.2 * i as f32); b.at(v3(x, -hs * 0.55, -hs * 0.05), Quat::IDENTITY, |b| chain(b, 0, 3, 0.12 * pc(d.tail_pct).max(0.2), 0.05, 0.02, &|_| bx([0.0; 3], [0.1; 3], pal.accent).r(0.6), &|k| rx(0.2 + (p.t * 1.6 - k as f32 * 0.6 + i as f32).sin() * 0.22 + 0.4 * p.stride))); }
    });
}

/// Many small ones that agree on a shape.
fn swarm(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let g = pc(d.girth_pct); let n = 26u32; let tight = 1.0 - 0.45 * p.mv.wind - 0.2 * p.strike(); let dead = p.a(Anim::Dead);
    for i in 0..n { let (a, e, r0) = (hash01(p.seed ^ (i * 7 + 1)) * TAU, hash01(p.seed ^ (i * 13 + 5)) * 2.0 - 1.0, hash01(p.seed ^ (i * 31 + 9))); let sp = 1.2 + 1.6 * r0; let ang = a + p.t * sp; let r = (0.18 + 0.32 * r0.sqrt()) * g * tight; let flat = (1.0 - e * e).sqrt();
        let c = v3(ang.sin() * r * flat, (0.55 + e * 0.34 * g * tight + (p.t * 3.0 + a).sin() * 0.05) * (1.0 - 0.92 * dead), ang.cos() * r * flat + 0.3 * p.strike());
        b.at(c, ry(ang + 1.57), |b| { let s = 0.065 + 0.035 * r0; b.put(bx([0.0, 0.0, 0.0], [s, s * 0.8, s * 1.4], if i % 3 == 0 { pal.accent } else { pal.body }).r(0.8).em(pal.glow));
            let fl = (p.t * 34.0 + a * 9.0).sin() * 0.8; for sd in [-1.0f32, 1.0] { b.put(bx([sd * s * 0.8, s * 0.35, 0.0], [s * 1.2, 0.008, s * 0.8], pal.top).r(0.5).rot(rz(sd * fl)).det()); }
            if i % 4 == 0 { b.put(dc([0.0, s * 0.1, s * 0.72], s * 0.22, s * 0.22, 1, if d.glow_eyes { pal.glow_col } else { pal.eye }).em(if d.glow_eyes { 200 } else { (b.shine * 120.0) as u8 })); } }); }
}

/// Still, it is a tree. Moving, its roots remember how to walk.
fn treant(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let st = p.strike(); let dead = p.a(Anim::Dead); let f = face(p); let awake = p.stride.max(p.mv.wind).max(st); let y = 0.42 * lg; let sway = (p.t * 0.6).sin() * 0.03;
    for i in 0..5u32 { let a = i as f32 / 5.0 * TAU + 0.3; let w = (p.phase + i as f32 * 1.26).sin() * p.stride; b.at(v3(a.sin() * 0.13 * g, y, a.cos() * 0.13 * g), ry(a) * rx(-0.5 - 0.35 * w), |b| { b.put(pal.skin(bx([0.0, -0.17 * lg, 0.0], [0.15 * g, 0.4 * lg, 0.15 * g], pal.body).r(0.5))); b.at(v3(0.0, -0.34 * lg, 0.0), rx(0.75), |b| b.put(pal.skin(bx([0.0, -0.1 * lg, 0.0], [0.11 * g, 0.26 * lg, 0.11 * g], pal.dark).r(0.5).tp(1.7, AX_Y)))); }); }
    b.at(v3(0.0, y, 0.0), rx(0.1 * p.stride + 1.45 * dead) * rz(sway), |b| {
        b.put(pal.skin(bx([0.0, 0.42, 0.0], [0.42 * g, 0.95, 0.36 * g], pal.body).r(0.45).tp(0.82, AX_Y))); b.put(pal.skin(bx([0.08 * g, 0.3, 0.05], [0.24 * g, 0.6, 0.36 * g], darken(pal.body, 0.12)).r(0.5)));
        eyes(b, d, pal, &f, 0.62, 0.185 * g, 0.09 * g, 0.045 * hd); mouth(b, &f, [0.0, 0.46, 0.186 * g], 0.09, 0x1A1410);
        for s in [-1.0f32, 1.0] { let sw = 0.15 + (p.phase + s).sin() * 0.3 * p.stride + st * 1.6 + 1.7 * p.mv.wind; long_arm(b, v3(s * 0.23 * g, 0.78, 0.0), s, 0.85 * ak, 0.12, sw, 0.35, 0.3 * (1.0 - awake) + 0.15, pal.body, pal.dark); }
        b.at(v3(0.0, 0.95, 0.0), Quat::IDENTITY, |b| { for i in 0..7u32 { let a = i as f32 * 2.4; let r = if i == 0 { 0.0 } else { 0.27 * hd * g.sqrt() }; let s = (0.42 - 0.02 * i as f32) * hd; b.put(pal.skin(bx([a.sin() * r, 0.14 + 0.09 * (i % 3) as f32 + 0.012 * (p.t * 1.3 + a).sin(), a.cos() * r], [s, s * 0.72, s], if i % 2 == 0 { pal.top } else { pal.accent }).r(0.8)).fl(F_FUR)); } horns(b, d, pal, 0.4, 0.2); });
    });
}

/// Boulders that hold together out of stubbornness.
fn golem(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let st = p.strike(); let dead = p.a(Anim::Dead); let dn = down(p); let f = face(p); let leg_l = 0.4 * lg; let hip = leg_l * (1.0 - 0.7 * dn) + (p.phase * 2.0).sin().abs() * 0.03 * p.stride; let fl = |i: f32| (p.t * 1.3 + i * 1.7).sin() * 0.012; let core = if pal.glow > 0 { pal.glow } else { 90 };
    for s in [-1.0f32, 1.0] { let w = (p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * p.stride; b.at(v3(s * 0.17 * g, hip, 0.0), rx(-w * 0.5), |b| { b.put(pal.skin(bx([0.0, -leg_l * 0.3, 0.0], [0.2 * g, leg_l * 0.55, 0.2 * g], pal.body).r(0.25))); b.put(pal.skin(bx([0.0, -leg_l * 0.8, 0.03], [0.26 * g, leg_l * 0.4, 0.3 * g], pal.top).r(0.25))); }); }
    b.at(v3(0.0, hip, 0.0), rx(0.1 + 0.8 * dead) * rz((p.phase).sin() * 0.05 * p.stride), |b| {
        b.put(pal.skin(bx([0.0, 0.12 + fl(0.0), 0.0], [0.42 * g, 0.24, 0.3 * g], pal.body).r(0.3))); b.put(bx([0.0, 0.33, 0.02], [0.24 * g, 0.24, 0.24 * g], pal.glow_col).r(0.6).em(core)); b.put(pal.skin(bx([0.0, 0.48 + fl(1.0), 0.0], [0.72 * g, 0.36, 0.42 * g], pal.top).r(0.3)));
        for (i, (x, y, z, s)) in [(-0.24, 0.62, 0.1, 0.2), (0.26, 0.6, -0.08, 0.24), (0.05, 0.66, -0.16, 0.18)].into_iter().enumerate() { b.put(pal.skin(bx([x * g, y + fl(i as f32), z], [s, s * 0.8, s], if i == 1 { pal.accent } else { pal.body }).r(0.3).rot(ry(i as f32) * rz(0.3))).det()); }
        for s in [-1.0f32, 1.0] { let sw = -(p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.35 * p.stride + 1.9 * p.mv.wind + 1.3 * st; b.at(v3(s * 0.46 * g, 0.55, 0.0), rx(-sw) * rz(s * 0.1), |b| { b.put(pal.skin(bx([0.0, -0.13 * ak, 0.0], [0.22, 0.28 * ak, 0.22], pal.body).r(0.3))); b.put(pal.skin(bx([0.0, -0.36 * ak + fl(s), 0.0], [0.26, 0.2 * ak, 0.26], pal.top).r(0.3))); b.put(pal.skin(bx([0.0, -0.58 * ak + fl(s + 3.0), 0.02], [0.32, 0.26, 0.32], pal.body).r(0.3))); }); }
        let hs = 0.3 * hd; b.at(v3(0.0, 0.7 + fl(5.0), 0.1), ry(p.head_yaw) * rx(-p.head_pitch), |b| { b.put(pal.skin(bx([0.0, hs * 0.3, 0.0], [hs, hs * 0.75, hs * 0.9], pal.body).r(0.3))); eyes(b, d, pal, &f, hs * 0.34, hs * 0.452, hs * 0.22, hs * 0.1); mouth(b, &f, [0.0, hs * 0.1, hs * 0.452], hs * 0.16, pal.dark); horns(b, d, pal, hs, hs * 0.68); });
    });
}

fn dragon(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, tl, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let fly = p.a(Anim::Fly); let dn = down(p); let st = p.strike(); let f = face(p); let breath = p.breath();
    let leg_l = 0.34 * lg; let y = leg_l * (1.0 - 0.8 * dn) + 0.12 + 0.05 * fly * (p.t * 5.0).sin(); let fire = matches!(p.mv.kind, 5 | 6) as u32 as f32; let glow = ((p.mv.wind.max(st) * fire) * 220.0) as u8;
    b.at(v3(0.0, y, 0.0), rx(-0.15 * p.mv.wind) * rz(1.3 * p.a(Anim::Dead)), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [0.36 * g, 0.34 * g * (1.0 + 0.03 * breath), 0.72], pal.body).r(0.7))); b.put(bx([0.0, -0.09 * g, 0.04], [0.28 * g, 0.2 * g, 0.66], pal.belly).r(0.7).em(glow / 3));
        for i in 0..5 { b.put(bx([0.0, 0.2 * g, 0.26 - 0.14 * i as f32], [0.04, 0.13, 0.09], pal.accent).r(0.3).tp(0.2, AX_Y).rot(rx(-0.4)).det()); }
        for (i, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() { let a = (p.phase + if i == 0 || i == 3 { 0.0 } else { PI }).sin() * 0.55 * p.stride * (1.0 - fly) - 0.9 * fly * sz; leg(b, v3(sx * 0.16 * g, -0.04, sz * 0.24), leg_l + 0.08, 0.11 * g.sqrt(), a, 0.35, pal.body, pal.dark, sx * 0.08); }
        // wings: folded on the ground, beating in the air, thrown wide in a tell
        let fold = ((1.0 - fly) * (1.0 - 0.9 * p.mv.wind)).clamp(0.0, 1.0); let flap = (p.t * 5.0).sin() * 0.7 * fly + 0.35 * p.mv.wind + 0.05 * breath;
        for s in [-1.0f32, 1.0] { b.at(v3(s * 0.15 * g, 0.15 * g, 0.12), Quat::IDENTITY, |b| wing(b, s, 1.25, 0.6, fold, flap, pal.accent, pal.top)); }
        b.at(v3(0.0, 0.04, -0.34), Quat::IDENTITY, |b| tail(b, 0.95 * tl, 0.17 * g.sqrt(), 5, 0.12 - 0.3 * dn, (p.t * 1.4).sin() * 0.28, pal.body, pal.accent, pal));
        // neck: an S that draws back before it strikes
        fn neck(b: &mut Builder, i: u32, n: u32, len: f32, w: f32, bend: &dyn Fn(u32) -> f32, pal: &Pal, glow: u8, end: &mut dyn FnMut(&mut Builder)) {
            b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, 0.0, len) }, rx(bend(i)), |b| { if i < n { b.put(pal.skin(bx([0.0, 0.0, len * 0.5], [w, w, len * 1.3], if i % 2 == 0 { pal.body } else { pal.top }).r(0.8).em(glow / 4))); neck(b, i + 1, n, len, w * 0.93, bend, pal, glow, end); } else { end(b); } });
        }
        let hs = 0.26 * hd; let back = 0.5 * p.mv.wind - 0.5 * st; let slp = p.a(Anim::Sleep);
        b.at(v3(0.0, 0.08, 0.32), ry(p.head_yaw * 0.6), |b| neck(b, 0, 4, 0.15 * nk, 0.19 * g.sqrt(), &|i| match i { 0 => -0.85 + 1.0 * slp - back * 0.4, 1 | 2 => 0.05 - back * 0.3 + 0.03 * (p.t * 1.2 - i as f32).sin(), _ => 0.75 - 0.9 * slp + back * 0.9 } , pal, glow, &mut |b| b.at(Vec3::ZERO, rx(0.12 - p.head_pitch) * ry(p.head_yaw * 0.4), |b| {
            b.put(pal.skin(bx([0.0, 0.02, hs * 0.3], [hs, hs * 0.8, hs * 1.05], pal.body).r(0.6))); b.put(pal.skin(bx([0.0, -0.0, hs * 1.05], [hs * 0.66, hs * 0.42, hs * 0.85], pal.top).r(0.55)));
            let open = (f.open * 0.4 + 0.55 * p.mv.wind + 0.6 * st).min(0.9); b.at(v3(0.0, -hs * 0.2, hs * 0.4), rx(open), |b| { b.put(pal.skin(bx([0.0, -hs * 0.06, hs * 0.5], [hs * 0.58, hs * 0.16, hs * 0.98], pal.belly).r(0.5))); if glow > 0 { b.put(bx([0.0, hs * 0.05, hs * 0.4], [hs * 0.4, hs * 0.06, hs * 0.7], pal.glow_col).r(0.8).em(glow)); } });
            for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.2, hs * 0.16, hs * 1.4], [hs * 0.08; 3], pal.dark).r(1.0).det()); }
            eyes(b, d, pal, &f, hs * 0.2, hs * 0.83, hs * 0.36, hs * 0.13); horns(b, d, pal, hs, hs * 0.42); ears(b, d, pal, p, hs, hs * 0.4);
        })));
    });
}

fn centaur(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g, ak) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let dn = down(p); let st = p.strike(); let leg_l = 0.5 * lg; let y = leg_l * (1.0 - 0.8 * dn) + (p.phase * 2.0).sin() * 0.03 * p.stride;
    b.at(v3(0.0, y + 0.15 * g, 0.0), rx(-0.35 * p.mv.wind * (p.mv.kind == 2) as u32 as f32) * rz(1.4 * p.a(Anim::Dead)), |b| {
        b.put(pal.skin(bx([0.0, 0.0, -0.12], [0.34 * g, 0.34 * g, 0.74], pal.body).r(0.65)));
        for (i, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() { let a = (p.phase + if i == 0 || i == 3 { 0.0 } else { PI }).sin() * 0.6 * p.stride; leg(b, v3(sx * 0.13 * g, -0.08, -0.12 + sz * 0.28), leg_l + 0.08, 0.09 * g.sqrt(), a, 0.2, pal.body, pal.dark, 0.0); }
        b.at(v3(0.0, 0.1, -0.48), Quat::IDENTITY, |b| tail(b, 0.45 * tl, 0.1, 3, -0.5, (p.t * 2.0).sin() * 0.25, pal.dark, pal.accent, pal));
        b.at(v3(0.0, 0.1, 0.2), rx(0.06 + 0.12 * p.stride), |b| {
            b.put(pal.skin(bx([0.0, 0.2, 0.0], [0.28 * g, 0.44, 0.2], pal.top).r(0.6))); b.put(bx([0.0, 0.04, 0.0], [0.32 * g, 0.08, 0.25], pal.accent).r(0.5));
            for s in [-1.0f32, 1.0] { let sw = (p.phase + s).sin() * 0.25 * p.stride + if s > 0.0 { 1.8 * st + 1.5 * p.mv.wind } else { 0.8 * p.mv.wind }; long_arm(b, v3(s * 0.19 * g, 0.38, 0.0), s, 0.46 * ak, 0.075, sw, 0.35, 0.1, pal.top, pal.dark); }
            b.at(v3(0.0, 0.45, 0.02), Quat::IDENTITY, |b| head(b, d, pal, p, 0.27 * hd.powf(0.7), 0.0));
        });
    });
}

/// What any plan may wear on top of its own shape. `size` = the raw model's width, height and length.
pub fn trims(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, size: Vec3) {
    let face_at = b.face;
    if d.bones { for i in 0..4 { let k = i as f32 / 3.0; b.put(bx([0.0, size.y * (0.42 + 0.05 * (k * PI).sin()), size.z * (0.22 - 0.4 * k)], [size.x * 0.86, size.y * 0.035, size.z * 0.045], pal.bone).r(0.7)); } }
    if d.veil > 0 { let v = pc(d.veil); let n = 4 + (v * 8.0) as u32;
        for i in 0..n { let a = i as f32 / n as f32 * TAU + 0.4; let (x, z) = (a.sin() * size.x * 0.46, a.cos() * size.z.min(size.x * 2.0) * 0.42); let len = size.y * (0.2 + 0.4 * v) * (0.7 + 0.5 * hash01(p.seed ^ i)); let w = (size.x * 0.24).clamp(0.03, 0.3);
            b.at(v3(x, size.y * 0.74, z), ry(a), |b| chain(b, 0, 3, len / 3.0, w, w * 0.6, &|k| bx([0.0; 3], [0.1; 3], if k == 1 { pal.accent } else { darken(pal.top, 0.2) }).r(0.5), &|k| rx(-0.1 + (p.t * 1.4 - k as f32 * 0.7 + i as f32).sin() * 0.1 + 0.3 * p.stride))); } }
    if d.heads > 0 && let Some((_, [y, z, gap, r])) = face_at { let hs = (gap * 3.4).max(r * 4.0);
        for i in 0..d.heads.min(4) as u32 { let s = if i % 2 == 0 { -1.0f32 } else { 1.0 }; let o = 1.0 + (i / 2) as f32 * 0.7; let t = p.t * (0.7 + 0.13 * i as f32) + i as f32 * 2.0;
            // set against the body, each one looking its own way
            b.at(v3(s * (hs * 1.05 * o), size.y * 0.82 + 0.03 * t.sin() - hs * 0.2 * o, size.z * 0.18), rz(-s * 0.3) * ry(s * 0.35 + 0.35 * t.sin()), |b| {
                b.put(pal.skin(bx([0.0, -hs * 0.5, -hs * 0.2], [hs * 0.4, hs * 0.8, hs * 0.4], pal.body).r(0.7))); b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs * 0.86, hs * 0.86, hs * 0.86], pal.body).r(0.6)));
                eyes(b, &BodyDef { eyes: d.eyes.min(2), ..*d }, pal, &face(p), hs * 0.08, hs * 0.432, gap, r); }); let _ = (y, z); } }
    if d.carry.is_some() { carried(b, d.carry.as_str(), pal, p, size); }
}

fn carried(b: &mut Builder, what: &str, pal: &Pal, p: &Pose, size: Vec3) {
    let swing = (p.t * 1.8).sin() * 0.14 + 0.2 * p.stride * (p.phase).sin(); let k = (size.y * 0.5).clamp(0.25, 1.4); let hand = v3(size.x * 0.62 + 0.04, size.y * 0.52, size.z * 0.2);
    match what {
        "lantern" => b.at_s(hand, rx(swing), k, |b| { b.put(bx([0.0, -0.08, 0.0], [0.02, 0.16, 0.02], 0x3A342E).r(0.5)); b.put(bx([0.0, -0.27, 0.0], [0.17, 0.22, 0.17], 0xFFD58A).r(0.5).em(230)); for y in [-0.15, -0.39] { b.put(bx([0.0, y, 0.0], [0.2, 0.035, 0.2], 0x3A342E).r(0.4)); } }),
        "bell" => b.at_s(hand, rx(swing * 1.6), k, |b| { b.put(bx([0.0, -0.16, 0.0], [0.24, 0.24, 0.24], 0xB08D3E).r(0.6).tp(0.55, AX_Y).fl(F_GLOSS)); b.put(bx([0.0, -0.3, 0.0], [0.07; 3], 0x5A4622).r(1.0)); }),
        "chains" => for s in [-1.0f32, 1.0] { b.at(v3(s * size.x * 0.5, size.y * 0.6, 0.0), Quat::IDENTITY, |b| chain(b, 0, 6, size.y * 0.09, 0.05 * k, 0.05 * k, &|i| bx([0.0; 3], [0.1; 3], if i % 2 == 0 { 0x6A6A72 } else { 0x4A4A52 }).r(0.8).fl(F_GLOSS), &|i| rx((p.t * 1.5 - i as f32 * 0.5 + s).sin() * 0.1 + 0.15 * p.stride))); },
        "crown" => b.at_s(v3(0.0, size.y * 1.0, size.z * 0.1), Quat::IDENTITY, k, |b| for i in 0..7u32 { let a = i as f32 / 7.0 * TAU; b.put(bx([a.sin() * 0.14, 0.05, a.cos() * 0.14], [0.06, 0.16, 0.03], 0xD9A441).r(0.3).tp(0.3, AX_Y).rot(ry(a)).fl(F_GLOSS)); }),
        "cage" => b.at_s(hand, rx(swing), k, |b| { for i in 0..8u32 { let a = i as f32 / 8.0 * TAU; b.put(bx([a.sin() * 0.13, -0.24, a.cos() * 0.13], [0.018, 0.34, 0.018], 0x4A4A52).r(0.5)); } for y in [-0.06, -0.42] { b.put(bx([0.0, y, 0.0], [0.3, 0.03, 0.3], 0x3E3E46).r(0.8)); } b.put(bx([0.0, -0.28 + 0.03 * (p.t * 3.0).sin(), 0.0], [0.08; 3], pal.glow_col).r(1.0).em(200)); }),
        "scythe" => b.at_s(hand, rx(-0.25 - 1.2 * p.strike() - 0.8 * p.mv.wind) * rz(-0.15), k, |b| { b.put(bx([0.0, 0.1, 0.0], [0.045, 1.5, 0.045], 0x5A4632).r(0.5)); b.put(bx([0.0, 0.82, 0.3], [0.03, 0.12, 0.7], 0xB9BEC6).r(0.3).tp(0.15, AX_Z).rot(rx(0.25)).fl(F_GLOSS)); }),
        "umbrella" => b.at_s(hand, rz(-0.1 + swing * 0.3), k, |b| { b.put(bx([0.0, 0.35, 0.0], [0.03, 1.1, 0.03], 0x3A342E).r(0.5)); b.put(bx([0.0, 0.95, 0.0], [0.95, 0.18, 0.95], pal.accent).r(1.0).tp(0.25, AX_Y)); }),
        "music_box" => b.at_s(v3(0.0, size.y * 0.45, size.z * 0.55 + 0.08), Quat::IDENTITY, k, |b| { b.put(bx([0.0, 0.0, 0.0], [0.26, 0.15, 0.18], 0x7A4B2E).r(0.3)); b.at(v3(0.15, 0.0, 0.0), rx(p.t * 2.5), |b| b.put(bx([0.03, 0.05, 0.0], [0.02, 0.12, 0.02], 0xD9A441).r(0.5))); }),
        "candle" => b.at_s(hand, Quat::IDENTITY, k, |b| { b.put(bx([0.0, 0.0, 0.0], [0.07, 0.2, 0.07], 0xEFE6D2).r(0.6)); b.put(bx([0.0, 0.15, 0.0], [0.05, 0.1 + 0.02 * (p.t * 11.0).sin(), 0.05], 0xFFB84D).r(1.0).tp(0.3, AX_Y).em(255)); }),
        "antler_tree" => b.at_s(v3(0.0, size.y * 0.96, 0.0), Quat::IDENTITY, k, |b| { for i in 0..5u32 { let a = i as f32 / 5.0 * TAU; b.at(Vec3::ZERO, ry(a) * rx(0.5), |b| { b.put(bx([0.0, 0.22, 0.0], [0.05, 0.46, 0.05], pal.bone).r(0.5).tp(0.4, AX_Y)); b.put(bx([0.0, 0.46, 0.0], [0.16, 0.12, 0.16], pal.accent).r(0.9).fl(F_FUR)); }); } }),
        _ => b.at_s(hand, rx(swing), k, |b| b.put(bx([0.0, -0.08, 0.0], [0.1, 0.18, 0.1], pal.accent).r(0.6))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NEW: [BodyPlan; 14] = [BodyPlan::Stalker, BodyPlan::Spider, BodyPlan::Centipede, BodyPlan::Tentacled, BodyPlan::Mask, BodyPlan::Treant, BodyPlan::Golem, BodyPlan::Dragon, BodyPlan::Jelly, BodyPlan::Swarm, BodyPlan::Centaur, BodyPlan::Worm, BodyPlan::Skeletal, BodyPlan::Shade];
    #[test]
    fn every_new_plan_builds_in_every_pose_with_every_trim() {
        for plan in NEW { for (i, carry) in ["", "lantern", "bell", "chains", "crown", "cage", "scythe", "umbrella", "music_box", "candle", "antler_tree"].iter().enumerate() {
            let d = BodyDef { plan, heads: (i % 3) as u8, bones: i % 2 == 0, veil: (i * 10) as u8, twitch: (i * 9) as u8, mouth: (i % 6) as u8, carry: Sym::new(carry), hover: (i % 4) as u8, ..Default::default() };
            let pal = Pal::from_look(&Look::default(), &Props::EMPTY);
            for a in [Anim::Idle, Anim::Walk, Anim::Run, Anim::Fly, Anim::Attack, Anim::Sleep, Anim::Dead] { for kind in 0..=16u8 {
                let mut p = Pose::still(3, 1.7 + kind as f32).with(a); p.mv = Tell { kind, wind: 0.7, act: 0.3, dark: 1.0 };
                let mut out = Vec::new(); let mut b = Builder::new(&mut out, 1024, Xf::ID, 1.0); creature(&mut b, &d, &pal, &p);
                assert!(out.len() > 8 && out.len() < 400, "{plan:?} {carry} {a:?}: {} parts", out.len()); assert!(out.iter().all(|q| q.pos.iter().chain(&q.half).all(|v| v.is_finite() && v.abs() < 20.0)), "{plan:?} {a:?}"); } } } }
    }
    #[test] fn moves_have_indices() { assert_eq!(move_index("charge"), 1); assert_eq!(move_index("enrage"), 16); assert_eq!(move_index("nope"), 0); }
}
