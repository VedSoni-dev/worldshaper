//! Four-legged animals with a frame of their own: cats, big cats, dogs, foxes, horses, bears. Everything that a person knows by
//! heart about these animals (how a cat sits, what a tail means, that a horse sleeps standing) is in the pose, not in the paint.
//! A species asks for a frame with `BodyDef::carry`: cat big_cat lion tiger dog fox horse zebra bear panda deer ox, and `deer_<thing>` for a deer that also carries something (and the older words
//! whiskers mane_ruff tiger_stripes fox_brush horse_crest eye_patches mean the same frames). The `*_pct` proportions still bend it.
use super::body::*;
use super::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Frame { Cat, Big, Dog, Fox, Horse, Bear, Deer, Ox }
/// The frame a species asks for, if any. Only for `BodyPlan::Quadruped`.
pub fn frame_of(d: &BodyDef) -> Option<Frame> {
    if d.plan != BodyPlan::Quadruped || d.carry.is_none() { return None; }
    let word = d.carry.as_str(); if word.starts_with("deer_") { return Some(Frame::Deer); }
    Some(match word { "cat" => Frame::Cat, "big_cat" | "lion" | "tiger" | "mane_ruff" | "tiger_stripes" => Frame::Big, "dog" => Frame::Dog, "fox" | "fox_brush" => Frame::Fox, "horse" | "horse_crest" | "zebra" => Frame::Horse, "bear" | "panda" | "eye_patches" => Frame::Bear, "deer" => Frame::Deer, "ox" => Frame::Ox, _ => return None })
}
/// Leg length front and hind, leg width, chest and loin (w, h), length, neck (length, width, angle up), head size, muzzle (w, h, l, y).
struct Build { lf: f32, lh: f32, lw: f32, chest: [f32; 2], loin: [f32; 2], len: f32, neck: [f32; 3], hs: f32, muz: [f32; 4] }
fn build(k: Frame) -> Build { match k {
    Frame::Cat => Build { lf: 0.29, lh: 0.32, lw: 0.066, chest: [0.19, 0.21], loin: [0.2, 0.2], len: 0.6, neck: [0.09, 0.14, 0.75], hs: 0.25, muz: [0.5, 0.3, 0.2, -0.22] },
    Frame::Big => Build { lf: 0.4, lh: 0.42, lw: 0.105, chest: [0.29, 0.34], loin: [0.25, 0.27], len: 0.86, neck: [0.17, 0.23, 0.6], hs: 0.29, muz: [0.62, 0.42, 0.42, -0.2] },
    Frame::Dog => Build { lf: 0.4, lh: 0.42, lw: 0.075, chest: [0.23, 0.3], loin: [0.18, 0.2], len: 0.66, neck: [0.21, 0.15, 0.95], hs: 0.25, muz: [0.48, 0.38, 0.58, -0.17] },
    Frame::Fox => Build { lf: 0.37, lh: 0.39, lw: 0.058, chest: [0.19, 0.22], loin: [0.16, 0.18], len: 0.62, neck: [0.15, 0.13, 0.8], hs: 0.24, muz: [0.36, 0.26, 0.6, -0.2] },
    Frame::Horse => Build { lf: 0.56, lh: 0.58, lw: 0.082, chest: [0.33, 0.42], loin: [0.33, 0.38], len: 0.98, neck: [0.3, 0.2, 0.9], hs: 0.23, muz: [0.62, 0.62, 1.05, -0.1] },
    Frame::Deer => Build { lf: 0.5, lh: 0.53, lw: 0.058, chest: [0.22, 0.28], loin: [0.2, 0.25], len: 0.7, neck: [0.24, 0.14, 1.02], hs: 0.23, muz: [0.52, 0.44, 0.66, -0.16] },
    Frame::Ox => Build { lf: 0.36, lh: 0.36, lw: 0.11, chest: [0.4, 0.5], loin: [0.34, 0.42], len: 0.88, neck: [0.15, 0.3, 0.3], hs: 0.3, muz: [0.74, 0.62, 0.56, -0.17] },
    Frame::Bear => Build { lf: 0.34, lh: 0.35, lw: 0.14, chest: [0.42, 0.43], loin: [0.43, 0.42], len: 0.74, neck: [0.13, 0.28, 0.35], hs: 0.34, muz: [0.48, 0.38, 0.42, -0.2] },
} }
#[inline] fn soft(v: u8) -> f32 { (v as f32 / 100.0).max(0.05).sqrt() }
#[inline] fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// Front leg: shoulder, elbow, paw. `fold` 0 = straight .. 1 = tucked under the chest.
fn foreleg(b: &mut Builder, k: Frame, at: Vec3, l: f32, w: f32, swing: f32, fold: f32, coat: u32, col: u32, foot: u32) {
    b.at(at, rx(swing + 0.9 * fold), |b| { b.put(bx([0.0, -l * 0.25, 0.0], [w * 1.12, l * 0.56, w * 1.25], coat).r(0.7).tp(1.15, AX_Y));
        b.at(v3(0.0, -l * 0.5, 0.0), rx(-2.2 * fold), |b| { b.put(bx([0.0, -l * 0.23, 0.0], [w * 0.86, l * 0.5, w * 0.86], col).r(0.6)); b.at(v3(0.0, -l * 0.48, 0.0), rx((1.3 * fold - swing * 0.6).clamp(-0.7, 1.4)), |b| paw(b, k, w, foot)); }); });
}
/// Hind leg with a hock: thigh forward, shank back, the long foot down.
fn hindleg(b: &mut Builder, k: Frame, at: Vec3, l: f32, w: f32, swing: f32, fold: f32, coat: u32, col: u32, foot: u32) {
    let plant = k == Frame::Bear; let (a, c) = if plant { (0.18, 0.3) } else { (0.36, 0.86) };
    b.at(at, rx(swing - a - 1.15 * fold), |b| { b.put(bx([0.0, -l * 0.19, -w * 0.1], [w * 1.35, l * 0.5, w * if plant { 1.5 } else { 2.1 }], coat).r(0.85).tp(1.5, AX_Y));
        b.at(v3(0.0, -l * 0.42, 0.0), rx(c + 1.9 * fold), |b| { b.put(bx([0.0, -l * 0.19, 0.0], [w * 0.92, l * 0.42, w * 0.98], col).r(0.6).tp(1.2, AX_Y));
            b.at(v3(0.0, -l * 0.37, 0.0), rx(a - c - 0.75 * fold - swing * 0.5), |b| { let m = if plant { 0.16 } else { 0.24 }; b.put(bx([0.0, -l * m * 0.5, 0.0], [w * 0.74, l * m * 1.2, w * 0.74], col).r(0.6)); b.at(v3(0.0, -l * m, 0.0), Quat::IDENTITY, |b| paw(b, k, w, foot)); }); }); });
}
fn paw(b: &mut Builder, k: Frame, w: f32, col: u32) {
    match k { Frame::Horse | Frame::Deer | Frame::Ox => b.put(bx([0.0, -w * 0.05, w * 0.12], [w * 1.12, w * 0.95, w * 1.25], col).r(0.3).tp(0.82, AX_Y)),
        Frame::Bear => { b.put(bx([0.0, 0.0, w * 0.3], [w * 1.05, w * 0.5, w * 1.6], col).r(0.8)); for i in 0..3 { b.put(bx([(i as f32 - 1.0) * w * 0.3, -w * 0.06, w * 1.12], [w * 0.1, w * 0.12, w * 0.3], 0xD8CDB4).r(0.3).tp(0.4, AX_Z).det()); } }
        _ => b.put(bx([0.0, w * 0.06, w * 0.28], [w * 1.2, w * 0.56, w * 1.55], col).r(0.9)) }
}
/// A tail in six pieces. `up` lifts it at the root, `curl` bends each piece after, `side` swings it, `tip` flicks the end.
fn tail(b: &mut Builder, len: f32, w: f32, up: f32, curl: f32, side: f32, tip: f32, col: u32, end: u32, bush: f32) {
    fn seg(b: &mut Builder, i: u32, l: f32, w: f32, up: f32, curl: f32, side: f32, tip: f32, col: u32, end: u32, bush: f32) {
        let k = i as f32 / 5.0; let fat = 1.0 + bush * (k * PI * 0.9 + 0.25).sin(); let s = w * fat * (1.0 - 0.3 * k * (1.0 - (bush * 0.5).min(1.0)));
        b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, 0.0, -l) }, rx(if i == 0 { up } else { curl }) * ry(side + if i >= 4 { tip } else { 0.0 }), |b| { b.put(bx([0.0, 0.0, -l * 0.5], [s, s, l * 1.3], if i >= 4 { end } else { col }).r(0.95).fl(if bush > 0.4 { F_FUR } else { 0 })); if i < 5 { seg(b, i + 1, l, w, up, curl, side, tip, col, end, bush); } });
    }
    if len > 0.02 { seg(b, 0, len / 6.0, w, up, curl, side, tip, col, end, bush); }
}

/// A stripe round a rounded trunk: one piece for the flanks, one for the back, so no corner stands out.
fn band(b: &mut Builder, z: f32, w: f32, h: f32, t: f32, col: u32) { b.put(bx([0.0, h * 0.02, z], [w * 1.014, h * 0.58, t], col).r(0.2)); b.put(bx([0.0, h * 0.1, z], [w * 0.62, h * 0.83, t], col).r(0.2)); b.put(bx([0.0, h * 0.06, z], [w * 0.86, h * 0.78, t], col).r(0.2)); }
pub fn draw(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, k: Frame) {
    let word = d.carry.as_str(); let mut q = build(k); let (lg, gi, nk, hd) = (soft(d.leg_pct), soft(d.girth_pct), soft(d.neck_pct), soft(d.head_pct));
    q.lf *= lg; q.lh *= lg; q.lw *= gi.powf(0.6); for v in [&mut q.chest, &mut q.loin] { v[0] *= gi; v[1] *= gi; } q.neck[0] *= nk; q.neck[1] *= gi; q.hs *= hd;
    let f = face(p); let (sleep, dead, sit0, eat, run, wor) = (p.a(Anim::Sleep), p.a(Anim::Dead), p.a(Anim::Sit), p.a(Anim::Eat), p.a(Anim::Run), p.a(Anim::Worship)); let (joy, anger, fear, sorrow, curious) = (p.m(Mood::Joy), p.m(Mood::Anger), p.m(Mood::Fear), p.m(Mood::Sorrow), p.m(Mood::Curiosity));
    let cat = matches!(k, Frame::Cat | Frame::Big); let hoof = matches!(k, Frame::Horse | Frame::Deer | Frame::Ox); let horse = hoof; let bear = k == Frame::Bear; let still = (1.0 - p.stride * 2.0).clamp(0.0, 1.0) * (1.0 - sleep) * (1.0 - dead);
    let strike = p.strike(); let wind = p.mv.wind; let crouch = if cat { (0.5 * wind + 0.18 * anger * p.stride).min(0.6) } else { 0.15 * wind };
    // horses sleep and rest on their feet; everybody else goes down
    let (sit, lie) = if horse { (0.0, 0.0) } else { (sit0 * (1.0 - dead), sleep * (1.0 - dead)) }; let curl = if matches!(k, Frame::Cat | Frame::Dog | Frame::Fox) { lie } else { 0.0 }; let rest = if horse { sleep.max(0.6 * sit0) } else { 0.0 };
    let bow = if k == Frame::Dog && joy > 0.3 { still * (1.0 - sit) * ((p.t * 0.9).sin() * 3.0 - 1.6).clamp(0.0, 1.0) } else { 0.0 };
    let arch = if k == Frame::Cat { fear * (1.0 - lie) } else { 0.0 };
    let up = if bear { sit } else { 0.0 }; // a bear sits like a person
    let fh = q.lf * (1.0 - 0.78 * lie - 0.42 * crouch - 0.55 * bow - 0.3 * wor - 0.2 * sit * (!bear) as u32 as f32 * 0.0 - 0.75 * dead); let hh = q.lh * (1.0 - 0.8 * lie - 0.3 * crouch - 0.86 * sit - 0.75 * dead);
    let bound = run * (p.phase).sin(); let bob = p.breath() * 0.004 + (p.phase * 2.0).sin() * 0.012 * p.stride + run * (p.phase + 0.6).cos().max(0.0) * 0.06; let half = q.len * 0.5 * (1.0 - 0.34 * sit * (1.0 - up)); let pitch = -((fh - hh) / q.len).atan() - 0.12 * bound - 0.95 * up - 0.1 * strike; let y = (fh + hh) * 0.5 + bob + 0.1 * arch + 0.16 * up;
    let roll = if bear { 0.07 * p.phase.sin() * p.stride } else { 0.0 } + wind * (p.t * 21.0).sin() * 0.03 * cat as u32 as f32; let wag = if k == Frame::Dog { joy * (p.t * 13.0).sin() * 0.14 } else { 0.0 };
    let coat = |c: [f32; 3], s: [f32; 3], col: u32| pal.skin(bx(c, s, col)); let pale = (pal.body >> 16 & 255) + (pal.body >> 8 & 255) + (pal.body & 255) > 540; let panda = word == "panda" || word == "eye_patches"; let sock = match k { Frame::Fox => if pale { darken(pal.body, 0.12) } else { darken(pal.body, 0.68) }, Frame::Horse => pal.dark, Frame::Deer => darken(pal.body, 0.35), _ if panda => 0x26242A, _ => pal.body }; let first = b.out.len(); let limb = if panda { 0x26242A } else { pal.body }; let foot = match k { Frame::Horse | Frame::Deer | Frame::Ox => darken(pal.dark, 0.3), Frame::Cat => lighten(pal.body, 0.25), _ => darken(sock, 0.18) };
    let stripes = matches!(word, "tiger" | "tiger_stripes" | "zebra"); let patches = matches!(word, "panda" | "eye_patches"); let ch = q.chest[1]; let lo = q.loin[1];
    b.at(v3(0.0, y + ch * 0.35, strike * 0.16 * still), rz(roll + dead * 1.5) * rx(pitch), |b| {
        // two halves that bend at the middle: curled asleep, arched in fright, flexing at a gallop
        let flex = 0.35 * arch + 0.16 * run * (p.phase).cos(); let turn = 0.62 * curl;
        b.at(Vec3::ZERO, ry(-turn - wag) * rx(-flex), |b| { // hindquarters
            b.put(coat([0.0, -(ch - lo) * 0.12, -half * 0.5], [q.loin[0] * if bear { 1.0 } else { 0.9 }, lo * (1.0 + 0.02 * p.breath()), half * 1.15], pal.body).r(0.85)); b.put(coat([0.0, lo * 0.02, -half * 0.86], [q.loin[0] * 1.04, lo * 1.02, half * 0.62], pal.body).r(0.95)); if pal.top != pal.body { b.put(coat([0.0, lo * 0.2, -half * 0.6], [q.loin[0] * 0.86, lo * 0.74, half * 1.1], pal.top).r(0.9)); }
            if stripes { let n = if horse { 5 } else { 4 }; for i in 0..n { let z = -half * (0.12 + 0.9 * i as f32 / n as f32); band(b, z, q.loin[0] * if i as f32 > n as f32 * 0.45 { 1.04 } else { 0.9 }, lo * 1.02, 0.024 + 0.012 * (i % 2) as f32, pal.accent); } }
            for s in [-1.0f32, 1.0] { let off = if s > 0.0 { PI } else { 0.0 }; let ph = p.phase + if run > 0.5 { 0.25 * s } else { off }; let cocked = if s > 0.0 { rest } else { 0.0 };
                let sw = ph.sin() * lerp(0.42, 0.75, run) * p.stride - pitch * (1.0 - up) + 0.5 * lie - 0.35 * sit * (1.0 - up) - 0.5 * up - 0.9 * dead * 0.3; let fold = ph.cos().max(0.0) * 0.32 * p.stride + 0.55 * lie + 0.62 * sit * (1.0 - up) + 0.25 * crouch + 0.13 * cocked;
                hindleg(b, k, v3(s * (q.loin[0] * 0.5 - q.lw * 0.5 + 0.03 * sit), -lo * 0.2, -half * 0.84), q.lh * 1.04 + ch * 0.35 - lo * 0.2, q.lw, sw, fold, limb, sock, foot); }
            // ---- what the tail says
            let l = soft(d.tail_pct); let at = v3(0.0, lo * 0.3, -half * 1.08); b.at(at, Quat::IDENTITY, |b| match k {
                Frame::Cat | Frame::Big => { let up_ = -0.55 + 1.95 * joy + 1.7 * arch - 0.35 * anger - 0.8 * fear * (1.0 - arch) + 0.45 * p.stride - 0.35 * sit - 0.2 * lie; let curl_ = 0.13 + 0.02 * joy - 0.1 * anger - 0.08 * arch - 0.12 * run + 0.08 * (p.t * 0.7).sin() * still; let lash = anger * (p.t * 5.0).sin() * 0.3 + (p.t * 1.1).sin() * 0.07 * still * (1.0 - sit); let wrap = (sit * 0.42 + lie * 0.5) * (1.0 - joy); let flick = 0.5 * ((p.t * 0.6 + hash01(p.seed) * 6.0).sin().max(0.86) - 0.86) * 7.0 * (p.t * 9.0).sin() + 0.35 * joy;
                    let base = if k == Frame::Cat { 0.46 } else { 0.56 }; tail(b, base * l, (if k == Frame::Cat { 0.05 } else { 0.06 }) * (1.0 + 1.5 * fear), up_ - pitch * 0.8, curl_ * (1.0 - wrap), lash + wrap, flick, pal.body, if stripes || word == "lion" || word == "mane_ruff" { pal.accent } else { pal.top }, 0.9 * arch + if matches!(word, "lion" | "mane_ruff") { 0.05 } else { 0.0 }); }
                Frame::Dog => { let beat = (p.t * lerp(3.0, 14.0, joy)).sin() * lerp(0.05, 0.36, joy) * (1.0 - fear) * (1.0 - 0.9 * anger) * (1.0 - lie); let up_ = 0.15 + 0.75 * joy + 0.65 * anger - 1.75 * fear - 0.6 * sorrow - 0.7 * lie + 0.15 * run; tail(b, 0.3 * l, 0.055 * if pal.top != pal.body { 1.1 } else { 1.0 }, up_ - pitch * 0.7, 0.16 * (1.0 - fear) - 0.1 * fear, beat + 0.45 * lie, 0.0, pal.body, pal.top, if d.mane { 1.2 } else { 0.1 }); }
                Frame::Fox => { let up_ = -0.5 + 0.7 * joy + 0.45 * p.stride - 0.7 * fear - 0.2 * lie; tail(b, 0.44 * l.max(1.0), 0.085, up_ - pitch * 0.7, 0.07, (p.t * 1.6).sin() * 0.06 * still + 0.55 * (lie + 0.6 * sit), 0.0, pal.body, pal.accent, 0.95); }
                Frame::Horse => { let sw = held_swish(p) * still + 0.12 * (p.phase).sin() * p.stride; b.at(Vec3::ZERO, rx(-1.15 + 1.0 * run + 0.35 * p.stride + 0.4 * joy) * ry(sw) * rz(sw * 0.8), |b| { let c = pal.accent; b.put(bx([0.0, 0.0, -0.12], [0.085, 0.09, 0.28], c).r(0.9).fl(F_FUR)); b.at(v3(0.0, 0.0, -0.24), rx(-0.25) * ry(sw * 0.8), |b| { b.put(bx([0.0, 0.0, -0.13], [0.11, 0.1, 0.32], lighten(c, 0.07)).r(0.9).fl(F_FUR)); b.put(bx([0.0, 0.01, -0.3], [0.07, 0.07, 0.24], c).r(0.9).fl(F_FUR)); }); }); }
                Frame::Deer => { let flag = fear.max(0.8 * run); b.at(Vec3::ZERO, rx(-0.7 + 1.7 * flag) * ry(held_swish(p) * still), |b| { b.put(bx([0.0, 0.0, -0.05], [0.07, 0.05, 0.13], pal.body).r(0.9)); b.put(bx([0.0, -0.022, -0.055], [0.075, 0.03, 0.13], 0xF2EDE2).r(0.9)); }); }
                Frame::Ox => { let sw = held_swish(p); b.at(Vec3::ZERO, rx(-1.25 + 0.6 * run) * ry(sw), |b| { b.put(bx([0.0, 0.0, -0.13], [0.045, 0.045, 0.3], pal.body).r(0.7)); b.put(bx([0.0, 0.0, -0.31], [0.09, 0.09, 0.13], pal.accent).r(1.0).fl(F_FUR)); }); }
                Frame::Bear => b.put(bx([0.0, -0.03, 0.0], [0.09, 0.09, 0.1], if patches { 0xEFECE4 } else { pal.top }).r(1.0).rot(ry(joy * (p.t * 8.0).sin() * 0.3))),
            });
        });
        b.at(Vec3::ZERO, ry(turn + wag) * rx(flex), |b| { // forequarters
            b.put(coat([0.0, 0.0, half * 0.5], [q.chest[0], ch * (1.0 + 0.025 * p.breath()), half * 1.12], pal.body).r(0.85)); b.put(bx([0.0, -ch * 0.2, half * 0.5], [q.chest[0] * 0.84, ch * 0.66, half * 1.06], pal.belly).r(0.8).det()); if pal.top != pal.body { b.put(coat([0.0, ch * 0.2, half * 0.45], [q.chest[0] * 0.88, ch * 0.68, half * 1.05], pal.top).r(0.9)); }
            if d.spikes { for i in 0..4 { b.put(bx([0.0, ch * 0.56, half * (0.95 - 0.3 * i as f32)], [0.045, 0.14 - 0.01 * i as f32, 0.08], pal.accent).r(0.3).tp(0.15, AX_Y).rot(rx(-0.35))); } }
            if d.mane && matches!(k, Frame::Ox | Frame::Deer) { let deer = k == Frame::Deer; for i in 0..if deer { 4 } else { 7 } { let a = (i as f32 - if deer { 1.5 } else { 3.0 }) * if deer { 0.7 } else { 0.55 }; b.put(bx([a.sin() * q.chest[0] * 0.42, if deer { -ch * 0.05 - a.cos() * ch * 0.25 } else { ch * 0.12 + a.cos() * ch * 0.28 }, half * (0.86 - 0.3 * (i % 2) as f32)], [q.chest[0] * 0.55, ch * 0.62, half * 0.5], if i % 2 == 0 { lighten(pal.top, 0.1) } else { pal.top }).r(0.95).fl(F_FUR)); } }
            if bear { b.put(coat([0.0, ch * 0.32, half * 0.5], [q.chest[0] * 0.8, ch * 0.6, half * 0.9], if patches { 0x26242A } else { lighten(pal.top, 0.08) }).r(1.0).fl(F_FUR)); if patches { b.put(bx([0.0, 0.0, half * 0.72], [q.chest[0] * 1.03, ch * 1.03, half * 0.56], 0x26242A).r(0.85).fl(F_FUR)); } }
            if stripes { let n = if horse { 5 } else { 4 }; for i in 0..n { let z = half * (0.1 + 0.88 * i as f32 / n as f32); band(b, z, q.chest[0], ch, 0.024 + 0.012 * (i % 2) as f32, pal.accent); } }
            for s in [-1.0f32, 1.0] { let off = if s > 0.0 { PI } else { 0.0 } + if run > 0.5 { 0.0 } else { PI * 0.5 }; let ph = p.phase + if run > 0.5 { PI * 0.85 + 0.3 * s } else { off }; let reach = strike * if s > 0.0 { 1.3 } else { 0.7 } + 0.5 * bow;
                let sw = ph.sin() * lerp(0.4, 0.8, run) * p.stride - pitch * (1.0 - up) - 0.7 * lie * (1.0 - curl) - reach - 0.35 * up - 0.5 * dead; let fold = ph.cos().max(0.0) * 0.3 * p.stride + 0.72 * curl + 0.12 * crouch + 0.2 * lie * (1.0 - curl);
                foreleg(b, k, v3(s * (q.chest[0] * 0.5 - q.lw * 0.5), -ch * 0.24, half * 0.82), q.lf + ch * 0.12, q.lw, sw, fold, limb, sock, foot); }
            // ---- neck and head
            let level = q.neck[2] * (1.0 - 0.35 * run); let graze = eat * if horse { 1.95 } else { 1.35 }; let low = 0.75 * lie * (1.0 - 0.3 * curl) + 0.55 * rest + 0.45 * sorrow + 0.35 * fear + 0.25 * crouch + 0.4 * wor; let na = level - graze - low + 0.2 * joy + 0.25 * p.m(Mood::Awe) + 0.55 * sit * (1.0 - up) * 0.3; let nl = q.neck[0];
            b.at(v3(0.0, ch * if horse { 0.22 } else { 0.2 }, half * 0.98), ry(0.75 * curl + 0.35 * p.head_yaw) * rx(-na), |b| {
                let nw = q.neck[1]; b.put(coat([0.0, 0.0, nl * 0.42], [nw * 0.9, nw * if horse && k != Frame::Ox { 1.5 } else { 1.15 }, nl * 1.1 + ch * 0.35], pal.body).r(0.75).tp(if horse { 0.72 } else { 0.9 }, AX_Z));
                if stripes && horse { for i in 0..4 { b.put(bx([0.0, 0.0, nl * (0.1 + 0.24 * i as f32)], [nw * (0.93 - 0.05 * i as f32), nw * (1.45 - 0.1 * i as f32), 0.022], pal.accent).r(0.8)); } }
                if k == Frame::Horse { for i in 0..6 { let t = i as f32 / 5.0; b.put(bx([0.02 * (p.t * 2.0 + t * 4.0).sin() * (0.3 + p.stride), nw * (0.74 - 0.12 * t), nl * (1.02 - 0.95 * t)], [0.055, nw * 0.62, nl * 0.26], if i % 2 == 0 { pal.accent } else { lighten(pal.accent, 0.1) }).r(0.7).rot(rx(0.3)).fl(F_FUR)); } }
                if matches!(k, Frame::Dog) && d.mane { for i in 0..5 { let a = (i as f32 - 2.0) * 0.75; b.put(bx([a.sin() * nw * 0.45, -a.cos() * nw * 0.35, nl * 0.35], [nw * 0.75, nw * 0.75, nl * 0.8], pal.belly).r(0.95).fl(F_FUR)); } }
                b.at(v3(0.0, 0.0, nl), rx(na + pitch * 0.0 + if horse { 0.42 } else { 0.05 } - p.head_pitch + eat * if horse { 0.9 } else { 0.75 } + 0.35 * low * (1.0 - curl) + eat * 0.1 * (p.t * 8.0).sin() - pitch) * ry(0.65 * p.head_yaw + 0.3 * curl) * rz(curious * if k == Frame::Dog { 0.45 } else { 0.2 }), |b| head(b, d, pal, p, k, &q, &f, word));
            });
        });
    });
    // whatever the pose, nothing sinks into the ground
    let low = b.out[first..].iter().map(|q| q.pos[1] - q.half[0].min(q.half[1]).min(q.half[2]) - b.root.t.y).fold(0.0f32, f32::min);
    if low < 0.0 { for q in &mut b.out[first..] { q.pos[1] -= low; } }
}
/// A horse's tail hangs, and now and then deals with a fly.
fn held_swish(p: &Pose) -> f32 { let c = p.t * 0.45 + hash01(p.seed) * 5.0; let u = c.fract(); if hash01(c as u32 ^ p.seed) > 0.45 && u < 0.45 { (u / 0.45 * TAU * 1.5).sin() * 0.55 * (1.0 - u / 0.45) } else { (p.t * 0.8).sin() * 0.05 } }

fn head(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, k: Frame, q: &Build, f: &Face, word: &str) {
    let hs = q.hs; let [mw, mh, ml, my] = q.muz; let strike = p.strike().max(0.7 * p.mv.wind); let (fear, anger, joy, curious) = (p.m(Mood::Fear), p.m(Mood::Anger), p.m(Mood::Joy), p.m(Mood::Curiosity)); let coat = |c: [f32; 3], s: [f32; 3], col: u32| pal.skin(bx(c, s, col)); let patches = matches!(word, "panda" | "eye_patches"); let lion = matches!(word, "lion" | "mane_ruff");
    let (w, h, l) = match k { Frame::Cat => (1.12, 0.9, 0.86), Frame::Big => (1.05, 0.94, 0.95), Frame::Dog => (0.96, 0.92, 0.95), Frame::Fox => (1.02, 0.82, 0.86), Frame::Horse => (0.8, 0.92, 0.95), Frame::Deer => (0.86, 0.88, 0.95), Frame::Ox => (0.95, 0.95, 0.9), Frame::Bear => (1.06, 0.96, 0.95) };
    b.at(v3(0.0, hs * 0.16, hs * 0.22), Quat::IDENTITY, |b| {
        // the ruff goes behind everything
        if lion { for ring in 0..2 { let r = ring as f32; for i in 0..12u32 { let a = i as f32 / 12.0 * TAU + r * 0.26; let s = hs * (0.44 - 0.03 * r); b.put(bx([a.sin() * hs * (0.6 + 0.1 * r), a.cos() * hs * (0.56 + 0.1 * r) - hs * 0.06, -hs * (0.12 + 0.3 * r)], [s, s * 1.1, hs * 0.44], if (i + ring).is_multiple_of(2) { pal.accent } else { lighten(pal.accent, 0.13) }).r(0.95).rot(rz(-a)).fl(F_FUR)); } } b.put(bx([0.0, -hs * 0.62, -hs * 0.2], [hs * 0.9, hs * 0.9, hs * 0.6], darken(pal.accent, 0.12)).r(0.95).fl(F_FUR)); }
        b.put(coat([0.0, 0.0, 0.0], [hs * w, hs * h, hs * l], pal.body).r(if k == Frame::Horse { 0.7 } else { 0.76 }));
        if matches!(k, Frame::Cat | Frame::Fox | Frame::Big) { for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.36, -hs * 0.2, hs * 0.16], [hs * 0.42, hs * 0.42, hs * 0.46], if k == Frame::Fox { pal.accent } else { lighten(pal.body, 0.12) }).r(1.0).fl(F_FUR)); } }
        // muzzle, nose, jaw
        let mz = hs * (l * 0.5 + ml * 0.42); let pale = if k == Frame::Horse { darken(pal.body, 0.25) } else if k == Frame::Fox { pal.accent } else { pal.belly }; b.put(bx([0.0, hs * my, mz], [hs * mw, hs * mh, hs * ml], pale).r(0.8).tp(match k { Frame::Fox => 0.55, Frame::Dog => 0.8, Frame::Horse => 0.78, Frame::Deer => 0.66, _ => 0.86 }, AX_Z));
        if matches!(k, Frame::Dog | Frame::Horse | Frame::Deer | Frame::Fox | Frame::Big) { b.put(coat([0.0, hs * (my + mh * 0.32), mz - hs * ml * 0.1], [hs * mw * 0.72, hs * mh * 0.5, hs * ml * 0.95], pal.body).r(0.8).tp(0.7, AX_Z)); }
        let tip = mz + hs * ml * 0.5; let nose = match k { Frame::Cat | Frame::Big => 0xC98F86, _ => 0x2A2228 };
        if k == Frame::Horse { for s in [-1.0f32, 1.0] { b.put(bx([s * hs * mw * 0.24, hs * (my + 0.08), tip - hs * 0.03], [hs * 0.1, hs * 0.13, hs * 0.06], 0x2A2228).r(1.0).det()); } if d.carry.as_str() != "zebra" && hash01(d.neck_pct as u32) > 0.3 { b.put(bx([0.0, hs * 0.14, hs * l * 0.5], [hs * 0.16, hs * 0.5, hs * 0.05], 0xF2EDE2).r(0.9)); } }
        else { b.put(bx([0.0, hs * (my + mh * 0.3), tip - hs * 0.02], [hs * if k == Frame::Cat { 0.13 } else { 0.2 }, hs * 0.12, hs * 0.1], nose).r(0.9).fl(F_GLOSS)); }
        let open = f.open.max(strike); let pant = if k == Frame::Dog { joy * 0.5 } else { 0.0 };
        if open.max(pant) > 0.3 { let o = open.max(pant); b.at(v3(0.0, hs * (my - mh * 0.34), hs * l * 0.42), rx(o * 0.55), |b| { b.put(bx([0.0, -hs * 0.05, hs * ml * 0.42], [hs * mw * 0.78, hs * 0.13, hs * ml * 0.9], pale).r(0.7)); b.put(bx([0.0, hs * 0.02, hs * ml * (0.4 + 0.25 * pant)], [hs * mw * 0.45, hs * 0.04, hs * ml * (0.7 + 0.7 * pant)], 0xD9767A).r(0.8).det()); });
            if strike > 0.3 && !matches!(k, Frame::Horse | Frame::Deer | Frame::Ox) { for s in [-1.0f32, 1.0] { b.put(bx([s * hs * mw * 0.32, hs * (my - mh * 0.55), tip - hs * 0.12], [hs * 0.07, hs * 0.2, hs * 0.07], 0xF1EADA).r(0.3).tp(2.6, AX_Y).det()); } } }
        else { mouth(b, f, [0.0, hs * (my - mh * if k == Frame::Cat { 0.2 } else { 0.24 }), tip + 0.004], hs * if k == Frame::Horse { 0.16 } else { 0.11 }, 0x2A2228); }
        // eyes: a horse's and a fox's look out to the sides a little
        let (ey, gap, r) = match k { Frame::Cat => (0.1, 0.29, 0.145), Frame::Horse => (0.2, 0.3, 0.13), Frame::Deer => (0.13, 0.31, 0.145), Frame::Ox => (0.14, 0.33, 0.1), Frame::Bear => (0.12, 0.27, 0.095), Frame::Fox => (0.1, 0.29, 0.115), Frame::Big => (0.13, 0.29, 0.105), Frame::Dog => (0.13, 0.27, 0.12) }; let z = hs * l * 0.5 + 0.004;
        if patches { for s in [-1.0f32, 1.0] { b.put(dc([s * hs * gap * 1.1, hs * (ey - 0.03), z - 0.002], hs * 0.18, hs * 0.22, SH_DISC, 0x35323A)); } }
        eyes(b, d, pal, f, hs * ey, z, hs * gap, hs * r); if k != Frame::Horse { blush(b, pal, pal.body, hs * (ey - 0.26), z - 0.001, hs * 0.37, hs * 0.075); }
        if matches!(word, "tiger" | "tiger_stripes") { for i in 0..3 { let t = i as f32; b.put(bx([0.0, hs * 0.03, hs * (0.12 - 0.2 * t)], [hs * (w * 0.74), hs * (h + 0.012), hs * 0.06], pal.accent).r(0.2)); b.put(bx([0.0, 0.0, hs * (0.12 - 0.2 * t)], [hs * (w + 0.012), hs * h * 0.6, hs * 0.05], pal.accent).r(0.2)); } }
        if k == Frame::Cat || k == Frame::Big { for s in [-1.0f32, 1.0] { for i in 0..3 { let j = i as f32 - 1.0; b.at(v3(s * hs * mw * 0.42, hs * (my - 0.02 + 0.055 * j), mz + hs * ml * 0.15), ry(-s * 0.45) * rz(s * (0.1 - j * 0.2 - 0.25 * fear)), |b| b.put(bx([s * hs * 0.22, 0.0, 0.0], [hs * 0.46, hs * 0.016, hs * 0.016], 0xF4EFE4).r(0.4).det())); } } }
        horns(b, d, pal, hs, hs * 0.42);
        // ---- ears speak too: flat when angry or afraid, forward when interested, one of them always about to move
        if d.ears == 0 && !patches { return; }
        let flat = (0.9 * anger + 1.0 * fear + 0.4 * p.a(Anim::Sleep)).min(1.0); let flick = ((p.t * 0.7 + p.seed as f32 * 0.1).sin().max(0.93) - 0.93) * 11.0; let drop = k == Frame::Dog && d.ears >= 3; let c = if patches { 0x26242A } else { pal.body }; let inner = mix(pal.belly, 0xE8A49A, 0.45);
        for s in [-1.0f32, 1.0] { let one = if s > 0.0 { flick } else { 0.0 }; let (x, yy, zz) = match k { Frame::Cat | Frame::Fox => (0.33, 0.4, 0.0), Frame::Horse => (0.2, 0.44, -0.22), Frame::Deer => (0.36, 0.32, -0.2), Frame::Ox => (0.44, 0.24, -0.18), Frame::Bear | Frame::Big => (0.4, 0.38, -0.12), Frame::Dog => (if drop { 0.4 } else { 0.32 }, 0.36, -0.08) };
            b.at(v3(s * hs * x, hs * yy, hs * zz), rz(-s * (0.12 + if drop { 2.62 - 0.5 * curious + 0.25 * p.stride * p.phase.sin().abs() } else { 0.95 * flat } + if matches!(k, Frame::Deer | Frame::Ox) { 0.85 } else { 0.0 } + 0.4 * one)) * rx(-0.55 * flat + 0.2 * curious) * ry(-s * 0.25 * curious), |b| match k {
                Frame::Cat | Frame::Fox => { let e = hs * if k == Frame::Fox { 0.54 } else { 0.44 }; b.put(bx([0.0, e * 0.42, 0.0], [hs * 0.4, e, hs * 0.13], c).r(0.45).tp(0.22, AX_Y)); b.put(bx([0.0, e * 0.36, hs * 0.05], [hs * 0.25, e * 0.7, hs * 0.07], if k == Frame::Fox { 0x3A2A26 } else { inner }).r(0.45).tp(0.22, AX_Y).det()); }
                Frame::Horse | Frame::Deer | Frame::Ox => { b.put(bx([0.0, hs * 0.26, 0.0], [hs * 0.2, hs * 0.56, hs * 0.14], c).r(0.6).tp(0.35, AX_Y)); b.put(bx([0.0, hs * 0.24, hs * 0.05], [hs * 0.1, hs * 0.4, hs * 0.07], inner).r(0.6).tp(0.35, AX_Y).det()); }
                Frame::Bear | Frame::Big => { let e = hs * if k == Frame::Bear { 0.36 } else { 0.3 }; b.put(bx([0.0, e * 0.3, 0.0], [e, e, e * 0.62], c).r(1.0)); b.put(bx([0.0, e * 0.28, e * 0.16], [e * 0.62, e * 0.62, e * 0.42], if patches { 0x3E3B44 } else { inner }).r(1.0).det()); }
                Frame::Dog if drop => b.put(bx([0.0, hs * 0.28, 0.0], [hs * 0.36, hs * 0.66, hs * 0.1], pal.top).r(0.8).tp(0.85, AX_Y)),
                Frame::Dog => { b.put(bx([0.0, hs * 0.22, 0.0], [hs * 0.32, hs * 0.5, hs * 0.12], c).r(0.5).tp(0.25, AX_Y)); b.put(bx([0.0, hs * 0.19, hs * 0.05], [hs * 0.18, hs * 0.34, hs * 0.07], inner).r(0.5).tp(0.25, AX_Y).det()); }
            }); }
        if k == Frame::Horse { b.put(bx([0.0, hs * 0.44, hs * 0.12], [hs * 0.26, hs * 0.36, hs * 0.5], pal.accent).r(0.8).rot(rx(0.35)).fl(F_FUR)); }
    });
}
