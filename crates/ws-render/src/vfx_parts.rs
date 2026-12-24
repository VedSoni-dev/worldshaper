//! Effects made of solid parts, lit and shadowed like everything else: bodies that fall apart and turn into ink scraps,
//! trees that crack, lean and come down in one piece, the pop of a block set in place, shards of a broken one.
//! Their instances are appended to the entity part list each frame.
use crate::entities::{bx, hash, hash01, mix, Builder, PartInst, Shatter, Xf};
use crate::particles::{self as pt, Particles, Pt};
use crate::vfx::{reduce_flashes, reduce_motion, INK};
use glam::{Quat, Vec3};
use ws_types::*;

pub const MAX_DEBRIS: usize = 1536;
const MAX_TREES: usize = 12;
const MAX_POPS: usize = 48;

/// One loose piece. `part.pos` is in world space here.
#[derive(Clone, Copy)]
struct Debris { part: PartInst, vel: Vec3, ang: Vec3, release: f32, life: f32, floor: f32, /** ends as ink scraps (bodies) or just shrinks away (block shards) */ ink: bool }
#[derive(Clone, Copy)]
struct Tree { at: Vec3, dir: Vec3, height: f32, trunk: Look, leaf: Look, t0: f32, ang: f32, vel: f32, bounces: u8, rest: f32, seed: u32, swoosh: bool }
#[derive(Clone, Copy)]
struct Pop { at: Vec3, col: u32, col2: u32, t0: f32 }
/// What the frame's caller should do because of something that happened here.
#[derive(Clone, Copy, Debug, Default)]
pub struct Thud { pub at: Vec3, pub power: f32 }

pub struct Bits { debris: Vec<Debris>, trees: Vec<Tree>, pops: Vec<Pop>, rng: u32, pub thuds: Vec<Thud> }
impl Bits {
    pub fn new() -> Self { Bits { debris: Vec::with_capacity(MAX_DEBRIS), trees: Vec::with_capacity(MAX_TREES), pops: Vec::with_capacity(MAX_POPS), rng: 0xB17_5EED, thuds: Vec::with_capacity(8) } }
    pub fn clear(&mut self) { self.debris.clear(); self.trees.clear(); self.pops.clear(); self.thuds.clear(); }
    pub fn len(&self) -> usize { self.debris.len() + self.trees.len() + self.pops.len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    #[inline] fn rnd(&mut self) -> f32 { self.rng = self.rng.wrapping_add(0x9E37_79B9); (hash(self.rng) >> 8) as f32 / 16_777_216.0 }
    fn dir(&mut self) -> Vec3 { let z = self.rnd() * 2.0 - 1.0; let a = self.rnd() * std::f32::consts::TAU; let r = (1.0 - z * z).max(0.0).sqrt(); Vec3::new(r * a.cos(), z, r * a.sin()) }

    /// A body struck down: every part becomes a loose piece thrown along the blow, tumbling.
    pub fn shatter(&mut self, parts: &[PartInst], run: &Shatter) {
        let centre = run.origin + Vec3::Y * run.tall * 0.5;
        let n = parts.len().max(1);
        // big bodies have hundreds of parts: keep every part while there is room, then every other one
        let step = if self.debris.len() + n > MAX_DEBRIS { 2 } else { 1 };
        for (i, p) in parts.iter().enumerate() {
            if i % step != 0 || self.debris.len() >= MAX_DEBRIS { continue; }
            let pos = Vec3::from(p.pos); let size = Vec3::from(p.half).max_element();
            if size < 0.012 { continue; }
            let out = (pos - centre).normalize_or(Vec3::Y);
            let r = self.dir();
            let speed = 1.6 + 3.2 * run.power + self.rnd() * 1.5;
            let vel = out * speed * 0.7 + run.dir * (1.5 + 4.5 * run.power) * (0.5 + self.rnd() * 0.7) + Vec3::Y * (2.2 + self.rnd() * 2.6) + r * 0.6;
            let ang = self.dir() * (4.0 + self.rnd() * 10.0) * (0.06 / size.max(0.03)).clamp(0.5, 2.0);
            let mut part = *p; part.flags &= !(0xFF << 17);
            let life = 0.55 + self.rnd() * 0.6 + size.min(0.4);
            self.debris.push(Debris { part, vel, ang, release: run.release, life, floor: run.origin.y, ink: true });
        }
    }
    /// Shards of a broken block.
    pub fn shards(&mut self, at: Vec3, col: u32, col2: u32, n: usize, now: f32) {
        for i in 0..n {
            if self.debris.len() >= MAX_DEBRIS { break; }
            let d = self.dir(); let s = 0.07 + self.rnd() * 0.1;
            let c = if i % 3 == 0 { col2 } else { col };
            let q = Quat::from_axis_angle(self.dir(), self.rnd() * 3.0);
            let part = PartInst { pos: (at + d * 0.3).into(), tr: 4096 | (9000 << 16), quat: q.into(), half: [s, s * (0.5 + self.rnd() * 0.5), s * (0.6 + self.rnd() * 0.4)], params: 0, color: crate::entities::rgb(c), color2: crate::entities::rgb(c) & 0xFF_FFFF, flags: 0, light: 0xFF00_00FF };
            let vel = Vec3::new(d.x * 2.2, 2.4 + self.rnd() * 2.2, d.z * 2.2); let ang = self.dir() * (6.0 + self.rnd() * 9.0); let life = 0.5 + self.rnd() * 0.35;
            self.debris.push(Debris { part, vel, ang, release: now, life, floor: at.y - 0.5, ink: false });
        }
    }
    /// A tree comes down: trunk of `height` blocks and its crown, as one piece.
    pub fn topple(&mut self, at: Vec3, dir: Vec3, height: u8, trunk: Look, leaf: Look, now: f32) {
        if self.trees.len() >= MAX_TREES { self.trees.remove(0); }
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
        let seed = hash((at.x * 31.0 + at.z * 17.0) as i32 as u32 ^ height as u32);
        self.trees.push(Tree { at, dir: d, height: (height as f32).clamp(2.0, 40.0), trunk, leaf, t0: now, ang: 0.0, vel: 0.1, bounces: 0, rest: 0.0, seed, swoosh: false });
    }
    /// The pop of a block set in place.
    pub fn pop(&mut self, at: Vec3, col: u32, col2: u32, now: f32) { if self.pops.len() >= MAX_POPS { self.pops.remove(0); } self.pops.push(Pop { at, col, col2, t0: now }); }

    /// Advance everything. `swoosh` is asked for once per falling tree, when it starts to move fast: (base, up * height, dir * height, colour).
    pub fn update(&mut self, now: f32, dt: f32, particles: &mut Particles, swoosh: &mut dyn FnMut(Vec3, Vec3, Vec3, u32)) {
        let dt = dt.min(0.05);
        self.thuds.clear();
        let mut i = 0;
        while i < self.debris.len() {
            let d = &mut self.debris[i];
            if now < d.release { i += 1; continue; }
            let age = now - d.release;
            if age >= d.life {
                let (pos, col, ink, size, floor) = (Vec3::from(d.part.pos), d.part.color, d.ink, Vec3::from(d.part.half).max_element(), d.floor);
                self.debris.swap_remove(i);
                if ink {
                    // the piece comes apart into scraps of ink that flutter down and lie there a moment
                    let c = ((col & 255) << 16) | (col & 0xFF00) | ((col >> 16) & 255);
                    let n = if size > 0.12 { 3 } else if size > 0.04 { 2 } else { 1 };
                    for k in 0..n {
                        let h = hash(i as u32 * 7 + k + (age * 1000.0) as u32);
                        let v = Vec3::new(hash01(h) - 0.5, 0.4 + hash01(h ^ 3), hash01(h ^ 5) - 0.5) * 1.6;
                        particles.spawn(Pt { pos, vel: v, life: 0.9 + hash01(h ^ 9) * 0.9, size: (size * 0.6).clamp(0.025, 0.09), size_end: 0.02, rot: hash01(h ^ 11) * 6.28, spin: (hash01(h ^ 13) - 0.5) * 14.0, col: mix(c, INK, 0.85), col_end: INK, alpha: 0.95,
                            shape: pt::CHIP, flags: pt::FLUTTER | pt::STICK, seed: (h & 255) as u8, gravity: 2.6, drag: 2.2, floor: floor + 0.02, ..Pt::default() });
                    }
                }
                continue;
            }
            d.vel.y -= 17.0 * dt;
            let mut pos = Vec3::from(d.part.pos) + d.vel * dt;
            let r = Vec3::from(d.part.half).min_element().max(0.02);
            if pos.y - r < d.floor { pos.y = d.floor + r; if d.vel.y < -1.0 { d.vel.y = -d.vel.y * 0.36; } else { d.vel.y = 0.0; } d.vel.x *= 0.72; d.vel.z *= 0.72; d.ang *= 0.6; }
            d.part.pos = pos.into();
            let w = d.ang.length();
            if w > 1e-3 { let q = (Quat::from_axis_angle(d.ang / w, w * dt) * Quat::from_array(d.part.quat)).normalize(); d.part.quat = q.into(); }
            i += 1;
        }
        // trees: a shudder as the last fibres go, then an ever faster fall about the foot, a bounce, and rest
        let mut t = 0;
        while t < self.trees.len() {
            let tr = &mut self.trees[t];
            let age = now - tr.t0;
            const CRACK: f32 = 0.32;
            if age > CRACK && tr.rest == 0.0 {
                let g = 2.6 * 9.8 * 1.5 / tr.height.max(3.0);
                tr.vel += g * (tr.ang + 0.06).sin() * dt; tr.ang += tr.vel * dt;
                if tr.vel > 1.1 && !tr.swoosh { tr.swoosh = true; swoosh(tr.at, Vec3::Y * tr.height, tr.dir * tr.height, tr.leaf.base); }
                let lie = 1.5;
                if tr.ang >= lie {
                    tr.ang = lie;
                    let hit = tr.vel;
                    if tr.bounces < 2 && hit > 0.5 { tr.vel = -hit * 0.2; tr.bounces += 1; } else { tr.vel = 0.0; tr.rest = now; }
                    if tr.bounces == 1 && hit > 0.5 {
                        // the crash: dust all along the trunk, the crown bursts into leaves
                        let (at, dir, h) = (tr.at, tr.dir, tr.height);
                        self.thuds.push(Thud { at: at + dir * h * 0.6, power: (0.25 + h * 0.05).min(0.9) });
                        for k in 0..(h as usize).min(14) { particles.fx_str(at + dir * (k as f32 + 0.5) + Vec3::Y * 0.3, "dust", 0xB8A98C, 6); }
                        let crown = at + dir * h + Vec3::Y * 0.8;
                        for k in 0..5 { let o = Vec3::new(hash01(tr.seed ^ k) - 0.5, hash01(tr.seed ^ (k + 9)) * 0.6, hash01(tr.seed ^ (k + 17)) - 0.5) * 3.0; particles.fx_str(crown + o, "leaves", tr.leaf.base, 14); }
                        particles.fx_str(at + Vec3::Y * 0.4, "crumble", tr.trunk.base, 10);
                    }
                }
            }
            if age < CRACK + 0.4 && (now * 30.0) as u32 % 4 == 0 { particles.fx_str(tr.at + Vec3::Y * 0.3, "crumble", tr.trunk.accent, 2); }
            if tr.rest == 0.0 && tr.vel > 0.3 && (now * 60.0) as u32 % 3 == 0 { let crown = tr.at + Quat::from_axis_angle(Vec3::Y.cross(tr.dir).normalize_or(Vec3::X), tr.ang) * (Vec3::Y * tr.height); particles.fx_str(crown, "leaves", tr.leaf.base, 2); }
            if tr.rest > 0.0 && now - tr.rest > 1.1 { self.trees.remove(t); continue; }
            t += 1;
        }
        self.pops.retain(|p| now - p.t0 < 0.2);
    }

    /// Append this frame's parts, relative to the camera.
    pub fn build(&mut self, out: &mut Vec<PartInst>, cap: usize, cam: Vec3, now: f32) {
        let soft = reduce_flashes(); let calm = reduce_motion();
        let ink = crate::entities::rgb(INK);
        for d in &self.debris {
            if out.len() >= cap { break; }
            let mut p = d.part;
            let mut pos = Vec3::from(p.pos);
            if now < d.release {
                // hit-stop: the whole body hangs there, white, shaking
                if !calm { pos += Vec3::new((now * 97.0).sin(), 0.0, (now * 83.0).cos()) * 0.015; }
                p.flags |= (if soft { 90 } else { 255 }) << 17;
            } else {
                let k = (now - d.release) / d.life;
                if d.ink {
                    // paint drains to ink as it tumbles
                    let t = ((k - 0.3) / 0.55).clamp(0.0, 1.0);
                    p.color = mix_packed(p.color, ink, t); p.color2 = (mix_packed(p.color2, ink, t) & 0xFF_FFFF) | (p.color2 & 0xFF00_0000);
                }
                let s = 1.0 - ((k - 0.82) / 0.18).clamp(0.0, 1.0) * 0.6;
                p.half = (Vec3::from(p.half) * s).into();
            }
            p.pos = (pos - cam).into();
            out.push(p);
        }
        for tr in &self.trees {
            if out.len() + 24 >= cap { break; }
            let age = now - tr.t0;
            // shudder before it goes
            let shake = if age < 0.32 && !calm { (age * 70.0).sin() * 0.018 * (1.0 - age / 0.32) + 0.02 * (age / 0.32) } else { 0.0 };
            let ang = tr.ang + shake;
            let axis = Vec3::Y.cross(tr.dir).normalize_or(Vec3::X);
            // at rest the wood sinks away so the drops the sim leaves can be seen
            let gone = if tr.rest > 0.0 { ((now - tr.rest - 0.5) / 0.6).clamp(0.0, 1.0) } else { 0.0 };
            let mut b = Builder::new(out, cap, Xf::new(Quat::from_axis_angle(axis, ang), tr.at - cam), 1.0 - gone * 0.9);
            b.fade = (255.0 * (1.0 - gone)) as u8;
            let h = tr.height;
            // trunk in lengths of two blocks, each a touch off true, so it reads as hewn wood, not a pole
            let n = ((h / 2.0).ceil() as usize).clamp(1, 12); let seg = h / n as f32;
            for k in 0..n {
                let j = hash01(tr.seed ^ (k as u32 * 13)) - 0.5;
                let wdt = 0.9 - 0.25 * (k as f32 / n as f32);
                b.put(bx([j * 0.06, (k as f32 + 0.5) * seg, -j * 0.05], [wdt, seg * 1.02, wdt], crate::entities::darken(mix(tr.trunk.base, tr.trunk.accent, 0.6), 0.12)).r(0.12).pat(tr.trunk.pattern, tr.trunk.accent, tr.trunk.contrast));
            }
            // the cut end, pale
            b.put(bx([0.0, 0.03, 0.0], [0.8, 0.06, 0.8], crate::entities::lighten(tr.trunk.base, 0.55)).r(0.2));
            // crown: a few big soft boxes
            let cr = (h * 0.32).clamp(1.4, 4.0);
            let blobs = [(0.0, 0.0, 0.0, 1.0), (0.55, -0.25, 0.2, 0.72), (-0.5, -0.2, -0.3, 0.74), (0.15, 0.45, -0.35, 0.66), (-0.2, -0.45, 0.5, 0.6), (0.1, 0.25, 0.55, 0.56)];
            for (k, (x, y, z, s)) in blobs.iter().enumerate() {
                let c = if k % 2 == 0 { tr.leaf.base } else { mix(tr.leaf.base, tr.leaf.accent, 0.6) };
                let sz = cr * 2.0 * s;
                b.put(bx([x * cr, h + y * cr + cr * 0.2, z * cr], [sz, sz * 0.82, sz], c).r(0.35).pat(tr.leaf.pattern, tr.leaf.accent, tr.leaf.contrast));
            }
        }
        for p in &self.pops {
            if out.len() + 2 >= cap { break; }
            // a new block arrives squashed wide and springs up to size
            let k = ((now - p.t0) / 0.2).clamp(0.0, 1.0);
            let spring = if calm { 0.0 } else { (1.0 - k).powi(2) * (k * 9.5).cos() };
            let (sy, sxz) = (1.0 - 0.26 * spring, 1.0 + 0.17 * spring);
            let fade = ((1.0 - k) * 1.6).min(1.0);
            let mut b = Builder::new(out, cap, Xf::new(Quat::IDENTITY, p.at - Vec3::Y * 0.5 - cam), 1.0);
            b.fade = (fade * 255.0) as u8;
            b.put(bx([0.0, 0.5 * sy, 0.0], [1.012 * sxz, 1.012 * sy, 1.012 * sxz], p.col).r(0.06).c2(p.col2));
        }
    }
}
impl Default for Bits { fn default() -> Self { Self::new() } }

/// Blend two colours in the part shader's byte order.
fn mix_packed(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t) as u32).min(255) << s };
    f(0) | f(8) | f(16) | (a & 0xFF00_0000)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(at: Vec3) -> PartInst { PartInst { pos: at.into(), tr: 4096, quat: [0.0, 0.0, 0.0, 1.0], half: [0.1, 0.2, 0.1], params: 0, color: 0xFF80_4020, color2: 0, flags: 0, light: 0xFF00_00FF } }
    #[test] fn a_broken_body_tumbles_lands_and_turns_to_scraps() {
        let mut b = Bits::new(); let mut p = Particles::new();
        let parts: Vec<PartInst> = (0..40).map(|i| part(Vec3::new(0.0, 0.2 + i as f32 * 0.04, 0.0))).collect();
        b.shatter(&parts, &Shatter { start: 0, len: 40, origin: Vec3::ZERO, dir: Vec3::X, power: 0.8, release: 0.1, tall: 1.6 });
        assert_eq!(b.debris.len(), 40);
        let mut out = Vec::with_capacity(4096); let cap = (b.debris.capacity(), out.capacity());
        // held still through the hit-stop
        b.update(0.05, 0.016, &mut p, &mut |_, _, _, _| {}); out.clear(); b.build(&mut out, 4096, Vec3::ZERO, 0.05);
        assert!(out.iter().all(|q| Vec3::from(q.pos).length() < 2.0)); assert!(out[0].flags >> 17 & 255 == 255);
        let mut t = 0.1; let mut far = 0.0f32;
        while t < 3.0 { b.update(t, 1.0 / 60.0, &mut p, &mut |_, _, _, _| {}); out.clear(); b.build(&mut out, 4096, Vec3::ZERO, t);
            for q in &out { let v = Vec3::from(q.pos); assert!(v.is_finite() && v.y > -0.05, "fell through the floor: {v:?}"); far = far.max(v.x); assert!(Quat::from_array(q.quat).is_normalized()); }
            t += 1.0 / 60.0; }
        assert!(far > 1.0, "the blow did not carry the pieces: {far}");
        assert_eq!(b.debris.len(), 0); assert!(p.len() > 20, "no scraps: {}", p.len());
        assert_eq!((b.debris.capacity(), out.capacity()), cap);
    }
    #[test] fn a_tree_cracks_falls_bounces_and_is_cleared() {
        let mut b = Bits::new(); let mut p = Particles::new(); let mut out = Vec::with_capacity(4096);
        b.topple(Vec3::new(5.0, 64.0, 5.0), Vec3::new(1.0, 0.3, 0.0), 7, Look::default(), Look::default(), 0.0);
        let (mut swooshes, mut thuds, mut t, mut top_at_crack, mut lay) = (0, 0, 0.0f32, 0.0, false);
        while t < 8.0 && !b.trees.is_empty() {
            b.update(t, 1.0 / 60.0, &mut p, &mut |_, _, _, _| swooshes += 1); thuds += b.thuds.len();
            if b.trees.is_empty() { break; }
            out.clear(); b.build(&mut out, 4096, Vec3::ZERO, t); assert!(out.len() >= 8);
            if t < 0.25 { top_at_crack = b.trees[0].ang; }
            if b.trees[0].ang >= 1.49 { lay = true; }
            t += 1.0 / 60.0; }
        assert!(top_at_crack < 0.01, "moved before it cracked"); assert!(lay, "never came down");
        assert!((1.0..5.0).contains(&t), "took {t} s"); assert_eq!(swooshes, 1); assert_eq!(thuds, 1); assert!(p.len() > 0);
    }
    #[test] fn pops_and_shards_end() {
        let mut b = Bits::new(); let mut p = Particles::new(); let mut out = Vec::with_capacity(256);
        b.pop(Vec3::splat(0.5), 0x808080, 0x606060, 0.0); b.shards(Vec3::splat(0.5), 0x808080, 0x606060, 8, 0.0);
        b.build(&mut out, 256, Vec3::ZERO, 0.02); assert_eq!(out.len(), 9);
        let mut t = 0.0; while t < 2.0 { b.update(t, 1.0 / 60.0, &mut p, &mut |_, _, _, _| {}); t += 1.0 / 60.0; }
        assert!(b.is_empty());
    }
}
