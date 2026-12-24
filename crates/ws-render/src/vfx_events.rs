//! `RenderEvent` -> drawn effects: blows, weapon strokes, telegraphs, falling trees, the small pleasures of the world
//! (a block set down, a door, a chest, a pot on the fire) and the ripple of a new law. Spells are in `spellfx.rs`.
use crate::entities::{darken, hash, lighten, mix, yaw_forward, Entities};
use crate::particles::{self as pt, Particles, Pt};
use crate::vfx::*;
use crate::vfx_swing::{self as sw, Swing};
use crate::{FrameCtx, FrameInput};
use glam::Vec3;
use ws_types::*;

const WARN: u32 = 0xC8402E;

#[derive(Clone, Copy)]
struct Later { t: f32, at: Vec3, key: &'static str, col: u32, n: u8 }
#[derive(Clone, Copy)]
struct Ripple { at: Vec3, color: u32, t0: f32, prev: f32 }
pub struct EventState {
    ripple: Option<Ripple>, dig_pulse: f32, dig_seed: u8, later: [Later; 24], n_later: usize,
    pub(crate) cam: Vec3, pub(crate) basis: (Vec3, Vec3, Vec3), pub(crate) third_person: bool, pub(crate) player: Vec3, pub(crate) player_yaw: f32,
    /// Counters for the statistics line and tests.
    pub impacts: u32, pub slashes: u32, pub telegraphs: u32,
}
impl Default for EventState {
    fn default() -> Self { EventState { ripple: None, dig_pulse: 0.0, dig_seed: 1, later: [Later { t: 0.0, at: Vec3::ZERO, key: "", col: 0, n: 0 }; 24], n_later: 0, cam: Vec3::ZERO, basis: (Vec3::NEG_Z, Vec3::X, Vec3::Y), third_person: false, player: Vec3::ZERO, player_yaw: 0.0, impacts: 0, slashes: 0, telegraphs: 0 } }
}

/// Paint for each kind of hurt: (body of the stroke, its second tone).
pub fn damage_tones(kind: DamageKind) -> (u32, u32) {
    match kind {
        DamageKind::Blunt | DamageKind::Fall => (0xF4EEDC, 0xC9B28A), DamageKind::Pierce => (0xF7F4EC, 0x9FB0BF), DamageKind::Fire => (0xF2A03A, 0xD9472B), DamageKind::Cold => (0xDDF2FA, 0x6FA9D6),
        DamageKind::Shock => (0xFFF3A6, 0x7FB8FF), DamageKind::Poison => (0xB7D56A, 0x5E3B7A), DamageKind::Magic => (0xD9BEF7, 0x6A4FC4), DamageKind::Drown => (0xBFE0EE, 0x4F8FB0), DamageKind::Hunger => (0xE8E0C8, 0x8A7F66),
    }
}
/// The colour a weapon leaves in the air: its material, lifted towards the light.
pub fn stroke_tones(reg: &Registry, material: Sym, weapon: Sym) -> (u32, u32) {
    let look = reg.item(material).map(|d| d.look).or_else(|| reg.block_by_key(material).map(|d| d.look)).or_else(|| reg.item(weapon).map(|d| d.look));
    match look { Some(l) => (lighten(l.base, 0.4), lighten(l.base, 0.82)), None => (0xF4EEDC, 0xFFFFFF) }
}

impl Vfx {
    fn later(&mut self, t: f32, at: Vec3, key: &'static str, col: u32, n: u8) { let e = &mut self.ev; if e.n_later < e.later.len() { e.later[e.n_later] = Later { t, at, key, col, n }; e.n_later += 1; } }

    /// Everything but `Fx` particles and speech, which their own modules take.
    pub fn event(&mut self, e: &RenderEvent, now: f32, reg: &Registry, ents: &mut Entities, parts: &mut Particles) {
        match e {
            RenderEvent::Impact { at, dir, power, kind, who, by, kill } => self.impact_event(*at, *dir, *power, *kind, *who, *by, *kill, now, ents, parts),
            RenderEvent::Slash { by, weapon, material, step } => {
                self.ev.slashes += 1;
                let class = sw::class_of(reg, *weapon, *by != EntityId::PLAYER && reg.item(*weapon).is_none());
                ents.swing(*by, class, *step, now);
                let first = *by == EntityId::PLAYER && !self.ev.third_person;
                self.blow(*by, class, *step, stroke_tones(reg, *material, *weapon), first, now, ents.body(*by));
            }
            RenderEvent::Telegraph { by, mv, at, dir, r, len, ticks, color } => { ents.pop(*by, -0.7); self.telegraph(mv.as_str(), *at, *dir, *r, *len, *ticks, *color, now); }
            RenderEvent::Spell { by, spell, form, verb, from, to, stage, power, color } => self.spell(*by, *spell, *form, *verb, *from, *to, *stage, *power, *color, now, reg, ents, parts),
            RenderEvent::Title { text, sub, style } => self.title.set(text, sub, style.as_str(), now),
            RenderEvent::Topple { at, dir, height, trunk, leaf } => {
                let look = |k: Sym, d: u32| reg.block_by_key(k).map(|b| b.look).unwrap_or(Look { base: d, accent: darken(d, 0.25), ..Look::default() });
                self.bits.topple(*at, *dir, *height, look(*trunk, 0x8A6A46), look(*leaf, 0x5E8F4A), now);
                // the crack: splinters jump from the cut and a short ink line snaps across it
                let side = perp(Vec3::Y);
                self.add(Fx::ribbon(*at - side * 0.7 + Vec3::Y * 0.35, *at + side * 0.7 + Vec3::Y * 0.5, 0.02, 0.06).col(INK, PAPER).life(0.3).head(0.15).tail(0.5, 1.0).at(now));
                self.add(Fx::burst(*at + Vec3::Y * 0.4, 0.7, 9.0).col(PAPER, INK).life(0.12).at(now));
                parts.fx_str(*at + Vec3::Y * 0.4, "splinter", look(*trunk, 0x8A6A46).base, 12);
            }
            RenderEvent::Ripple { at, color } => {
                let c = if color & 0xFF_FFFF != 0 { *color } else { 0xE8C56A };
                self.ev.ripple = Some(Ripple { at: *at, color: c, t0: now, prev: 0.0 });
                // where the law is born: the mark opens under it and the ink is thrown outward
                self.add(Fx::ground(D_SPLAT, *at, 3.2).col(INK, c).life(7.0).head(0.04).fade(0.55).alpha(0.7).p(0, 0.9).p(1, 0.6).at(now));
                self.add(Fx::burst(*at + Vec3::Y * 1.2, 3.0, 17.0).col(INK, c).life(0.22).at(now));
                for k in 0..3 { self.add(Fx::ground(D_WAVE, *at, 7.0 + 4.0 * k as f32).col(INK, c).life(0.55 + 0.1 * k as f32).grow(0.1, 1.0).fade(0.5).p(0, 0.16).p(1, 1.0).at(now + 0.07 * k as f32)); }
            }
            _ => {}
        }
    }

    /// Small pleasures that arrive as plain `Fx` keys. Particles for the same key are spawned by the caller as before.
    pub fn fx_key(&mut self, at: Vec3, key: &str, color: u32, n: u8, now: f32, _ents: &mut Entities, parts: &mut Particles) {
        let col = if color & 0xFF_FFFF != 0 { color } else { 0xA89F8C };
        if key.starts_with("place") {
            // the block arrives squashed and springs to size; a ring of dust skips out from under it
            self.bits.pop(at, col, darken(col, 0.2), now);
            self.add(Fx::ground(D_WAVE, at - Vec3::Y * 0.45, 1.25).col(lighten(col, 0.6), PAPER).life(0.22).grow(0.5, 1.0).fade(0.4).p(0, 0.2).alpha(0.8).at(now));
            parts.fx_str(at - Vec3::Y * 0.45, "dust", lighten(col, 0.3), 5);
        } else if key.starts_with("crumble") || key.starts_with("break") || key.starts_with("dig_") {
            // it bursts: shards with weight, an ink pop, chips by the particle recipe
            self.bits.shards(at, col, darken(col, 0.25), (4 + n as usize / 4).min(9), now);
            self.add(Fx::burst(at, 0.75, 8.0).col(INK, lighten(col, 0.5)).life(0.1).at(now));
            self.add(Fx::ring(at, self.ev.basis.1 * 0.2, self.ev.basis.2 * 0.2, 0.1).col(PAPER, lighten(col, 0.5)).life(0.16).alpha(0.65).grow(1.0, 3.0).fade(0.3).at(now));
        } else if key.contains("door") || key == "open" || key == "close" {
            // a door swings: the quarter circle a draughtsman draws for it, inked on the floor for a moment
            let away = Vec3::new(at.x - self.ev.player.x, 0.0, at.z - self.ev.player.z).normalize_or(Vec3::Z);
            let side = Vec3::new(-away.z, 0.0, away.x);
            let hinge = at - side * 0.5 - Vec3::Y * 0.42;
            let closing = key == "close" || key.contains("close");
            let (a0, a1) = if closing { (std::f32::consts::FRAC_PI_2, 0.0) } else { (0.0, std::f32::consts::FRAC_PI_2) };
            self.add(Fx::arc(hinge, side * 0.98, away * 0.98, a0, a1, 0.09).col(INK, PAPER).life(0.55).head(0.3).tail(0.5, 1.0).fade(0.5).alpha(0.85).at(now));
            self.add(Fx::ribbon(hinge, hinge + if closing { side } else { away } * 0.98, 0.012, 0.03).col(INK, PAPER).life(0.4).head(0.2).tail(0.6, 1.0).at(now + 0.14));
            parts.fx_str(hinge + Vec3::Y * 0.1, "dust", 0xD8CDB4, 3);
        } else if key.contains("chest") || key.contains("crate") {
            // a chest breathes out: warm light rises from the lid, a few glints, a ring of gold on the rim
            let gold = 0xF6D28A;
            self.add(Fx::ring(at + Vec3::Y * 0.52, Vec3::X * 0.42, Vec3::Z * 0.42, 0.22).col(gold, 0xFFF4D2).life(0.6).grow(0.7, 1.6).fade(0.3).alpha(0.9).fl(ADD).at(now));
            for k in 0..4 { let a = k as f32 * 1.7 + self.rnd(); let o = Vec3::new(a.cos(), 0.0, a.sin()) * 0.22;
                self.add(Fx::curve(P_WAVE, at + o + Vec3::Y * 0.5, at + o * 1.8 + Vec3::Y * (1.3 + 0.2 * k as f32), Vec3::ZERO, 0.1, 1.2, 0.035).col(gold, 0xFFF8E2).life(0.9 + 0.1 * k as f32).head(0.55).tail(0.35, 1.0).fl(ADD).at(now + 0.05 * k as f32)); }
            for _ in 0..6 { let d = self.dir(); parts.spawn(Pt { pos: at + Vec3::Y * 0.5 + d * 0.15, vel: Vec3::new(d.x * 0.4, 0.7 + d.y.abs() * 0.6, d.z * 0.4), life: 0.9, size: 0.06, size_end: 0.02, col: 0xFFF0C0, col_end: gold, shape: pt::GLINT, flags: pt::ADD, gravity: -0.4, drag: 0.9, ..Pt::default() }); }
        } else if key.contains("cook") || (key == "steam" && n <= 8) {
            // steam: three brushed curls that climb and thin
            for k in 0..3 { let o = Vec3::new((k as f32 - 1.0) * 0.14, 0.0, (self.rnd() - 0.5) * 0.2); let rise = 1.1 + 0.25 * self.rnd();
                self.add(Fx::curve(P_WAVE, at + o + Vec3::Y * 0.2, at + o * 1.6 + Vec3::Y * rise, Vec3::ZERO, 0.12, 1.6, 0.045).col(0xF4F1EA, 0xFFFFFF).life(1.3 + 0.2 * k as f32).head(0.6).tail(0.3, 1.0).fade(0.4).alpha(0.7).at(now + 0.12 * k as f32)); }
        } else if key == "hearts" || key.contains("nuzzle") || key.contains("tame") {
            // a nuzzle: two glad little brackets either side of the head
            let (r, u) = (self.ev.basis.1, self.ev.basis.2);
            for s in [-1.0f32, 1.0] { self.add(Fx::arc(at + r * s * 0.32 + u * 0.1, r * s * 0.22, u * 0.22, -0.7, 0.7, 0.3).col(0xF0707E, 0xFFD6DA).life(0.5).head(0.3).tail(0.5, 1.0).at(now + 0.05)); }
            parts.fx_str(at + Vec3::Y * 0.15, "glow_motes", 0xFFD6DA, 2);
        } else if key == "explode" || key.contains("blast") {
            self.blast(at, 1.0, 0xF2A03A, 0xD9472B, now, parts);
        } else if key == "splash" {
            for k in 0..2 { self.add(Fx::ground(D_WAVE, at, 0.9 + 0.5 * k as f32).col(0xEAF6FA, 0xFFFFFF).life(0.5 + 0.15 * k as f32).grow(0.2, 1.0).fade(0.4).p(0, 0.14).alpha(0.75).at(now + 0.08 * k as f32)); }
        } else if key == "pickup" {
            self.add(Fx::arc(at, self.ev.basis.1 * 0.22, self.ev.basis.2 * 0.22, -2.4, 0.8, 0.35).col(PAPER, 0xFFFFFF).life(0.24).head(0.5).tail(0.4, 1.0).vel(Vec3::Y * 1.2).at(now));
        } else if key == "levelup" || key == "stars" {
            self.add(Fx::burst(at + Vec3::Y * 0.3, 0.9, 12.0).col(0xF4D26A, 0xFFF6D0).life(0.22).at(now));
        }
    }

    /// A burst with weight: ink star, a wave across the ground, a scorch, a shove of the camera.
    pub(crate) fn blast(&mut self, at: Vec3, power: f32, c1: u32, c2: u32, now: f32, parts: &mut Particles) {
        self.add(Fx::burst(at + Vec3::Y * 0.4, 1.2 + 2.2 * power, 15.0).col(INK, c1).life(0.2).at(now));
        self.add(Fx::burst(at + Vec3::Y * 0.4, 0.8 + 1.4 * power, 11.0).col(c1, PAPER).life(0.14).at(now + 0.03));
        self.add(Fx::ground(D_WAVE, at, 2.0 + 4.0 * power).col(INK, c2).life(0.5).grow(0.15, 1.0).fade(0.5).p(0, 0.2).p(1, 1.0).at(now));
        self.add(Fx::ground(D_SPLAT, at, 1.2 + 1.8 * power).col(INK, c2).life(8.0).head(0.02).fade(0.6).alpha(0.75).p(0, 1.2).p(1, 0.5).at(now));
        parts.fx_str(at + Vec3::Y * 0.3, "ink", 0, 14);
        let d = (self.ev.cam - at).length();
        let k = power / (1.0 + d * 0.12);
        self.impact.kick((self.ev.cam - at).normalize_or(Vec3::Y), k, self.ev.basis);
        if power >= 0.7 && d < 30.0 { self.impact.frames(now, 2, at + Vec3::Y * 0.6, Vec3::Y, 2.5 + 2.0 * power, c1, now); }
    }

    #[allow(clippy::too_many_arguments)]
    fn impact_event(&mut self, at: Vec3, dir: Vec3, power: u8, kind: DamageKind, who: EntityId, by: EntityId, kill: bool, now: f32, ents: &mut Entities, _parts: &mut Particles) {
        self.ev.impacts += 1;
        let p = (power as f32 / 100.0).clamp(0.0, 1.0);
        let dir = dir.normalize_or(Vec3::X);
        let (calm, soft) = (reduce_motion(), reduce_flashes());
        let big = power >= 70 || (kill && power >= 45);
        let near = at.distance(self.ev.cam);
        // hit-stop: 40 to 90 ms for the heavy ones, a single held frame for the middling
        let stop = if calm { 0.0 } else if big { 0.045 + 0.045 * ((p - 0.7) / 0.3).clamp(0.0, 1.0) } else if power >= 40 { 0.03 } else { 0.0 };
        let body = ents.body(who);
        ents.hit(who, by, dir, p, stop, kill, now);
        if soft || calm { ents.pop(who, -0.8 * p); }
        let (c1, c2) = damage_tones(kind);
        // at arm's length a star of the usual size would be the whole view; reduced flashes make it small and thin
        let room = (near / 3.5).clamp(0.4, 1.0) * if soft { 0.55 } else { 1.0 }; let strength = if soft { 0.55 } else { 1.0 };
        let release = now + stop;
        let feet = body.map(|b| b.0).unwrap_or(at - Vec3::Y * 0.9);
        let tall = body.map(|b| b.2).unwrap_or(1.2);
        // contact: a small hard star, held through the freeze
        self.add(Fx::burst(at, (0.22 + 0.5 * p) * room, 8.0 + 6.0 * p).col(INK, c1).life(0.09 + stop).grow(0.8, 1.0).at(now));
        // release: the blow goes through. Star, a line of force, things thrown.
        self.add(Fx::burst(at, (0.5 + 1.5 * p) * room, 10.0 + 9.0 * p).alpha(strength).col(c1, PAPER).life(0.13 + 0.1 * p).at(release));
        self.add(Fx::ribbon(at - dir * (0.2 + 0.5 * p), at + dir * (0.9 + 2.6 * p), 0.015, 0.05 + 0.1 * p).col(c1, PAPER).life(0.2 + 0.08 * p).head(0.3).tail(0.3, 1.0).at(release));
        if power >= 25 {
            let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
            for s in [-1.0f32, 1.0] { self.add(Fx::ribbon(at + side * s * 0.18 - dir * 0.1, at + side * s * (0.35 + 0.3 * p) + dir * (0.6 + 1.5 * p) + Vec3::Y * 0.2 * s, 0.01, 0.025 + 0.03 * p).col(INK, c1).life(0.18).head(0.35).tail(0.35, 1.0).at(release + 0.012)); }
        }
        let key: &'static str = match kind { DamageKind::Blunt | DamageKind::Fall => "chips", DamageKind::Pierce => "spark", DamageKind::Fire => "ember", DamageKind::Cold => "frost", DamageKind::Shock => "shock", DamageKind::Poison => "poison", DamageKind::Magic => "stars", _ => "dust" };
        self.later(release, at, key, if matches!(kind, DamageKind::Blunt | DamageKind::Fall) { c2 } else { 0 }, (6.0 + 20.0 * p) as u8);
        if power >= 30 { self.later(release, at, "ink", 0, (3.0 + 12.0 * p) as u8); }
        if power >= 40 {
            // the ground answers: a brushed ring races out from under the victim, and the place is marked
            self.add(Fx::ground(D_WAVE, feet, 0.9 + 2.6 * p).col(INK, c2).life(0.32 + 0.22 * p).grow(0.2, 1.0).fade(0.5).p(0, 0.2).p(1, 1.0).at(release));
            self.later(release, feet + Vec3::Y * 0.1, "dust", 0, (4.0 + 8.0 * p) as u8);
        }
        if power >= 55 || kill { self.add(Fx::ground(D_SPLAT, feet, 0.45 + 1.0 * p + if kill { 0.3 } else { 0.0 }).col(INK, c2).life(if kill { 9.0 } else { 5.0 }).head(0.03).fade(0.6).alpha(0.7).p(0, 0.9).p(1, 0.35).at(release)); }
        if kill {
            // the last blow: a second, wider star in ink, and a ring standing in the air where the body was
            let (r, u) = (self.ev.basis.1, self.ev.basis.2);
            self.add(Fx::burst(at, (1.1 + 1.6 * p) * room, 19.0).alpha(strength).col(INK, c1).life(0.22).at(release + 0.02));
            self.add(Fx::ring(feet + Vec3::Y * tall * 0.5, r * tall * 0.5 * room, u * tall * 0.5 * room, 0.09).col(PAPER, c1).life(0.28).grow(0.6, 1.9).fade(0.35).at(release));
        }
        // the camera takes it too, less with distance
        let k = p * if who == EntityId::PLAYER { 1.0 } else if by == EntityId::PLAYER { 0.75 } else { 0.5 } / (1.0 + near * 0.1);
        if power >= 25 { self.impact.kick(if who == EntityId::PLAYER { dir } else { dir * 0.6 + self.ev.basis.0 * 0.4 }, k, self.ev.basis); }
        // the ink frame: the last one to three frames of the freeze, close blows only
        if big && near < 28.0 {
            let n = if power >= 93 || (kill && power >= 80) { 3 } else if power >= 80 || kill { 2 } else { 1 };
            let start = (release - n as f32 / 60.0).max(now);
            self.impact.frames(start, n, at, dir, (tall * 1.15 + 0.9).max(1.8), if matches!(kind, DamageKind::Blunt | DamageKind::Pierce | DamageKind::Fall) { 0 } else { c2 }, now);
        }
    }

    /// The stroke a blow leaves in the air. `body` = feet, yaw and height of the attacker (third person and everyone else).
    pub(crate) fn blow(&mut self, by: EntityId, class: u8, step: u8, tones: (u32, u32), first_person: bool, now: f32, body: Option<(Vec3, f32, f32)>) {
        let s: Swing = *sw::swing(class, step);
        let strike = s.dur * (s.hit - s.wind);
        let t0 = now + s.dur * s.wind;
        let life = strike * 2.9 + 0.07; let head = strike / life;
        let finisher = step % 3 == 2;
        // attacker's frame: x = weapon side, y = up, z = ahead
        let (x, y, z, c, r, flags, follow, ground) = if first_person {
            let r = 1.0 * (s.radius / 1.35).clamp(0.75, 1.35);
            (Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.1, -0.5, 0.5), r, CAM, 0u32, self.ev.player + yaw_forward(self.ev.player_yaw) * 1.7)
        } else {
            let Some((feet, yaw, tall)) = body else { return };
            let k = (tall / 1.6).clamp(0.35, 3.5);
            let fwd = yaw_forward(yaw);
            (Vec3::new(-yaw.cos(), 0.0, -yaw.sin()), Vec3::Y, fwd, Vec3::Y * tall * 0.66 + fwd * 0.15 * k, s.radius * k, 0u8, by.0, feet + fwd * s.radius * k * 0.85)
        };
        let to = |v: Vec3| x * v.x + y * v.y + z * v.z;
        let (pu, pv) = sw::plane(&s);
        let (u, v) = (to(pu) * r, to(pv) * r);
        let (c1, c2) = tones;
        let mk = |f: Fx| { let mut f = f; f.flags |= flags; f.follow = follow; f };
        match s.kind {
            sw::THRUST => {
                let d = to(Vec3::new(0.0, s.roll * 0.35, 1.0).normalize());
                let (a, b) = (c + d * r * 0.25, c + d * r);
                self.add(mk(Fx::ribbon(a, b, 0.018 * r, 0.075 * r).col(c1, c2).life(life).head(head).tail(head * 0.6, 1.0).at(t0)));
                let side = to(Vec3::X);
                for sgn in [-1.0f32, 1.0] { self.add(mk(Fx::ribbon(a + side * sgn * 0.1 * r + d * r * 0.15, b + side * sgn * 0.16 * r - d * r * 0.1, 0.006 * r, 0.014 * r).col(INK, c2).life(life * 0.8).head(head).tail(head * 0.5, 1.0).at(t0 + 0.01))); }
                self.add(mk(Fx::ring(b, side * 0.26 * r, to(Vec3::Y) * 0.26 * r, 0.3).col(c2, PAPER).life(0.17).grow(0.3, 1.0).fade(0.4).at(t0 + strike * 0.75)));
            }
            sw::JAWS => {
                // two crescents closing on the bite
                let centre = c + to(Vec3::Z) * r * 0.85; let rj = r * 0.5;
                for sgn in [-1.0f32, 1.0] { self.add(mk(Fx::arc(centre, to(Vec3::Z) * rj, to(Vec3::Y) * rj * sgn, 2.3, 0.25, 0.42).col(c2, PAPER).life(life).head(head).tail(head * 0.8, 1.0).at(t0))); }
                self.add(mk(Fx::burst(centre + to(Vec3::Z) * rj * 0.9, 0.3 * r, 7.0).col(INK, c2).life(0.1).at(t0 + strike)));
            }
            sw::CLAWS => {
                for (i, k) in [0.78f32, 0.94, 1.1].iter().enumerate() {
                    self.add(mk(Fx::arc(c, u * *k, v * *k, s.a0, s.a1, s.width * 0.3 / k).col(c1, c2).life(life).head(head).tail(head * 0.75, 1.0).at(t0 + 0.012 * i as f32)));
                }
            }
            _ => {
                self.add(mk(Fx::arc(c, u, v, s.a0, s.a1, s.width).col(c1, c2).life(life).head(head).tail(head * 0.72, 1.0).fade(0.55).at(t0)));
                // the edge itself: a thin bright line leading the paint
                self.add(mk(Fx::arc(c, u * 1.0, v * 1.0, s.a0, s.a1, s.width * 0.18).col(c2, 0xFFFFFF).life(life * 0.7).head(head * 1.2).tail(head * 0.9, 1.0).at(t0)));
                if finisher {
                    // the finisher leaves an after-image in ink, a size larger
                    self.add(mk(Fx::arc(c, u * 1.1, v * 1.1, s.a0, s.a1, s.width * 0.5).col(INK, c1).life(life * 1.25).head(head).tail(head * 1.1, 1.0).fade(0.5).alpha(0.8).at(t0 + 0.016)));
                }
            }
        }
        if s.kind == sw::SLAM {
            // it comes down on the ground: a ring, a mark, dust, and the camera feels it
            let tc = t0 + strike;
            self.add(Fx::ground(D_WAVE, ground, 2.2).col(INK, c1).life(0.36).grow(0.2, 1.0).fade(0.5).p(0, 0.2).p(1, 1.0).at(tc));
            self.add(Fx::ground(D_SPLAT, ground, 0.9).col(INK, darken(c1, 0.4)).life(5.0).head(0.03).fade(0.6).alpha(0.65).p(0, 1.3).at(tc));
            self.later(tc, ground + Vec3::Y * 0.1, "dust", 0, 12);
            self.later(tc, ground + Vec3::Y * 0.1, "chips", 0, 8);
        }
    }

    /// A move is coming: its shape floods the ground over `ticks`, the rim inked first.
    #[allow(clippy::too_many_arguments)]
    fn telegraph(&mut self, mv: &str, at: Vec3, dir: Vec3, r: f32, len: f32, ticks: u16, color: u32, now: f32) {
        self.ev.telegraphs += 1;
        let secs = (ticks as f32 / TPS as f32).max(0.1);
        let col = if color & 0xFF_FFFF != 0 { color } else { WARN };
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
        let side = Vec3::new(-d.z, 0.0, d.x);
        let r = r.max(0.5); let len = len.max(r);
        let life = secs + 0.14; let head = secs / life;
        let base = |f: Fx| f.col(col, mix(col, PAPER, 0.55)).life(life).head(head).fade(0.93).alpha(0.9).at(now);
        let is = |names: &[&str]| names.iter().any(|n| mv.contains(n));
        if is(&["charge", "trail", "beam", "volley", "dash", "line"]) {
            let w = if mv.contains("beam") { r.min(0.8) } else { r };
            // mark axes: x runs along the lane, z across it (z cross x must point up)
            self.add(base(Fx::mark(D_LANE, at + d * len * 0.5, d * len * 0.5, side * w, 2.0)));
        } else if is(&["sweep", "grab", "roar", "breath", "cone", "bite"]) {
            let half = (r / len).atan().clamp(0.25, 1.45);
            self.add(base(Fx::mark(D_CONE, at, d * len, side * len, 2.0).p(0, half)));
        } else if is(&["spin", "shockwave", "ring", "shield", "enrage"]) {
            let inner = if mv.contains("shockwave") { 0.72 } else if mv.contains("spin") { 0.35 } else { 0.8 };
            self.add(base(Fx::ground(D_DISC, at, r).p(0, inner)));
        } else {
            // slam, leap, summon, burrow, blink and anything unknown: a disc where it will land
            self.add(base(Fx::ground(D_DISC, at, r)));
            if is(&["summon", "blink", "burrow"]) { self.add(Fx::ground(D_SIGIL, at, r * 0.8).p(0, if mv.contains("summon") { 6.0 } else { 7.0 }).p(1, 2.0).p(2, (hash(ticks as u32) % 20) as f32).col(INK, col).life(life).head(head * 0.9).fade(0.9).spin(0.4).at(now)); }
        }
        // the moment it lands the mark snaps outward
        if !is(&["shield", "enrage"]) { self.add(Fx::ground(D_WAVE, at, r.max(1.0) * 1.15).col(INK, col).life(0.24).grow(0.7, 1.0).fade(0.35).alpha(0.7).p(0, (0.22 / r.max(1.0)).clamp(0.025, 0.14)).p(1, 1.0).at(now + secs)); }
    }

    /// Once a frame, after the entities are built: take what they queued, run timers, and write the instances.
    pub fn frame(&mut self, f: &FrameInput, ctx: &FrameCtx, reg: &Registry, ents: &mut Entities, parts: &mut Particles) {
        let now = ctx.time; let cam = ctx.cam.pos; let basis = ctx.cam.basis();
        let pv = &f.snap.player;
        self.ev.cam = cam; self.ev.basis = basis; self.ev.third_person = ctx.cam.third_person;
        self.ev.player = pv.prev.lerp(pv.pos, f.alpha); self.ev.player_yaw = ctx.cam.yaw;
        // bodies struck down, the player's own blows, dig strokes that landed
        for run in &ents.shatter_runs { let (a, b) = (run.start as usize, (run.start + run.len) as usize); if b <= ents.shattered.len() { self.bits.shatter(&ents.shattered[a..b], run); } }
        for i in 0..ents.swings.len() {
            let s = ents.swings[i];
            let tones = match reg.item(s.held.key) { Some(d) if s.held.kind == ThingKind::Item => (lighten(d.look.base, 0.4), lighten(d.look.base, 0.82)), _ => (0xF4EEDC, 0xFFFFFF) };
            self.blow(s.by, s.class, s.step, tones, s.first_person, now, ents.body(s.by));
        }
        for i in 0..ents.dig_hits.len() {
            let at = ents.dig_hits[i];
            self.ev.dig_pulse = 1.0;
            parts.fx_str(at, "chips", 0, 3);
            let n = (cam - at).normalize_or(Vec3::Y);
            let (a, b) = (perp(n), n.cross(perp(n)));
            for k in 0..4 { let ang = k as f32 * 1.57 + self.rnd() * 1.2; let d = a * ang.cos() + b * ang.sin(); let l = 0.3 + 0.2 * self.rnd(); self.add(Fx::ribbon(at + d * 0.1 + n * 0.03, at + d * l + n * 0.03, 0.008, 0.025).col(PAPER, 0xFFFFFF).life(0.14).head(0.4).tail(0.4, 1.0).at(now)); }
            if !reduce_motion() { self.impact.kick(-n, 0.1, basis); }
        }
        ents.drained();
        // particles that were waiting for the end of a freeze
        let mut i = 0;
        while i < self.ev.n_later { let l = self.ev.later[i]; if now >= l.t { parts.fx_str(l.at, l.key, l.col, l.n); self.ev.n_later -= 1; self.ev.later[i] = self.ev.later[self.ev.n_later]; } else { i += 1; } }
        // a new law crosses the land at 70 m/s and each living thing it reaches answers in turn
        let mut ring = None;
        if let Some(mut rp) = self.ev.ripple {
            let age = now - rp.t0; let r = 4.0 + age * 70.0;
            if age > 4.0 { self.ev.ripple = None; } else {
                let mut budget = 10;
                for e in &f.snap.ents {
                    if budget == 0 { break; }
                    let d = Vec3::new(e.pos.x - rp.at.x, 0.0, e.pos.z - rp.at.z).length();
                    if d > rp.prev && d <= r && matches!(e.kind, EntKind::Creature | EntKind::Villager) {
                        budget -= 1;
                        ents.pop(e.id, 1.0);
                        self.add(Fx::ground(D_WAVE, e.pos, 0.9 * e.scale.max(0.5)).col(rp.color, PAPER).life(0.4).grow(0.3, 1.0).fade(0.4).p(0, 0.24).alpha(0.85).at(now));
                        parts.fx_str(e.pos + Vec3::Y * 0.6 * e.scale.max(0.5), "glow_motes", rp.color, 3);
                    }
                }
                let pd = Vec3::new(self.ev.player.x - rp.at.x, 0.0, self.ev.player.z - rp.at.z).length();
                if pd > rp.prev && pd <= r { ents.pop(EntityId::PLAYER, 1.0); self.impact.shake(0.25); }
                rp.prev = r; self.ev.ripple = Some(rp);
                ring = Some((rp.at, r, rp.color, (1.0 - age / 4.0).clamp(0.0, 1.0)));
            }
        }
        self.spells_frame(now, f, ents, parts);
        // parts with weight
        let mut swoosh = [(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0u32); 4]; let mut n_sw = 0;
        self.bits.update(now, ctx.dt, parts, &mut |a, u, v, c| { if n_sw < 4 { swoosh[n_sw] = (a, u, v, c); n_sw += 1; } });
        for &(a, u, v, c) in &swoosh[..n_sw] { self.add(Fx::arc(a, u, v, 0.35, 1.5, 0.1).col(lighten(c, 0.5), PAPER).life(0.55).head(0.7).tail(0.45, 1.0).fade(0.4).alpha(0.8).at(now)); }
        for i in 0..self.bits.thuds.len() { let t = self.bits.thuds[i]; let d = t.at.distance(cam); self.impact.shake(t.power / (1.0 + d * 0.08));
            self.add(Fx::ground(D_WAVE, t.at, 3.5).col(INK, 0xC9B28A).life(0.4).grow(0.2, 1.0).fade(0.5).p(0, 0.16).p(1, 1.0).at(now)); }
        // feet of whatever the strokes ride on
        let mut ids = [0u32; 16]; let n = self.wanted(&mut ids);
        for i in 0..16 { if i < n { match ents.body(EntityId(ids[i])) { Some((p, _, _)) => self.set_anchor(i, ids[i], p), None => self.set_anchor(i, 0, Vec3::ZERO) } } else { self.set_anchor(i, 0, Vec3::ZERO); } }
        self.impact.update(now, ctx.dt, basis);
        self.build(now, cam, basis);
        // marks that are not pooled: the law's ring and the cracks under the pick
        if let Some((at, r, col, k)) = ring { if self.decals.len() < MAX_DECALS {
            let a = at - cam;
            self.decals.push(VfxInst { a: [a.x, a.y, a.z, 90.0], b: [r, 0.0, 0.0, 0.0], c: [0.0, 0.0, r, 1.0], p: [(3.5 / r).clamp(0.01, 0.5), 1.0, 0.0, 0.0], q: [0.0, (1.0 - k) * 0.7, 0.0, 0.0],
                col: [(INK >> 16) as u8, (INK >> 8) as u8, INK as u8, (k * 230.0) as u8], col2: [(col >> 16) as u8, (col >> 8) as u8, col as u8, 255], k: [D_WAVE, 0, 77, 0], pad: 0 });
        } }
        self.ev.dig_pulse = (self.ev.dig_pulse - ctx.dt * 5.0).max(0.0);
        if let (Some((bp, _)), true) = (pv.target, pv.dig > 0.0 && self.decals.len() < MAX_DECALS) {
            let a = Vec3::new(bp.x as f32 + 0.5, bp.y as f32 + 0.5, bp.z as f32 + 0.5) - cam;
            let seed = (hash(bp.x as u32 ^ (bp.y as u32).wrapping_mul(31) ^ (bp.z as u32).wrapping_mul(977)) & 255) as u8;
            self.ev.dig_seed = seed;
            self.decals.push(VfxInst { a: [a.x, a.y, a.z, 0.506], b: [0.506, 0.0, 0.0, 0.0], c: [0.0, 0.0, 0.506, pv.dig.clamp(0.0, 1.0)], p: [self.ev.dig_pulse, 0.0, 0.0, 0.0], q: [0.0; 4],
                col: [(INK >> 16) as u8, (INK >> 8) as u8, INK as u8, 225], col2: [0xF2, 0xEC, 0xDC, 255], k: [D_CRACK, 0, seed, 0], pad: 0 });
        }
    }
}
