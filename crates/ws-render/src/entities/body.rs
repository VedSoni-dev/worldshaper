//! Creature bodies for every `BodyPlan`, posed procedurally. Models face +Z, feet at y = 0, about 1 m long at scale 1.
//! How `BodyDef` is read (also in docs/build/render-entities.md):
//! - `*_pct`: 100 = the plan's default proportion.
//! - `ears`: 0 none, 1 small, 2 pointed, 3 big, 4+ long (hare).  `eyes`: count; 0 = blind, 1 = cyclops, 3+ adds small extra eyes.
//! - `horns`: 1 nose horn, 2-3 a curved pair, 4+ antlers with horns/2 tines a side. A stocky quadruped (neck_pct <= 45) wears a pair as tusks.
//!   On bugs, horns are antennae.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Colours of one species, derived from its `Look` and effective props.
#[derive(Clone, Copy, Debug)]
pub struct Pal { pub body: u32, pub top: u32, pub belly: u32, pub accent: u32, pub dark: u32, pub bone: u32, pub eye: u32, pub pat: Pattern, pub contrast: u8, pub glow: u8, pub fur: bool, pub cute: bool, pub glow_col: u32, /** 0..1 from the Dread prop: above a half the face is drawn wrong on purpose */ pub dread: f32, /** the larger of Dread and Aggressive, 0..1 */ pub menace: f32 }
impl Pal {
    pub fn of(d: &SpeciesDef, props: &Props) -> Pal { Pal::from_look(&d.look, props) }
    pub fn from_look(l: &Look, props: &Props) -> Pal {
        let glow = props.get(Prop::Glow);
        Pal { body: l.base, top: if l.top & 0xFFFFFF != 0 { l.top } else { l.base }, belly: lighten(l.base, 0.38), accent: l.accent, dark: darken(l.base, 0.6), bone: 0xEFE6D2, eye: 0x1D1A24, pat: l.pattern, contrast: l.contrast,
            glow: (glow as u32 * 2).min(255) as u8, fur: matches!(l.pattern, Pattern::Fur | Pattern::Moss | Pattern::Leaves), cute: props.get(Prop::Aggressive) < 45 && props.get(Prop::Dread) < 30, glow_col: if glow > 0 { lighten(l.accent, 0.4) } else { 0xFFE39A }, dread: props.get(Prop::Dread) as f32 / 100.0, menace: props.get(Prop::Dread).max(props.get(Prop::Aggressive)) as f32 / 100.0 }
    }
    pub(super) fn skin(&self, p: P) -> P { let p = p.pat(self.pat, self.accent, if matches!(self.pat, Pattern::Weave | Pattern::Tiles) { self.contrast * 9 / 20 } else { self.contrast }); if self.fur { p.fl(F_FUR) } else { p } }
}
/// Is this body one of the frightening ones? Dread or a temper on the stranger plans, or a body that says so by itself (bones, a
/// twitch, a mouth too wide, nothing where the eyes go) on anything that means the least harm.
pub fn grim(d: &BodyDef, pal: &Pal) -> bool {
    use BodyPlan::*; let strange = matches!(d.plan, Stalker | Skeletal | Shade | Mask | Centipede | Spider | Treant | Swarm | Jelly | Tentacled | Centaur | Worm | Golem);
    let odd = d.twitch >= 30 || d.mouth >= 2; if d.bones || d.mouth >= 3 || (d.eyes == 0 && strange && d.plan != Swarm) { return true; }
    let spirit = matches!(d.plan, Wisp | Biped) && pal.dread >= 0.3; let hollow = pal.dread >= 0.35 && (d.glow_eyes || d.eyes < 2);
    (strange && !pal.cute) || (odd && pal.menace > 0.0 && (strange || d.plan == Dragon || !pal.cute)) || spirit || hollow
}
#[inline] pub(super) fn pc(v: u8) -> f32 { v as f32 / 100.0 }

/// Height of the sim's hit box per metre of `EntView::scale` (mirrors ws-sim `entity::kind_from`). Models are fitted to it,
/// so a species' Size prop means the same thing to the eye as to the physics.
pub fn sim_height(d: &BodyDef) -> f32 {
    match d.plan { BodyPlan::Stalker | BodyPlan::Treant => 1.5, BodyPlan::Skeletal | BodyPlan::Shade => 1.05, BodyPlan::Spider | BodyPlan::Mask => 0.5, BodyPlan::Centipede => 0.6, BodyPlan::Worm => 0.35, BodyPlan::Tentacled => 0.9, BodyPlan::Jelly | BodyPlan::Swarm | BodyPlan::Dragon => 0.8, BodyPlan::Golem => 1.1, BodyPlan::Centaur => 1.2, BodyPlan::Quadruped => 0.55 + 0.3 * pc(d.leg_pct), BodyPlan::Biped | BodyPlan::Giant | BodyPlan::Person => 1.0, BodyPlan::Bird => 0.5, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Bug => 0.3,
        BodyPlan::Blob => 0.7, BodyPlan::Ray => 0.15, BodyPlan::Crab => 0.35, BodyPlan::Wisp => 0.8 }
}
fn hare(d: &BodyDef) -> bool { d.plan == BodyPlan::Quadruped && d.ears >= 4 && d.neck_pct <= 60 && d.horns == 0 }
fn key(d: &BodyDef, grim: bool) -> u128 {
    let b = [d.plan as u8, d.leg_pct, d.neck_pct, d.tail_pct, d.head_pct, d.girth_pct, d.horns, d.ears, d.eyes, d.wings as u8 | (d.spikes as u8) << 1 | (d.mane as u8) << 2 | (d.shell as u8) << 3 | (grim as u8) << 4 | d.mouth.min(7) << 5, d.arm_pct, d.carry.stable_hash() as u8, (d.carry.stable_hash() >> 8) as u8, d.twitch, d.veil];
    b.iter().fold(0u128, |k, v| (k << 8) | *v as u128)
}
static FITS: parking_lot::Mutex<Option<rustc_hash::FxHashMap<u128, (f32, Vec3)>>> = parking_lot::Mutex::new(None);
/// Builds the body once without ears, horns, wings and other trim, and measures it: (scale that makes the body as tall as the
/// hit box, fitted width / height / length). Cached per `BodyDef`, so it allocates only the first time a shape is seen.
fn measured(d: &BodyDef, grim: bool) -> (f32, Vec3) {
    let k = key(d, grim);
    if let Some(v) = FITS.lock().as_ref().and_then(|m| m.get(&k).copied()) { return v; }
    let plain = BodyDef { horns: 0, ears: 0, mane: false, spikes: false, wings: false, ..*d };
    let mut out = Vec::with_capacity(128); let mut b = Builder::new(&mut out, 512, Xf::ID, 1.0); b.grim = grim;
    raw(&mut b, &plain, &Pal { cute: !grim, ..Pal::from_look(&Look::default(), &Props::EMPTY) }, &Pose::still(1, 0.0));
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in out.iter().filter(|p| p.flags & 255 == 0 && p.half[0].max(p.half[2]) > 0.03) { let (c, h) = (Vec3::from(p.pos), Vec3::from(p.half)); lo = lo.min(c - h); hi = hi.max(c + h); }
    let size = if hi.x > lo.x { v3(hi.x - lo.x, hi.y.max(0.05), hi.z - lo.z) } else { raw_dims(d) };
    // long flat things are sized by their physics width, upright ones by their height
    let fit = match d.plan { BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Bug | BodyPlan::Ray | BodyPlan::Crab | BodyPlan::Centipede | BodyPlan::Worm | BodyPlan::Spider | BodyPlan::Swarm | BodyPlan::Jelly | BodyPlan::Mask => 1.0, _ => (sim_height(d) / size.y).clamp(0.3, 2.5) };
    let v = (fit, size * fit);
    FITS.lock().get_or_insert_with(Default::default).insert(k, v);
    v
}
/// Scale applied to the raw model so that its body is as tall as the sim's hit box.
pub fn fit(d: &BodyDef) -> f32 { measured(d, false).0 }
/// Bounding size (width, height to the top of the head, length) at scale 1: for the far LOD box, blob shadows and bubble anchors.
pub fn dims(d: &BodyDef) -> Vec3 { measured(d, false).1 }
fn raw_dims(d: &BodyDef) -> Vec3 {
    let (lg, nk, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.head_pct), pc(d.girth_pct));
    match d.plan {
        BodyPlan::Quadruped => v3(0.42 * g, 0.40 * lg + 0.42 * g + 0.12 * nk + 0.2 * hd, 1.0),
        BodyPlan::Biped => v3(0.45 * g, 0.42 * lg + 0.5 + 0.32 * hd, 0.4),
        BodyPlan::Bird => v3(0.3 * g, 0.2 * lg + 0.3 * g + 0.22 * hd, 0.5),
        BodyPlan::Fish => v3(0.2 * g, 0.3 * g, 0.7),
        BodyPlan::Serpent => v3(0.3 * g, 0.26 * g + 0.2 * hd, 1.6),
        BodyPlan::Bug => v3(0.3 * g, 0.3 * g + 0.1, 0.45),
        BodyPlan::Blob => v3(0.6 * g, 0.38 * g, 0.6 * g),
        BodyPlan::Ray => v3(1.6, 0.25, 1.2),
        BodyPlan::Crab => v3(0.7 * g, 0.2 * lg + 0.25, 0.5),
        BodyPlan::Giant => v3(1.1 * g, 0.7 * lg + 1.4 + 0.5 * hd, 0.8),
        BodyPlan::Person => v3(0.45, 1.65, 0.3),
        BodyPlan::Wisp => v3(0.4 * g, 0.9 + 0.3 * hd, 0.4),
        x => raw_dims(&BodyDef { plan: x.base(), ..*d }),
    }
}

pub fn creature(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let harm = !pal.cute; let wrong = grim(d, pal); let calm = Pal { cute: pal.cute && !wrong && !d.glow_eyes && d.eyes > 0, contrast: if wrong && !matches!(d.plan, BodyPlan::Quadruped | BodyPlan::Golem | BodyPlan::Giant) { pal.contrast * 2 / 5 } else { pal.contrast }, pat: if wrong && matches!(pal.pat, Pattern::Swirl | Pattern::Rings | Pattern::Dots) { Pattern::Grain } else { pal.pat }, ..*pal }; let pal = &calm;
    let (k, size) = measured(d, wrong); b.grim = wrong;
    // twitch: time runs in jerks, so every motion of the body stutters, and now and then the whole thing snaps a little
    let mut p = *p;
    if d.twitch > 0 { let tw = d.twitch as f32 / 100.0; let hz = 30.0 - 24.0 * tw; let held = (p.t * hz).floor() / hz; p.t = p.t + (held - p.t) * tw.min(1.0); p.phase = { let q = TAU / (4.0 + 12.0 * (1.0 - tw)); p.phase + ((p.phase / q).floor() * q - p.phase) * tw };
        let snap = hash01((p.t * 1.7) as u32 ^ p.seed); if snap > 1.0 - 0.25 * tw { p.head_yaw += (hash01(p.seed ^ (p.t * 1.7) as u32 ^ 91) - 0.5) * 1.6 * tw; } }
    // what means harm does not smile while it waits
    if (harm || wrong) && matches!(p.mood, Mood::Content | Mood::Joy | Mood::Curiosity) && p.a(Anim::Sleep) < 0.5 { p.mood = Mood::Anger; p.mood_k = 0.5; }
    b.mouth = d.mouth; b.face = None;
    let lift = d.hover as f32 * 0.1 * (1.0 - p.a(Anim::Dead)) + if d.hover > 0 { (p.t * 1.3).sin() * 0.04 } else { 0.0 };
    let n0 = b.out.len();
    b.at_s(v3(0.0, lift, 0.0), Quat::IDENTITY, k, |b| { raw(b, d, pal, &p); super::monsters::trims(b, d, pal, &p, size / k); });
    // whatever crawls touches the ground with something, however its legs or coils happen to lie
    let air = p.a(Anim::Fly).max(p.a(Anim::Swim)); if d.hover == 0 && air < 1.0 && matches!(d.plan, BodyPlan::Bug | BodyPlan::Crab | BodyPlan::Serpent | BodyPlan::Worm | BodyPlan::Spider | BodyPlan::Centipede) { settle(b, n0, 1.0 - air); }
    b.mouth = 0; b.grim = false;
}
/// Moves the parts from `n0` on up or down until the lowest solid one rests on the ground.
fn settle(b: &mut Builder, n0: usize, k: f32) {
    let up = b.root.q * Vec3::Y; let n0 = n0.min(b.out.len());
    let low = b.out[n0..].iter().filter(|q| q.flags & 255 == 0).map(|q| { let r = Quat::from_array(q.quat).inverse() * up; (Vec3::from(q.pos) - b.root.t).dot(up) - (r.abs() * Vec3::from(q.half)).element_sum() * 0.92 }).fold(f32::MAX, f32::min);
    if low == f32::MAX { return; } let by = up * (-low * k); for q in &mut b.out[n0..] { q.pos = (Vec3::from(q.pos) + by).into(); }
}
fn raw(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    match d.plan {
        BodyPlan::Biped if b.grim => super::horror::stalker(b, d, pal, p), BodyPlan::Wisp if b.grim => super::horror::shade(b, d, pal, p),
        BodyPlan::Quadruped => if let Some(k) = super::beasts::frame_of(d) { super::beasts::draw(b, d, pal, p, k) } else { quadruped(b, d, pal, p) }, BodyPlan::Biped => biped(b, d, pal, p), BodyPlan::Bird => bird(b, d, pal, p), BodyPlan::Fish => fish(b, d, pal, p),
        BodyPlan::Serpent => serpent(b, d, pal, p), BodyPlan::Bug => bug(b, d, pal, p), BodyPlan::Blob => blob(b, d, pal, p), BodyPlan::Ray => ray(b, d, pal, p),
        BodyPlan::Crab => crab(b, d, pal, p), BodyPlan::Giant => giant(b, d, pal, p), BodyPlan::Wisp => wisp(b, d, pal, p),
        BodyPlan::Person => { let look = Appearance { skin: pal.body, hair: pal.dark, top: pal.accent, bottom: pal.dark, ..Appearance::default() }; super::person::person(b, &look, p, None, &Registry::default()) }
        _ => super::monsters::build(b, d, pal, p),
    }
}

// ---------- shared pieces ----------
/// Eyes on the +Z face at z, centred on (0, y). `r` = eye radius, `gap` = half distance between the pair.
pub fn eyes(b: &mut Builder, d: &BodyDef, pal: &Pal, f: &Face, y: f32, z: f32, gap: f32, r: f32) {
    if b.grim { return super::horror::eyes(b, d, pal, y, z, gap, r); }
    b.face = Some((b.frame(), [y, z, gap, r]));
    let n = d.eyes;
    if n == 0 { return; }
    // in the dark every eye throws a little light back; glowing eyes always do
    let shine = if d.glow_eyes { 1.0 } else { b.shine * 0.8 };
    let wrong = pal.dread > 0.5 && !pal.cute;
    let (col, em) = if d.glow_eyes { (pal.glow_col, 190) } else if shine > 0.15 { (mix(pal.eye, if wrong { 0xE8E4D8 } else { 0xD8E8A8 }, shine), (shine * 150.0) as u8) } else { (pal.eye, 0) };
    // gentle ones keep their own dark eyes at night, with a spark in each: only the others stare back white
    let soft = pal.cute && !d.glow_eyes; let (near_col, near_em) = if soft { (pal.eye, 0) } else { (col, em) };
    if b.lod >= 1 {
        // too far for a face: two points of light are all that is left, and all that is needed
        if shine > 0.3 { for s in [-1.0f32, 1.0] { if n == 1 && s > 0.0 { break; } b.put(bx([if n == 1 { 0.0 } else { s * gap }, y, z], [r * 1.5, r * 1.5, 0.02], col).r(1.0).em(em.max(120)).fl(F_NO_SHADOW)); } }
        return;
    }
    let style = (d.head_pct as u32 + d.girth_pct as u32 + d.leg_pct as u32) % 3;
    let one = |b: &mut Builder, x: f32, y: f32, r: f32, side: f32| {
        if wrong {
            // never blinks, never looks away, and nothing is alive in it
            let r = r * if style == 2 { if side < 0.0 { 1.45 } else { 0.7 } } else { 1.0 };
            if style == 1 { b.put(dc([x, y, z], r * 1.3, r * 1.45, SH_DISC, 0x07060A)); b.put(dc([x, y, z + 0.001], r * 0.16, r * 0.16, SH_DISC, col).em(em.max(40))); }
            else { b.put(dc([x, y, z], r * 1.15, r * 1.2, SH_DISC, if em > 0 { col } else { 0xE9E3D6 }).em(em)); b.put(dc([x, y, z + 0.001], r * 0.2, r * 0.22, SH_DISC, 0x07060A)); }
            return;
        }
        let (col, em) = (near_col, near_em);
        match f.closed {
            1 => b.put(dc([x, y - r * 0.2, z], r * 1.05, r * 0.6, SH_ARC, col).pr(0.9, 0.05, 0.0, 0.0).em(em)),
            2 => b.put(dc([x, y, z], r * 1.05, r * 0.6, SH_ARC, col).pr(-1.0, 0.08, 0.0, 0.0).em(em)),
            _ => b.put(dc([x, y, z], r * f.wide, r * f.wide * 1.12, SH_EYE, col).pr(f.look.x, f.look.y, f.lid, f.tilt * side).em(em).fl(F_GLOSS)),
        }
        if soft && f.closed == 0 && shine > 0.2 { b.put(dc([x - r * 0.28, y + r * 0.34, z + 0.0015], r * 0.3, r * 0.34, SH_DISC, 0xFFF2CC).em((shine * 90.0) as u8)); }
    };
    if n == 1 { one(b, 0.0, y, r * 1.5, 0.0); return; }
    one(b, -gap, y, r, -1.0); one(b, gap, y, r, 1.0);
    for i in 2..n.min(8) { let k = (i - 2) / 2; let s = if i % 2 == 0 { -1.0 } else { 1.0 }; one(b, s * gap * (0.55 + 0.75 * k as f32), y + r * (1.7 + 0.5 * k as f32), r * 0.5, s); }
}
/// Mouth decal: a line that smiles or frowns, opening into a mouth with a tongue. `BodyDef::mouth` (in `b.mouth`) bends the rule:
/// 1 small, 2 wide, 3 far too wide (a fixed grin of teeth that no mood changes), 4 a vertical slit, 5 none here (it is on the belly).
pub fn mouth(b: &mut Builder, f: &Face, c: [f32; 3], w: f32, col: u32) {
    if b.grim { return super::horror::mouth(b, b.mouth, f, c, w); }
    match b.mouth {
        5 => return,
        3 | 4 => { let up = b.mouth == 4; let (len, gape) = (w * if up { 3.4 } else { 5.2 }, w * (0.45 + 0.9 * f.open)); let n = if up { 5 } else { 9 };
            b.put(bx(c, if up { [gape, len, 0.006] } else { [len, gape, 0.006] }, 0x120A0E).r(0.6).fl(F_NO_SHADOW).det());
            for i in 0..n { let k = (i as f32 + 0.5) / n as f32 - 0.5; for s in [-1.0f32, 1.0] { let (x, y) = if up { (s * gape * 0.42, k * len * 0.9) } else { (k * len * 0.92, s * gape * 0.42) };
                b.put(bx([c[0] + x, c[1] + y, c[2] + 0.004], if up { [gape * 0.5, len / n as f32 * 0.6, 0.004] } else { [len / n as f32 * 0.6, gape * 0.55, 0.004] }, 0xE9E1CC).r(0.3).tp(0.15, if up { AX_X } else { AX_Y }).rot(if up { if s > 0.0 { ry(PI) } else { Quat::IDENTITY } } else if s > 0.0 { rz(PI) } else { Quat::IDENTITY }).fl(F_NO_SHADOW).det()); } }
            return; }
        _ => {}
    }
    let w = w * match b.mouth { 1 => 0.6, 2 => 1.9, _ => 1.0 };
    if f.open > 0.25 { b.put(dc(c, w * (0.75 + 0.25 * f.open), w * (0.35 + 0.5 * f.open) / if b.mouth == 2 { 1.6 } else { 1.0 }, SH_MOUTH, 0x4A2028).c2(0xE08A8A).pr(if f.smile.abs() < 0.15 && f.open > 0.7 { 0.0 } else if f.smile >= 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0, 0.0)); }
    else { b.put(dc(c, w, w * 0.5 / if b.mouth == 2 { 1.8 } else { 1.0 }, SH_ARC, col).pr(f.smile, 0.02, 0.0, 0.0)); }
}
pub(super) fn blush(b: &mut Builder, pal: &Pal, skin: u32, y: f32, z: f32, gap: f32, r: f32) { if pal.cute { for s in [-1.0, 1.0] { b.put(dc([s * gap * 0.88, y, z], r, r * 0.68, SH_DISC, mix(skin, 0xF29C96, 0.42))); } } }
/// Two-segment leg hanging from the current frame. `swing` rotates at the hip (+ = backwards), `knee` bends the shin.
pub(super) fn leg(b: &mut Builder, hip: Vec3, len: f32, th: f32, swing: f32, knee: f32, col: u32, foot: u32, splay: f32) {
    b.at(hip, rz(splay) * rx(swing), |b| {
        b.put(bx([0.0, -len * 0.27, 0.0], [th, len * 0.58, th], col).r(0.45));
        b.at(v3(0.0, -len * 0.5, 0.0), rx(knee), |b| {
            b.put(bx([0.0, -len * 0.22, 0.0], [th * 0.82, len * 0.5, th * 0.82], col).r(0.45));
            b.put(bx([0.0, -len * 0.5 + th * 0.22, th * 0.12], [th * 1.05, th * 0.5, th * 1.3], foot).r(0.5));
        });
    });
}
/// Segmented tail pointing -Z from the current frame; wags and follows the body.
pub(super) fn tail(b: &mut Builder, len: f32, th: f32, segs: u32, lift: f32, wag: f32, col: u32, tip: u32, pal: &Pal) {
    if len < 0.02 { return; }
    let sl = len / segs as f32;
    fn seg(b: &mut Builder, i: u32, segs: u32, sl: f32, th: f32, lift: f32, wag: f32, col: u32, tip: u32, pal: &Pal) {
        let k = i as f32 / segs as f32; let w = th * (1.0 - 0.55 * k);
        b.at(Vec3::ZERO, rx(lift) * ry(wag * (0.6 + k)), |b| {
            b.put(pal.skin(bx([0.0, 0.0, -sl * 0.5], [w, w, sl * 1.15], if i + 1 == segs { tip } else { col }).r(0.5).tp(1.0 / (1.0 - 0.3 / segs as f32), AX_Z)));
            if i + 1 < segs { b.at(v3(0.0, 0.0, -sl), Quat::IDENTITY, |b| seg(b, i + 1, segs, sl, th, lift * 0.55, wag, col, tip, pal)); }
        });
    }
    seg(b, 0, segs, sl, th, lift, wag, col, tip, pal);
}
/// A wing hinged at the current frame, spreading along +X * side. `fold` 0 = spread, 1 = tucked; `flap` in radians.
pub(super) fn wing(b: &mut Builder, side: f32, span: f32, chord: f32, fold: f32, flap: f32, col: u32, tip: u32) {
    let open = 1.0 - fold; let sp = span * (1.0 - 0.3 * fold);
    b.at(Vec3::ZERO, ry(side * fold * 1.42) * rz(side * (flap * open - fold * 0.12)) * rx(fold * 0.25), |b| {
        b.put(bx([side * sp * 0.25, 0.0, -chord * 0.1 * open], [sp * 0.5, 0.035, chord * (1.0 - 0.35 * fold)], col).r(0.6));
        b.at(v3(side * sp * 0.5, 0.0, 0.0), rz(side * flap * 0.6 * open) * ry(side * fold * 0.2), |b| {
            b.put(bx([side * sp * 0.25, 0.0, -chord * 0.2 * open], [sp * 0.5, 0.028, chord * (0.85 - 0.4 * fold)], col).r(0.6).tp(0.55, AX_X).rot(if side < 0.0 { ry(PI) } else { Quat::IDENTITY }));
            for i in 0..3 { b.put(bx([side * sp * (0.12 + 0.14 * i as f32), -0.005, -chord * (0.62 - 0.4 * fold)], [sp * 0.12, 0.02, chord * (0.5 - 0.25 * fold)], tip).r(0.7).det()); }
        });
    });
}
pub(super) fn horns(b: &mut Builder, d: &BodyDef, pal: &Pal, hs: f32, top: f32) {
    let n = d.horns;
    if n == 0 { return; }
    let t = hs * 0.16;
    if n == 1 { b.put(bx([0.0, top + hs * 0.16, hs * 0.2], [t, hs * 0.42, t], pal.bone).r(0.4).tp(0.15, AX_Y).rot(rx(0.35))); return; }
    for s in [-1.0f32, 1.0] {
        b.at(v3(s * hs * 0.3, top - 0.01, -hs * 0.02), rz(-s * 0.45) * rx(-0.25), |b| {
            if n < 4 {
                b.put(bx([0.0, hs * 0.14, 0.0], [t, hs * 0.3, t], pal.bone).r(0.4));
                b.at(v3(0.0, hs * 0.27, 0.0), rz(s * 0.9) * rx(-0.5), |b| b.put(bx([0.0, hs * 0.11, 0.0], [t * 0.9, hs * 0.26, t * 0.9], pal.bone).r(0.4).tp(0.2, AX_Y)));
            } else {
                // antlers: a beam with tines
                let tines = (n / 2).min(5) as i32; let beam = hs * (0.5 + 0.12 * tines as f32);
                b.put(bx([0.0, beam * 0.5, 0.0], [t * 0.8, beam, t * 0.8], pal.bone).r(0.4).tp(0.5, AX_Y));
                for i in 0..tines { let k = (i + 1) as f32 / (tines + 1) as f32;
                    b.at(v3(0.0, beam * k, 0.0), rz(-s * (0.9 + 0.2 * i as f32)) * rx(if i % 2 == 0 { 0.5 } else { -0.4 }), |b| b.put(bx([0.0, hs * 0.13, 0.0], [t * 0.6, hs * 0.28 * (1.2 - k * 0.5), t * 0.6], pal.bone).r(0.4).tp(0.25, AX_Y).det())); }
            }
        });
    }
}
pub(super) fn ears(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose, hs: f32, top: f32) {
    if d.ears == 0 { return; }
    let len = hs * match d.ears { 1 => 0.22, 2 => 0.38, 3 => 0.5, _ => 0.95 };
    let w = hs * if d.ears == 3 { 0.4 } else { 0.24 };
    let flick = ((p.t * 0.7 + p.seed as f32 * 0.1).sin().max(0.92) - 0.92) * 9.0;
    let droop = 0.5 * p.m(Mood::Sorrow) + 0.6 * p.m(Mood::Fear) + 0.5 * p.a(Anim::Sleep) - 0.15 * p.m(Mood::Curiosity);
    for s in [-1.0f32, 1.0] {
        b.at(v3(s * hs * 0.3, top - hs * 0.04, -hs * 0.08), rz(-s * (0.22 + droop + flick * if s > 0.0 { 1.0 } else { 0.3 })) * rx(-0.12 - droop * 0.5), |b| {
            b.put(bx([0.0, len * 0.5, 0.0], [w, len, hs * 0.1], pal.body).r(0.7).tp(if d.ears >= 4 { 0.8 } else { 0.45 }, AX_Y));
            b.put(bx([0.0, len * 0.48, hs * 0.035], [w * 0.55, len * 0.7, hs * 0.05], mix(pal.belly, 0xE8A49A, 0.45)).r(0.7).tp(0.5, AX_Y).det());
        });
    }
}

// ---------- plans ----------
fn quadruped(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, tl, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p);
    let hop = hare(d);
    let leg_l = 0.40 * lg * if hop { 0.42 } else { 1.0 }; let th = 0.40 * g.powf(0.8) * if hop { 1.12 } else { 1.0 }; let tw = 0.36 * g.powf(0.9) * if hop { 1.1 } else { 1.0 }; let tlen = (0.78 + 0.1 * (g - 1.0)) * if hop { 0.78 } else { 1.0 };
    let hs = 0.34 * hd.powf(0.75);
    let stocky = d.neck_pct <= 45;
    let (sleep, sit, dead, eat, wor, run) = (p.a(Anim::Sleep), p.a(Anim::Sit), p.a(Anim::Dead), p.a(Anim::Eat), p.a(Anim::Worship), p.a(Anim::Run));
    let down = (sleep + dead + 0.6 * wor).min(1.0); let strike = p.strike();
    let bob = (p.phase * 2.0).sin() * 0.03 * p.stride + p.breath() * 0.005;
    let hip_y = leg_l * (1.0 - 0.86 * down) + bob - sit * 0.1 * tlen;
    let pitch = -0.42 * sit + run * (p.phase).sin() * 0.07 - strike * 0.12 + 0.1 * p.m(Mood::Anger) + 0.18 * wor + if hop { 0.16 + (p.phase).sin() * 0.2 * p.stride } else { 0.0 };
    let lw = (0.075 + 0.05 * g) * lg.powf(0.15);
    b.at(v3(0.0, hip_y + th * 0.5 + dead * 0.1, strike * 0.22), rz(dead * 1.5) * rx(pitch), |b| {
        let br = 1.0 + 0.025 * p.breath();
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [tw, th * br, tlen], pal.body).r(0.62)));
        if pal.top != pal.body { b.put(pal.skin(bx([0.0, th * 0.2, -0.01], [tw * 0.86, th * 0.66, tlen * 0.94], pal.top).r(0.7))); }
        b.put(bx([0.0, -th * 0.2, 0.02], [tw * 0.84, th * 0.66, tlen * 0.86], pal.belly).r(0.7).det());
        if d.mane || (pal.fur && d.girth_pct >= 140) {
            // wool / ruff: lumps that break the box silhouette
            let n = if d.girth_pct >= 140 { 7 } else { 3 };
            for i in 0..n { let k = i as f32 / n as f32; let a = k * TAU * 1.7 + 0.4; let z = if d.girth_pct >= 140 { tlen * (0.38 - 0.76 * k) } else { tlen * (0.42 - 0.1 * i as f32) };
                b.put(bx([a.sin() * tw * 0.3, th * 0.3 + a.cos().abs() * th * 0.12, z], [tw * 0.62, th * 0.5, tlen * 0.3], if i % 2 == 0 { pal.top } else { lighten(pal.top, 0.12) }).r(0.9).fl(F_FUR).det()); }
        }
        if hop { for s in [-1.0f32, 1.0] { b.put(pal.skin(bx([s * tw * 0.4, -th * 0.08, -tlen * 0.2], [tw * 0.42, th * 0.86, tlen * 0.56], pal.body).r(0.95))); } }
        if d.shell { b.put(bx([0.0, th * 0.28, -0.02], [tw * 1.22, th * 0.8, tlen * 0.96], pal.accent).r(0.85).pat(Pattern::Scales, darken(pal.accent, 0.3), 60).fl(F_GLOSS)); }
        if d.spikes { for i in 0..5 { let z = tlen * (0.36 - 0.18 * i as f32); let s = 1.0 - 0.12 * (i as f32 - 1.5).abs(); b.put(bx([0.0, th * 0.5 + 0.05 * s, z], [0.07 * s, 0.17 * s, 0.1 * s], pal.accent).r(0.3).tp(0.1, AX_Y).rot(rx(-0.35))); } }
        if d.wings { let fly = p.a(Anim::Fly); let flap = (p.t * 14.0).sin() * 0.9 * fly + 0.1 * (p.t * 2.0).sin();
            for s in [-1.0, 1.0] { b.at(v3(s * tw * 0.4, th * 0.42, tlen * 0.12), Quat::IDENTITY, |b| wing(b, s, 0.9, 0.42, 1.0 - fly, flap, pal.accent, pal.belly)); } }
        // tail
        let wag = (p.t * (2.0 + 9.0 * p.m(Mood::Joy) + 2.0 * p.stride)).sin() * (0.25 + 0.5 * p.m(Mood::Joy)) * (1.0 - down);
        let tlift = if tl > 1.0 { 0.35 - 0.5 * p.m(Mood::Fear) - 0.4 * down + 0.3 * p.m(Mood::Anger) } else { 0.7 };
        b.at(v3(0.0, th * 0.22, -tlen * 0.47), Quat::IDENTITY, |b| if tl <= 0.45 { b.put(bx([0.0, 0.02, -0.03], [0.11 * g, 0.11 * g, 0.12], if pal.fur { pal.belly } else { pal.body }).r(0.9).rot(ry(wag))) } else { tail(b, 0.36 * tl, 0.105 * g.sqrt(), 3, tlift, wag, pal.body, if stocky { pal.dark } else { pal.top }, pal) });
        // legs: diagonal pairs at a walk, bounding at a run
        for (i, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
            let off = if run > 0.5 || hop { (if sz > 0.0 { 0.0 } else { 2.2 }) + if sx > 0.0 { 0.35 } else { 0.0 } } else if (i == 0) || (i == 3) { 0.0 } else { PI };
            let ph = p.phase + off;
            let mut sw = ph.sin() * 0.62 * p.stride; let mut kn = ph.cos().max(0.0) * 0.9 * p.stride;
            sw += -pitch; // feet stay under the body when it tilts
            if sz > 0.0 { sw -= strike * 0.7; }
            sw = sw * (1.0 - down) + down * -1.35; kn = kn * (1.0 - down) + down * 2.3;
            if sz < 0.0 { sw = sw * (1.0 - sit) + sit * -1.25; kn = kn * (1.0 - sit) + sit * 1.9; }
            let swim = p.a(Anim::Swim); sw += swim * (p.t * 7.0 + off).sin() * 0.5;
            let ll = if hop && sz < 0.0 { leg_l * 1.25 } else { leg_l };
            leg(b, v3(sx * (tw * 0.5 - lw * 0.55), -th * 0.34, sz * (tlen * 0.5 - lw * 0.75)), ll + th * 0.16, if hop && sz < 0.0 { lw * 1.2 } else { lw }, sw, kn, if stocky { pal.top } else { pal.body }, pal.dark, 0.0);
        }
        // neck and head
        let hp = -p.head_pitch + eat * (0.95 + 0.12 * (p.t * 9.0).sin()) + sleep * 0.75 + 0.4 * p.m(Mood::Sorrow) - 0.45 * p.m(Mood::Awe) + wor * 0.5 + strike * 0.25 + (p.t * 0.6).sin() * 0.04 - pitch;
        let nl = if stocky { 0.02 } else { 0.2 * nk };
        let na = if stocky { 1.2 } else { 0.62 };
        b.at(v3(0.0, th * if stocky { 0.02 } else { 0.22 }, tlen * 0.42), rx(na + hp * 0.55), |b| {
            if !stocky { b.put(pal.skin(bx([0.0, nl * 0.4, 0.0], [tw * 0.52, nl + th * 0.3, th * 0.56], pal.body).r(0.6))); }
            if d.mane && !stocky { b.put(bx([0.0, nl * 0.45, -th * 0.16], [tw * 0.7, nl + th * 0.34, th * 0.5], pal.top).r(0.9).fl(F_FUR)); }
            b.at(v3(0.0, nl, 0.0), rx(-na + hp * 0.45) * ry(p.head_yaw) * rz(0.3 * p.m(Mood::Curiosity)), |b| {
                let hc = v3(0.0, hs * 0.3, hs * 0.2);
                b.at(hc, Quat::IDENTITY, |b| {
                    b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs * 1.08, hs * 0.96, hs], pal.body).r(0.6)));
                    let sn = hs * if stocky { 0.5 } else { 0.42 }; let snz = hs * 0.5 + sn * 0.4;
                    b.put(bx([0.0, -hs * 0.17, snz - 0.01], [hs * 0.6, hs * 0.48, sn], if stocky { pal.top } else { pal.belly }).r(0.65));
                    b.put(bx([0.0, -hs * 0.02, snz + sn * 0.46], [hs * 0.24, hs * 0.16, hs * 0.1], if stocky { 0xC98F86 } else { 0x2A2228 }).r(0.8).fl(F_GLOSS).det());
                    let open = f.open.max(strike);
                    if open > 0.3 { b.at(v3(0.0, -hs * 0.36, hs * 0.42), rx(open * 0.5), |b| { b.put(bx([0.0, -hs * 0.03, sn * 0.45], [hs * 0.5, hs * 0.12, sn * 0.95], pal.belly).r(0.6)); b.put(bx([0.0, hs * 0.035, sn * 0.45], [hs * 0.36, hs * 0.03, sn * 0.75], 0xD9767A).r(0.6).det()); }); }
                    else { mouth(b, &f, [0.0, -hs * 0.3, snz + sn * 0.5 + 0.004], hs * 0.13, 0x2A2228); }
                    let ey = hs * 0.13;
                    eyes(b, d, pal, &f, ey, hs * 0.5 + 0.004, hs * 0.3, hs * 0.125);
                    blush(b, pal, pal.body, ey - hs * 0.24, hs * 0.5 + 0.003, hs * 0.4, hs * 0.1);
                    if stocky && d.horns >= 2 { for s in [-1.0f32, 1.0] { b.at(v3(s * hs * 0.3, -hs * 0.3, snz + sn * 0.1), rz(-s * 0.5) * rx(-0.5), |b| b.put(bx([0.0, hs * 0.13, 0.0], [hs * 0.1, hs * 0.34, hs * 0.1], pal.bone).r(0.5).tp(0.2, AX_Y))); } }
                    else { horns(b, d, pal, hs, hs * 0.46); }
                    ears(b, d, pal, p, hs, hs * 0.44);
                });
            });
        });
    });
}

fn biped(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, tl, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let leg_l = 0.42 * lg; let tw = 0.4 * g; let th = 0.5; let hs = 0.36 * hd.powf(0.8);
    let (sleep, dead, sit) = (p.a(Anim::Sleep), p.a(Anim::Dead), p.a(Anim::Sit)); let down = (sleep + dead).min(1.0); let strike = p.strike();
    let bob = (p.phase * 2.0).sin().abs() * 0.04 * p.stride;
    b.at(v3(0.0, (leg_l - sit * leg_l * 0.8) * (1.0 - down) + down * tw * 0.4 + bob, 0.0), rx(down * -1.45 + 0.25 * p.stride + strike * 0.3 + 0.3 * p.a(Anim::Worship)), |b| {
        b.put(pal.skin(bx([0.0, th * 0.5, 0.0], [tw, th * (1.0 + 0.02 * p.breath()), tw * 0.8], pal.body).r(0.7).tp(0.8, AX_Y)));
        b.put(bx([0.0, th * 0.42, tw * 0.1], [tw * 0.7, th * 0.7, tw * 0.66], pal.belly).r(0.8).det());
        if d.shell { b.put(bx([0.0, th * 0.55, -tw * 0.2], [tw * 1.05, th * 0.9, tw * 0.6], pal.accent).r(0.85).pat(Pattern::Scales, darken(pal.accent, 0.3), 60)); }
        if d.spikes { for i in 0..4 { b.put(bx([0.0, th * (0.95 - 0.25 * i as f32), -tw * 0.42], [0.06, 0.1, 0.14], pal.accent).r(0.3).tp(0.1, AX_Z).rot(rx(PI))); } }
        b.at(v3(0.0, th * 0.12, -tw * 0.36), rx(-0.5), |b| tail(b, 0.42 * tl, 0.13 * g.sqrt(), 3, 0.25, (p.t * 2.0).sin() * 0.2 + (p.phase).sin() * 0.3 * p.stride, pal.body, pal.top, pal));
        for s in [-1.0f32, 1.0] {
            let ph = p.phase + if s > 0.0 { PI } else { 0.0 };
            let sw = ph.sin() * 0.7 * p.stride * (1.0 - down) + sit * -1.4; let kn = ph.cos().max(0.0) * 0.9 * p.stride + sit * 1.4;
            leg(b, v3(s * tw * 0.28, 0.02, 0.0), leg_l + 0.04, 0.13 * g.sqrt(), sw - 0.25 * p.stride, kn, pal.body, pal.dark, 0.0);
            // small arms
            let arm = -ph.sin() * 0.6 * p.stride - strike * 1.6 - 1.9 * p.a(Anim::Worship) - 0.6 * p.a(Anim::Eat) + 0.15;
            b.at(v3(s * tw * 0.52, th * 0.78, 0.02), rz(s * 0.25) * rx(arm), |b| { b.put(bx([0.0, -0.13, 0.0], [0.1, 0.3, 0.1], pal.body).r(0.6)); b.put(bx([0.0, -0.3, 0.0], [0.11, 0.1, 0.12], pal.dark).r(0.7).det()); });
            if d.wings { let fly = p.a(Anim::Fly); b.at(v3(s * tw * 0.3, th * 0.8, -tw * 0.3), Quat::IDENTITY, |b| wing(b, s, 0.8, 0.4, 1.0 - fly, (p.t * 13.0).sin() * 0.9 * fly, pal.accent, pal.belly)); }
        }
        let hp = -p.head_pitch + 0.4 * p.m(Mood::Sorrow) - 0.4 * p.m(Mood::Awe) + 0.5 * p.a(Anim::Eat) + 0.3 * sleep;
        let long = (nk - 1.1).max(0.0) * 0.42; if long > 0.0 { b.put(pal.skin(bx([0.0, th + long * 0.5, 0.0], [hs * 0.5, long + 0.16, hs * 0.5], pal.body).r(0.7))); }
        b.at(v3(0.0, th + 0.04 * nk + long, 0.02), rx(hp - 0.25 * p.stride) * ry(p.head_yaw) * rz(0.3 * p.m(Mood::Curiosity)), |b| {
            b.put(pal.skin(bx([0.0, hs * 0.45, 0.02], [hs * 1.1, hs * 0.95, hs], pal.body).r(0.65)));
            b.put(bx([0.0, hs * 0.28, hs * 0.5], [hs * 0.56, hs * 0.4, hs * 0.34], pal.belly).r(0.7));
            mouth(b, &f, [0.0, hs * 0.2, hs * 0.675], hs * 0.14, 0x2A2228);
            eyes(b, d, pal, &f, hs * 0.6, hs * 0.524, hs * 0.29, hs * 0.13);
            blush(b, pal, pal.body, hs * 0.4, hs * 0.523, hs * 0.42, hs * 0.09);
            horns(b, d, pal, hs, hs * 0.9); ears(b, d, pal, p, hs, hs * 0.88);
            if d.mane { b.put(bx([0.0, hs * 0.85, -hs * 0.15], [hs * 0.5, hs * 0.4, hs * 0.9], pal.accent).r(0.8).fl(F_FUR)); }
        });
    });
}

fn bird(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, nk, tl, hd, g) = (pc(d.leg_pct), pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let leg_l = 0.2 * lg; let bw = 0.2 * g; let bh = 0.2 * g; let bl = 0.34 + 0.05 * g; let hs = 0.2 * hd.powf(0.8);
    let (sleep, dead, fly, eat) = (p.a(Anim::Sleep), p.a(Anim::Dead), p.a(Anim::Fly), p.a(Anim::Eat)); let down = (sleep + dead + fly).min(1.0);
    let hop = (p.phase * 2.0).sin().abs() * 0.035 * p.stride;
    let peck = eat * (0.5 + 0.5 * (p.t * 7.0).sin()).powi(3);
    b.at(v3(0.0, leg_l * (1.0 - 0.8 * (sleep + dead).min(1.0)) + bh * 0.5 + hop + fly * (p.t * 14.0).cos() * 0.03, 0.0), rz(dead * 1.5) * rx(peck * 0.6 - 0.12 + 0.2 * fly + (p.phase * 2.0).sin() * 0.05 * p.stride), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [bw, bh * (1.0 + 0.03 * p.breath()), bl], pal.body).r(0.8)));
        b.put(bx([0.0, -bh * 0.14, bl * 0.14], [bw * 0.84, bh * 0.8, bl * 0.7], pal.belly).r(0.85));
        if pal.top != pal.body { b.put(bx([0.0, bh * 0.16, -bl * 0.1], [bw * 0.9, bh * 0.76, bl * 0.8], pal.top).r(0.85).pat(pal.pat, pal.accent, pal.contrast)); }
        // tail feathers
        let wag = (p.t * 3.0).sin() * 0.12;
        for i in -1..=1 { b.at(v3(0.0, bh * 0.1, -bl * 0.44), rx(-0.5 - 0.1 * i32::abs(i) as f32) * ry(i as f32 * 0.4 + wag), |b| b.put(bx([0.0, 0.0, -0.09 * tl], [bw * 0.3, 0.02, 0.2 * tl], if i == 0 { pal.accent } else { pal.top }).r(0.7).tp(1.5, AX_Z).rot(ry(PI)))); }
        let flap = (p.t * 16.0).sin() * 1.0 * fly + (if p.m(Mood::Fear) > 0.5 { (p.t * 20.0).sin() * 0.6 } else { 0.0 });
        let fold = if d.wings { 1.0 - fly - 0.5 * p.m(Mood::Fear) } else { 1.0 };
        for s in [-1.0f32, 1.0] {
            b.at(v3(s * bw * 0.46, bh * 0.16, bl * 0.1), Quat::IDENTITY, |b| wing(b, s, if d.wings { 0.5 + 0.12 * g } else { 0.2 }, bl * 0.62, fold.max(0.0), flap, pal.top, pal.accent));
            let ph = p.phase + if s > 0.0 { PI } else { 0.0 };
            b.at(v3(s * bw * 0.25, -bh * 0.4, 0.0), rx(ph.sin() * 0.8 * p.stride + down * -1.3), |b| {
                b.put(bx([0.0, -leg_l * 0.5, 0.0], [0.03, leg_l + 0.04, 0.03], 0xD9A441).r(0.5));
                b.put(bx([0.0, -leg_l - 0.01, 0.035], [0.075, 0.02, 0.11], 0xD9A441).r(0.5).det());
            });
        }
        let nl = 0.07 * nk;
        b.at(v3(0.0, bh * 0.3, bl * 0.36), rx(0.2 - peck * 0.3 - p.head_pitch + sleep * 0.9 + (p.phase * 2.0).sin() * 0.25 * p.stride) * ry(p.head_yaw + (p.t * 1.3 + p.seed as f32).sin().powi(7) * 0.7), |b| {
            b.put(bx([0.0, nl * 0.5, 0.0], [bw * 0.5, nl + 0.06, bw * 0.5], pal.body).r(0.7));
            b.at(v3(0.0, nl + hs * 0.36, 0.02), rz(0.35 * p.m(Mood::Curiosity)), |b| {
                b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs, hs * 0.92, hs * 0.95], pal.body).r(0.8)));
                let open = f.open * 0.5;
                b.put(bx([0.0, -hs * 0.06, hs * 0.58], [hs * 0.34, hs * 0.16, hs * 0.42], 0xE0A63C).r(0.4).tp(0.2, AX_Z).rot(rx(-open)));
                b.put(bx([0.0, -hs * 0.17, hs * 0.54], [hs * 0.28, hs * 0.1, hs * 0.32], 0xC98A2E).r(0.4).tp(0.2, AX_Z).rot(rx(open)).det());
                eyes(b, d, pal, &f, hs * 0.1, hs * 0.48, hs * 0.3, hs * 0.14);
                blush(b, pal, pal.body, -hs * 0.12, hs * 0.479, hs * 0.38, hs * 0.09);
                if d.mane || d.horns > 0 { for i in 0..3 { b.put(bx([0.0, hs * (0.52 + 0.04 * i as f32), hs * (0.15 - 0.2 * i as f32)], [hs * 0.14, hs * 0.3, hs * 0.2], pal.accent).r(0.7).rot(rx(-0.4 - 0.3 * i as f32)).det()); } }
            });
        });
    });
}

fn fish(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let bh = 0.26 * g; let bw = 0.13 * g; let bl = 0.5;
    let dead = p.a(Anim::Dead); let swim = 0.35 + 0.65 * p.stride;
    let w = |k: f32| (p.t * (4.0 + 5.0 * p.stride) - k * 2.2).sin() * 0.28 * swim * (1.0 - dead);
    b.at(v3(0.0, bh * 0.6 + (p.t * 1.1).sin() * 0.02, 0.0), rz(dead * PI * 0.5) * ry(w(0.0) * 0.4), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.06], [bw, bh, bl * 0.62], pal.body).r(0.85).tp(0.8, AX_Z)));
        b.put(bx([0.0, -bh * 0.16, 0.08], [bw * 0.9, bh * 0.66, bl * 0.5], pal.belly).r(0.9).det());
        if pal.top != pal.body { b.put(bx([0.0, bh * 0.2, 0.03], [bw * 0.92, bh * 0.62, bl * 0.56], pal.top).r(0.9).pat(pal.pat, pal.accent, pal.contrast)); }
        b.put(bx([0.0, bh * 0.56, 0.0], [0.02, bh * 0.36, bl * 0.34], pal.accent).r(0.5).tp(0.4, AX_Y).rot(rx(-0.3)));
        if d.spikes { for i in 0..3 { b.put(bx([0.0, bh * 0.6, 0.12 - 0.1 * i as f32], [0.03, 0.12, 0.04], pal.bone).r(0.3).tp(0.1, AX_Y)); } }
        for s in [-1.0f32, 1.0] { b.at(v3(s * bw * 0.5, -bh * 0.18, 0.12), ry(s * (0.9 + (p.t * 5.0).sin() * 0.35)) * rz(s * -0.4), |b| b.put(bx([0.0, 0.0, -0.06], [0.02, bh * 0.3, 0.13], pal.accent).r(0.6).tp(1.5, AX_Z).rot(ry(PI)))); }
        // head
        let hs = bh * 0.92 * hd.powf(0.5);
        b.put(pal.skin(bx([0.0, 0.0, bl * 0.34], [bw * 1.02, hs, bl * 0.3], pal.body).r(0.9).tp(0.7, AX_Z)));
        for s in [-1.0f32, 1.0] { b.at(v3(s * (bw * 0.5 + 0.004), bh * 0.08, bl * 0.34), ry(s * FRAC_PI_2), |b| { if d.eyes > 0 { let (c, e) = if d.glow_eyes { (pal.glow_col, 190) } else { (pal.eye, 0) };
            if f.closed == 0 { b.put(dc([0.0, 0.0, 0.0], bh * 0.17, bh * 0.19, SH_EYE, c).pr(s * 0.3, 0.0, f.lid, 0.0).em(e).fl(F_GLOSS)) } else { b.put(dc([0.0, 0.0, 0.0], bh * 0.17, bh * 0.1, SH_ARC, c).pr(0.8, 0.05, 0.0, 0.0)) } } }); }
        b.put(bx([0.0, -bh * 0.14, bl * 0.485], [bw * 0.5, 0.025 + f.open * 0.05, 0.03], 0x4A2028).r(0.6).det());
        // tail stalk and fin, following the wave
        b.at(v3(0.0, 0.0, -bl * 0.22), ry(w(1.0)), |b| {
            b.put(pal.skin(bx([0.0, 0.0, -bl * 0.14], [bw * 0.7, bh * 0.62, bl * 0.32], pal.body).r(0.8).tp(1.8, AX_Z)));
            b.at(v3(0.0, 0.0, -bl * 0.28), ry(w(2.0) * 1.3), |b| {
                for s in [-1.0f32, 1.0] { b.put(bx([0.0, s * bh * 0.22 * tl, -0.09 * tl], [0.022, bh * 0.44 * tl, 0.2 * tl], pal.accent).r(0.6).tp(1.6, AX_Z).rot(rx(s * 0.5) * ry(PI))); }
            });
        });
    });
}

fn serpent(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let th = 0.2 * g.powf(0.7); let n = (6.0 + 3.0 * tl) as usize; let sl = 0.2;
    let (sleep, dead) = (p.a(Anim::Sleep), p.a(Anim::Dead)); let strike = p.strike();
    let amp = (0.32 + 0.3 * p.stride) * (1.0 - 0.8 * dead); let sp = 2.0 + 6.0 * p.stride;
    let ang = |i: f32| ((p.t * sp - i * 0.9).sin() * amp) * (1.0 - sleep) + sleep * 0.62;
    let hs = th * 1.25 * hd.powf(0.55);
    let rear = (0.5 + 0.4 * p.m(Mood::Anger) + 0.3 * strike + 0.3 * p.m(Mood::Curiosity) - 0.2 * p.stride) * (1.0 - sleep) * (1.0 - dead);
    // head first, then the body trailing behind it
    b.at(v3(0.0, th * 0.5, 0.45 + strike * 0.3), ry(ang(0.0) * 0.5), |b| {
        b.at(v3(0.0, rear * 0.5, 0.0), rx(-rear * 0.5 - p.head_pitch) * ry(p.head_yaw), |b| {
            b.put(pal.skin(bx([0.0, hs * 0.1, hs * 0.25], [hs * 1.05, hs * 0.8, hs * 1.2], pal.body).r(0.7).tp(0.75, AX_Z)));
            let open = (f.open.max(strike) * 0.6).max(0.1);
            for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.16, hs * 0.2, hs * 0.84], [hs * 0.07, hs * 0.07, hs * 0.05], pal.dark).r(1.0).det()); }
            b.put(bx([0.0, -hs * 0.19, hs * 0.3], [hs * 0.96, hs * 0.06, hs * 1.08], 0x4A2028).r(0.6).tp(0.75, AX_Z));
            for s in [-1.0f32, 1.0] { b.put(bx([s * hs * 0.26, -hs * 0.3, hs * 0.74], [hs * 0.11, hs * 0.2, hs * 0.11], pal.bone).r(0.3).tp(0.1, AX_Y).rot(rx(PI))); }
            b.at(v3(0.0, -hs * 0.2, -hs * 0.1), rx(open), |b| { b.put(bx([0.0, -hs * 0.06, hs * 0.38], [hs * 0.92, hs * 0.24, hs * 1.0], pal.belly).r(0.7).tp(0.75, AX_Z)); if open > 0.15 { for s in [-1.0, 1.0] { b.put(bx([s * hs * 0.26, hs * 0.1, hs * 0.72], [hs * 0.1, hs * 0.2, hs * 0.1], pal.bone).r(0.3).tp(0.1, AX_Y).det()); } } });
            eyes(b, d, pal, &f, hs * 0.22, hs * 0.86, hs * 0.3, hs * 0.13);
            if d.spikes { for i in 0..3 { b.put(bx([0.0, hs * 0.56, hs * (0.3 - 0.3 * i as f32)], [0.05, hs * 0.36, 0.08], pal.accent).r(0.3).tp(0.1, AX_Y).rot(rx(-0.5))); } }
            horns(b, d, pal, hs, hs * 0.48);
        });
        fn seg(b: &mut Builder, i: usize, n: usize, sl: f32, th: f32, rear: f32, ang: &dyn Fn(f32) -> f32, pal: &Pal, spikes: bool) {
            let k = i as f32 / n as f32; let w = th * (1.0 - 0.75 * k * k);
            let lift = if i == 0 { -rear * 0.9 } else if i == 1 { rear * 0.5 } else if i == 2 { rear * 0.4 } else { 0.0 };
            b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, 0.0, -sl) }, ry(ang(i as f32 + 1.0)) * rx(lift), |b| {
                b.put(pal.skin(bx([0.0, 0.0, -sl * 0.5], [w, w * 0.92, sl * 1.3], if i.is_multiple_of(2) { pal.body } else { pal.top }).r(0.75)));
                b.put(bx([0.0, -w * 0.2, -sl * 0.5], [w * 0.8, w * 0.6, sl * 1.1], pal.belly).r(0.8).det());
                if spikes && i.is_multiple_of(2) && i + 2 < n { b.put(bx([0.0, w * 0.55, -sl * 0.5], [0.05, w * 0.5, 0.08], pal.accent).r(0.3).tp(0.1, AX_Y).det()); }
                if i + 1 < n { seg(b, i + 1, n, sl, th, rear, ang, pal, spikes); }
            });
        }
        b.at(v3(0.0, rear * 0.5, -hs * 0.2), Quat::IDENTITY, |b| seg(b, 0, n.min(12), sl, th, rear, &ang, pal, d.spikes));
    });
}

fn bug(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, tl, hd, g) = (pc(d.leg_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let r = 0.17 * g.powf(0.7); let hs = 0.22 * hd.powf(0.7); let ab = 0.2 + 0.16 * tl;
    let (fly, dead, sleep) = (p.a(Anim::Fly).max(if d.wings { 0.25 * p.stride } else { 0.0 }), p.a(Anim::Dead), p.a(Anim::Sleep));
    let hover = fly * ((p.t * 3.0).sin() * 0.04 + 0.12);
    let leg_l = 0.16 * lg;
    b.at(v3(0.0, leg_l * 0.8 * (1.0 - sleep * 0.5) + r * 0.5 + hover, 0.0), rz(dead * PI) * rx(-0.1 * fly), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [r * 1.1, r, r * 1.2], pal.body).r(0.9)));
        // abdomen with bands
        b.at(v3(0.0, -0.01, -r * 0.5), rx(0.12 + 0.2 * fly + (p.t * 3.0).sin() * 0.04), |b| {
            b.put(bx([0.0, 0.0, -ab * 0.5], [r * 1.25, r * 1.15, ab], pal.body).r(0.95).tp(0.6, AX_Z).rot(ry(PI)).pat(Pattern::Strata, pal.accent, 0));
            for i in 0..3 { let k = (i as f32 + 0.6) / 3.4; let s = 1.0 - 0.3 * k; b.put(bx([0.0, 0.0, -ab * k], [r * 1.29 * s, r * 1.19 * s, ab * 0.13], pal.accent).r(0.95)); }
            if pal.glow > 0 { b.put(bx([0.0, 0.0, -ab * 0.86], [r * 0.9, r * 0.84, ab * 0.4], pal.glow_col).r(1.0).em((230.0 / b.scl.y.max(1.0)).max(60.0) as u8)); }
            else if d.spikes { b.put(bx([0.0, 0.0, -ab - 0.03], [0.03, 0.03, 0.1], pal.dark).r(0.3).tp(0.1, AX_Z).rot(ry(PI))); }
        });
        if d.wings {
            let flap = (p.t * 55.0).sin() * 0.8 * fly; let rest = 1.0 - fly;
            for s in [-1.0f32, 1.0] { for (j, (len, z)) in [(0.34f32, 0.02f32), (0.24, -0.08)].into_iter().enumerate() {
                b.at(v3(s * r * 0.3, r * 0.48, z), rz(s * (0.25 + flap * if j == 0 { 1.0 } else { -0.8 })) * ry(s * (-1.25 * rest - 0.2 * j as f32)), |b| b.put(bx([s * len * 0.5 * g.sqrt(), 0.0, 0.0], [len * g.sqrt(), 0.012, 0.15 - 0.03 * j as f32], lighten(pal.belly, 0.5)).r(0.9).pat(Pattern::Veins, pal.accent, 45)));
            } }
        }
        for i in 0..3 { for s in [-1.0f32, 1.0] {
            let ph = p.phase * 2.0 + if (i + (s > 0.0) as usize).is_multiple_of(2) { 0.0 } else { PI };
            let z = r * (0.4 - 0.4 * i as f32);
            b.at(v3(s * r * 0.45, -r * 0.3, z), ry(s * (0.3 - 0.4 * i as f32) + ph.sin() * 0.35 * p.stride) * rz(s * (0.55 - 0.6 * fly + ph.cos().max(0.0) * 0.3 * p.stride)), |b| {
                b.put(bx([s * leg_l * 0.4, 0.0, 0.0], [leg_l * 0.8, 0.028, 0.028], pal.dark).r(0.5));
                b.at(v3(s * leg_l * 0.8, 0.0, 0.0), rz(s * -1.4), |b| b.put(bx([s * leg_l * 0.4, 0.0, 0.0], [leg_l * 0.85, 0.022, 0.022], pal.dark).r(0.5)));
            });
        } }
        b.at(v3(0.0, r * 0.06, r * 0.56 + hs * 0.36), rx(-p.head_pitch + 0.1) * ry(p.head_yaw), |b| {
            b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs, hs * 0.9, hs * 0.8], if pal.glow > 0 { pal.accent } else { pal.dark }).r(0.9)));
            let fb = BodyDef { eyes: d.eyes, ..*d };
            eyes(b, &fb, &Pal { eye: if pal.glow > 0 { pal.eye } else { 0xF6F1E4 }, ..*pal }, &f, hs * 0.04, hs * 0.404, hs * 0.26, hs * 0.2);
            if f.closed == 0 && pal.glow == 0 && !d.glow_eyes { for s in [-1.0f32, 1.0] { b.put(dc([s * hs * 0.26 + f.look.x * hs * 0.05, hs * 0.02, hs * 0.408], hs * 0.09, hs * 0.1, SH_DISC, 0x1D1A24)); } }
            mouth(b, &f, [0.0, -hs * 0.26, hs * 0.404], hs * 0.1, if pal.glow > 0 { 0x2A2228 } else { 0xF6F1E4 });
            // antennae
            let wob = (p.t * 2.3).sin() * 0.15;
            for s in [-1.0f32, 1.0] { b.at(v3(s * hs * 0.2, hs * 0.4, hs * 0.1), rz(-s * (0.35 + wob)) * rx(0.3), |b| {
                let al = hs * if d.horns >= 2 { 0.9 } else { 0.5 };
                b.put(bx([0.0, al * 0.5, 0.0], [0.018, al, 0.018], pal.dark).r(0.5).det());
                if d.horns >= 2 { for k in 0..3 { b.put(bx([0.0, al * (0.5 + 0.2 * k as f32), 0.0], [hs * (0.42 - 0.1 * k as f32), 0.02, 0.02], pal.accent).r(0.5).det()); } } else { b.put(bx([0.0, al, 0.0], [0.04; 3], pal.accent).r(1.0).det()); }
            }); }
        });
    });
}

fn blob(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (hd, g) = (pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let s = 0.55 * g.powf(0.7);
    let (dead, sleep) = (p.a(Anim::Dead), p.a(Anim::Sleep));
    let hop = (p.phase).sin().max(0.0) * p.stride; let sq = (p.phase).cos() * 0.18 * p.stride + p.breath() * 0.04 + 0.2 * sleep + 0.5 * dead - p.strike() * 0.3;
    let (w, h) = (s * (1.0 + sq * 0.6), s * 0.82 * (1.0 - sq));
    b.at(v3(0.0, hop * 0.3, p.strike() * 0.3), Quat::IDENTITY, |b| {
        b.put(pal.skin(bx([0.0, h * 0.5, 0.0], [w, h, w], pal.body).r(0.8).tp(0.82, AX_Y).fl(F_GLOSS)));
        b.put(bx([0.0, h * 0.4, 0.0], [w * 0.62, h * 0.6, w * 0.62], pal.top).r(0.9).em(pal.glow / 2).det());
        b.put(bx([0.0, 0.035, 0.0], [w * 1.12, 0.07, w * 1.12], pal.body).r(0.9));
        for i in 0..4 { let a = i as f32 * 1.7 + 0.5; b.put(bx([a.cos() * w * 0.55, 0.03, a.sin() * w * 0.55], [w * 0.3, 0.06, w * 0.3], pal.body).r(0.95).det()); }
        if d.spikes { for i in 0..5 { let a = i as f32 * TAU / 5.0; b.put(bx([a.cos() * w * 0.22, h + 0.03, a.sin() * w * 0.22], [0.06, 0.14, 0.06], pal.accent).r(0.3).tp(0.1, AX_Y)); } }
        if d.shell { b.put(bx([0.0, h * 0.75, -w * 0.08], [w * 0.9, h * 0.6, w * 0.9], pal.accent).r(0.9).pat(Pattern::Scales, darken(pal.accent, 0.3), 60)); }
        let z = w * 0.5 * 0.94 + 0.004; let es = s * 0.1 * hd.sqrt();
        eyes(b, d, pal, &f, h * 0.58, z, s * 0.17, es);
        blush(b, pal, pal.body, h * 0.42, z - 0.001, s * 0.27, es * 0.8);
        mouth(b, &f, [0.0, h * 0.38, z + 0.012], s * 0.08, pal.dark);
        horns(b, d, pal, s * 0.6, h * 0.98); ears(b, d, pal, p, s * 0.7, h * 0.96);
    });
}

fn ray(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (tl, hd, g) = (pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let dead = p.a(Anim::Dead);
    let sp = 1.6 + 2.5 * p.stride; let glide = (p.t * sp).sin();
    let bw = 0.5; let bl = 0.8; let bh = 0.14 * g.powf(0.5) + 0.06;
    b.at(v3(0.0, 0.3 + glide * 0.06 * (1.0 - dead), 0.0), rx(-0.08 + (p.t * sp).cos() * 0.06) * rz(p.head_yaw * -0.6), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [bw, bh, bl], pal.top).r(0.9).tp(0.55, AX_Z)));
        b.put(bx([0.0, -bh * 0.3, 0.02], [bw * 0.9, bh * 0.6, bl * 0.9], pal.accent).r(0.9).tp(0.55, AX_Z));
        for s in [-1.0f32, 1.0] {
            // three-segment wing: a travelling wave from root to tip
            fn seg(b: &mut Builder, i: u32, s: f32, p: &Pose, sp: f32, pal: &Pal, bl: f32, bh: f32, dead: f32) {
                let a = (p.t * sp - 0.9 * i as f32 - 0.6).sin() * (0.22 + 0.16 * i as f32) * (1.0 - dead) - 0.06;
                let len = 0.34 - 0.05 * i as f32; let ch = bl * (0.8 - 0.24 * i as f32);
                b.at(Vec3::ZERO, rz(s * a), |b| {
                    b.put(pal.skin(bx([s * len * 0.5, 0.0, -0.05 * i as f32], [len * 1.06, bh * (0.6 - 0.15 * i as f32), ch], pal.top).r(0.9).tp(0.7, AX_X).rot(if s < 0.0 { ry(PI) } else { Quat::IDENTITY })));
                    b.put(bx([s * len * 0.5, -bh * 0.12, -0.05 * i as f32], [len, bh * 0.4, ch * 0.9], pal.accent).r(0.9).det());
                    if i < 2 { b.at(v3(s * len, 0.0, 0.0), Quat::IDENTITY, |b| seg(b, i + 1, s, p, sp, pal, bl, bh, dead)); }
                });
            }
            b.at(v3(s * bw * 0.42, 0.0, 0.0), Quat::IDENTITY, |b| seg(b, 0, s, p, sp, pal, bl, bh, dead));
            // head lobes
            b.put(bx([s * bw * 0.3, -0.01, bl * 0.5], [0.09, bh * 0.6, 0.2 * hd], pal.top).r(0.8).tp(0.5, AX_Z));
        }
        b.at(v3(0.0, 0.0, -bl * 0.46), Quat::IDENTITY, |b| tail(b, 0.55 * tl, 0.07, 5, 0.04, (p.t * sp - 2.0).sin() * 0.22, pal.top, pal.accent, pal));
        if d.spikes { b.put(bx([0.0, bh * 0.5, -bl * 0.3], [0.04, 0.16, 0.2], pal.accent).r(0.4).tp(0.2, AX_Y)); }
        // face on the front slope
        b.at(v3(0.0, bh * 0.1, bl * 0.5 * 0.86), rx(-0.5), |b| {
            eyes(b, d, pal, &f, bh * 0.2, 0.03, bw * 0.17, 0.045 * hd.sqrt().max(0.9));
            blush(b, pal, pal.top, bh * 0.0, 0.029, bw * 0.24, 0.03);
            mouth(b, &f, [0.0, -bh * 0.22, 0.034], 0.04, pal.dark);
        });
    });
}

fn crab(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let bw = 0.48 * g.powf(0.7); let bh = 0.2; let bl = 0.34; let leg_l = 0.22 * lg;
    let (dead, sleep) = (p.a(Anim::Dead), p.a(Anim::Sleep)); let strike = p.strike();
    let h = leg_l * 0.75 * (1.0 - 0.7 * sleep) + (p.phase * 2.0).sin() * 0.012 * p.stride;
    b.at(v3(0.0, h + bh * 0.5, 0.0), rz(dead * PI) * rz((p.phase).sin() * 0.05 * p.stride), |b| {
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [bw, bh, bl], pal.body).r(0.8).tp(0.85, AX_Y)));
        b.put(bx([0.0, -bh * 0.25, 0.0], [bw * 0.86, bh * 0.6, bl * 0.86], pal.belly).r(0.8).det());
        if d.shell { b.put(bx([0.0, bh * 0.3, -bl * 0.04], [bw * 0.9, bh * 0.66, bl * 0.9], pal.top).r(0.9).pat(pal.pat, pal.accent, pal.contrast).fl(F_GLOSS)); }
        if d.spikes { for i in 0..4 { b.put(bx([bw * (-0.3 + 0.2 * i as f32), bh * 0.62, -bl * 0.1], [0.05, 0.1, 0.05], pal.accent).r(0.3).tp(0.1, AX_Y)); } }
        for i in 0..3 { for s in [-1.0f32, 1.0] {
            let ph = p.phase * 2.0 + if (i + (s > 0.0) as usize).is_multiple_of(2) { 0.0 } else { PI };
            b.at(v3(s * bw * 0.42, -bh * 0.2, bl * (0.2 - 0.26 * i as f32)), ry(s * (-0.25 + 0.3 * i as f32) + ph.sin() * 0.3 * p.stride) * rz(s * (0.5 + ph.cos().max(0.0) * 0.4 * p.stride - 0.6 * sleep)), |b| {
                b.put(bx([s * leg_l * 0.45, 0.0, 0.0], [leg_l * 0.95, 0.05, 0.05], pal.accent).r(0.5));
                b.at(v3(s * leg_l * 0.9, 0.0, 0.0), rz(s * -1.5), |b| b.put(bx([s * leg_l * 0.45, 0.0, 0.0], [leg_l * 0.95, 0.04, 0.04], pal.accent).r(0.5).tp(0.3, AX_X).rot(if s < 0.0 { ry(PI) } else { Quat::IDENTITY })));
            });
        } }
        // claws: raised when angry, snapping when attacking
        let raise = 0.5 * p.m(Mood::Anger) + 0.6 * strike + 0.5 * p.m(Mood::Joy) + (p.t * 1.3).sin() * 0.04;
        for s in [-1.0f32, 1.0] { b.at(v3(s * bw * 0.44, -bh * 0.05, bl * 0.4), ry(s * -0.5) * rz(s * raise) * rx(-raise * 0.6), |b| {
            b.put(bx([s * 0.07, 0.0, 0.03], [0.16, 0.06, 0.07], pal.accent).r(0.5));
            b.at(v3(s * 0.15, 0.0, 0.06), ry(s * 0.9), |b| {
                let snap = (0.25 + 0.3 * (p.t * 3.0 + s).sin().max(0.0) + strike * 0.5) * (1.0 - sleep);
                let cs = if s > 0.0 { 1.25 } else { 1.0 };
                b.put(bx([0.0, -0.02 * cs, 0.09 * cs], [0.11 * cs, 0.07 * cs, 0.2 * cs], pal.accent).r(0.7).tp(0.4, AX_Z));
                b.at(v3(0.0, 0.03 * cs, 0.02), rx(-snap), |b| b.put(bx([0.0, 0.02 * cs, 0.08 * cs], [0.09 * cs, 0.05 * cs, 0.17 * cs], lighten(pal.accent, 0.2)).r(0.7).tp(0.3, AX_Z)));
            });
        }); }
        // eye stalks
        let es = 0.055 * hd.sqrt().max(0.9);
        if d.eyes > 0 { for s in [-1.0f32, 1.0] { b.at(v3(s * bw * 0.16, bh * 0.4, bl * 0.4), rz(-s * 0.15 + (p.t * 1.7 + s).sin() * 0.08) * rx(0.15 - 0.5 * sleep), |b| {
            b.put(bx([0.0, 0.06, 0.0], [0.03, 0.14, 0.03], pal.body).r(0.5));
            b.put(bx([0.0, 0.15, 0.0], [es * 2.1, es * 2.1, es * 1.7], 0xF6F1E4).r(1.0));
            let (c, e) = if d.glow_eyes { (pal.glow_col, 190) } else { (pal.eye, 0) };
            if f.closed == 0 { b.put(dc([f.look.x * es * 0.2, 0.15, es * 0.86], es * 0.62, es * 0.7, SH_EYE, c).pr(f.look.x, f.look.y, f.lid, f.tilt * s).em(e).fl(F_GLOSS)); } else { b.put(dc([0.0, 0.15, es * 0.86], es * 0.7, es * 0.4, SH_ARC, c).pr(if f.closed == 2 { -1.0 } else { 0.9 }, 0.05, 0.0, 0.0)); }
        }); } }
        blush(b, pal, pal.body, bh * 0.05, bl * 0.5 * 0.94, bw * 0.22, 0.035);
        mouth(b, &f, [0.0, -bh * 0.08, bl * 0.5 * 0.955], 0.04, pal.dark);
    });
}

fn giant(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (lg, hd, g) = (pc(d.leg_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let leg_l = 0.7 * lg; let tw = 0.62 * g.powf(0.7); let th = 1.0; let hs = 0.5 * hd.powf(0.7);
    let (sleep, dead, wor) = (p.a(Anim::Sleep), p.a(Anim::Dead), p.a(Anim::Worship)); let strike = p.strike();
    let sway = (p.phase).sin() * 0.07 * p.stride;
    let sit = sleep.max(wor * 0.7);
    b.at(v3(0.0, leg_l * (1.0 - 0.75 * sit) + (p.phase * 2.0).sin().abs() * 0.04 * p.stride, 0.0), rx(dead * 1.5 + 0.22 + 0.3 * strike + 0.2 * sleep + 0.35 * wor) * rz(sway), |b| {
        let stone = |p: P| pal.skin(p);
        b.put(stone(bx([0.0, th * 0.34, 0.0], [tw * 0.86, th * 0.7, tw * 0.62], pal.body).r(0.5)));
        b.put(stone(bx([0.0, th * 0.78, 0.02], [tw * 1.3, th * 0.52 * (1.0 + 0.02 * p.breath()), tw * 0.8], pal.top).r(0.55)));
        if d.shell { for (x, y, z, s) in [(-0.3f32, 1.02f32, -0.1f32, 0.34f32), (0.26, 1.06, -0.14, 0.4), (0.0, 0.98, -0.3, 0.3)] { b.put(bx([x * tw, y * th, z], [s, s * 0.7, s], pal.body).r(0.4).pat(Pattern::Moss, 0x6F8F5A, 70).rot(ry(x * 3.0) * rz(x))); } }
        if d.spikes { for i in 0..3 { b.put(bx([0.0, th * (1.0 - 0.3 * i as f32), -tw * 0.4], [0.1, 0.16, 0.24], pal.accent).r(0.3).tp(0.1, AX_Z).rot(rx(PI + 0.4))); } }
        // heart-light in the chest when the species glows or has glowing eyes
        if d.glow_eyes || pal.glow > 0 { b.put(dc([0.0, th * 0.8, tw * 0.42 + 0.004], 0.09, 0.09, SH_RUNE, pal.glow_col).pr(0.21, 0.0, 0.0, 0.0).em(220)); }
        for s in [-1.0f32, 1.0] {
            let ph = p.phase + if s > 0.0 { PI } else { 0.0 };
            leg(b, v3(s * tw * 0.3, 0.04, 0.0), leg_l + 0.06, 0.3 * g.sqrt(), ph.sin() * 0.5 * p.stride - 0.22 + sit * -1.3, ph.cos().max(0.0) * 0.6 * p.stride + sit * 1.6, pal.body, pal.dark, 0.0);
            // long heavy arms that nearly drag
            let hit = if s > 0.0 { strike } else { strike * 0.4 };
            b.at_s(v3(s * tw * 0.72, th * 0.9, 0.0), rz(s * (0.12 + 0.9 * wor)) * rx(-ph.sin() * 0.4 * p.stride - 0.18 - hit * 2.1 - 1.9 * wor + 0.3 * sleep), ((leg_l + 0.8) / 1.6).clamp(0.4, 1.0), |b| {
                b.put(stone(bx([0.0, -0.3, 0.0], [0.3, 0.66, 0.3], pal.top).r(0.5)));
                b.at(v3(0.0, -0.6, 0.0), rx(-0.35 - 0.5 * hit), |b| {
                    b.put(stone(bx([0.0, -0.3, 0.0], [0.34, 0.66, 0.34], pal.body).r(0.5).tp(0.8, AX_Y)));
                    b.put(stone(bx([0.0, -0.7, 0.02], [0.42, 0.34, 0.42], pal.top).r(0.55)));
                });
            });
        }
        // small head sunk between the shoulders
        b.at(v3(0.0, th * 1.0, tw * 0.22), rx(-0.22 - p.head_pitch + 0.3 * p.m(Mood::Sorrow) - 0.3 * p.m(Mood::Awe)) * ry(p.head_yaw), |b| {
            b.put(stone(bx([0.0, hs * 0.3, 0.0], [hs, hs * 0.82, hs * 0.9], pal.body).r(0.5)));
            b.put(bx([0.0, hs * 0.56, hs * 0.38], [hs * 0.9, hs * 0.2, hs * 0.3], pal.top).r(0.5).rot(rx(0.2 + 0.2 * f.tilt)));
            eyes(b, d, pal, &f, hs * 0.34, hs * 0.454, hs * 0.22, hs * 0.11);
            b.put(bx([0.0, hs * 0.02 - f.open * 0.03, hs * 0.4], [hs * 0.56, hs * 0.2, hs * 0.26], pal.top).r(0.5));
            horns(b, d, pal, hs, hs * 0.7);
        });
    });
}

fn wisp(b: &mut Builder, d: &BodyDef, pal: &Pal, p: &Pose) {
    let (nk, tl, hd, g) = (pc(d.neck_pct), pc(d.tail_pct), pc(d.head_pct), pc(d.girth_pct));
    let f = face(p); let hs = 0.34 * hd.powf(0.7); let dead = p.a(Anim::Dead); let strike = p.strike();
    let hover = 0.55 + 0.25 * nk + (p.t * 1.7).sin() * 0.06 - 0.3 * p.a(Anim::Sleep);
    let em = if pal.glow > 0 { pal.glow } else { 0 };
    b.at(v3(0.0, hover * (1.0 - dead * 0.8), strike * 0.3), rx(0.1 * p.stride - p.head_pitch * 0.5) * rz((p.t * 1.1).sin() * 0.06), |b| {
        // hooded head
        b.put(pal.skin(bx([0.0, 0.0, 0.0], [hs * 1.1, hs * 1.05, hs], pal.body).r(0.85)));
        b.put(bx([0.0, hs * 0.1, -hs * 0.1], [hs * 1.22, hs * 1.0, hs * 0.95], pal.top).r(0.9).pat(pal.pat, pal.accent, pal.contrast).tp(0.75, AX_Y));
        eyes(b, d, pal, &f, hs * 0.02, hs * 0.504, hs * 0.24, hs * 0.14);
        if f.open > 0.25 { mouth(b, &f, [0.0, -hs * 0.3, hs * 0.504], hs * 0.1, pal.glow_col); }
        horns(b, d, pal, hs, hs * 0.5);
        // ragged body tapering to nothing, drifting behind
        let n = (3.0 + 2.0 * tl) as u32;
        fn seg(b: &mut Builder, i: u32, n: u32, w: f32, len: f32, p: &Pose, pal: &Pal, em: u8) {
            let k = i as f32 / n as f32;
            b.at(if i == 0 { Vec3::ZERO } else { v3(0.0, -len, 0.0) }, rx(0.12 + 0.25 * p.stride + (p.t * 2.2 - i as f32 * 0.8).sin() * 0.16) * rz((p.t * 1.6 - i as f32).cos() * 0.1), |b| {
                let s = w * (1.0 - 0.8 * k);
                b.put(pal.skin(bx([0.0, -len * 0.5, 0.0], [s, len * 1.25, s * 0.8], if i.is_multiple_of(2) { pal.body } else { pal.accent }).r(0.8).em(em / 3)));
                if i + 1 < n { seg(b, i + 1, n, w, len, p, pal, em); }
            });
        }
        b.at(v3(0.0, -hs * 0.4, -hs * 0.05), Quat::IDENTITY, |b| seg(b, 0, n.min(8), hs * 0.95 * g.sqrt(), 0.17, p, pal, em));
        // sleeve-like hands
        for s in [-1.0f32, 1.0] { b.at(v3(s * hs * 0.6, -hs * 0.5, 0.05), rz(s * (0.5 + (p.t * 1.9 + s).sin() * 0.15 + 0.7 * p.m(Mood::Anger))) * rx(-0.3 - strike * 1.4 - 0.8 * p.a(Anim::Worship)), |b| {
            b.put(bx([0.0, -0.1, 0.0], [0.09, 0.24, 0.09], pal.body).r(0.8).tp(1.4, AX_Y).rot(rx(PI)));
            b.put(bx([0.0, -0.23, 0.0], [0.07; 3], pal.glow_col).r(1.0).em(if d.glow_eyes || em > 0 { 160 } else { 0 }).det());
        }); }
        // orbiting motes
        for i in 0..3 { let a = p.t * 1.5 + i as f32 * TAU / 3.0; b.put(bx([a.cos() * hs * 1.1, (a * 1.7).sin() * hs * 0.4 - hs * 0.2, a.sin() * hs * 1.1], [0.045; 3], pal.glow_col).r(1.0).em(200).det()); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn count(d: &BodyDef, pose: &Pose) -> usize { let mut out = Vec::new(); let mut b = Builder::new(&mut out, 4096, Xf::ID, 1.0); let pal = Pal::from_look(&Look::default(), &Props::EMPTY); creature(&mut b, d, &pal, pose); for p in &out { assert!(p.pos.iter().chain(&p.half).chain(&p.quat).all(|v| v.is_finite()), "{d:?}"); assert!(p.half.iter().all(|h| *h >= 0.0)); } out.len() }
    #[test] fn every_plan_builds_in_every_anim_within_budget() {
        for &plan in BodyPlan::ALL { for a in [Anim::Idle, Anim::Walk, Anim::Run, Anim::Swim, Anim::Fly, Anim::Attack, Anim::Eat, Anim::Sleep, Anim::Work, Anim::Talk, Anim::Worship, Anim::Dead, Anim::Sit] { for m in [Mood::Content, Mood::Joy, Mood::Fear, Mood::Anger] {
            let d = BodyDef { plan, horns: 6, ears: 4, wings: true, spikes: true, mane: true, shell: true, glow_eyes: true, eyes: 8, tail_pct: 200, girth_pct: 180, ..BodyDef::default() };
            let mut pose = Pose::still(7, 3.3).with(a).feel(m, 1.0); pose.phase = 1.3;
            let n = count(&d, &pose); assert!((6..=96).contains(&n), "{plan:?} {a:?}: {n} parts");
        } } }
    }
    /// The drawn body must be about as tall as the sim's hit box, for every shipped species (crests, ears, horns and worn things may stick out; the plans `measured` sizes by width are not asked).
    #[test] fn shipped_species_fit_their_hit_box() {
        let reg = &ws_content::content().registry; let mut bad = Vec::new();
        for d in &reg.species { let plain = BodyDef { horns: 0, ears: 0, mane: false, spikes: false, wings: false, veil: 0, heads: 0, hover: 0, carry: Sym::NONE, ..d.body };
            if matches!(plain.plan, BodyPlan::Fish | BodyPlan::Serpent | BodyPlan::Bug | BodyPlan::Ray | BodyPlan::Crab | BodyPlan::Person | BodyPlan::Centipede | BodyPlan::Worm | BodyPlan::Spider | BodyPlan::Swarm | BodyPlan::Jelly | BodyPlan::Mask) { continue; }
            let mut out = Vec::new(); let mut b = Builder::new(&mut out, 4096, Xf::ID, 1.0); creature(&mut b, &plain, &Pal::from_look(&d.look, &d.props), &Pose::still(1, 0.0));
            let top = out.iter().filter(|p| p.flags & 255 == 0 && p.half[0].max(p.half[2]) > 0.03).map(|p| p.pos[1] + p.half[1]).fold(0.0f32, f32::max); let want = sim_height(&plain);
            if (top / want - 1.0).abs() > 0.2 { bad.push(format!("{} {:?}: drawn {top:.2} m, hit box {want:.2} m", d.key, plain.plan)); } }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test] fn extreme_proportions_stay_finite() {
        for &plan in BodyPlan::ALL { for v in [0u8, 1, 255] { let d = BodyDef { plan, leg_pct: v, neck_pct: v, tail_pct: v, head_pct: v, girth_pct: v, horns: v, ears: v, eyes: v, ..BodyDef::default() }; count(&d, &Pose::still(1, 0.0)); let s = dims(&d); assert!(s.is_finite()); } }
    }
}
