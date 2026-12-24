//! OWNER: creatures agent. Creature behaviour: one property-driven state machine for every species, shipped or
//! invented at run time. Contract: docs/build/sim-internals.md. How it works and how to tune: docs/build/creatures.md.
use crate::{combat, entity::{bit, *}, path::{self, Caps, Grid, PathFinder, P_FLUID, P_FOOD, P_HARM, P_SOLID}, physics, rules::{Fire, Host}, spawn, villager_body, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_types::*;

/// Props a young animal takes from its parents (blended, +-3), and how far a line may drift from its kind.
pub const INHERITED: &[Prop] = &[Prop::Speed, Prop::Jump, Prop::Size, Prop::Strength, Prop::Armor, Prop::Sharp, Prop::Mass, Prop::Aggressive, Prop::Fearful, Prop::Social, Prop::Curious, Prop::Tameable, Prop::Smart, Prop::Senses, Prop::Stealth, Prop::Nocturnal, Prop::Hunger, Prop::Flammable, Prop::Toxic, Prop::Glow, Prop::Dread, Prop::Charm, Prop::Swimming];
pub const INHERIT_REACH: i32 = 25;

/// Ticks a creature shows its attack before it lands, and rests after.
pub const WINDUP: u16 = 8;
pub const RECOVER: u16 = 12;
/// Tier caps (performance.md 9).
pub const T0_MAX: usize = 128;
pub const T1_MAX: usize = 384;

/// Buffers reused every tick. Not saved.
#[derive(Clone, Default)]
pub struct Scratch { pub pf: PathFinder, t0: Vec<(i32, u32, u32)>, t1: Vec<(i32, u32, u32)> }

/// Global saved state of creatures (region populations, budgets...). Vec/BTreeMap only.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CreatureState {
    /// Animals that exist but are not loaded, per 64 m cell (spawn.rs).
    pub pops: BTreeMap<(i32, i32), spawn::CellPop>,
    /// What the player's animals should attack, until the tick.
    pub pet_foe: EntityId, pub pet_foe_until: u64,
    /// Doors opened by villagers, closed again at the tick.
    pub doors: Vec<(BlockPos, u64)>,
    pub burrow_tokens: u8,
    /// Packs with a den and a territory (spawn.rs).
    pub packs: Vec<spawn::Pack>,
    /// The start-of-world animals have been placed.
    pub seeded: bool,
    /// Middle and radius of where villagers live; wild hunters keep out. Radius 0 = no village loaded.
    pub village: [f32; 3], pub village_r: f32,
    /// Places where a kind was wiped out and what took its place (spawn.rs), newest last.
    pub niches: Vec<spawn::Niche>,
    /// Running totals for tests, the bench and the Director.
    pub births: u32, pub kills_by_creatures: u32, pub spawned: u32, pub folded: u32,
    #[serde(skip)] pub scratch: Scratch,
    #[serde(skip)] pub fires: Vec<Fire>,
    #[serde(skip)] pub blows: Vec<combat::Blow>,
    #[serde(skip)] pub busy: bool,
    #[serde(skip)] pub kinds: Vec<Kind>,
    #[serde(skip)] pub lut: Vec<u8>,
    #[serde(skip)] pub prev_eff: Vec<Props>,
    #[serde(skip)] pub seen_version: u32,
    #[serde(skip)] pub ready: bool,
    /// Some active law has a Sees / Hears rule on living things.
    #[serde(skip)] pub law_sees: bool, #[serde(skip)] pub law_hears: bool,
    #[serde(skip)] pub villager: Kind,
    /// The `path` block: wanderers like to walk on it.
    #[serde(skip)] pub path_block: BlockId,
}

/// Called by the lead: registry changed or world loaded. Refresh instance props and caches.
pub fn rebuild(w: &mut World) {
    let reg = w.reg.clone();
    let old = std::mem::take(&mut w.creatures.prev_eff);
    let cs = &mut w.creatures;
    cs.lut.clear(); cs.lut.extend(reg.blocks.iter().enumerate().map(|(i, d)| block_flags(d, reg.bprops(BlockId(i as u16)))));
    cs.kinds.clear(); cs.kinds.extend(reg.species.iter().enumerate().map(|(i, d)| kind_from(d, reg.eff_species.get(i).unwrap_or(&d.props))));
    cs.villager = villager_body::kind(); cs.path_block = reg.block_id(sym!("path"));
    cs.law_sees = false; cs.law_hears = false;
    for l in &w.laws_view { if !matches!(l.status, LawStatus::Active | LawStatus::Locked) { continue; } for r in &l.rules { if r.host.kinds.matches(Kinds::LIVING) { match r.rule.on { Trigger::Sees { .. } => cs.law_sees = true, Trigger::Hears { .. } => cs.law_hears = true, _ => {} } } } }
    let vdef = reg.species_ix.get(&sym!("villager")).copied();
    for e in &mut w.ents.list {
        if !e.alive { continue; }
        match e.kind {
            EntKind::Creature => {
                let Some(&d) = reg.species_ix.get(&e.species) else { e.alive = false; continue };
                let new = reg.eff_species.get(d as usize).copied().unwrap_or_default();
                // keep what is personal (ModProp, growth) and move the rest with the law
                match old.get(d as usize) { Some(o) if e.def == d => { for &p in Prop::ALL { let i = p as usize; e.props.0[i] = (new.0[i] as i16 + e.props.0[i] as i16 - o.0[i] as i16).clamp(0, 100) as u8; } } _ => if e.props == Props::EMPTY { e.props = new; } }
                e.def = d;
                refresh_body(e, &cs.kinds[d as usize]);
            }
            EntKind::Villager => { if let Some(d) = vdef { e.def = d; } }
            _ => {}
        }
    }
    cs.prev_eff = reg.eff_species.clone();
    cs.seen_version = reg.version; cs.ready = true;
    w.ents.reindex();
}

#[inline] fn mine(k: EntKind) -> bool { matches!(k, EntKind::Creature | EntKind::Villager | EntKind::Projectile) }

/// Called by the lead: tick phase "creatures / villager bodies" (all EntKind::Creature, Villager, Projectile).
pub fn step(w: &mut World) {
    if !w.creatures.ready || w.creatures.seen_version != w.reg.version || w.creatures.kinds.len() != w.reg.species.len() { rebuild(w); }
    let mut sc = std::mem::take(&mut w.creatures.scratch);
    sc.pf.begin_tick();
    if w.tick.is_multiple_of(5) { w.creatures.burrow_tokens = (w.creatures.burrow_tokens + 1).min(4); }
    assign_tiers(w, &mut sc);
    let pl = player_view(w);
    for i in 0..w.ents.list.len() {
        let e = &mut w.ents.list[i];
        if !e.alive || !mine(e.kind) { continue; }
        e.prev = e.pos; e.yaw_prev = e.yaw;
        let dt: u32 = match e.tier { 0 => 1, 1 => 4, _ => 20 };
        if dt > 1 && !(w.tick + e.id.0 as u64).is_multiple_of(dt as u64) { e.pos += Vec3::from(e.brain.coast); continue; }
        let (kind, pos) = (e.kind, e.pos);
        let mut e = std::mem::replace(&mut w.ents.list[i], hole(kind, pos));
        w.creatures.busy = true;
        match kind { EntKind::Creature => update(w, &mut e, &mut sc, &pl, dt), EntKind::Villager => villager_body::update(w, &mut e, &mut sc, &pl, dt), _ => combat::update_projectile(w, &mut e) }
        w.creatures.busy = false;
        w.ents.list[i] = e;
        if !w.creatures.blows.is_empty() { combat::apply_blows(w); }
        flush_fires(w);
    }
    villager_body::close_doors(w);
    w.creatures.scratch = sc;
}

/// Near / mid / far by Chebyshev distance to the player, with 8 m hysteresis and caps per tier.
fn assign_tiers(w: &mut World, sc: &mut Scratch) {
    let p = w.player.pos; let aim = w.player.target_entity; let mount = w.player.mounted;
    sc.t0.clear(); sc.t1.clear(); let (mut n0, mut n1) = (0usize, 0usize);
    for (i, e) in w.ents.list.iter_mut().enumerate() {
        if !e.alive || !mine(e.kind) { continue; }
        let d = (e.pos.x - p.x).abs().max((e.pos.z - p.z).abs()).max((e.pos.y - p.y).abs()) as i32;
        let pinned = d <= 16 || e.id == aim || e.target == EntityId::PLAYER || e.id == mount || e.kind == EntKind::Projectile;
        let t = if pinned || d <= 48 + if e.tier == 0 { 8 } else { 0 } { 0 } else if d <= 128 + if e.tier <= 1 { 8 } else { 0 } { 1 } else { 2 };
        if t == 0 && e.tier != 0 { e.brain.coast = [0.0; 3]; }
        e.tier = t;
        match t { 0 => { n0 += 1; if !pinned { sc.t0.push((d, e.id.0, i as u32)); } } 1 => { n1 += 1; sc.t1.push((d, e.id.0, i as u32)); } _ => {} }
    }
    if n0 > T0_MAX { sc.t0.sort_unstable(); for &(d, id, i) in sc.t0.iter().rev().take(n0 - T0_MAX) { w.ents.list[i as usize].tier = 1; n1 += 1; sc.t1.push((d, id, i)); } }
    if n1 > T1_MAX { sc.t1.sort_unstable(); for &(_, _, i) in sc.t1.iter().rev().take(n1 - T1_MAX) { w.ents.list[i as usize].tier = 2; } }
}

fn update(w: &mut World, e: &mut Entity, sc: &mut Scratch, pl: &Pl, dt: u32) {
    let Some(k) = w.creatures.kinds.get(e.def as usize).copied() else { return };
    if e.brain.state == State::Dead {
        e.brain.t = e.brain.t.saturating_add(dt as u16); e.anim = Anim::Dead; e.brain.coast = [0.0; 3];
        if e.brain.t >= 20 { e.alive = false; } else if dt == 1 { locomote(w, e, &k, Vec3::ZERO, 0.0, false); }
        return;
    }
    if !w.is_loaded(e.block_pos()) || e.pos.y < -16.0 { e.vel = Vec3::ZERO; e.brain.coast = [0.0; 3]; if e.pos.y < -16.0 { e.alive = false; } return; }
    let tk = w.tick + e.id.0 as u64;
    e.brain.t = e.brain.t.saturating_add(dt as u16); e.brain.cd = e.brain.cd.saturating_sub(dt as u16);
    if e.brain.foe.0 != 0 && w.tick >= e.brain.foe_until { e.brain.foe = EntityId::NONE; }
    // beaten low and then left alone for a while: it was spared, and it knows by whom
    if e.brain.has(bit::WAS_LOW) && w.tick > e.hurt_at + 400 {
        e.brain.set(bit::WAS_LOW, false);
        if let Some(m) = e.brain.memo.iter().filter(|m| m.what == M_HURT).max_by_key(|m| m.at).copied() && tgt(w, pl, m.who).is_some() {
            e.brain.remember(m.who, M_SPARED, w.tick); if e.brain.foe == m.who { e.brain.foe = EntityId::NONE; }
            note(w, e.id, e.pos, sym!("animal_spared"));
        }
    }
    if e.brain.has(bit::FORCED) {
        e.goal_ticks = e.goal_ticks.saturating_sub(dt as u16);
        if e.goal_ticks == 0 { e.brain.set(bit::FORCED, false); e.brain.go(State::Idle); e.target = EntityId::NONE; e.speed_pct = 100; }
    }
    if tk % 20 < dt as u64 { needs(w, e, &k); if e.brain.state == State::Dead { return; } }
    // moves agent hook: a creature in a tell, a move, a rest or a stagger is moved by moves.rs this tick
    if dt == 1 && crate::moves::drive(w, e, &k, pl) { return; }
    if tk % (if dt == 1 { 10 } else { 20 }) < dt as u64 { think(w, e, &k, pl); }
    act(w, e, &k, sc, pl, dt);
}

// ---------------------------------------------------------------- needs: hunger, age, breath, touch, breeding

fn needs(w: &mut World, e: &mut Entity, k: &Kind) {
    let mut rng = w.rng(e.id.0 as u64, 0x6e65);
    let p = e.props;
    let h = p.get(Prop::Hunger) as u32;
    if h > 0 {
        // v/100 of the bar per minute = v hundredths per 1200 ticks
        let amt = h * w.dial(Dial::HungerRate) / 100; let d = amt / 60 + (rng.below(60) < amt % 60) as u32;
        e.brain.food = e.brain.food.saturating_sub(d as u16);
        if e.brain.food == 0 && rng.below(10) == 0 { combat::hurt_ent(w, e, 1, DamageKind::Hunger, EntityId::NONE); }
    } else { e.brain.food = 10_000; }
    e.hunger_pct = (e.brain.food / 100) as u8;
    // resentment wears off only with long quiet time near the one it resents, and the cleverest never forget
    // without a kindness (feeding or sparing does that at once)
    if e.brain.resents(EntityId::PLAYER) {
        let near = !w.player.dead && w.player.pos.distance_squared(e.pos) < 40.0 * 40.0;
        if w.tick < e.hurt_at + 600 { e.brain.calm = 0; } else if near { e.brain.calm = e.brain.calm.saturating_add(20); }
        let smart = p.get(Prop::Smart) as u64;
        if smart < 60 {
            let need = w.settings.ticks_per_day() * (15 + smart) / 15 * (200 - p.get(Prop::Tameable).min(100) as u64 - p.get(Prop::Social).min(100) as u64 / 2) / 200;
            let kin = e.brain.recalls(EntityId::PLAYER, M_KIN).is_some();
            if e.brain.calm as u64 >= need * if kin { 3 } else { 1 } {
                e.brain.memo.retain(|m| !(m.who == EntityId::PLAYER && (m.what == M_HURT || m.what == M_KIN)));
                e.brain.calm = 0; note(w, e.id, e.pos, sym!("animal_forgave"));
            }
        }
    } else if e.brain.calm != 0 { e.brain.calm = 0; }
    if e.hp < e.hp_max && e.hp > 0 && e.brain.food >= 6000 && w.tick > e.hurt_at + 100 && rng.below(2) == 0 { e.hp += 1; }
    let age = w.tick.saturating_sub(e.born);
    if e.brain.has(bit::BABY) && age * w.dial(Dial::GrowthRate).max(10) as u64 / 100 >= (101 - p.get(Prop::Growth).min(100) as u64) * 240 {
        e.brain.set(bit::BABY, false); refresh_body(e, k);
        // an orphan grows up marked by it: the hunters bolder, the hunted warier
        if e.brain.has(bit::ORPHAN) { let pr = if k.bits & K_HUNTER != 0 { Prop::Aggressive } else { Prop::Fearful }; let v = (e.props.get(pr) + 20).min(95); e.props.set(pr, v); note(w, e.id, e.pos, sym!("orphan_grown")); }
    }
    let aging = p.get(Prop::Aging) as u64;
    if aging > 0 && age > (101 - aging.min(100)) * 2400 { combat::die(w, e, EntityId::NONE, DamageKind::Hunger); return; }
    if e.flags & Flag::Burning as u8 != 0 { if e.in_water { e.flags &= !(Flag::Burning as u8); } else { combat::hurt_ent(w, e, 1, DamageKind::Fire, EntityId::NONE); } }
    if e.tier <= 1 {
        let c = physics::contact(w, e.pos, e.half_w, e.height);
        e.brain.slow = c.slow_pct.max(c.sticky).min(90);
        if c.wet { e.flags &= !(Flag::Burning as u8); }
        if c.heat >= 40 && c.heat > p.get(Prop::Heat) { combat::hurt_ent(w, e, (c.heat / 20) as u16, DamageKind::Fire, EntityId::NONE); }
        if c.corrosive > 0 { combat::hurt_ent(w, e, (c.corrosive / 10).max(1) as u16, DamageKind::Poison, EntityId::NONE); }
        if c.sharp >= 20 && e.vel.length_squared() > 0.25 { combat::hurt_ent(w, e, (c.sharp / 10) as u16, DamageKind::Pierce, EntityId::NONE); }
        if c.charged >= 10 { combat::hurt_ent(w, e, (c.charged / 10) as u16, DamageKind::Shock, EntityId::NONE); }
        if c.burning && !c.wet && rng.below(100) < p.get(Prop::Flammable) as u32 { e.flags |= Flag::Burning as u8; }
        if c.healing > 0 && e.hp > 0 { e.hp = (e.hp + (c.healing / 10) as u16).min(e.hp_max); }
    }
    // breath
    let head = w.flags(BlockPos::from_vec(e.pos + Vec3::new(0.0, e.height * 0.85, 0.0))) & P_FLUID != 0;
    let choking = if k.bits & K_GILLS != 0 { !e.in_water } else { head && p.get(Prop::Swimming) < 60 && p.has(Prop::Alive) };
    if choking { e.brain.air = e.brain.air.saturating_sub(20); if e.brain.air == 0 { combat::hurt_ent(w, e, 2, DamageKind::Drown, EntityId::NONE); } } else { e.brain.air = 300; }
    if e.brain.state == State::Dead { return; }
    // the entity's own random tick (about every 64 ticks)
    if rng.below(3) == 0 {
        let sun = p.get(Prop::Sunfed) as u32;
        if sun > 0 && (w.light_at(e.block_pos()) as u32) < 15 * sun / 100 { combat::hurt_ent(w, e, 1, DamageKind::Hunger, EntityId::NONE); }
        breed(w, e, &mut rng);
    }
}

fn breed(w: &mut World, e: &mut Entity, rng: &mut Rng) {
    let br = e.props.get(Prop::Breeds) as u32;
    let hunter = w.creatures.kinds.get(e.def as usize).is_some_and(|k| k.bits & K_HUNTER != 0);
    // only the well fed breed; hunters need a full belly
    let fed: u16 = if hunter { 7000 } else { 5500 };
    if br == 0 || e.brain.has(bit::BABY) || e.brain.food < fed || w.tick < e.brain.breed_at || rng.below(1000) >= br || e.brain.state == State::Dead { return; }
    let (def, now, me) = (e.def, w.tick, e.id); let mut mate = None;
    w.ents.for_near(e.pos, 4.0, |i, o| { if mate.is_none() && o.kind == EntKind::Creature && o.def == def && o.id != me && !o.brain.has(bit::BABY) && o.brain.food >= fed && now >= o.brain.breed_at && o.brain.state != State::Dead { mate = Some(i); } });
    let Some(m) = mate else { return };
    // territory: a herd or pack only grows to the size its kind keeps; beyond that the land is taken
    let gm = w.reg.species.get(def as usize).map(|d| d.habitat.group_max.max(d.habitat.group_min)).unwrap_or(4);
    let room = if e.brain.pack != 0 { w.creatures.packs.get(e.brain.pack as usize - 1).map(|p| p.want as u32).unwrap_or(6) } else { spawn::range_room(w, gm) };
    // close by is the herd; the wider count is what the whole range can feed (three herds' worth)
    let (near_r, far_r) = (if hunter { 56.0 } else { 26.0 }, spawn::spacing(w, 96.0));
    let (mut kin, mut wide) = (1u32, 1u32); let pos = e.pos;
    w.ents.for_near(pos, far_r, |_, o| { if o.kind == EntKind::Creature && o.def == def && o.brain.state != State::Dead { wide += 1; if o.pos.distance_squared(pos) < near_r * near_r { kin += 1; } } });
    if kin >= room || wide >= room * 3 { e.brain.breed_at = now + 600; return; }
    let at = (e.pos + w.ents.list[m].pos) * 0.5;
    let Some(id) = spawn::make(w, def, at, true, true) else { return };
    let rest = now + w.settings.ticks_per_day() / 2;
    e.brain.breed_at = rest; e.brain.food -= 1500;
    let o = &mut w.ents.list[m]; o.brain.breed_at = rest; o.brain.food = o.brain.food.saturating_sub(1500);
    if e.owner.0 != 0 && let Some(c) = w.ents.get_mut(id) { c.owner = e.owner; c.persist = true; c.brain.trust = 100; }
    if e.brain.pack != 0 && let Some(c) = w.ents.get_mut(id) { c.brain.pack = e.brain.pack; c.brain.home = e.brain.home; }
    // real inheritance: the young one is its parents blended, a little changed, within reach of its kind
    let (pa, pb) = (e.props, w.ents.list[m].props);
    let (ra, rb, fa, fb, ga, gb) = (e.brain.resist, w.ents.list[m].brain.resist, e.brain.fear_item, w.ents.list[m].brain.fear_item, e.brain.generation, w.ents.list[m].brain.generation);
    let base = w.reg.eff_species.get(def as usize).copied().unwrap_or(pa);
    let grudge = e.brain.resents(EntityId::PLAYER) || w.ents.list[m].brain.resents(EntityId::PLAYER);
    let mut marked = false;
    if let Some(c) = w.ents.get_mut(id) {
        for &p in INHERITED {
            let i = p as usize; if base.0[i] == 0 && pa.0[i] == 0 && pb.0[i] == 0 { continue; }
            let mid = (pa.0[i] as i32 + pb.0[i] as i32 + rng.below(2) as i32) / 2 + rng.range(-3, 3);
            c.props.0[i] = mid.clamp((base.0[i] as i32 - INHERIT_REACH).max(if base.0[i] > 0 { 1 } else { 0 }), (base.0[i] as i32 + INHERIT_REACH).min(100)) as u8;
        }
        // what the parents survived: each resistance passes on two times in three; so does the fear of the weapon
        for b in 0..10u16 { let bitv = 1 << b; if (ra | rb) & bitv != 0 && rng.below(3) != 0 { c.brain.resist |= bitv; marked = true; } }
        let f = if fa.is_some() { fa } else { fb }; if f.is_some() && rng.below(3) != 0 { c.brain.fear_item = f; marked = true; }
        if grudge { let v = (c.props.get(Prop::Fearful) + 8).min((base.get(Prop::Fearful) as i32 + INHERIT_REACH).min(100) as u8); c.props.set(Prop::Fearful, v); }
        c.brain.generation = ga.max(gb).saturating_add(1);
        let k = w.creatures.kinds.get(def as usize).copied().unwrap_or_default(); refresh_body(c, &k); c.hp = c.hp_max;
    }
    if marked { note(w, id, at, sym!("born_marked")); }
    w.creatures.births += 1;
    w.emit(BlockPos::from_vec(at), me, EventKind::Born { who: id, species: e.species });
    w.fx(at + Vec3::Y * 0.8, sym!("hearts"), 0, 3);
}

// ---------------------------------------------------------------- think: perception and choice of state

#[derive(Default)]
struct Seen { threat: Option<(f32, EntityId)>, prey: Option<(f32, EntityId)>, enemy: Option<(f32, EntityId)>, food: Option<(f32, EntityId)>, herd_n: u32, herd_c: Vec3, alarm: EntityId, foe_seen: bool, item: bool, adult: Option<(f32, EntityId)>, sniff: Option<(f32, EntityId)>, loot: Option<(f32, EntityId)>, shield: bool, kin_on: Option<(EntityId, EntityId)>, seen: ArrayVec<EntityId, 6> }
#[inline] fn nearer(slot: &mut Option<(f32, EntityId)>, d: f32, id: EntityId) { if slot.is_none_or(|t| d < t.0) { *slot = Some((d, id)); } }
fn chase(e: &mut Entity, id: EntityId, stalk: bool) {
    if e.target != id || !matches!(e.brain.state, State::Chase | State::Attack | State::Circle | State::Stalk) { e.brain.go(if stalk { State::Stalk } else { State::Chase }); e.target = id; }
}

/// `Touched` on a creature: the player, a person or another creature stands against it. Checked twice a second, only for kinds
/// (or laws) with such a rule; the rule's own cooldown decides how often it answers. The nearest two others count.
fn touching(w: &mut World, e: &Entity, pl: &Pl) {
    let t = Trigger::Touched { by: Sel::default() }; if !w.rules.wants_ent(Kinds::CREATURE, e.def, t.index()) { return; }
    const SKIN: f32 = 0.25; let (me, pos, hw, top) = (e.id, e.pos, e.half_w, e.pos.y + e.height);
    let meets = |p: Vec3, w2: f32, h2: f32| hdist(p, pos) < hw + w2 + SKIN && p.y < top + SKIN && p.y + h2 > pos.y - SKIN;
    let at = BlockPos::from_vec(pos);
    if pl.alive && pl.mounted != me && meets(pl.pos, 0.3, 1.8) { fire(w, &t, me, at, EntityId::PLAYER); }
    let mut by = [EntityId::NONE; 2]; let mut n = 0;
    w.ents.for_near(pos, hw + 1.8, |_, o| if n < 2 && o.is_being() && o.id != me && o.brain.state != State::Dead && meets(o.pos, o.half_w, o.height) { by[n] = o.id; n += 1; });
    for id in &by[..n] { fire(w, &t, me, at, *id); }
}
fn think(w: &mut World, e: &mut Entity, k: &Kind, pl: &Pl) {
    let p = e.props; let (me, pos, my_def, owner, foe) = (e.id, e.pos, e.def, e.owner, e.brain.foe);
    let night = w.time.is_night(); let nocturnal = p.get(Prop::Nocturnal) >= 50; let off = nocturnal != night;
    let st0 = e.brain.state;
    let mut r = (p.get(Prop::Senses) as f32 / 4.0).clamp(3.0, 25.0); if st0 == State::Sleep || (nocturnal && off) { r *= 0.5; }
    let fill = e.brain.food / 100; let hungry = p.has(Prop::Hunger) && fill < 30;
    let hunter = k.bits & K_HUNTER != 0;
    let (aggr, fear) = (p.get(Prop::Aggressive), p.get(Prop::Fearful));
    let hp_pct = e.hp as u32 * 100 / e.hp_max.max(1) as u32;
    let enraged = aggr >= 75 && hp_pct + aggr as u32 > 100;
    let my_size = p.get(Prop::Size).max(1) as u32; let my_edible = p.get(Prop::Edible);
    let wants_item = p.has(Prop::Hunger) && fill < 60; let now = w.tick;
    let by_houses = owner.0 == 0 && w.creatures.village_r > 0.0 && hdist(pos, Vec3::from(w.creatures.village)) < w.creatures.village_r + 20.0;
    let mut s = Seen::default();
    {
        let kinds = &w.creatures.kinds; let reg = &w.reg;
        w.ents.for_near(pos, r, |_, o| {
            if o.brain.state == State::Dead || (o.kind == EntKind::Villager && o.brain.has(bit::DOWN)) { return; }
            let d = o.pos.distance(pos);
            if o.id != foe && d > r * (1.0 - o.props.get(Prop::Stealth) as f32 / 125.0) { return; }
            match o.kind {
                EntKind::Creature => {
                    if o.def == my_def { s.herd_n += 1; s.herd_c += o.pos; if !o.brain.has(bit::BABY) { nearer(&mut s.adult, d, o.id); }
                        if o.brain.has(bit::SHIELD) { s.shield = true; }
                        if o.target.0 != 0 && matches!(o.brain.state, State::Chase | State::Attack | State::Circle | State::Stalk) && s.kin_on.is_none() { s.kin_on = Some((o.id, o.target)); }
                        if o.brain.state == State::Flee && o.target.0 != 0 && s.alarm.is_none() { s.alarm = o.target; } return; }
                    if s.seen.len() < 4 { s.seen.push(o.id); }
                    if o.id == foe { s.foe_seen = true; }
                    if owner.0 != 0 && o.owner == owner { return; }
                    let ok = kinds.get(o.def as usize).copied().unwrap_or_default();
                    let (o_size, o_dread) = (o.props.get(Prop::Size).max(1) as u32, o.props.get(Prop::Dread));
                    let after_me = o.target == me && matches!(o.brain.state, State::Chase | State::Attack | State::Stalk | State::Circle);
                    let hunts_my_kind = ok.bits & K_HUNTER != 0 && my_edible >= 30 && my_size <= o_size * 2;
                    if after_me || hunts_my_kind || o.id == foe || (o_dread > aggr && o_dread as f32 / 8.0 >= d) { nearer(&mut s.threat, d, o.id); }
                    if hunter && o.props.get(Prop::Edible) >= 30 && o_size <= my_size * 2 && aggr > o_dread { nearer(&mut s.prey, d, o.id); }
                }
                EntKind::Villager => {
                    if s.seen.len() < 4 { s.seen.push(o.id); }
                    if o.id == foe { s.foe_seen = true; nearer(&mut s.threat, d, o.id); }
                    // by day nothing wild picks a fight where people live
                    if enraged && (night || !by_houses) { nearer(&mut s.enemy, d, o.id); }
                }
                EntKind::Item => {
                    if !s.item { s.item = true; s.seen.push(o.id); }
                    let ip = reg.props(o.stack.thing);
                    if ip.has(Prop::Edible) { nearer(&mut s.sniff, d, o.id); }
                    else if now > o.born + 100 && (ip.get(Prop::Value) as u32 + ip.get(Prop::Magic) as u32 + ip.get(Prop::Sharp) as u32 + ip.get(Prop::Glow) as u32 + ip.get(Prop::Charm) as u32) >= 20 { nearer(&mut s.loot, d, o.id); }
                    if wants_item && now > o.born + 20 && reg.props(o.stack.thing).has(Prop::Edible) && is_meat(reg, o.stack.thing) == hunter { nearer(&mut s.food, d, o.id); }
                }
                _ => {}
            }
        });
    }
    let pd = pl.pos.distance(pos);
    let p_seen = pl.alive && (foe == EntityId::PLAYER && pd < r * 1.5 || pd <= r * (1.0 - pl.props.get(Prop::Stealth) as f32 / 125.0) * if pl.crouch { 0.6 } else { 1.0 });
    e.brain.set(bit::SEES_PLAYER, p_seen && pd < (r * 0.6).max(5.0));
    if p_seen {
        if s.seen.is_full() { s.seen.remove(0); } s.seen.push(EntityId::PLAYER); // drops a neighbour, never the one item it noticed
        let dread = pl.props.get(Prop::Dread);
        let trusts = e.brain.trusts(EntityId::PLAYER);
        if foe == EntityId::PLAYER { s.foe_seen = true; nearer(&mut s.threat, pd, EntityId::PLAYER); }
        // it knows this one hurt it, or carries the thing that nearly killed it or its line
        else if (!trusts && owner != EntityId::PLAYER && (e.brain.resents(EntityId::PLAYER) || (e.brain.fear_item.is_some() && e.brain.fear_item == pl.held)) && fear + 20 > aggr) || (dread > aggr && dread as f32 / 8.0 >= pd) { nearer(&mut s.threat, pd, EntityId::PLAYER); }
        if enraged && pl.prey && aggr > dread && owner != EntityId::PLAYER && !trusts { nearer(&mut s.enemy, pd, EntityId::PLAYER); }
    }
    // rule triggers ride on this pass
    let at = BlockPos::from_vec(pos);
    if k.bits & K_SEES != 0 || w.creatures.law_sees { let t = Trigger::Sees { what: Sel::default() }; for &id in &s.seen { fire(w, &t, me, at, id); } }
    if (k.bits & K_HEARS != 0 || w.creatures.law_hears) && pl.noise > 0.0 && pd <= pl.noise && w.creatures.fires.len() < 512 {
        let mut f = Fire::new(&Trigger::Hears { min_r: 0 }, Host::Entity(me), at).by(EntityId::PLAYER); f.flag = pd.min(255.0) as u8; w.creatures.fires.push(f);
    }
    if e.tier == 0 { touching(w, e, pl); }
    // flyers keep a cruise height over whatever is below
    let flying = p.get(Prop::Flying);
    if flying >= 15 {
        let c = BlockPos::from_vec(pos); let mut gy = c.y - 24;
        for dy in 0..24 { if w.flags(c.offset(0, -dy, 0)) & (P_SOLID | P_FLUID) != 0 { gy = c.y - dy + 1; break; } }
        let mut top = gy + 1 + flying as i32 / 5;
        for y in (gy + 1)..=top { if w.flags(BlockPos::new(c.x, y, c.z)) & P_SOLID != 0 { top = (y - 2).max(gy); break; } }
        e.brain.alt = top as f32;
    }
    // one of its own stands in the way for whoever it is after: most of the pack will not go through it
    if s.shield && e.target.0 != 0 && matches!(st0, State::Chase | State::Attack | State::Circle | State::Stalk) && foe != e.target && !e.brain.resents(e.target) && w.rng(me.0 as u64, 0x7368).below(100) < p.get(Prop::Social).max(40) as u32 {
        e.brain.set(bit::FORCED, false); e.brain.go(State::Idle); e.target = EntityId::NONE; e.brain.cd = 200; e.goal_ticks = 0; return;
    }
    if e.brain.has(bit::FORCED) { return; }
    // spared by someone its own kind now hunts: it puts itself between them
    if let Some((att, victim)) = s.kin_on && e.brain.trusts(victim) && e.brain.recalls(victim, M_SPARED).is_some() && let (Some(a), Some(v)) = (tgt(w, pl, att), tgt(w, pl, victim)) {
        if !e.brain.has(bit::SHIELD) { note(w, me, pos, sym!("animal_shielded")); }
        e.brain.go(State::Guard); e.brain.set(bit::SHIELD, true); e.brain.home = BlockPos::from_vec(v.pos + (a.pos - v.pos).normalize_or_zero() * 2.5); e.target = att; e.brain.cd = 100; return;
    } else if e.brain.has(bit::SHIELD) && e.brain.cd == 0 { e.brain.set(bit::SHIELD, false); e.brain.go(State::Idle); let h = BlockPos::from_vec(pos); e.brain.home = h; }
    if e.brain.has(bit::SHIELD) { return; }
    if me == pl.mounted { if !matches!(st0, State::Idle | State::Act) { e.brain.go(State::Idle); } return; }
    let mut rng = w.rng(me.0 as u64, 0x7468);
    let fighting = matches!(st0, State::Chase | State::Attack | State::Circle | State::Stalk);
    // 1. run
    let mut flee = None;
    if fear > aggr || (s.threat.is_some_and(|t| t.1 == EntityId::PLAYER) && foe != EntityId::PLAYER && fear + 20 > aggr) { flee = s.threat.map(|t| t.1); if flee.is_none() && s.alarm.0 != 0 && rng.below(100) < p.get(Prop::Social) as u32 { flee = Some(s.alarm); } }
    else if fighting && aggr < 100 && hp_pct + aggr as u32 <= 100 { flee = Some(e.target); }
    if let Some(t) = flee {
        if st0 != State::Flee { e.brain.go(State::Flee); } else { e.brain.t = 0; }
        e.target = t; return;
    }
    if matches!(st0, State::Attack) { return; }
    // fire close by: everything that can burn or fear gets away from it
    if (p.has(Prop::Flammable) || fear > 0) && p.get(Prop::Heat) < 40 && p.has(Prop::Speed) && e.tier == 0 {
        let c = BlockPos::from_vec(pos + Vec3::Y * 0.1); let mut hot = None;
        'scan: for rr in [2, 4] { for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] { for dy in [0, -1] {
            let q = c.offset(dx * rr, dy, dz * rr); let cell = w.get_cell(q);
            if !cell.is_air() && (cell.has(Flag::Burning) || w.reg.bprops(cell.block()).get(Prop::Heat) >= 70) { hot = Some(q.center()); break 'scan; }
        } } }
        if let Some(h) = hot { if st0 != State::Flee { e.brain.go(State::Flee); } else { e.brain.t = 60; } e.target = EntityId::NONE; e.brain.set_dest(h); return; }
    }
    if st0 == State::Flee { return; }
    // thunder startles the timid
    if w.time.lightning > 0 && fear >= 50 && owner.is_none() && !matches!(st0, State::Chase | State::Stalk | State::Circle) {
        let a = rng.f32() * std::f32::consts::TAU; e.brain.go(State::Flee); e.brain.t = 60; e.target = EntityId::NONE; e.brain.set_dest(pos + Vec3::new(a.cos(), 0.0, a.sin()) * 3.0); return;
    }
    // 2. hit back
    if s.foe_seen && aggr >= fear && k.dmg > 0 { chase(e, foe, false); return; }
    // 3. tame animals serve their owner; left behind they wait, then search, and mourn the dead
    if owner.0 != 0 {
        let op = tgt(w, pl, owner); let od = op.map(|t| t.pos.distance(pos)).unwrap_or(f32::MAX);
        if owner == EntityId::PLAYER {
            let pf = w.creatures.pet_foe;
            if pf.0 != 0 && pf != me && now < w.creatures.pet_foe_until && k.dmg > 0 && tgt(w, pl, pf).is_some_and(|t| t.pos.distance(pos) < 24.0) { chase(e, pf, false); return; }
        }
        if fighting { return; }
        let day = w.settings.ticks_per_day();
        if op.is_some() && od <= 40.0 {
            if e.brain.pet != PET_WITH { e.brain.pet = PET_WITH; e.mood = Mood::Joy; e.mood_strength = 90; w.fx(pos + Vec3::Y * e.height, sym!("hearts"), 0, 6); note(w, me, pos, sym!("pet_reunited")); }
            else if e.mood == Mood::Joy && e.mood_strength > 0 { e.mood_strength = e.mood_strength.saturating_sub(5); }
            e.brain.owner_seen = now;
            if e.brain.has(bit::STAY) { e.brain.go(State::Idle); return; }
            if od > 5.0 { e.brain.go(State::Follow); e.target = owner; return; }
        } else if !hungry {
            // the owner is out of reach, dead, or gone for good
            let gone = if owner == EntityId::PLAYER { !pl.alive } else { w.ents.get(owner).is_none() };
            let phase = if gone { PET_MOURNS } else if now > e.brain.owner_seen + day { PET_SEARCHES } else { PET_WAITS };
            if e.brain.pet != phase {
                if e.brain.pet == PET_WITH { e.brain.home = BlockPos::from_vec(pos); if e.brain.owner_seen == 0 { e.brain.owner_seen = now; } }
                if gone && owner == EntityId::PLAYER { e.brain.home = BlockPos::from_vec(pl.pos); }
                e.brain.pet = phase; e.mood = if phase == PET_WAITS { Mood::Curiosity } else { Mood::Sorrow }; e.mood_strength = if phase == PET_MOURNS { 100 } else { 60 };
                note(w, me, pos, match phase { PET_WAITS => sym!("pet_waits"), PET_SEARCHES => sym!("pet_searches"), _ => sym!("pet_mourns") });
            }
            let h = e.brain.home.center(); let hd = hdist(h, pos);
            if phase == PET_SEARCHES && st0 == State::Idle && e.brain.t > 200 && let Some(d) = pick_wander(w, e, k, &mut rng, 30.0) { e.brain.go(State::Wander); e.brain.set_dest(d); return; }
            if st0 == State::Wander && phase == PET_SEARCHES && hd < 34.0 { return; }
            if hd > 2.5 { if st0 != State::Return { e.brain.go(State::Return); e.brain.set_dest(Vec3::new(h.x, e.brain.home.y as f32, h.z)); } return; }
            if st0 != State::Idle { e.brain.go(State::Idle); }
            e.brain.set(bit::SIT, true);
            if phase == PET_MOURNS && e.tier == 0 && rng.below(60) == 0 { w.sound(pos, k.voice, 0.7, 0.7); w.fx(pos + Vec3::Y * e.height, sym!("tears"), 0, 2); }
            return;
        }
    }
    // 4. rage
    if let Some((_, t)) = s.enemy { chase(e, t, false); return; }
    // 5. hunt
    if hunter && let Some((d, t)) = s.prey && (hungry || (fill < 50 && d < 6.0)) {
        chase(e, t, d > 8.0 && p.has(Prop::Stealth)); return;
    }
    if fighting { return; }
    // a hungry hunter with nothing in sight leaves its range to look for prey
    if hunter && hungry && owner.is_none() && e.brain.pack == 0 && matches!(st0, State::Idle | State::Sleep) && e.brain.t > 40 && p.has(Prop::Speed)
        && let Some(d) = pick_wander(w, e, k, &mut rng, 28.0) { e.brain.home = BlockPos::from_vec(e.pos); e.brain.go(State::Wander); e.brain.set_dest(d); return; }
    // 6. food lying about
    if let Some((_, t)) = s.food { if st0 != State::Take || e.target != t { e.brain.go(State::Take); e.target = t; } return; }
    if st0 == State::Take { return; }
    // bright, strange and precious things get carried off by the curious; the clever ones use them
    if let Some((_, it)) = s.loot && e.stack.is_empty() && e.brain.cd == 0 && p.get(Prop::Curious) >= 50 && p.has(Prop::Speed) && owner.is_none() {
        e.brain.go(State::Take); e.brain.set(bit::CURIO, true); e.target = it; return;
    }
    // the young keep to a grown one of their kind
    if e.brain.has(bit::BABY) && let Some((d, a)) = s.adult && (d > 3.5 || (st0 == State::Follow && e.target == a && d > 2.0)) && fill >= 30 {
        if st0 != State::Follow || e.target != a { e.brain.go(State::Follow); e.target = a; }
        return;
    }
    // rain, snow and storms: land animals wait under a roof or a tree if one is near
    let wet_out = matches!(w.time.weather, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow) && k.bits & (K_WATER | K_GIANT) == 0 && p.get(Prop::Swimming) < 60 && !p.has(Prop::Wet) && owner.is_none() && flying < 60;
    if wet_out && !hungry && !matches!(st0, State::Seek | State::Follow) && e.tier == 0 {
        let here = BlockPos::from_vec(pos + Vec3::Y * 0.1);
        if !w.sees_sky(here) { if !matches!(st0, State::Idle | State::Sleep) { e.brain.go(State::Idle); } e.brain.set(bit::SHELTER, true); if !off { return; } }
        else if e.brain.cd == 0 {
            e.brain.cd = 60;
            for _ in 0..6 {
                let q = here.offset(rng.range(-10, 10), 1, rng.range(-10, 10));
                if let Some(q) = path::settle(w, q, &Caps::BEAST) && !w.sees_sky(q) && w.flags(q) & P_FLUID == 0 { e.brain.go(State::Seek); e.brain.set(bit::SHELTER, true); e.brain.set_dest(Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)); return; }
            }
        }
    }
    if st0 == State::Seek && e.brain.has(bit::SHELTER) { return; }
    // 7. sleep through the off hours
    let calm = s.threat.is_none() && now > e.hurt_at + 200;
    let sleepy = off && calm && k.bits & K_GILLS == 0 && (!p.has(Prop::Hunger) || fill >= if hunter { 50 } else { 15 }) && owner.is_none();
    if sleepy && st0 != State::Sleep && p.get(Prop::Social) >= 30 && s.herd_n > 0 && e.brain.t < 400 {
        // herds bed down together
        let c = s.herd_c / s.herd_n as f32;
        if hdist(c, pos) > 2.5 + e.half_w * 2.0 { if st0 != State::Herd { e.brain.go(State::Herd); e.brain.set_dest(c); } return; }
    }
    if sleepy { if st0 != State::Sleep && (e.on_ground || e.in_water || flying >= 15) { e.brain.go(State::Sleep); }
        if e.brain.state == State::Sleep { return; } }
    else if st0 == State::Sleep { e.brain.go(State::Idle); }
    // 8. graze
    if !hunter && p.has(Prop::Hunger) && (fill < 60 || (st0 == State::Graze && fill < 90)) {
        if st0 == State::Graze { return; }
        if let Some(d) = find_food(w, e, &mut rng) { e.brain.go(State::Graze); e.brain.set_dest(d); return; }
    } else if st0 == State::Graze { e.brain.go(State::Idle); }
    // 9. follow food in the player's hand
    let lured = pl.alive && pl.lure != 0 && pd < 8.0 && p.has(Prop::Tameable) && (pl.lure == 2) == hunter;
    if lured { if st0 != State::Follow { e.brain.go(State::Follow); } e.target = EntityId::PLAYER; e.brain.set(bit::CURIO, false); return; }
    // 10. curiosity
    if st0 == State::Follow {
        if e.target == owner && owner.0 != 0 && pd > 3.0 { return; }
        if e.brain.has(bit::BABY) && s.adult.is_some_and(|a| a.1 == e.target && a.0 > 2.0) { return; }
        if e.brain.has(bit::CURIO) && e.brain.t < 120 && p_seen { return; }
        e.brain.go(State::Idle); e.brain.cd = 100;
    }
    let cur = p.get(Prop::Curious) as u32;
    let in_village = w.creatures.village_r > 0.0 && hdist(pl.pos, Vec3::from(w.creatures.village)) < w.creatures.village_r + 20.0;
    if cur > 0 && p_seen && pd > 4.0 && e.brain.cd == 0 && fear as u32 <= cur && !(hunter && in_village) && rng.below(400) < cur * if e.brain.trusts(EntityId::PLAYER) { 4 } else { 1 } { e.brain.go(State::Follow); e.brain.set(bit::CURIO, true); e.target = EntityId::PLAYER; return; }
    let vr = w.creatures.village_r; let village = Vec3::from(w.creatures.village);
    let pack = e.brain.pack as usize;
    let range = if pack != 0 { w.creatures.packs.get(pack - 1).map(|p| p.r as f32).unwrap_or(40.0) } else { 40.0 };
    // wild hunters keep clear of where people live
    if hunter && vr > 0.0 && owner.is_none() && (!enraged || !night) && hdist(village, pos) < vr + 20.0 && st0 != State::Return {
        let away = (Vec3::new(pos.x - village.x, 0.0, pos.z - village.z)).normalize_or_zero();
        let h = e.brain.home.center(); let d = if hdist(h, village) > vr + 30.0 { h } else { pos + away * 30.0 };
        e.brain.go(State::Return); e.brain.set_dest(d); return;
    }
    // a pack shows itself at the edge of its wood at dusk, on the side the people are on
    if pack != 0 && w.time.phase == Phase::Dusk && matches!(st0, State::Idle | State::Wander | State::Herd) && let Some(pk) = w.creatures.packs.get(pack - 1) {
        let c = pk.center.center(); let toward = if vr > 0.0 { village } else { pl.pos };
        let dir = Vec3::new(toward.x - c.x, 0.0, toward.z - c.z).normalize_or_zero();
        let side = rot(dir, ((me.0 % 7) as f32 - 3.0) * 0.16);
        let edge = c + side * (pk.r as f32 * 0.82);
        if hdist(edge, pos) > 6.0 { if let Some(q) = path::settle(w, BlockPos::from_vec(Vec3::new(edge.x, pos.y + 2.0, edge.z)), &Caps::BEAST).or_else(|| w.stand_y(edge.x.floor() as i32, edge.z.floor() as i32).map(|y| BlockPos::new(edge.x.floor() as i32, y, edge.z.floor() as i32))) { e.brain.go(State::Wander); e.brain.set_dest(Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)); return; } }
        else { if st0 != State::Idle { e.brain.go(State::Idle); }
            if e.tier == 0 && rng.below(40) == 0 { w.sound(pos, k.voice, 1.0, 0.9); } return; }
    }
    // 11. herd
    let social = p.get(Prop::Social);
    if social > 0 && s.herd_n > 0 && st0 != State::Herd {
        let c = s.herd_c / s.herd_n as f32;
        if hdist(c, pos) > 16.0 - social as f32 / 10.0 { e.brain.go(State::Herd); e.brain.set_dest(c); return; }
    }
    // 12. home range
    let home = e.brain.home.center();
    if st0 != State::Return && owner.is_none() && hdist(home, pos) > range { e.brain.go(State::Return); e.brain.set_dest(home); return; }
    // a sniff at food somebody dropped
    if let Some((d, it)) = s.sniff && st0 == State::Idle && d > 1.2 && e.brain.cd == 0 && rng.below(200) < p.get(Prop::Curious) as u32 + 20 && let Some(ip) = w.ents.get(it).map(|o| o.pos) {
        e.brain.go(State::Seek); e.brain.set_dest(ip); e.brain.look_at = it; e.brain.cd = 200; return;
    }
    // small idle habits: settle down for a while, preen or nibble
    if st0 == State::Idle {
        if e.brain.bits & (bit::SIT | bit::PREEN) != 0 { if e.brain.t > 260 || s.threat.is_some() { e.brain.bits &= !(bit::SIT | bit::PREEN); } else if rng.below(4) != 0 { return; } }
        else if e.on_ground && e.brain.t > 30 { match rng.below(24) { 0 if !hunter || fill >= 50 => { e.brain.set(bit::SIT, true); return; } 1 | 2 => { e.brain.set(bit::PREEN, true); return; } _ => {} } }
        if e.brain.has(bit::SHELTER) { return; }
    }
    // 13. amble
    if st0 == State::Idle && e.brain.t > 40 + (me.0 % 7) as u16 * 20 && p.has(Prop::Speed) && rng.below(3) == 0
        && let Some(d) = pick_wander(w, e, k, &mut rng, if flying >= 15 { 16.0 } else { 9.0 }) { e.brain.go(State::Wander); e.brain.set_dest(d); }
}

/// A living block to eat within a few steps: a plant at the feet or turf under them.
fn find_food(w: &World, e: &Entity, rng: &mut Rng) -> Option<Vec3> {
    let c = BlockPos::from_vec(e.pos + Vec3::Y * 0.1);
    for i in 0..10 {
        let (dx, dz) = if i == 0 { (0, 0) } else { (rng.range(-4, 4), rng.range(-4, 4)) };
        for dy in [0, -1, 1] {
            let q = c.offset(dx, dy, dz); let f = w.flags(q);
            if f & P_FOOD != 0 && f & P_SOLID == 0 { return Some(Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)); }
            if f & (P_SOLID | P_FLUID | P_HARM) == 0 && w.flags(q.down()) & P_FOOD != 0 { return Some(Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)); }
        }
    }
    None
}

fn pick_wander(w: &World, e: &Entity, k: &Kind, rng: &mut Rng, range: f32) -> Option<Vec3> {
    let home = e.brain.home.center(); let pack_r = if e.brain.pack != 0 { w.creatures.packs.get(e.brain.pack as usize - 1).map(|p| p.r as f32 * 0.75) } else { None };
    let far = hdist(home, e.pos) > pack_r.unwrap_or(24.0) && e.owner.is_none(); let mut fallback = None;
    let shy = k.bits & K_HUNTER != 0 && e.owner.is_none() && w.creatures.village_r > 0.0;
    for _ in 0..4 {
        let a = rng.f32() * std::f32::consts::TAU; let d = rng.frange(3.0, range);
        let mut t = e.pos + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
        if far { t = e.pos + (home - e.pos).normalize_or_zero() * d; t.y = e.pos.y; }
        let c = BlockPos::from_vec(t + Vec3::Y * 0.1);
        if !w.is_loaded(c) { continue; }
        if shy && hdist(t, Vec3::from(w.creatures.village)) < w.creatures.village_r + 24.0 { continue; }
        if k.bits & K_WATER != 0 {
            for dy in [0, -1, 1, -2] { let q = c.offset(0, dy, 0); if w.flags(q) & P_FLUID != 0 && (w.flags(q.up()) & P_FLUID != 0 || dy <= 0) { return Some(Vec3::new(q.x as f32 + 0.5, q.y as f32 + 0.2, q.z as f32 + 0.5)); } }
            continue;
        }
        if e.props.get(Prop::Flying) >= 15 { return Some(t); }
        if let Some(q) = path::settle(w, c, &Caps::BEAST) && w.flags(q) & P_FLUID == 0 {
            let v = Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5);
            // trodden paths are easy going: take one if it is on offer
            if !w.creatures.path_block.is_air() && w.block(q.down()) == w.creatures.path_block { return Some(v); }
            if fallback.is_none() { fallback = Some(v); }
        }
    }
    fallback
}

// ---------------------------------------------------------------- act: run the state, steer, move

fn act(w: &mut World, e: &mut Entity, k: &Kind, sc: &mut Scratch, pl: &Pl, dt: u32) {
    let p = e.props; let st = e.brain.state;
    let nocturnal = p.get(Prop::Nocturnal) >= 50;
    let mut speed = 8.0 * p.get(Prop::Speed) as f32 / 100.0 * (100 - e.brain.slow.min(90)) as f32 / 100.0;
    if nocturnal && !w.time.is_night() { speed *= 0.5; }
    if e.brain.has(bit::BABY) { speed *= 0.8; }
    if e.brain.has(bit::FORCED) { speed *= e.speed_pct as f32 / 100.0; }
    let flyer = p.get(Prop::Flying) >= 15;
    // (destination, fraction of full speed, stop within)
    let mut go: Option<(Vec3, f32, f32)> = None; let mut face: Option<Vec3> = None; let mut anim = Anim::Idle; let mut fleeing = false;
    let giant = k.bits & K_GIANT != 0; let windup = if giant { WINDUP * 2 + 4 } else { WINDUP };
    if st != State::Seek { e.brain.look_at = match st { State::Chase | State::Attack | State::Stalk | State::Circle | State::Follow | State::Take => e.target, _ => EntityId::NONE }; }
    match st {
        State::Dead => {}
        State::Idle => {
            if e.brain.has(bit::SIT) { anim = Anim::Sit; } else if e.brain.has(bit::PREEN) && (e.brain.t / 20) % 3 != 2 { anim = Anim::Eat; }
            // watches the player go by
            if e.brain.has(bit::SEES_PLAYER) && pl.alive { face = Some(pl.pos + Vec3::Y * 1.5); e.brain.look_at = EntityId::PLAYER; }
        }
        State::Sleep => anim = Anim::Sleep,
        State::Act => { anim = match e.goal { GoalKind::Worship => Anim::Worship, GoalKind::Work => Anim::Work, GoalKind::Sleep => Anim::Sleep, GoalKind::Graze => Anim::Eat, _ => Anim::Idle }; }
        State::Wander | State::Herd | State::Return | State::Seek => {
            let d = e.brain.dest(); let frac = if st == State::Seek || st == State::Return && e.brain.has(bit::FORCED) { 0.7 } else { 0.4 };
            // blocked on the way (a den mouth, a fence): find a way round before giving up
            if e.brain.stuck > 8 && e.brain.route.is_empty() && w.tick >= e.brain.repath_at && e.half_w < 0.8 { unstick(w, e, sc, d, 0); }
            if hdist(d, e.pos) < 0.9 || e.brain.t > 600 || (e.brain.stuck > 30 && st != State::Seek) { e.brain.go(if st == State::Seek && e.brain.has(bit::FORCED) { State::Act } else { State::Idle }); e.brain.stuck = 0; }
            else { go = Some((d, frac, 0.0)); }
        }
        State::Graze => {
            let d = e.brain.dest();
            if hdist(d, e.pos) > 1.2 && !e.brain.has(bit::EATING) { if e.brain.t > 200 || e.brain.stuck > 30 { e.brain.go(State::Idle); } else { go = Some((d, 0.4, 0.0)); } }
            else {
                if !e.brain.has(bit::EATING) { e.brain.set(bit::EATING, true); e.brain.t = 0; }
                anim = Anim::Eat; face = Some(d);
                if e.brain.t >= 40 { eat_block(w, e, BlockPos::from_vec(d + Vec3::Y * 0.1)); }
            }
        }
        State::Take => match tgt_item(w, e.target) {
            Some(ip) => {
                if ip.distance(e.pos) < e.half_w + 0.9 { take_item(w, e, k); } else if e.brain.t > 300 { e.brain.go(State::Idle); } else { go = Some((ip, 0.7, 0.0)); }
            }
            None => { let carrying = e.brain.has(bit::CARRY); e.brain.go(if carrying { State::Return } else { State::Idle }); if carrying { let h = e.brain.home.center(); e.brain.set_dest(h); } }
        },
        State::Flee => {
            fleeing = true;
            let from = tgt(w, pl, e.target).map(|t| t.pos).unwrap_or(if e.brain.has(bit::FORCED) && e.goal_at != BlockPos::default() { e.goal_at.center() } else { e.brain.dest() });
            let mut away = e.pos - from; away.y = 0.0;
            let away = if away.length_squared() < 0.01 { dir_of(e.yaw) } else { away.normalize() };
            if e.brain.stuck > 12 { e.brain.avoid = if e.id.0 & 1 == 0 { 2 } else { -2 }; e.brain.stuck = 0; }
            go = Some((e.pos + away * 8.0, 1.0, 0.0));
            if !e.brain.has(bit::FORCED) && e.brain.t > 100 { e.brain.go(State::Idle); e.target = EntityId::NONE; }
        }
        State::Stalk | State::Chase | State::Circle | State::Attack => match tgt(w, pl, e.target) {
            None => { e.brain.go(State::Idle); e.target = EntityId::NONE; e.brain.cd = 20; }
            Some(t) => {
                let d = hdist(t.pos, e.pos); let reach = e.half_w + t.half_w + 0.9; let dy = (t.pos.y - e.pos.y).abs();
                face = Some(t.pos);
                match st {
                    State::Stalk => { if d < 6.0 || t.fleeing || e.brain.t > 300 { e.brain.go(State::Chase); } go = Some((t.pos, 0.35, reach * 0.8)); }
                    State::Circle => {
                        let side = if e.id.0 & 1 == 0 { 1.0 } else { -1.0 };
                        let out = (e.pos - t.pos).normalize_or_zero(); let tang = rot(Vec3::new(out.x, 0.0, out.z), side * 1.2);
                        go = Some((t.pos + tang * 4.5, 0.8, 0.0));
                        let behind = dir_of(t.yaw).dot(Vec3::new(out.x, 0.0, out.z)) < -0.3;
                        if e.brain.t > 30 + (e.id.0 % 40) as u16 || (behind && e.brain.t > 10) || t.fleeing { e.brain.go(State::Chase); e.brain.set(bit::STRUCK, true); }
                    }
                    State::Chase => {
                        if d <= reach && dy < e.height.max(t.height) + 0.5 && e.brain.cd == 0 {
                            e.brain.go(State::Attack);
                            if e.tier == 0 { w.sound(e.pos, if k.voice.is_some() { k.voice } else { sym!("growl") }, if giant { 1.0 } else { 0.8 }, if giant { 0.6 } else { 1.0 }); if giant { w.fx(t.pos, sym!("dust"), 0, 10); w.render.push(RenderEvent::Shake { at: e.pos, power: 0.15 }); } }
                        } else {
                            // packs circle before they close in
                            if p.get(Prop::Social) >= 50 && k.bits & K_HUNTER != 0 && !e.brain.has(bit::STRUCK) && d < 7.0 && d > reach + 1.5 && !t.fleeing && !e.id.0.is_multiple_of(3) { e.brain.state = State::Circle; e.brain.t = 0; }
                            go = Some((t.pos, 1.0, reach * 0.7));
                            let vr = w.creatures.village_r;
                            let shy = vr > 0.0 && e.target != EntityId::PLAYER && e.owner.is_none() && !e.brain.has(bit::FORCED) && p.get(Prop::Aggressive) < 75 && e.brain.foe != e.target && hdist(t.pos, Vec3::from(w.creatures.village)) < vr + 8.0;
                            let lost = d > 48.0 || shy || (!e.brain.has(bit::FORCED) && e.brain.t > 500);
                            if lost { e.brain.go(State::Idle); e.target = EntityId::NONE; e.brain.cd = 60; }
                            else if e.brain.stuck > 10 { unstick(w, e, sc, t.pos, dt); }
                        }
                    }
                    _ => {
                        anim = Anim::Attack;
                        // it keeps closing in while it winds up, so running prey is still caught; side-stepping works
                        // the giants plant their feet for the blow: step out of reach and it misses
                        if e.brain.t <= windup && !giant { go = Some((t.pos, 1.0, reach * 0.5)); }
                        if e.brain.t >= windup && !e.brain.has(bit::STRUCK) { e.brain.set(bit::STRUCK, true); strike(w, e, k, pl, &t, reach); if giant && e.tier == 0 { w.render.push(RenderEvent::Shake { at: e.pos, power: 0.4 }); w.fx(e.pos + dir_of(e.yaw) * reach, sym!("dust"), 0, 12); } }
                        if e.brain.t >= windup + RECOVER + if giant { 14 } else { 0 } { e.brain.state = State::Chase; e.brain.t = 0; e.brain.cd = if giant { 20 } else { 6 }; }
                    }
                }
            }
        },
        State::Follow => match tgt(w, pl, e.target) {
            None => e.brain.go(State::Idle),
            Some(t) => {
                let d = hdist(t.pos, e.pos); let keep = if e.brain.has(bit::CURIO) { 3.0 } else { 2.2 } + t.half_w + e.half_w;
                face = Some(t.pos);
                if d > keep { go = Some((t.pos, if d > 8.0 { 1.0 } else { 0.55 }, keep * 0.9)); if e.brain.stuck > 10 { unstick(w, e, sc, t.pos, dt); } }
            }
        },
        State::Guard => {
            let h = e.brain.home.center(); let shield = e.brain.has(bit::SHIELD);
            if hdist(h, e.pos) > if shield { 1.0 } else { 3.0 } { go = Some((h, if shield { 1.0 } else { 0.5 }, 0.6)); }
            if shield && let Some(t) = tgt(w, pl, e.target) { face = Some(t.pos); anim = Anim::Attack; }
        }
    }
    let st = e.brain.state;
    let airborne = flyer && (matches!(st, State::Wander | State::Herd | State::Return | State::Flee | State::Stalk | State::Chase | State::Circle | State::Follow | State::Take | State::Guard) || (st == State::Seek && e.id == pl.mounted));
    e.brain.set(bit::AIRBORNE, airborne);
    let (mut dir, mut frac) = (Vec3::ZERO, 0.0);
    if let Some((dest, f, stop)) = go && hdist(dest, e.pos) > stop.max(0.05) { dir = steer(w, e, k, dest, fleeing, airborne, dt); frac = f; }
    else if go.is_none() { e.brain.avoid = 0; }
    if airborne { let aim = match st { State::Chase | State::Take | State::Follow => go.map(|g| g.0.y + 0.4).unwrap_or(e.brain.alt), _ => e.brain.alt }; dir.y = ((aim - e.pos.y) * 0.5).clamp(-1.0, 1.0); }
    // soft separation: bodies that overlap drift apart instead of stacking
    if dt == 1 && !airborne && !matches!(st, State::Attack | State::Dead) {
        if (w.tick + e.id.0 as u64) & 3 == 0 {
            let (pos, hw, tg, me) = (e.pos, e.half_w, e.target, e.id.0); let mut push = Vec3::ZERO;
            w.ents.for_near(pos, hw + 1.4, |_, o| {
                if !o.is_being() || o.id == tg || o.brain.state == State::Dead || (o.pos.y - pos.y).abs() > 1.5 { return; }
                let min = hw + o.half_w; let d = hdist(o.pos, pos);
                if d >= min { return; }
                let away = if d > 0.02 { Vec3::new(pos.x - o.pos.x, 0.0, pos.z - o.pos.z) / d } else { dir_of((me % 64) as f32 * 0.1) };
                push += away * ((min - d) / min);
            });
            e.brain.sep = [push.x.clamp(-1.5, 1.5), push.z.clamp(-1.5, 1.5)];
        }
        let sp = Vec3::new(e.brain.sep[0], 0.0, e.brain.sep[1]);
        if sp.length_squared() > 0.0004 {
            if frac > 0.0 { let y = dir.y; let m = Vec3::new(dir.x, 0.0, dir.z) + sp * 0.8; if m.length_squared() > 0.01 { dir = m.normalize(); dir.y = y; } }
            else if !matches!(st, State::Sleep) || sp.length_squared() > 0.09 { dir = sp.normalize(); frac = 0.25f32.max(1.5 / speed.max(1.0)).min(1.0); }
        }
    } else { e.brain.sep = [0.0; 2]; }
    let dir = room(w, e, k, dir);
    if dt == 1 { locomote(w, e, k, dir, speed * frac, airborne); } else { snap_move(w, e, k, dir, speed * frac, dt, airborne); }
    // the ground feels a giant walk
    if giant && e.tier == 0 && e.on_ground && e.vel.x * e.vel.x + e.vel.z * e.vel.z > 0.2 && (w.tick + e.id.0 as u64).is_multiple_of(14) {
        let power = (p.get(Prop::Mass) as f32 / 100.0 * e.scale / 6.0).clamp(0.04, 0.5);
        w.render.push(RenderEvent::Shake { at: e.pos, power }); w.sound(e.pos, sym!("step_stone"), 1.0, 0.45); w.fx(e.pos, sym!("dust"), 0, 4);
    }
    // turn the way it goes, or toward what it watches
    let look = if frac > 0.0 && (dir.x != 0.0 || dir.z != 0.0) { Some(yaw_of(dir)) } else { face.map(|f| f - e.pos).filter(|d| d.x * d.x + d.z * d.z > 0.01).map(yaw_of) };
    if let Some(y) = look { e.yaw = turn(e.yaw, y, 0.35 * dt as f32); }
    if anim == Anim::Idle {
        let v = (e.vel.x * e.vel.x + e.vel.z * e.vel.z).sqrt();
        anim = if airborne && !e.on_ground { Anim::Fly } else if e.in_water && e.brain.depth > 40 { Anim::Swim } else if v > 0.55 * (8.0 * p.get(Prop::Speed) as f32 / 100.0).max(0.5) { Anim::Run } else if v > 0.15 { Anim::Walk } else { Anim::Idle };
    }
    e.anim = anim;
    if !e.brain.has(bit::FORCED) {
        e.goal = match e.brain.state { State::Chase | State::Attack | State::Stalk | State::Circle => GoalKind::Attack, State::Flee => GoalKind::Flee, State::Graze => GoalKind::Graze, State::Sleep => GoalKind::Sleep, State::Follow => GoalKind::Follow, State::Wander | State::Herd => GoalKind::Wander, State::Return => GoalKind::Return, State::Take => GoalKind::Take, State::Guard => GoalKind::Guard, _ => GoalKind::Idle };
    }
}

fn eat_block(w: &mut World, e: &mut Entity, at: BlockPos) {
    let mut q = at; let mut f = w.flags(q);
    if f & P_FOOD == 0 { q = at.down(); f = w.flags(q); }
    if f & P_FOOD == 0 { e.brain.go(State::Idle); return; }
    let cell = w.get_cell(q); let bp = *w.reg.bprops(cell.block());
    e.brain.feed(bp.get(Prop::Edible).max(20));
    if bp.get(Prop::Healing) > 0 { e.hp = (e.hp + (bp.get(Prop::Healing) / 10) as u16).min(e.hp_max); }
    if bp.get(Prop::Toxic) > 0 { combat::hurt_ent(w, e, (bp.get(Prop::Toxic) / 10).max(1) as u16, DamageKind::Poison, EntityId::NONE); }
    let mut rng = w.rng(e.id.0 as u64, 0x6561);
    if w.settings.rules.creatures_grief {
        // plants get eaten down now and then; turf wears to its withered form under heavy grazing
        if f & P_SOLID == 0 { if rng.below(100) < 15 { w.set_cell(q, Cell::AIR); } }
        else if rng.below(100) < 4 { let to = w.reg.form(cell.block(), Form::Withered); if to != cell.block() { w.set_block(q, to); } }
    }
    if w.creatures.fires.len() < 512 { w.creatures.fires.push(Fire::new(&Trigger::Eaten, Host::Cell(q), q).by(e.id)); }
    if e.tier == 0 && rng.below(3) == 0 { w.sound(e.pos, sym!("eat"), 0.4, 1.0); }
    e.brain.t = 0;
    if e.brain.food >= 9000 { e.brain.go(State::Idle); }
}

fn tgt_item(w: &World, id: EntityId) -> Option<Vec3> { w.ents.get(id).filter(|o| o.kind == EntKind::Item && !o.stack.is_empty()).map(|o| o.pos) }

/// Reached a dropped stack: eat one if it is food, else carry it home (magpies, shorepinchers).
fn take_item(w: &mut World, e: &mut Entity, k: &Kind) {
    let Some(o) = w.ents.get_mut(e.target) else { e.brain.go(State::Idle); return };
    let thing = o.stack.thing; let ip = w.reg.props(thing);
    let hunter = k.bits & K_HUNTER != 0;
    if ip.has(Prop::Edible) && e.props.has(Prop::Hunger) && is_meat(&w.reg, thing) == hunter {
        let Some(o) = w.ents.get_mut(e.target) else { return };
        o.stack.count -= 1; if o.stack.count == 0 { o.alive = false; }
        e.brain.feed(ip.get(Prop::Edible)); e.hp = (e.hp + (ip.get(Prop::Healing) / 10) as u16).min(e.hp_max);
        if ip.get(Prop::Toxic) > 0 { combat::hurt_ent(w, e, (ip.get(Prop::Toxic) / 10).max(1) as u16, DamageKind::Poison, EntityId::NONE); }
        fire(w, &Trigger::Ate { what: Sel::default() }, e.id, e.block_pos(), e.target);
        if e.tier == 0 { w.sound(e.pos, sym!("eat"), 0.5, 1.0); }
        e.brain.go(State::Idle); e.target = EntityId::NONE;
    } else if (e.brain.has(bit::FORCED) || e.brain.has(bit::CURIO)) && !e.brain.has(bit::CARRY) && e.stack.is_empty() {
        let Some(o) = w.ents.get_mut(e.target) else { return };
        e.stack = std::mem::take(&mut o.stack); o.alive = false;
        note(w, e.id, e.pos, sym!("animal_took_item"));
        e.brain.go(State::Return); e.brain.set(bit::CARRY, true); let h = e.brain.home.center(); e.brain.set_dest(h); e.target = EntityId::NONE;
    } else { e.brain.go(State::Idle); e.target = EntityId::NONE; }
}

/// The blow lands now, if the target is still in reach and in front.
fn strike(w: &mut World, e: &Entity, k: &Kind, pl: &Pl, t: &Tgt, reach: f32) {
    let to = Vec3::new(t.pos.x - e.pos.x, 0.0, t.pos.z - e.pos.z); let d = to.length();
    let ok = d <= reach + 0.5 && (t.pos.y - e.pos.y).abs() < e.height.max(t.height) + 0.6 && (d < 0.3 || dir_of(e.yaw).dot(to / d) > 0.1);
    if !ok { return; }
    let mut dmg = k.dmg as u32; if e.brain.has(bit::BABY) { dmg /= 2; }
    if dmg == 0 || (e.target == EntityId::PLAYER && !pl.prey) || w.creatures.blows.len() >= 256 { return; }
    // a clever animal uses what it carries
    let ip = if !e.stack.is_empty() && e.props.get(Prop::Smart) >= 30 { w.reg.props(e.stack.thing) } else { Props::EMPTY };
    dmg += ip.get(Prop::Sharp) as u32 / 10 + ip.get(Prop::Strength) as u32 / 5;
    let kind = if e.props.get(Prop::Sharp).max(ip.get(Prop::Sharp)) >= 15 { DamageKind::Pierce } else { DamageKind::Blunt };
    w.creatures.blows.push(combat::Blow { who: e.target, by: e.id, amount: dmg as u16, kind, toxic: e.props.get(Prop::Toxic) });
}

/// Blocked while going somewhere that matters: dig if it can, else ask for a path.
fn unstick(w: &mut World, e: &mut Entity, sc: &mut Scratch, to: Vec3, dt: u32) {
    let burrow = e.props.get(Prop::Burrow);
    if burrow > 0 && w.settings.rules.creatures_grief && w.creatures.burrow_tokens > 0 && e.brain.cd == 0 && dt == 1 {
        let d = (to - e.pos).normalize_or_zero();
        let base = BlockPos::from_vec(e.pos + Vec3::new(d.x, 0.0, d.z) * (e.half_w + 0.6) + Vec3::Y * 0.1);
        for q in [base, base.up(), if to.y < e.pos.y - 0.5 { base.down() } else { base.offset(0, 2, 0) }] {
            let c = w.get_cell(q); if c.is_air() || !w.is_loaded(q) { continue; }
            let bp = w.reg.bprops(c.block()); let hard = bp.get(Prop::Hard);
            if bp.get(Prop::Solid) >= 50 && hard <= burrow && hard < 100 && w.reg.block(c.block()).role == BlockRole::None {
                let def_key = w.reg.block(c.block()).key;
                w.set_cell(q, Cell::AIR); w.creatures.burrow_tokens -= 1; e.brain.cd = 20; e.brain.stuck = 0;
                w.emit(q, e.id, EventKind::BlockBroken { block: def_key });
                w.fx(q.center(), sym!("crumble"), 0, 4);
                return;
            }
        }
    }
    // giants do not thread through doorways and lanes: no route, they go round or stay out
    if e.brain.route.is_empty() && w.tick >= e.brain.repath_at && dt <= 1 && e.half_w < 0.8 {
        e.brain.repath_at = w.tick + 40;
        let caps = Caps { height: (e.height.ceil() as u8).clamp(1, 3), jump: jump_blocks(&e.props).floor().max(1.0) as u8, swim: true, ..Caps::BEAST };
        let mut r = std::mem::take(&mut e.brain.route);
        sc.pf.find(w, BlockPos::from_vec(e.pos + Vec3::Y * 0.1), BlockPos::from_vec(to + Vec3::Y * 0.1), caps, 1, &mut r);
        e.brain.route = r; e.brain.stuck = 0;
    }
}

/// Jump height in blocks. Anything with legs manages a one-block step; pure burrowers dig instead.
#[inline] pub fn jump_blocks(p: &Props) -> f32 { let j = p.get(Prop::Jump) as f32 / 25.0; if j >= 1.15 { j.min(4.0) } else if p.get(Prop::Jump) == 0 && p.has(Prop::Burrow) { 0.0 } else { 1.15 } }

fn ahead_ok(w: &World, e: &Entity, k: &Kind, dir: Vec3, flee: bool) -> bool {
    let c = BlockPos::from_vec(e.pos + dir * (e.half_w + 0.9) + Vec3::Y * 0.1);
    let f = w.flags(c);
    if k.bits & K_WATER != 0 && e.in_water { return f & P_FLUID != 0; }
    if f & P_HARM != 0 { return false; }
    if f & P_SOLID != 0 { return w.flags(c.up()) & (P_SOLID | P_HARM) == 0 || (k.bits & K_GIANT != 0 && w.flags(c.offset(0, 2, 0)) & (P_SOLID | P_HARM) == 0); }
    let wet_ok = e.in_water || flee || e.props.has(Prop::Swimming);
    if f & P_FLUID != 0 { return wet_ok; }
    for dy in 1..=(if flee { 5 } else { 3 }) { let g = w.flags(c.offset(0, -dy, 0)); if g & P_HARM != 0 { return false; }
        if g & P_FLUID != 0 { return wet_ok; }
        if g & P_SOLID != 0 { return true; } }
    false
}

/// Unit direction toward `dest` (y = vertical intent), following the route if there is one and stepping
/// round cliffs, water and harmful blocks.
pub(crate) fn steer(w: &World, e: &mut Entity, k: &Kind, dest: Vec3, flee: bool, airborne: bool, dt: u32) -> Vec3 {
    let mut target = dest;
    while let Some(wp) = e.brain.route.first().copied() {
        let c = Vec3::new(wp.x as f32 + 0.5, wp.y as f32, wp.z as f32 + 0.5);
        // the sparse tiers take long strides: a waypoint counts as passed from farther off
        let near = match dt { 0 | 1 => 0.45, 2..=4 => 1.2, _ => 2.6 };
        if hdist(c, e.pos) < near && (c.y - e.pos.y).abs() < 1.3 + near { e.brain.route.remove(0); continue; }
        target = c; break;
    }
    let mut d = target - e.pos; let vy = d.y; d.y = 0.0;
    let len = d.length(); if len < 1e-3 { return Vec3::new(0.0, vy.clamp(-1.0, 1.0), 0.0); }
    let mut dir = d / len;
    if dt == 1 && !airborne && e.brain.route.is_empty() && (e.on_ground || e.in_water) {
        if (w.tick + e.id.0 as u64) & 3 == 0 {
            let prev = e.brain.avoid; let order: [i8; 5] = if prev < 0 { [0, -1, 1, -2, 2] } else { [0, 1, -1, 2, -2] };
            e.brain.avoid = order.into_iter().find(|a| ahead_ok(w, e, k, rot(dir, *a as f32 * 0.87), flee)).unwrap_or(if prev < 0 { -3 } else { 3 });
        }
        if e.brain.avoid != 0 { dir = rot(dir, e.brain.avoid as f32 * 0.87); }
    }
    Vec3::new(dir.x, vy.clamp(-1.0, 1.0), dir.z)
}

/// A giant that walks stops short of the player, so that there is something to see besides its belly. Its moves may still go through.
pub(crate) fn room(w: &World, e: &Entity, k: &Kind, dir: Vec3) -> Vec3 {
    if k.bits & K_GIANT == 0 || w.player.dead { return dir; }
    let d = w.player.pos - e.pos; let flat = Vec3::new(d.x, 0.0, d.z); let far = flat.length();
    if far > (0.62 * e.scale).max(e.half_w + 1.4) || far < 1e-3 || d.y > e.height || d.y < -2.0 { return dir; }
    let n = flat / far; let into = dir.x * n.x + dir.z * n.z; if into > 0.0 { dir - n * into } else { dir }
}
/// Full physics for the near tier.
pub(crate) fn locomote(w: &mut World, e: &mut Entity, k: &Kind, dir: Vec3, speed: f32, airborne: bool) {
    let p = e.props; let dtt = TICK_DT;
    let mut b = physics::Body { pos: e.pos, vel: e.vel, half_w: e.half_w, height: e.height, on_ground: e.on_ground, ..Default::default() };
    let want = Vec3::new(dir.x, 0.0, dir.z) * speed;
    let g0 = physics::gravity(w);
    let g = g0 * (1.0 - p.get(Prop::Levity) as f32 / 50.0) * (1.0 - p.get(Prop::Flying) as f32 / 100.0);
    let water = e.in_water; let swim = p.get(Prop::Swimming) as f32; let aquatic = k.bits & K_WATER != 0;
    let (hs, acc) = if water { (want * if swim > 0.0 { (swim / 50.0).max(0.4) } else { 0.4 }, 0.25) } else if aquatic { (want * 0.15, 0.3) } else if e.on_ground || airborne { (want, 0.45) } else { (want, 0.06) };
    b.vel.x += (hs.x - b.vel.x) * acc; b.vel.z += (hs.z - b.vel.z) * acc;
    let depth = e.brain.depth;
    if airborne { b.vel.y += (dir.y * speed.max(2.0) * 0.7 - b.vel.y) * 0.25; }
    else if water && aquatic && depth > 40 { b.vel.y += (dir.y * speed * 0.6 - b.vel.y) * 0.25; if depth < 95 && b.vel.y > 0.0 { b.vel.y = 0.0; } }
    else if water {
        let sinks = swim == 0.0 && p.get(Prop::Mass) >= 70 && !p.has(Prop::Buoyant) && !p.has(Prop::Hunger);
        if sinks { b.vel.y = (b.vel.y - g * dtt * 0.3).max(-2.0); }
        else if depth > 70 { b.vel.y = (b.vel.y + 14.0 * dtt).min(2.5); } else if depth > 45 { b.vel.y *= 0.6; } else { b.vel.y = (b.vel.y - g * dtt).max(-4.0); }
    }
    else if e.brain.climb > 0 && dir.y.abs() > 0.3 && !e.brain.route.is_empty() { b.vel.y = dir.y.signum() * 3.0 * e.brain.climb as f32 / 100.0; }
    else { b.vel.y = (b.vel.y - g * dtt).max(-physics::TERMINAL); }
    let before = b.pos;
    physics::move_body(w, &mut b, if k.bits & K_GIANT != 0 { 2.05 } else { 0.6 });
    let moving = speed > 0.05 && (dir.x != 0.0 || dir.z != 0.0);
    if b.hit_wall && moving && (b.on_ground || b.in_fluid) && !airborne {
        let jh = jump_blocks(&p);
        if jh > 0.0 { b.vel.y = (2.0 * g.max(2.0) * (jh + 0.2)).sqrt().min(14.0); b.on_ground = false; }
    }
    if b.fall > 0.0 && w.settings.rules.fall_damage && !p.has(Prop::Flying) && !b.in_fluid && e.brain.state != State::Dead {
        let m = b.fall * b.fall / (2.0 * g0.max(1.0));
        if m > 3.5 { let d = (m - 3.5) * 8.0 * (0.5 + p.get(Prop::Mass) as f32 / 100.0) * (1.0 - p.get(Prop::Bouncy) as f32 / 100.0); if d >= 1.0 { e.pos = b.pos; combat::hurt_ent(w, e, d as u16, DamageKind::Fall, EntityId::NONE); } }
    }
    if moving { let made = hdist(b.pos, before); if b.hit_wall || made < speed * dtt * 0.25 { e.brain.stuck = (e.brain.stuck + 1).min(60); } else { e.brain.stuck = e.brain.stuck.saturating_sub(2); } }
    if !b.pos.is_finite() || !b.vel.is_finite() { b.pos = before; b.vel = Vec3::ZERO; }
    e.pos = b.pos; e.vel = b.vel; e.on_ground = b.on_ground; e.in_water = b.in_fluid;
    e.brain.depth = (b.fluid_depth * 100.0) as u8; e.brain.climb = b.climbing; e.brain.coast = [0.0; 3];
}

/// Cheap movement for the mid and far tiers: glide along the ground in steps of at most a metre, so walls,
/// cliffs and water still stop it; no collision sweep.
pub(crate) fn snap_move(w: &World, e: &mut Entity, k: &Kind, dir: Vec3, speed: f32, dt: u32, airborne: bool) {
    let span = TICK_DT * dt as f32;
    // with a route in hand the sparse tiers simply walk it, waypoint to waypoint: it was searched cell by cell
    if !airborne && speed > 0.05 && !e.brain.route.is_empty() {
        let mut left = speed * span; let mut p = e.pos; let mut wet = false;
        while left > 0.0 && let Some(wp) = e.brain.route.first().copied() {
            let c = Vec3::new(wp.x as f32 + 0.5, wp.y as f32, wp.z as f32 + 0.5); let d = c - p; let len = d.length();
            if len <= left { p = c; left -= len; wet = w.flags(wp) & P_FLUID != 0; e.brain.route.remove(0); } else { p += d / len * left; left = 0.0; }
        }
        let step = (p - e.pos) / dt as f32;
        if step.is_finite() { e.brain.coast = step.into(); e.pos += step; e.vel = step * TPS as f32; e.on_ground = !wet; e.in_water = wet; e.brain.depth = if wet { 80 } else { 0 }; e.brain.stuck = e.brain.stuck.saturating_sub(2); }
        return;
    }
    let total = speed * span; let flat = Vec3::new(dir.x, 0.0, dir.z);
    let mut np = e.pos; let mut wet = e.in_water; let mut blocked = false;
    if airborne {
        np += flat * total; np.y += (dir.y * speed.max(2.0) * 0.5 * span).clamp(-3.0, 3.0);
        if !w.is_loaded(BlockPos::from_vec(np)) || w.flags(BlockPos::from_vec(np)) & P_SOLID != 0 { np = e.pos; blocked = true; }
    } else if total > 0.001 && flat != Vec3::ZERO {
        let n = (total.ceil() as i32).clamp(1, 8); let step = flat * (total / n as f32);
        let up = if k.bits & K_GIANT != 0 { 2 } else { jump_blocks(&e.props).floor() as i32 };
        let swims = e.props.has(Prop::Swimming) || e.in_water;
        for _ in 0..n {
            let cand = np + step; let c = BlockPos::from_vec(Vec3::new(cand.x, np.y + 0.1, cand.z));
            if !w.is_loaded(c) { blocked = true; break; }
            let mut hit = None;
            if k.bits & K_WATER != 0 { for dy in [0, 1, -1] { if w.flags(c.offset(0, dy, 0)) & P_FLUID != 0 { hit = Some(((c.y + dy) as f32 + 0.2 + dir.y.clamp(-0.5, 0.5), true)); break; } } }
            else { for dy in [0, 1, -1, 2, -2, -3] {
                if dy > up { continue; }
                let q = c.offset(0, dy, 0); let f = w.flags(q); let below = w.flags(q.down());
                if f & (P_SOLID | P_HARM) != 0 { if dy <= 0 { continue; } else { break; } }
                if f & P_FLUID != 0 { if !swims || w.flags(q.up()) & P_FLUID != 0 { continue; } hit = Some((q.y as f32 + 0.3, true)); break; }
                if below & P_SOLID != 0 && below & P_HARM == 0 { hit = Some((q.y as f32, false)); break; }
            } }
            match hit { Some((y, wt)) => { np = Vec3::new(cand.x, y, cand.z); wet = wt; } None => { blocked = true; break; } }
        }
    }
    if blocked { if speed > 0.05 { e.brain.stuck = (e.brain.stuck + 4).min(60); } } else { e.brain.stuck = e.brain.stuck.saturating_sub(2); }
    let step = (np - e.pos) / dt as f32;
    if !step.is_finite() { return; }
    e.brain.coast = step.into(); e.pos += step; e.vel = step * TPS as f32; e.on_ground = !airborne && !wet; e.in_water = wet; e.brain.depth = if wet { 80 } else { 0 };
}

// ---------------------------------------------------------------- hooks

/// Called by the lead for Op::Goal and by the rule engine for Effect::Goal.
pub fn set_goal(w: &mut World, who: EntityId, goal: GoalKind, target: EntityId, at: BlockPos, ticks: u16, speed_pct: u8) {
    let loaded = w.is_loaded(at);
    let Some(e) = w.ents.get_mut(who) else { return };
    if !e.is_being() || e.brain.state == State::Dead { return; }
    let target = if target == who { EntityId::NONE } else { target };
    e.goal = goal; e.target = target; e.goal_at = at; e.goal_ticks = ticks; e.speed_pct = if speed_pct == 0 { 100 } else { speed_pct.min(200) };
    if e.kind == EntKind::Villager { if e.brain.has(bit::DOWN) { e.goal = GoalKind::Idle; e.target = EntityId::NONE; e.goal_ticks = 0; return; } villager_body::on_goal(e, loaded); return; }
    if ticks == 0 { e.goal_ticks = 200; }
    let here = e.pos; let has_at = at != BlockPos::default();
    let dest = if has_at { Vec3::new(at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5) } else { here };
    let b = &mut e.brain; b.set(bit::FORCED, true); b.state = State::Idle; b.go(match goal {
        GoalKind::Idle => State::Act, GoalKind::Wander => State::Wander, GoalKind::Flee => State::Flee, GoalKind::Attack => if target.0 != 0 { State::Chase } else { State::Act },
        GoalKind::Follow => if target.0 != 0 { State::Follow } else { State::Seek }, GoalKind::Take => if target.0 != 0 { State::Take } else { State::Seek },
        GoalKind::Guard => State::Guard, GoalKind::Sleep => State::Sleep, GoalKind::Return => State::Return,
        GoalKind::Seek | GoalKind::Work | GoalKind::Talk | GoalKind::Gather | GoalKind::Worship | GoalKind::Graze => State::Seek,
    });
    b.t = 0; b.cd = 0; b.set(bit::FORCED, true);
    match goal {
        GoalKind::Wander => { let a = (who.0.wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0 * std::f32::consts::TAU; b.set_dest(dest + Vec3::new(a.cos() * 6.0, 0.0, a.sin() * 6.0)); }
        GoalKind::Return => { let h = b.home.center(); b.set_dest(Vec3::new(h.x, b.home.y as f32, h.z)); }
        GoalKind::Guard => { if has_at { b.home = at; } }
        _ => b.set_dest(dest),
    }
}

/// Called by the lead: the player used hotbar slot `slot` on a creature (feed, tame, shear, mount). True = handled.
pub fn use_on(w: &mut World, who: EntityId, slot: u8) -> bool {
    let Some(i) = w.ents.slot(who) else { return false };
    if !w.ents.list[i].alive || w.ents.list[i].kind != EntKind::Creature || w.ents.list[i].brain.state == State::Dead { return false; }
    let k = w.creatures.kinds.get(w.ents.list[i].def as usize).copied().unwrap_or_default();
    let held = w.inv.get(slot).map(|s| s.thing);
    if let Some(t) = held {
        let ip = w.reg.props(t); let ed = ip.get(Prop::Edible);
        let e = &w.ents.list[i];
        if ed > 0 && e.props.has(Prop::Alive) && is_meat(&w.reg, t) == (k.bits & K_HUNTER != 0) && (e.brain.food < 9500 || e.hp < e.hp_max || e.owner.is_none()) {
            w.inv.take_slot(slot, 1);
            let e = &mut w.ents.list[i];
            e.brain.feed(ed.max(25)); e.hunger_pct = (e.brain.food / 100) as u8; let t_now = w.tick; e.brain.remember(EntityId::PLAYER, M_FED, t_now); e.hp = (e.hp + (ip.get(Prop::Healing) / 10 + 2) as u16).min(e.hp_max);
            let tame = e.props.get(Prop::Tameable); let (pos, species, at) = (e.pos + Vec3::Y * e.height, e.species, e.block_pos());
            let mut tamed = false;
            if tame > 0 && e.owner.is_none() {
                e.brain.trust = (e.brain.trust + (tame / 5).max(1)).min(100);
                if e.brain.trust >= 100 { e.owner = EntityId::PLAYER; e.persist = true; e.brain.foe = EntityId::NONE; e.brain.set(bit::FORCED, false); e.brain.go(State::Follow); e.target = EntityId::PLAYER; tamed = true; }
            }
            if e.brain.foe == EntityId::PLAYER && tame > 0 { e.brain.foe = EntityId::NONE; }
            w.emit(at, EntityId::PLAYER, EventKind::Fed { who, species, item: t.key });
            if tamed { w.emit(at, EntityId::PLAYER, EventKind::Tamed { who, species }); }
            w.fx(pos, sym!("hearts"), 0, if tamed { 8 } else { 2 }); w.sound(pos, sym!("eat"), 0.6, 1.0);
            fire(w, &Trigger::Ate { what: Sel::default() }, who, at, EntityId::PLAYER);
            flush_fires(w);
            return true;
        }
    }
    let e = &mut w.ents.list[i];
    if e.owner != EntityId::PLAYER { return false; }
    // a sharp tool in hand is for shearing: leave that to the animal's own Used rule
    if held.is_some_and(|t| w.reg.props(t).get(Prop::Sharp) >= 10) { return false; }
    if k.bits & K_MOUNT != 0 && !e.brain.has(bit::BABY) { return mount(w, who); }
    let stay = !e.brain.has(bit::STAY); e.brain.set(bit::STAY, stay); e.brain.go(State::Idle);
    let pos = e.pos + Vec3::Y * e.height;
    w.fx(pos, if stay { sym!("dust") } else { sym!("hearts") }, 0, 2);
    true
}

/// Ride a tame animal that is big enough (also usable for `Command::Mount`). The lead's player code then
/// steers it with Seek goals and keeps the player on its back.
pub fn mount(w: &mut World, who: EntityId) -> bool {
    let k = w.ents.get(who).and_then(|e| w.creatures.kinds.get(e.def as usize)).copied().unwrap_or_default();
    let Some(e) = w.ents.get_mut(who) else { return false };
    if e.kind != EntKind::Creature || e.owner != EntityId::PLAYER || k.bits & K_MOUNT == 0 || e.brain.has(bit::BABY) || e.brain.state == State::Dead { return false; }
    e.brain.set(bit::FORCED, false); e.brain.set(bit::STAY, false); e.brain.go(State::Idle); e.target = EntityId::NONE;
    w.player.mounted = who;
    true
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;
    use ws_voxel::Column;

    /// A flat meadow of one biome, `r` columns around the origin, ground top at y = 63. Only the creature
    /// phases are ticked, so the tests do not depend on the rest of the tick.
    pub fn flat_world(biome: &str, creature_pct: u16, r: i32) -> World { flat_world_at(biome, creature_pct, r, 63) }
    /// The same with the ground top at `top`.
    pub fn flat_world_at(biome: &str, creature_pct: u16, r: i32, top: i32) -> World {
        let s = WorldSettings { creature_pct, ..Default::default() };
        let mut w = World::fresh(s, &PlayerProfile::default());
        let reg = w.reg.clone();
        let (stone, turf, grass) = (Cell::new(reg.block_id(sym!("stone"))), Cell::new(reg.block_id(sym!("meadow_turf"))), Cell::new(reg.block_id(sym!("tall_grass"))));
        assert!(!stone.is_air() && !turf.is_air() && !grass.is_air(), "base blocks missing from content");
        let bi = *reg.biome_ix.get(&Sym::new(biome)).expect("biome") as u8;
        for cz in -r..=r { for cx in -r..=r {
            let mut col = Column::from_fn(ColumnPos::new(cx, cz), |x, y, z| if y < top { stone } else if y == top { turf } else if y == top + 1 && rng::hash_pos(7, x, 0, z).is_multiple_of(9) { grass } else { Cell::AIR });
            col.biomes = Arc::new([bi; 1024]);
            w.cols.insert(col, 0);
        } }
        w.player.pos = Vec3::new(0.5, top as f32 + 1.0, 0.5); w.player.prev = w.player.pos;
        crate::ops::refresh_laws(&mut w, true);
        w
    }
    pub fn tick(w: &mut World) {
        w.tick += 1; w.events.clear(); w.render.clear(); w.ops.clear(); w.changes.clear();
        w.time.clock = (w.tick % w.time.day_len() as u64) as u32;
        w.ents.rebuild_grid(w.player.pos);
        step(w); crate::moves::step(w);
        // dropped stacks are the lead's: here they just lie there for a while
        let now = w.tick; for e in &mut w.ents.list { if e.kind == EntKind::Item && now > e.born + 600 { e.alive = false; } }
        spawn::step(w);
        w.ents.sweep();
    }
    fn count(w: &World, key: &str) -> usize { let s = Sym::new(key); w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.species == s && e.brain.state != State::Dead).count() }
    fn hash(w: &World) -> u64 {
        let a = postcard::to_allocvec(&w.ents.list).unwrap(); let b = postcard::to_allocvec(&w.creatures).unwrap();
        rng::hash2(a.iter().fold(7u64, |h, x| rng::hash2(h, *x as u64)), b.iter().fold(9u64, |h, x| rng::hash2(h, *x as u64)))
    }

    #[test] fn predators_really_hunt_and_the_web_holds() {
        let mut w = flat_world("home_valley", 0, 5);
        assert_eq!(spawn::spawn_group(&mut w, sym!("woolback"), Vec3::new(20.5, 64.0, 10.5), 6, 5), 6);
        assert_eq!(spawn::spawn_group(&mut w, sym!("woolback"), Vec3::new(-30.5, 64.0, -25.5), 6, 5), 6);
        assert_eq!(spawn::spawn_group(&mut w, sym!("longear"), Vec3::new(-10.5, 64.0, 30.5), 4, 5), 4);
        assert_eq!(spawn::spawn_group(&mut w, sym!("wolf"), Vec3::new(40.5, 64.0, -40.5), 4, 4), 4);
        let days = 4; let per_day = w.settings.ticks_per_day();
        let (mut min_prey, mut max_prey, mut min_wolf) = (usize::MAX, 0, usize::MAX);
        let wb = sym!("woolback"); let mut causes: std::collections::BTreeMap<String, u32> = Default::default();
        for t in 0..days * per_day {
            tick(&mut w);
            for ev in &w.events { match &ev.kind { EventKind::Hurt { species, kind, .. } if *species == wb => *causes.entry(format!("hurt {kind:?}")).or_default() += 1, EventKind::Killed { species, .. } if *species == wb => *causes.entry(format!("killed by {}", if ev.actor.is_none() { "none" } else { "someone" })).or_default() += 1, EventKind::Born { species, .. } if *species == wb => *causes.entry("born".into()).or_default() += 1, _ => {} } }
            if t % 200 == 0 {
                let prey = count(&w, "woolback") + count(&w, "longear"); let wolves = count(&w, "wolf");
                min_prey = min_prey.min(prey); max_prey = max_prey.max(prey); min_wolf = min_wolf.min(wolves);
                assert!(count(&w, "woolback") <= limits::PER_SPECIES && count(&w, "longear") <= limits::PER_SPECIES);
            }
        }
        println!("woolback log: {causes:?}");
        let cs = &w.creatures;
        println!("food web after {days} days: woolback {} longear {} wolf {} | kills by creatures {} births {} | prey min {min_prey} max {max_prey}", count(&w, "woolback"), count(&w, "longear"), count(&w, "wolf"), cs.kills_by_creatures, cs.births);
        assert!(cs.kills_by_creatures >= 2, "wolves must hunt: {} kills", cs.kills_by_creatures);
        assert!(cs.births >= 2, "prey must breed: {} births", cs.births);
        assert!(min_prey >= 3, "prey collapsed to {min_prey}");
        assert!(min_wolf >= 1, "wolves died out");
        assert!(max_prey <= 60, "prey exploded to {max_prey}");
    }

    #[test] fn spawning_respects_caps() {
        let mut w = flat_world("home_valley", 100, 6);
        let mut worst = [0u32; 3]; let mut most = 0;
        for t in 0..24_000u32 {
            tick(&mut w);
            // walk about so that many cells are visited and left
            if t % 4000 == 3999 { w.player.pos.x += 70.0; if w.player.pos.x > 100.0 { w.player.pos.x = -90.0; } }
            if t % 100 == 0 {
                let mut cells: std::collections::BTreeMap<((i32, i32), u8), u32> = Default::default();
                for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature { *cells.entry((spawn::cell_of(e.pos.x.floor() as i32, e.pos.z.floor() as i32), w.creatures.kinds[e.def as usize].cat)).or_default() += 1; } }
                for ((_, cat), n) in &cells { worst[*cat as usize] = worst[*cat as usize].max(*n); }
                most = most.max(spawn::creature_total(&w));
                for (d, n) in w.ents.census.iter().enumerate().take(w.creatures.kinds.len()) { assert!(*n as usize <= limits::PER_SPECIES, "species {d} at {n}"); }
            }
        }
        println!("caps: spawned {} folded {} most loaded {most} worst cell grazers {} predators {} dark {}", w.creatures.spawned, w.creatures.folded, worst[0], worst[1], worst[2]);
        assert!(w.creatures.spawned >= 20, "nothing spawned: {}", w.creatures.spawned);
        assert!(most as usize <= limits::CREATURES);
        // animals wander between cells and herds breed, so a cell may run a little over what it spawns with
        assert!(worst[0] <= spawn::CELL_CAPS[0] * 2 && worst[1] <= spawn::CELL_CAPS[1] * 2 + 2 && worst[2] <= spawn::CELL_CAPS[2] * 2, "{worst:?}");
        assert!(w.creatures.folded > 0, "leaving an area must fold its animals away");
        // density 0 spawns nothing new
        let mut z = flat_world("home_valley", 0, 4);
        for _ in 0..3000 { tick(&mut z); }
        assert_eq!(z.creatures.spawned, 0);
    }

    #[test] fn same_input_same_state() {
        let run = || {
            let mut w = flat_world("paleleaf_wood", 100, 5);
            spawn::spawn_group(&mut w, sym!("wolf"), Vec3::new(12.5, 64.0, 12.5), 3, 3);
            spawn::spawn_group(&mut w, sym!("branchdeer"), Vec3::new(-8.5, 64.0, 6.5), 4, 3);
            let mut hs = Vec::new();
            for t in 0..4000 { tick(&mut w); if t % 500 == 499 { hs.push(hash(&w)); }
                if t == 2000 { w.player.pos.x += 30.0; } }
            (hs, w.ents.list.len())
        };
        let (a, na) = run(); let (b, nb) = run();
        assert!(na > 7, "world stayed empty");
        assert_eq!(na, nb); assert_eq!(a, b);
    }

    #[test] fn a_species_invented_at_run_time_just_works() {
        let mut w = flat_world("home_valley", 0, 4);
        // a grazing, herding, breeding thing nobody wrote code for, and something that hunts it
        let puff = SpeciesDef { key: Sym::new("test_puff"), name: "Puff".into(), tags: vec![sym!("prey")], props: Props::of(&[(Prop::Alive, 20), (Prop::Speed, 40), (Prop::Size, 10), (Prop::Edible, 60), (Prop::Hunger, 80), (Prop::Fearful, 80), (Prop::Social, 70), (Prop::Senses, 50), (Prop::Breeds, 100), (Prop::Growth, 95)]), hp: 10, ..Default::default() };
        let fang = SpeciesDef { key: Sym::new("test_fang"), name: "Fang".into(), tags: vec![sym!("predator")], props: Props::of(&[(Prop::Alive, 40), (Prop::Speed, 80), (Prop::Size, 20), (Prop::Hunger, 100), (Prop::Aggressive, 60), (Prop::Senses, 80), (Prop::Strength, 60), (Prop::Sharp, 20)]), hp: 40, damage: 10, ..Default::default() };
        assert!(crate::ops::register(&mut w, Creation::Species(puff), Origin::Imported).is_some());
        assert!(crate::ops::register(&mut w, Creation::Species(fang), Origin::Imported).is_some());
        crate::ops::refresh_laws(&mut w, true);
        assert_eq!(spawn::spawn_group(&mut w, Sym::new("test_puff"), Vec3::new(8.5, 64.0, 8.5), 6, 3), 6);
        let f = spawn::spawn_creature(&mut w, Sym::new("test_fang"), Vec3::new(-6.5, 64.0, -6.5)).unwrap();
        w.ents.get_mut(f).unwrap().brain.food = 1000;
        let (mut grazed, mut fled, mut chased) = (false, false, false);
        for _ in 0..6000 {
            tick(&mut w);
            for e in &w.ents.list { match (e.species.as_str(), e.brain.state) { ("test_puff", State::Graze) => grazed = true, ("test_puff", State::Flee) => fled = true, ("test_fang", State::Chase | State::Attack | State::Stalk) => chased = true, _ => {} } }
        }
        println!("invented species: puffs {} kills {} births {}", count(&w, "test_puff"), w.creatures.kills_by_creatures, w.creatures.births);
        assert!(grazed && fled && chased, "grazed {grazed} fled {fled} chased {chased}");
        assert!(w.creatures.kills_by_creatures >= 1);
    }

    #[test] fn combat_both_ways_with_telegraph_knockback_and_drops() {
        let mut w = flat_world("home_valley", 0, 3);
        let wolf = spawn::spawn_creature(&mut w, sym!("wolf"), Vec3::new(3.5, 64.0, 0.5)).unwrap();
        for _ in 0..5 { tick(&mut w); }
        // an unaware animal takes double, then is protected for 10 ticks
        let hp0 = w.ents.get(wolf).unwrap().hp;
        let first = w.hurt(wolf, 10, DamageKind::Blunt, EntityId::PLAYER);
        assert_eq!(first as u32, combat::after_armor(20, w.ents.get(wolf).unwrap().props.get(Prop::Armor)));
        assert_eq!(w.hurt(wolf, 10, DamageKind::Blunt, EntityId::PLAYER), 0, "second hit inside 10 ticks deals 0");
        let e = w.ents.get(wolf).unwrap();
        assert_eq!(e.hp, hp0 - first); assert!(e.vel.x > 0.5, "knocked away from the player: {:?}", e.vel);
        assert_eq!(e.brain.foe, EntityId::PLAYER);
        // it turns on the player: the bite is shown for WINDUP ticks before it lands
        let hp_player = w.player.hp; let (mut first_attack, mut landed) = (None, None);
        for t in 0..400 {
            tick(&mut w);
            let st = w.ents.get(wolf).map(|e| e.brain.state);
            // its own bite, or the tell of one of its moves (moves.rs): either way there is a warning
            if (st == Some(State::Attack) || w.moves.mover(wolf).is_some_and(|m| m.stage == crate::moves::Stage::Tell)) && first_attack.is_none() { first_attack = Some(t); }
            if w.player.hp < hp_player && landed.is_none() { landed = Some(t); break; }
        }
        let (a, l) = (first_attack.expect("wolf never attacked"), landed.expect("bite never landed"));
        assert!(l >= a + WINDUP as i32 - 1, "telegraph too short: {a} -> {l}");
        // kill it: drops fall, a Killed event is recorded
        let before = w.ents.list.iter().filter(|e| e.kind == EntKind::Item).count();
        for _ in 0..40 { for _ in 0..11 { tick(&mut w); } if w.ents.get(wolf).is_none_or(|e| e.brain.state == State::Dead) { break; } w.events.clear(); w.hurt(wolf, 30, DamageKind::Pierce, EntityId::PLAYER); if w.events.iter().any(|e| matches!(e.kind, EventKind::Killed { .. })) { break; } }
        assert!(w.events.iter().any(|e| matches!(e.kind, EventKind::Killed { who, .. } if who == wolf)), "no Killed event");
        assert!(w.ents.list.iter().filter(|e| e.kind == EntKind::Item).count() > before, "wolf dropped nothing");
        for _ in 0..30 { tick(&mut w); }
        assert!(w.ents.get(wolf).is_none(), "body must be removed");
        // an arrow flies, falls and hits
        let deer = spawn::spawn_creature(&mut w, sym!("branchdeer"), Vec3::new(0.5, 64.0, -12.5)).unwrap();
        tick(&mut w);
        let hp = w.ents.get(deer).unwrap().hp; let from = w.ents.get(deer).unwrap().pos + Vec3::new(0.0, 0.6, 9.0);
        combat::shoot(&mut w, EntityId::PLAYER, from, Vec3::new(0.0, 1.0, -30.0), ItemStack::default(), 6).unwrap();
        for _ in 0..20 { tick(&mut w); }
        assert!(w.ents.get(deer).is_none_or(|e| e.hp < hp), "arrow missed a standing deer");
    }

    #[test] fn peaceful_keeps_predators_off_the_player() {
        let mut w = flat_world("home_valley", 0, 3);
        w.settings.mode = GameMode::Peaceful;
        let g = spawn::spawn_creature(&mut w, sym!("gloamer"), Vec3::new(4.5, 64.0, 0.5)).unwrap();
        let sheep = spawn::spawn_group(&mut w, sym!("woolback"), Vec3::new(-20.5, 64.0, 0.5), 4, 3);
        assert_eq!(sheep, 4);
        let wolf = spawn::spawn_creature(&mut w, sym!("wolf"), Vec3::new(-14.5, 64.0, 0.5)).unwrap();
        w.ents.get_mut(wolf).unwrap().brain.food = 500;
        w.time.clock = w.time.day_half + 2000;
        let hp = w.player.hp;
        for _ in 0..2000 {
            tick(&mut w); w.time.clock = w.time.day_half + 2000;
            if let Some(e) = w.ents.get(g) { assert!(!(e.target == EntityId::PLAYER && matches!(e.brain.state, State::Chase | State::Attack)), "chased the player in Peaceful"); }
        }
        assert_eq!(w.player.hp, hp);
        assert!(w.creatures.kills_by_creatures >= 1, "the wolf must still hunt in Peaceful");
    }

    #[test] fn taming_following_and_riding() {
        let mut w = flat_world("home_valley", 0, 3);
        let ray = spawn::spawn_creature(&mut w, sym!("skyray"), Vec3::new(3.5, 64.0, 2.5)).unwrap();
        { let e = w.ents.get_mut(ray).unwrap(); e.props.set(Prop::Flying, 5); e.props.set(Prop::Fearful, 0); }
        let comb = Thing::item(sym!("honeycomb"));
        w.inv.slots[0] = ItemStack::new(comb, 10); w.player.selected = 0;
        let mut fed = 0;
        while w.ents.get(ray).unwrap().owner.is_none() && fed < 12 { assert!(use_on(&mut w, ray, 0), "feeding refused"); fed += 1; }
        assert_eq!(w.ents.get(ray).unwrap().owner, EntityId::PLAYER, "not tame after {fed} feeds");
        assert_eq!(fed, 5, "Tameable 100 = five feeds");
        assert!(w.ents.get(ray).unwrap().persist);
        w.inv.slots[0] = ItemStack::default();
        // walks off: the tame animal comes along
        w.player.pos = Vec3::new(18.5, 64.0, 2.5);
        for _ in 0..300 { tick(&mut w); }
        assert!(hdist(w.ents.get(ray).unwrap().pos, w.player.pos) < 9.0, "did not follow: {:?}", w.ents.get(ray).unwrap().pos);
        assert!(use_on(&mut w, ray, 0) && w.player.mounted == ray, "could not mount");
        let at = w.ents.get(ray).unwrap().pos;
        for _ in 0..60 { set_goal(&mut w, ray, GoalKind::Seek, EntityId::NONE, BlockPos::from_vec(at + Vec3::new(-8.0, 0.0, 0.0)), 10, 100); tick(&mut w); }
        assert!(w.ents.get(ray).unwrap().pos.x < at.x - 2.0, "mount did not move where steered");
    }

    #[test] fn villager_walks_through_a_door_works_and_sleeps() {
        let mut w = flat_world("home_valley", 0, 3);
        let reg = w.reg.clone(); let (plank, door, bed) = (reg.block_id(sym!("plank")), reg.block_id(sym!("door")), reg.block_id(sym!("bedroll")));
        // a wall across the way with one door, a bed behind it
        for z in -12..=12 { for y in 64..=66 { w.set_block(BlockPos::new(6, y, z), plank); } }
        w.set_block(BlockPos::new(6, 64, 3), door); w.set_block(BlockPos::new(6, 65, 3), door);
        w.set_block(BlockPos::new(10, 64, 0), bed);
        rebuild(&mut w);
        let v = AuthoredVillager { key: Sym::new("test_vil"), name: "Test".into(), home: (1, 64, 0), ..Default::default() };
        let id = villager_body::spawn_villager(&mut w, &v, 0).unwrap();
        set_goal(&mut w, id, GoalKind::Work, EntityId::NONE, BlockPos::new(9, 64, -4), 0, 60);
        let (mut opened, mut worked) = (false, false);
        for _ in 0..600 {
            tick(&mut w);
            if w.get_cell(BlockPos::new(6, 64, 3)).level() & villager_body::DOOR_OPEN != 0 { opened = true; }
            if w.ents.get(id).unwrap().anim == Anim::Work { worked = true; break; }
        }
        let e = w.ents.get(id).unwrap();
        assert!(opened, "door never opened; villager at {:?}", e.pos);
        assert!(worked && e.pos.x > 6.9, "never reached the work place: {:?}", e.pos);
        for _ in 0..80 { tick(&mut w); }
        assert_eq!(w.get_cell(BlockPos::new(6, 64, 3)).level() & villager_body::DOOR_OPEN, 0, "door left open");
        set_goal(&mut w, id, GoalKind::Sleep, EntityId::NONE, BlockPos::new(10, 64, 0), 0, 60);
        let mut slept = false;
        for _ in 0..300 { tick(&mut w); if w.ents.get(id).unwrap().anim == Anim::Sleep { slept = true; break; } }
        assert!(slept, "never lay down: {:?}", w.ents.get(id).unwrap().pos);
        set_goal(&mut w, id, GoalKind::Worship, EntityId::NONE, BlockPos::new(1, 64, 5), 100, 100);
        let mut worshipped = false;
        for _ in 0..400 { tick(&mut w); if w.ents.get(id).unwrap().anim == Anim::Worship { worshipped = true; break; } }
        assert!(worshipped, "never worshipped");
        for _ in 0..140 { tick(&mut w); }
        assert_eq!(w.ents.get(id).unwrap().goal, GoalKind::Idle, "a timed goal must end");
    }

    #[test] fn bodies_do_not_stack() {
        let mut w = flat_world("home_valley", 0, 3);
        let at = Vec3::new(8.5, 64.0, 8.5); let def = w.reg.species_ix[&sym!("woolback")];
        let ids: Vec<EntityId> = (0..6).filter_map(|_| spawn::make(&mut w, def, at, false, false)).collect();
        assert_eq!(ids.len(), 6);
        for _ in 0..160 { tick(&mut w); }
        let ps: Vec<Vec3> = ids.iter().filter_map(|i| w.ents.get(*i)).map(|e| e.pos).collect();
        let mut min = f32::MAX; for a in 0..ps.len() { for b in a + 1..ps.len() { min = min.min(hdist(ps[a], ps[b])); } }
        assert!(min > 0.5, "herd still stacked: closest pair {min:.2} m apart");
    }

    #[test] fn animals_notice_the_player_fire_and_their_young_follow() {
        let mut w = flat_world("home_valley", 0, 3);
        let def = w.reg.species_ix[&sym!("woolback")];
        // watching the player go by
        let a = spawn::make(&mut w, def, Vec3::new(4.5, 64.0, 3.5), false, false).unwrap();
        w.ents.get_mut(a).unwrap().brain.food = 9500;
        let mut watched = false;
        for _ in 0..400 { tick(&mut w); if w.ents.get(a).is_some_and(|e| e.brain.look_at == EntityId::PLAYER) { watched = true; break; } }
        assert!(watched, "never looked at the player standing 5 m away");
        // a lamb keeps to a grown one
        let adult = spawn::make(&mut w, def, Vec3::new(-20.5, 64.0, -20.5), false, false).unwrap();
        let lamb = spawn::make(&mut w, def, Vec3::new(-11.5, 64.0, -20.5), true, false).unwrap();
        let mut followed = false;
        for _ in 0..300 { tick(&mut w); let e = w.ents.get(lamb).unwrap(); if e.brain.state == State::Follow && e.target == adult { followed = true; } }
        assert!(followed && w.ents.get(lamb).unwrap().pos.distance(w.ents.get(adult).unwrap().pos) < 6.0, "the young one did not follow");
        // fire: it gets away from a burning cell
        let b = spawn::make(&mut w, def, Vec3::new(20.5, 64.0, 20.5), false, false).unwrap();
        for _ in 0..20 { tick(&mut w); }
        let bp = w.ents.get(b).unwrap().pos; let fire_at = BlockPos::from_vec(bp + Vec3::new(2.0, -0.5, 0.0));
        let c = w.get_cell(fire_at); assert!(!c.is_air());
        let mut fled = false; let mut far = 0.0f32;
        for _ in 0..200 { w.set_cell(fire_at, c.set_flag(Flag::Burning, true)); tick(&mut w); let e = w.ents.get(b).unwrap(); if e.brain.state == State::Flee { fled = true; } far = far.max(hdist(e.pos, fire_at.center())); }
        assert!(fled && far > 6.0, "did not flee the fire: fled {fled}, got {far:.1} m away");
    }

    #[test] fn giants_step_over_two_blocks_and_shake_the_ground() {
        let mut w = flat_world("home_valley", 0, 3);
        let reg = w.reg.clone();
        let (i, d) = reg.species.iter().enumerate().find(|(i, d)| w.creatures.kinds[*i].bits & K_GIANT != 0 && d.props.get(Prop::Speed) >= 20 && d.props.get(Prop::Flying) < 15 && !d.habitat.in_water && d.props.get(Prop::Levity) < 20).expect("no walking giant in content");
        let plank = reg.block_id(sym!("plank"));
        for z in -20..=20 { for y in 64..=65 { w.set_block(BlockPos::new(8, y, z), plank); } }
        let g = spawn::make(&mut w, i as u16, Vec3::new(2.5, 64.0, 0.5), false, false).unwrap();
        assert!(w.ents.get(g).unwrap().height >= 2.0, "{} is not large", d.key);
        let mut shakes = 0;
        for _ in 0..500 {
            set_goal(&mut w, g, GoalKind::Seek, EntityId::NONE, BlockPos::new(16, 64, 0), 20, 100);
            tick(&mut w);
            shakes += w.render.iter().filter(|r| matches!(r, RenderEvent::Shake { .. })).count();
            if w.ents.get(g).is_none_or(|e| e.pos.x > 10.0) { break; }
        }
        let e = w.ents.get(g).expect("giant vanished");
        assert!(e.pos.x > 9.0, "{} did not step over a 2 block wall: at {:?}", d.key, e.pos);
        assert!(shakes >= 2, "no footfalls");
        // an ordinary animal is stopped by the same wall
        let s = spawn::make(&mut w, reg.species_ix[&sym!("woolback")], Vec3::new(2.5, 64.0, 4.5), false, false).unwrap();
        for _ in 0..200 { set_goal(&mut w, s, GoalKind::Seek, EntityId::NONE, BlockPos::new(16, 64, 4), 20, 100); tick(&mut w); }
        assert!(w.ents.get(s).unwrap().pos.x < 8.0, "a woolback crossed a 2 block wall");
    }

    #[test] fn dangerous_things_never_appear_close_or_in_view() {
        for biome in ["paleleaf_wood", "home_valley", "fen"] {
            let mut w = flat_world_at(biome, 300, 5, 99);
            w.player.yaw = 0.7;
            let mut seen = std::collections::BTreeSet::new(); let (mut hostile, mut total) = (0, 0);
            for _ in 0..5000 {
                tick(&mut w); w.time.clock = if w.tick < 2500 { 3000 } else { w.time.day_half + 3000 }; w.time.sky_light = if w.tick < 2500 { 15 } else { 2 }; w.time.day = 5;
                let eye = w.player.eye_pos(); let look = w.player.look();
                for e in &w.ents.list {
                    if e.kind != EntKind::Creature || !seen.insert(e.id) || e.brain.has(bit::BABY) || e.brain.pack != 0 || w.tick < 20 { continue; }
                    let k = w.creatures.kinds[e.def as usize]; let d = hdist(e.pos, w.player.pos); total += 1;
                    assert!(d >= spawn::SPAWN_MIN - 1.0, "{} appeared {d:.1} m from the player", e.species);
                    if k.cat != CAT_GRAZER || k.bits & K_GIANT != 0 || e.props.get(Prop::Aggressive) >= 50 {
                        hostile += 1;
                        let to = e.pos + Vec3::Y - eye; let dist = to.length();
                        assert!(dist >= 31.0, "{} (dangerous) appeared {dist:.1} m away", e.species);
                        assert!(dist >= 80.0 || look.dot(to / dist) <= 0.42, "{} (dangerous) appeared in view at {dist:.0} m", e.species);
                    }
                }
            }
            if hostile == 0 { let mut rows: Vec<(String, u8, u8)> = Vec::new(); for p in w.creatures.pops.values() { for r in &p.rows { if w.reg.species_ix.get(&r.species).is_some_and(|d| w.creatures.kinds[*d as usize].cat != CAT_GRAZER) { rows.push((r.species.as_str().into(), r.n, r.cap)); } } } println!("dangerous rows in {biome}: {rows:?}"); }
            println!("fair spawns in {biome}: {total} appeared, {hostile} of them dangerous");
            assert!(total >= 8 && (hostile >= 1 || biome != "paleleaf_wood"), "{biome}: {total} spawned, {hostile} dangerous");
        }
    }

    #[test] fn young_inherit_their_parents_and_what_they_survived() {
        let mut w = flat_world("home_valley", 0, 3);
        let def = w.reg.species_ix[&sym!("woolback")]; let base = w.reg.eff_species[def as usize];
        let a = spawn::make(&mut w, def, Vec3::new(6.5, 64.0, 6.5), false, false).unwrap();
        let b = spawn::make(&mut w, def, Vec3::new(7.5, 64.0, 6.5), false, false).unwrap();
        for id in [a, b] { let e = w.ents.get_mut(id).unwrap(); e.props.set(Prop::Speed, 90); e.props.set(Prop::Armor, 30); e.brain.resist = 1 << DamageKind::Pierce as u16; e.brain.fear_item = sym!("blade"); e.brain.breed_at = 0; e.born = 0; }
        let mut child = None;
        for _ in 0..30_000 {
            for id in [a, b] { if let Some(e) = w.ents.get_mut(id) { e.brain.food = 9000; e.born = w.tick; } }
            tick(&mut w);
            child = w.ents.list.iter().find(|e| e.kind == EntKind::Creature && e.id != a && e.id != b).map(|e| e.id);
            if child.is_some() { break; }
        }
        let c = w.ents.get(child.expect("no young was born")).unwrap();
        let (sp, ar) = (c.props.get(Prop::Speed) as i32, c.props.get(Prop::Armor) as i32);
        assert!(sp > base.get(Prop::Speed) as i32 + 10 && sp <= base.get(Prop::Speed) as i32 + INHERIT_REACH, "speed {sp} is not the parents' (90, kind {})", base.get(Prop::Speed));
        assert!(ar > base.get(Prop::Armor) as i32 + 10 && ar <= base.get(Prop::Armor) as i32 + INHERIT_REACH, "armor {ar}");
        assert_eq!(c.brain.generation, 1);
        // resistance works: the same blow hurts a resistant animal a quarter less
        let plain = spawn::make(&mut w, def, Vec3::new(-12.5, 64.0, 2.5), false, false).unwrap();
        tick(&mut w);
        let d0 = w.hurt(plain, 20, DamageKind::Pierce, EntityId::NONE); let d1 = w.hurt(a, 20, DamageKind::Pierce, EntityId::NONE);
        assert!(d1 < d0, "resistant {d1} vs plain {d0}");
        let l = crate::creature_echo::lineage(&w, sym!("woolback"));
        assert!(l.alive >= 3 && l.resistant[DamageKind::Pierce as usize] >= 2 && l.fear_item == sym!("blade") && l.generations >= 1, "{l:?}");
    }

    #[test] fn a_spared_wolf_remembers_and_stands_in_the_way() {
        let mut w = flat_world("home_valley", 0, 3);
        let def = w.reg.species_ix[&sym!("wolf")];
        let spared = spawn::make(&mut w, def, Vec3::new(5.5, 64.0, 0.5), false, false).unwrap();
        tick(&mut w);
        let hp = w.ents.get(spared).unwrap().hp_max;
        w.ents.get_mut(spared).unwrap().hp = hp * 2 / 5;
        w.hurt(spared, 3, DamageKind::Blunt, EntityId::PLAYER);
        assert!(w.ents.get(spared).unwrap().brain.resents(EntityId::PLAYER));
        assert!(w.ents.get(spared).unwrap().hp * 100 < hp * 35, "not beaten low: {} of {hp}", w.ents.get(spared).unwrap().hp);
        w.settings.mode = GameMode::Peaceful;
        let mut noted = false;
        for _ in 0..600 { tick(&mut w); noted |= w.events.iter().any(|e| matches!(e.kind, EventKind::Recorded { kind } if kind == sym!("animal_spared"))); if let Some(e) = w.ents.get_mut(spared) { e.brain.food = 9000; } }
        let e = w.ents.get(spared).expect("the spared wolf is gone");
        assert!(noted && e.brain.trusts(EntityId::PLAYER) && e.brain.recalls(EntityId::PLAYER, M_SPARED).is_some(), "not remembered as spared: {:?}", e.brain.memo);
        assert!(crate::creature_echo::spared_by(&w, EntityId::PLAYER).any(|x| x == spared));
        // another wolf goes for the player: the spared one puts itself between, and the hunt breaks off
        w.settings.mode = GameMode::Survival;
        { let e = w.ents.get_mut(spared).unwrap(); e.pos = Vec3::new(4.5, 64.0, 2.5); e.hp = e.hp_max; }
        let other = spawn::make(&mut w, def, Vec3::new(14.5, 64.0, 0.5), false, false).unwrap();
        tick(&mut w);
        set_goal(&mut w, other, GoalKind::Attack, EntityId::PLAYER, BlockPos::default(), 600, 100);
        let hp_p = w.player.hp; let (mut shielded, mut broke) = (false, false);
        for _ in 0..400 {
            tick(&mut w);
            if w.ents.get(spared).is_some_and(|e| e.brain.has(bit::SHIELD)) { shielded = true; }
            if shielded && w.ents.get(other).is_some_and(|e| e.target != EntityId::PLAYER) { broke = true; break; }
        }
        assert!(shielded, "the spared wolf did not step in");
        assert!(broke, "the hunt went on through it");
        assert!(w.player.hp >= hp_p - 30_000, "the player was mauled anyway");
    }

    #[test] fn a_pet_waits_searches_mourns_and_is_glad_again() {
        let mut w = flat_world("home_valley", 0, 4);
        let def = w.reg.species_ix[&sym!("woolback")];
        let pet = spawn::make(&mut w, def, Vec3::new(3.5, 64.0, 2.5), false, false).unwrap();
        { let e = w.ents.get_mut(pet).unwrap(); e.owner = EntityId::PLAYER; e.persist = true; e.brain.food = 9500; }
        for _ in 0..40 { tick(&mut w); }
        let phase = |w: &World| w.ents.get(pet).unwrap().brain.pet;
        assert_eq!(phase(&w), PET_WITH);
        w.player.pos = Vec3::new(90.5, 64.0, 2.5);
        for _ in 0..60 { tick(&mut w); w.ents.get_mut(pet).unwrap().brain.food = 9500; }
        assert_eq!(phase(&w), PET_WAITS, "left behind, it should wait");
        let waited_at = w.ents.get(pet).unwrap().brain.home;
        assert!(hdist(waited_at.center(), Vec3::new(3.5, 0.0, 2.5)) < 12.0, "it waits where it was left: {waited_at:?}");
        w.ents.get_mut(pet).unwrap().brain.owner_seen = 1; w.tick += w.settings.ticks_per_day() + 10;
        for _ in 0..40 { tick(&mut w); w.ents.get_mut(pet).unwrap().brain.food = 9500; }
        assert_eq!(phase(&w), PET_SEARCHES, "after a day it should search");
        w.player.dead = true;
        let mut mourned = false;
        for _ in 0..1200 { tick(&mut w); w.ents.get_mut(pet).unwrap().brain.food = 9500; mourned |= w.events.iter().any(|e| matches!(e.kind, EventKind::Recorded { kind } if kind == sym!("pet_mourns"))); }
        let e = w.ents.get(pet).unwrap();
        assert!(mourned && e.brain.pet == PET_MOURNS && e.mood == Mood::Sorrow, "no mourning");
        assert!(hdist(e.pos, w.player.pos) < 6.0, "it should lie where the owner fell, not at {:?}", e.pos);
        let mut out = Vec::new(); crate::creature_echo::pets(&w, true, &mut out); assert_eq!(out.len(), 1);
        w.player.dead = false;
        let mut glad = false;
        for _ in 0..40 { tick(&mut w); glad |= w.events.iter().any(|e| matches!(e.kind, EventKind::Recorded { kind } if kind == sym!("pet_reunited"))); }
        assert!(glad && phase(&w) == PET_WITH);
    }

    #[test] fn the_curious_carry_off_what_is_dropped_and_an_emptied_niche_is_filled() {
        let mut w = flat_world("home_valley", 0, 3);
        let reg = w.reg.clone();
        let item = reg.items.iter().find(|d| { let p = &d.props; !p.has(Prop::Edible) && p.get(Prop::Value) as u32 + p.get(Prop::Magic) as u32 + p.get(Prop::Sharp) as u32 + p.get(Prop::Glow) as u32 + p.get(Prop::Charm) as u32 >= 20 }).expect("no interesting item in content");
        let def = reg.species_ix[&sym!("woolback")];
        let thief = spawn::make(&mut w, def, Vec3::new(12.5, 64.0, 12.5), false, false).unwrap();
        { let e = w.ents.get_mut(thief).unwrap(); e.props.set(Prop::Curious, 90); e.props.set(Prop::Smart, 40); e.brain.food = 9500; }
        w.drop_item(Vec3::new(15.5, 64.2, 12.5), ItemStack::new(Thing::item(item.key), 1), Vec3::ZERO);
        let mut took = false;
        for _ in 0..800 { tick(&mut w); if let Some(e) = w.ents.get_mut(thief) { e.brain.food = 9500; if !e.stack.is_empty() { took = true; break; } } }
        assert!(took, "{} was left lying", item.key);
        assert_eq!(crate::creature_echo::holder_of(&w, Thing::item(item.key)), Some(thief));
        // killed, it gives the thing back
        combat::kill(&mut w, thief, EntityId::PLAYER);
        assert!(w.ents.list.iter().any(|e| e.kind == EntKind::Item && e.stack.thing == Thing::item(item.key)), "the hoard did not drop");
        // a kind wiped out in a cell: two days later another has the room
        let day = w.settings.ticks_per_day();
        w.creatures.pops.insert((0, 0), spawn::CellPop { rows: vec![spawn::PopRow { species: sym!("woolback"), n: 0, cap: 5, empty_since: 0 }], species_seen: reg.species.len() as u16 });
        for e in &mut w.ents.list { if e.kind == EntKind::Creature { e.alive = false; } }
        w.tick = 600 * 10 - 1; tick(&mut w);
        assert_ne!(w.creatures.pops[&(0, 0)].rows[0].empty_since, 0, "emptiness not noticed");
        w.tick = (2 * day / 600 + 12) * 600 - 1; tick(&mut w);
        let n = crate::creature_echo::niches(&w);
        assert_eq!(n.len(), 1, "nothing moved in: {:?}", w.creatures.pops[&(0, 0)]);
        assert!(n[0].lost == sym!("woolback") && n[0].filled != sym!("woolback") && w.creatures.pops[&(0, 0)].rows[0].species == n[0].filled, "{n:?}");
    }

    #[test] fn density_option_changes_how_crowded_the_land_is() {
        let run = |pct: u16| { let mut w = flat_world_at("home_valley", pct, 6, 99); let mut most = 0; for t in 0..9000 { tick(&mut w); w.time.clock = 3000; if t % 200 == 0 { most = most.max(spawn::creature_total(&w)); } } most };
        let (lonely, normal, crowded) = (run(30), run(100), run(300));
        println!("density: 30 % -> {lonely}, 100 % -> {normal}, 300 % -> {crowded} creatures at most");
        assert!(lonely * 2 <= normal && lonely >= 1, "30 % should feel lonely: {lonely} vs {normal}");
        // (which kinds land in these few cells is luck, and there are three hundred kinds now: hence the wide bounds)
        assert!(crowded as f32 >= normal as f32 * 1.6 && crowded as f32 <= normal as f32 * 3.4, "300 % should be about 2.5x: {crowded} vs {normal}");
    }

    #[test] fn resentment_fades_slowly_faster_for_the_forgiving_never_for_the_clever() {
        let mut w = flat_world("home_valley", 0, 3);
        let def = w.reg.species_ix[&sym!("woolback")]; let day = w.settings.ticks_per_day();
        let mk = |w: &mut World, x: f32, smart: u8, tame: u8| { let id = spawn::make(w, def, Vec3::new(x, 64.0, 20.5), false, false).unwrap(); let e = w.ents.get_mut(id).unwrap(); e.props.set(Prop::Smart, smart); e.props.set(Prop::Tameable, tame); e.props.set(Prop::Social, 0); e.props.set(Prop::Aging, 0); e.props.set(Prop::Speed, 0); e.brain.remember(EntityId::PLAYER, M_HURT, 1); id };
        let (plain, gentle, clever) = (mk(&mut w, 10.5, 15, 0), mk(&mut w, 14.5, 15, 100), mk(&mut w, 18.5, 80, 0));
        let mut forgave = [0u64; 3];
        for t in 1..=3 * day {
            tick(&mut w);
            for (i, id) in [plain, gentle, clever].into_iter().enumerate() { let e = w.ents.get_mut(id).expect("died"); e.brain.food = 9000; if forgave[i] == 0 && !e.brain.resents(EntityId::PLAYER) { forgave[i] = t; } }
        }
        println!("forgave after ticks (plain, gentle, clever): {forgave:?} (a day is {day})");
        assert!(forgave[0] > day && forgave[0] <= 3 * day, "plain: {}", forgave[0]);
        assert!(forgave[1] != 0 && forgave[1] < forgave[0], "the forgiving kind must be quicker");
        assert_eq!(forgave[2], 0, "the clever one must not forget without a kindness");
        assert!(use_on_feed(&mut w, clever), "could not feed it");
        assert!(w.ents.get(clever).unwrap().brain.trusts(EntityId::PLAYER), "a kindness must mend it at once");
    }
    fn use_on_feed(w: &mut World, id: EntityId) -> bool {
        let food = w.reg.items.iter().find(|d| d.props.has(Prop::Edible) && !is_meat(&w.reg, Thing::item(d.key))).map(|d| d.key).expect("no plant food");
        w.inv.slots[0] = ItemStack::new(Thing::item(food), 2); w.player.selected = 0;
        use_on(w, id, 0)
    }

    /// Every shipped kind, two of each on land that suits it roughly: a minute of life without nonsense.
    #[test] fn every_species_behaves_for_a_minute() {
        let mut w = flat_world_at("home_valley", 0, 6, 99);
        let reg = w.reg.clone(); let mut rng = Rng::from_seed(7); let mut placed = Vec::new();
        for (i, d) in reg.species.iter().enumerate() {
            if d.key == sym!("villager") { continue; }
            let a = rng.f32() * std::f32::consts::TAU; let dist = rng.frange(20.0, 150.0);
            for n in 0..2 { if let Some(id) = spawn::make(&mut w, i as u16, Vec3::new(a.cos() * dist + n as f32 * 1.5, 100.0, a.sin() * dist), false, false) { placed.push((id, d.key, d.habitat.in_water)); } }
        }
        assert!(placed.len() >= reg.species.len(), "only {} of {} kinds x2 placed", placed.len(), reg.species.len() * 2);
        let mut states: std::collections::BTreeMap<String, u32> = Default::default();
        for t in 0..1200 {
            tick(&mut w); w.time.clock = if t < 600 { 3000 } else { w.time.day_half + 3000 };
            for e in &w.ents.list { if e.kind != EntKind::Creature { continue; }
                assert!(e.pos.is_finite() && e.vel.is_finite() && e.yaw.is_finite(), "{} went non-finite", e.species);
                assert!(e.pos.y > 60.0 && e.pos.y < 200.0, "{} left the world at y {}", e.species, e.pos.y);
                assert!(e.hp <= e.hp_max && e.half_w > 0.0 && e.height > 0.0, "{} has a broken body", e.species);
                if t % 100 == 0 { *states.entry(format!("{:?}", e.brain.state)).or_default() += 1; }
            }
        }
        let alive = placed.iter().filter(|p| w.ents.get(p.0).is_some_and(|e| e.brain.state != State::Dead)).count();
        let land = placed.iter().filter(|p| !p.2).count(); let land_alive = placed.iter().filter(|p| !p.2 && w.ents.get(p.0).is_some_and(|e| e.brain.state != State::Dead)).count();
        let moved = w.ents.list.iter().filter(|e| e.kind == EntKind::Creature && hdist(e.pos, e.brain.home.center()) > 2.0).count();
        println!("{} kinds, {} placed, {alive} alive after a minute ({land_alive} of {land} land animals), {moved} have moved; states seen: {states:?}", reg.species.len(), placed.len());
        assert!(land_alive * 10 >= land * 7, "too many land animals died in a minute: {land_alive} of {land}");
        assert!(states.len() >= 6, "the state machine is not being used: {states:?}");
    }

    /// 600 creatures of every shipped species around the player: the creature phase must stay under 2.5 ms.
    #[test] fn six_hundred_creatures_fit_the_budget() {
        let mut w = flat_world("home_valley", 0, 6);
        let reg = w.reg.clone(); let mut rng = Rng::from_seed(42); let mut n = 0;
        'fill: for round in 0..40 { for d in reg.species.iter() {
            if d.habitat.in_water || d.key == sym!("villager") { continue; }
            let a = rng.f32() * std::f32::consts::TAU; let dist = rng.frange(4.0, 120.0);
            n += spawn::spawn_group(&mut w, d.key, Vec3::new(a.cos() * dist, 64.0, a.sin() * dist), 3, 4);
            if n >= 600 { break 'fill; }
            let _ = round;
        } }
        assert!(n >= 590, "only {n} spawned");
        for _ in 0..200 { tick(&mut w); }
        let ticks = 600; let mut worst = 0u128; let mut total = 0u128; let mut tiers = [0usize; 3];
        for _ in 0..ticks {
            w.tick += 1; w.events.clear(); w.render.clear(); w.changes.clear();
            w.ents.rebuild_grid(w.player.pos);
            let t0 = std::time::Instant::now();
            step(&mut w);
            let dt = t0.elapsed().as_micros(); total += dt; worst = worst.max(dt);
            spawn::step(&mut w); w.ents.sweep();
        }
        let live = w.ents.list.iter().filter(|e| e.kind == EntKind::Creature).count();
        for e in &w.ents.list { if e.kind == EntKind::Creature { tiers[e.tier as usize] += 1; } }
        let mean = total as f64 / ticks as f64 / 1000.0;
        println!("600 creatures: {live} alive, tiers {tiers:?}, creature phase mean {mean:.3} ms, worst {:.3} ms, path nodes {}", worst as f64 / 1000.0, w.creatures.scratch.pf.expanded_total);
        assert!(tiers[0] <= T0_MAX && tiers[1] <= T1_MAX);
        if !cfg!(debug_assertions) { assert!(mean < 2.5, "creature phase mean {mean:.3} ms"); }
    }
}
