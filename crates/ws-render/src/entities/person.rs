//! Villagers and the player, built from an `Appearance`. Toy proportions: big head, short limbs, soft corners.
//! Every index is taken modulo its count, so any saved or imported number shows something.
use super::*;
use std::f32::consts::{PI, TAU};

pub const FACES: u8 = 8; pub const HAIRS: u8 = 9; pub const BEARDS: u8 = 5; pub const OUTFITS: u8 = 8; pub const HATS: u8 = 9; pub const CLOAKS: u8 = 4;
pub const FACE_NAMES: [&str; 8] = ["Bright", "Gentle", "Earnest", "Dreamy", "Merry", "Graceful", "Weathered", "Sprout"];
pub const HAIR_NAMES: [&str; 9] = ["Bare", "Cropped", "Bob", "Long", "Tail", "Knot", "Tufts", "Braids", "Curls"];
pub const BEARD_NAMES: [&str; 5] = ["None", "Whiskers", "Short", "Long", "Chin"];
pub const OUTFIT_NAMES: [&str; 8] = ["Tunic", "Apron", "Robe", "Vest", "Dress", "Overalls", "Coat", "Guard"];
pub const HAT_NAMES: [&str; 9] = ["None", "Straw", "Hood", "Cap", "Peak", "Circlet", "Blossoms", "Band", "Fur"];
pub const CLOAK_NAMES: [&str; 4] = ["None", "Cape", "Cloak", "Scarf"];

/// Model scale: a 100 % person stands 1.75 m, close to the sim's 1.8 m player box.
fn hk(a: &Appearance) -> f32 { (a.height_pct as f32 / 100.0).clamp(0.7, 1.3) * 1.108 }
/// Standing height in metres, hair and hat excluded.
pub fn height(a: &Appearance) -> f32 { 1.58 * hk(a) }
/// Head width in the same units, for the big-head-on-small-people rule.
fn head_k(a: &Appearance) -> f32 { hk(a) / 1.108 }

const LEG: f32 = 0.60; const TORSO: f32 = 0.50; const HEAD: f32 = 0.42;

pub fn person(b: &mut Builder, a: &Appearance, p: &Pose, held: Option<(Thing, items::Sil)>, reg: &Registry) {
    let k = hk(a); let bk = (a.build_pct as f32 / 100.0).clamp(0.65, 1.4);
    let f = face(p);
    let (sleep, dead, sit, wor, work, talk, eat, swim, fly) = (p.a(Anim::Sleep), p.a(Anim::Dead), p.a(Anim::Sit), p.a(Anim::Worship), p.a(Anim::Work), p.a(Anim::Talk), p.a(Anim::Eat), p.a(Anim::Swim), p.a(Anim::Fly));
    let (joy, fear, anger, sorrow, awe) = (p.m(Mood::Joy), p.m(Mood::Fear), p.m(Mood::Anger), p.m(Mood::Sorrow), p.m(Mood::Awe));
    let lying = (sleep + dead).min(1.0); let strike = p.strike();
    let tw = 0.38 * bk; let td = 0.23 * bk.powf(0.7); let lw = 0.145 * bk.powf(0.6); let aw = 0.115 * bk.powf(0.6);
    let outfit = a.outfit % OUTFITS; let hat = a.hat % HATS; let hair = a.hair_style % HAIRS; let beard = a.beard % BEARDS; let cloak = a.cloak % CLOAKS; let fk = a.face % FACES;
    let skin = a.skin; let skin_d = darken(a.skin, 0.16);
    let shirt = if matches!(outfit, 3 | 5) { lighten(a.top, 0.45) } else { a.top };
    let long_sleeves = matches!(outfit, 2 | 6 | 7);
    let bob = (p.phase * 2.0).sin().abs() * 0.035 * p.stride;
    let hammer = work * (0.5 - 0.5 * (p.t * 9.0).cos());
    let hip_y = (LEG - sit * (LEG - 0.2) - wor * 0.28 + bob) * (1.0 - lying) + lying * (td * 0.5 + 0.02);
    let lean = 0.14 * p.stride + 0.35 * wor * (0.6 + 0.4 * (p.t * 1.3).sin()) + 0.22 * strike + 0.12 * work + 0.1 * anger + 0.12 * sorrow - 0.06 * awe + swim * 1.2 + fly * 0.5 + 0.08 * fear;
    let twist = (p.phase).sin() * 0.12 * p.stride + strike * 0.35 - hammer * 0.12;
    b.at_s(v3(0.0, hip_y * k, lying * -0.4), rx(lean - lying * 1.5) * ry(twist), k, |b| {
        // ---- legs ----
        for s in [-1.0f32, 1.0] {
            let ph = p.phase + if s > 0.0 { PI } else { 0.0 };
            let mut sw = ph.sin() * 0.75 * p.stride - lean * (1.0 - lying) * (1.0 - swim); let mut kn = ph.cos().max(0.0) * 1.0 * p.stride;
            sw = sw * (1.0 - sit) + sit * -1.5; kn = kn * (1.0 - sit) + sit * 1.45;
            sw += wor * 0.25; kn += wor * 1.75;
            sw += swim * (p.t * 8.0 + s).sin() * 0.35; kn += lying * 0.08 + fly * 0.5;
            let col = if outfit == 4 { skin } else { a.bottom };
            b.at(v3(s * (tw * 0.5 - lw * 0.52), 0.02, 0.0), rx(sw), |b| {
                b.put(bx([0.0, -LEG * 0.25, 0.0], [lw, LEG * 0.56, lw * 1.1], col).r(0.5));
                b.at(v3(0.0, -LEG * 0.5, 0.0), rx(kn), |b| {
                    b.put(bx([0.0, -LEG * 0.2, 0.0], [lw * 0.9, LEG * 0.46, lw], col).r(0.5));
                    b.put(bx([0.0, -LEG * 0.5 + 0.045, 0.025], [lw * 1.08, 0.1, lw * 1.5], a.shoes).r(0.6));
                    if outfit == 7 { b.put(bx([0.0, -LEG * 0.22, 0.01], [lw * 1.04, LEG * 0.3, lw * 1.1], darken(a.top, 0.3)).r(0.4).det()); }
                });
            });
        }
        // ---- torso and clothes ----
        let br = 1.0 + 0.018 * p.breath();
        b.put(bx([0.0, TORSO * 0.5, 0.0], [tw, TORSO * br, td], shirt).r(0.5).tp(0.92, AX_Y));
        b.put(bx([0.0, 0.04, 0.0], [tw * 0.98, 0.14, td * 0.98], if outfit == 4 || outfit == 2 { a.top } else { a.bottom }).r(0.5));
        match outfit {
            0 => { b.put(bx([0.0, 0.14, 0.0], [tw * 1.03, 0.055, td * 1.04], a.accent).r(0.4)); b.put(bx([0.0, 0.14, td * 0.52], [0.06, 0.07, 0.02], lighten(a.accent, 0.4)).r(0.4).fl(F_GLOSS).det()); b.put(bx([0.0, 0.07, 0.0], [tw * 1.05, 0.12, td * 1.06], a.top).r(0.5).tp(1.08, AX_Y).rot(rz(PI))); }
            1 => { b.put(bx([0.0, 0.16, td * 0.5], [tw * 0.74, 0.6, 0.03], 0xE9E1CF).r(0.3)); b.put(bx([0.0, 0.2, 0.0], [tw * 1.03, 0.04, td * 1.05], a.accent).r(0.4)); b.put(bx([0.0, 0.08, td * 0.53], [tw * 0.4, 0.14, 0.02], a.accent).r(0.3).det()); }
            2 => { b.put(bx([0.0, -0.17, 0.0], [tw * 1.12, 0.62, td * 1.3], a.top).r(0.45).tp(0.78, AX_Y)); b.put(bx([0.0, 0.16, 0.0], [tw * 1.03, 0.05, td * 1.05], a.accent).r(0.4)); b.put(bx([0.0, -0.44, 0.0], [tw * 1.16, 0.06, td * 1.34], a.accent).r(0.4).det()); b.put(bx([0.0, TORSO * 0.6, td * 0.5], [0.05, TORSO * 0.7, 0.02], a.accent).r(0.3).det()); }
            3 => { for s in [-1.0f32, 1.0] { b.put(bx([s * tw * 0.3, TORSO * 0.52, td * 0.03], [tw * 0.44, TORSO * 0.8, td * 1.08], a.top).r(0.45)); } b.put(bx([0.0, TORSO * 0.52, -td * 0.06], [tw * 1.02, TORSO * 0.8, td * 0.96], a.top).r(0.45)); b.put(bx([0.0, 0.13, 0.0], [tw * 1.03, 0.05, td * 1.05], a.accent).r(0.4)); }
            4 => { b.put(bx([0.0, -0.08, 0.0], [tw * 1.5, 0.44, td * 1.9], a.top).r(0.5).tp(0.56, AX_Y)); b.put(bx([0.0, -0.27, 0.0], [tw * 1.54, 0.05, td * 1.94], a.accent).r(0.5).det()); b.put(bx([0.0, 0.17, 0.0], [tw * 1.03, 0.05, td * 1.05], a.accent).r(0.4)); }
            5 => { b.put(bx([0.0, 0.2, td * 0.04], [tw * 0.8, 0.36, td * 1.02], a.bottom).r(0.4)); for s in [-1.0f32, 1.0] { b.put(bx([s * tw * 0.28, TORSO * 0.82, 0.0], [0.06, 0.2, td * 1.06], a.bottom).r(0.4)); b.put(bx([s * tw * 0.28, 0.36, td * 0.54], [0.04; 3], a.accent).r(1.0).fl(F_GLOSS).det()); } }
            6 => { b.put(bx([0.0, -0.13, -0.01], [tw * 1.08, 0.36, td * 1.12], a.top).r(0.45).tp(0.9, AX_Y)); b.put(bx([0.0, TORSO * 0.5, td * 0.5], [0.04, TORSO * 0.9, 0.02], darken(a.top, 0.3)).r(0.3).det()); b.put(bx([0.0, TORSO * 0.95, 0.0], [tw * 0.8, 0.09, td * 1.1], a.accent).r(0.5));
                for i in 0..3 { b.put(bx([0.05, 0.12 + 0.13 * i as f32, td * 0.52], [0.035; 3], a.accent).r(1.0).fl(F_GLOSS).det()); } }
            _ => { b.put(bx([0.0, TORSO * 0.56, 0.0], [tw * 1.06, TORSO * 0.7, td * 1.1], darken(a.top, 0.3)).r(0.45).fl(F_GLOSS)); b.put(bx([0.0, 0.1, 0.0], [tw * 1.05, 0.07, td * 1.07], a.accent).r(0.4)); for s in [-1.0f32, 1.0] { b.put(bx([s * tw * 0.56, TORSO * 0.92, 0.0], [0.19, 0.12, td * 1.14], a.accent).r(0.7).fl(F_GLOSS)); } b.put(dc([0.0, TORSO * 0.62, td * 0.55 + 0.004], 0.06, 0.06, SH_STAR, a.accent)); }
        }
        // ---- cloak ----
        let flow = 0.12 + 0.35 * p.stride + (p.t * 1.7).sin() * 0.03 + fly * 0.6;
        match cloak {
            1 | 2 => { let len = if cloak == 1 { 0.42 } else { 0.84 }; b.put(bx([0.0, TORSO * 0.95, 0.0], [tw * 1.1, 0.07, td * 1.2], a.accent).r(0.6));
                b.at(v3(0.0, TORSO * 0.94, -td * 0.5), rx(flow), |b| { b.put(bx([0.0, -len * 0.25, -0.015], [tw * 1.06, len * 0.5, 0.035], a.accent).r(0.4)); b.at(v3(0.0, -len * 0.5, 0.0), rx(flow * 0.7), |b| b.put(bx([0.0, -len * 0.25, -0.015], [tw * 1.16, len * 0.52, 0.035], a.accent).r(0.4).tp(0.9, AX_Y))); }); }
            3 => { b.put(bx([0.0, TORSO * 0.99, 0.0], [tw * 0.74, 0.1, td * 1.3], a.accent).r(0.8)); b.at(v3(tw * 0.2, TORSO * 0.95, td * 0.55), rx(-0.08 - flow * 0.5) * rz(0.1), |b| { b.put(bx([0.0, -0.13, 0.0], [0.1, 0.28, 0.035], a.accent).r(0.5)); b.put(bx([0.0, -0.27, 0.0], [0.1, 0.04, 0.036], lighten(a.accent, 0.3)).r(0.5).det()); }); }
            _ => {}
        }
        // ---- arms ----
        for s in [-1.0f32, 1.0] {
            let right = s > 0.0; let ph = p.phase + if right { 0.0 } else { PI };
            let mut sh = ph.sin() * 0.65 * p.stride + (p.t * 1.1 + s).sin() * 0.03; let mut out = 0.07 + 0.05 * bk; let mut el = 0.12 + 0.35 * p.stride;
            let mix_to = |v: &mut f32, w: f32, t: f32| *v = *v * (1.0 - w) + t * w;
            mix_to(&mut sh, wor, -2.6 + (p.t * 1.3).sin() * 0.15); mix_to(&mut out, wor, 0.25); mix_to(&mut el, wor, 0.2);
            mix_to(&mut sh, joy * 0.8, -2.9 + (p.t * 7.0 + s).sin() * 0.15); mix_to(&mut out, joy * 0.8, 0.95); mix_to(&mut el, joy * 0.8, 0.25);
            mix_to(&mut sh, fear, -0.9); mix_to(&mut el, fear, 2.0); mix_to(&mut out, fear, -0.1);
            mix_to(&mut out, anger, 0.35); mix_to(&mut el, anger, 0.9);
            mix_to(&mut sh, awe * 0.6, -0.5); mix_to(&mut out, awe * 0.6, 0.5);
            mix_to(&mut sh, swim, -1.6 + (p.t * 5.0 + if right { 0.0 } else { PI }).sin() * 1.3); mix_to(&mut el, swim, 0.2);
            mix_to(&mut sh, fly, 0.7); mix_to(&mut out, fly, 0.3);
            mix_to(&mut sh, sit, -0.5); mix_to(&mut el, sit, 0.8);
            mix_to(&mut sh, lying, 0.0); mix_to(&mut out, lying, 0.25);
            if right {
                mix_to(&mut sh, talk, -0.95 + (p.t * 5.0).sin() * 0.22); mix_to(&mut el, talk, 1.2 + (p.t * 3.3).sin() * 0.3); mix_to(&mut out, talk, 0.25);
                mix_to(&mut sh, work, -2.3 + hammer * 1.5); mix_to(&mut el, work, 0.9 - hammer * 0.6);
                mix_to(&mut sh, eat, -1.5 + (p.t * 9.0).sin() * 0.08); mix_to(&mut el, eat, 1.9);
                if p.arm[3] > 0.0 { mix_to(&mut sh, p.arm[3], p.arm[0]); mix_to(&mut out, p.arm[3], p.arm[1]); mix_to(&mut el, p.arm[3], p.arm[2]); }
                else if p.a(Anim::Attack) > 0.01 { mix_to(&mut sh, p.a(Anim::Attack), -2.5 + strike * 2.3); mix_to(&mut el, p.a(Anim::Attack), 0.7 - strike * 0.5); }
                if held.is_some() { sh -= 0.25 * (1.0 - lying); el += 0.35 * (1.0 - lying); }
            } else { mix_to(&mut sh, talk, -0.2); mix_to(&mut el, talk, 0.6); mix_to(&mut sh, work, -0.7); mix_to(&mut el, work, 1.1);  if p.off[3] > 0.0 { mix_to(&mut sh, p.off[3], p.off[0]); mix_to(&mut out, p.off[3], p.off[1]); mix_to(&mut el, p.off[3], p.off[2]); } }
            let al = 0.5;
            b.at(v3(s * (tw * 0.5 + aw * 0.42), TORSO * 0.9, 0.0), rz(s * out) * rx(sh), |b| {
                b.put(bx([0.0, -al * 0.24, 0.0], [aw, al * 0.54, aw], if outfit == 4 { skin } else { shirt }).r(0.55));
                if outfit == 2 { b.put(bx([0.0, -al * 0.3, 0.0], [aw * 1.3, al * 0.5, aw * 1.3], a.top).r(0.5).tp(1.3, AX_Y).rot(rz(PI))); }
                b.at(v3(0.0, -al * 0.5, 0.0), rx(-el), |b| {
                    b.put(bx([0.0, -al * 0.2, 0.0], [aw * 0.9, al * 0.44, aw * 0.9], if long_sleeves { if outfit == 7 { a.accent } else { a.top } } else { skin }).r(0.55));
                    b.put(bx([0.0, -al * 0.47, 0.0], [aw * 1.02, 0.1, aw * 1.05], skin).r(0.8));
                    if right && let Some((t, sil)) = held { let (o, q, sc) = items::held_pose(t.kind, sil); b.at_s(v3(0.0, -al * 0.47, 0.0) + o, q, sc, |b| items::thing(b, reg, t, sil, 1)); }
                });
            });
        }
        // ---- head ----
        let hp = -p.head_pitch + 0.42 * sorrow - 0.4 * awe + 0.25 * eat + 0.3 * wor - lean * 0.6 * (1.0 - lying) * (1.0 - swim) + (p.t * 0.7).sin() * 0.02 + talk * (p.t * 4.0).sin() * 0.05 - swim * 1.0;
        let hsz = HEAD / head_k(a).powf(0.55);
        b.put(bx([0.0, TORSO + 0.01, 0.0], [0.13 * bk.sqrt(), 0.08, 0.12], skin_d).r(0.5));
        b.at(v3(0.0, TORSO + 0.035, 0.0), rx(hp) * ry(p.head_yaw + talk * (p.t * 1.7).sin() * 0.15) * rz(0.22 * p.m(Mood::Curiosity) + lying * 0.1), |b| b.at_s(v3(0.0, hsz * 0.48, 0.01), Quat::IDENTITY, hsz, |b| head(b, a, p, &f, fk, hair, beard, hat)));
    });
}

/// Unit-size head centred on the origin (1 = head width).
fn head(b: &mut Builder, a: &Appearance, p: &Pose, f: &Face, fk: u8, hair: u8, beard: u8, hat: u8) {
    let skin = a.skin; let hc = a.hair; let hd = darken(a.hair, 0.22);
    let (hw, hh, hz) = (1.0, 0.94, 0.94);
    b.put(bx([0.0, 0.0, 0.0], [hw, hh, hz], skin).r(0.6));
    for s in [-1.0f32, 1.0] { b.put(bx([s * 0.5, -0.04, -0.02], [0.1, 0.2, 0.15], darken(skin, 0.1)).r(0.9).det()); }
    let z = hz * 0.5 + 0.006;
    // face presets: (eye radius, gap, eye y, iris eyes, brow thickness, blush, freckles, nose size)
    let (er, gap, ey, iris, brow, blush, freck, nose) = match fk {
        0 => (0.085, 0.215, 0.0, false, 0.03, true, false, 0.07), 1 => (0.098, 0.22, 0.01, true, 0.022, false, false, 0.06), 2 => (0.075, 0.2, 0.02, false, 0.05, false, false, 0.11), 3 => (0.085, 0.23, -0.01, false, 0.03, false, true, 0.07),
        4 => (0.07, 0.27, 0.0, false, 0.028, true, false, 0.08), 5 => (0.105, 0.225, 0.0, true, 0.018, true, false, 0.05), 6 => (0.062, 0.2, 0.03, false, 0.06, false, false, 0.12), _ => (0.11, 0.19, -0.05, false, 0.025, true, true, 0.045),
    };
    let sleepy = if fk == 3 { 0.32 } else { 0.0 };
    for s in [-1.0f32, 1.0] {
        let x = s * gap;
        match f.closed {
            1 => b.put(dc([x, ey - er * 0.2, z], er * 1.1, er * 0.6, SH_ARC, 0x2A2228).pr(0.9, 0.05, 0.0, 0.0)),
            2 => b.put(dc([x, ey, z], er * 1.1, er * 0.65, SH_ARC, 0x2A2228).pr(-1.0, 0.08, 0.0, 0.0)),
            _ if iris => b.put(dc([x, ey, z], er * f.wide, er * f.wide * 1.12, SH_EYE_IRIS, a.eyes).c2(0xFBF7EE).pr(f.look.x, f.look.y, f.lid.max(sleepy), f.tilt * s).fl(F_GLOSS)),
            _ => b.put(dc([x, ey, z], er * f.wide, er * f.wide * 1.16, SH_EYE, mix(0x1D1A24, a.eyes, 0.25)).pr(f.look.x, f.look.y, f.lid.max(sleepy), f.tilt * s).fl(F_GLOSS)),
        }
        if fk == 5 && f.closed == 0 { b.put(dc([x + s * er * 0.9, ey + er * 0.9, z], er * 0.5, er * 0.3, SH_ARC, 0x2A2228).pr(-0.8, 0.02, 0.0, 0.0).rot(rz(-s * 0.6))); }
        // brows carry most of the expression
        let by = ey + er * 1.55 + 0.03 + 0.04 * (f.wide - 1.0) * 6.0 - 0.02 * f.tilt.abs();
        b.put(bx([x, by, z + 0.005], [er * 2.0, brow, 0.02], if fk == 6 { lighten(hc, 0.3) } else { hd }).r(0.8).rot(rz(-s * (f.tilt * 0.75 + 0.06))).det());
        if blush { b.put(dc([s * (gap + 0.09), ey - er - 0.085, z - 0.002], 0.085, 0.055, SH_BLUSH, 0xF08F8A).c2(skin)); }
        if freck { for (i, (dx, dy)) in [(0.0f32, 0.0f32), (0.05, 0.03), (-0.045, 0.035)].into_iter().enumerate() { b.put(dc([s * (gap + 0.05) + dx, ey - er - 0.07 + dy, z + 0.001 * i as f32], 0.013, 0.013, SH_DISC, darken(skin, 0.3))); } }
        if fk == 6 { b.put(dc([s * (gap + er * 1.5), ey - er * 0.2, z], 0.03, 0.045, SH_ARC, darken(skin, 0.3)).pr(0.6 * s, 0.0, 0.0, 0.0).rot(rz(s * 1.3))); }
    }
    b.put(bx([0.0, ey - er - 0.065, z + nose * 0.3], [nose, nose * 0.8, nose * 0.9], mix(skin, 0xD9776B, 0.22)).r(0.9).det());
    let my = ey - er - 0.19;
    if beard != 1 || f.open > 0.25 { super::body::mouth(b, f, [0.0, my, z + 0.001], 0.085 + if fk == 4 { 0.025 } else { 0.0 }, 0x6B2F33); }
    // ---- beard ----
    match beard {
        1 => for s in [-1.0f32, 1.0] { b.put(bx([s * 0.085, my + 0.035, z + 0.02], [0.2, 0.06, 0.05], hc).r(0.9).rot(rz(-s * 0.3)).fl(F_FUR)); },
        2 => { b.put(bx([0.0, -0.38, 0.1], [0.9, 0.3, 0.8], hc).r(0.8).fl(F_FUR)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.46, -0.2, 0.08], [0.12, 0.44, 0.5], hc).r(0.8).fl(F_FUR)); } }
        3 => { b.put(bx([0.0, -0.4, 0.14], [0.86, 0.34, 0.74], hc).r(0.8).fl(F_FUR)); b.put(bx([0.0, -0.72, 0.26], [0.62, 0.6, 0.3], hc).r(0.7).tp(0.5, AX_Y).rot(rz(PI) * rx(-0.12)).fl(F_FUR)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.46, -0.2, 0.08], [0.12, 0.44, 0.5], hc).r(0.8).fl(F_FUR)); b.put(bx([s * 0.1, my + 0.045, z + 0.02], [0.22, 0.06, 0.05], lighten(hc, 0.1)).r(0.9).rot(rz(-s * 0.3)).det()); } }
        4 => b.put(bx([0.0, -0.5, 0.36], [0.26, 0.26, 0.2], hc).r(0.8).tp(0.6, AX_Y).rot(rz(PI)).fl(F_FUR)),
        _ => {}
    }
    // ---- hair ----
    let covered = matches!(hat, 1 | 3 | 4 | 8); let hood = hat == 2;
    let top = |b: &mut Builder| { b.put(bx([0.0, 0.3, -0.03], [1.07, 0.44, 1.02], hc).r(0.75).fl(F_FUR)); b.put(bx([0.0, 0.03, -0.3], [1.06, 0.76, 0.46], hc).r(0.7).fl(F_FUR)); };
    let fringe = |b: &mut Builder, n: i32| for i in 0..n { let x = (i as f32 + 0.5) / n as f32 - 0.5; b.put(bx([x * 0.9, 0.34 - 0.02 * ((i * 3) % 2) as f32, 0.43], [0.95 / n as f32, 0.2 + 0.05 * ((i * 5) % 3) as f32, 0.12], if i % 2 == 0 { hc } else { hd }).r(0.8).rot(rz(x * -0.5)).det()); };
    let sway = (p.phase).sin() * 0.2 * p.stride + (p.t * 1.3).sin() * 0.03;
    if !hood { match hair {
        1 => { top(b); fringe(b, 3); }
        2 => { top(b); fringe(b, 4); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.5, -0.12, -0.06], [0.16, 0.74, 0.8], hc).r(0.75).fl(F_FUR)); } b.put(bx([0.0, -0.22, -0.42], [0.96, 0.6, 0.2], hd).r(0.7).fl(F_FUR)); }
        3 => { top(b); fringe(b, 2); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.5, -0.2, -0.1], [0.15, 0.9, 0.66], hc).r(0.75).fl(F_FUR)); } b.at(v3(0.0, -0.1, -0.44), rx(sway.abs() * 0.5 + 0.05), |b| b.put(bx([0.0, -0.44, 0.0], [0.94, 1.0, 0.2], hd).r(0.6).tp(0.85, AX_Y).rot(rz(PI)).fl(F_FUR))); }
        4 => { top(b); fringe(b, 3); b.put(bx([0.0, 0.2, -0.52], [0.2, 0.2, 0.16], a.accent).r(0.8).det()); b.at(v3(0.0, 0.2, -0.56), rx(0.5 + sway.abs()) * rz(sway), |b| { b.put(bx([0.0, -0.26, 0.0], [0.26, 0.56, 0.24], hc).r(0.8).fl(F_FUR)); b.at(v3(0.0, -0.5, 0.0), rx(-0.3) * rz(sway), |b| b.put(bx([0.0, -0.18, 0.0], [0.2, 0.4, 0.18], hd).r(0.8).tp(0.5, AX_Y).rot(rz(PI)).fl(F_FUR))); }); }
        5 => { top(b); fringe(b, 2); if !covered { b.put(bx([0.0, 0.62, -0.18], [0.42, 0.36, 0.42], hc).r(1.0).fl(F_FUR)); b.put(bx([0.0, 0.5, -0.18], [0.3, 0.08, 0.3], a.accent).r(0.9).det()); } }
        6 => { top(b); if !covered { for i in 0..7 { let an = i as f32 * 0.9; let x = an.sin() * 0.3; let zz = an.cos() * 0.28 - 0.05; b.put(bx([x, 0.56, zz], [0.24, 0.36, 0.24], if i % 2 == 0 { hc } else { hd }).r(0.6).tp(0.2, AX_Y).rot(rz(-x * 1.2) * rx(zz * 1.3)).fl(F_FUR)); } } fringe(b, 5); }
        7 => { top(b); fringe(b, 2); for s in [-1.0f32, 1.0] { b.at(v3(s * 0.5, -0.06, 0.2), rz(-s * 0.06 + sway * 0.4), |b| { for i in 0..4 { b.put(bx([0.0, -0.11 - 0.2 * i as f32, 0.0], [0.19 - 0.02 * i as f32, 0.22, 0.19 - 0.02 * i as f32], if i % 2 == 0 { hc } else { hd }).r(0.9).fl(F_FUR)); } b.put(bx([0.0, -0.86, 0.0], [0.13, 0.09, 0.13], a.accent).r(0.8).det()); }); } }
        8 => { for i in 0..11 { let an = i as f32 * TAU / 11.0; let (x, y) = (an.sin() * 0.5, an.cos() * 0.36 + 0.2); if y < -0.12 { continue; } b.put(bx([x, y, -0.1], [0.44, 0.44, 0.9], if i % 2 == 0 { hc } else { hd }).r(1.0).fl(F_FUR)); } b.put(bx([0.0, 0.34, 0.0], [0.9, 0.5, 1.0], hc).r(0.95).fl(F_FUR)); fringe(b, 4); }
        _ => {}
    } }
    // ---- hat ----
    let straw = 0xD8C078;
    match hat {
        1 => { b.put(bx([0.0, 0.47, 0.0], [1.9, 0.07, 1.9], straw).r(0.9).pat(Pattern::Weave, darken(straw, 0.2), 45)); b.put(bx([0.0, 0.6, 0.0], [0.94, 0.3, 0.94], straw).r(0.8).tp(0.8, AX_Y).pat(Pattern::Weave, darken(straw, 0.2), 45)); b.put(bx([0.0, 0.52, 0.0], [0.97, 0.08, 0.97], a.accent).r(0.7)); }
        2 => { b.put(bx([0.0, 0.1, -0.1], [1.16, 1.06, 1.0], a.accent).r(0.75)); b.put(bx([0.0, 0.44, 0.22], [1.14, 0.3, 0.6], a.accent).r(0.7)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.52, -0.05, 0.25], [0.14, 0.8, 0.5], a.accent).r(0.7)); } b.put(bx([0.0, 0.36, 0.42], [0.8, 0.16, 0.1], hc).r(0.8).det()); b.put(bx([0.0, 0.5, -0.5], [0.4, 0.4, 0.34], a.accent).r(0.7).tp(0.3, AX_Z).rot(ry(PI) * rx(0.5))); }
        3 => { b.put(bx([0.0, 0.42, -0.02], [1.1, 0.42, 1.06], a.accent).r(0.9)); b.put(bx([0.0, 0.27, 0.0], [1.13, 0.14, 1.09], lighten(a.accent, 0.25)).r(0.8)); b.put(bx([0.0, 0.68, -0.02], [0.2; 3], lighten(a.accent, 0.4)).r(1.0).fl(F_FUR)); }
        4 => { b.put(bx([0.0, 0.42, 0.0], [1.7, 0.06, 1.7], a.accent).r(0.9)); b.put(bx([0.0, 0.8, -0.04], [0.86, 0.76, 0.86], a.accent).r(0.5).tp(0.12, AX_Y).rot(rx(-0.14))); b.put(bx([0.0, 0.5, 0.0], [0.9, 0.1, 0.9], lighten(a.accent, 0.35)).r(0.7)); b.put(bx([0.0, 0.5, 0.45], [0.14, 0.12, 0.04], 0xE0B84C).r(0.3).fl(F_GLOSS).det()); }
        5 => { b.put(bx([0.0, 0.3, 0.0], [1.06, 0.07, 1.0], 0xE0B84C).r(0.6).fl(F_GLOSS)); b.put(bx([0.0, 0.33, 0.5], [0.11, 0.13, 0.05], a.accent).r(0.6).fl(F_GLOSS).em(40)); }
        6 => for i in 0..9 { let an = i as f32 * TAU / 9.0; let c = [0xE98C8C, 0xF2D36B, 0xF4F0E6, 0x9DB8E0][i % 4]; b.put(bx([an.sin() * 0.5, 0.36 + 0.02 * (i % 2) as f32, an.cos() * 0.47], [0.2, 0.14, 0.2], if i % 3 == 2 { 0x6F9A54 } else { c }).r(1.0)); },
        7 => { b.put(bx([0.0, 0.3, 0.0], [1.06, 0.16, 1.0], a.accent).r(0.6)); b.at(v3(0.3, 0.26, -0.5), rz(0.4) * rx(0.5 + (p.t * 2.0).sin() * 0.06), |b| { b.put(bx([0.0, -0.13, 0.0], [0.13, 0.3, 0.04], a.accent).r(0.5).det()); b.put(bx([0.1, -0.1, 0.0], [0.11, 0.24, 0.04], darken(a.accent, 0.15)).r(0.5).rot(rz(0.5)).det()); }); }
        8 => { b.put(bx([0.0, 0.4, -0.02], [1.16, 0.5, 1.12], a.accent).r(0.9).fl(F_FUR).pat(Pattern::Fur, lighten(a.accent, 0.25), 50)); for s in [-1.0f32, 1.0] { b.put(bx([s * 0.54, 0.0, -0.02], [0.14, 0.5, 0.5], a.accent).r(0.8).fl(F_FUR)); } b.put(bx([0.0, 0.26, 0.48], [0.9, 0.2, 0.14], lighten(a.accent, 0.3)).r(0.9).fl(F_FUR)); }
        _ => {}
    }
}

/// The player's own arm and held thing, built around the hand at the origin; the camera looks down -Z.
pub fn first_person_arm(b: &mut Builder, a: &Appearance, held: Thing, sil: items::Sil, reg: &Registry) {
    let outfit = a.outfit % OUTFITS; let sleeve = if matches!(outfit, 2 | 6 | 7) { a.top } else { a.skin };
    let has = held.key.is_some();
    // forearm rising from the lower right corner towards the hand
    b.at(Vec3::ZERO, rz(0.3) * rx(-1.0), |b| {
        b.put(bx([0.0, -0.22, 0.0], [0.075, 0.4, 0.075], sleeve).r(0.55));
        if sleeve != a.skin { b.put(bx([0.0, -0.06, 0.0], [0.085, 0.05, 0.085], a.accent).r(0.5)); }
        b.put(bx([0.0, 0.0, 0.0], [0.085, 0.1, 0.09], a.skin).r(0.8));
        if !has { b.put(bx([-0.04, 0.02, 0.02], [0.035, 0.07, 0.04], a.skin).r(0.8).rot(rz(0.5))); }
    });
    if !has { return; }
    match held.kind {
        ThingKind::Block => b.at_s(v3(-0.05, 0.1, -0.05), rx(0.25) * ry(0.7), 0.17, |b| items::thing(b, reg, held, sil, 1)),
        _ if sil.is_tool() => b.at_s(v3(-0.01, 0.11, -0.05), rz(0.2) * rx(-0.3) * ry(-0.35), 0.4, |b| items::thing(b, reg, held, sil, 1)),
        _ => b.at_s(v3(-0.04, 0.1, -0.05), rx(0.15) * ry(0.4), 0.2, |b| items::thing(b, reg, held, sil, 1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_option_builds_within_budget() {
        let reg = Registry::default();
        for i in 0..9u8 { for anim in [Anim::Idle, Anim::Walk, Anim::Sleep, Anim::Worship, Anim::Talk, Anim::Sit, Anim::Swim] {
            let a = Appearance { face: i, hair_style: i, beard: i, outfit: i, hat: i, cloak: i, height_pct: 70 + i * 7, build_pct: 60 + i * 9, ..Appearance::default() };
            let mut out = Vec::new(); let mut b = Builder::new(&mut out, 4096, Xf::ID, 1.0);
            person(&mut b, &a, &Pose::still(3, 1.0).with(anim).feel(Mood::Joy, (i % 2) as f32), None, &reg);
            assert!(out.len() >= 24 && out.len() <= 110, "{i} {anim:?}: {}", out.len());
            for p in &out { assert!(p.pos.iter().chain(&p.half).chain(&p.quat).all(|v| v.is_finite())); }
        } }
    }
    #[test] fn out_of_range_indices_wrap() { let a = Appearance { face: 255, hair_style: 255, beard: 255, outfit: 255, hat: 255, cloak: 255, height_pct: 0, build_pct: 255, ..Appearance::default() }; let mut out = Vec::new(); let mut b = Builder::new(&mut out, 4096, Xf::ID, 1.0); person(&mut b, &a, &Pose::still(3, 1.0), None, &Registry::default()); assert!(out.len() > 30); assert!(height(&a) > 1.0); }
}
