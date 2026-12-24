//! OWNER: creatures agent. Per-entity AI state, the per-species cache and the helpers shared by
//! creatures.rs, combat.rs, spawn.rs and villager_body.rs. The shared body (`Entity`) and its storage are in
//! world.rs (lead). Notes for other agents: docs/build/creatures.md.
use crate::{path::{self, Route}, rules::{Fire, Host}, world::{Entity, World}};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// What a creature or villager body is doing right now. Property-driven; no state is tied to a species.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum State { #[default] Idle, Wander, Graze, Herd, Flee, Stalk, Chase, Circle, Attack, Sleep, Seek, Follow, Return, Guard, Take, /** at the goal place, doing it (work, worship, sit) */ Act, Dead }

pub mod bit {
    pub const BABY: u16 = 1; /** told to stay by its owner */ pub const STAY: u16 = 2;
    /** goal set from outside (Op::Goal, Effect::Goal); natural behaviour waits */ pub const FORCED: u16 = 4;
    /** this attack already landed or missed */ pub const STRUCK: u16 = 8;
    pub const AIRBORNE: u16 = 16; pub const EATING: u16 = 32; /** following out of curiosity, keeps 3 m */ pub const CURIO: u16 = 64;
    /** carries `stack` (Take goal) */ pub const CARRY: u16 = 128; /** villager is seated or lying */ pub const SEATED: u16 = 256;
    /** idle: resting on its haunches / preening or nibbling */ pub const SIT: u16 = 512; pub const PREEN: u16 = 1024;
    /** the player is close and in sight */ pub const SEES_PLAYER: u16 = 2048;
    /** was beaten low by someone who then let it live */ pub const WAS_LOW: u16 = 8192; /** standing between its kind and someone who spared it */ pub const SHIELD: u16 = 16384;
    /** its parent was killed beside it */ pub const ORPHAN: u16 = 32768; /** waiting out the weather under cover */ pub const SHELTER: u16 = 4096;
    /** people only: gravely wounded, on the ground (village.rs). Shares a bit with BABY, which people never are */ pub const DOWN: u16 = 1;
}

/// How a creature remembers one individual.
pub const M_HURT: u8 = 1; pub const M_FED: u8 = 2; pub const M_SPARED: u8 = 3; /** killed its parent or pack mate in front of it */ pub const M_KIN: u8 = 4;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memo { pub who: EntityId, pub what: u8, pub at: u64 }
/// Phase of a pet whose owner is away.
pub const PET_WITH: u8 = 0; pub const PET_WAITS: u8 = 1; pub const PET_SEARCHES: u8 = 2; pub const PET_MOURNS: u8 = 3;

/// Stored inside every `Entity` as `brain`. Saved with postcard: no HashMap, floats are always finite.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Brain {
    pub state: State,
    /// Ticks in the current state; cooldown before the next attack or decision.
    pub t: u16, pub cd: u16, pub bits: u16,
    pub stuck: u8, /** 0..=100, taming progress */ pub trust: u8, pub avoid: i8, /** percent slowed by what it wades through */ pub slow: u8,
    /** percent of the body under fluid */ pub depth: u8, /** Climbable of the cell it is in */ pub climb: u8,
    /// Food bar in hundredths (0..=10_000). `Entity::hunger_pct` mirrors it.
    pub food: u16, /** breath left in ticks */ pub air: u16,
    pub breed_at: u64,
    /// Who hurt it last, remembered until `foe_until`.
    pub foe: EntityId, pub foe_until: u64,
    pub dest: [f32; 3], pub home: BlockPos,
    pub route: Route, pub repath_at: u64,
    /// Per-tick displacement between the sparse updates of tiers 1 and 2.
    pub coast: [f32; 3],
    /// Cruise altitude of a flyer (world y).
    pub alt: f32,
    /// Projectile: raw damage. Villager: damage of its next blow.
    pub dmg: u16,
    /// What the head is turned to (for `EntView::look_at`), NONE = ahead.
    pub look_at: EntityId,
    /// Push away from bodies it overlaps (x, z).
    pub sep: [f32; 2],
    /// Member of `CreatureState::packs[pack - 1]`; 0 = none.
    pub pack: u8,
    /// Individuals it remembers (newest replaces oldest of the same kind).
    pub memo: arrayvec::ArrayVec<Memo, 4>,
    /// Bit per `DamageKind` it (or its line) survived: that kind hurts a quarter less.
    pub resist: u16,
    /// The thing that nearly killed it or its parents: it runs from whoever holds one.
    pub fear_item: Sym,
    /// Damage taken from the player and survived, toward a resistance.
    pub took: u16,
    /// Generations since the wild stock.
    pub generation: u8,
    /// Pets: `PET_*`, and when the owner was last near.
    pub pet: u8, pub owner_seen: u64,
    /// Quiet ticks spent near someone it resents, toward forgetting.
    pub calm: u32,
}
impl Brain {
    #[inline] pub fn dest(&self) -> Vec3 { Vec3::from(self.dest) }
    #[inline] pub fn set_dest(&mut self, v: Vec3) { if v.is_finite() { self.dest = v.into(); } }
    #[inline] pub fn has(&self, b: u16) -> bool { self.bits & b != 0 }
    #[inline] pub fn set(&mut self, b: u16, on: bool) { if on { self.bits |= b } else { self.bits &= !b } }
    /// Switch state and restart its clock.
    #[inline] pub fn go(&mut self, s: State) { if self.state != s { self.state = s; self.t = 0; self.route.clear(); self.bits &= !(bit::EATING | bit::STRUCK | bit::CURIO | bit::SEATED | bit::SIT | bit::PREEN | bit::SHELTER); } }
    /// Remember an individual. One memory per (who, what); the oldest goes when full.
    pub fn remember(&mut self, who: EntityId, what: u8, at: u64) {
        if who.0 == 0 { return; }
        if let Some(m) = self.memo.iter_mut().find(|m| m.who == who && m.what == what) { m.at = at; return; }
        if self.memo.is_full() { let i = (0..self.memo.len()).min_by_key(|i| (self.memo[*i].what == M_KIN, self.memo[*i].at)).unwrap_or(0); self.memo.remove(i); }
        self.memo.push(Memo { who, what, at });
    }
    pub fn recalls(&self, who: EntityId, what: u8) -> Option<u64> { self.memo.iter().find(|m| m.who == who && m.what == what).map(|m| m.at) }
    /// Kindness remembered later than harm (fed or spared after the last hurt).
    pub fn trusts(&self, who: EntityId) -> bool { let good = self.recalls(who, M_FED).max(self.recalls(who, M_SPARED)); good.is_some() && good >= self.recalls(who, M_HURT).max(self.recalls(who, M_KIN)) }
    /// Harm remembered and not made good since.
    pub fn resents(&self, who: EntityId) -> bool { let bad = self.recalls(who, M_HURT).max(self.recalls(who, M_KIN)); bad.is_some() && bad > self.recalls(who, M_FED).max(self.recalls(who, M_SPARED)) }
    pub fn feed(&mut self, edible: u8) { self.food = (self.food as u32 + edible as u32 * 20).min(10_000) as u16; }
}

// ---------------------------------------------------------------- species cache

pub const K_HUNTER: u16 = 1; /** breathes water only */ pub const K_GILLS: u16 = 2; /** stays in water */ pub const K_WATER: u16 = 4;
pub const K_MOUNT: u16 = 8; pub const K_SEES: u16 = 16; pub const K_HEARS: u16 = 32; /** huge: steps over two blocks, shakes the ground, long wind-up */ pub const K_GIANT: u16 = 64;
pub const CAT_GRAZER: u8 = 0; pub const CAT_PREDATOR: u8 = 1; pub const CAT_DARK: u8 = 2;

/// Per-species facts derived from the definition (tags, body, real hp/damage). Everything that a law or a
/// `ModProp` can change is read from the entity's own `props` at use time instead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kind { pub hp: u16, pub dmg: u8, pub bits: u16, pub cat: u8, /** half width and height per metre of body scale */ pub w: f32, pub h: f32, pub voice: Sym }

pub fn kind_from(d: &SpeciesDef, p: &Props) -> Kind {
    let tag = |s: Sym| d.tags.contains(&s);
    let size = p.get(Prop::Size) as f32;
    let hp = if d.hp > 0 { d.hp } else { (p.get(Prop::Alive) as f32 * if size > 0.0 { 0.5 + size / 50.0 } else { 1.0 }) as u16 }.max(1);
    let dmg = if d.damage > 0 { d.damage } else { p.get(Prop::Strength) / 5 + p.get(Prop::Sharp) / 10 };
    let mut bits = 0;
    if dmg > 0 && (tag(sym!("predator")) || (p.get(Prop::Aggressive) >= 50 && p.has(Prop::Hunger))) { bits |= K_HUNTER; }
    let fishy = d.body.plan == BodyPlan::Fish || tag(sym!("fish"));
    if fishy && p.get(Prop::Swimming) >= 60 { bits |= K_GILLS | K_WATER; }
    if d.habitat.in_water && p.get(Prop::Swimming) >= 60 { bits |= K_WATER; }
    if tag(sym!("mount")) || size >= 40.0 { bits |= K_MOUNT; }
    if tag(sym!("giant")) || size >= 70.0 { bits |= K_GIANT; }
    for r in &d.rules { match r.on { Trigger::Sees { .. } => bits |= K_SEES, Trigger::Hears { .. } => bits |= K_HEARS, _ => {} } }
    let cat = if tag(sym!("dark")) { CAT_DARK } else if bits & K_HUNTER != 0 { CAT_PREDATOR } else { CAT_GRAZER };
    let leg = d.body.leg_pct as f32 / 100.0;
    let (w, h): (f32, f32) = match d.body.plan {
        BodyPlan::Stalker => (0.22, 1.5), BodyPlan::Skeletal | BodyPlan::Shade => (0.2, 1.05), BodyPlan::Spider => (0.5, 0.5), BodyPlan::Centipede => (0.3, 0.6), BodyPlan::Worm => (0.3, 0.35), BodyPlan::Tentacled => (0.45, 0.9), BodyPlan::Jelly => (0.4, 0.8), BodyPlan::Mask => (0.3, 0.5), BodyPlan::Swarm => (0.5, 0.8),
        BodyPlan::Treant => (0.35, 1.5), BodyPlan::Golem => (0.45, 1.1), BodyPlan::Dragon => (0.5, 0.8), BodyPlan::Centaur => (0.35, 1.2),
        BodyPlan::Quadruped => (0.30, 0.55 + 0.3 * leg), BodyPlan::Biped => (0.25, 1.0), BodyPlan::Bird => (0.22, 0.5), BodyPlan::Fish => (0.2, 0.3), BodyPlan::Serpent => (0.25, 0.3),
        BodyPlan::Bug => (0.2, 0.3), BodyPlan::Blob => (0.4, 0.7), BodyPlan::Ray => (0.45, 0.15), BodyPlan::Crab => (0.35, 0.35), BodyPlan::Giant => (0.3, 1.0), BodyPlan::Person => (0.17, 1.0), BodyPlan::Wisp => (0.25, 0.8),
    };
    // a giant is as wide as it looks: nobody fights one from inside its ribs
    let g = (d.body.girth_pct as f32 / 100.0 - 1.0).clamp(0.0, 1.0);
    let w = if bits & K_GIANT == 0 { w } else { match d.body.plan { BodyPlan::Quadruped | BodyPlan::Golem | BodyPlan::Crab | BodyPlan::Dragon | BodyPlan::Centaur => w.max(0.40) + 0.2 * g, BodyPlan::Giant => w + 0.2 * g, _ => w } };
    Kind { hp, dmg, bits, cat, w, h, voice: d.voice }
}

/// Size, hit box and max health from the entity's current props (Size can change at run time).
pub fn refresh_body(e: &mut Entity, k: &Kind) {
    let size = e.props.get(Prop::Size) as f32; let baby = e.brain.has(bit::BABY);
    let s = (if size > 0.0 { 0.25 + 3.75 * size / 100.0 } else { 1.0 }) * if baby { 0.55 } else { 1.0 };
    e.scale = s; e.half_w = (k.w * s).clamp(0.12, if k.bits & K_GIANT != 0 { 2.3 } else { 1.3 }); e.height = (k.h * s).clamp(0.2, 6.0);
    let hp = if baby { (k.hp / 2).max(1) } else { k.hp };
    if e.hp_max != hp { e.hp = ((e.hp as u32 * hp as u32).div_ceil(e.hp_max.max(1) as u32)).min(hp as u32) as u16; e.hp_max = hp; }
}

/// Flag byte per block id for the pathfinder and for steering. Rebuilt with the registry.
pub fn block_flags(d: &BlockDef, p: &Props) -> u8 {
    use path::*;
    let mut f = 0; let fluid = p.has(Prop::Fluid);
    let solid = p.get(Prop::Solid) >= 50 && d.shape != Shape::Carpet;
    if solid { f |= P_SOLID }
        if fluid { f |= P_FLUID }
        if p.has(Prop::Climbable) { f |= P_CLIMB }
    if d.shape == Shape::Door || d.role == BlockRole::Door { f |= P_DOOR }
    if p.get(Prop::Heat) >= 40 || p.has(Prop::Corrosive) || p.get(Prop::Charged) >= 10 || p.get(Prop::Sharp) >= 20 || (fluid && p.get(Prop::Toxic) >= 30) { f |= P_HARM }
    if p.has(Prop::Alive) && !fluid && f & P_HARM == 0 && !d.tags.contains(&sym!("trunk")) && (p.has(Prop::Edible) || !solid || d.tags.contains(&sym!("grass"))) { f |= P_FOOD }
    if matches!(d.shape, Shape::Slab | Shape::Stairs) { f |= P_SEAT }
    if d.role == BlockRole::Bed { f |= P_BED }
    f
}
impl path::Grid for World {
    #[inline] fn flags(&self, p: BlockPos) -> u8 {
        let c = self.get_cell(p); if c.is_air() { return 0; }
        let f = self.creatures.lut.get(c.block().0 as usize).copied().unwrap_or(path::P_SOLID);
        if f & path::P_DOOR != 0 && c.level() & crate::villager_body::DOOR_OPEN != 0 { f & !path::P_SOLID } else { f }
    }
}

// ---------------------------------------------------------------- the player as creatures see them

/// Snapshot of the player taken once per step.
#[derive(Clone, Copy, Debug)]
pub struct Pl {
    pub pos: Vec3, pub yaw: f32, pub alive: bool,
    /// May be attacked at all (alive and in Survival).
    pub prey: bool,
    pub crouch: bool, pub props: Props,
    /// Holding food: 1 = plant food, 2 = meat.
    pub lure: u8,
    /// Metres at which the player's movement can be heard this tick.
    pub noise: f32,
    pub target: EntityId,
    /// Key of the item in the player's hand (NONE = empty or a block).
    pub held: Sym,
    /// What the player rides (the lead steers it with Seek goals).
    pub mounted: EntityId,
}
pub fn player_view(w: &World) -> Pl {
    let p = &w.player; let alive = !p.dead;
    let held = w.inv.get(p.selected).map(|s| s.thing);
    let lure = match held { Some(t) if w.reg.props(t).has(Prop::Edible) => if is_meat(&w.reg, t) { 2 } else { 1 }, _ => 0 };
    let speed = Vec3::new(p.vel.x, 0.0, p.vel.z).length();
    let noise = if !alive || p.crouching || speed < 0.5 { 0.0 } else { (speed * 1.6).min(12.0) + p.eff.get(Prop::Loud) as f32 / 4.0 };
    Pl { pos: p.pos, yaw: p.yaw, alive, prey: alive && w.settings.mode == GameMode::Survival, crouch: p.crouching, props: p.eff, lure, noise, target: p.target_entity, held: held.filter(|t| t.kind == ThingKind::Item).map(|t| t.key).unwrap_or(Sym::NONE), mounted: p.mounted }
}
pub fn is_meat(reg: &Registry, t: Thing) -> bool { let tags = reg.tags(t); tags.contains(&sym!("meat")) || tags.contains(&sym!("fish")) }

/// What a state machine needs to know about whoever it chases, follows or flees.
#[derive(Clone, Copy, Debug)]
pub struct Tgt { pub pos: Vec3, pub half_w: f32, pub height: f32, pub yaw: f32, pub fleeing: bool }
pub fn tgt(w: &World, pl: &Pl, id: EntityId) -> Option<Tgt> {
    if id.is_none() { return None; }
    if id == EntityId::PLAYER { return pl.alive.then_some(Tgt { pos: pl.pos, half_w: 0.3, height: 1.8, yaw: pl.yaw, fleeing: false }); }
    let o = w.ents.get(id)?; if o.brain.state == State::Dead { return None; }
    Some(Tgt { pos: o.pos, half_w: o.half_w, height: o.height, yaw: o.yaw, fleeing: o.brain.state == State::Flee })
}

// ---------------------------------------------------------------- small helpers

/// Stand-in left in a slot while its entity is taken out to be updated. Dead, so nobody sees or touches it.
pub fn hole(kind: EntKind, pos: Vec3) -> Entity { let mut h = Entity::new(kind, pos); h.alive = false; h }
/// Take an entity out of the list, run `f` with the world and the entity side by side, put it back.
pub fn with_entity<R>(w: &mut World, id: EntityId, f: impl FnOnce(&mut World, &mut Entity) -> R) -> Option<R> {
    let i = w.ents.slot(id)?; if !w.ents.list[i].alive { return None; }
    let (kind, pos) = (w.ents.list[i].kind, w.ents.list[i].pos);
    let mut e = std::mem::replace(&mut w.ents.list[i], hole(kind, pos));
    let r = f(w, &mut e);
    w.ents.list[i] = e;
    Some(r)
}
/// Yaw (0 = -z, positive toward +x) that looks along `d`.
#[inline] pub fn yaw_of(d: Vec3) -> f32 { d.x.atan2(-d.z) }
#[inline] pub fn dir_of(yaw: f32) -> Vec3 { let (s, c) = yaw.sin_cos(); Vec3::new(s, 0.0, -c) }
#[inline] pub fn hdist(a: Vec3, b: Vec3) -> f32 { let (x, z) = (a.x - b.x, a.z - b.z); (x * x + z * z).sqrt() }
#[inline] pub fn rot(d: Vec3, a: f32) -> Vec3 { let (s, c) = a.sin_cos(); Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c) }
/// Turn `yaw` toward `to` by at most `max` radians.
pub fn turn(yaw: f32, to: f32, max: f32) -> f32 {
    let mut d = (to - yaw) % std::f32::consts::TAU;
    if d > std::f32::consts::PI { d -= std::f32::consts::TAU } else if d < -std::f32::consts::PI { d += std::f32::consts::TAU }
    yaw + d.clamp(-max, max)
}

/// Queue a rule trigger hosted by an entity. Delivered by `flush_fires` once no entity is taken out of the list.
pub fn fire(w: &mut World, trig: &Trigger, host: EntityId, at: BlockPos, other: EntityId) {
    if host.is_none() || host == EntityId::PLAYER || w.creatures.fires.len() >= 512 { return; }
    w.creatures.fires.push(Fire::new(trig, Host::Entity(host), at).by(other));
}
pub fn flush_fires(w: &mut World) {
    if w.creatures.busy || w.creatures.fires.is_empty() { return; }
    // rules may hurt things, which queues more triggers: a few rounds, then the chain is cut
    w.creatures.busy = true;
    for _ in 0..limits::CHAIN_DEPTH {
        if w.creatures.fires.is_empty() { break; }
        let mut q = std::mem::take(&mut w.creatures.fires);
        for f in q.iter() { crate::rules::fire(w, *f); }
        q.clear();
        if w.creatures.fires.is_empty() { w.creatures.fires = q; }
    }
    w.creatures.fires.clear();
    w.creatures.busy = false;
}

/// A moment worth remembering by the world (ws-law's echo engine reads these as `EventKind::Recorded`).
/// `who` is the creature it is about; kinds are listed in docs/build/creatures.md.
pub fn note(w: &mut World, who: EntityId, at: Vec3, kind: Sym) { w.emit(BlockPos::from_vec(at), who, EventKind::Recorded { kind }); }
