//! Saving and loading the simulation. Every blob is postcard; anything that does not decode or does not make
//! sense is repaired or dropped, never trusted.
use crate::{inventory::Inventory, player::Player, time::TimeState, world::{CellChange, Chest, Entity, FormingJob, StampJob, World}, ws_save_parts::SimParts};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};
use ws_types::*;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Core {
    v: u32, profile: PlayerProfile, player: Player, inv: Inventory, time: TimeState, next_entity: u32,
    forming: Vec<FormingJob>, forming_serial: u32, stamps: Vec<StampJob>, chests: BTreeMap<BlockPos, Chest>, people: Vec<Appearance>,
    active: Vec<ColumnPos>, bases: Vec<(BlockPos, u16, u32)>,
    events: Vec<Event>, events_prev: Vec<Event>, carry: u32, carry_prev: u32, think_mark: u32, changes: Vec<CellChange>,
    retired: Vec<Thing>, skip: u32, packs: BTreeMap<u32, (BlockPos, Chest)>, signs: BTreeMap<BlockPos, String>, villager_keys: BTreeMap<u32, Sym>, looted: std::collections::BTreeSet<BlockPos>, settled: BTreeMap<u64, crate::world::Settled>, settled_at: BlockPos,
}

fn core_of(w: &World) -> Core {
    Core { v: VERSION, profile: w.profile.clone(), player: w.player.clone(), inv: w.inv.clone(), time: w.time.clone(), next_entity: w.ents.next_id,
        forming: w.forming.clone(), forming_serial: w.forming_serial, stamps: w.stamps.clone(), chests: w.chests.clone(), people: w.people.clone(),
        active: w.cols.order.iter().copied().filter(|c| !w.boot_new.contains(c)).collect(), bases: w.bases.clone(), events: w.events.clone(), events_prev: w.events_prev.clone(), carry: w.carry as u32, carry_prev: w.carry_prev as u32, think_mark: w.think_mark as u32,
        changes: w.changes.clone(), retired: w.retired.clone(), skip: w.skip, packs: w.packs.clone(), signs: w.signs.clone(), villager_keys: w.villager_keys.clone(), looted: w.looted.clone(), settled: w.settled.clone(), settled_at: w.settled_at }
}

fn enc<T: Serialize>(v: &T) -> Vec<u8> { postcard::to_allocvec(v).unwrap_or_default() }

/// Every saved blob, by name. `state_hash` hashes exactly these bytes.
pub(crate) fn blobs(w: &World) -> Vec<(&'static str, Vec<u8>)> {
    vec![("sim", enc(&core_of(w))), ("entities", enc(&w.ents.list)), ("rules", enc(&w.rules)), ("creatures", enc(&w.creatures)), ("gifts", enc(&w.gifts)), ("guide", enc(&w.guide)), ("moves", enc(&w.moves)), ("proving", w.proving.save()), ("story", enc(&w.story)), ("echo", enc(&w.echo)), ("village", enc(&w.village)),
        ("mind", enc(&w.mind)), ("law", enc(&w.law)), ("magic", enc(&w.magic)), ("director", enc(&w.director)), ("seen", enc(&seen_of(w))), ("hands", enc(&w.player.casting))]
}
/// What was looked up a moment ago and is looked up again only now and then: the forming laws the guide speaks of, the benches in reach, the player as the laws' selectors last saw them.
type Seen = (Vec<(String, String, u8, CauseKind)>, u64, u64, Vec<StationKind>, Props);
fn seen_of(w: &World) -> Seen { (w.pressures.iter().map(|p| (p.title.clone(), p.hint.clone(), p.pct, p.kind)).collect(), w.pressures_at, w.pressures_sig, w.stations.clone(), w.rules.0.people.player) }

pub(crate) fn save(w: &World) -> SimParts {
    SimParts { settings: w.settings.clone(), tick: w.tick, creations: w.creations.clone(), laws: w.law.laws.clone(), history: w.law.history.clone(), state: blobs(w).into_iter().map(|(n, b)| (n.to_string(), b)).collect() }
}

fn blob<'a>(p: &'a SimParts, name: &str) -> Option<&'a [u8]> { p.state.iter().find(|s| s.0 == name).map(|s| &s.1[..]) }
fn dec<T: for<'de> Deserialize<'de>>(p: &SimParts, name: &str) -> Option<T> { blob(p, name).and_then(|b| postcard::from_bytes(b).ok()) }
fn finite(v: glam::Vec3) -> bool { v.is_finite() && v.x.abs() <= WORLD_LIMIT as f32 && v.z.abs() <= WORLD_LIMIT as f32 && (-64.0..=512.0).contains(&v.y) }

/// One entity from a file: false = drop it.
fn clean_entity(reg: &Registry, e: &mut Entity) -> bool {
    if !e.alive || e.id.0 < 2 || !finite(e.pos) || !e.vel.is_finite() || !e.yaw.is_finite() || !e.head_pitch.is_finite() { return false; }
    if !e.prev.is_finite() { e.prev = e.pos; }
    if !e.yaw_prev.is_finite() { e.yaw_prev = e.yaw; }
    if !(0.05..=8.0).contains(&e.half_w) || !(0.05..=16.0).contains(&e.height) || !e.scale.is_finite() { return false; }
    e.props.sanitize(); e.hp = e.hp.min(e.hp_max.max(1)); e.mood_strength = e.mood_strength.min(100); if !ok_pos(&e.goal_at) { e.goal_at = e.block_pos(); }
    // creatures need their species; villager bodies are not a registry species (their record is in ws-mind)
    if e.kind == EntKind::Creature { match reg.species_ix.get(&e.species) { Some(i) => e.def = *i, None => return false } }
    if matches!(e.kind, EntKind::Item) { clean_stack(reg, &mut e.stack); if e.stack.is_empty() { return false; } }
    true
    }

/// Something may happen a step beyond the edge (a thing thrown over it): near enough for any arithmetic.
fn by_pos(p: &BlockPos) -> bool { p.x.unsigned_abs() <= WORLD_LIMIT as u32 + 1024 && p.z.unsigned_abs() <= WORLD_LIMIT as u32 + 1024 && p.y.unsigned_abs() <= 4096 }
/// Positions from a file must be inside the world before any arithmetic touches them.
fn ok_pos(p: &BlockPos) -> bool { (-WORLD_LIMIT..WORLD_LIMIT).contains(&p.x) && (-WORLD_LIMIT..WORLD_LIMIT).contains(&p.z) && (-64..=512).contains(&p.y) }

fn clean_stack(reg: &Registry, s: &mut ItemStack) { clean_stack_in(reg, s, false) }
/// `page`: a spell page may lie here (crates), never in the pack.
fn clean_stack_in(reg: &Registry, s: &mut ItemStack, page: bool) {
    if s.count == 0 || !reg.exists(s.thing) || !(matches!(s.thing.kind, ThingKind::Block | ThingKind::Item) || (page && s.thing.kind == ThingKind::Spell)) { *s = ItemStack::default(); return; }
    s.count = s.count.min(999);
    for t in &mut s.tuned { t.1 = t.1.min(100); }
}

pub(crate) fn load(mut p: SimParts) -> Result<World, String> {
    p.settings.sanitize();
    let core: Option<Core> = dec(&p, "sim");
    let profile = core.as_ref().map(|c| c.profile.clone()).unwrap_or_default();
    let mut w = World::fresh(p.settings.clone(), &profile);
    w.tick = p.tick;
    // ---- runtime definitions, at the ids they had
    {
        let reg = Arc::make_mut(&mut w.reg);
        for (id, mut c) in std::mem::take(&mut p.creations).into_iter().take(limits::RUNTIME_BLOCKS + limits::RUNTIME_ITEMS + limits::RUNTIME_SPECIES + limits::RUNTIME_SPELLS + limits::RUNTIME_BUILDINGS) {
            if validate::creation(&mut c, reg).is_err() { continue; }
            let thing = c.thing();
            if reg.exists(thing) { continue; } // never replaces shipped content or an earlier record
            match &c {
                Creation::Block(d) => { if id < FIRST_RUNTIME_BLOCK || (id - FIRST_RUNTIME_BLOCK) as usize >= limits::RUNTIME_BLOCKS || reg.blocks.get(id as usize).is_some_and(|b| b.key.is_some()) { continue; } reg.insert_block_at(BlockId(id), d.clone()); }
                _ => { if !reg.insert(c.clone(), true) { continue; } }
            }
            w.creations.push((id, c));
        }
        reg.rebuild(&[]);
    }
    let reg = w.reg.clone();
    // ---- other crates' state: each decodes its own; broken blobs start fresh
    w.law = match blob(&p, "law").and_then(|b| ws_law::LawState::load(b, &w.settings).ok()) {
        Some(l) => l,
        None => { let mut l = ws_law::LawState::new(&w.settings); l.laws = std::mem::take(&mut p.laws); l.history = std::mem::take(&mut p.history); l.laws.retain_mut(|x| validate::law(x, &reg).is_ok()); l.laws.truncate(limits::ACTIVE_LAWS); l.history.truncate(limits::HISTORY_ENTRIES); l }
    };
    w.mind = dec(&p, "mind").unwrap_or_else(|| ws_mind::MindState::new(&w.settings));
    w.magic = blob(&p, "magic").and_then(ws_create::magic::MagicState::load).unwrap_or_else(|| ws_create::magic::MagicState::new(&w.settings));
    w.magic.keep_bends(|s| validate::creation(&mut Creation::Spell(s.clone()), &reg).is_ok());
    w.director = dec(&p, "director").unwrap_or_else(|| ws_law::director::Director::new(&w.settings)); w.director.sanitize();
    w.rules = dec(&p, "rules").unwrap_or_default();
    w.creatures = dec(&p, "creatures").unwrap_or_default();
    w.gifts = dec(&p, "gifts").unwrap_or_default();
    w.guide = dec(&p, "guide").unwrap_or_default();
    w.moves = dec(&p, "moves").unwrap_or_default(); crate::casts::sanitize(&mut w.moves.casts); for c in w.moves.casts.out.values_mut() { c.stored.retain_mut(|e| clean_entity(&reg, e) && e.kind == EntKind::Creature); }
    w.proving = blob(&p, "proving").map(crate::proving::ProvingState::load).unwrap_or_default();
    w.story = dec(&p, "story").unwrap_or_default(); w.story.sanitize();
    w.echo = dec(&p, "echo").unwrap_or_else(|| ws_law::echo::EchoState::new(&w.settings)); w.echo.sanitize();
    w.village = dec(&p, "village").unwrap_or_default(); w.village.sanitize();
    // ---- the lead's own state
    if let Some(mut c) = core {
        if !finite(c.player.pos) || !finite(c.player.spawn) || !c.player.vel.is_finite() || !c.player.yaw.is_finite() || !c.player.pitch.is_finite() { let sp = w.player.spawn; c.player.pos = sp; c.player.prev = sp; c.player.spawn = sp; c.player.vel = glam::Vec3::ZERO; c.player.yaw = 0.0; c.player.pitch = 0.0; c.player.input = MoveInput::default(); }
        if !c.player.prev.is_finite() { c.player.prev = c.player.pos; }
        let pl = &mut c.player;
        pl.hp_max = pl.hp_max.clamp(1000, 300_000); pl.hp = pl.hp.clamp(0, pl.hp_max); pl.food = pl.food.clamp(0, crate::player::FULL); pl.stamina = pl.stamina.clamp(0, crate::player::FULL); pl.breath = pl.breath.clamp(0, 300);
        pl.selected = pl.selected.min(HOTBAR as u8 - 1); pl.props.sanitize(); pl.eff.sanitize(); pl.cairns.truncate(8); pl.felling.truncate(512); pl.landmarks.truncate(4096); pl.landmarks.sort(); pl.landmarks.dedup();
        while pl.placed.len() > 65_536 { pl.placed.pop_last(); }
        pl.placed.retain(|k, v| [k.0, k.1].iter().all(|v| (-(WORLD_LIMIT >> 4)..WORLD_LIMIT >> 4).contains(v)) && v.0 > 0 && v.0 < 10_000_000);
        pl.cairns.retain(ok_pos); pl.felling.retain(ok_pos); if !ok_pos(&pl.marks_at) { pl.marks_at = BlockPos::new(WORLD_LIMIT - 1, 0, WORLD_LIMIT - 1); }
        if pl.bed.is_some_and(|b| !ok_pos(&b)) { pl.bed = None; }
        if pl.dig_at.is_some_and(|b| !ok_pos(&b)) { pl.dig_at = None; pl.dig_progress = 0; }
        if pl.target.is_some_and(|t| !ok_pos(&t.0)) { pl.target = None; }
        if pl.crate_open.is_some_and(|b| !ok_pos(&b)) { pl.crate_open = None; }
        pl.hint = ws_types::text::clean(&pl.hint, 1024); // as long as the longest a rule or a spell may show
        if !pl.scale.is_finite() || !(0.3..=2.5).contains(&pl.scale) { pl.scale = 1.0; }
        if !pl.eye.is_finite() || !pl.step_acc.is_finite() || !pl.air_peak.is_finite() { pl.eye = crate::player::EYE; pl.step_acc = 0.0; pl.air_peak = pl.pos.y; }
        let i = pl.input; if ![i.dir[0], i.dir[1], i.yaw, i.pitch, i.rise].iter().all(|v| v.is_finite()) { pl.input = MoveInput::default(); }
        pl.spells.truncate(24); pl.spells.retain_mut(|s| { let mut c = Creation::Spell(s.clone()); let ok = validate::creation(&mut c, &reg).is_ok(); if let Creation::Spell(d) = c { *s = d; } ok });
        if pl.dead { pl.hp = 0; }
        c.inv.slots.resize(SLOTS, ItemStack::default()); for s in &mut c.inv.slots { clean_stack(&reg, s); }
        c.inv.held.truncate(4096); c.inv.held.sort(); c.inv.held.dedup(); c.inv.jobs.truncate(crate::inventory::JOB_QUEUE); c.inv.jobs.retain(|j| reg.recipe(j.recipe).is_some() && j.left > 0 && j.total > 0);
        let t = &mut c.time; t.day_half = t.day_half.clamp(600, 400_000); t.night_half = t.night_half.clamp(600, 400_000); t.clock %= t.day_half + t.night_half; t.sky_light = t.sky_light.clamp(3, 15); t.weather_strength = t.weather_strength.min(100); t.wetness = t.wetness.min(1000); t.snow = t.snow.min(1000); t.season &= 3; t.warmth = t.warmth.min(100); t.lapse = t.lapse.clamp(1, 600); t.cloud = t.cloud.min(100); t.cave = t.cave.min(1000); t.lightning = t.lightning.min(6);
        c.forming.truncate(4); c.forming.retain_mut(|j| { for s in &mut j.inputs { clean_stack(&reg, s); } j.inputs.truncate(4); j.words = ws_types::text::clean(&j.words, limits::DESCRIBE_LEN); j.parts.truncate(4); j.parts.retain_mut(|c| validate::creation(c, &reg).is_ok()); j.from.is_finite() && ok_pos(&j.at) && { /* its rules may name things that come with it */ let r = crate::proving::with_parts(&reg, &j.parts); validate::creation(&mut j.creation, &r).is_ok() } });
        c.stamps.truncate(16); c.stamps.retain(|s| reg.structure(s.structure).is_some() && ok_pos(&s.at));
        c.chests.retain(|k, _| ok_pos(k));
        while c.chests.len() > 65_536 { c.chests.pop_last(); }
        for ch in c.chests.values_mut() { ch.slots.truncate(64); for s in &mut ch.slots { clean_stack_in(&reg, s, true); } }
        c.people.truncate(4096); c.bases.truncate(16); c.bases.retain(|b| ok_pos(&b.0)); c.changes.retain(|ch| ok_pos(&ch.pos)); for e in c.events.iter_mut().chain(c.events_prev.iter_mut()) { if !by_pos(&e.pos) { e.pos = BlockPos::default(); } } c.retired.truncate(4096); c.retired.sort(); c.retired.dedup();
        c.events.truncate(limits::EVENTS_PER_TICK); c.events_prev.truncate(limits::EVENTS_PER_TICK); c.changes.truncate(limits::EDITS_PER_TICK * 4);
        let pc = BlockPos::from_vec(c.player.pos).column();
        c.active.retain(|a| (a.x - pc.x).abs().max((a.z - pc.z).abs()) <= limits::R_UNLOAD + 1); c.active.sort(); c.active.dedup(); c.active.truncate(limits::MAX_COLUMNS);
        w.profile = c.profile; w.player = c.player; w.inv = c.inv; w.time = c.time; w.ents.next_id = c.next_entity.max(2);
        w.forming = c.forming; w.forming_serial = c.forming_serial; w.stamps = c.stamps; w.chests = c.chests; w.people = c.people; w.must_have = c.active; w.bases = c.bases;
        w.events = c.events; w.events_prev = c.events_prev; w.carry = (c.carry as usize).min(w.events.len()); w.carry_prev = (c.carry_prev as usize).min(w.events_prev.len()); w.think_mark = (c.think_mark as usize).min(w.events.len());
        c.packs.retain(|_, v| ok_pos(&v.0)); while c.packs.len() > 1024 { c.packs.pop_last(); }
        for (_, ch) in c.packs.values_mut() { ch.slots.resize(crate::inventory::PACK_SLOTS, ItemStack::default()); for s in &mut ch.slots { clean_stack(&reg, s); } }
        c.signs.retain(|k, _| ok_pos(k)); while c.signs.len() > 4096 { c.signs.pop_last(); }
        for t in c.signs.values_mut() { *t = ws_types::text::clean(t, 120); }
        while c.villager_keys.len() > 4096 { c.villager_keys.pop_last(); }
        c.looted.retain(ok_pos); while c.looted.len() > 8192 { c.looted.pop_last(); }
        while c.settled.len() > 4096 { c.settled.pop_last(); }
        c.settled.retain(|_, s| ok_pos(&s.center));
        for s in c.settled.values_mut() { s.out.truncate(limits::VILLAGERS); s.stored.truncate(limits::VILLAGERS); s.stored.retain_mut(|e| clean_entity(&reg, e) && e.kind == EntKind::Villager); }
        w.settled = c.settled; w.settled_at = if ok_pos(&c.settled_at) { c.settled_at } else { BlockPos::new(WORLD_LIMIT - 1, 0, WORLD_LIMIT - 1) };
        w.packs = c.packs; w.signs = c.signs; w.villager_keys = c.villager_keys; w.looted = c.looted;
        w.changes = c.changes; w.retired = c.retired; w.skip = c.skip.min(200_000);
    } else {
        // no usable player record: wake at the start with whatever the world remembers
        w.player.populated = p.tick > 0;
    }
    // ---- entities
    let mut ents: Vec<Entity> = dec(&p, "entities").unwrap_or_default();
    ents.truncate(limits::ENTITIES);
    ents.retain_mut(|e| clean_entity(&reg, e));
    ents.sort_by_key(|e| e.id); ents.dedup_by_key(|e| e.id);
    w.ents.next_id = w.ents.next_id.max(ents.last().map(|e| e.id.0 + 1).unwrap_or(2));
    w.ents.list = ents; w.ents.reindex();
    // ---- derived state
    w.player.casting = dec::<Option<(ws_types::Sym, u8)>>(&p, "hands").flatten().map(|(k, t)| (k, t.min(20)));
    let seen = dec::<Seen>(&p, "seen"); w.rules.0.people.player = seen.as_ref().map_or(w.player.props, |s| s.4); w.rules.0.people.player.sanitize();
    crate::ops::refresh_laws(&mut w, true);
    w.render.clear();
    w.render.push(RenderEvent::Registry(w.reg.clone()));
    if let Some((pr, at, sig, st, _)) = seen {
        w.pressures = pr.into_iter().take(12).map(|(title, hint, pct, kind)| Pressure { title: ws_types::text::clean(&title, 400), hint: ws_types::text::clean(&hint, 1024), pct: pct.min(100), kind }).collect();
        (w.pressures_at, w.pressures_sig) = (at, sig); w.stations = st; w.stations.truncate(16);
        if !w.stations.contains(&StationKind::Hand) { w.stations.push(StationKind::Hand); }
    }
    w.people_dirty = true; w.hud_dirty = true;
    Ok(w)
}

impl World {
    /// The "sim" blob in named pieces with a hash each: which one differs between two worlds that should be equal (torture tests).
    pub fn core_parts(&self) -> Vec<(&'static str, u64)> {
        fn h<T: Serialize>(v: &T) -> u64 { enc(v).iter().fold(7, |h, x| rng::hash2(h, *x as u64)) }
        let c = core_of(self);
        vec![("player", h(&c.player)), ("inv", h(&c.inv)), ("time", h(&c.time)), ("next_entity", h(&c.next_entity)), ("forming", h(&(&c.forming, c.forming_serial))), ("stamps", h(&c.stamps)), ("chests", h(&c.chests)), ("people", h(&c.people)), ("active", h(&c.active)), ("bases", h(&c.bases)),
            ("events", h(&c.events)), ("events_prev", h(&c.events_prev)), ("marks", h(&(c.carry, c.carry_prev, c.think_mark))), ("changes", h(&c.changes)), ("retired", h(&c.retired)), ("skip", h(&c.skip)), ("packs", h(&c.packs)), ("signs", h(&c.signs)), ("villager_keys", h(&c.villager_keys)), ("looted", h(&c.looted)), ("settled", h(&(&c.settled, &c.settled_at)))]
    }
    /// The rule engine's saved state piece by piece, to name what differs.
    pub fn rule_parts(&self) -> Vec<(&'static str, String)> {
        let (s, q) = (&self.rules.0.sv, self.rules.0.queues());
        vec![("buckets", format!("{:?}", s.buckets)), ("counters", format!("{:?}", s.counters)), ("learned", format!("{:?}", s.learned)), ("mods", format!("{:?}", s.mods)), ("timed", format!("{:?} {}", s.timed, s.timed_seq)), ("global", format!("{} {} {}", s.global, s.global_tick, s.runaways)),
            ("born", format!("{:?} {:?}", s.born, s.died)), ("left", format!("{:?}", s.left)), ("events", format!("{:?} {:?}", q.events, q.sweeps)), ("wheels", format!("{:?}", q.wheels)), ("every", format!("{:?}", q.every)), ("booms", format!("{:?} {} {:?} {}", q.booms, q.boom_waiting, q.matured, q.water_slow)),
            ("scan", format!("{:?}", q.scan_q)), ("catch", format!("{:?}", q.catch_q)), ("cursor", format!("{} {} {}", q.rt_cursor, q.stale, q.rescan)), ("secs", format!("{:?}", q.secs)), ("emitted", format!("{:?}", q.emitted)), ("cool", format!("{:?}", q.cool))]
    }
    /// Loaded cells that differ from another world's, at most `n`.
    pub fn cell_diff(&self, o: &World, n: usize) -> Vec<(BlockPos, Cell, Cell)> {
        let mut out = Vec::new();
        for c in &self.cols.order { let g = c.origin(); if !o.is_loaded(g) { continue; } for y in 0..WORLD_HEIGHT { for z in 0..32 { for x in 0..32 { let p = g.offset(x, y, z); let (a, b) = (self.get_cell(p), o.get_cell(p)); if a != b { out.push((p, a, b)); if out.len() >= n { return out; } } } } } }
        out
    }
}
impl World {
    /// No light work is waiting. Light is derived and not saved: a world saved while a new law or a long jump is still being lit is lit
    /// at once when it is loaded, a few seconds earlier than the one that ran on. Only a comparison bit for bit has to care.
    pub fn light_settled(&self) -> bool { self.lightq.backlog() == 0 }
    /// Light work still queued: (columns waiting to join, cells whose light differs from `o`'s, an example).
    pub fn light_state(&self, o: &World) -> (usize, usize, Option<(BlockPos, u8, u8)>) {
        let (mut n, mut first) = (0, None);
        let pc = BlockPos::from_vec(self.player.pos).column(); for c in &self.cols.order { let g = c.origin(); if !o.is_loaded(g) || (c.x - pc.x).abs().max((c.z - pc.z).abs()) > limits::R_TICK { continue; } for y in 0..WORLD_HEIGHT { for z in 0..32 { for x in 0..32 { let p = g.offset(x, y, z); let (a, b) = (self.light_raw(p), o.light_raw(p)); if a != b { n += 1; if first.is_none() { first = Some((p, a, b)); } } } } } }
        (self.lightq.joining.len(), n, first)
    }
}
