//! The staged cast of the Classic valley: villagers on their rounds, animals grazing, wolves on the knoll.
//! Pure choreography: every actor walks a fixed route as a function of time and is written into the hero's own
//! snapshot as an `EntView`. Nothing here exists in the simulation.
use glam::Vec3;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use ws_types::*;

pub const G_VILLAGE: u32 = 1;
pub const G_FARM: u32 = 2;
pub const G_WILD: u32 = 4;
pub const G_WOLVES: u32 = 8;
pub const G_HUT: u32 = 16;
pub const G_SKY: u32 = 32;

/// Ids far above anything the simulation hands out in a fresh world.
const ID0: u32 = 0x7E00_0000;

#[derive(Clone, Debug)]
struct Actor {
    kind: EntKind, def: u16, look: u16, scale: f32, group: u32,
    /// (x, z) way points; walked there and back, or round and round when `closed`.
    route: Vec<(f32, f32)>, closed: bool,
    speed: f32, pause: f32, rest: Anim, moving: Anim, mood: Mood,
    /// Seconds into its cycle at time 0.
    offset: f32,
    /// Fixed height above the ground (fliers), or 0.
    fly: f32,
    head_pitch: f32,
    /// Facing while resting, when the route has one point.
    face: f32,
    // ---- state ----
    yaw: f32, pos: Vec3, seen: bool,
}

pub struct Cast { actors: Vec<Actor>, /** The people table the villagers' `look` rows point into. */ pub looks: Arc<Vec<Appearance>> }

fn h01(a: u64, b: u64) -> f32 { (rng::hash2(a, b) >> 40) as f32 / (1u64 << 24) as f32 }

impl Cast {
    pub fn empty() -> Cast { Cast { actors: Vec::new(), looks: Arc::new(Vec::new()) } }
    pub fn len(&self) -> usize { self.actors.len() }
    pub fn is_empty(&self) -> bool { self.actors.is_empty() }

    /// The Wrenfold cast: the authored villagers with their own faces, so the people behind the menu are the people
    /// you meet. Species the registry lacks are left out.
    pub fn classic(reg: &Registry) -> Cast {
        let mut a: Vec<Actor> = Vec::with_capacity(48);
        let authored = &ws_content::content().villagers;
        let mut looks: Vec<Appearance> = authored.iter().map(|v| v.look.clone()).collect();
        // The magician is nobody's neighbour: an old man in a tall hat.
        looks.push(Appearance { height_pct: 97, build_pct: 84, skin: 0xC98E68, hair: 0xD8D4CC, eyes: 0x3E5C52, top: 0x4B3A6E, bottom: 0x2E2A3A, accent: 0xC9A24A, shoes: 0x2A2320, face: 5, hair_style: 6, beard: 4, outfit: 6, hat: 5, cloak: 3 });
        let magician = (looks.len() - 1) as u16;
        let row = |key: &str| authored.iter().position(|v| v.key.as_str() == key).unwrap_or(0) as u16;
        let tall = |look: u16| looks.get(look as usize).map_or(1.0, |l| l.height_pct.clamp(60, 130) as f32 / 100.0);
        let person = |look: u16, group: u32, route: &[(f32, f32)], closed: bool, speed: f32, pause: f32, rest: Anim| Actor {
            kind: EntKind::Villager, def: 0, look, scale: tall(look), group, route: route.to_vec(), closed, speed, pause, rest, moving: Anim::Walk, mood: Mood::Content,
            offset: look as f32 * 7.3, fly: 0.0, head_pitch: 0.0, face: 0.0, yaw: 0.0, pos: Vec3::ZERO, seen: false };
        // The green: errands between doors, the well, the stall and the bakery.
        a.push(person(row("odra"), G_VILLAGE, &[(-14.5, -96.0), (-9.0, -92.0), (-1.6, -79.6), (4.0, -74.0), (5.6, -72.4)], false, 1.25, 5.0, Anim::Talk));
        a.push(person(row("brannoc"), G_VILLAGE, &[(-14.5, -82.0), (-10.0, -76.0), (-12.0, -66.0), (-19.5, -62.0)], false, 1.3, 6.0, Anim::Work));
        a.push(Actor { face: -PI * 0.5, ..person(row("wessa"), G_VILLAGE, &[(8.5, -72.5)], false, 0.0, 1.0, Anim::Work) });
        a.push(person(row("tam"), G_VILLAGE, &[(0.5, -100.0), (9.0, -95.0), (10.5, -80.0), (9.5, -66.0), (0.0, -63.5), (-10.0, -66.5), (-10.5, -82.0), (-8.5, -95.0)], true, 1.15, 0.0, Anim::Idle));
        a.push(person(row("hesk"), G_VILLAGE, &[(14.5, -85.0), (12.5, -74.0), (15.0, -63.5), (19.5, -61.5)], false, 1.3, 7.0, Anim::Talk));
        a.push(person(row("sela"), G_VILLAGE, &[(4.2, -84.0)], false, 0.0, 1.0, Anim::Talk));
        a.push(Actor { face: PI, ..person(row("ilka"), G_VILLAGE, &[(4.6, -85.9)], false, 0.0, 1.0, Anim::Talk) });
        a.push(person(row("kessa"), G_VILLAGE, &[(-0.5, -62.0), (-0.5, -46.0), (-0.5, -27.5), (3.0, -29.0), (6.0, -30.0)], false, 1.2, 9.0, Anim::Idle));
        // Pip tearing round the well.
        let ring: Vec<(f32, f32)> = (0..10).map(|k| { let t = k as f32 * TAU / 10.0; (0.5 + t.cos() * 5.5, -78.0 + (t * 2.0).sin() * 3.4 + t.sin() * 2.0) }).collect();
        a.push(Actor { moving: Anim::Run, mood: Mood::Joy, ..person(row("pip"), G_VILLAGE, &ring, true, 3.3, 0.0, Anim::Idle) });
        // The Low Field, the pen, the fisher's rock.
        a.push(person(row("maro"), G_FARM, &[(-32.0, -29.0), (-17.5, -29.0), (-17.5, -25.0), (-32.0, -25.0), (-32.0, -21.0), (-17.5, -21.0)], false, 0.9, 4.0, Anim::Work));
        a.push(Actor { face: -PI * 0.5, ..person(row("dov"), G_FARM, &[(-6.6, -10.0)], false, 0.0, 1.0, Anim::Idle) });
        a.push(Actor { face: -0.4, ..person(row("jun"), G_VILLAGE, &[(8.5, -31.5)], false, 0.0, 1.0, Anim::Sit) });
        // The magician outside the hut.
        a.push(Actor { mood: Mood::Awe, ..person(magician, G_HUT, &[(-62.0, -110.6), (-60.4, -109.6), (-63.8, -109.8)], true, 0.8, 3.2, Anim::Worship) });

        let mut beast = |key: &str, group: u32, n: usize, centre: (f32, f32), half: (f32, f32), speed: f32, pause: f32, rest: Anim, scale: f32| {
            let Some(&def) = reg.species_ix.get(&Sym::new(key)) else { return };
            for i in 0..n {
                let seed = rng::hash_str(key) ^ (i as u64) << 8;
                let route: Vec<(f32, f32)> = (0..5).map(|k| (centre.0 + (h01(seed, k) * 2.0 - 1.0) * half.0, centre.1 + (h01(seed ^ 0x77, k) * 2.0 - 1.0) * half.1)).collect();
                a.push(Actor { kind: EntKind::Creature, def, look: 0, scale: scale * (0.9 + 0.2 * h01(seed, 99)), group, route, closed: true, speed: speed * (0.8 + 0.4 * h01(seed, 98)), pause, rest, moving: Anim::Walk, mood: Mood::Content,
                    offset: h01(seed, 97) * 40.0, fly: 0.0, head_pitch: 0.0, face: 0.0, yaw: 0.0, pos: Vec3::ZERO, seen: false });
            }
        };
        beast("woolback", G_FARM, 5, (-14.0, -10.0), (4.6, 4.6), 0.55, 6.0, Anim::Eat, 1.0);
        beast("fenhen", G_FARM, 4, (-38.5, -25.5), (2.5, 3.5), 0.8, 2.5, Anim::Eat, 1.0);
        beast("fenhen", G_VILLAGE, 3, (-6.0, -70.0), (4.0, 4.0), 0.8, 2.5, Anim::Eat, 1.0);
        beast("branchdeer", G_WILD, 3, (24.0, -6.0), (7.0, 6.0), 0.7, 7.0, Anim::Eat, 1.0);
        beast("longear", G_WILD, 3, (-4.0, -52.0), (9.0, 3.5), 1.6, 3.0, Anim::Idle, 1.0);
        beast("branchdeer", G_WILD, 2, (-48.0, -62.0), (6.0, 5.0), 0.7, 8.0, Anim::Eat, 1.0);

        // A skyray wheeling high over the valley.
        if let Some(&def) = reg.species_ix.get(&Sym::new("skyray")) {
            let ring: Vec<(f32, f32)> = (0..16).map(|k| { let t = k as f32 * TAU / 16.0; (10.0 + t.cos() * 85.0, -40.0 + t.sin() * 60.0) }).collect();
            a.push(Actor { kind: EntKind::Creature, def, look: 0, scale: 1.0, group: G_SKY, route: ring, closed: true, speed: 6.5, pause: 0.0, rest: Anim::Fly, moving: Anim::Fly, mood: Mood::Content,
                offset: 12.0, fly: 62.0, head_pitch: 0.0, face: 0.0, yaw: 0.0, pos: Vec3::ZERO, seen: false });
        }
        // The pack on the knoll: one sings, two listen.
        if let Some(&def) = reg.species_ix.get(&Sym::new("wolf")) {
            let wolf = |at: (f32, f32), face: f32, rest: Anim, pitch: f32, scale: f32| Actor { kind: EntKind::Creature, def, look: 0, scale, group: G_WOLVES, route: vec![at], closed: false, speed: 0.0, pause: 1.0, rest, moving: Anim::Walk, mood: Mood::Content,
                offset: 0.0, fly: 0.0, head_pitch: pitch, face, yaw: face, pos: Vec3::ZERO, seen: false };
            // Side on to a camera in the pen looking east-south-east, where the moon comes up.
            a.push(wolf((-1.23, -2.40), 0.4, Anim::Talk, 1.0, 1.15));
            a.push(wolf((-2.01, -0.35), 3.5, Anim::Sit, 0.3, 1.0));
            a.push(wolf((-1.91, 1.62), 0.2, Anim::Idle, 0.15, 0.95));
        }
        Cast { actors: a, looks: Arc::new(looks) }
    }

    /// Write the actors of the groups on stage into `out`. `ground(x, z, near_y)` is the y a foot stands on there.
    pub fn stage(&mut self, t: f32, dt: f32, groups: u32, ground: &dyn Fn(f32, f32, f32) -> f32, out: &mut Vec<EntView>) {
        for (i, a) in self.actors.iter_mut().enumerate() {
            if a.group & groups == 0 { a.seen = false; continue; }
            let (x, z, dir, walking) = a.place(t);
            let hint = if a.seen { a.pos.y } else { f32::NAN };
            let y = ground(x, z, hint) + a.fly;
            let pos = Vec3::new(x, y, z);
            let want = dir.unwrap_or(a.yaw);
            let prev_yaw = a.yaw;
            if a.seen { let d = (want - a.yaw + PI).rem_euclid(TAU) - PI; a.yaw += d * (1.0 - (-dt * 5.0).exp()); } else { a.yaw = want; }
            // Steps up and down are eased so a foot never snaps a whole block.
            let pos = if a.seen && (pos.y - a.pos.y).abs() < 1.6 { Vec3::new(x, a.pos.y + (pos.y - a.pos.y) * (1.0 - (-dt * 9.0).exp()), z) } else { pos };
            let prev = if a.seen { a.pos } else { pos };
            a.pos = pos; a.seen = true;
            out.push(EntView {
                id: EntityId(ID0 + i as u32), def: a.def, kind: a.kind, prev, pos, yaw_prev: prev_yaw, yaw: a.yaw, head_pitch: a.head_pitch, scale: a.scale,
                speed: if walking { a.speed } else { 0.0 }, anim: if walking { a.moving } else { a.rest }, mood: a.mood, mood_strength: if a.mood == Mood::Content { 0 } else { 60 },
                flags: 0, tint: 0, hurt: 255, look: a.look, thing: Thing::default(), light: 0xF0, glow: 0, look_at: EntityId::NONE,
            });
        }
    }
}

impl Actor {
    /// (x, z, facing when it matters, walking) at time `t`.
    fn place(&self, t: f32) -> (f32, f32, Option<f32>, bool) {
        let n = self.route.len();
        if n == 1 || self.speed <= 0.0 { let p = self.route[0]; return (p.0, p.1, Some(self.face), false); }
        // Legs of the cycle: out along the route (and back when open), with a rest at every way point that asks for one.
        let legs = if self.closed { n } else { 2 * (n - 1) };
        let at = |k: usize| -> (f32, f32) { if self.closed { self.route[k % n] } else { let k = k % legs; self.route[if k < n { k } else { legs - k }] } };
        let leg_len = |k: usize| { let (a, b) = (at(k), at(k + 1)); ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt() };
        // Open routes rest only at their ends; closed routes at every point.
        let rests = |k: usize| -> f32 { if self.pause <= 0.0 { 0.0 } else if self.closed || k % (n - 1) == 0 { self.pause } else { 0.0 } };
        let total: f32 = (0..legs).map(|k| leg_len(k) / self.speed + rests(k)).sum();
        if total <= 0.0 { let p = self.route[0]; return (p.0, p.1, Some(self.face), false); }
        let mut u = (t + self.offset).rem_euclid(total);
        for k in 0..legs {
            let (a, b) = (at(k), at(k + 1));
            let heading = (b.0 - a.0).atan2(-(b.1 - a.1));
            let r = rests(k);
            if u < r { return (a.0, a.1, if k == 0 && !self.closed { None } else { Some(heading) }, false); }
            u -= r;
            let d = leg_len(k) / self.speed;
            if u < d { let f = u / d; return (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, Some(heading), true); }
            u -= d;
        }
        let p = at(0);
        (p.0, p.1, None, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn walker(closed: bool) -> Actor {
        Actor { kind: EntKind::Villager, def: 0, look: 0, scale: 1.0, group: 1, route: vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], closed, speed: 2.0, pause: 1.0, rest: Anim::Idle, moving: Anim::Walk, mood: Mood::Content,
            offset: 0.0, fly: 0.0, head_pitch: 0.0, face: 0.0, yaw: 0.0, pos: Vec3::ZERO, seen: false }
    }
    #[test]
    fn an_actor_never_jumps_and_keeps_to_its_route() {
        for closed in [false, true] {
            let a = walker(closed);
            let mut last = a.place(0.0);
            let mut walked = false;
            for i in 1..4000 {
                let p = a.place(i as f32 * 0.02);
                let step = ((p.0 - last.0).powi(2) + (p.1 - last.1).powi(2)).sqrt();
                assert!(step <= 2.0 * 0.02 + 1e-3, "jumped {step} at {i} (closed {closed})");
                assert!((-0.01..=10.01).contains(&p.0) && (-0.01..=10.01).contains(&p.1));
                walked |= p.3;
                last = p;
            }
            assert!(walked);
        }
    }
    #[test]
    fn walking_east_faces_east() {
        let a = walker(false);
        let p = a.place(2.0);
        assert!(p.3 && (p.2.unwrap() - PI * 0.5).abs() < 1e-4, "{p:?}");
    }
}
