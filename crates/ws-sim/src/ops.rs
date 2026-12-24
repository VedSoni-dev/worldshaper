//! Applying `Op`s from the thinking crates, damage routing, the registry and laws, creations (forming,
//! import, retire), stamping buildings, casting, dropped items.
use crate::{combat, creatures, inventory, physics::{self, Body}, player, rules::{self, Fire, Host}, spawn, world::{FormingJob, StampJob, World}};
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;

impl World {
    /// World dial after all active laws: 100 = unchanged; tints are 0xRRGGBB or 0.
    #[inline] pub fn dial(&self, d: Dial) -> u32 { self.dials[d as usize] }
    /// All damage goes through here. `amount` is in health points. Returns what was dealt.
    pub fn hurt(&mut self, who: EntityId, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
        if who == EntityId::PLAYER { player::hurt(self, amount, kind, by) } else if self.ents.get(who).is_some() { combat::hurt(self, who, amount, kind, by) } else { 0 }
    }
    pub fn heal(&mut self, who: EntityId, amount: u16) {
        if who == EntityId::PLAYER { player::heal(self, amount as i32 * 1000); } else if let Some(e) = self.ents.get_mut(who) { e.hp = e.hp.saturating_add(amount).min(e.hp_max); }
    }
    /// Give things to the player (overflow drops at their feet) or drop them beside an entity.
    pub fn give(&mut self, who: EntityId, thing: Thing, count: u16) {
        if count == 0 || !self.reg.exists(thing) || matches!(thing.kind, ThingKind::Creature | ThingKind::Spell | ThingKind::Building) { return; }
        if who == EntityId::PLAYER {
            let max = inventory::stack_max(&self.reg, thing); let mut left = count;
            while left > 0 { let n = left.min(max); left -= n; self.give_stack(ItemStack::new(thing, n)); }
        } else if let Some(p) = self.pos_of(who) { self.drop_item(p + Vec3::new(0.0, 0.5, 0.0), ItemStack::new(thing, count.min(99)), Vec3::new(0.0, 2.0, 0.0)); }
    }
    pub fn give_stack(&mut self, st: ItemStack) {
        let reg = self.reg.clone();
        let mut left = self.inv.add(&reg, st.clone());
        // a full pack overflows into the bags of a pack animal beside you
        if left > 0 { left = inventory::pack_add(self, ItemStack { count: left, ..st.clone() }); }
        if left > 0 { let at = self.player.pos + Vec3::new(0.0, 1.0, 0.0); if let Some(id) = self.drop_item(at, ItemStack { count: left, ..st }, Vec3::ZERO) && let Some(e) = self.ents.get_mut(id) { e.cool[0] = (self.tick + 40) as u32; } }
        else { let at = self.player.pos; self.sound(at, sym!("pickup"), 0.4, 1.0); }
    }
}

impl World {
    /// Property changes of laws that only hold in a place (`LawScope::Region` / `Sphere`). The registry carries
    /// World-scope laws only, so whoever keeps instance props (creatures, the player) or tests a block in a rule
    /// condition calls this with the thing's position. `props` starts as the effective props and is changed in place.
    pub fn scoped_mods(&self, at: BlockPos, kind: Kinds, key: Sym, tags: &[Sym], props: &mut Props) {
        if !self.has_scoped { return; }
        let base = *props;
        for l in &self.laws_view {
            if l.scope == LawScope::World || !matches!(l.status, LawStatus::Active | LawStatus::Locked) || !l.scope.contains(at) { continue; }
            for m in &l.mods { if m.sel.matches(kind, key, tags, &base) { let v = if l.strength < 100 && matches!(m.op, Math::Add | Math::Sub) { (m.v as u32 * l.strength as u32 / 100) as u8 } else { m.v }; props.apply(m.prop, m.op, v); } }
        }
    }
    /// True when an active law that only holds in a place covers `at` (cheap pre-check for the above).
    pub fn in_scoped_law(&self, at: BlockPos) -> bool { self.has_scoped && self.laws_view.iter().any(|l| l.scope != LawScope::World && matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.scope.contains(at)) }
}

// ------------------------------------------------------------------ laws and the registry

fn law_signature(laws: &[Law]) -> u64 {
    let mut h = 0x1A75u64;
    for l in laws { h = rng::hash2(h, l.id.0 as u64 ^ ((l.status as u64) << 32) ^ ((l.strength as u64) << 40) ^ ((l.mods.len() as u64) << 48) ^ ((l.dials.len() as u64) << 52) ^ ((l.rules.len() as u64) << 56)); }
    rng::hash2(h, laws.len() as u64)
}

/// Once per tick after ops: if the law set changed, refresh dials, the laws view and the registry.
pub(crate) fn refresh_laws(w: &mut World, force: bool) {
    let sig = law_signature(&w.law.laws) ^ (w.law.version() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if sig != w.law_sig || force {
        w.law_sig = sig;
        w.laws_view.clone_from(&w.law.laws);
        w.has_scoped = w.laws_view.iter().any(|l| l.scope != LawScope::World && matches!(l.status, LawStatus::Active | LawStatus::Locked) && !l.mods.is_empty());
        w.registry_dirty = true; w.hud_dirty = true;
    }
    // dials can drift without the set changing (expiry, strength ramps inside ws-law)
    if w.tick.is_multiple_of(20) || force || w.registry_dirty { for d in Dial::ALL { w.dials[*d as usize] = validate::clamp_dial(*d, w.law.dial(*d)); } }
    if w.registry_dirty { rebuild_registry(w); }
}

/// Recompute effective properties from the active World-scope laws and tell everyone who caches them.
pub(crate) fn rebuild_registry(w: &mut World) {
    w.registry_dirty = false;
    // scaled by strength and wildness, World-scope laws only, in LawId order
    let mods: Vec<PropMod> = w.law.prop_mods();
    let refs: Vec<&PropMod> = mods.iter().collect();
    Arc::make_mut(&mut w.reg).rebuild(&refs);
    refresh_ids(w);
    crate::light::registry_changed(w);
    rules::rebuild(w);
    creatures::rebuild(w);
    w.render.push(RenderEvent::Registry(w.reg.clone()));
    w.inv.touch(); w.hud_dirty = true;
}

pub(crate) fn refresh_ids(w: &mut World) {
    let reg = &w.reg;
    w.ids.cairn = reg.blocks.iter().position(|b| b.role == BlockRole::Cairn).map(|i| BlockId(i as u16)).unwrap_or(BlockId::AIR);
    w.ids.shape = physics::shape_lut(reg);
    // the Creative spell book: compiled again only when the list of spells changed
    if w.all_spells.len() != reg.spells.len() || w.all_spells.last().map(|s| s.key) != reg.spells.last().map(|s| s.key) { w.all_spells = reg.spells.iter().map(|d| { let mut d = d.clone(); ws_create::magic::compile(&mut d); d }).collect(); }
}

fn is_core(reg: &Registry, t: Thing) -> bool {
    match t.kind { ThingKind::Block => reg.block_by_key(t.key).is_some_and(|d| d.origin == Origin::Core), ThingKind::Item => reg.item(t.key).is_some_and(|d| d.origin == Origin::Core), ThingKind::Creature => reg.species(t.key).is_some_and(|d| d.origin == Origin::Core), ThingKind::Spell => reg.spell(t.key).is_some_and(|d| d.origin == Origin::Core), ThingKind::Building => reg.structure(t.key).is_some_and(|d| d.origin == Origin::Core) }
}
fn set_origin(c: &mut Creation, o: Origin) { match c { Creation::Block(d) => d.origin = o, Creation::Item(d) => d.origin = o, Creation::Species(d) => d.origin = o, Creation::Spell(d) => d.origin = o, Creation::Building(d) => d.origin = o } }
fn origin_of(c: &Creation) -> &Origin { match c { Creation::Block(d) => &d.origin, Creation::Item(d) => &d.origin, Creation::Species(d) => &d.origin, Creation::Spell(d) => &d.origin, Creation::Building(d) => &d.origin } }

/// Validate a creation and add it to this world's registry. Shipped content can never be replaced.
/// `origin` overrides the record's own when it claims to be Core.
pub fn register(w: &mut World, mut c: Creation, origin: Origin) -> Option<Thing> {
    if validate::creation(&mut c, &w.reg).is_err() { return None; }
    if *origin_of(&c) == Origin::Core || origin != Origin::Imported { set_origin(&mut c, origin); }
    let thing = c.thing();
    if w.reg.exists(thing) && is_core(&w.reg, thing) { return None; }
    let reg = Arc::make_mut(&mut w.reg);
    if !reg.insert(c.clone(), true) { return None; }
    let id = if thing.kind == ThingKind::Block { reg.block_id(thing.key).0 } else { 0 };
    match w.creations.iter_mut().find(|x| x.1.thing() == thing) { Some(x) => *x = (id, c), None => w.creations.push((id, c)) }
    w.retired.retain(|t| *t != thing);
    w.registry_dirty = true;
    Some(thing)
}

/// Stop a creation from spreading or appearing by itself. What already exists stays.
pub fn retire(w: &mut World, thing: Thing) {
    let Some(i) = w.creations.iter().position(|c| c.1.thing() == thing) else { return };
    let mut c = w.creations[i].1.clone();
    match &mut c {
        Creation::Block(d) => { d.props.set(Prop::Spread, 0); d.props.set(Prop::Growth, 0); d.rules.retain(|r| !r.effects.iter().any(|e| matches!(e, Effect::Spread { .. } | Effect::Spawn { .. }))); }
        Creation::Species(d) => { d.habitat.weight = 0; d.props.set(Prop::Breeds, 0); d.rules.retain(|r| !r.effects.iter().any(|e| matches!(e, Effect::Spawn { .. }))); }
        _ => {}
    }
    let reg = Arc::make_mut(&mut w.reg);
    if let Creation::Block(d) = &c { reg.insert_block_at(BlockId(w.creations[i].0), d.clone()); } else { reg.insert(c.clone(), true); }
    w.creations[i].1 = c;
    if !w.retired.contains(&thing) { w.retired.push(thing); w.retired.sort(); }
    if thing.kind == ThingKind::Spell { w.player.spells.retain(|s| s.key != thing.key); }
    w.registry_dirty = true; w.hud_dirty = true;
    let name = w.reg.name(thing).to_string();
    w.toast("Retired", &name, sym!("page"));
}

// ------------------------------------------------------------------ villagers and the first tick

pub(crate) fn spawn_villager(w: &mut World, v: &AuthoredVillager) -> Option<EntityId> {
    if w.people.len() >= 4096 { return None; }
    let row = w.people.len() as u16;
    w.people.push(v.look.clone());
    match crate::villager_body::spawn_villager(w, v, row) {
        Some(id) => { if v.key.is_some() { w.villager_keys.insert(id.0, v.key); } w.mind.add(id, v); if !v.name.is_empty() { w.magic.set_name(id, &v.name); } w.people_dirty = true; Some(id) }
        None => { w.people.truncate(row as usize); None }
    }
}

/// First tick of a new world, once the columns around the start exist.
pub(crate) fn populate(w: &mut World) {
    w.player.populated = true;
    // stand on real ground
    let sp = BlockPos::from_vec(w.player.pos);
    if let Some(y) = w.stand_y(sp.x, sp.z) && (w.solid(sp) || !w.solid(sp.down())) && (y - sp.y).abs() < 48 && !w.solid(BlockPos::new(sp.x, y, sp.z)) { w.player.pos.y = y as f32; w.player.prev = w.player.pos; w.player.spawn = w.player.pos; }
    let content = ws_content::content();
    let want = w.settings.villager_count as usize;
    for v in content.villagers.iter().take(want) { spawn_villager(w, v); }
    if want > content.villagers.len() && w.settings.classic_valley {
        let home = content.villagers.first().map(|v| BlockPos::new(v.home.0, v.home.1, v.home.2)).unwrap_or(sp);
        for n in content.villagers.len()..want.min(limits::VILLAGERS) { let v = ws_mind::MindState::invent(w.seed, n as u32, home); if v.key.is_some() || !v.name.is_empty() { spawn_villager(w, &v); } }
    } else if !w.settings.classic_valley && content.villagers.is_empty() {
        let mut folk: Vec<AuthoredVillager> = (0..want.min(limits::VILLAGERS)).map(|n| ws_mind::MindState::invent(w.seed, n as u32, sp)).collect();
        let roofs: Vec<u32> = (0..folk.len() as u32).map(|i| i / 3).collect(); ws_mind::MindState::families(w.seed, &mut folk, &roofs);
        for v in &folk { if v.key.is_some() || !v.name.is_empty() { spawn_villager(w, v); } }
    }
    // spells everyone starts with
    let mut magic = std::mem::take(&mut w.magic);
    for s in ws_create::magic::starter_spells(&w.reg) { if w.player.spells.len() < 9 { magic.learn(&*w, EntityId::PLAYER, &s); w.player.spells.push(s); } }
    w.magic = magic;
    // a world born with a strange truth
    if !w.settings.strange_truth.is_empty() && let Some(mut law) = ws_create::truth_to_law(&w.settings.strange_truth, &w.reg) {
        law.cause.kind = CauseKind::Origin; if law.cause.line.is_empty() { law.cause.line = format!("The world began with a truth: {}", w.settings.strange_truth); }
        w.ops.push(Op::ProposeLaw(Box::new(law)));
    }
    w.hud_dirty = true;
}

/// People the settlements of the wild (docs/build/settlements.md). Each is peopled once, when the player first
/// comes near with its square loaded; its people are put by when the player is far and come back the same.
pub(crate) fn settle_step(w: &mut World) {
    if !w.tick.is_multiple_of(200) || !w.player.populated { return; }
    let at = BlockPos::from_vec(w.player.pos);
    let far2 = |c: BlockPos, r: i64| { let (dx, dz) = ((c.x - at.x) as i64, (c.z - at.z) as i64); dx * dx + dz * dz > r * r };
    // put by the people of places left far behind; bring back those of places approached again
    let ids: Vec<u64> = w.settled.keys().copied().collect();
    for id in ids {
        let Some(s) = w.settled.get(&id) else { continue };
        let center = s.center;
        if !s.out.is_empty() && far2(center, 480) {
            let out = std::mem::take(&mut w.settled.get_mut(&id).expect("settled").out);
            let mut stored = Vec::new();
            for e in out { if let Some(body) = w.ents.take_out(e) { stored.push(body); } }
            if let Some(s) = w.settled.get_mut(&id) { s.stored = stored; }
        } else if !s.stored.is_empty() && !far2(center, 400) && w.is_loaded(center) {
            let stored = std::mem::take(&mut w.settled.get_mut(&id).expect("settled").stored);
            let mut out = Vec::new(); let mut alive = w.ents.list.iter().filter(|e| e.kind == EntKind::Villager && e.alive).count();
            let mut kept = Vec::new();
            for body in stored { let eid = body.id; if alive < limits::VILLAGERS && w.ents.restore(body.clone()) { out.push(eid); alive += 1; } else { kept.push(body); } }
            if let Some(s) = w.settled.get_mut(&id) { s.out = out; s.stored = kept; }
        } else if !s.out.is_empty() {
            // the dead are not replaced
            let ents = &w.ents; if let Some(s) = w.settled.get_mut(&id) { s.out.retain(|e| ents.get(*e).is_some()); }
        }
    }
    // new places: asked for only after the player has moved (no work while standing still)
    if w.settings.villager_count == 0 || w.settled_at.dist2(at) < 48 * 48 || w.settled.len() >= 256 { return; }
    w.settled_at = at;
    for s in w.generator.settlements_near(at.x, at.z, 320) {
        if s.abandoned || w.settled.contains_key(&s.id) || !w.is_loaded(s.center) || s.homes.is_empty() || s.works.is_empty() { continue; }
        let alive = w.ents.list.iter().filter(|e| e.kind == EntKind::Villager && e.alive).count();
        let n = s.homes.len().min((w.settings.villager_count as usize / 2).max(3)).min(limits::VILLAGERS.saturating_sub(alive));
        let mut out = Vec::new(); let (mut folk, mut roofs, mut doors) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            let (bed, door) = s.homes[i]; let (job, work) = s.works[i % s.works.len()];
            let mut v = ws_mind::MindState::invent(rng::hash2(w.seed, s.id), i as u32, bed);
            v.job = job; v.work = (work.x, work.y, work.z);
            if v.key.is_none() || w.villager_keys.values().any(|k| *k == v.key) { v.key = Sym::new(&format!("settler_{:x}_{i}", s.id & 0xFFFF_FFFF)); }
            roofs.push(s.homes.iter().position(|h| h.1 == door).unwrap_or(i) as u32); doors.push(door); folk.push(v);
        }
        ws_mind::MindState::families(rng::hash2(w.seed, s.id), &mut folk, &roofs);
        let mut ties = Vec::new();
        for (v, door) in folk.into_iter().zip(doors) {
            if !w.is_loaded(door) { continue; }
            if let Some(id) = spawn_villager(w, &v) {
                ties.push((id, v.relations));
                if let Some(e) = w.ents.get_mut(id) { e.pos = Vec3::new(door.x as f32 + 0.5, door.y as f32, door.z as f32 + 0.5); e.prev = e.pos; e.persist = true; }
                out.push(id);
            }
        }
        w.mind.tie(&ties);
        w.settled.insert(s.id, crate::world::Settled { center: s.center, out, stored: Vec::new() });
    }
}

// ------------------------------------------------------------------ ops

pub(crate) fn apply_ops(w: &mut World) {
    let mut total = 0usize;
    for _round in 0..4 {
        if w.ops.is_empty() { break; }
        let mut ops = std::mem::take(&mut w.ops);
        for op in ops.drain(..) { total += 1; if total > 4096 { break; } apply(w, op); }
        if w.ops.is_empty() { w.ops = ops; } // keep the allocation
    }
    w.ops.clear();
}

fn apply(w: &mut World, op: Op) {
    match op {
        Op::Goal { who, goal, target, at, ticks, speed_pct } => { if w.ents.get(who).is_some() && !w.village.holds(who, w.tick) { creatures::set_goal(w, who, goal, target, at, ticks, speed_pct.clamp(10, 250)); } }
        Op::Speech { who, text, mood, reply } => {
            let text = ws_types::text::clean(&text, limits::SAY_LEN); if text.is_empty() { return; }
            if w.pos_of(who).is_some() { w.render.push(RenderEvent::Bubble { who, text, mood }); }
            if reply || who == w.player.talk { w.hud_dirty = true; }
        }
        Op::SetMood { who, mood, strength } => { if let Some(e) = w.ents.get_mut(who) { e.mood = mood; e.mood_strength = strength.min(100); } }
        Op::ProposeLaw(law) => {
            let mut law = *law;
            if validate::law(&mut law, &w.reg).is_err() { return; }
            let (key, at) = (law.key, law.cause.at);
            if let Some(id) = w.law.enact(law, w.tick) { w.emit(at, EntityId::NONE, EventKind::LawBorn { law: id, key }); w.hud_dirty = true; }
        }
        Op::SetLaw { law, status, why } => { let why = ws_types::text::clean(&why, limits::LORE_LEN); if w.law.set_status(law, status, &why, w.tick) { let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::NONE, EventKind::LawChanged { law, status }); w.hud_dirty = true; } }
        Op::Record(mut e) => { e.title = ws_types::text::clean(&e.title, limits::NAME_LEN * 3); e.text = ws_types::text::clean(&e.text, limits::LORE_LEN * 2); if e.tick == 0 { e.tick = w.tick; } w.law.record(*e); w.hud_dirty = true; }
        // A law that has just settled is told with its page in the book: the interface gives it the sealed page instead of a slip.
        Op::Toast { title, text, icon } => { let entry = w.law.laws.iter().rev().take(8).find(|l| l.name == title && w.tick.saturating_sub(l.born) < 200).map_or(EntryId(0), |l| l.entry); w.render.push(RenderEvent::Toast { title: ws_types::text::clean(&title, 80), text: ws_types::text::clean(&text, limits::LORE_LEN), icon, entry }); }
        Op::Spawn { species, at, count, r } => {
            if !w.reg.species_ix.contains_key(&species) { return; }
            let mut rg = w.rng(rng::hash_pos(species.stable_hash(), at.x, at.y, at.z), 0x59A7);
            let r = r.min(16) as i32;
            for _ in 0..count.min(8) {
                let (x, z) = (at.x + rg.range(-r, r), at.z + rg.range(-r, r));
                if !w.is_loaded(BlockPos::new(x, at.y, z)) { continue; }
                // nearest standable cell to the asked height
                let mut y = at.y.clamp(1, WORLD_HEIGHT - 2); let mut found = false;
                for d in 0..12 { for s in [d, -d] { let p = BlockPos::new(x, y + s, z); if p.in_height() && !w.solid(p) && !w.solid(p.up()) && (w.solid(p.down()) || w.bprops(p).has(Prop::Fluid)) { y += s; found = true; break; } } if found { break; } }
                if !found { continue; }
                spawn::spawn_creature(w, species, Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5));
            }
        }
        Op::SpawnVillager(v) => { if w.ents.list.iter().filter(|e| e.kind == EntKind::Villager && e.alive).count() < limits::VILLAGERS { spawn_villager(w, &v); } }
        Op::Kill { who } => { if who == EntityId::PLAYER { player::hurt(w, 1000, DamageKind::Magic, EntityId::NONE); } else if w.ents.get(who).is_some() { combat::kill(w, who, EntityId::NONE); } }
        Op::Hurt { who, amount, kind, by } => { w.hurt(who, amount.min(1000), kind, by); }
        Op::Register(c) => { let c = Box::new(crate::proving::with(w, |w, st| crate::proving::hook::director(w, st, *c))); let o = match origin_of(&c) { Origin::Core => Origin::Director, o => o.clone() }; if let Some(t) = register(w, *c, o) { let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::NONE, EventKind::CreationStage { thing: t, stage: 0 }); } }
        Op::Retire(t) => retire(w, t),
        Op::SetBlock { at, to, soft } => {
            if !at.in_height() || !w.is_loaded(at) { return; }
            let id = if to == sym!("air") { BlockId::AIR } else { let b = w.reg.block_id(to); if b.is_air() { return; } b };
            if soft && !w.replaceable(at) { return; }
            let from = w.def_at(at).key;
            if w.chests.contains_key(&at) { inventory::spill(w, at); }
            if w.set_cell(at, Cell::new(id)).is_some() { w.emit(at, EntityId::NONE, EventKind::BlockChanged { from, to }); }
        }
        Op::Ignite { at } => { if w.is_loaded(at) && w.settings.rules.fire_spreads { crate::natives::ignite(w, at, EntityId::NONE); } }
        Op::Stamp { structure, at, turn, rate } => { if w.reg.structure(structure).is_some() && w.stamps.len() < 16 { w.stamps.push(StampJob { structure, at, turn: turn & 3, rate: rate.clamp(1, 512), next: 0, by: EntityId::NONE }); } }
        Op::Weather { kind, ticks } => crate::time::set_weather(w, kind, ticks),
        Op::Explode { at, r, power } => { if w.is_loaded(at) { crate::natives::explode(w, at, r.clamp(1, limits::EFFECT_RADIUS), power.min(100), EntityId::NONE); } }
        Op::Fx { at, fx, color, sound } => { if fx.is_some() { w.fx(at.center(), fx, color, 12); }
        if sound.is_some() { w.sound(at.center(), sound, 0.8, 1.0); } }
        Op::Forming { at, kind, ticks, color } => w.render.push(RenderEvent::Forming { at: at.center(), size: 1.0, kind, ticks: ticks.min(2400), color }),
        Op::Ripple { at, color } => w.render.push(RenderEvent::Ripple { at: at.center(), color }),
        Op::GiveItem { to, thing, count } => w.give(to, thing, count),
        Op::TakeItem { from, thing, count } => { if from == EntityId::PLAYER { w.inv.take(thing, count as u32); } }
        Op::Ai(req) => { if w.settings.ai_enabled { w.render.push(RenderEvent::Ai(req)); } }
        Op::Emit(mut e) => { e.tick = w.tick; if w.events.len() < limits::EVENTS_PER_TICK { w.events.push(*e); } }
    }
}

// ------------------------------------------------------------------ creations

/// Fusion or description accepted: the thing forms in front of the player for a few seconds (fusion.md 8).
/// The one door for fusing and describing: the gifts this kind of thing needs, then the offering against its
/// worth (which may shrink the draft and takes Wonder and, for a description, what is held), then it forms.
pub(crate) fn make(w: &mut World, mut made: ws_create::Made, how: Verb, words: String, mut inputs: Vec<ItemStack>, parents: Vec<Thing>, mut parts: Vec<Creation>) {
    let fused = how == Verb::Fuse;
    let give_back = |w: &mut World, inputs: Vec<ItemStack>| for s in inputs { w.give_stack(s); };
    if w.settings.mode != GameMode::Creative {
        for (g, need) in making_needs(&made.creation, fused) { if need > 0 && crate::gifts::level(w, g) < need { give_back(w, inputs); refuse(w, g, need); return; } }
    }
    let (jar, sel) = (crate::gifts::wonder(w), w.player.selected);
    let held = w.inv.get(sel).cloned();
    // the parts a sentence invents are priced with the thing itself and may come back marked down
    let count = match crate::gifts::settle_parts(w, &mut made, &mut parts, fused, &inputs) {
        Ok(n) => n,
        Err(line) => { give_back(w, inputs); refuse_line(w, if fused { Gift::Joining.label() } else { Gift::Imagining.label() }, line); return; }
    };
    // what the settling took from the hand and the jar comes back if the forming is cancelled
    if let Some(h) = held { let left = w.inv.get(sel).map(|s| s.count).unwrap_or(0); if left < h.count && inputs.len() < 4 { inputs.push(ItemStack { count: h.count - left, ..h }); } }
    let wonder = jar.saturating_sub(crate::gifts::wonder(w));
    begin_forming(w, made, how, words, inputs, parents, parts, count, wonder);
}

pub(crate) fn begin_forming(w: &mut World, made: ws_create::Made, how: Verb, words: String, inputs: Vec<ItemStack>, parents: Vec<Thing>, parts: Vec<Creation>, count: u16, wonder: u16) {
    if w.forming.len() >= 4 { for s in inputs { w.give_stack(s); } crate::gifts::refund(w, wonder); inventory::deny(w, "Too many things are forming already."); return; }
    let mut c = made.creation;
    set_origin(&mut c, Origin::Player { parents, words: words.clone() });
    let thing = c.thing();
    let known = w.reg.exists(thing);
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    let at = match physics::raycast(w, eye, dir, 3.0, false) { Some(h) => h.pos.step(h.face), None => BlockPos::from_vec(eye + dir * 2.5) };
    let creative = w.settings.mode == GameMode::Creative;
    let ticks: u64 = if creative { 2 } else if known { 17 } else { 51 };
    // a live proving ground asks for its own trial (and the app asks the AI beside it)
    let ai = !known && !creative && w.settings.ai_enabled && !w.proving.live;
    // tidied here exactly as loading tidies it, so a save in the middle of a making changes nothing
    { let reg = crate::proving::with_parts(&w.reg, &parts); let mut t = c.clone(); if validate::creation(&mut t, &reg).is_ok() { c = t; } }
    w.forming_serial = w.forming_serial.wrapping_add(1);
    let id = w.forming_serial;
    w.render.push(RenderEvent::Forming { at: at.center(), size: 1.0, kind: thing.kind, ticks: ticks as u16, color: made.color });
    w.sound(at.center(), sym!("forming_start"), 0.9, 1.0);
    if ai { w.render.push(RenderEvent::Ai(Box::new(AiRequest::Enrich { id, words: words.clone(), draft: Box::new(c.clone()) }))); }
    w.forming.push(FormingJob { id, creation: c, at, done_at: w.tick + ticks, deadline: w.tick + 8 + 120 + 27, how, words, color: made.color, instability: made.instability, waiting_ai: ai, count, inputs, from: w.player.pos, started: w.tick, known, parts, wonder });
    crate::proving::with(w, |w, st| crate::proving::hook::forming(w, st, id));
    w.hud_dirty = true;
}

/// An AI answer for a forming thing. It may only refine the draft: same kind, same key.
pub(crate) fn enrich_forming(w: &mut World, id: u32, reply: Option<Creation>) {
    let tick = w.tick; let reg = w.reg.clone(); let creative = w.settings.mode == GameMode::Creative;
    let mut capped: Option<(Creation, Creation)> = None;
    let Some(j) = w.forming.iter_mut().find(|j| j.id == id && j.waiting_ai) else { return };
    // its rules may name things that come with it
    let reg = crate::proving::with_parts(&reg, &j.parts);
    j.waiting_ai = false;
    if let Some(mut c) = reply && std::mem::discriminant(&c) == std::mem::discriminant(&j.creation) {
        match (&mut c, &j.creation) { (Creation::Block(d), Creation::Block(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Item(d), Creation::Item(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Species(d), Creation::Species(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Spell(d), Creation::Spell(o)) => { d.key = o.key; d.origin = o.origin.clone(); } (Creation::Building(d), Creation::Building(o)) => { d.key = o.key; d.origin = o.origin.clone(); } _ => {} }
        // an answer may restyle what was paid for, never enrich it
        if validate::creation(&mut c, &reg).is_ok() { let paid = j.creation.clone(); capped = Some((paid, c)); }
    }
    j.done_at = j.done_at.max(tick + if creative { 1 } else { 27 });
    if let Some((paid, mut c)) = capped { if !crate::gifts::free(w) { ws_create::worth::clamp_to(&mut c, ws_create::worth::of_creation(&paid, &reg), &reg); } if let Some(j) = w.forming.iter_mut().find(|j| j.id == id) { j.creation = c; } }
}

pub(crate) fn forming_step(w: &mut World) {
    if w.forming.is_empty() { return; }
    let mut i = 0;
    while i < w.forming.len() {
        let j = &w.forming[i];
        let early = w.tick + 27 < j.done_at || j.waiting_ai;
        // walking away or getting hurt while it gathers cancels it and gives everything back
        if early && (w.player.pos.distance(j.from) > 4.0 || w.player.hurt_at > j.started || w.player.dead) {
            let j = w.forming.remove(i);
            for s in j.inputs { w.give_stack(s); }
            crate::gifts::refund(w, j.wonder);
            w.fx(j.at.center(), sym!("fizzle"), j.color, 10); w.sound(j.at.center(), sym!("deny"), 0.6, 0.8);
            w.hud_dirty = true; continue;
        }
        if (w.tick >= j.done_at && !j.waiting_ai) || w.tick >= j.deadline { let j = w.forming.remove(i); finish_forming(w, j); continue; }
        i += 1;
    }
}

fn finish_forming(w: &mut World, j: FormingJob) {
    let origin = origin_of(&j.creation).clone();
    let name = j.creation.name().to_string();
    let draft_thing = j.creation.thing();
    let spell = if let Creation::Spell(d) = &j.creation { Some(d.clone()) } else { None };
    // what the sentence invented on the way goes in first, or the rule that names it would be dropped
    if !j.known { for part in j.parts { if !w.reg.exists(part.thing()) { register(w, part, origin.clone()); } } }
    let thing = if j.known { Some(draft_thing) } else { register(w, j.creation, origin) };
    let Some(thing) = thing else { for s in j.inputs { w.give_stack(s); } crate::gifts::refund(w, j.wonder); inventory::deny(w, "It would not hold together."); w.fx(j.at.center(), sym!("fizzle"), j.color, 10); return };
    match thing.kind {
        ThingKind::Block | ThingKind::Item => { // the registry is rebuilt later this tick; hand it over now
            let st = ItemStack::new(thing, j.count); let left = { let reg = w.reg.clone(); w.inv.add(&reg, st.clone()) };
            if left > 0 { w.drop_item(j.at.center(), ItemStack { count: left, ..st }, Vec3::new(0.0, 2.0, 0.0)); }
        }
        ThingKind::Creature => { w.ops.push(Op::Spawn { species: thing.key, at: j.at, count: 1, r: 1 }); }
        ThingKind::Spell => { if let Some(mut s) = spell { ws_create::magic::compile(&mut s); learn_spell(w, s); } }
        ThingKind::Building => {}
    }
    w.emit(j.at, EntityId::PLAYER, EventKind::Created { thing, how: j.how, words: j.words });
    w.fx(j.at.center(), sym!("stars"), j.color, 20); w.sound(j.at.center(), sym!("forming_end"), 1.0, 1.0);
    let line = match thing.kind { ThingKind::Building => "Place it from your Creations.", ThingKind::Creature => "It lives.", ThingKind::Spell => "You know a new spell.", _ => "It is in your pack." };
    w.render.push(RenderEvent::Toast { title: name, text: line.into(), icon: sym!("stars"), entry: EntryId(0) });
    w.hud_dirty = true;
}

pub(crate) fn learn_spell(w: &mut World, s: SpellDef) -> bool {
    if w.player.spells.iter().any(|x| x.key == s.key) { return false; }
    if w.player.spells.len() >= 24 { inventory::deny(w, "Your spell book is full."); return false; }
    let mut magic = std::mem::take(&mut w.magic); magic.learn(&*w, EntityId::PLAYER, &s); w.magic = magic;
    w.player.spells.push(s); w.hud_dirty = true; true
}

/// Command::SaveBuilding: copy a box of the world into a structure the player can stamp again.
pub(crate) fn save_building(w: &mut World, a: BlockPos, b: BlockPos, name: &str) {
    let (lo, hi) = (BlockPos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), BlockPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)));
    let wide = (hi.x as i64 - lo.x as i64 + 1, hi.y as i64 - lo.y as i64 + 1, hi.z as i64 - lo.z as i64 + 1);
    let name = ws_types::text::clean(name, limits::NAME_LEN);
    if wide.0 > 48 || wide.1 > 48 || wide.2 > 48 || name.is_empty() || !w.is_loaded(lo) || !w.is_loaded(hi) { inventory::deny(w, "A building can be 48 blocks a side at most."); return; }
    let size = (wide.0 as i32, wide.1 as i32, wide.2 as i32);
    let mut palette: Vec<Sym> = vec![Sym::NONE]; let mut layers = Vec::with_capacity(size.1 as usize);
    for y in 0..size.1 { let mut rows = Vec::with_capacity(size.2 as usize); for z in 0..size.2 { let mut row = String::with_capacity(size.0 as usize); for x in 0..size.0 {
        let c = w.get_cell(lo.offset(x, y, z));
        if c.is_air() { row.push('.'); continue; }
        let key = w.reg.block(c.block()).key;
        let ix = match palette.iter().position(|k| *k == key) { Some(i) => i, None => { if palette.len() >= 60 { inventory::deny(w, "Too many kinds of block for one building."); return; } palette.push(key); palette.len() - 1 } };
        row.push(match ix { 1..=26 => (b'a' + ix as u8 - 1) as char, 27..=52 => (b'A' + ix as u8 - 27) as char, _ => (b'0' + ix as u8 - 53) as char });
    } rows.push(row); } layers.push(rows); }
    if palette.len() < 2 { inventory::deny(w, "There is nothing there to save."); return; }
    let mut key = Sym::slug(&name); let mut n = 2;
    while key.is_none() || w.reg.structure(key).is_some() { key = Sym::slug(&format!("{name} {n}")); n += 1; if n > 99 { return; } }
    let def = StructureDef { key, name: name.clone(), tags: vec![sym!("built")], size: (size.0 as u8, size.1 as u8, size.2 as u8), palette, layers, sink: 0, origin: Origin::Player { parents: vec![], words: name.clone() }, ..Default::default() };
    let o = def.origin.clone();
    if let Some(t) = register(w, Creation::Building(def), o) { w.emit(lo, EntityId::PLAYER, EventKind::Created { thing: t, how: Verb::Build, words: name.clone() }); w.toast(&name, "Saved to your Creations.", sym!("page")); w.hud_dirty = true; }
}

/// Command::PlaceBuilding. Survival pays in blocks from the pack; Creative is free.
pub(crate) fn place_building(w: &mut World, key: Sym, at: BlockPos, turn: u8) {
    let reg = w.reg.clone();
    let Some(d) = reg.structure(key) else { return };
    if at.center().distance(w.player.pos) > 64.0 || !w.is_loaded(at) || w.stamps.len() >= 16 { return; }
    // Raising: the gift, its size limit and every block of the bill from the pack (nothing in Creative)
    if let Err(line) = crate::gifts::raise(w, key) { refuse_line(w, Gift::Raising.label(), line); return; }
    let _ = d;
    w.stamps.push(StampJob { structure: key, at, turn: turn & 3, rate: 48, next: 0, by: EntityId::PLAYER });
}

/// Stamp jobs lay their blocks a few per tick, bottom layer first.
pub(crate) fn stamp_step(w: &mut World) {
    if w.stamps.is_empty() { return; }
    let reg = w.reg.clone();
    let mut budget = limits::EDITS_PER_TICK as u32 / 4;
    let mut i = 0;
    while i < w.stamps.len() {
        let j = w.stamps[i].clone();
        let Some(d) = reg.structure(j.structure) else { w.stamps.remove(i); continue };
        let (sx, sy, sz) = (d.size.0 as u32, d.size.1 as u32, d.size.2 as u32);
        let total = sx * sy * sz; let mut next = j.next; let mut placed = 0u32;
        while next < total && placed < j.rate as u32 && budget > 0 {
            let (x, z, y) = (next % sx, (next / sx) % sz, next / (sx * sz)); next += 1;
            let Some(b) = d.layers.get(y as usize).and_then(|l| l.get(z as usize)).and_then(|r| r.as_bytes().get(x as usize)) else { continue };
            let Some(pi) = validate::palette_index(*b) else { continue };
            let Some(key) = d.palette.get(pi) else { continue };
            let (x, z) = (x as i32, z as i32);
            let (rx, rz) = match j.turn & 3 { 0 => (x, z), 1 => (sz as i32 - 1 - z, x), 2 => (sx as i32 - 1 - x, sz as i32 - 1 - z), _ => (z, sx as i32 - 1 - x) };
            let p = j.at.offset(rx, y as i32 - d.sink as i32, rz);
            if !p.in_height() || !w.is_loaded(p) { continue; }
            let id = if *key == sym!("air") { BlockId::AIR } else { reg.block_id(*key) };
            if *key != sym!("air") && id.is_air() { continue; }
            if w.chests.contains_key(&p) { inventory::spill(w, p); }
            if w.set_cell(p, Cell::new(id)).is_some() { placed += 1; budget -= 1; if j.by == EntityId::PLAYER && !id.is_air() { let e = w.player.placed.entry((p.x >> 4, p.z >> 4)).or_insert((0, [0; 3])); e.0 += 1; e.1[0] += p.x as i64; e.1[1] += p.y as i64; e.1[2] += p.z as i64; w.player.placed_total = w.player.placed_total.wrapping_add(1); } }
        }
        if placed > 0 && w.tick.is_multiple_of(4) { let c = j.at.center(); w.sound(c, sym!("place_wood"), 0.5, 1.0); }
        if next >= total { w.stamps.remove(i); if j.by == EntityId::PLAYER { w.emit(j.at, EntityId::PLAYER, EventKind::BlockPlaced { block: d.palette.get(1).copied().unwrap_or(Sym::NONE) }); } } else { w.stamps[i].next = next; i += 1; }
        if budget == 0 { break; }
    }
}

/// A power the player may not use yet: say so, once, with the way toward it.
pub(crate) fn refuse(w: &mut World, g: Gift, need: u8) {
    let line = crate::gifts::hint(w, g, need);
    inventory::deny(w, &line);
    if w.player.refused_at == 0 || w.tick >= w.player.refused_at + 100 { w.player.refused_at = w.tick.max(1); w.render.push(RenderEvent::Toast { title: g.label().to_string(), text: line, icon: sym!("stars"), entry: EntryId(0) }); }
}
/// Level of a gift needed to bring this kind of thing into being by words or fusion, and which gift it is.
pub(crate) fn making_needs(c: &Creation, fused: bool) -> [(Gift, u8); 2] {
    let first = if fused { Gift::Joining } else { Gift::Imagining };
    match c {
        Creation::Block(d) => [(first, if !fused && !d.tags.iter().any(|t| *t == sym!("plant") || *t == sym!("natural") || *t == sym!("soil") || *t == sym!("stone")) { 2 } else { 1 }), (first, 0)],
        Creation::Item(_) => [(first, 2), (first, 0)],
        Creation::Species(_) => [(first, 3), (Gift::Kinship, 1)],
        Creation::Spell(_) => [(first, 2), (Gift::Spellcraft, 2)],
        Creation::Building(_) => [(first, 1), (Gift::Raising, 1)],
    }
}
/// A refusal in the gifts agent's own words.
pub(crate) fn refuse_line(w: &mut World, title: &str, line: String) {
    inventory::deny(w, &line);
    if w.player.refused_at == 0 || w.tick >= w.player.refused_at + 100 { w.player.refused_at = w.tick.max(1); w.render.push(RenderEvent::Toast { title: title.to_string(), text: line, icon: sym!("stars"), entry: EntryId(0) }); }
}

// ------------------------------------------------------------------ casting

/// Ticks a spell is drawn before it is let go: small ones are a flick of the hand, the big ones can be seen coming.
fn wind_up(d: &SpellDef) -> u8 { match d.power { 0..=44 => 0, 45..=64 => 8, _ => 14 } }

pub(crate) fn cast(w: &mut World, key: Sym) {
    if w.player.dead || w.player.spell_cd > 0 || w.player.casting.is_some() { return; }
    let Some(def) = w.player.spells.iter().find(|s| s.key == key).cloned().or_else(|| w.reg.spell(key).cloned()) else { return };
    let ticks = wind_up(&def);
    if ticks == 0 { release(w, key); return; }
    if let Err(line) = crate::gifts::cast_price(w, &def) { refuse_line(w, Gift::Spellcraft.label(), line); return; }
    w.player.casting = Some((key, ticks)); w.player.spell_cd = ticks as u16 + 1; w.hud_dirty = true;
    let (eye, dir) = (w.player.eye_pos(), w.player.look()); let from = eye + dir * 0.6 - Vec3::Y * 0.25;
    // the mark is inked where the spell will land, not under the ground behind it
    let range = def.range.max(4) as f32; let to = physics::raycast(w, eye, dir, range, false).map_or(eye + dir * range, |h| h.pos.center());
    w.render.push(RenderEvent::Spell { by: EntityId::PLAYER, spell: key, form: def.form, verb: def.verb, from, to, stage: SpellStage::Charge, power: def.power, color: def.color });
}

/// The spell leaves the hand, aimed where the player looks now.
pub(crate) fn release(w: &mut World, key: Sym) {
    if w.player.dead || w.player.spell_cd > 0 { return; }
    let Some(def) = w.player.spells.iter().find(|s| s.key == key).cloned().or_else(|| w.reg.spell(key).cloned().map(|mut s| { ws_create::magic::compile(&mut s); s })) else { return };
    // strong spells cost Wonder on top of sway
    let wonder = match crate::gifts::cast_price(w, &def) { Ok(n) => n, Err(line) => { refuse_line(w, Gift::Spellcraft.label(), line); return; } };
    let (eye, dir) = (w.player.eye_pos(), w.player.look());
    let range = (def.range as f32).max(4.0);
    let hit = physics::raycast(w, eye, dir, range, false);
    let ent = physics::ray_entity(w, eye, dir, hit.map(|h| h.t).unwrap_or(range), w.player.mounted);
    let at = match hit { Some(h) => h.pos, None => BlockPos::from_vec(eye + dir * range) };
    let target = ent.map(|e| e.0).unwrap_or(EntityId::NONE);
    // a focus in the hand steadies the cast
    let focus = w.inv.get(w.player.selected).filter(|s| s.thing.kind == ThingKind::Item && w.reg.item(s.thing.key).is_some_and(|d| d.role == ItemRole::Focus)).map(|s| (w.reg.props(s.thing).get(Prop::Magic) as u32 * 15 / 100) as u8).unwrap_or(0);
    let mut magic = std::mem::take(&mut w.magic);
    magic.set_focus(&*w, EntityId::PLAYER, focus);
    let plan = magic.cast(&*w, EntityId::PLAYER, &def, at, target);
    w.magic = magic;
    let me = BlockPos::from_vec(w.player.pos);
    if plan.outcome == ws_create::magic::Outcome::Refused { inventory::deny(w, &plan.line); if wind_up(&def) > 0 { show_cast(w, EntityId::PLAYER, &def, eye + dir * 0.6, at, &plan); } return; }
    crate::gifts::spend(w, wonder);
    show_cast(w, EntityId::PLAYER, &def, eye + dir * 0.6 - Vec3::Y * 0.25, at, &plan);
    for h in &plan.hits { rules::run(w, &plan.rules, Fire::new(&Trigger::Used, Host::Spell { caster: EntityId::PLAYER, spell: key }, me).by(EntityId::PLAYER).aim(h.who, h.at), plan.power); }
    if !plan.once.is_empty() { // budgets and cooldowns of their own, not those of the first aimed rule
        rules::run(w, &plan.once, Fire::new(&Trigger::Used, Host::Spell { caster: EntityId::PLAYER, spell: Sym::try_new(&format!("{}.once", key.as_str())).unwrap_or(key) }, me).by(EntityId::PLAYER).aim(target, at), plan.power); }
    w.ops.extend(plan.ops);
    w.player.spell_cd = def.cooldown.max(10); w.player.swing = w.player.swing.wrapping_add(1);
    w.sound(eye, if plan.clean { sym!("cast") } else { sym!("miscast") }, 0.9, 1.0);
    if !plan.line.is_empty() && !plan.clean { w.player.hint = ws_types::text::clean(&plan.line, 1024); w.player.hint_until = w.tick + 100; }
    w.hud_dirty = true;
}

/// Tell the renderer and the sound what a cast looks like, stage by stage. Presentation only.
fn show_cast(w: &mut World, by: EntityId, d: &SpellDef, from: Vec3, at: BlockPos, plan: &ws_create::magic::CastPlan) {
    if from.distance(w.player.pos) > 96.0 { return; }
    let home = matches!(d.form, SpellForm::Self_ | SpellForm::Burst);
    let to = if home { w.pos_of(by).unwrap_or(from) } else { plan.hits.first().and_then(|h| w.pos_of(h.who)).map(|p| p + Vec3::Y * 0.6).unwrap_or_else(|| at.center()) };
    let mut push = |stage: SpellStage, to: Vec3| w.render.push(RenderEvent::Spell { by, spell: d.key, form: d.form, verb: d.verb, from, to, stage, power: plan.power.min(100), color: d.color });
    if !plan.clean { push(SpellStage::Fizzle, to); return; }
    push(SpellStage::Release, to);
    if d.form == SpellForm::Bolt { push(SpellStage::Travel, to); }
    push(SpellStage::Impact, to);
}

/// Casts magicians made during `magic.step`: their ops are already queued, the rules run here.
pub(crate) fn npc_casts(w: &mut World) {
    let casts = w.magic.take_npc_casts();
    for c in casts { let Some(p) = w.pos_of(c.caster) else { continue }; show_cast(w, c.caster, &c.spell, p + Vec3::Y * 1.25, c.at, &c.plan); let me = BlockPos::from_vec(p); if !c.plan.once.is_empty() { rules::run(w, &c.plan.once, Fire::new(&Trigger::Used, Host::Spell { caster: c.caster, spell: Sym::NONE }, me).by(c.caster).aim(EntityId::NONE, c.at), c.plan.power); } for h in &c.plan.hits { rules::run(w, &c.plan.rules, Fire::new(&Trigger::Used, Host::Spell { caster: c.caster, spell: Sym::NONE }, me).by(c.caster).aim(h.who, h.at), c.plan.power); } }
}

// ------------------------------------------------------------------ dropped items

/// Dropped stacks fall, float, drift to the player and are picked up.
/// Whoever slipped out of the bottom of the world and must not be lost stands at the player's bed again.
pub(crate) fn fallen(w: &mut World) {
    let home = w.player.spawn;
    for e in &mut w.ents.list { if e.alive && e.pos.y < -24.0 { if e.persist || e.kind == EntKind::Villager { e.pos = home; e.prev = home; e.vel = Vec3::ZERO; } else { e.alive = false; } }
        let l = WORLD_LIMIT - 1; let g = &mut e.goal_at; (g.x, g.y, g.z) = (g.x.clamp(-l, l), g.y.clamp(-64, 512), g.z.clamp(-l, l));
        // and nothing thrown or floating leaves by the top
        if e.pos.y > 480.0 { e.pos.y = 480.0; e.vel.y = e.vel.y.min(0.0); } }
}
pub(crate) fn items_step(w: &mut World) {
    let g = physics::gravity(w);
    let (ppos, pdead) = (w.player.pos + Vec3::new(0.0, 0.9, 0.0), w.player.dead);
    let tick = w.tick; let reg = w.reg.clone();
    let t_touched = Trigger::Touched { by: Sel::default() }.index();
    for i in 0..w.ents.list.len() {
        let e = &w.ents.list[i];
        if !e.alive || e.kind != EntKind::Item { continue; }
        if e.stack.is_empty() || (!e.persist && tick.saturating_sub(e.born) > 6000) { w.ents.list[i].alive = false; continue; }
        if !w.is_loaded(e.block_pos()) { let e = &mut w.ents.list[i]; e.prev = e.pos; continue; }
        // things that act while they lie there: traps and lures (Touched), blast gourds (FlagSet Burning)
        let mut trap = false;
        if e.stack.thing.kind == ThingKind::Item && let Some(ix) = reg.item_ix.get(&e.stack.thing.key).copied() {
            let (id, pos, at, age, flags) = (e.id, e.pos, e.block_pos(), tick.saturating_sub(e.born), e.flags);
            trap = w.rules.wants_ent(Kinds::ITEM, ix, t_touched);
            if trap && (tick + id.0 as u64).is_multiple_of(4) && age > 40 {
                let mut who = EntityId::NONE;
                if !pdead && w.player.pos.distance_squared(pos) < 0.7 { who = EntityId::PLAYER; }
                else { w.ents.for_near(pos, 0.9, |_, o| if who.is_none() && o.is_being() { who = o.id }); }
                if !who.is_none() { rules::fire(w, Fire::new(&Trigger::Touched { by: Sel::default() }, Host::Entity(id), at).by(who)); }
            }
            if (tick + id.0 as u64).is_multiple_of(20) {
                let ip = reg.props(Thing::item(reg.items[ix as usize].key));
                let hot = |c: Cell| !c.is_air() && (c.has(Flag::Burning) || reg.bprops(c.block()).get(Prop::Heat) >= 60);
                if flags & Flag::Burning as u8 == 0 { if (ip.has(Prop::Flammable) || ip.has(Prop::Explosive)) && (hot(w.get_cell(at)) || hot(w.get_cell(at.down()))) {
                    w.ents.list[i].flags |= Flag::Burning as u8; w.ents.list[i].cool[1] = 0;
                    rules::fire(w, Fire::new(&Trigger::FlagSet(Flag::Burning), Host::Entity(id), at));
                } } else {
                    // it burns away in three seconds unless a rule did something with it first
                    let n = { let e = &mut w.ents.list[i]; e.cool[1] += 1; e.cool[1] };
                    w.fx(pos, sym!("flame"), 0xE8A040, 3);
                    if n >= 3 { w.ents.list[i].alive = false; continue; }
                }
            }
        }
        let e = &w.ents.list[i];
        if !e.alive { continue; }
        let mut b = Body { pos: e.pos, vel: e.vel, half_w: e.half_w, height: e.height, on_ground: e.on_ground, ..Body::default() };
        let d = ppos - e.center(); let dist = d.length();
        // a trap is only picked up on purpose: crouch for it
        let ready = tick.saturating_sub(e.born) >= 6 && tick as u32 >= e.cool[0] && (!trap || w.player.crouching);
        let room = !pdead && ready && dist < 2.5 && w.inv.slots[..ARMOR_AT].iter().any(|s| s.is_empty() || (s.thing == e.stack.thing && s.material == e.stack.material && s.count < inventory::stack_max(&reg, s.thing)));
        if room && dist < 0.9 {
            let st = e.stack.clone();
            let left = w.inv.add(&reg, st);
            let e = &mut w.ents.list[i];
            if left == 0 { e.alive = false; } else { e.stack.count = left; }
            let at = e.pos; w.sound(at, sym!("pickup"), 0.5, 1.0 + (tick % 5) as f32 * 0.04);
            continue;
        }
        let resting = e.on_ground && e.vel.length_squared() < 0.0004 && !room;
        if resting && !(tick + e.id.0 as u64).is_multiple_of(10) { let e = &mut w.ents.list[i]; e.prev = e.pos; continue; }
        if room { let pull = d / dist.max(0.01) * 9.0; b.vel += (pull - b.vel) * 0.35; }
        else {
            let cell = w.get_cell(BlockPos::from_vec(b.pos + Vec3::new(0.0, 0.15, 0.0)));
            let fluid = !cell.is_air() && reg.bprops(cell.block()).has(Prop::Fluid);
            if fluid { let buoy = reg.props(e.stack.thing).get(Prop::Buoyant) as f32; b.vel.y += (if buoy >= 30.0 { 1.2 } else { -0.8 } - b.vel.y) * 0.2; b.vel.x *= 0.8; b.vel.z *= 0.8; }
            else { b.vel.y = (b.vel.y - g * TICK_DT).max(-physics::TERMINAL); if b.on_ground { b.vel.x *= 0.5; b.vel.z *= 0.5; } }
        }
        physics::move_body(w, &mut b, 0.0);
        // pushed out of a block that was placed on top of it
        if !physics::box_free(w, b.pos, b.half_w, b.height) { b.pos.y += 0.25; b.vel = Vec3::ZERO; }
        let e = &mut w.ents.list[i];
        for v in [&mut b.vel.x, &mut b.vel.z] { if v.abs() < 1e-3 { *v = 0.0; } }
        e.prev = e.pos; e.pos = b.pos; e.vel = b.vel; e.on_ground = b.on_ground; e.in_water = b.in_fluid;
        if e.pos.y < -16.0 { e.alive = false; }
    }
}
