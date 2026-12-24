//! OWNER: rule engine agent. The one rule engine: blocks, creatures, villagers, the player, items, spells and
//! laws all run through it. Design: docs/design/properties.md. How it works, how to tune it, what other code
//! must call: docs/build/rules-engine.md.
//!
//! This file is the part the rest of ws-sim talks to (`rebuild`, `step`, `fire`, `run`, `on_column`) and the
//! adapter that lets the engine see `World`. The engine itself is in `rules/` and only knows the `Sim` trait,
//! so it is tested against a tiny world of its own (`rules/testworld.rs`).
use crate::world::World;
use glam::Vec3;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ws_types::*;

pub(crate) mod engine;
pub(crate) mod eval;
pub(crate) mod index;
#[cfg(test)] pub(crate) mod testworld;
#[cfg(test)] mod tests;
#[cfg(test)] mod world_tests;
#[cfg(test)] mod law_audit;
pub use engine::{Boom, Bucket, Change, Engine, EntRef, Ev, Queues, Saved, Sim, Stats, Subject, Trig};
pub use index::{scaled_mods, signal_loops, CRule, People, RuleIndex, SharedIndex};

/// Everything the rule engine keeps. Written to the save and hashed: `Saved` (budgets, fatigue, cooldowns,
/// counters, learned rules, personal property changes) and `Queues` (queued triggers, sweeps, the wheels of
/// cells to revisit, pending explosions, each section's budget lanes), so that a loaded world goes on exactly
/// as if it had never been saved. Indices, census and scratch are rebuilt.
#[derive(Clone, Default)]
pub struct RuleState(pub Engine);
impl Serialize for RuleState { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { (&self.0.sv, &self.0.queues()).serialize(s) } }
impl<'de> Deserialize<'de> for RuleState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { let (sv, q) = <(Saved, Queues)>::deserialize(d)?; Ok(RuleState(Engine::from_saved(sv, q))) }
}
impl RuleState {
    pub fn stats(&self) -> &Stats { &self.0.stats }
    /// Does any rule listen for this trigger kind (`Trigger::index()`) on this block / this kind of entity?
    pub fn wants_block(&self, b: BlockId, trig: usize) -> bool { self.0.wants_block(b, trig) }
    pub fn wants_ent(&self, kind: Kinds, def: u16, trig: usize) -> bool { self.0.wants_ent(kind, def, trig) }
    pub fn counter(&self, key: CounterKey, at: BlockPos) -> i32 { self.0.counter(key, at, Subject::None) }
    /// Add to a World or Region counter (engine-owned counters too). Raises `Counter` triggers.
    pub fn count(&mut self, key: CounterKey, at: BlockPos, delta: i32) -> i32 { self.0.count(key, at, Subject::None, delta) }
    /// Native lane of the section at `at` plus the global bucket, for budgeted creature natives (Breeds, Burrow).
    pub fn charge_native(&mut self, at: BlockPos, cost: u32) -> bool { self.0.charge_native(at, cost) }
    /// Personal property changes of an entity on top of freshly computed instance properties.
    pub fn apply_mods(&self, id: EntityId, props: &mut Props) { self.0.apply_mods(id, props) }
}

/// What hosts a rule that the lead raises a trigger on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Host { Cell(BlockPos), Entity(EntityId), /** item held (or dropped) by `holder` */ Item { holder: EntityId, item: Sym }, Spell { caster: EntityId, spell: Sym } }
/// One trigger raised from outside the rule engine. `trig` = `Trigger::index()` of the trigger kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire { pub trig: u8, pub host: Host, /** trigger counterpart (Who::Other) */ pub other: EntityId, pub at: BlockPos, /** what the player or spell aims at (Who::Target / Where::Target) */ pub target: EntityId, pub target_at: BlockPos, /** `Flag` bit for FlagSet/FlagCleared; for Hears the distance to the sound's source in metres */ pub flag: u8, /** what was eaten, for `Ate(what: ..)` (an item or block key) */ pub item: Sym }
impl Fire {
    pub fn new(trig: &Trigger, host: Host, at: BlockPos) -> Fire {
        let flag = match trig { Trigger::FlagSet(f) | Trigger::FlagCleared(f) => *f as u8, Trigger::Hears { min_r } => *min_r, _ => 0 };
        Fire { trig: trig.index() as u8, host, other: EntityId::NONE, at, target: EntityId::NONE, target_at: at, flag, item: Sym::NONE }
    }
    /// Name the thing that was eaten (`Ate`), so that a rule can test its key.
    pub fn item(mut self, item: Sym) -> Fire { self.item = item; self }
    pub fn by(mut self, other: EntityId) -> Fire { self.other = other; self }
    pub fn aim(mut self, target: EntityId, at: BlockPos) -> Fire { self.target = target; self.target_at = at; self }
}

/// Run `f` with the engine taken out of the world, so that it can borrow the world freely. Triggers raised
/// through `fire` while it is out (damage raising Hurt, and so on) are kept.
pub(crate) fn with<R>(w: &mut World, f: impl FnOnce(&mut Engine, &mut World) -> R) -> R {
    let mut e = std::mem::take(&mut w.rules.0);
    w.rules.0.ix = e.ix.clone(); // `fire` still needs the index while the engine is out
    let r = f(&mut e, w);
    let stray = std::mem::replace(&mut w.rules.0, e);
    w.rules.0.absorb(stray);
    r
}

/// Definition slot of an entity, also when it has just died (it stays in the list until the end of the tick).
fn slot_of(w: &World, id: EntityId) -> u32 {
    let ix = &w.rules.0.ix;
    if id == EntityId::PLAYER { return ix.slot_player(); }
    match w.ents.slot(id).and_then(|i| w.ents.list.get(i)) { Some(e) if e.id == id => { let r = ent_ref(w, e); ix.slot_ent(r.kind, r.def) } _ => u32::MAX }
}
fn to_ev(w: &World, f: &Fire) -> Option<Ev> {
    let ix = &w.rules.0.ix;
    let trig = Trig::from_index(f.trig, f.flag)?;
    let (host, slot) = match f.host {
        // a broken block is gone by the time its trigger runs: remember what it was
        Host::Cell(p) => { let b = w.get_cell(p).block(); if b.is_air() { return None; } (Subject::Cell(p), if matches!(trig, Trig::Broken) { b.0 as u32 } else { u32::MAX }) }
        Host::Entity(id) => (Subject::Ent(id), slot_of(w, id)),
        Host::Item { holder, item } => (Subject::Held { holder, item: *ix.reg.item_ix.get(&item)? }, u32::MAX),
        Host::Spell { caster, spell } => (Subject::Spell { caster, spell: ix.reg.spell_ix.get(&spell).copied().unwrap_or(u16::MAX) }, u32::MAX),
    };
    let other = if f.other.is_none() { Subject::None } else { Subject::Ent(f.other) };
    let target = if !f.target.is_none() { Subject::Ent(f.target) } else if f.target_at != f.at { Subject::Cell(f.target_at) } else { Subject::None };
    let oslot = if f.other.is_none() { u32::MAX } else { slot_of(w, f.other) };
    // what was eaten: named by the caller, or the item this tick's `Fed` fact names, or what the feeder holds
    let mut food = f.item;
    if food.is_none() && matches!(trig, Trig::Ate) && let Host::Entity(me) = f.host {
        food = w.events.iter().rev().take(16).find_map(|e| match &e.kind { EventKind::Fed { who, item, .. } if *who == me && e.tick == w.tick => Some(*item), _ => None }).unwrap_or(Sym::NONE);
        if food.is_none() && let Some(o) = w.ent(f.other) { food = o.holding.key; }
    }
    let thing = match (ix.reg.item_ix.get(&food), ix.reg.block_ix.get(&food)) { _ if food.is_none() => u32::MAX, (Some(i), _) => ix.slot_item(*i), (None, Some(b)) => b.0 as u32, _ => u32::MAX };
    Some(Ev::on(trig, host, f.at).by(other).aim(target).slot(slot).oslot(oslot).thing(thing))
}

/// Loose blocks in flight: bodies the player can watch (`EntKind::FallingBlock`). They are made by
/// `Sim::fall_entity` when a loose block starts to fall near the player, fall under gravity, and become a
/// block again where they come to rest. `cool[0]` holds the cell, `cool[1]` the height it started from,
/// `cool[2]` is 1 for a block that rises (Levity over 50).
pub(crate) fn falling_bodies(w: &mut World) {
    if !w.ents.list.iter().any(|e| e.alive && e.kind == EntKind::FallingBlock) { return; }
    let g = crate::physics::gravity(w);
    let open = |w: &World, p: BlockPos| p.in_height() && w.is_loaded(p) && { let c = w.get_cell(p); c.is_air() || { let pr = w.reg.bprops(c.block()); pr.get(Prop::Solid) < 50 && !pr.has(Prop::Fluid) && pr.get(Prop::Hard) <= 10 } };
    for i in 0..w.ents.list.len() {
        let e = &w.ents.list[i];
        if !e.alive || e.kind != EntKind::FallingBlock { continue; }
        let (pos, mut vel, cell, from, up) = (e.pos, e.vel, Cell(e.cool[0]), e.cool[1] as i32, e.cool[2] != 0);
        let at = BlockPos::from_vec(pos);
        if cell.is_air() || cell.block().0 as usize >= w.reg.blocks.len() || pos.y < -8.0 || pos.y > WORLD_HEIGHT as f32 + 8.0 { w.ents.list[i].alive = false; continue; }
        if !w.is_loaded(at) { let e = &mut w.ents.list[i]; e.prev = e.pos; continue; } // waits at the edge of the loaded world
        vel = Vec3::new(0.0, (vel.y + if up { g * 0.5 } else { -g } * TICK_DT).clamp(-40.0, 40.0), 0.0);
        let ny = pos.y + vel.y * TICK_DT;
        // cell by cell from where it is to where it would be: the first closed cell stops it
        let (mut cy, goal, step) = (at.y, ny.floor() as i32, if up { 1 } else { -1 });
        let mut rest = None;
        while cy != goal { if open(w, BlockPos::new(at.x, cy + step, at.z)) { cy += step; } else { rest = Some(cy); break; } }
        if rest.is_none() && !open(w, BlockPos::new(at.x, cy + step, at.z)) && (if up { ny >= cy as f32 } else { ny <= cy as f32 }) { rest = Some(cy); }
        let Some(y) = rest else { let e = &mut w.ents.list[i]; e.prev = pos; e.pos.y = ny; e.vel = vel; continue; };
        w.ents.list[i].alive = false;
        // it becomes a block again in the first open cell at or behind where it stopped; if there is none it is loot
        let Some(place) = (0..4).map(|k| BlockPos::new(at.x, y - k * step, at.z)).find(|p| open(w, *p)) else { let key = w.reg.block(cell.block()).key; Sim::drop_item(w, pos, Thing::block(key), 1); continue; };
        if World::set_cell(w, place, cell).is_some() {
            let fell = (from - place.y).unsigned_abs().min(200) as u8;
            with(w, |e, w| { let ix = e.ix.clone(); e.sync(w); e.landed(&ix, w, place, cell, fell.max(1)); });
        }
    }
}

/// Called by the lead: the registry or the law set changed (also once after new/load). Recompile indices.
pub fn rebuild(w: &mut World) {
    let laws = w.law.engine_laws(&w.reg);
    // law selectors that test properties see villagers as their body makes them and the player as they are now
    // the first compile after a load sees the player the last compile before the save saw (save.rs `Seen`)
    let player = if w.rules.0.from_save() { w.rules.0.people.player } else { w.player.props };
    w.rules.0.people = People { villager: crate::villager_body::base_props(), player };
    w.rules.0.compile(w.reg.clone(), &laws);
}
/// Called by the lead: tick phase "rule engine" (events of last tick via `w.last_events()`, timers, active cells, random ticks).
pub fn step(w: &mut World) {
    with(w, |e, w| {
        // creatures and the player's code raise their own triggers; from the fact list only what nobody raises
        e.lifecycle_from_events = false;
        for ev in w.last_events() { e.observe(ev); }
        e.step_rules(w);
    })
}
/// Called by the lead and the creatures code: a trigger happened on a host (Used, Eaten, Placed, Broken, Hit,
/// Strikes, Touched, Born, Hurt, Died, Killed, Sees, Hears, Ate...). Its rules run in the next rule phase
/// (the same tick when raised before `rules::step`).
pub fn fire(w: &mut World, f: Fire) { if let Some(ev) = to_ev(w, &f) { w.rules.0.push(ev); } }
/// Called by the lead: run these ad-hoc rules now as if their trigger fired (spell casts). `power` 0..=100 scales amounts.
pub fn run(w: &mut World, rules: &[Rule], f: Fire, power: u8) {
    let Some(ev) = to_ev(w, &f) else { return };
    let salt = match f.host { Host::Spell { spell, .. } => spell.stable_hash(), Host::Item { item, .. } => item.stable_hash(), _ => 0x5E11 };
    with(w, |e, w| e.run_now(w, rules, &ev, power, salt))
}
/// Called by the lead: a column became active (`loaded`) or is about to be dropped. Catch-up ticks, active cells, census.
pub fn on_column(w: &mut World, c: ColumnPos, loaded: bool) { with(w, |e, w| e.column_event(w, c, loaded)) }

// ---------------------------------------------------------------- the world as the engine sees it

fn ent_ref(w: &World, e: &crate::world::Entity) -> EntRef {
    let kind = e.kinds();
    let (def, key) = if kind == Kinds::ITEM { (if e.stack.thing.kind == ThingKind::Item { w.reg.item_ix.get(&e.stack.thing.key).copied().unwrap_or(u16::MAX) } else { u16::MAX }, e.stack.thing.key) } else { (e.def, e.species) };
    // a dropped thing is what it is made of (plus whatever a rule changed on this one); a creature holds what it carries
    let props = if kind == Kinds::ITEM { let mut p = w.reg.props(e.stack.thing); for (k, v) in e.props.iter() { p.set(k, v); } p } else { e.props };
    let holding = if kind != Kinds::ITEM && !e.stack.is_empty() { e.stack.thing } else { Thing::default() };
    EntRef { id: e.id, kind, def, key, pos: e.pos, facing: crate::entity::dir_of(e.yaw), props, flags: e.flags, hp: e.hp, hp_max: e.hp_max, owner: e.owner, target: e.target, holding }
}
fn words(line: Sym) -> String {
    let s = line.as_str().replace('_', " ");
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => s }
}

impl Sim for World {
    fn tick(&self) -> u64 { self.tick }
    fn seed(&self) -> u64 { self.seed }
    fn toggles(&self) -> RuleToggles { self.settings.rules.clone() }
    fn dial(&self, d: Dial) -> u32 { World::dial(self, d) }
    fn is_phase(&self, p: Phase) -> bool { self.time.is_phase(p) }
    fn weather(&self) -> WeatherKind { self.time.weather }
    fn biome(&self, x: i32, z: i32) -> Sym { self.biome_at(x, z) }
    fn light(&self, p: BlockPos) -> u8 { self.light_at(p) }
    fn light_raw(&self, p: BlockPos) -> u8 { World::light_raw(self, p) }
    fn scopes(&self, out: &mut Vec<LawScope>) {
        if !self.has_scoped { return; }
        out.extend(self.laws_view.iter().filter(|l| l.scope != LawScope::World && !l.mods.is_empty() && matches!(l.status, LawStatus::Active | LawStatus::Locked)).map(|l| l.scope));
    }
    fn fall_entity(&mut self, at: BlockPos, c: Cell, up: bool) -> bool {
        // only where the player can see it: within 48 m
        if at.center().distance_squared(self.player.pos) > 48.0 * 48.0 || !self.reg.block_ix.contains_key(&self.reg.block(c.block()).key) { return false; }
        let mut e = crate::world::Entity::new(EntKind::FallingBlock, Vec3::new(at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5));
        e.half_w = 0.5; e.height = 1.0; e.born = self.tick; e.flags = c.flags();
        e.stack = ItemStack::new(Thing::block(self.reg.block(c.block()).key), 1);
        (e.cool[0], e.cool[1], e.cool[2]) = (c.0, at.y as u32, up as u32);
        if self.ents.spawn(e).is_none() { return false; }
        World::set_cell(self, at, Cell::AIR);
        true
    }
    fn falling_bodies(&self) -> u32 { self.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::FallingBlock).count() as u32 }
    fn scoped_props(&self, at: BlockPos, b: BlockId, props: &mut Props) { let d = self.reg.block(b); self.scoped_mods(at, Kinds::BLOCK, d.key, &d.tags, props); }

    fn cell(&self, p: BlockPos) -> Cell { self.get_cell(p) }
    fn loaded(&self, p: BlockPos) -> bool { self.is_loaded(p) }
    fn set_cell(&mut self, p: BlockPos, c: Cell) -> bool {
        // what people keep in a crate spills out when a rule or a native takes the crate; a cairn is never taken
        let old = self.get_cell(p);
        if old.block() != c.block() && !old.is_air() {
            match self.reg.block(old.block()).role { BlockRole::Cairn => return false, BlockRole::Crate => crate::inventory::spill(self, p), _ => {} }
        }
        World::set_cell(self, p, c).is_some()
    }
    fn drain_changes(&mut self, out: &mut Vec<Change>) { out.extend(self.changes.drain(..).map(|c| Change { pos: c.pos, old: c.old, new: c.new })); }
    fn section_cells(&self, s: SectionPos, idx: &[u16], out: &mut [Cell]) -> bool {
        if !s.in_height() { return false; }
        let Some(l) = self.column(s.column()) else { return false };
        let sec = &l.col.sections[s.y as usize];
        if let Some(c) = sec.is_uniform() { out.fill(c); } else { for (o, i) in out.iter_mut().zip(idx) { *o = sec.get(*i as usize); } }
        true
    }
    fn section_palette(&self, s: SectionPos, out: &mut Vec<(Cell, u32)>) -> bool {
        if !s.in_height() { return false; }
        let Some(l) = self.column(s.column()) else { return false };
        out.extend(l.col.sections[s.y as usize].palette());
        true
    }
    fn section_count(&self, s: SectionPos, b: BlockId) -> u32 { if !s.in_height() { return 0; } self.column(s.column()).map(|l| l.col.sections[s.y as usize].count(b)).unwrap_or(0) }
    fn section_unpack(&self, s: SectionPos, out: &mut [Cell]) -> bool {
        if !s.in_height() { return false; }
        let Some(l) = self.column(s.column()) else { return false };
        l.col.sections[s.y as usize].unpack(out);
        true
    }
    fn tick_columns(&self, out: &mut Vec<ColumnPos>) { out.extend(World::tick_columns(self)); }

    fn ent(&self, id: EntityId) -> Option<EntRef> {
        if id == EntityId::PLAYER {
            let p = &self.player;
            if p.dead { return None; }
            let held = self.inv.slots.get(p.selected as usize).filter(|s| !s.is_empty()).map(|s| s.thing).unwrap_or_default();
            return Some(EntRef { id, kind: Kinds::PLAYER, def: 0, key: sym!("player"), pos: p.pos, facing: crate::entity::dir_of(p.yaw), props: p.props, flags: p.flags, hp: (p.hp / 1000).clamp(0, u16::MAX as i32) as u16, hp_max: (p.hp_max / 1000).clamp(1, u16::MAX as i32) as u16, owner: EntityId::NONE, target: p.target_entity, holding: held });
        }
        self.ents.get(id).map(|e| ent_ref(self, e))
    }
    fn ents(&self, out: &mut Vec<(EntityId, Kinds, u16)>) {
        if !self.player.dead { out.push((EntityId::PLAYER, Kinds::PLAYER, 0)); }
        for e in &self.ents.list {
            if !e.alive { continue; }
            // a dropped block has no item definition (def u16::MAX: no rules of its own), but it still touches what it lies on
            if e.kind == EntKind::Item { out.push((e.id, Kinds::ITEM, if e.stack.thing.kind == ThingKind::Item { self.reg.item_ix.get(&e.stack.thing.key).copied().unwrap_or(u16::MAX) } else { u16::MAX })); }
            else if e.is_being() { out.push((e.id, e.kinds(), e.def)); }
        }
    }
    fn near(&self, at: Vec3, r: f32, max: usize, out: &mut Vec<EntityId>) {
        let n = out.len();
        if !self.player.dead && self.player.pos.distance_squared(at) <= r * r { out.push(EntityId::PLAYER); }
        self.ents.for_near(at, r, |_, e| if out.len() < n + max { out.push(e.id) });
    }
    fn species_count(&self, def: u16) -> u32 { self.ents.census.get(def as usize).copied().unwrap_or(0) }
    fn creature_count(&self) -> u32 { crate::spawn::creature_total(self) }
    fn set_ent_flag(&mut self, id: EntityId, f: Flag, on: bool) -> bool {
        let flags = if id == EntityId::PLAYER { &mut self.player.flags } else { match self.ents.get_mut(id) { Some(e) => &mut e.flags, None => return false } };
        let old = *flags;
        *flags = if on { old | f as u8 } else { old & !(f as u8) };
        old != *flags
    }
    fn set_ent_prop(&mut self, id: EntityId, p: Prop, v: u8) {
        if id == EntityId::PLAYER { self.player.props.set(p, v); } else {
            let kinds = &self.creatures.kinds;
            if let Some(e) = self.ents.get_mut(id) { e.props.set(p, v); if p == Prop::Size && e.kind == EntKind::Creature && let Some(k) = kinds.get(e.def as usize) { crate::entity::refresh_body(e, k); } }
        }
    }
    fn hurt(&mut self, id: EntityId, amount: u16, kind: DamageKind, by: EntityId) { World::hurt(self, id, amount, kind, by); }
    fn heal(&mut self, id: EntityId, amount: u16) { World::heal(self, id, amount); }
    fn push(&mut self, id: EntityId, impulse: Vec3) {
        // force 100 = 12 m/s for something weightless; Mass divides it
        if id == EntityId::PLAYER { let k = 0.12 / (1.0 + self.player.props.get(Prop::Mass) as f32 / 25.0); self.player.vel += impulse * k; }
        else if let Some(e) = self.ents.get_mut(id) { let k = 0.12 / (1.0 + e.props.get(Prop::Mass) as f32 / 25.0); e.vel += impulse * k; e.on_ground = false; }
    }
    fn teleport(&mut self, id: EntityId, to: Vec3) {
        if !to.is_finite() { return; }
        if id == EntityId::PLAYER { let p = &mut self.player; p.pos = to; p.prev = to; p.vel = Vec3::ZERO; }
        else if let Some(e) = self.ents.get_mut(id) { e.pos = to; e.prev = to; e.vel = Vec3::ZERO; }
    }
    fn goal(&mut self, id: EntityId, goal: GoalKind, target: EntityId, at: BlockPos, ticks: u16) { crate::creatures::set_goal(self, id, goal, target, at, ticks, 100); }
    fn remove(&mut self, id: EntityId) { if id != EntityId::PLAYER { self.ents.remove(id); } }
    fn transform(&mut self, id: EntityId, into: Sym) -> bool {
        let reg = self.reg.clone();
        let kinds = &self.creatures.kinds;
        let Some(e) = self.ents.get_mut(id) else { return false };
        match e.kind {
            EntKind::Creature => {
                let Some(&d) = reg.species_ix.get(&into) else { return false };
                let Some(k) = kinds.get(d as usize) else { return false };
                let old = e.def as usize;
                e.def = d; e.species = into; e.props = reg.eff_species.get(d as usize).copied().unwrap_or_default();
                let part = if e.hp_max > 0 { e.hp as u32 * 100 / e.hp_max as u32 } else { 100 };
                e.hp_max = 0;
                crate::entity::refresh_body(e, k);
                e.hp = ((e.hp_max as u32 * part / 100) as u16).max(1);
                let c = &mut self.ents.census;
                if let Some(x) = c.get_mut(old) { *x = x.saturating_sub(1); }
                if c.len() <= d as usize { c.resize(d as usize + 1, 0); }
                c[d as usize] += 1;
                true
            }
            EntKind::Item if reg.item_ix.contains_key(&into) => { e.stack.thing = Thing::item(into); true }
            EntKind::Item if reg.block_ix.contains_key(&into) => { e.stack.thing = Thing::block(into); true }
            _ => false,
        }
    }
    fn spawn(&mut self, species: Sym, at: Vec3, _parent: EntityId) -> Option<EntityId> { crate::spawn::spawn_creature(self, species, at) }
    fn drop_item(&mut self, at: Vec3, thing: Thing, count: u16) {
        if !self.reg.exists(thing) { return; }
        let mut r = self.rng(self.ents.next_id as u64, 0xD209);
        let v = Vec3::new(r.frange(-1.0, 1.0), 2.5, r.frange(-1.0, 1.0));
        World::drop_item(self, at, ItemStack::new(thing, count.min(99)), v);
    }
    fn drop_loot(&mut self, at: BlockPos, block: BlockId) {
        let reg = self.reg.clone();
        let def = reg.block(block);
        if def.no_drop || block.is_air() { return; }
        let mut r = self.rng(rng::hash_pos(0, at.x, at.y, at.z), 0xD20C);
        let rate = World::dial(self, Dial::DropRate);
        if def.drops.is_empty() { Sim::drop_item(self, at.center(), Thing::block(def.key), 1); return; }
        for d in &def.drops {
            if d.chance_pct < 100 && r.below(100) >= d.chance_pct as u32 { continue; }
            let scaled = r.range(d.min as i32, d.max.max(d.min) as i32) as u32 * rate;
            let n = scaled / 100 + (r.below(100) < scaled % 100) as u32;
            if n > 0 { Sim::drop_item(self, at.center(), d.item, n.min(99) as u16); }
        }
    }
    fn take_held(&mut self, holder: EntityId, item: Sym) -> bool { holder == EntityId::PLAYER && self.settings.mode != GameMode::Creative && self.inv.take(Thing::item(item), 1) > 0 }

    // Feel and Remember go out as facts that ws-mind reads (the contract is in docs/build/sim-internals.md):
    // `Recorded { kind: "feel:<mood>:<p|m><amount>" }` and `Recorded { kind: "remember:<fact>[:<subject>]" }`,
    // actor = who feels or remembers, pos = where (for Remember: where the subject is).
    fn feel(&mut self, who: EntityId, mood: Mood, delta: i8) {
        let name = match mood { Mood::Content => "content", Mood::Joy => "joy", Mood::Anger => "anger", Mood::Fear => "fear", Mood::Sorrow => "sorrow", Mood::Awe => "awe", Mood::Disgust => "disgust", Mood::Curiosity => "curiosity" };
        let Some(at) = self.pos_of(who).map(BlockPos::from_vec) else { return };
        if let Some(kind) = Sym::try_new(&format!("feel:{name}:{}{}", if delta < 0 { 'm' } else { 'p' }, delta.unsigned_abs())) { World::emit(self, at, who, EventKind::Recorded { kind }); }
        // animals have no mind to read it: their face changes at once
        if self.ents.get(who).is_some_and(|e| e.kind == EntKind::Creature) { self.ops.push(Op::SetMood { who, mood: if delta >= 0 { mood } else { Mood::Content }, strength: delta.unsigned_abs().saturating_mul(4).min(100) }); }
    }
    fn remember(&mut self, who: EntityId, fact: Sym, about: Subject, at: BlockPos) {
        let subject = match about {
            Subject::Ent(EntityId::PLAYER) => sym!("you"),
            Subject::Ent(id) => self.ents.get(id).map(|e| match e.kind { EntKind::Villager => sym!("villager"), EntKind::Item => e.stack.thing.key, _ => e.species }).unwrap_or(Sym::NONE),
            Subject::Cell(p) => { let c = self.get_cell(p); if c.is_air() { Sym::NONE } else { self.reg.block(c.block()).key } }
            Subject::Held { item, .. } => self.reg.items.get(item as usize).map(|d| d.key).unwrap_or(Sym::NONE),
            _ => Sym::NONE,
        };
        let kind = if subject.is_some() { Sym::try_new(&format!("remember:{fact}:{subject}")) } else { None }.or_else(|| Sym::try_new(&format!("remember:{fact}")));
        if let Some(kind) = kind { World::emit(self, at, who, EventKind::Recorded { kind }); }
    }
    fn set_weather(&mut self, kind: WeatherKind, ticks: u16) { crate::time::set_weather(self, kind, ticks as u32); }
    fn fx(&mut self, at: BlockPos, fx: Sym, sound: Sym) {
        let c = at.center();
        let color = self.reg.block(self.get_cell(at).block()).look.base;
        if fx.is_some() { World::fx(self, c, fx, color, 6); }
        if sound.is_some() { self.sound(c, sound, 0.8, 1.0); }
    }
    fn say(&mut self, who: Subject, _at: BlockPos, line: Sym) {
        let text = words(line);
        match who { Subject::Ent(id) if id != EntityId::PLAYER => self.render.push(RenderEvent::Bubble { who: id, text, mood: Mood::Content }), _ => self.toast("", &text, Sym::NONE) }
    }
    fn emit(&mut self, at: BlockPos, actor: EntityId, kind: EventKind) { World::emit(self, at, actor, kind); }
    fn history(&mut self, title: String, text: String, at: BlockPos, thing: Sym) {
        let at = if at == BlockPos::default() { BlockPos::from_vec(self.player.pos) } else { at };
        let thing = [ThingKind::Block, ThingKind::Creature, ThingKind::Item, ThingKind::Spell].into_iter().map(|kind| Thing { kind, key: thing }).find(|t| self.reg.exists(*t));
        let cause = Cause { kind: CauseKind::Creation, actor: "the valley".into(), line: text.clone(), at, thing, ..Default::default() };
        self.ops.push(Op::Record(Box::new(HistoryEntry { tick: self.tick, kind: EntryKind::Omen, title, text, cause, weight: 40, ..Default::default() })));
    }
    fn tree(&self, tree: u16, at: BlockPos, out: &mut Vec<(BlockPos, BlockId)>) {
        let Some(def) = self.reg.trees.get(tree as usize) else { return };
        let g = ws_gen::trees::grow(&self.reg, def, at, rng::hash_pos(self.seed ^ 0x7EE5, at.x, at.y, at.z));
        out.extend(g.trunk);
        out.extend(g.leaves);
    }
}
