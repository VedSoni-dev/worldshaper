//! Weapon strings: three blows per weapon class, each with anticipation, a strike of a few frames and a follow-through.
//! One table drives the third-person arm, the first-person hand, the creature's lunge and the brush arc in the air.
use crate::entities::items::Sil;
use glam::{Quat, Vec3};
use ws_types::*;

pub const FIST: u8 = 0; pub const BLADE: u8 = 1; pub const AXE: u8 = 2; pub const MAUL: u8 = 3; pub const SPEAR: u8 = 4; pub const DAGGER: u8 = 5;
pub const TOOL: u8 = 6; pub const STAFF: u8 = 7; pub const SCYTHE: u8 = 8; pub const CLAW: u8 = 9; pub const BITE: u8 = 10;
pub const CLASSES: usize = 11;
pub const CLASS_NAMES: [&str; CLASSES] = ["fist", "blade", "axe", "maul", "spear", "dagger", "tool", "staff", "scythe", "claw", "bite"];
// how the blow travels
pub const CUT: u8 = 0; pub const THRUST: u8 = 1; pub const SLAM: u8 = 2; pub const CLAWS: u8 = 3; pub const JAWS: u8 = 4;

/// One blow. Angles are in the swing plane: 0 = straight ahead, positive = towards the weapon hand.
/// `roll` turns that plane about the forward axis: 0 = level, pi/2 = straight overhead.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    /// Seconds from first twitch to rest.
    pub dur: f32,
    /// Fraction of `dur` spent winding up; the strike then runs until `hit`.
    pub wind: f32, pub hit: f32,
    pub roll: f32, pub a0: f32, pub a1: f32,
    /// Reach of the tip in metres for a person 1.75 m tall, and the stroke's width as a fraction of it.
    pub radius: f32, pub width: f32,
    /// Step forward in metres at the strike.
    pub lunge: f32, pub kind: u8,
}
const fn sw(dur: f32, wind: f32, hit: f32, roll: f32, a0: f32, a1: f32, radius: f32, width: f32, lunge: f32, kind: u8) -> Swing { Swing { dur, wind, hit, roll, a0, a1, radius, width, lunge, kind } }

/// [class][step]. Step 3 of every string is the finisher: slower to start, wider, and it steps in.
pub const STRINGS: [[Swing; 3]; CLASSES] = [
    // fist: jab, cross, hook
    [sw(0.26, 0.26, 0.46, 0.1, 0.5, 0.0, 0.85, 0.16, 0.12, THRUST), sw(0.28, 0.28, 0.48, -0.15, -0.5, 0.0, 0.9, 0.18, 0.18, THRUST), sw(0.38, 0.36, 0.54, 0.15, 1.5, -1.0, 0.8, 0.3, 0.3, CUT)],
    // blade: falling diagonal, rising backhand, overhead cleave
    [sw(0.36, 0.30, 0.50, 0.62, 1.75, -1.3, 1.35, 0.34, 0.15, CUT), sw(0.34, 0.26, 0.47, -0.3, -1.55, 1.5, 1.35, 0.32, 0.15, CUT), sw(0.52, 0.42, 0.58, 1.5, 2.25, -0.95, 1.5, 0.46, 0.5, CUT)],
    // axe: chop, hew, split
    [sw(0.42, 0.36, 0.54, 1.1, 2.0, -0.8, 1.2, 0.4, 0.15, CUT), sw(0.44, 0.34, 0.53, 0.12, 1.9, -1.5, 1.25, 0.42, 0.2, CUT), sw(0.6, 0.46, 0.6, 1.57, 2.5, -1.0, 1.3, 0.52, 0.35, SLAM)],
    // maul: side swing, uppercut, ground slam
    [sw(0.54, 0.42, 0.58, 0.22, 2.0, -1.6, 1.45, 0.5, 0.2, CUT), sw(0.54, 0.40, 0.56, 1.5, -1.4, 1.9, 1.45, 0.5, 0.25, CUT), sw(0.72, 0.5, 0.62, 1.57, 2.6, -1.15, 1.55, 0.62, 0.45, SLAM)],
    // spear: thrust, high thrust, long sweep
    [sw(0.32, 0.34, 0.5, 0.0, 0.0, 0.0, 2.1, 0.09, 0.3, THRUST), sw(0.32, 0.30, 0.48, 0.5, 0.35, 0.0, 2.2, 0.09, 0.3, THRUST), sw(0.5, 0.40, 0.58, 0.08, 1.8, -1.8, 2.2, 0.18, 0.35, CUT)],
    // dagger: two quick cuts and a stab
    [sw(0.2, 0.25, 0.5, 0.45, 1.2, -1.0, 0.95, 0.22, 0.1, CUT), sw(0.2, 0.25, 0.5, -0.4, -1.1, 1.1, 0.95, 0.22, 0.1, CUT), sw(0.3, 0.34, 0.52, 0.2, 0.3, 0.0, 1.1, 0.12, 0.55, THRUST)],
    // tool: chop, chop from the other shoulder, a big one
    [sw(0.36, 0.34, 0.52, 1.3, 1.9, -0.7, 1.15, 0.3, 0.05, CUT), sw(0.36, 0.34, 0.52, 1.84, 1.9, -0.7, 1.15, 0.3, 0.05, CUT), sw(0.5, 0.44, 0.6, 1.57, 2.4, -0.9, 1.2, 0.4, 0.2, SLAM)],
    // staff: sweep, back sweep, overhead
    [sw(0.4, 0.32, 0.52, 0.1, 1.7, -1.7, 1.7, 0.16, 0.15, CUT), sw(0.4, 0.3, 0.5, -0.12, -1.7, 1.7, 1.7, 0.16, 0.15, CUT), sw(0.52, 0.42, 0.58, 1.57, 2.3, -0.9, 1.75, 0.22, 0.3, SLAM)],
    // scythe and whip: reap, reap back, rising crescent
    [sw(0.46, 0.36, 0.56, 0.05, 2.2, -2.0, 1.9, 0.2, 0.2, CUT), sw(0.44, 0.32, 0.52, -0.05, -2.2, 2.0, 1.9, 0.2, 0.2, CUT), sw(0.56, 0.42, 0.58, 1.2, -1.6, 2.2, 2.0, 0.26, 0.35, CUT)],
    // claw: swipe, swipe back, pounce
    [sw(0.3, 0.3, 0.5, 0.5, 1.3, -1.1, 1.0, 0.36, 0.3, CLAWS), sw(0.3, 0.3, 0.5, -0.5, -1.3, 1.1, 1.0, 0.36, 0.3, CLAWS), sw(0.46, 0.44, 0.6, 1.45, 1.9, -0.9, 1.15, 0.46, 0.7, CLAWS)],
    // bite: snap, snap, and the one that holds on
    [sw(0.26, 0.32, 0.5, 0.0, 0.0, 0.0, 0.8, 0.3, 0.35, JAWS), sw(0.26, 0.32, 0.5, 0.3, 0.0, 0.0, 0.8, 0.3, 0.35, JAWS), sw(0.44, 0.44, 0.6, -0.3, 0.0, 0.0, 1.0, 0.4, 0.6, JAWS)],
];
#[inline] pub fn swing(class: u8, step: u8) -> &'static Swing { &STRINGS[(class as usize).min(CLASSES - 1)][(step % 3) as usize] }

/// Weapon class of a held thing.
pub fn class_of_sil(kind: ThingKind, sil: Sil, held: bool) -> u8 {
    if !held || kind != ThingKind::Item { return FIST; }
    match sil {
        Sil::Blade => BLADE,
        Sil::Axe | Sil::Billhook => AXE,
        Sil::Maul | Sil::Rammer | Sil::Flail => MAUL,
        Sil::Spear | Sil::Harpoon | Sil::Fork | Sil::Skewer | Sil::Arrow | Sil::Dart => SPEAR,
        Sil::Dagger | Sil::Fang | Sil::Claws | Sil::Chisel | Sil::Bone => DAGGER,
        Sil::Pick | Sil::Spade | Sil::Hoe | Sil::Sickle | Sil::Rake | Sil::Dibber | Sil::Plough => TOOL,
        Sil::Staff | Sil::Crook | Sil::Rod | Sil::Wand | Sil::Stick | Sil::Torch | Sil::Goad | Sil::Bar | Sil::Pipe => STAFF,
        Sil::Scythe | Sil::Whip => SCYTHE,
        _ => FIST,
    }
}
/// Weapon class from a `RenderEvent::Slash`: an item key, or a creature's own weapon by name ("claw", "bite", "horn", "tail", "peck", "sting").
pub fn class_of(reg: &Registry, weapon: Sym, creature: bool) -> u8 {
    if let Some(d) = reg.item(weapon) { return class_of_sil(ThingKind::Item, crate::entities::items::silhouette(d), true); }
    let k = weapon.as_str();
    if k.contains("bite") || k.contains("jaw") || k.contains("fang") || k.contains("peck") || k.contains("beak") || k.contains("sting") { BITE }
    else if k.contains("horn") || k.contains("tusk") || k.contains("gore") || k.contains("charge") { SPEAR }
    else if k.contains("tail") || k.contains("sweep") { SCYTHE }
    else if k.contains("slam") || k.contains("stomp") || k.contains("fist") && creature { MAUL }
    else if creature { CLAW } else { FIST }
}

/// Where in the blow we are. `u`: -0.2 (wound back past the start) .. 0 (start) .. 1 (contact) .. 1.12 (carried through).
/// `w`: 0..1 how far the body has left its rest pose. `strike`: 1 during the few frames of the strike itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Phase { pub u: f32, pub w: f32, pub strike: f32, pub k: f32 }
pub fn phase(s: &Swing, age: f32) -> Option<Phase> {
    if !(0.0..s.dur).contains(&age) { return None; }
    let k = age / s.dur;
    let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    Some(if k < s.wind {
        // anticipation: up to the start, then a little further back, slowing
        let x = k / s.wind; let out = 1.0 - (1.0 - x) * (1.0 - x);
        Phase { u: -0.2 * out, w: ease(x * 1.6), strike: 0.0, k }
    } else if k < s.hit {
        // the strike: accelerating, a handful of frames
        let x = (k - s.wind) / (s.hit - s.wind);
        Phase { u: -0.2 + 1.2 * x * x * (1.6 - 0.6 * x), w: 1.0, strike: 1.0, k }
    } else {
        // follow-through: overshoot, hang, come home
        let x = (k - s.hit) / (1.0 - s.hit);
        Phase { u: 1.0 + 0.12 * (1.0 - (1.0 - (x * 3.0).min(1.0)).powi(2)), w: 1.0 - ease((x - 0.35) / 0.65), strike: 0.0, k }
    })
}
/// Unit direction of the weapon in the attacker's frame (x = weapon side, y = up, z = ahead) at swing angle `a`.
pub fn dir_at(s: &Swing, a: f32) -> Vec3 {
    let (sr, cr) = s.roll.sin_cos();
    let side = Vec3::new(cr, sr, 0.0);
    (Vec3::Z * a.cos() + side * a.sin()).normalize_or(Vec3::Z)
}
/// The two radius vectors of the swing plane in the attacker's frame.
pub fn plane(s: &Swing) -> (Vec3, Vec3) { let (sr, cr) = s.roll.sin_cos(); (Vec3::Z, Vec3::new(cr, sr, 0.0)) }

/// Third-person body: shoulder pitch, spread and elbow of the weapon arm with a blend weight, the same for the off arm,
/// the creature's strike pulse (-0.3 rearing back .. 1 at contact), body twist in radians and the step forward in metres.
#[derive(Clone, Copy, Debug, Default)]
pub struct BodyPose { pub arm: [f32; 4], pub off: [f32; 4], pub atk: f32, pub twist: f32, pub lunge: f32, pub lean: f32 }
pub fn body_pose(class: u8, step: u8, age: f32) -> Option<BodyPose> {
    let s = swing(class, step); let ph = phase(s, age)?;
    let ang = s.a0 + (s.a1 - s.a0) * ph.u;
    let thrust = matches!(s.kind, THRUST | JAWS);
    // a thrust draws the hand back to the hip and drives it out; a cut carries the arm round the plane
    let d = if thrust { let reach = ph.u.clamp(-0.2, 1.1); (Vec3::new(0.25 * (1.0 - reach), -0.55 * (1.0 - reach) + s.roll * 0.4 * reach, 0.25 + reach)).normalize() } else { dir_at(s, ang) };
    let (sh, out) = if d.y > 0.0 { ((-d.z).atan2(-d.x.hypot(d.y)), (-d.x).atan2(d.y)) } else { ((-d.z).atan2(d.x.hypot(d.y)), d.x.atan2(-d.y)) };
    let el = if thrust { 1.7 * (1.0 - ph.u.clamp(0.0, 1.0)) + 0.1 } else if ph.u < 0.0 { 1.5 } else { 1.5 * (1.0 - ph.u).clamp(0.0, 1.0).powi(2) + 0.15 };
    let dirn = if s.a1 < s.a0 { 1.0 } else { -1.0 };
    let twist = if thrust { 0.25 * ph.u.clamp(-0.2, 1.0) } else { -dirn * (0.5 - ph.u.clamp(-0.2, 1.12)) * 0.75 * s.roll.cos().abs().max(0.25) } * ph.w;
    let go = ((ph.u + 0.2) / 1.2).clamp(0.0, 1.0);
    let lunge = s.lunge * (go * go * (3.0 - 2.0 * go)) * ph.w - 0.12 * (ph.u.min(0.0) / -0.2) * s.lunge.min(0.3) * ph.w;
    let atk = if ph.u < 0.0 { 1.5 * ph.u } else { (ph.u.min(1.0)).powi(2) * ph.w };
    // the off arm counterbalances
    let off = [0.5 + 0.6 * ph.u.clamp(-0.2, 1.0), 0.35, 0.9, ph.w * 0.8];
    Some(BodyPose { arm: [sh, out, el, ph.w], off, atk, twist, lunge, lean: (0.1 + 0.25 * s.lunge) * go * ph.w })
}

/// First-person hand: offset from its rest place (view space: x right, y up, -z ahead) and extra rotation.
pub fn hand_pose(class: u8, step: u8, age: f32) -> Option<(Vec3, Quat)> {
    let s = swing(class, step); let ph = phase(s, age)?;
    let ang = s.a0 + (s.a1 - s.a0) * ph.u;
    if matches!(s.kind, THRUST | JAWS) {
        let reach = ph.u.clamp(-0.25, 1.12);
        let off = Vec3::new(-0.16 * reach.max(0.0) - s.a0 * 0.1, 0.05 * reach + s.roll * 0.12 * reach.max(0.0), -0.34 * reach + 0.0) * ph.w;
        return Some((off, Quat::from_rotation_x(-0.5 * ph.w * (0.4 + reach.max(0.0))) * Quat::from_rotation_z(0.25 * ph.w)));
    }
    // the swing plane as the eye sees it: its level axis runs across the screen, tipped by the roll
    let (sr, cr) = s.roll.sin_cos();
    let across = Vec3::new(cr, sr, 0.0);
    let reach = 0.36;
    let off = (across * ang.sin() * reach + Vec3::new(-0.2, 0.06, 0.0) + Vec3::Z * (-(ang.cos() - 0.2) * 0.2)) * ph.w;
    // the tool lies along the radius: turn it about the plane's normal
    let normal = Vec3::new(-sr, cr, 0.0);
    let rot = Quat::from_axis_angle(normal, ang * 0.85 * ph.w) * Quat::from_rotation_x(-0.55 * ph.w) * Quat::from_rotation_z(-s.roll * 0.35 * ph.w);
    Some((off, rot))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_blow_winds_up_strikes_fast_and_comes_home() {
        for (c, string) in STRINGS.iter().enumerate() { for (i, s) in string.iter().enumerate() {
            assert!(s.wind > 0.2 && s.hit > s.wind && s.hit < 0.7 && s.dur >= 0.2 && s.dur <= 0.75, "{} {i}", CLASS_NAMES[c]);
            // the strike itself is two to seven frames at 60 Hz
            let frames = (s.hit - s.wind) * s.dur * 60.0; assert!((2.0..=7.5).contains(&frames), "{} {i}: {frames} frames", CLASS_NAMES[c]);
            let (mut min_u, mut max_u) = (9.0f32, -9.0f32);
            let mut t = 0.0; while t < s.dur { let p = phase(s, t).unwrap(); min_u = min_u.min(p.u); max_u = max_u.max(p.u); assert!(p.w >= 0.0 && p.w <= 1.0);
                let b = body_pose(c as u8, i as u8, t).unwrap(); assert!(b.arm.iter().chain(b.off.iter()).all(|v| v.is_finite()) && b.twist.is_finite() && b.lunge.is_finite());
                let (o, q) = hand_pose(c as u8, i as u8, t).unwrap(); assert!(o.is_finite() && q.is_finite() && o.length() < 1.2);
                t += 1.0 / 120.0; }
            assert!(min_u < -0.12, "{} {i} has no anticipation", CLASS_NAMES[c]); assert!(max_u > 1.05, "{} {i} has no follow-through", CLASS_NAMES[c]);
            assert!(phase(s, s.dur * 0.999).unwrap().w < 0.02 && phase(s, 0.0).unwrap().w < 0.02 && phase(s, s.dur + 0.01).is_none());
        } }
        // the three blows of a string are told apart by plane or direction
        for (c, st) in STRINGS.iter().enumerate() { for i in 0..3 { for j in (i + 1)..3 { let (a, b) = (&st[i], &st[j]);
            assert!((a.roll - b.roll).abs() > 0.2 || (a.a0 - b.a0).abs() > 0.3 || a.kind != b.kind, "{} blows {i} and {j} look alike", CLASS_NAMES[c]); } } }
    }
    #[test] fn finishers_are_the_heaviest() { for st in &STRINGS { assert!(st[2].dur >= st[0].dur && st[2].dur >= st[1].dur && st[2].lunge >= st[0].lunge); } }
}
