//! The fourteen stranger body plans, the trims every plan may wear (extra heads, bones, veil, carried things) and the
//! whole-body part of a move's wind-up. Models face +Z with their feet at y = 0, like `body.rs`.
use super::body::*;
use super::*;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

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
#[inline] pub(super) fn down(p: &Pose) -> f32 { p.a(Anim::Dead).max(p.a(Anim::Sleep) * 0.8) }

pub fn build(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    // these bodies say themselves which part shines and how much; the species' glow would bleach every shining part to white
    b.glow = b.glow.min(20);
    if b.grim { match d.plan {
        BodyPlan::Stalker => return horror::stalker(b, d, pal, p), BodyPlan::Skeletal => return horror::skeletal(b, d, pal, p), BodyPlan::Shade => return horror::shade(b, d, pal, p), BodyPlan::Mask => return horror::mask(b, d, pal, p), BodyPlan::Centipede => return horror::centipede(b, d, pal, p), BodyPlan::Spider => return horror::spider(b, d, pal, p),
        BodyPlan::Treant => return horror::treant(b, d, pal, p), BodyPlan::Swarm => return horror::swarm(b, d, pal, p), BodyPlan::Jelly => return horror::jelly(b, d, pal, p), BodyPlan::Tentacled => return horror::tentacled(b, d, pal, p), BodyPlan::Centaur => return horror::centaur(b, d, pal, p), _ => {} } }
    match d.plan {
        BodyPlan::Stalker => stalker(b, d, pal, p), BodyPlan::Skeletal => skeletal(b, d, pal, p), BodyPlan::Shade => shade(b, d, pal, p), BodyPlan::Spider => spider(b, d, pal, p),
        BodyPlan::Centipede => centipede(b, d, pal, p), BodyPlan::Worm => worm(b, d, pal, p), BodyPlan::Tentacled => tentacled(b, d, pal, p), BodyPlan::Jelly => jelly(b, d, pal, p),
        BodyPlan::Mask => mask(b, d, pal, p), BodyPlan::Swarm => swarm(b, d, pal, p), BodyPlan::Treant => treant(b, d, pal, p), BodyPlan::Golem => golem(b, d, pal, p),
        BodyPlan::Dragon => dragon(b, d, pal, p), BodyPlan::Centaur => centaur(b, d, pal, p), _ => {}
    }
}

/// A chain of boxes, each hung on the end of the last. `f(i)` = rotation of joint i.
pub(super) fn chain(b: &mut Builder, i: u32, n: u32, len: f32, w0: f32, w1: f32, col: &dyn Fn(u32) -> P, f: &dyn Fn(u32) -> Quat) {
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
        blush(b, pal, pal.body, hs * 0.34, hs * 0.433, hs * 0.27, hs * 0.07);
        if d.mane { b.put(bx([0.0, hs * 0.86, -hs * 0.08], [hs * 0.96, hs * 0.42, hs * 0.92], pal.accent).r(0.8).fl(F_FUR)); b.put(bx([0.0, hs * 0.4, -hs * 0.36], [hs * 0.98, hs * 1.0, hs * 0.36], pal.accent).r(0.8).fl(F_FUR)); }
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
        for i in 0..13u32 { let a = i as f32 / 13.0 * TAU; let r = 0.285 * g; b.put(bx([a.sin() * r, 0.01 + 0.03 * (p.t * 2.0 + i as f32 * 1.7).sin(), a.cos() * r * 0.72], [0.1 * g, 0.2 + 0.07 * hash01(i), 0.035], darken(pal.body, 0.12 + 0.12 * (i % 2) as f32)).r(0.6).tp(2.6, AX_Y).rot(ry(a) * rx(-0.12)).det()); }
        let hs = 0.3 * hd.powf(0.7); let f = face(p);
        b.at(v3(0.0, 0.92 - 0.5 * dn, 0.03), ry(p.head_yaw) * rx(-p.head_pitch + 0.12), |b| {
            b.put(pal.skin(bx([0.0, 0.0, -0.02], [hs * 1.12, hs * 1.15, hs * 1.05], pal.body).r(0.85)));
            b.put(pal.skin(bx([0.0, hs * 0.1, hs * 0.3], [hs * 0.98, hs * 0.96, hs * 0.44], darken(pal.body, 0.1)).r(0.9))); b.put(dc([0.0, -hs * 0.02, hs * 0.524], hs * 0.34, hs * 0.4, SH_DISC, if pal.cute { mix(lighten(pal.body, 0.55), 0xE8B9A0, 0.35) } else { 0x0C0B12 }));
            if pal.cute { mouth(b, &f, [0.0, -hs * 0.2, hs * 0.536], hs * 0.09, pal.dark); for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.2, -hs * 0.1, hs * 0.53], hs * 0.055, hs * 0.04, SH_DISC, 0xE09A8C)); } b.put(bx([0.0, hs * 0.36, hs * 0.44], [hs * 0.72, hs * 0.2, hs * 0.22], lighten(pal.accent, 0.35)).r(0.9)); }
            eyes(b, d, pal, &f, 0.0, hs * 0.535, hs * 0.15, hs * 0.085); horns(b, d, pal, hs, hs * 0.5);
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
        for i in 0..3 { b.put(bx([0.0, 0.1 * tl + 0.18 * g, (-0.2 - 0.1 * i as f32) * tl], [0.1 - 0.02 * i as f32, 0.02, 0.06], pal.accent).r(0.6).em(pal.glow / 3).det()); }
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
            b.put(bx([0.0, 0.07 * g * s, 0.0], [w * s * 0.8, 0.03, seg * 0.8], pal.accent).r(0.6).em(pal.glow / 6).det());
            if d.spikes { b.put(bx([0.0, 0.12 * g, 0.0], [0.03, 0.12, 0.05], pal.dark).r(0.3).tp(0.2, AX_Y).det()); }
            for sd in [-1.0f32, 1.0] { let a = (p.phase * 2.2 + k * 0.7 + if sd > 0.0 { 0.6 } else { 0.0 }).sin(); let idle = (p.t * 1.5 - k * 0.6).sin() * 0.06;
                b.at(v3(sd * w * 0.45 * s, 0.0, 0.0), ry(sd * (a * 0.5 * p.stride + idle)) * rz(-sd * (0.45 - a.max(0.0) * 0.4 * p.stride)), |b| b.put(bx([sd * 0.11 * lg, 0.0, 0.0], [0.24 * lg, 0.028, 0.032], pal.accent).r(0.5).tp(if sd > 0.0 { 0.4 } else { 2.5 }, AX_X))); }
            if i == 0 { let hs = 0.24 * hd; b.at(v3(0.0, 0.02, seg * 0.7), ry(p.head_yaw) * rx(-p.head_pitch), |b| {
                b.put(pal.skin(bx([0.0, 0.0, hs * 0.3], [hs * 1.05, hs * 0.66, hs * 0.8], if pal.cute { pal.top } else { pal.dark }).r(0.75))); eyes(b, d, pal, &f, hs * 0.12, hs * 0.71, hs * 0.26, hs * 0.11); mouth(b, &f, [0.0, -hs * 0.14, hs * 0.71], hs * 0.2, 0x15131C);
                for sd in [-1.0f32, 1.0] { b.put(bx([sd * hs * 0.5, -hs * 0.1, hs * 0.75], [hs * 0.12, hs * 0.14, hs * 0.6], pal.bone).r(0.4).tp(0.2, AX_Z).rot(ry(-sd * (0.55 - 0.4 * st - 0.3 * p.mv.wind)))); b.put(bx([sd * hs * 0.35, hs * 0.4, hs * 0.8], [0.018, 0.018, hs * 1.3], pal.accent).r(0.5).rot(rx(-0.6) * ry(sd * (0.35 + 0.15 * (p.t * 3.0 + sd).sin()))).det()); }
            }); }
        });
    }
}

fn worm(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let n = (9.0 * tl).clamp(6.0, 14.0) as u32; let dead = p.a(Anim::Dead); let st = p.strike(); let f = face(p); let r = 0.17 * g;
    let up = (if d.wings { 0.08 } else { 0.3 } + 0.7 * p.mv.wind + 0.3 * st) * (1.0 - dead) * (1.0 - p.a(Anim::Sleep));
    for i in 0..n { let k = i as f32; let front = (1.0 - k / 5.0).max(0.0); let hump = ((p.phase * 0.9 + p.t * 0.5 - k * 0.8).sin() * 0.5 + 0.5) * (0.08 + 0.12 * p.stride) * (1.0 - front) * if d.wings { 0.5 } else { 1.0 }; let pulse = 1.0 + 0.1 * (p.t * 3.0 - k * 0.9).sin(); let s = (1.0 - 0.6 * (k / n as f32).powi(2)) * pulse;
        b.at(v3((p.t * 0.7 - k * 0.5).sin() * 0.04, r + hump + up * 0.62 * front * front, 0.4 - k * 0.17 - 0.16 * up * front), rx(-0.95 * up * front), |b| {
            b.put(pal.skin(bx([0.0, 0.0, 0.0], [r * 2.0 * s, r * 2.0 * s, 0.24], if i % 3 == 2 && !d.wings { pal.accent } else { pal.body }).r(0.95)));
            // `wings` on a worm: a swimmer, with a pale belly, flippers and flukes
            if d.wings { b.put(bx([0.0, -r * 0.35 * s, 0.0], [r * 1.86 * s, r * 1.4 * s, 0.245], if i % 2 == 0 { pal.accent } else { darken(pal.accent, 0.08) }).r(0.95));
                if i == 2 { for sd in [-1.0f32, 1.0] { b.at(v3(sd * r * 0.85, -r * 0.4, 0.0), rz(-sd * (0.35 + 0.25 * (p.t * 1.1).sin())) * ry(sd * 0.5), |b| b.put(pal.skin(bx([sd * r * 0.75, 0.0, 0.0], [r * 1.7, r * 0.18, r * 0.72], pal.top).r(0.9).tp(0.5, AX_X).rot(if sd < 0.0 { ry(PI) } else { Quat::IDENTITY })))); } }
                if i + 1 == n { b.at(v3(0.0, 0.0, -0.1), rx(0.35 * (p.t * 1.1 - 2.0).sin()), |b| for sd in [-1.0f32, 1.0] { b.put(pal.skin(bx([sd * r * 0.62, 0.0, -r * 0.45], [r * 1.35, r * 0.16, r * 0.8], pal.top).r(0.8).tp(0.55, AX_X).rot(ry(sd * 0.55) * if sd < 0.0 { ry(PI) } else { Quat::IDENTITY }))); }); } }
            if i == 0 && pal.cute && d.mouth == 0 { let hs = r * 2.3 * hd; b.put(pal.skin(bx([0.0, 0.02, 0.1], [hs, hs * 0.94, hs * 0.92], pal.top).r(1.0))); let z = 0.1 + hs * 0.462;
                eyes(b, d, pal, &f, hs * 0.1, z, hs * 0.21, hs * 0.11); mouth(b, &f, [0.0, -hs * 0.1, z], hs * 0.12, pal.dark); blush(b, pal, pal.top, -hs * 0.07, z + 0.001, hs * 0.27, hs * 0.07); horns(b, d, pal, hs, hs * 0.46);
                if d.ears > 0 { for sd in [-1.0f32, 1.0] { b.at(v3(sd * hs * 0.2, hs * 0.42, 0.12), rz(-sd * (0.4 + 0.15 * (p.t * 2.1 + sd).sin())), |b| { b.put(bx([0.0, hs * 0.14, 0.0], [hs * 0.07, hs * 0.3, hs * 0.07], pal.accent).r(0.8)); b.put(bx([0.0, hs * 0.31, 0.0], [hs * 0.14; 3], pal.accent).r(1.0)); }); } } }
            else if i == 0 { let open = (f.open + 0.8 * st + 0.9 * p.mv.wind + 0.15).min(1.0); let hs = r * 2.1 * hd;
                b.put(bx([0.0, 0.0, 0.1], [hs * 0.86, hs * 0.86, 0.06], 0x2A1420).r(1.0)); eyes(b, d, pal, &f, hs * 0.5, 0.06, hs * 0.3, hs * 0.08);
                for q in 0..6u32 { let a = q as f32 / 6.0 * TAU; b.at(v3(a.sin() * hs * 0.4, a.cos() * hs * 0.4, 0.1), rz(-a) * rx(-(0.15 + 0.85 * open)), |b| { b.put(pal.skin(bx([0.0, 0.0, 0.11], [hs * 0.42, hs * 0.13, 0.24], pal.top).r(0.7).tp(0.4, AX_Z))); b.put(bx([0.0, -hs * 0.09, 0.14], [0.03, 0.07, 0.03], pal.bone).r(0.3).tp(2.4, AX_Y).det()); }); } }
        });
    }
}

fn tentacled(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct)); let dn = down(p); let st = p.strike(); let f = face(p); let n = 8u32; let lift = (0.42 * lg) * (1.0 - 0.7 * dn); let br = 1.0 + 0.04 * p.breath(); let hs = 0.5 * hd.powf(0.6) * g.powf(0.5);
    for i in 0..n { let a = (i as f32 + 0.5) / n as f32 * TAU; let front = a.cos() > 0.3; let reach = if front { 1.4 * p.mv.wind + 1.2 * st } else { 0.0 };
        b.at(v3(a.sin() * 0.16 * g, lift, a.cos() * 0.16 * g), ry(a), |b| { let ph = p.t * 1.7 + p.phase * 0.7 + i as f32 * 1.3;
            chain(b, 0, 5, 0.17 * lg, 0.12 * g, 0.035, &|k| { let mut q = pal.skin(bx([0.0; 3], [0.1; 3], if k % 2 == 0 { pal.body } else { pal.top })).r(0.85); if k == 4 { q = q.em(pal.glow / 3); } q },
                &|k| rx(if k == 0 { -0.95 - reach * 0.7 } else if k < 3 { 0.28 + 0.3 * dn } else { -0.32 } + (ph - k as f32 * 0.8).sin() * (0.14 + 0.16 * p.stride) - reach * 0.12) * rz((ph * 0.7 - k as f32).cos() * 0.12)); }); }
    b.at(v3(0.0, lift + hs * 0.42, 0.0), ry(p.head_yaw * 0.7) * rx(-p.head_pitch * 0.5 - 0.12), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs, hs * 0.92 * br, hs * 0.95], pal.body).r(0.95))); b.put(pal.skin(bx([0.0, hs * 0.36, -hs * 0.22], [hs * 0.86 * br, hs * 0.8, hs * 0.9], pal.top).r(1.0)));
        eyes(b, d, pal, &f, -hs * 0.02, hs * 0.482, hs * 0.25, hs * 0.14); mouth(b, &f, [0.0, -hs * 0.27, hs * 0.48], hs * 0.16, pal.dark); horns(b, d, pal, hs, hs * 0.5);
        for i in 0..4 { b.put(dc([hs * (0.32 - 0.21 * i as f32), hs * 0.3 + 0.03 * (i % 2) as f32, hs * 0.475], hs * 0.05, hs * 0.05, 1, pal.accent).em(pal.glow / 2)); }
    });
}

fn jelly(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let beat = (p.t * 2.1).sin(); let sq = 1.0 + 0.1 * beat; let w = 0.52 * g * hd.powf(0.4); let f = face(p); let dn = down(p); b.glow = 0; let lit = (pal.glow / 6).min(34);
    b.at(v3(0.0, (0.55 + 0.05 * (p.t * 2.1 - 0.8).sin()) * (1.0 - 0.7 * dn), 0.0), rx(0.3 * p.stride) * rz((p.t * 0.6).sin() * 0.08), |b| {
        // a lit heart in a pale bell: the bell keeps its shading, the heart and the hem carry the light
        b.put(pal.skin(bx([0.0, 0.05, 0.0], [w * sq, 0.26 / sq, w * sq], pal.body).r(1.0).em(lit))); b.put(pal.skin(bx([0.0, 0.14, 0.0], [w * 0.8 * sq, 0.26, w * 0.8 * sq], pal.top).r(1.0).em(lit)));
        for i in 0..5u32 { let a = i as f32 * 1.26 + 0.5; b.put(bx([a.sin() * w * 0.22, 0.235 + 0.01 * beat, a.cos() * w * 0.22], [w * 0.13, 0.05, w * 0.13], pal.accent).r(1.0).em(lit * 2).det()); }
        for i in 0..10u32 { let a = i as f32 / 10.0 * TAU; b.put(bx([a.sin() * w * 0.43 * sq, -0.045, a.cos() * w * 0.43 * sq], [w * 0.24, 0.07, w * 0.1], pal.accent).r(1.0).em(lit * 2).rot(ry(a)).det()); }
        eyes(b, d, pal, &f, 0.055, w * 0.506 * sq, w * 0.16, w * 0.085); mouth(b, &f, [0.0, 0.0, w * 0.509 * sq], w * 0.08, pal.dark);
        for i in 0..8u32 { let a = i as f32 / 8.0 * TAU + 0.2; let r = w * 0.32 * sq; let long = i % 2 == 0; b.at(v3(a.sin() * r, -0.05, a.cos() * r), Quat::IDENTITY, |b| chain(b, 0, if long { 5 } else { 3 }, 0.115 * tl, if long { 0.04 } else { 0.1 }, 0.02, &|k| bx([0.0; 3], [0.1; 3], if long { pal.accent } else { mix(pal.body, pal.top, k as f32 * 0.4) }).r(0.95).em(if long && k == 4 { lit * 4 } else { lit }), &|k| rx((p.t * 1.9 - k as f32 * 0.7 + i as f32).sin() * 0.18 + 0.2 * p.stride) * rz((p.t * 1.5 - k as f32 * 0.6 + i as f32 * 2.0).cos() * 0.12 - a.sin() * 0.5 * p.mv.wind))); }
    });
}

/// A face and nothing behind it. It always turns toward what it looks at.
fn mask(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let hs = 0.42 * pc(d.head_pct); let f = face(p); let st = p.strike(); let dead = p.a(Anim::Dead); let y = hs * 1.12 + 0.05 * (p.t * 1.2).sin() - hs * 0.9 * dead;
    b.at(v3(0.0, y, 0.25 * st), ry(p.head_yaw * 1.3) * rx(-p.head_pitch - 1.4 * dead) * rz((p.t * 0.5).sin() * 0.1 + p.mv.wind * 0.5), |b| {
        // carved in one piece: a broad brow, cheeks, a narrow chin
        b.put(pal.skin(bx([0.0, hs * 0.2, 0.0], [hs * 1.06, hs * 0.92, hs * 0.22], pal.body).r(0.95).tp(0.74, AX_Y))); b.put(pal.skin(bx([0.0, -hs * 0.35, 0.005], [hs * 0.6, hs * 0.64, hs * 0.15], pal.body).r(0.8).tp(1.45, AX_Y)));
        b.at(v3(0.0, hs * 0.42, hs * 0.07), rx(0.1), |b| { b.put(pal.skin(bx([0.0, hs * 0.06, 0.0], [hs * 0.8, hs * 0.3, hs * 0.18], pal.top).r(0.95).tp(0.78, AX_Y))); });
        b.put(dc([0.0, hs * 0.47, hs * 0.176], hs * 0.07, hs * 0.1, SH_LEAF, pal.accent).em(pal.glow / 2));
        b.put(bx([0.0, -hs * 0.05, hs * 0.14], [hs * 0.12, hs * 0.32, hs * 0.14], lighten(pal.body, 0.12)).r(0.7).tp(0.6, AX_Y)); b.put(bx([0.0, hs * 0.05, -hs * 0.1], [hs * 0.6, hs * 0.6, hs * 0.05], 0x100E16).r(0.9));
        let z = hs * 0.112; for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.22, hs * 0.13, z], hs * 0.17, hs * 0.15, SH_DISC, darken(pal.body, 0.55))); }
        eyes(b, d, pal, &f, hs * 0.13, z + 0.002, hs * 0.22, hs * 0.105); mouth(b, &f, [0.0, -hs * 0.36, z], hs * 0.15, pal.dark); horns(b, d, pal, hs, hs * 0.58);
        for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.27, -hs * 0.13, z], hs * 0.03, hs * 0.11, SH_DISC, pal.accent).em(pal.glow / 2)); b.put(dc([s * hs * 0.36, -hs * 0.08, z], hs * 0.022, hs * 0.07, SH_DISC, pal.accent).em(pal.glow / 2)); }
        for i in 0..5u32 { let k = i as f32 - 2.0; b.at(v3(k * hs * 0.16, -hs * (0.52 - 0.05 * k.abs()), -hs * 0.07), rz(k * 0.1), |b| chain(b, 0, 4, (0.15 - 0.015 * k.abs()) * pc(d.tail_pct).max(0.2), 0.055, 0.02, &|q| bx([0.0; 3], [0.1; 3], if q % 2 == 0 { pal.accent } else { lighten(pal.accent, 0.15) }).r(0.5), &|q| rx(0.42 + (p.t * 1.6 - q as f32 * 0.6 + i as f32).sin() * 0.18 + 0.4 * p.stride))); }
    });
}

/// Many small ones that agree on a shape.
fn swarm(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let g = pc(d.girth_pct); let n = if d.eyes == 0 { 16u32 } else { 26 }; let tight = 1.0 - 0.45 * p.mv.wind - 0.2 * p.strike(); let dead = p.a(Anim::Dead);
    for i in 0..n { let (a, e, r0) = (hash01(p.seed ^ (i * 7 + 1)) * TAU, hash01(p.seed ^ (i * 13 + 5)) * 2.0 - 1.0, hash01(p.seed ^ (i * 31 + 9))); let sp = 1.2 + 1.6 * r0; let ang = a + p.t * sp; let r = (0.13 + 0.3 * r0.sqrt()) * g * tight; let flat = (1.0 - e * e).sqrt();
        let c = v3(ang.sin() * r * flat, (0.55 + e * 0.34 * g * tight + (p.t * 3.0 + a).sin() * 0.05) * (1.0 - 0.92 * dead), ang.cos() * r * flat + 0.3 * p.strike());
        b.at(c, ry(ang + 1.57), |b| { let s = 0.065 + 0.035 * r0; b.put(bx([0.0, 0.0, 0.0], [s, s * 0.8, s * 1.4], if i % 3 == 0 { pal.accent } else { pal.body }).r(0.9).em(pal.glow / 5));
            // eyes 0: seeds with a parachute; eyes 1: notes off a stave; else small winged things
            if d.eyes == 0 { b.put(bx([0.0, s * 1.1, 0.0], [s * 0.12, s * 1.8, s * 0.12], pal.accent).r(0.5).det()); for q in 0..3 { b.put(bx([0.0, s * 2.0, 0.0], [s * 2.6, s * 0.16, s * 0.16], pal.top).r(0.8).rot(ry(q as f32 * 1.05) * rz(0.12 * (p.t * 3.0 + a).sin())).det()); } b.put(bx([0.0, s * 2.05, 0.0], [s * 0.9; 3], pal.top).r(1.0)); return; }
            if d.eyes == 1 { b.put(bx([s * 0.62, s * 1.5, 0.0], [s * 0.2, s * 3.0, s * 0.2], pal.dark).r(0.5)); if i % 2 == 0 { b.put(bx([s * 1.1, s * 2.7, 0.0], [s * 1.1, s * 0.45, s * 0.18], pal.dark).r(0.5).rot(rz(-0.5))); } return; }
            let fl = (p.t * 34.0 + a * 9.0).sin() * 0.8; for sd in [-1.0f32, 1.0] { b.put(bx([sd * s * 0.8, s * 0.35, 0.0], [s * 1.2, 0.008, s * 0.8], pal.top).r(0.5).rot(rz(sd * fl)).det()); }
            if i % 4 == 0 { b.put(dc([0.0, s * 0.1, s * 0.72], s * 0.22, s * 0.22, 1, if d.glow_eyes { pal.glow_col } else { pal.eye }).em(if d.glow_eyes { 200 } else { (b.shine * 120.0) as u8 })); } }); }
}

/// Still, it is a tree. Moving, its roots remember how to walk.
fn treant(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let st = p.strike(); let dead = p.a(Anim::Dead); let f = face(p); let awake = p.stride.max(p.mv.wind).max(st); let y = 0.42 * lg; let sway = (p.t * 0.6).sin() * 0.03;
    for i in 0..5u32 { let a = i as f32 / 5.0 * TAU + 0.3; let w = (p.phase + i as f32 * 1.26).sin() * p.stride; b.at(v3(a.sin() * 0.13 * g, y, a.cos() * 0.13 * g), ry(a) * rx(-0.5 - 0.35 * w), |b| { b.put(pal.skin(bx([0.0, -0.17 * lg, 0.0], [0.15 * g, 0.4 * lg, 0.15 * g], pal.body).r(0.5))); b.at(v3(0.0, -0.34 * lg, 0.0), rx(0.75), |b| b.put(pal.skin(bx([0.0, -0.1 * lg, 0.0], [0.11 * g, 0.26 * lg, 0.11 * g], pal.dark).r(0.5).tp(1.7, AX_Y)))); }); }
    b.at(v3(0.0, y, 0.0), rx(0.1 * p.stride + 1.45 * dead) * rz(sway), |b| {
        b.put(pal.skin(bx([0.0, 0.42, 0.0], [0.42 * g, 0.95, 0.36 * g], pal.body).r(0.45).tp(0.82, AX_Y))); b.put(pal.skin(bx([0.13 * g, 0.24, 0.0], [0.2 * g, 0.56, 0.34 * g], darken(pal.body, 0.12)).r(0.5))); b.put(pal.skin(bx([0.0, 0.98, 0.0], [0.27 * g, 0.4, 0.24 * g], pal.body).r(0.5).tp(0.8, AX_Y)));
        for (x, z, a) in [(0.1f32, 0.02f32, -0.7f32), (-0.1, -0.03, 0.75)] { b.at(v3(x * g, 0.92, z), rz(a), |b| b.put(pal.skin(bx([0.0, 0.14, 0.0], [0.1 * g, 0.34, 0.1 * g], pal.body).r(0.5).tp(0.6, AX_Y)))); }
        b.put(pal.skin(bx([0.0, 0.54, 0.165 * g], [0.075 * g, 0.13, 0.1 * g], darken(pal.body, 0.18)).r(0.8))); eyes(b, d, pal, &f, 0.63, 0.182 * g, 0.095 * g, 0.05 * hd.max(0.8)); mouth(b, &f, [0.0, 0.42, 0.186 * g], 0.075, 0x1A1410); blush(b, pal, pal.body, 0.52, 0.184 * g, 0.135 * g, 0.035);
        for s in [-1.0f32, 1.0] { let sw = 0.15 + (p.phase + s).sin() * 0.3 * p.stride + st * 1.6 + 1.7 * p.mv.wind; long_arm(b, v3(s * 0.23 * g, 0.78, 0.0), s, 0.85 * ak, 0.12, sw, 0.35, 0.3 * (1.0 - awake) + 0.15, pal.body, pal.dark); }
        b.at(v3(0.0, 1.05, 0.0), Quat::IDENTITY, |b| { for i in 0..8u32 { let a = i as f32 * 2.4; let r = if i == 0 { 0.0 } else { 0.25 * hd * g.sqrt() }; let s = if i == 0 { 0.62 * hd } else { (0.46 - 0.02 * i as f32) * hd }; b.put(pal.skin(bx([a.sin() * r, 0.14 + 0.09 * (i % 3) as f32 + 0.012 * (p.t * 1.3 + a).sin(), a.cos() * r], [s, s * 0.72, s], if i % 2 == 0 { pal.top } else { pal.accent }).r(0.8)).fl(F_FUR)); } horns(b, d, pal, 0.4, 0.2); });
    });
}

/// Boulders that hold together out of stubbornness.
fn golem(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g, ak) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct), arm_k(d)); let st = p.strike(); let dead = p.a(Anim::Dead); let dn = down(p); let f = face(p); let leg_l = 0.4 * lg; let hip = leg_l * (1.0 - 0.7 * dn) + (p.phase * 2.0).sin().abs() * 0.03 * p.stride; let fl = |i: f32| (p.t * 1.3 + i * 1.7).sin() * 0.012; let core = 46 + pal.glow / 4 + (20.0 * (p.t * 1.6).sin().max(0.0)) as u8; let ember = mix(pal.glow_col, pal.accent, 0.35);
    for s in [-1.0f32, 1.0] { let w = (p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * p.stride; b.at(v3(s * 0.17 * g, hip, 0.0), rx(-w * 0.5), |b| { b.put(pal.skin(bx([0.0, -leg_l * 0.3, 0.0], [0.2 * g, leg_l * 0.55, 0.2 * g], pal.body).r(0.25))); b.put(pal.skin(bx([0.0, -leg_l * 0.8, 0.03], [0.26 * g, leg_l * 0.4, 0.3 * g], pal.top).r(0.25))); }); }
    b.at(v3(0.0, hip, 0.0), rx(0.1 + 0.8 * dead) * rz((p.phase).sin() * 0.05 * p.stride), |b| {
        b.put(pal.skin(bx([0.0, 0.12 + fl(0.0), 0.0], [0.42 * g, 0.24, 0.3 * g], pal.body).r(0.3))); b.put(bx([0.0, 0.33, 0.02], [0.24 * g, 0.24, 0.24 * g], ember).r(0.6).em(core)); b.put(pal.skin(bx([0.0, 0.48 + fl(1.0), 0.0], [0.72 * g, 0.36, 0.42 * g], pal.top).r(0.3)));
        for (i, (x, y, z, s)) in [(-0.24, 0.62, 0.1, 0.2), (0.26, 0.6, -0.08, 0.24), (0.05, 0.66, -0.16, 0.18)].into_iter().enumerate() { b.put(pal.skin(bx([x * g, y + fl(i as f32), z], [s, s * 0.8, s], if i == 1 { pal.accent } else { pal.body }).r(0.3).rot(ry(i as f32) * rz(0.3))).det()); }
        for s in [-1.0f32, 1.0] { let sw = -(p.phase + if s > 0.0 { PI } else { 0.0 }).sin() * 0.35 * p.stride + 1.9 * p.mv.wind + 1.3 * st; b.at(v3(s * 0.46 * g, 0.55, 0.0), rx(-sw) * rz(s * 0.1), |b| { b.put(pal.skin(bx([0.0, -0.13 * ak, 0.0], [0.22, 0.28 * ak, 0.22], pal.body).r(0.3))); b.put(pal.skin(bx([0.0, -0.36 * ak + fl(s), 0.0], [0.26, 0.2 * ak, 0.26], pal.top).r(0.3))); b.put(pal.skin(bx([0.0, -0.58 * ak + fl(s + 3.0), 0.02], [0.32, 0.26, 0.32], pal.body).r(0.3))); }); }
        let hs = 0.3 * hd; b.at(v3(0.0, 0.7 + fl(5.0), 0.1), ry(p.head_yaw) * rx(-p.head_pitch), |b| { b.put(pal.skin(bx([0.0, hs * 0.3, 0.0], [hs, hs * 0.75, hs * 0.9], pal.body).r(0.3))); eyes(b, d, pal, &f, hs * 0.34, hs * 0.452, hs * 0.22, hs * 0.1); mouth(b, &f, [0.0, hs * 0.1, hs * 0.452], hs * 0.16, pal.dark); horns(b, d, pal, hs, hs * 0.68); });
    });
}

fn dragon(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, tl, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct)); let fly = p.a(Anim::Fly); let dn = down(p); let st = p.strike(); let f = face(p); let breath = p.breath();
    let b_grim = b.grim; let leg_l = 0.3 * lg; let y = leg_l * (1.0 - 0.8 * dn) + 0.13 + 0.05 * fly * (p.t * 5.0).sin(); let fire = matches!(p.mv.kind, 5 | 6) as u32 as f32; let glow = ((p.mv.wind.max(st) * fire) * 200.0) as u8;
    b.at(v3(0.0, y, 0.0), rx(-0.15 * p.mv.wind) * rz(1.3 * p.a(Anim::Dead)), |b| {
        // deep chest, narrow loins, plated belly
        b.put(pal.skin(bx([0.0, 0.02, 0.17], [0.4 * g, 0.4 * g * (1.0 + 0.03 * breath), 0.44], pal.body).r(0.85))); b.put(pal.skin(bx([0.0, -0.01, -0.17], [0.32 * g, 0.32 * g, 0.46], pal.body).r(0.8)));
        for i in 0..3 { b.put(bx([0.0, -0.08 * g - 0.012 * (1.0 - i as f32).abs(), 0.25 - 0.21 * i as f32], [(0.3 - 0.03 * i as f32) * g, 0.24 * g, 0.2], if i % 2 == 0 { pal.belly } else { darken(pal.belly, 0.1) }).r(0.75).em(glow / 3).det()); }
        for i in 0..3 { let k = i as f32; b.put(bx([0.0, (0.225 - 0.012 * k) * g, 0.24 - 0.2 * k], [0.035, 0.15 - 0.015 * k, 0.1], pal.accent).r(0.3).tp(0.15, AX_Y).rot(rx(-0.5)).det()); }
        for s in [-1.0f32, 1.0] { b.put(pal.skin(bx([s * 0.15 * g, -0.03, -0.24], [0.14 * g, 0.28, 0.26], pal.body).r(0.9))); }
        for (i, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() { let a = (p.phase + if i == 0 || i == 3 { 0.0 } else { PI }).sin() * 0.55 * p.stride * (1.0 - fly) - 0.9 * fly * sz; leg(b, v3(sx * 0.18 * g, -0.05, sz * 0.24), leg_l + 0.08, 0.115 * g.sqrt(), a - 0.15 * sz, 0.35, pal.body, pal.dark, sx * 0.14); }
        // wings: a peaked sail on the ground, beating in the air, thrown wide in a tell
        let open = fly.max(0.9 * p.mv.wind); let flap = (p.t * 5.0).sin() * 0.65 * fly + 0.3 * p.mv.wind + 0.04 * breath;
        for s in [-1.0f32, 1.0] { b.at(v3(s * 0.15 * g, 0.16 * g, 0.2), rz(s * (flap + 0.2 + (1.0 - open) * 0.86)), |b| {
            let arm = 0.36 + 0.14 * open; b.at(Vec3::ZERO, ry(s * 0.35 * (1.0 - open)), |b| { b.put(pal.skin(bx([s * arm * 0.5, 0.0, 0.0], [arm, 0.06, 0.07], pal.body).r(0.7)));
                b.at(v3(s * arm * 0.94, 0.0, 0.0), Quat::IDENTITY, |b| for i in 0..4 { let k = i as f32; let th = (0.12 + 0.44 * k) * open + (1.5 + 0.2 * k) * (1.0 - open); let len = (0.8 - 0.09 * k) * (0.72 + 0.28 * open);
                    b.at(v3(0.0, 0.0, -0.01 * k), ry(s * th) * rz(-s * 0.05 * k), |b| { let turn = if s < 0.0 { ry(PI) } else { Quat::IDENTITY };
                        if i < 3 { b.put(bx([s * len * 0.5, 0.012, 0.0], [len, 0.028, 0.03], pal.body).r(0.6).tp(0.4, AX_X).rot(turn)); }
                        b.put(bx([s * len * 0.44, 0.0, -0.09], [len * if b_grim { 0.5 + 0.4 * hash01(i as u32 * 7 + (s > 0.0) as u32) } else { 0.92 }, 0.014, if b_grim { 0.15 } else { 0.27 }], if i % 2 == 0 { pal.accent } else { mix(pal.accent, pal.top, 0.35) }).r(0.8).tp(0.45, AX_X).rot(turn).pat(if pal.fur { Pattern::Dots } else { Pattern::Veins }, darken(pal.accent, 0.25), 30)); }); }); }); }); }
        // tail: tapering, spade at the end
        fn dtail(b: &mut Builder, i: u32, n: u32, len: f32, w: f32, lift: f32, wag: f32, pal: &Pal) { b.at(Vec3::ZERO, rx(if i == 0 { lift } else { -lift * 0.45 }) * ry(wag * (0.5 + 0.2 * i as f32)), |b| { b.put(pal.skin(bx([0.0, 0.0, -len * 0.5], [w, w * 0.94, len * 1.2], if i.is_multiple_of(2) { pal.body } else { pal.top }).r(0.8).tp(1.18, AX_Z)));
            if i.is_multiple_of(2) { b.put(bx([0.0, w * 0.56, -len * 0.5], [0.025, w * 0.5, 0.07], pal.accent).r(0.3).tp(0.2, AX_Y).rot(rx(-0.4)).det()); }
            b.at(v3(0.0, 0.0, -len), Quat::IDENTITY, |b| if i + 1 < n { dtail(b, i + 1, n, len * 0.95, w * 0.78, lift, wag, pal) } else { b.put(bx([0.0, 0.0, -0.05], [w * 3.4, w * 0.6, w * 3.4], pal.accent).r(0.3).rot(ry(FRAC_PI_4))); }); }); }
        b.at(v3(0.0, 0.03, -0.36), Quat::IDENTITY, |b| dtail(b, 0, 5, 0.2 * tl, 0.22 * g.sqrt(), -0.25 + 0.2 * dn, (p.t * 1.4).sin() * 0.2, pal));
        // neck: an S that draws back before it strikes
        fn neck(b: &mut Builder, i: u32, n: u32, len: f32, w: f32, bend: &dyn Fn(u32) -> f32, pal: &Pal, glow: u8, end: &mut dyn FnMut(&mut Builder)) {
            b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, 0.0, len) }, rx(bend(i)), |b| { if i < n { b.put(pal.skin(bx([0.0, 0.0, len * 0.5], [w, w, len * 1.3], if i.is_multiple_of(2) { pal.body } else { pal.top }).r(0.8).em(glow / 4))); neck(b, i + 1, n, len, w * 0.9, bend, pal, glow, end); } else { end(b); } });
        }
        if d.mane || pal.fur { for i in 0..6u32 { let a = (i as f32 - 2.5) * 0.62; b.put(bx([a.sin() * 0.17 * g, 0.1 + a.cos() * 0.12 * g, 0.34], [0.2 * g, 0.2 * g, 0.2], if i.is_multiple_of(2) { lighten(pal.top, 0.2) } else { pal.top }).r(0.95).fl(F_FUR)); } }
        let more = d.heads.min(3); let hs = 0.3 * hd * if more > 0 { 0.85 } else { 1.0 }; let back = 0.5 * p.mv.wind - 0.5 * st; let slp = p.a(Anim::Sleep); let mut kept = None;
        for h in 0..=more { let side = match h { 0 => 0.0f32, 1 => -1.0, 2 => 1.0, _ => 0.0 }; let own = (p.t * 0.7 + h as f32 * 2.1).sin() * if h > 0 { 0.25 } else { 0.0 };
            b.at(v3(side * 0.1 * g, 0.08 + if h == 3 { 0.08 } else { 0.0 }, 0.3 - 0.05 * side.abs()), ry(p.head_yaw * 0.6 - side * -0.6 + own), |b| neck(b, 0, 4, 0.14 * nk * if h == 3 { 1.5 } else { 1.0 }, if b_grim { 0.12 } else { 0.2 } * g.sqrt(), &|i| match i { 0 => -0.95 + 1.0 * slp - back * 0.4, 1 | 2 => 0.05 - back * 0.3 + 0.03 * (p.t * 1.2 - i as f32).sin(), 3 => 0.35 - 0.45 * slp + back * 0.4, _ => 0.5 - 0.6 * slp + back * 0.5 }, pal, glow, &mut |b| b.at(Vec3::ZERO, rx(0.06 - p.head_pitch) * ry(p.head_yaw * 0.4 - side * 0.3), |b| {
                b.put(pal.skin(bx([0.0, 0.04, hs * 0.22], [hs, hs * 0.86, hs * 0.96], pal.body).r(0.85))); b.put(pal.skin(bx([0.0, -hs * 0.06, hs * 0.86], [hs * 0.7, hs * 0.38, hs * 0.72], pal.top).r(0.8).tp(0.78, AX_Z)));
                let gape = (if b_grim { 0.22 } else { 0.0 } + f.open * 0.4 + 0.45 * p.mv.wind + 0.45 * st).min(0.62); b.at(v3(0.0, -hs * 0.22, hs * 0.3), rx(gape), |b| { b.put(pal.skin(bx([0.0, -hs * 0.05, hs * 0.44], [hs * 0.6, hs * 0.15, hs * 0.84], pal.belly).r(0.7).tp(0.75, AX_Z))); if glow > 0 { b.put(bx([0.0, hs * 0.05, hs * 0.4], [hs * 0.4, hs * 0.06, hs * 0.6], pal.glow_col).r(0.8).em(glow)); } });
                for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.17, hs * 0.1, hs * 1.16], [hs * 0.08; 3], pal.dark).r(1.0).det());
                    if pal.fur || d.mane { // feathered feelers for the ones that are half moth
                        b.at(v3(s * hs * 0.24, hs * 0.44, hs * 0.3), rz(-s * (0.5 + 0.08 * (p.t * 2.0).sin())) * rx(-0.1), |b| { b.put(bx([0.0, hs * 0.42, 0.0], [hs * 0.05, hs * 0.86, hs * 0.05], pal.dark).r(0.6)); for q in 0..5 { let k = q as f32; b.put(bx([0.0, hs * (0.24 + 0.14 * k), 0.0], [hs * (0.5 - 0.09 * (k - 1.5).abs()), hs * 0.05, hs * 0.04], pal.accent).r(0.6).det()); } });
                    } else { for q in 0..2 { let k = q as f32; b.at(v3(s * hs * 0.46, hs * (0.16 - 0.26 * k), 0.0), ry(-s * (0.5 + 0.12 * (p.t * 1.5).sin() + 0.4 * p.m(Mood::Anger))), |b| b.put(bx([0.0, 0.0, -hs * 0.26], [hs * 0.05, hs * if b_grim { 0.07 } else { 0.2 - 0.04 * k }, hs * if b_grim { 0.7 } else { 0.46 }], pal.accent).r(0.4).tp(3.2, AX_Z))); } } }
                eyes(b, d, pal, &f, hs * 0.26, hs * 0.703, hs * 0.29, hs * 0.145); blush(b, pal, pal.body, hs * 0.08, hs * 0.703, hs * 0.42, hs * 0.07); horns(b, d, pal, hs, hs * 0.44); if d.ears >= 2 { ears(b, d, pal, p, hs, hs * 0.42); }
            })));
            if h == 0 { kept = b.face; } }
        b.face = kept;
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

/// Run `f` in the frame of the head whose eyes were drawn last; `[y, z, gap, r]` of the eyes come along.
fn on_face(b: &mut Builder, face: (Xf, [f32; 4]), f: impl FnOnce(&mut Builder, [f32; 4])) { if b.top + 1 >= b.st.len() { return; } b.st[b.top + 1] = face.0; b.top += 1; f(b, face.1); b.top -= 1; }
/// Has hands to hold a thing in. The rest carry it in the mouth, on a crook over the back, or on the back.
fn handed(p: BodyPlan) -> bool { use BodyPlan::*; matches!(p, Stalker | Skeletal | Shade | Treant | Golem | Centaur | Biped | Giant | Person | Mask | Wisp | Tentacled | Jelly) }
/// Middle of the back: height as a share of the body's height, and how far behind the middle.
fn back_of(d: &BodyDef) -> (f32, f32) { use BodyPlan::*; match d.plan { Quadruped => (if d.neck_pct <= 45 { 0.8 } else { 0.68 }, -0.05), Dragon => (0.56, -0.12), Centaur => (0.52, -0.2), Bird => (0.66, -0.12), Golem => (0.82, -0.08), Giant => (0.8, -0.1), Serpent => (0.6, -0.2), Spider => (0.94, -0.3), Biped | Person | Stalker | Skeletal | Shade => (0.62, -0.5), _ => (0.95, -0.05) } }

/// What any plan may wear on top of its own shape. `size` = the raw model's width, height and length.
pub fn trims(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, size: Vec3) {
    let face_at = b.face;
    // the frightening bodies hang their own rags and show their own bones
    let own = b.grim && matches!(d.plan, BodyPlan::Stalker | BodyPlan::Skeletal | BodyPlan::Shade | BodyPlan::Mask | BodyPlan::Centipede | BodyPlan::Spider | BodyPlan::Treant | BodyPlan::Swarm | BodyPlan::Jelly | BodyPlan::Tentacled | BodyPlan::Centaur | BodyPlan::Biped | BodyPlan::Wisp);
    if d.bones && d.plan == BodyPlan::Dragon { let g = pc(d.girth_pct); let y = size.y * 0.0 + 0.3 * pc(d.leg_pct) * (1.0 - 0.8 * down(p)) + 0.13; for i in 0..5 { let k = i as f32; for s in [-1.0f32, 1.0] { b.at(v3(s * 0.02, y + 0.17 * g, 0.3 - 0.13 * k), rz(-s * 0.5), |b| { b.put(bx([s * 0.1 * g, 0.0, 0.0], [0.22 * g, 0.03, 0.04], pal.bone).r(0.6)); b.at(v3(s * 0.2 * g, 0.0, 0.0), rz(-s * 0.85), |b| b.put(bx([s * 0.12 * g, 0.0, 0.0], [0.26 * g * (1.0 - 0.08 * k), 0.028, 0.036], pal.bone).r(0.6))); }); } } }
    else if d.bones && !own { for i in 0..4 { let k = i as f32 / 3.0; b.put(bx([0.0, size.y * (0.42 + 0.05 * (k * PI).sin()), size.z * (0.22 - 0.4 * k)], [size.x * 0.86, size.y * 0.035, size.z * 0.045], pal.bone).r(0.7)); } }
    if d.veil > 0 && !own { let v = pc(d.veil); let n = 7 + (v * 9.0) as u32; let open = face_at.is_some();
        for i in 0..n { let a = i as f32 / n as f32 * TAU + 0.2; if open && a.cos() > 0.62 { continue; } // the face stays clear
            let (x, z) = (a.sin() * size.x * 0.47, a.cos() * size.z.min(size.x * 2.0) * 0.44); let len = size.y * (0.16 + 0.4 * v) * (0.65 + 0.6 * hash01(p.seed ^ i)); let w = (size.x * 0.15).clamp(0.025, 0.2); let c = if i % 3 == 0 { pal.accent } else { darken(pal.top, 0.12 + 0.1 * (i % 2) as f32) };
            b.at(v3(x, size.y * 0.74, z), ry(a), |b| chain(b, 0, 3, len / 3.0, w, w * 0.45, &|k| bx([0.0; 3], [0.1; 3], lighten(c, 0.07 * k as f32)).r(0.6), &|k| rx(-0.06 + (p.t * 1.4 - k as f32 * 0.7 + i as f32).sin() * 0.09 + 0.3 * p.stride))); } }
    if d.heads > 0 && d.plan != BodyPlan::Dragon && !own && let Some((_, [_, _, gap, r])) = face_at { let hs = (gap * 3.4).max(r * 4.0);
        for i in 0..d.heads.min(4) as u32 { let s = if i % 2 == 0 { -1.0f32 } else { 1.0 }; let o = 1.0 + (i / 2) as f32 * 0.7; let t = p.t * (0.7 + 0.13 * i as f32) + i as f32 * 2.0;
            // set against the body, each one looking its own way
            b.at(v3(s * (hs * 1.05 * o), size.y * 0.82 + 0.03 * t.sin() - hs * 0.2 * o, size.z * 0.18), rz(-s * 0.3) * ry(s * 0.35 + 0.35 * t.sin()), |b| {
                b.put(pal.skin(bx([0.0, -hs * 0.5, -hs * 0.2], [hs * 0.4, hs * 0.8, hs * 0.4], pal.body).r(0.7))); b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs * 0.86, hs * 0.86, hs * 0.86], pal.body).r(0.6)));
                eyes(b, &BodyDef { eyes: d.eyes.min(2), ..*d }, pal, &face(p), hs * 0.08, hs * 0.432, gap, r); }); } }
    b.face = face_at;
    if d.carry.is_some() { carried(b, d, pal, p, size); }
}

/// The torso of a four-legged body as `body.rs` poses it: `f` runs in its middle and gets width, height, length.
fn torso(b: &mut Builder, d: &BodyDef, p: &Pose, f: impl FnOnce(&mut Builder, f32, f32, f32)) {
    let (lg, g) = (pc(d.leg_pct), pc(d.girth_pct)); let leg_l = 0.4 * lg; let (th, tw, tl) = (0.4 * g.powf(0.8), 0.36 * g.powf(0.9), 0.78 + 0.1 * (g - 1.0)); let (sit, dead) = (p.a(Anim::Sit), p.a(Anim::Dead)); let dn = (p.a(Anim::Sleep) + dead + 0.6 * p.a(Anim::Worship)).min(1.0); let st = p.strike();
    let y = leg_l * (1.0 - 0.86 * dn) + (p.phase * 2.0).sin() * 0.03 * p.stride + p.breath() * 0.005 - sit * 0.1 * tl; let pitch = -0.42 * sit + p.a(Anim::Run) * p.phase.sin() * 0.07 - st * 0.12 + 0.1 * p.m(Mood::Anger) + 0.18 * p.a(Anim::Worship);
    b.at(v3(0.0, y + th * 0.5 + dead * 0.1, st * 0.22), rz(dead * 1.5) * rx(pitch), |b| f(b, tw, th, tl));
}

/// Features that make one four-legged (or two-winged) body a particular animal. They are worn like carried things, so any
/// species can have one (cats, dogs, foxes, horses and bears have whole frames of their own, see `beasts`): whiskers curled_brush flippers scaly_snout
/// log_snout monkey_face owl_disc bat_ears puffin_bill broad_wings. False = not one of these.
fn features(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, what: &str) -> bool {
    let face_at = b.face; let look = face(p);
    // eyes drawn again on top of a painted face
    let again = |b: &mut Builder, y: f32, z: f32, gap: f32, r: f32| { eyes(b, d, pal, &look, y, z, gap, r); b.face = face_at; };
    let whiskers = |b: &mut Builder| if let Some(fa) = face_at { on_face(b, fa, |b, [y, z, gap, _]| for s in [-1.0f32, 1.0] { for i in 0..3 { let k = i as f32 - 1.0; b.at(v3(s * gap * 0.85, y - gap * 1.15 + k * gap * 0.16, z + gap * 0.95), ry(-s * 0.5) * rz(s * (0.12 - k * 0.2 + 0.05 * (p.t * 5.0).sin())), |b| b.put(bx([s * gap * 0.6, 0.0, 0.0], [gap * 1.3, gap * 0.05, gap * 0.05], 0xF4EFE4).r(0.4).det())); } }) };
    match what {
        "whiskers" => whiskers(b),
        "curled_brush" => { torso(b, d, p, |b, tw, th, tl| { let wag = (p.t * (1.8 + 6.0 * p.m(Mood::Joy))).sin() * 0.2; let w = tw * 0.74;
                fn puff(b: &mut Builder, i: u32, w: f32, bend: f32, wag: f32, a: u32, tip: u32) { let s = w * [0.62, 0.95, 1.12, 0.95, 0.6][i as usize]; b.at(Vec3::ZERO, rx(bend) * ry(wag), |b| { b.put(bx([0.0, 0.0, -w * 0.5], [s, s, w * 1.3], if i >= 3 { tip } else { a }).r(0.95).fl(F_FUR)); if i < 4 { b.at(v3(0.0, 0.0, -w * 0.78), Quat::IDENTITY, |b| puff(b, i + 1, w, bend * if i == 0 { 0.35 } else { 1.0 }, wag * 0.7, a, tip)); } }); }
                b.at(v3(0.0, th * 0.16, -tl * 0.46), rx(0.8), |b| puff(b, 0, w, 0.52, wag, pal.body, lighten(pal.body, 0.2))); }); }
        "flippers" => torso(b, d, p, |b, tw, th, tl| { let sw = (p.phase).sin() * 0.4 * p.stride; for s in [-1.0f32, 1.0] { let turn = if s < 0.0 { ry(PI) } else { Quat::IDENTITY };
                b.at(v3(s * tw * 0.42, -th * 0.42, tl * 0.26), ry(s * (0.5 + sw)) * rz(-s * 0.18), |b| b.put(pal.skin(bx([s * tw * 0.36, 0.0, 0.0], [tw * 0.86, 0.05, tl * 0.26], pal.top).r(0.9).tp(0.55, AX_X).rot(turn))));
                b.at(v3(s * tw * 0.12, -th * 0.34, -tl * 0.5), ry(s * 0.95 - sw * s), |b| b.put(pal.skin(bx([s * tw * 0.3, 0.0, 0.0], [tw * 0.7, 0.05, tl * 0.2], pal.top).r(0.9).tp(1.5, AX_X).rot(turn)))); }
            b.put(pal.skin(bx([0.0, -th * 0.1, -tl * 0.5], [tw * 0.6, th * 0.6, tl * 0.32], pal.body).r(1.0))); whiskers(b); }),
        "scaly_snout" | "log_snout" => if let Some(fa) = face_at { on_face(b, fa, |b, [y, z, gap, _]| { let long = what == "log_snout"; let len = gap * if long { 5.0 } else { 1.9 }; let (w, h) = (gap * 2.3, gap * 1.5); let open = (look.open * 0.5 + 0.7 * p.mv.wind + 0.8 * p.strike()).min(0.9);
                b.put(pal.skin(bx([0.0, y - gap * 0.95, z + len * 0.5 - gap * 0.15], [w, h, len], pal.body).r(0.8).tp(if long { 0.62 } else { 0.82 }, AX_Z))); for s in [-1.0f32, 1.0] { b.put(bx([s * gap * 0.32, y - gap * if long { 0.6 } else { 0.5 }, z + len - gap * 0.4], [gap * 0.2; 3], pal.dark).r(1.0).det()); }
                b.at(v3(0.0, y - gap * 1.5, z - gap * 0.2), rx(open), |b| { b.put(bx([0.0, -gap * 0.18, len * 0.49], [w * 0.94, gap * 0.5, len * 0.97], pal.belly).r(0.7).tp(if long { 0.8 } else { 0.72 }, AX_Z)); });
                if long { for s in [-1.0f32, 1.0] { for i in 0..5 { let k = i as f32; b.put(bx([s * w * (0.47 - 0.02 * k), y - gap * 1.42, z + len * (0.2 + 0.17 * k)], [gap * 0.14, gap * 0.36, gap * 0.16], pal.bone).r(0.3).tp(2.4, AX_Y).det()); } b.put(pal.skin(bx([s * gap, y + gap * 0.42, z - gap * 0.45], [gap * 0.85, gap * 0.7, gap * 0.9], pal.body).r(0.9))); } } }) },
        "monkey_face" => if let Some(fa) = face_at { let skin = if pal.contrast > 28 { darken(pal.accent, 0.1) } else { pal.accent }; on_face(b, fa, |b, [y, z, gap, r]| { for s in [-1.0f32, 1.0] { b.put(dc([s * gap * 0.62, y + gap * 0.05, z + 0.004], gap * 0.85, gap * 0.92, SH_DISC, skin)); b.put(bx([s * gap * 1.95, y - gap * 0.1, z - gap * 1.5], [gap * 0.5, gap * 0.95, gap * 0.75], skin).r(1.0)); } b.put(bx([0.0, y - gap * 1.0, z + gap * 0.5], [gap * 1.9, gap * 1.35, gap * 1.1], lighten(skin, 0.12)).r(0.95));
                for s in [-1.0f32, 1.0] { b.put(bx([s * gap * 0.2, y - gap * 0.72, z + gap * 1.05], [gap * 0.13; 3], pal.dark).r(1.0).det()); } mouth(b, &look, [0.0, y - gap * 1.25, z + gap * 1.06], gap * 0.42, 0x2A2228); again(b, y + gap * 0.12, z + 0.009, gap * 0.72, r * 0.95); }) },
        "owl_disc" => if let Some(fa) = face_at { on_face(b, fa, |b, [y, z, gap, r]| { for s in [-1.0f32, 1.0] { b.put(dc([s * gap * 0.84, y - gap * 0.12, z + 0.003], gap * 1.12, gap * 1.36, SH_DISC, pal.accent)); b.put(dc([s * gap * 0.82, y - gap * 0.12, z + 0.006], gap * 0.93, gap * 1.15, SH_DISC, lighten(pal.body, 0.55))); } b.put(bx([0.0, y - gap * 0.55, z + gap * 0.25], [gap * 0.4, gap * 0.8, gap * 0.45], 0xC98A2E).r(0.6).tp(1.6, AX_Y)); again(b, y, z + 0.01, gap * 0.9, r * 1.05); }) },
        "bat_ears" => { if let Some(fa) = face_at { on_face(b, fa, |b, [y, z, gap, _]| { for s in [-1.0f32, 1.0] { b.at(v3(s * gap * 1.0, y + gap * 1.0, z - gap * 1.4), rz(-s * (0.3 + 0.06 * (p.t * 3.0 + s).sin())), |b| { b.put(bx([0.0, gap * 0.85, 0.0], [gap * 1.05, gap * 1.9, gap * 0.3], pal.body).r(0.8).tp(0.4, AX_Y)); b.put(bx([0.0, gap * 0.75, gap * 0.13], [gap * 0.6, gap * 1.3, gap * 0.14], pal.accent).r(0.8).tp(0.4, AX_Y).det()); }); }
                b.put(bx([0.0, y - gap * 0.62, z + gap * 0.62], [gap * 1.1, gap * 0.85, gap * 1.7], pal.belly).r(0.85)); b.put(bx([0.0, y - gap * 0.4, z + gap * 1.45], [gap * 0.42, gap * 0.3, gap * 0.25], 0x2A2228).r(1.0)); }) }
            let fold = 1.0 - p.a(Anim::Fly); let w = 0.2 * pc(d.girth_pct); for s in [-1.0f32, 1.0] { b.at(v3(s * w * 0.5, 0.2 * pc(d.leg_pct) + w * 0.6, 0.02), rz(s * (0.5 * (p.t * 14.0).sin() * (1.0 - fold) - 0.9 * fold)), |b| for i in 0..3 { let k = i as f32; b.at(v3(s * 0.05, 0.0, 0.05 - 0.05 * k), ry(s * 0.5 * k), |b| b.put(bx([s * 0.15, 0.0, 0.0], [0.32, 0.012, 0.14], if i == 1 { darken(pal.body, 0.35) } else { darken(pal.body, 0.25) }).r(0.7).tp(0.35, AX_X).rot(if s < 0.0 { ry(PI) } else { Quat::IDENTITY }))); }); } }
        "puffin_bill" => if let Some(fa) = face_at { on_face(b, fa, |b, [y, z, gap, r]| { for s in [-1.0f32, 1.0] { b.put(dc([s * gap * 0.95, y - gap * 0.15, z + 0.004], gap * 0.85, gap * 1.1, SH_DISC, 0xF2EEE4)); } for (i, c) in [0x5A6478u32, 0xE8C25E, 0xD9603A].into_iter().enumerate() { let k = i as f32; b.put(bx([0.0, y - gap * (0.55 + 0.05 * k), z + gap * (0.45 + 0.6 * k)], [gap * (0.62 - 0.08 * k), gap * (1.5 - 0.34 * k), gap * 0.75], c).r(0.7)); } again(b, y + gap * 0.05, z + 0.008, gap * 0.95, r * 0.9); }) },
        "broad_wings" => { let up = 0.75 + 0.65 * (p.t * if p.a(Anim::Fly) > 0.3 || p.stride > 0.1 { 11.0 } else { 1.6 }).sin(); let c = lighten(pal.accent, 0.05); let e = pal.body; let g = pc(d.girth_pct).sqrt(); for s in [-1.0f32, 1.0] { b.at(v3(s * 0.02, 0.22, 0.02), rz(s * up), |b| { let turn = if s < 0.0 { ry(PI) } else { Quat::IDENTITY };
                for (len, w, a, l) in [(0.52f32, 0.34f32, 0.42f32, 0.0f32), (0.38, 0.32, -0.5, -0.006)] { b.at(v3(0.0, l, 0.0), ry(-s * a), |b| { let _ = turn; for (x, q, m) in [(0.2f32, 0.55f32, 0.0f32), (0.42, 0.9, 0.0), (0.62, 1.0, 0.0), (0.84, 0.72, 0.0), (0.3, 0.3, 1.0), (0.5, 0.62, 1.0), (0.7, 0.66, 1.0)] { b.put(bx([s * len * x * g, 0.002 * m, 0.0], [len * 0.3 * g * (1.0 - 0.25 * m), 0.012 + 0.008 * m, w * q * g], if m == 0.0 { e } else if x > 0.6 { mix(c, 0xF6E3B0, 0.3) } else { c }).r(0.8)); } for q in [-1.0f32, 1.0] { b.put(bx([s * len * 0.92 * g, 0.0, q * w * 0.18 * g], [0.03 * g, 0.024, 0.045 * g], 0xF2EEE2).r(1.0).det()); } }); } }); } }
        _ => return false,
    }
    true
}

fn hung_lantern(b: &mut Builder) { b.put(bx([0.0, -0.08, 0.0], [0.02, 0.16, 0.02], 0x3A342E).r(0.5)); b.put(bx([0.0, -0.27, 0.0], [0.17, 0.22, 0.17], 0xF2B45C).r(0.5).em(90)); b.put(bx([0.0, -0.28, 0.0], [0.175, 0.1, 0.175], 0xFFDF9A).r(0.8).em(150).det()); for y in [-0.15, -0.39] { b.put(bx([0.0, y, 0.0], [0.2, 0.035, 0.2], 0x3A342E).r(0.4)); } }

/// Things in the hand or mouth: lantern bell cage scythe umbrella candle chains. On the head: crown antler_tree nest. In front: music_box.
/// On the back: house flowers mushrooms lamps wind_key lost_things books sail. Around the body: kettle teacup. Anything else is a small parcel.
fn carried(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, size: Vec3) {
    let what = d.carry.as_str(); let swing = (p.t * 1.8).sin() * 0.14 + 0.2 * p.stride * (p.phase).sin(); let k = (size.y * 0.5).clamp(0.25, 1.4); let hand = v3(size.x * 0.62 + 0.04, size.y * 0.52, size.z * 0.2); let sunk = 1.0 - 0.5 * down(p);
    let (by, bz) = back_of(d); let back = v3(0.0, size.y * by * sunk, size.z * bz); let w = size.x.min(size.z).max(0.12);
    let g = pc(d.girth_pct); let back = match d.plan { BodyPlan::Worm => v3(0.0, 0.33 * g, -0.3), BodyPlan::Fish => v3(0.0, 0.27 * g, 0.0), BodyPlan::Quadruped => { let leg_l = 0.4 * pc(d.leg_pct); let th = 0.4 * g.powf(0.8); v3(0.0, leg_l * (1.0 - 0.86 * down(p)) + th * if d.mane && d.girth_pct >= 140 { 1.12 } else { 0.96 }, -0.05) } _ => back };
    // something that hangs: from a hand, from the mouth, or from a crook over the back
    let hang = |b: &mut Builder, k: f32, tilt: f32, f: &dyn Fn(&mut Builder)| {
        if handed(d.plan) { b.at_s(hand, rx(swing * tilt), k, |b| f(b)); }
        else if matches!(d.plan, BodyPlan::Quadruped | BodyPlan::Dragon | BodyPlan::Bird) && let Some(fa) = b.face { on_face(b, fa, |b, [y, z, gap, _]| b.at_s(v3(0.0, y - gap * 1.35, z + gap * if d.plan == BodyPlan::Dragon { 1.5 } else { 1.25 }), rx(swing * tilt), gap * 5.0, |b| f(b))); }
        else { let h = (size.z * 0.5).max(size.y * 0.9); b.at_s(v3(0.0, back.y * 0.9, back.z), Quat::IDENTITY, h, |b| { b.put(bx([0.0, 0.45, 0.0], [0.045, 1.0, 0.045], 0x6B4F35).r(0.5)); b.put(bx([0.0, 0.94, 0.14], [0.04, 0.04, 0.34], 0x6B4F35).r(0.5)); b.at_s(v3(0.0, 0.93, 0.29), rx(swing * tilt), 1.1, |b| f(b)); }); }
    };
    if let Some(rest) = what.strip_prefix("deer_") { let d = BodyDef { carry: Sym::new(rest), ..*d }; return carried(b, &d, pal, p, size); }
    if beasts::frame_of(d).is_some() || features(b, d, pal, p, what) { return; }
    match what {
        "lantern" => hang(b, k, 1.0, &hung_lantern),
        "bell" => hang(b, k, 1.6, &|b| { b.put(bx([0.0, -0.16, 0.0], [0.24, 0.24, 0.24], 0xB08D3E).r(0.6).tp(0.55, AX_Y).fl(F_GLOSS)); b.put(bx([0.0, -0.3, 0.0], [0.07; 3], 0x5A4622).r(1.0)); }),
        "cage" => hang(b, k, 1.0, &|b| { for i in 0..8u32 { let a = i as f32 / 8.0 * TAU; b.put(bx([a.sin() * 0.13, -0.24, a.cos() * 0.13], [0.018, 0.34, 0.018], 0x4A4A52).r(0.5)); } for y in [-0.06, -0.42] { b.put(bx([0.0, y, 0.0], [0.3, 0.03, 0.3], 0x3E3E46).r(0.8)); } b.put(bx([0.0, -0.28 + 0.03 * (p.t * 3.0).sin(), 0.0], [0.08; 3], pal.glow_col).r(1.0).em(160)); }),
        "candle" => hang(b, k, 0.0, &|b| { let (x, y) = if d.plan == BodyPlan::Biped && !b.grim { (-0.14, -0.1) } else { (0.0, 0.0) }; b.at(v3(x, y, 0.0), Quat::IDENTITY, |b| { b.put(bx([0.0, 0.0, 0.0], [0.07, 0.2, 0.07], 0xEFE6D2).r(0.6)); b.put(bx([0.0, 0.15, 0.0], [0.05, 0.1 + 0.02 * (p.t * 11.0).sin(), 0.05], 0xFFB84D).r(1.0).tp(0.3, AX_Y).em(200)); }); }),
        "chains" => for s in [-1.0f32, 1.0] { b.at(v3(s * size.x * 0.5, size.y * 0.6, 0.0), Quat::IDENTITY, |b| chain(b, 0, 6, size.y * 0.09, 0.05 * k, 0.05 * k, &|i| bx([0.0; 3], [0.1; 3], if i % 2 == 0 { 0x6A6A72 } else { 0x4A4A52 }).r(0.8).fl(F_GLOSS), &|i| rx((p.t * 1.5 - i as f32 * 0.5 + s).sin() * 0.1 + 0.15 * p.stride))); },
        "crown" | "antler_tree" | "nest" => {
            let worn = |b: &mut Builder| match what {
                "crown" => for i in 0..7u32 { let a = i as f32 / 7.0 * TAU; b.put(bx([a.sin() * 0.14, 0.05, a.cos() * 0.14], [0.1, 0.17, 0.03], 0xD9A441).r(0.3).tp(0.3, AX_Y).rot(ry(a)).fl(F_GLOSS)); },
                "nest" => { b.put(bx([0.0, 0.03, 0.0], [0.42, 0.12, 0.42], 0x8A6A48).r(1.0).pat(Pattern::Weave, 0x5A4632, 60)); for i in 0..3u32 { let a = i as f32 * 2.1; b.put(bx([a.sin() * 0.08, 0.11, a.cos() * 0.08], [0.11, 0.15, 0.11], [0xE6DCC6, 0xB9CFD2, 0xE0C8B0][i as usize]).r(1.0)); } }
                _ => for i in 0..6u32 { let a = i as f32 / 6.0 * TAU; b.at(Vec3::ZERO, ry(a) * rx(0.55), |b| { b.put(bx([0.0, 0.2, 0.0], [0.045, 0.46, 0.045], pal.bone).r(0.5).tp(0.5, AX_Y)); if b.grim { b.put(bx([0.0, 0.45, 0.0], [0.03, 0.06, 0.03], 0xE6DEC8).r(0.5)); b.put(bx([0.0, 0.5, 0.0], [0.028, 0.06 + 0.012 * (p.t * 9.0 + i as f32 * 2.0).sin(), 0.028], 0xFFC46A).r(1.0).tp(0.4, AX_Y).em(190)); } else { b.put(bx([0.0, 0.42, 0.0], [0.2, 0.15, 0.2], if i % 2 == 0 { pal.accent } else { lighten(pal.accent, 0.12) }).r(0.95).fl(F_FUR).em(pal.glow)); } }); },
            };
            match b.face { Some(fa) if b.grim && matches!(d.plan, BodyPlan::Stalker | BodyPlan::Skeletal | BodyPlan::Shade | BodyPlan::Centaur | BodyPlan::Biped | BodyPlan::Wisp) => on_face(b, fa, |b, [y, z, gap, _]| b.at_s(v3(0.0, y + gap * 2.2, z - gap * 2.3), Quat::IDENTITY, gap * if what == "antler_tree" { 22.0 } else { 14.0 }, worn)),
                Some(fa) if !matches!(d.plan, BodyPlan::Treant | BodyPlan::Tentacled | BodyPlan::Jelly | BodyPlan::Worm) => on_face(b, fa, |b, [y, z, gap, _]| b.at_s(v3(0.0, y + gap * if matches!(d.plan, BodyPlan::Quadruped | BodyPlan::Dragon | BodyPlan::Bird) { 1.0 } else { 1.7 }, z - gap * if d.plan == BodyPlan::Mask { 0.3 } else { 1.7 }), Quat::IDENTITY, gap * 6.5, worn)),
                _ => b.at_s(v3(0.0, size.y * 0.96, if d.plan == BodyPlan::Tentacled { -size.z * 0.12 } else { 0.0 }), Quat::IDENTITY, k, worn) }
        }
        "scythe" => b.at_s(hand, rx(-0.25 - 1.2 * p.strike() - 0.8 * p.mv.wind) * rz(-0.15), k, |b| { b.put(bx([0.0, 0.1, 0.0], [0.045, 1.5, 0.045], 0x5A4632).r(0.5)); b.put(bx([0.0, 0.82, 0.3], [0.03, 0.12, 0.7], 0xB9BEC6).r(0.3).tp(0.15, AX_Z).rot(rx(0.25)).fl(F_GLOSS)); }),
        "umbrella" => b.at_s(if handed(d.plan) { hand } else { back }, rz(0.12 + swing * 0.2), if handed(d.plan) { (size.y * 0.63).max(0.2) } else { k }, |b| { b.put(bx([0.0, 0.35, 0.0], [0.03, 1.1, 0.03], 0x3A342E).r(0.5)); for i in 0..4 { let s = 1.05 - 0.24 * i as f32; b.put(bx([0.0, 0.86 + 0.065 * i as f32, 0.0], [s, 0.1, s], if i % 2 == 0 { pal.accent } else { lighten(pal.accent, 0.25) }).r(1.0).tp(0.72, AX_Y)); } }),
        "music_box" => b.at_s(v3(0.0, size.y * 0.45, size.z * 0.55 + 0.08), Quat::IDENTITY, k, |b| { b.put(bx([0.0, 0.0, 0.0], [0.26, 0.15, 0.18], 0x7A4B2E).r(0.3)); b.at(v3(0.15, 0.0, 0.0), rx(p.t * 2.5), |b| b.put(bx([0.03, 0.05, 0.0], [0.02, 0.12, 0.02], 0xD9A441).r(0.5))); }),
        "house" => b.at_s(back, ry(0.35), w * 0.95, |b| { b.put(bx([0.0, 0.26, 0.0], [0.52, 0.56, 0.6], 0xE6D8BC).r(0.12)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.18, 0.64, 0.0], [0.5, 0.07, 0.76], 0x9A5B44).r(0.2).rot(rz(-s * 0.75)).pat(Pattern::Tiles, 0x6E3E30, 50)); } b.put(bx([0.16, 0.86, -0.14], [0.12, 0.3, 0.12], 0x8D8579).r(0.2));
            b.put(bx([-0.12, 0.3, 0.302], [0.14, 0.16, 0.02], 0xFFCF7A).r(0.2).em(130)); b.put(bx([0.13, 0.17, 0.302], [0.16, 0.34, 0.02], 0x5A4632).r(0.4)); for i in 0..3 { let t = (p.t * 0.35 + i as f32 / 3.0).fract(); b.put(bx([0.16 + 0.1 * t, 1.04 + 0.5 * t, -0.14 - 0.1 * t], [0.1 + 0.14 * t; 3], 0xD8D8D4).r(1.0).det()); } }),
        "flowers" | "mushrooms" => for i in 0..11u32 { let (r, a) = (hash01(i * 7 + 3).sqrt() * 0.42, i as f32 * 2.4); let h = w * (0.12 + 0.2 * hash01(i * 5 + 1)); let sway = rz((p.t * 1.6 + i as f32).sin() * 0.1);
            b.at(back + v3(a.sin() * r * size.x, -w * 0.12, a.cos() * r * size.z * if by > 0.9 { 0.9 } else { 0.55 }), sway, |b| { let s = w * (0.13 + 0.07 * hash01(i)); if what == "flowers" { b.put(bx([0.0, h * 0.5, 0.0], [w * 0.025, h + w * 0.1, w * 0.025], 0x6F8F5A).r(0.5)); b.put(bx([0.0, h, 0.0], [s, s * 0.55, s], [pal.accent, 0xE8D9A0, 0xD98A9A, 0xB9A6DC][i as usize % 4]).r(0.9)); b.put(bx([0.0, h + s * 0.26, 0.0], [s * 0.4, s * 0.2, s * 0.4], 0xF2E3A0).r(1.0).det()); }
                else { b.put(bx([0.0, h * 0.4, 0.0], [s * 0.35, h + w * 0.1, s * 0.35], 0xE6DCC6).r(0.6)); b.put(bx([0.0, h, 0.0], [s * 1.35, s * 0.75, s * 1.35], if i % 3 == 0 { lighten(pal.accent, 0.2) } else { pal.accent }).r(1.0).tp(0.6, AX_Y).em(pal.glow / 5)); } }); },
        "lamps" => for i in 0..6u32 { let s = if i % 2 == 0 { -1.0f32 } else { 1.0 }; let r = (i / 2) as f32; b.at_s(back + v3(s * size.x * 0.36, size.y * 0.04 - 0.02 * r, size.z * (0.16 - 0.17 * r)), rx(swing + 0.1 * (p.t * 1.3 + i as f32).sin()) * rz(s * 0.12), w * 0.62, hung_lantern); },
        "wind_key" => b.at_s(back, rx(-0.35) * ry(p.t * 1.1), w * 1.5, |b| { b.put(bx([0.0, 0.2, 0.0], [0.07, 0.5, 0.07], 0xB08D3E).r(0.6).fl(F_GLOSS)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.17, 0.55, 0.0], [0.3, 0.32, 0.06], 0xD9A441).r(0.9).fl(F_GLOSS)); b.put(bx([s * 0.18, 0.55, 0.0], [0.13, 0.14, 0.07], 0x5A4622).r(0.9).det()); } }),
        "books" => b.at_s(back, Quat::IDENTITY, w, |b| for i in 0..5u32 { b.put(bx([0.03 * (i as f32 * 2.3).sin(), 0.06 + 0.115 * i as f32, 0.0], [0.5 - 0.04 * i as f32, 0.11, 0.38], [0x8A5A54, 0x54718A, 0xB58A4A, 0x6B8A5A, 0x7A6A9A][i as usize]).r(0.15).rot(ry((i as f32 * 1.9).sin() * 0.35))); b.put(bx([0.03 * (i as f32 * 2.3).sin(), 0.06 + 0.115 * i as f32, 0.02], [0.5 - 0.04 * i as f32, 0.075, 0.37], 0xEFE6D2).r(0.05).rot(ry((i as f32 * 1.9).sin() * 0.35)).det()); }),
        "sail" => b.at_s(back, rz(swing * 0.4), size.y.max(w) * 0.9, |b| { b.put(bx([0.0, 0.55, 0.0], [0.05, 1.2, 0.05], 0x6B4F35).r(0.5)); for i in 0..3 { let k = i as f32; b.put(bx([0.0, 0.92 - 0.27 * k, 0.05 + 0.03 * (p.t * 1.7 + k).sin()], [0.5 + 0.16 * k, 0.26, 0.03], if i % 2 == 0 { 0xEFE6D2 } else { pal.accent }).r(0.4)); } }),
        "kettle" | "teacup" => { let t = what == "teacup"; let (c, trim) = if t { (0xE9E3D6, 0x7E96A8) } else { (0xA8653F, 0x6E4530) }; let r = match d.plan { BodyPlan::Dragon => 0.98 * g, BodyPlan::Tentacled => 0.66 * g, _ => size.x * 1.1 }; let h = match d.plan { BodyPlan::Tentacled => size.y * 0.42, BodyPlan::Dragon => 0.5 * g, _ => size.y * 0.6 };
            b.at(v3(0.0, if d.plan == BodyPlan::Tentacled { size.y * 0.12 } else { 0.02 }, if d.plan == BodyPlan::Dragon { 0.03 } else { 0.0 }), Quat::IDENTITY, |b| {
            b.put(bx([0.0, h * 0.5, 0.0], [r, h, r], c).r(0.95).tp(if t { 1.3 } else { 0.86 }, AX_Y).fl(F_GLOSS));
            for i in 0..12u32 { let a = i as f32 / 12.0 * TAU; let q = r * if t { 0.5 } else { 0.4 }; b.put(bx([a.sin() * q, h * 0.96, a.cos() * q], [r * 0.3, h * 0.13, r * 0.1], trim).r(0.9).rot(ry(a)).fl(F_GLOSS)); }
            if !t { b.at(v3(-r * 0.44, h * 0.4, 0.0), rz(0.7), |b| { b.put(bx([0.0, r * 0.18, 0.0], [r * 0.15, r * 0.44, r * 0.15], c).r(0.7).tp(0.7, AX_Y).fl(F_GLOSS)); b.put(bx([0.0, r * 0.4, 0.0], [r * 0.15, r * 0.05, r * 0.15], trim).r(0.7)); }); }
            for (x, y, wd, hh) in [(0.52f32, 0.74f32, 0.22f32, 0.09f32), (0.62, 0.52, 0.08, 0.46), (0.52, 0.3, 0.22, 0.09)] { b.put(bx([x * r, h * y, 0.0], [wd * r, hh * h.max(r * 0.6), r * 0.09], trim).r(0.8)); } });
            for i in 0..3 { let q = (p.t * 0.5 + i as f32 / 3.0).fract(); let s = r * (0.09 + 0.16 * q); b.put(bx([-r * (0.7 + 0.1 * q), h * (1.0 + 0.9 * q), 0.03 * (q * 9.0).sin()], [s; 3], 0xEDEFEF).r(1.0).det()); } }
        "lost_things" => b.at_s(back - Vec3::Y * w * 0.1, Quat::IDENTITY, w * 0.85, |b| {
            b.at(v3(-0.1, 0.0, 0.34), ry(0.5) * rz(0.12), |b| { b.put(bx([0.0, 0.22, 0.0], [0.3, 0.04, 0.3], 0x9A7048).r(0.2)); b.put(bx([0.0, 0.42, -0.13], [0.3, 0.4, 0.04], 0x9A7048).r(0.2)); for (x, z) in [(-0.12f32, -0.12f32), (0.12, -0.12), (-0.12, 0.12), (0.12, 0.12)] { b.put(bx([x, 0.1, z], [0.04, 0.24, 0.04], 0x6B4F35).r(0.2)); } });
            b.at(v3(0.12, 0.12, -0.06), ry(-0.3), |b| { b.put(bx([0.0, 0.05, 0.0], [0.42, 0.28, 0.3], 0x7A4B2E).r(0.2)); b.put(bx([0.0, 0.16, 0.0], [0.44, 0.06, 0.32], 0xB08D3E).r(0.3)); });
            b.at(v3(0.06, 0.34, -0.06), rz(0.5) * rx(0.2), |b| { b.put(bx([0.0, 0.22, 0.0], [0.03, 0.6, 0.03], 0x3A342E).r(0.4)); b.put(bx([0.0, 0.46, 0.0], [0.42, 0.16, 0.42], 0xB5533E).r(1.0).tp(0.3, AX_Y)); });
            b.at(v3(0.0, 0.06, -0.5), ry(1.2) * rz(0.18), |b| { b.put(bx([0.0, 0.1, 0.0], [0.3, 0.2, 0.62], 0x54718A).r(0.8).tp(1.3, AX_Y)); b.put(bx([0.0, 0.19, 0.0], [0.22, 0.05, 0.48], 0x3A4A58).r(0.8)); });
            b.at(v3(-0.26, 0.08, -0.12), rz(0.2), |b| { b.put(bx([0.0, 0.3, 0.0], [0.05, 0.7, 0.05], 0x4A4A52).r(0.4)); b.put(bx([0.0, 0.7, 0.0], [0.15, 0.18, 0.15], 0xFFCF7A).r(0.5).em(120)); }); }),
        _ => hang(b, k, 1.0, &|b| b.put(bx([0.0, -0.08, 0.0], [0.1, 0.18, 0.1], pal.accent).r(0.6))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NEW: [BodyPlan; 14] = [BodyPlan::Stalker, BodyPlan::Spider, BodyPlan::Centipede, BodyPlan::Tentacled, BodyPlan::Mask, BodyPlan::Treant, BodyPlan::Golem, BodyPlan::Dragon, BodyPlan::Jelly, BodyPlan::Swarm, BodyPlan::Centaur, BodyPlan::Worm, BodyPlan::Skeletal, BodyPlan::Shade];
    #[test]
    fn every_new_plan_builds_in_every_pose_with_every_trim() {
        for plan in NEW.into_iter().chain([BodyPlan::Quadruped, BodyPlan::Bird, BodyPlan::Bug, BodyPlan::Biped]) { for (i, carry) in ["", "lantern", "bell", "chains", "crown", "cage", "scythe", "umbrella", "music_box", "candle", "antler_tree", "nest", "house", "flowers", "mushrooms", "lamps", "wind_key", "books", "sail", "kettle", "teacup", "lost_things", "parcel", "mane_ruff", "horse_crest", "zebra", "tiger_stripes", "whiskers", "eye_patches", "fox_brush", "curled_brush", "flippers", "scaly_snout", "log_snout", "monkey_face", "owl_disc", "bat_ears", "puffin_bill", "broad_wings"].iter().enumerate() {
            let d = BodyDef { plan, heads: (i % 4) as u8, bones: i % 2 == 0, veil: (i * 4) as u8, twitch: (i * 4) as u8, mouth: (i % 6) as u8, carry: Sym::new(carry), hover: (i % 4) as u8, ..Default::default() };
            let pal = Pal::from_look(&Look::default(), &Props::EMPTY);
            for a in [Anim::Idle, Anim::Walk, Anim::Run, Anim::Fly, Anim::Attack, Anim::Sleep, Anim::Dead] { for kind in 0..=16u8 {
                let mut p = Pose::still(3, 1.7 + kind as f32).with(a); p.mv = Tell { kind, wind: 0.7, act: 0.3, dark: 1.0 };
                let mut out = Vec::new(); let mut b = Builder::new(&mut out, 1024, Xf::ID, 1.0); creature(&mut b, &d, &pal, &p);
                assert!(out.len() > 8 && out.len() < 400, "{plan:?} {carry} {a:?}: {} parts", out.len()); assert!(out.iter().all(|q| q.pos.iter().chain(&q.half).all(|v| v.is_finite() && v.abs() < 20.0)), "{plan:?} {a:?}"); } } } }
    }
    /// The frightening bodies: every plan that has one, in every pose, with every mouth and number of eyes. None may be drawn with
    /// a blush, and each stays inside a budget a crowd of them can afford.
    #[test] fn the_frightening_ones_build_and_never_blush() {
        let harm = Pal::from_look(&Look::default(), &Props::of(&[(Prop::Dread, 60), (Prop::Aggressive, 80)]));
        for plan in NEW.into_iter().chain([BodyPlan::Biped, BodyPlan::Wisp, BodyPlan::Blob, BodyPlan::Quadruped]) { for i in 0..24u8 { let d = BodyDef { plan, mouth: i % 6, eyes: i % 9, glow_eyes: i % 2 == 0, arm_pct: i * 9, veil: (i % 11) * 10, twitch: (i % 5) * 25, bones: i % 7 == 0, leg_pct: 60 + i * 6, ..Default::default() };
            for a in [Anim::Idle, Anim::Walk, Anim::Run, Anim::Attack, Anim::Sleep, Anim::Dead] { let mut p = Pose::still(i as u32, 0.7 + i as f32 * 3.1).with(a); p.mv = Tell { kind: i % 17, wind: (i % 3) as f32 * 0.5, act: 0.0, dark: 1.0 };
                let mut out = Vec::new(); let mut b = Builder::new(&mut out, 1024, Xf::ID, 1.0); b.shine = 1.0; creature(&mut b, &d, &harm, &p); assert!(out.len() > 6 && out.len() <= 220, "{plan:?} {i}: {} parts", out.len());
                assert!(out.iter().all(|q| q.pos.iter().chain(&q.half).all(|v| v.is_finite() && v.abs() < 20.0)), "{plan:?} {a:?}"); assert!(out.iter().all(|q| q.flags & 255 != SH_BLUSH as u32), "{plan:?} blushes"); } } }
    }
    #[test] fn animal_frames_stand_on_the_ground_in_every_pose() {
        for (i, word) in ["cat", "big_cat", "lion", "tiger", "dog", "fox", "horse", "zebra", "bear", "panda"].into_iter().enumerate() { let d = BodyDef { carry: Sym::new(word), mane: i % 2 == 0, ears: (i % 4) as u8, ..Default::default() }; assert!(beasts::frame_of(&d).is_some(), "{word}"); let pal = Pal::from_look(&Look::default(), &Props::EMPTY);
            for a in [Anim::Idle, Anim::Walk, Anim::Run, Anim::Sit, Anim::Sleep, Anim::Eat, Anim::Attack, Anim::Dead] { for m in [Mood::Content, Mood::Joy, Mood::Anger, Mood::Fear] { for k in 0..5 { let mut p = Pose::still(3, 1.3 + k as f32).with(a).feel(m, 1.0); p.phase = k as f32 * 1.3; let mut out = Vec::new(); let mut b = Builder::new(&mut out, 512, Xf::ID, 1.0); creature(&mut b, &d, &pal, &p); assert!((20..=96).contains(&out.len()), "{word} {a:?}: {} parts", out.len());
                let low = out.iter().filter(|q| q.flags & 255 == 0).map(|q| q.pos[1]).fold(f32::MAX, f32::min); assert!((-0.16..0.32).contains(&low), "{word} {a:?} {m:?}: lowest part at {low:.2}"); } } } }
    }
    #[test] fn moves_have_indices() { assert_eq!(move_index("charge"), 1); assert_eq!(move_index("enrage"), 16); assert_eq!(move_index("nope"), 0); }
}
