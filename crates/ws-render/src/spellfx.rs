//! The drawing language of spells. A spell is Form + Verb + Subject, and each part is seen:
//! the **verb** is how the strokes move (Raise climbs, Steal hooks inward, Bind loops and tightens, Unbind breaks a ring),
//! the **subject** is what they are made of (fire, frost, water, spark, leaf, rot, stone, light, shadow, air, arcane, mind),
//! the **form** is where and how large (at the hand, round the caster, thrown, a ring, a curtain, rain, the whole sky).
//! The sigil that inks itself at the charge writes all three, so no two of the spells look alike. Power 100 bends the sky.
use crate::entities::{darken, hash, hash01, lighten, mix, Entities};
use crate::particles::{self as pt, Particles, Pt};
use crate::vfx::*;
use crate::FrameInput;
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Matter { Fire, Frost, Water, Spark, Leaf, Rot, Stone, Light, Shadow, Air, Arcane, Mind }
pub const MATTERS: [Matter; 12] = [Matter::Fire, Matter::Frost, Matter::Water, Matter::Spark, Matter::Leaf, Matter::Rot, Matter::Stone, Matter::Light, Matter::Shadow, Matter::Air, Matter::Arcane, Matter::Mind];
/// What a subject is made of when it is drawn.
pub fn matter_of(p: Option<Prop>) -> Matter {
    use Prop::*;
    match p {
        Some(Heat | Fuel | Flammable | Explosive | Meltable) => Matter::Fire,
        Some(Cold | Freezable | Slick) => Matter::Frost,
        Some(Wet | Fluid | Thirsty | Swimming | Buoyant | Porous) => Matter::Water,
        Some(Charged | Conductive | Speed) => Matter::Spark,
        Some(Alive | Growth | Fertile | Spread | Healing | Breeds | Edible | Sunfed | Climbable) => Matter::Leaf,
        Some(Toxic | Corrosive | Decay | Hunger | Aging | Sticky) => Matter::Rot,
        Some(Hard | Solid | Mass | Armor | Strength | Brittle | Loose | Sharp | Size | Burrow) => Matter::Stone,
        Some(Glow | Senses | Value) => Matter::Light,
        Some(Opaque | Nocturnal | Stealth | Dread) => Matter::Shadow,
        Some(Levity | Flying | Jump | Bouncy) => Matter::Air,
        Some(Magic | Sacred | Charm) | None => Matter::Arcane,
        Some(Aggressive | Fearful | Social | Curious | Tameable | Smart | Loud) => Matter::Mind,
    }
}
/// How a material is painted.
#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    /// Its own two tones, used when the spell brings no colour, and always for the second tone.
    pub c1: u32, pub c2: u32,
    /// Particle recipes: what drifts while it gathers, what flies when it lands.
    pub mote: &'static str, pub hit: &'static str,
    /// How a thrown one travels: path, sideways reach in metres, turns.
    pub path: u8, pub amp: f32, pub freq: f32,
    /// What it leaves on the ground: spikes of the splat (0 = round pool), how much of the second tone, how long in seconds (0 = nothing).
    pub spike: f32, pub two: f32, pub stay: f32,
    /// Drawn as light rather than paint.
    pub light: bool,
    /// Stroke width, 1 = ordinary.
    pub heavy: f32,
}
pub fn stuff(m: Matter) -> Stuff {
    let s = |c1, c2, mote, hit, path, amp, freq, spike, two, stay, light, heavy| Stuff { c1, c2, mote, hit, path, amp, freq, spike, two, stay, light, heavy };
    match m {
        Matter::Fire => s(0xF2A03A, 0xD9472B, "ember", "flame", P_WAVE, 0.25, 2.5, 1.5, 0.5, 9.0, false, 1.1),
        Matter::Frost => s(0xDDF2FA, 0x6FA9D6, "frost", "frost", P_LINE, 0.0, 1.0, 2.2, 0.7, 10.0, false, 0.9),
        Matter::Water => s(0x9CCBEA, 0x3F7FA8, "tears", "splash", P_WAVE, 0.35, 1.5, 0.1, 0.6, 8.0, false, 1.0),
        Matter::Spark => s(0xFFF3A6, 0x7FB8FF, "shock", "shock", P_ZIG, 0.4, 7.0, 1.8, 0.3, 4.0, true, 0.7),
        Matter::Leaf => s(0x9BCB6B, 0x4E7F3A, "leaves", "petals", P_HELIX, 0.3, 1.5, 0.5, 0.8, 12.0, false, 1.0),
        Matter::Rot => s(0xB7D56A, 0x5E3B7A, "poison", "poison", P_WAVE, 0.3, 3.5, 0.7, 0.9, 12.0, false, 1.1),
        Matter::Stone => s(0xCFC7B4, 0x7F786A, "dust", "chips", P_LINE, 0.0, 1.0, 2.6, 0.2, 12.0, false, 1.45),
        Matter::Light => s(0xFFF0B8, 0xF4D26A, "glow_motes", "stars", P_LINE, 0.0, 1.0, 0.0, 0.0, 0.0, true, 0.75),
        Matter::Shadow => s(0x3A3550, 0x14121A, "smoke", "ink", P_WAVE, 0.45, 1.2, 1.0, 0.0, 10.0, false, 1.3),
        Matter::Air => s(0xEEF4F2, 0xB7CFD6, "steam", "dust", P_HELIX, 0.55, 2.5, 0.0, 0.0, 0.0, false, 0.6),
        Matter::Arcane => s(0xD9BEF7, 0x6A4FC4, "glow_motes", "stars", P_HELIX, 0.2, 3.0, 0.9, 0.7, 7.0, false, 1.0),
        Matter::Mind => s(0xF7B8C4, 0xC8507A, "hearts", "stars", P_WAVE, 0.3, 2.0, 0.0, 0.0, 0.0, false, 0.85),
    }
}

#[derive(Clone, Copy)]
struct Cast { by: u32, form: SpellForm, verb: SpellVerb, subj: u8, mat: Matter, c1: u32, c2: u32, from: Vec3, to: Vec3, power: u8, seed: u32 }
#[derive(Clone, Copy)]
struct Bolt { cast: Cast, t0: f32, dur: f32, seed: u8, next: f32 }
#[derive(Clone, Copy)]
struct Pend { t: f32, cast: Cast }
#[derive(Clone, Copy)]
struct Rain { at: Vec3, r: f32, until: f32, next: f32, cast: Cast }
pub struct SpellState {
    /// Who began charging when: a release soon after finds its sigil already drawn.
    charges: [(u32, f32); 8], bolts: [Option<Bolt>; 16], pend: [Option<Pend>; 16], rain: [Option<Rain>; 4],
    pub(crate) day: bool, first_person: bool,
    /// Stages seen, for the statistics line and tests.
    pub seen: u32,
}
impl Default for SpellState { fn default() -> Self { SpellState { charges: [(0, -9.0); 8], bolts: [None; 16], pend: [None; 16], rain: [None; 4], day: true, first_person: true, seen: 0 } } }

/// Two orthogonal unit vectors facing `n`.
fn facing(n: Vec3) -> (Vec3, Vec3) { let u = perp(n); (u, n.cross(u)) }
fn ring_at(k: usize, n: usize, phase: f32) -> Vec3 { let a = k as f32 / n as f32 * TAU + phase; Vec3::new(a.cos(), 0.0, a.sin()) }

impl Vfx {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spell(&mut self, by: EntityId, spell: Sym, form: SpellForm, verb: SpellVerb, from: Vec3, to: Vec3, stage: SpellStage, power: u8, color: u32, now: f32, reg: &Registry, ents: &mut Entities, parts: &mut Particles) {
        self.spells.seen += 1;
        let def = reg.spell(spell);
        let subject = def.and_then(|d| d.subject);
        let mat = matter_of(subject);
        let st = stuff(mat);
        let seed = hash(spell.as_str().bytes().fold(0x811C_9DC5u32, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193)));
        let c1 = if color & 0xFF_FFFF != 0 { color } else { st.c1 };
        let subj = subject.map(|p| p as u8).unwrap_or((seed % 61) as u8);
        let cast = Cast { by: by.0, form, verb, subj, mat, c1, c2: st.c2, from, to, power: power.max(def.map(|d| d.power).unwrap_or(0)).max(10), seed };
        match stage {
            SpellStage::Charge => { self.note_charge(by.0, now); self.spell_charge(&cast, now, if cast.power >= 65 { 0.7 } else { 0.4 }, parts); ents.pop(by, -0.5); }
            SpellStage::Release => {
                // cast in one breath: the sigil is dashed off as it is let go
                if !self.charged(by.0, now) { self.spell_charge(&cast, now, 0.16, parts); }
                self.spell_release(&cast, now, parts); ents.pop(by, 0.9);
            }
            SpellStage::Travel => self.spell_travel(&cast, now),
            SpellStage::Impact => {
                // if its bolt is still in the air, the landing waits for it
                let arrive = self.spells.bolts.iter().flatten().filter(|b| b.cast.by == by.0 && b.cast.to.distance_squared(to) < 9.0 && b.t0 + b.dur > now).map(|b| b.t0 + b.dur).fold(now, f32::max);
                if arrive > now + 0.01 { if let Some(slot) = self.spells.pend.iter_mut().find(|p| p.is_none()) { *slot = Some(Pend { t: arrive, cast }); return; } }
                self.spell_impact(&cast, now, parts);
            }
            SpellStage::Fizzle => self.spell_fizzle(&cast, now, parts),
        }
    }
    fn note_charge(&mut self, by: u32, now: f32) { let c = &mut self.spells.charges; let i = c.iter().position(|x| x.0 == by).unwrap_or_else(|| { let mut o = 0; for k in 0..c.len() { if c[k].1 < c[o].1 { o = k; } } o }); c[i] = (by, now); }
    fn charged(&self, by: u32, now: f32) -> bool { self.spells.charges.iter().any(|c| c.0 == by && now - c.1 < 1.6) }

    /// Where the sigil is drawn for this form: centre, the two radius vectors, on the ground or in the air.
    fn sigil_place(&self, c: &Cast) -> (Vec3, Vec3, Vec3, bool) {
        let d = (c.to - c.from).normalize_or(self.ev.basis.0);
        let flat = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::Z);
        let mine = c.by == EntityId::PLAYER.0 && self.spells.first_person;
        match c.form {
            SpellForm::Touch => { let (u, v) = facing(d); let r = if mine { 0.3 } else { 0.34 }; (c.from + d * if mine { 1.0 } else { 0.5 }, u * r, v * r, false) }
            SpellForm::Bolt => { let (u, v) = facing(d); let r = if mine { 0.42 } else { 0.55 }; (c.from + d * if mine { 1.25 } else { 0.75 }, u * r, v * r, false) }
            SpellForm::Self_ => (c.from - Vec3::Y * if mine { 1.5 } else { 0.0 }, Vec3::X * 1.25, Vec3::Z * 1.25, true),
            SpellForm::Burst => (c.from - Vec3::Y * if mine { 1.5 } else { 0.0 }, Vec3::X * 1.8, Vec3::Z * 1.8, true),
            SpellForm::Aura => (c.to, Vec3::X * 2.6, Vec3::Z * 2.6, true),
            SpellForm::Wall => (c.to, flat * 1.5, Vec3::new(-flat.z, 0.0, flat.x) * 1.5, true),
            SpellForm::Rain => (c.to + Vec3::Y * 7.5, Vec3::X * 2.8, Vec3::Z * 2.8, false),
            SpellForm::Kind => (c.from + d * 2.0 + Vec3::Y * 2.4, Vec3::X * 1.1, Vec3::Y * 1.1, false),
        }
    }

    /// Charge: the sigil inks itself where the spell will leave from, and its matter gathers.
    fn spell_charge(&mut self, c: &Cast, now: f32, secs: f32, parts: &mut Particles) {
        let st = stuff(c.mat);
        let (at, u, v, ground) = self.sigil_place(c);
        let line = if st.light || c.mat == Matter::Shadow { if c.mat == Matter::Shadow { INK } else { c.c1 } } else { mix(INK, c.c1, 0.25) };
        let life = secs + 0.75;
        let spin = (hash01(c.seed ^ 3) - 0.5) * 1.2;
        let base = if ground { Fx::mark(D_SIGIL, at, u, v, 1.6) } else { Fx::sigil(at, u, v, 0, 0, 0) };
        self.add(base.p(0, c.verb as u8 as f32).p(1, c.form as u8 as f32).p(2, c.subj as f32).col(line, c.c1).life(life).head(-(secs / life)).fade(0.82).spin(spin).seed(c.seed).at(now));
        // matter is drawn in toward it
        let r = u.length();
        let n = if secs > 0.3 { 10 } else { 4 };
        for k in 0..n {
            let d = self.dir();
            let pos = at + d * r * (1.3 + self.rnd());
            parts.spawn(Pt { pos, vel: d.cross(Vec3::Y) * 1.2, life: secs.max(0.25) + 0.1 * k as f32 * 0.3, size: 0.05, size_end: 0.02, col: c.c1, col_end: c.c2, shape: if st.light { pt::GLINT } else { pt::DISC }, flags: if st.light { pt::ADD } else { 0 }, aim: at, pull: 14.0, drag: 1.5, ..Pt::default() });
        }
        if secs > 0.3 { parts.fx_str(at, st.mote, c.c1, 4); }
    }

    /// Release: the sigil snaps, and the verb is written large once at the caster.
    fn spell_release(&mut self, c: &Cast, now: f32, parts: &mut Particles) {
        let st = stuff(c.mat);
        let (at, u, v, ground) = self.sigil_place(c);
        let r = u.length();
        // the ring of the sigil jumps outward as it lets go
        if ground { self.add(Fx::ground(D_WAVE, at, r * 1.7).col(mix(INK, c.c1, 0.3), c.c1).life(0.3).grow(0.55, 1.0).fade(0.4).p(0, 0.12).p(1, 1.0).at(now)); }
        else { self.add(Fx::ring(at, u, v, 0.1).col(c.c1, lighten(c.c1, 0.6)).life(0.24).grow(1.0, 1.9).fade(0.35).at(now)); }
        self.add(Fx::burst(at, r * 0.9, 9.0).col(c.c1, PAPER).life(0.12).at(now));
        parts.fx_str(at, st.mote, c.c1, 6);
        // forms that act at the caster show the verb here; thrown and far ones show it where they land
        if matches!(c.form, SpellForm::Self_ | SpellForm::Burst) {
            let k = c.power as f32 / 100.0;
            self.verb_strokes(c, c.from - Vec3::Y * if c.by == EntityId::PLAYER.0 && self.spells.first_person { 1.5 } else { 0.0 }, Vec3::Y, 1.0 + k, now + 0.04, parts);
        } else {
            // a first flick of the verb from the hand toward the target
            let d = (c.to - c.from).normalize_or(self.ev.basis.0);
            self.add(Fx::ribbon(at, at + d * (0.8 + r), 0.02 * st.heavy, 0.07 * st.heavy).col(c.c1, lighten(c.c1, 0.6)).life(0.2).head(0.4).tail(0.4, 1.0).at(now));
        }
    }

    /// Travel: a thrown spell crosses the air in its material's manner and leaves its stroke behind.
    fn spell_travel(&mut self, c: &Cast, now: f32) {
        let st = stuff(c.mat);
        let dist = c.from.distance(c.to);
        if dist < 0.5 { return; }
        let dur = (dist / 46.0).clamp(0.09, 0.5);
        let seed = ((c.seed >> 8) & 0xFF).max(1) as u8;
        let k = c.power as f32 / 100.0;
        let amp = st.amp * (0.6 + 0.8 * k) * (dist / 12.0).clamp(0.4, 1.4);
        let life = dur + 0.28;
        let w = (0.05 + 0.07 * k) * st.heavy;
        let mut f = Fx::curve(st.path, c.from, c.to, Vec3::ZERO, amp, st.freq * (dist / 10.0).clamp(0.6, 2.5), w).col(c.c1, lighten(c.c1, 0.65)).life(life).head(-(dur / life)).tail(dur * 0.45 / life, 1.0).fade(0.7).at(now);
        f.seed = seed; f.p[3] = 16.0; if st.light { f.flags |= ADD; }
        self.add(f);
        // the verb rides along: a second, thinner line that behaves as the verb does
        let (p2, a2, f2) = match c.verb { SpellVerb::Turn | SpellVerb::Bind => (P_HELIX, 0.35 + amp, 4.0), SpellVerb::Unbind | SpellVerb::Swap => (P_ZIG, 0.25 + amp, 5.0), SpellVerb::Raise | SpellVerb::Send => (P_BEZ, 0.0, 0.0), SpellVerb::Lower | SpellVerb::Steal => (P_BEZ, 0.0, 0.0), _ => (P_WAVE, 0.2 + amp * 0.5, 3.0) };
        let lift = match c.verb { SpellVerb::Raise | SpellVerb::Send => dist * 0.22, SpellVerb::Lower | SpellVerb::Steal => -dist * 0.1, _ => 0.0 };
        let (a, b) = if c.verb == SpellVerb::Steal { (c.to, c.from) } else { (c.from, c.to) };
        let mut g = Fx::curve(p2, a, b, (c.from + c.to) * 0.5 + Vec3::Y * lift, a2, f2, w * 0.4).col(mix(INK, c.c2, 0.5), c.c1).life(life * 0.9).head(-(dur / life)).tail(dur * 0.5 / life, 1.0).at(now + 0.02);
        g.seed = seed.wrapping_add(41).max(1); g.p[3] = 16.0;
        self.add(g);
        if let Some(slot) = self.spells.bolts.iter_mut().find(|b| b.is_none()) { *slot = Some(Bolt { cast: *c, t0: now, dur, seed, next: now }); }
    }

    /// Impact: the verb written in the subject's matter, sized by the form; then what it leaves behind.
    fn spell_impact(&mut self, c: &Cast, now: f32, parts: &mut Particles) {
        let st = stuff(c.mat);
        let k = c.power as f32 / 100.0;
        let legend = c.power >= 100;
        let d = (c.to - c.from).normalize_or(self.ev.basis.0);
        let flat = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::Z);
        let side = Vec3::new(-flat.z, 0.0, flat.x);
        let at = c.to;
        let size = match c.form { SpellForm::Touch => 0.7, SpellForm::Self_ => 1.1, SpellForm::Bolt => 1.0, SpellForm::Burst => 1.9, SpellForm::Aura => 1.6, SpellForm::Rain => 1.2, SpellForm::Wall => 1.2, SpellForm::Kind => 2.6 } * (0.7 + 0.8 * k);
        match c.form {
            SpellForm::Touch | SpellForm::Bolt => {
                self.add(Fx::burst(at, 0.5 * size + 0.3, 9.0 + 6.0 * k).col(mix(INK, c.c2, 0.3), c.c1).life(0.14).at(now));
                self.verb_strokes(c, at, d, size, now, parts);
            }
            SpellForm::Self_ => self.verb_strokes(c, at, Vec3::Y, size, now, parts),
            SpellForm::Burst => {
                // everything goes outward from the caster at once
                let r = 3.0 + 5.0 * k;
                self.add(Fx::ground(D_WAVE, c.from - Vec3::Y * if c.by == EntityId::PLAYER.0 && self.spells.first_person { 1.5 } else { 0.0 }, r).col(mix(INK, c.c2, 0.4), c.c1).life(0.45).grow(0.12, 1.0).fade(0.5).p(0, 0.2).p(1, 1.0).at(now));
                for i in 0..8 { let o = ring_at(i, 8, hash01(c.seed) * TAU); self.add(Fx::ribbon(at + o * 0.6 + Vec3::Y * 0.5, at + o * r * 0.9 + Vec3::Y * 0.3, 0.03 * st.heavy, 0.09 * st.heavy).col(c.c1, lighten(c.c1, 0.6)).life(0.3).head(0.45).tail(0.4, 1.0).at(now + 0.01 * i as f32)); }
                self.verb_strokes(c, at, Vec3::Y, size, now + 0.05, parts);
            }
            SpellForm::Aura => {
                // it stays: a slow ring of matter circling the place
                let r = 2.6;
                for i in 0..3 {
                    let start = ring_at(i, 3, hash01(c.seed) * TAU) * r;
                    let mut f = Fx::curve(P_ORBIT, at + Vec3::Y * (0.3 + 0.4 * i as f32), at + Vec3::Y * (0.3 + 0.4 * i as f32) + start, Vec3::Y, 0.5, 1.0, 0.05 * st.heavy).col(c.c1, lighten(c.c1, 0.6)).life(1.8).head(0.55).tail(0.35, 1.0).fade(0.6).at(now + 0.15 * i as f32);
                    f.p[3] = 20.0; if st.light { f.flags |= ADD; }
                    self.add(f);
                }
                self.add(Fx::ground(D_DISC, at, r).p(0, 0.9).col(c.c1, mix(c.c1, PAPER, 0.5)).life(2.2).head(0.2).fade(0.6).alpha(0.7).at(now));
                self.verb_strokes(c, at, Vec3::Y, size, now + 0.1, parts);
            }
            SpellForm::Rain => {
                // it falls for a while over the place; each stroke lands with the verb in small
                if let Some(slot) = self.spells.rain.iter_mut().find(|r| r.is_none()) { *slot = Some(Rain { at, r: 2.4 + 2.0 * k, until: now + 1.3 + k, next: now, cast: *c }); }
                self.verb_strokes(c, at, Vec3::Y, size * 0.8, now + 0.5, parts);
            }
            SpellForm::Wall => {
                // a curtain of upright strokes, raised from the middle outward
                let half = 3.0 + 2.0 * k; let n = 9;
                for i in 0..n {
                    let x = (i as f32 / (n - 1) as f32 - 0.5) * 2.0;
                    let foot = at + side * x * half; let h = (2.2 + 1.4 * k) * (1.0 - 0.25 * x * x);
                    let lean = side * x * 0.25 + flat * (hash01(c.seed ^ i as u32) - 0.5) * 0.3;
                    let mut f = Fx::curve(st.path, foot, foot + Vec3::Y * h + lean, Vec3::ZERO, st.amp * 0.5, st.freq * 0.5 + 1.0, 0.11 * st.heavy).col(c.c1, lighten(c.c1, 0.55)).life(1.1).head(0.3).tail(0.6, 1.0).fade(0.6).at(now + x.abs() * 0.16);
                    f.p[3] = 8.0; self.add(f);
                }
                self.add(Fx::mark(D_LANE, at, side * half, -flat * 0.45, 1.5).col(c.c1, mix(c.c1, PAPER, 0.5)).life(1.2).head(0.25).fade(0.6).alpha(0.8).at(now));
                self.verb_strokes(c, at, Vec3::Y, size, now + 0.12, parts);
            }
            SpellForm::Kind => {
                // every one of a kind, wherever they are: rings go out over the land and the sky is marked
                for i in 0..3 { self.add(Fx::ground(D_WAVE, at, 8.0 + 9.0 * i as f32).col(mix(INK, c.c2, 0.4), c.c1).life(0.7 + 0.2 * i as f32).grow(0.1, 1.0).fade(0.5).p(0, 0.07).p(1, 1.0).at(now + 0.12 * i as f32)); }
                self.verb_strokes(c, at, Vec3::Y, size, now, parts);
                if !legend { self.sky_mark(c, 0.26, 3.0, now); }
            }
        }
        parts.fx_str(at + Vec3::Y * 0.2, st.hit, c.c1, (8.0 + 16.0 * k) as u8);
        // what is left on the ground when it is over
        if st.stay > 0.0 && !matches!(c.form, SpellForm::Self_) {
            let r = (0.5 + 1.1 * k) * if matches!(c.form, SpellForm::Burst | SpellForm::Kind) { 2.2 } else { 1.0 };
            self.add(Fx::ground(D_SPLAT, at, r).col(if c.mat == Matter::Shadow || c.mat == Matter::Fire { INK } else { darken(c.c1, 0.15) }, c.c2).life(st.stay).head(0.03).fade(0.6).alpha(0.72).p(0, st.spike).p(1, st.two).at(now + 0.05));
        }
        if legend { self.legend(c, at, now, parts); }
    }

    /// Power 100: the sky itself takes the mark, the land rings, and for a frame the world is ink in the spell's colour.
    fn legend(&mut self, c: &Cast, at: Vec3, now: f32, parts: &mut Particles) {
        self.sky_mark(c, 0.62, 6.5, now);
        for i in 0..4 { self.add(Fx::ground(D_WAVE, at, 10.0 + 12.0 * i as f32).col(INK, c.c1).life(0.8 + 0.25 * i as f32).grow(0.08, 1.0).fade(0.5).p(0, 0.06).p(1, 1.0).at(now + 0.1 * i as f32)); }
        // a column of the spell's matter between the place and the mark above it
        for i in 0..5 { let o = ring_at(i, 5, 0.0) * 1.2; let mut f = Fx::curve(P_HELIX, at + o, at + o * 0.2 + Vec3::Y * 26.0, Vec3::ZERO, 1.6, 2.0, 0.3).col(c.c1, lighten(c.c1, 0.6)).life(1.6).head(0.4).tail(0.45, 1.0).fade(0.6).at(now + 0.05 * i as f32); f.p[3] = 22.0; self.add(f); }
        self.add(Fx::burst(at + Vec3::Y * 1.0, 5.0, 23.0).col(INK, c.c1).life(0.3).at(now));
        parts.fx_str(at + Vec3::Y, "ink", 0, 32);
        let d = at.distance(self.ev.cam);
        self.impact.kick((self.ev.cam - at).normalize_or(Vec3::Y) * 0.5 + Vec3::Y * 0.5, 1.0 / (1.0 + d * 0.04), self.ev.basis);
        self.impact.frames(now + 0.02, 3, at + Vec3::Y, Vec3::Y, 4.0, c.c1, now);
    }
    /// The spell's sigil across the sky above the place, with the clouds drawn round to it.
    fn sky_mark(&mut self, c: &Cast, size: f32, secs: f32, now: f32) {
        // high over the target, tipped toward whoever is watching so it can be read
        let to = c.to - self.ev.cam;
        let dir = (Vec3::new(to.x, 0.0, to.z).normalize_or(Vec3::Z) * 0.75 + Vec3::Y * 0.66).normalize();
        let line = if self.spells.day { mix(INK, c.c2, 0.25) } else { lighten(c.c1, 0.55) };
        let spin = if reduce_motion() { 0.0 } else { (hash01(c.seed ^ 7) - 0.5) * 0.25 };
        self.add(Fx::sky(dir, c.verb as u8, c.form as u8, c.subj, size).col(line, c.c1).life(secs).head(0.22).fade(0.72).alpha(0.92).spin(spin).seed(c.seed).at(now));
    }

    /// Fizzle: the sigil smears and falls out of the air.
    fn spell_fizzle(&mut self, c: &Cast, now: f32, parts: &mut Particles) {
        let (at, u, v, ground) = self.sigil_place(c);
        let grey = 0x8C8A86;
        let base = if ground { Fx::mark(D_SIGIL, at, u, v, 1.6) } else { Fx::sigil(at, u, v, 0, 0, 0).vel(Vec3::Y * -0.9) };
        self.add(base.p(0, c.verb as u8 as f32).p(1, c.form as u8 as f32).p(2, c.subj as f32).col(grey, grey).life(0.5).head(0.12).fade(0.2).seed(c.seed).alpha(0.8).at(now));
        let r = u.length();
        for i in 0..5 { let o = ring_at(i, 5, hash01(c.seed)) * r * 0.7; let o = if ground { o } else { u.normalize() * o.x + v.normalize() * o.z };
            self.add(Fx::ribbon(at + o, at + o * 1.2 - Vec3::Y * (0.5 + 0.25 * i as f32), 0.03, 0.008).col(grey, mix(grey, c.c1, 0.4)).life(0.5).head(0.5).tail(0.3, 1.0).at(now + 0.03 * i as f32)); }
        parts.fx_str(at, "fizzle", 0, 8);
    }

    /// The verb as motion. `at` = where, `n` = the way the spell came (or up), `r` = size in metres.
    fn verb_strokes(&mut self, c: &Cast, at: Vec3, n: Vec3, r: f32, now: f32, parts: &mut Particles) {
        let st = stuff(c.mat);
        let (c1, c2) = (c.c1, lighten(c.c1, 0.6));
        let ink = if c.mat == Matter::Light || c.mat == Matter::Spark { c.c2 } else { mix(INK, c.c2, 0.35) };
        let w = 0.06 * st.heavy * (0.7 + 0.3 * r);
        let ph = hash01(c.seed ^ 11) * TAU;
        let lit = |mut f: Fx| { if st.light { f.flags |= ADD; } f };
        let (bx, by) = (self.ev.basis.1, self.ev.basis.2);
        match c.verb {
            SpellVerb::Raise => {
                // everything climbs: strokes rise from the ground round the place, rings lift off one after another
                for i in 0..6 { let o = ring_at(i, 6, ph) * r * 0.55; let h = r * (1.3 + 0.5 * hash01(c.seed ^ i as u32));
                    let mut f = Fx::curve(st.path, at + o, at + o * 0.7 + Vec3::Y * h, Vec3::ZERO, st.amp * 0.3, st.freq * 0.5 + 0.5, w).col(c1, c2).life(0.55).head(0.45).tail(0.5, 1.0).at(now + 0.03 * i as f32); f.p[3] = 7.0; self.add(lit(f)); }
                for i in 0..3 { self.add(lit(Fx::ring(at + Vec3::Y * 0.1, Vec3::X * r * 0.7, Vec3::Z * r * 0.7, 0.12).col(ink, c1).life(0.6).grow(1.0, 0.55).vel(Vec3::Y * (2.2 + 0.8 * i as f32)).fade(0.5).at(now + 0.09 * i as f32))); }
                for _ in 0..8 { let d = self.dir(); parts.spawn(Pt { pos: at + Vec3::new(d.x, 0.0, d.z) * r * 0.6, vel: Vec3::Y * (1.5 + self.rnd() * 2.0), life: 0.9, size: 0.05, size_end: 0.02, col: c1, col_end: c.c2, shape: pt::CHIP, gravity: -1.0, drag: 0.8, spin: 6.0, ..Pt::default() }); }
            }
            SpellVerb::Lower => {
                // everything is pressed down: rings drop and spread, strokes fall in from above, the ground takes the print
                for i in 0..3 { self.add(lit(Fx::ring(at + Vec3::Y * (r * 1.5 - 0.2 * i as f32), Vec3::X * r * 0.45, Vec3::Z * r * 0.45, 0.14).col(ink, c1).life(0.42).grow(0.8, 1.6).vel(Vec3::Y * -(r * 3.4)).fade(0.6).at(now + 0.07 * i as f32))); }
                for i in 0..5 { let o = ring_at(i, 5, ph) * r * 0.5; let mut f = Fx::curve(st.path, at + o * 0.6 + Vec3::Y * r * 1.9, at + o, Vec3::ZERO, st.amp * 0.3, st.freq * 0.5 + 0.5, w).col(c1, c2).life(0.4).head(0.5).tail(0.5, 1.0).at(now + 0.03 * i as f32); f.p[3] = 7.0; self.add(lit(f)); }
                self.add(Fx::ground(D_WAVE, at, r * 1.5).col(ink, c1).life(0.4).grow(0.3, 1.0).fade(0.5).p(0, 0.3).p(1, 0.0).at(now + 0.2));
            }
            SpellVerb::Give => {
                // it opens like a hand or a flower: petals unfold outward and up, a soft ring breathes out
                for i in 0..6 { let o = ring_at(i, 6, ph);
                    let mut f = Fx::curve(P_BEZ, at + Vec3::Y * 0.1, at + o * r + Vec3::Y * r * 0.35, at + o * r * 0.15 + Vec3::Y * r * 1.1, 0.0, 0.0, w * 1.2).col(c1, c2).life(0.6).head(0.5).tail(0.6, 1.0).at(now + 0.025 * i as f32); f.p[3] = 9.0; self.add(lit(f)); }
                self.add(lit(Fx::ring(at + Vec3::Y * 0.3, Vec3::X * r * 0.4, Vec3::Z * r * 0.4, 0.2).col(c2, PAPER).life(0.55).grow(0.6, 2.0).fade(0.4).at(now + 0.1)));
                parts.fx_str(at + Vec3::Y * 0.4, st.mote, c1, 8);
            }
            SpellVerb::Steal => {
                // hooks reach in from all round and are hauled back toward the caster; the ring closes like a fist
                let home = (c.from - at).normalize_or(Vec3::Y);
                for i in 0..6 { let o = ring_at(i, 6, ph) * r;
                    let mut f = Fx::curve(P_BEZ, at + o + Vec3::Y * 0.2, at + Vec3::Y * 0.5 + home * r * 0.6, at + o * 0.3 + Vec3::Y * r * 0.9, 0.0, 0.0, w).col(ink, c1).life(0.5).head(0.5).tail(0.45, 1.0).at(now + 0.02 * i as f32); f.p[3] = 9.0; self.add(lit(f)); }
                self.add(lit(Fx::ring(at + Vec3::Y * 0.4, Vec3::X * r, Vec3::Z * r, 0.1).col(ink, c1).life(0.34).grow(1.0, 0.12).fade(0.7).at(now)));
                for _ in 0..12 { let d = self.dir(); parts.spawn(Pt { pos: at + d * r * 0.6 + Vec3::Y * 0.5, vel: d * 1.5, life: 0.7, size: 0.05, size_end: 0.015, col: c1, col_end: c.c2, shape: pt::DISC, aim: c.from, pull: 26.0, drag: 1.0, ..Pt::default() }); }
            }
            SpellVerb::Swap => {
                // two halves change places: twin crescents wheel round each other and the two ends flash
                let (u, v) = (Vec3::X * r * 0.8, Vec3::Z * r * 0.8); let c0 = at + Vec3::Y * 0.6;
                self.add(lit(Fx::arc(c0, u, v, ph, ph + PI * 1.15, 0.3).col(c1, c2).life(0.42).head(0.55).tail(0.5, 1.0).at(now)));
                self.add(lit(Fx::arc(c0, u, v, ph + PI, ph + PI * 2.15, 0.3).col(ink, c1).life(0.42).head(0.55).tail(0.5, 1.0).at(now)));
                self.add(lit(Fx::ring(c0, bx * r * 0.5, by * r * 0.5, 0.12).col(c2, PAPER).life(0.22).grow(0.2, 1.5).fade(0.3).at(now + 0.18)));
                for s in [-1.0f32, 1.0] { let e = c0 + ring_at(0, 1, ph) * r * 0.8 * s; self.add(Fx::burst(e, r * 0.35, 7.0).col(if s > 0.0 { c1 } else { ink }, PAPER).life(0.12).at(now + 0.2)); }
            }
            SpellVerb::Fix => {
                // nailed in place: four straight strokes drive in from the corners, a square is ruled round it
                for i in 0..4 { let o = ring_at(i, 4, FRAC_PI_2 * 0.5);
                    self.add(lit(Fx::ribbon(at + o * r * 1.5 + Vec3::Y * r * 1.4, at + o * r * 0.12 + Vec3::Y * 0.05, 0.012, w * 1.3).col(ink, c1).life(0.34).head(0.3).tail(0.75, 1.0).at(now + 0.035 * i as f32)));
                    let (a, b) = (ring_at(i, 4, FRAC_PI_2 * 0.5) * r * 0.9, ring_at(i + 1, 4, FRAC_PI_2 * 0.5) * r * 0.9);
                    self.add(lit(Fx::ribbon(at + a + Vec3::Y * 0.06, at + b + Vec3::Y * 0.06, w * 0.6, w * 0.6).col(c1, c2).life(0.7).head(0.2).tail(0.7, 1.0).at(now + 0.14 + 0.05 * i as f32))); }
                self.add(Fx::burst(at + Vec3::Y * 0.1, r * 0.45, 4.0).col(ink, c1).life(0.1).at(now + 0.16));
            }
            SpellVerb::Call => {
                // a beacon: a line straight up, and rings going out like a bell heard far off
                self.add(lit(Fx::ribbon(at, at + Vec3::Y * r * 7.0, w * 0.8, w * 0.25).col(c1, c2).life(0.9).head(0.25).tail(0.55, 1.0).at(now)));
                for i in 0..4 { self.add(lit(Fx::ring(at + Vec3::Y * (0.2 + 0.5 * i as f32), Vec3::X * r, Vec3::Z * r, 0.07).col(ink, c1).life(0.6).grow(0.15, 1.4 + 0.5 * i as f32).fade(0.5).at(now + 0.11 * i as f32))); }
                for _ in 0..10 { let d = self.dir(); let far = at + Vec3::new(d.x, d.y.abs() * 0.4, d.z) * r * 5.0; parts.spawn(Pt { pos: far, vel: Vec3::ZERO, life: 0.8, size: 0.05, size_end: 0.03, col: c2, col_end: c1, shape: pt::GLINT, flags: pt::ADD, aim: at + Vec3::Y * 0.5, pull: 22.0, drag: 0.6, ..Pt::default() }); }
            }
            SpellVerb::Send => {
                // thrown away: strokes streak off the way it was sent, a ring is left behind widening
                let go = if n.y.abs() > 0.9 { (at - c.from).normalize_or(self.ev.basis.0) } else { n };
                let (u, v) = facing(go);
                for i in 0..5 { let o = (u * (hash01(c.seed ^ i as u32) - 0.5) + v * (hash01(c.seed ^ (i as u32 + 9)) - 0.5)) * r * 0.9 + Vec3::Y * 0.5;
                    self.add(lit(Fx::ribbon(at + o, at + o + go * r * (2.0 + 1.5 * hash01(c.seed ^ (i as u32 + 20))), 0.012, w).col(c1, c2).life(0.3).head(0.5).tail(0.4, 1.0).at(now + 0.02 * i as f32))); }
                self.add(lit(Fx::ring(at + Vec3::Y * 0.5, u * r * 0.5, v * r * 0.5, 0.14).col(ink, c1).life(0.36).grow(0.4, 1.8).vel(go * r * 2.0).fade(0.4).at(now)));
            }
            SpellVerb::Turn => {
                // it turns: three strands wind up round the place, and a wheel spins on the ground
                for i in 0..3 { let mut f = Fx::curve(P_HELIX, at + Vec3::Y * 0.05, at + Vec3::Y * r * 1.9, Vec3::ZERO, r * 0.6, 1.4, w).col(if i == 1 { ink } else { c1 }, c2).life(0.7).head(0.55).tail(0.5, 1.0).at(now + 0.04 * i as f32); f.seed = (1 + i * 85) as u8; f.p[3] = 18.0; self.add(lit(f)); }
                for i in 0..3 { let a0 = ph + i as f32 * TAU / 3.0; self.add(lit(Fx::arc(at + Vec3::Y * 0.08, Vec3::X * r * 0.8, Vec3::Z * r * 0.8, a0, a0 + 1.7, 0.2).col(c1, c2).life(0.5).head(0.6).tail(0.4, 1.0).at(now))); }
            }
            SpellVerb::Reveal => {
                // an eye opens: lids part, fine rays stand out, a ring sweeps the ground as if looking
                let c0 = at + Vec3::Y * r * 0.7;
                for s in [-1.0f32, 1.0] { self.add(lit(Fx::arc(c0 - by * s * r * 0.55, bx * r * 0.9, by * s * r * 0.9, 0.62, PI - 0.62, 0.1).col(ink, c1).life(0.7).head(0.3).tail(0.7, 1.0).grow(0.75, 1.0).at(now))); }
                self.add(lit(Fx::ring(c0, bx * r * 0.2, by * r * 0.2, 0.3).col(c1, c2).life(0.6).grow(0.3, 1.0).fade(0.6).at(now + 0.1)));
                let mut b = Fx::burst(c0, r * 1.3, 27.0).col(c2, PAPER).life(0.4).grow(0.5, 1.0).fade(0.5).at(now + 0.12); b.p[2] = 0.0; self.add(lit(b));
                self.add(Fx::ground(D_WAVE, at, r * 2.6).col(c1, c2).life(0.7).grow(0.1, 1.0).fade(0.5).p(0, 0.05).alpha(0.8).at(now + 0.15));
            }
            SpellVerb::Bind => {
                // loops are thrown round it and drawn tight, then knotted
                for i in 0..3 { let tilt = (Vec3::Y + ring_at(i, 3, ph) * 0.55).normalize(); let start = perp(tilt) * r * 0.85;
                    let mut f = Fx::curve(P_ORBIT, at + Vec3::Y * (0.4 + 0.25 * i as f32), at + Vec3::Y * (0.4 + 0.25 * i as f32) + start, tilt, 0.0, 1.15, w * 0.9).col(if i == 1 { ink } else { c1 }, c2).life(0.6).head(0.5).tail(0.7, 1.0).grow(1.0, 1.0).at(now + 0.06 * i as f32); f.p[3] = 20.0; self.add(lit(f)); }
                self.add(lit(Fx::ring(at + Vec3::Y * 0.6, Vec3::X * r * 0.9, Vec3::Z * r * 0.9, 0.12).col(ink, c1).life(0.4).grow(1.0, 0.3).fade(0.75).at(now + 0.22)));
                self.add(Fx::burst(at + Vec3::Y * 0.6, r * 0.4, 6.0).col(ink, c1).life(0.1).at(now + 0.5));
            }
            SpellVerb::Unbind => {
                // a ring breaks: its pieces fly apart and the cut ends whip back
                let n_p = 6;
                for i in 0..n_p { let a0 = ph + i as f32 * TAU / n_p as f32; let out = Vec3::new((a0 + 0.4).cos(), 0.25, (a0 + 0.4).sin());
                    self.add(lit(Fx::arc(at + Vec3::Y * 0.6, Vec3::X * r * 0.7, Vec3::Z * r * 0.7, a0, a0 + 0.8, 0.16).col(if i % 2 == 0 { c1 } else { ink }, c2).life(0.45).head(0.0).tail(0.5, 1.0).vel(out * r * 2.6).fade(0.5).at(now + 0.04))); }
                self.add(lit(Fx::ring(at + Vec3::Y * 0.6, Vec3::X * r * 0.7, Vec3::Z * r * 0.7, 0.14).col(ink, c1).life(0.07).at(now)));
                for i in 0..3 { let o = ring_at(i, 3, ph + 0.5) * r; let mut f = Fx::curve(P_ZIG, at + o * 0.7 + Vec3::Y * 0.6, at + o * 1.8 + Vec3::Y * 1.1, Vec3::ZERO, 0.25, 4.0, w * 0.7).col(ink, c1).life(0.3).head(0.4).tail(0.4, 1.0).at(now + 0.05); f.p[3] = 8.0; self.add(lit(f)); }
                parts.fx_str(at + Vec3::Y * 0.6, "chips", c1, 8);
            }
        }
    }

    /// Bolts in flight shed their matter, landings that waited for them happen, rain falls.
    pub(crate) fn spells_frame(&mut self, now: f32, f: &FrameInput, _ents: &mut Entities, parts: &mut Particles) {
        let a = f.snap.sky.time * TAU;
        self.spells.day = a.sin() > -0.05; self.spells.first_person = !self.ev.third_person;
        for i in 0..self.spells.bolts.len() {
            let Some(mut b) = self.spells.bolts[i] else { continue };
            let s = (now - b.t0) / b.dur;
            if s >= 1.0 { self.spells.bolts[i] = None; continue; }
            if now >= b.next {
                b.next = now + 0.03; self.spells.bolts[i] = Some(b);
                let st = stuff(b.cast.mat);
                let dist = b.cast.from.distance(b.cast.to); let k = b.cast.power as f32 / 100.0;
                let amp = st.amp * (0.6 + 0.8 * k) * (dist / 12.0).clamp(0.4, 1.4);
                let p = path_at(st.path, b.cast.from, b.cast.to, Vec3::ZERO, amp, st.freq * (dist / 10.0).clamp(0.6, 2.5), b.seed as f32 / 255.0, s);
                parts.fx_str(p, st.mote, b.cast.c1, 2);
                // the head of it: a hard bright bead
                parts.spawn(Pt { pos: p, vel: Vec3::ZERO, life: 0.09, size: 0.16 + 0.12 * k, size_end: 0.05, col: lighten(b.cast.c1, 0.7), col_end: b.cast.c1, shape: pt::DISC, flags: if st.light { pt::ADD } else { 0 }, ..Pt::default() });
            }
        }
        for i in 0..self.spells.pend.len() { if let Some(p) = self.spells.pend[i] { if now >= p.t { self.spells.pend[i] = None; self.spell_impact(&p.cast, now, parts); } } }
        for i in 0..self.spells.rain.len() {
            let Some(mut r) = self.spells.rain[i] else { continue };
            if now >= r.until { self.spells.rain[i] = None; continue; }
            if now >= r.next {
                r.next = now + 0.055; self.spells.rain[i] = Some(r);
                let st = stuff(r.cast.mat);
                let a = self.rnd() * TAU; let d = self.rnd().sqrt() * r.r;
                let foot = r.at + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
                let top = foot + Vec3::Y * 7.5 + Vec3::new(0.6, 0.0, 0.2);
                let mut fx = Fx::curve(st.path, top, foot, Vec3::ZERO, st.amp * 0.4, st.freq * 0.4, 0.05 * st.heavy).col(r.cast.c1, lighten(r.cast.c1, 0.6)).life(0.34).head(-0.6).tail(0.35, 1.0).at(now);
                fx.p[3] = 6.0; if st.light { fx.flags |= ADD; }
                self.add(fx);
                self.add(Fx::ground(D_WAVE, foot, 0.5).col(r.cast.c1, PAPER).life(0.3).grow(0.2, 1.0).fade(0.4).p(0, 0.22).alpha(0.8).at(now + 0.2));
                if (hash((now * 1000.0) as u32) & 3) == 0 { parts.fx_str(foot + Vec3::Y * 0.1, st.hit, r.cast.c1, 3); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_subject_has_a_matter_and_every_matter_its_own_paint() {
        let mut used = [false; 12];
        for p in Prop::ALL { used[MATTERS.iter().position(|m| *m == matter_of(Some(*p))).unwrap()] = true; }
        assert!(used.iter().all(|u| *u), "a matter no subject uses: {used:?}");
        for (i, a) in MATTERS.iter().enumerate() { for b in &MATTERS[i + 1..] { let (x, y) = (stuff(*a), stuff(*b));
            assert!(x.c1 != y.c1 && (x.mote != y.mote || x.hit != y.hit || x.path != y.path), "{a:?} and {b:?} are painted alike"); } }
    }
    /// Every Form x Verb x Matter, every stage: the strokes written differ from one sentence to the next, and all of them end.
    #[test] fn each_sentence_draws_its_own_picture_and_the_pool_holds() {
        use std::collections::HashSet;
        let reg = Registry::default();
        let mut seen: HashSet<Vec<(u8, u8, u8, u32, i32, i32, i32)>> = HashSet::new(); let mut total = 0;
        for form in SpellForm::ALL { for verb in SpellVerb::ALL { for (mi, m) in MATTERS.iter().enumerate() {
            let mut v = Vfx::new(); let mut e = Entities::new(); let mut p = Particles::new();
            let c1 = stuff(*m).c1;
            let (from, to) = (Vec3::new(0.0, 65.6, 0.0), Vec3::new(0.0, 64.0, -12.0));
            for stage in [SpellStage::Charge, SpellStage::Release, SpellStage::Travel, SpellStage::Impact] {
                // the registry is empty, so the matter is told through the colour: use the cast path directly
                let cast = Cast { by: 7, form: *form, verb: *verb, subj: mi as u8 * 5, mat: *m, c1, c2: stuff(*m).c2, from, to, power: 75, seed: 99 };
                match stage { SpellStage::Charge => v.spell_charge(&cast, 0.0, 0.5, &mut p), SpellStage::Release => v.spell_release(&cast, 0.5, &mut p), SpellStage::Travel => v.spell_travel(&cast, 0.5), _ => v.spell_impact(&cast, 0.8, &mut p) }
            }
            let _ = (&reg, &mut e);
            assert!(v.fx.len() >= 4 && v.fx.len() <= MAX_FX, "{form:?} {verb:?} {m:?}: {} strokes", v.fx.len());
            let mut sig: Vec<(u8, u8, u8, u32, i32, i32, i32)> = v.fx.iter().map(|f| (f.kind, f.decal as u8, f.flags, f.col, (f.p[0] * 10.0) as i32, (f.p[1] * 10.0) as i32, (f.life * 100.0) as i32)).collect();
            sig.sort();
            assert!(seen.insert(sig), "{form:?} {verb:?} {m:?} draws the same picture as another sentence");
            total += 1;
        } } }
        assert_eq!(total, 8 * 12 * 12);
    }
    #[test] fn a_landing_waits_for_its_bolt_and_power_100_marks_the_sky() {
        let reg = Registry::default(); let mut v = Vfx::new(); let mut e = Entities::new(); let mut p = Particles::new();
        let (from, to) = (Vec3::new(0.0, 65.6, 0.0), Vec3::new(0.0, 64.0, -20.0));
        let key = Sym::new("test_spell");
        for stage in [SpellStage::Release, SpellStage::Travel, SpellStage::Impact] { v.spell(EntityId(9), key, SpellForm::Bolt, SpellVerb::Raise, from, to, stage, 100, 0xF2A03A, 1.0, &reg, &mut e, &mut p); }
        assert!(v.spells.pend.iter().any(|x| x.is_some()), "the landing did not wait");
        assert!(!v.fx.iter().any(|f| f.kind == SKY));
        let snap = Snapshot::default();
        let fi = FrameInput { snap: &snap, alpha: 1.0, cam: crate::Camera { pos: Vec3::new(0.0, 66.0, 6.0), yaw: 0.0, pitch: 0.0, fov_deg: 70.0, third_person: false }, time: 0.0, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: false };
        let mut t = 1.0; while t < 1.6 { v.spells_frame(t, &fi, &mut e, &mut p); t += 1.0 / 60.0; }
        assert!(v.spells.pend.iter().all(|x| x.is_none()));
        assert!(v.fx.iter().any(|f| f.kind == SKY), "power 100 did not reach the sky");
        assert!(v.impact.pending() || v.impact.drawn > 0 || crate::vfx::reduce_flashes());
    }
}
