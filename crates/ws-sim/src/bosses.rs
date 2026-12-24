//! OWNER: moves agent. The fourteen giants and the six story bosses as fights: a name written on arrival, an
//! arena that changes, three phases of moves, a trick to find, a way through without blood, and an ending.
//! All of it is data (content/bosses/*.ron); this file is the one controller that runs any of them.
//! Notes: docs/build/moves.md. Keys shared with the story: docs/INTEGRATION.md.
use crate::{combat, entity::{self, bit, hdist, State}, moves::{self, flag, lib, Mover, Status, Wave, Zone}, moves_player, moves_run::floor_y, nemesis, spawn, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

// ---------------------------------------------------------------- data

/// Something a fight can notice about the world. Tricks fire on any of theirs, a peaceful ending needs all of its.
#[derive(Clone, Debug, Deserialize)]
pub enum Sense {
    /// A dropped thing with this property lies within r of the boss.
    ItemNear { prop: Prop, v: u8, r: u8 }, ItemKeyNear { item: Sym, r: u8 },
    BlockNear { block: Sym, r: u8 }, BlockPropNear { prop: Prop, v: u8, r: u8 }, TagNear { tag: Sym, r: u8 }, /** it stands on this block */ Under { block: Sym },
    /// Light where the boss stands / where you stand.
    Light { cmp: Cmp, v: u8 }, PlayerLight { cmp: Cmp, v: u8, r: u8 },
    /// A signal (bell_rung, chime) sounded within 20 m of it.
    Signal(Sym),
    SelfProp { prop: Prop, cmp: Cmp, v: u8 }, Burning, Wet, /** no fluid touches it and it is not raining on it */ Dry,
    /// What you hold, within r of it.
    Held { prop: Prop, v: u8, r: u8 }, HeldKey { item: Sym, r: u8 }, /** nothing that cuts, digs or shoots in your hand */ Unarmed { r: u8 }, /** crouched or standing still, and no blow from you lately */ Still { r: u8 },
    /// You struck it with a tool of this class.
    HitBy(ToolClass), /** you turned one of its blows */ Parried, /** its rush ended against something hard */ WallHit, /** it stands in a trail it laid itself */ OwnZone,
    Fed, /** one of its rushes passed you by */ Braved, /** a written sign stands within r of it */ SignNear { r: u8 }, Phase(Phase), /** you stand this much higher than it */ PlayerAbove { dy: u8 },
}

/// Something a fight does to its ground. Blocks are only ever put where nothing or something soft is, and are
/// taken back when the phase or the fight ends.
#[derive(Clone, Debug, Deserialize)]
pub enum ArenaOp {
    Ring { block: Sym, r: u8, n: u8 }, Pillars { block: Sym, n: u8, r: u8, h: u8 }, Scatter { block: Sym, n: u8, r: u8 },
    Zone { r: f32, dmg: u8, hurt: DamageKind, status: Status, ticks: u16, n: u8, spread: u8, color: u32, fx: Sym },
    Weather(WeatherKind, u32), Summon { species: Sym, n: u8 }, Wave { len: f32, dmg: u8, push: u8 },
    Fx { fx: Sym, color: u32, n: u8, r: u8 }, Sound { sound: Sym, pitch: f32 }, Signal(Sym), Shake(f32), Line { title: String, text: String },
    /** take the temporary blocks and zones back */ Clear, /** every other creature within r runs */ Rout { r: u8 }, /** what it called goes back where it came from */ Dismiss,
    Drop { item: Thing, n: u8 }, /** ticks before the next op */ Wait(u16),
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhaseDef { pub title: String, pub moves: Vec<Sym>, /** ticks between moves */ pub gap: u16, pub arena: Vec<ArenaOp> }
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrickDef { pub when: Vec<Sense>, /** ticks it is helpless */ pub window: u16, pub cd: u16, /** percent extra damage while exposed */ pub bonus: u16, /** written in the margin the first time it works */ pub hint: String, /** a nudge after a minute without it */ pub clue: String }
impl Default for TrickDef { fn default() -> Self { TrickDef { when: Vec::new(), window: 60, cd: 240, bonus: 50, hint: String::new(), clue: String::new() } } }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum PeaceEnd { /** walks off and is gone */ #[default] Leaves, Sleeps, Stays }
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PeaceDef { pub when: Vec<Sense>, /** checks (one a second) that must pass */ pub need: u16, pub title: String, pub line: String, pub hint: String, pub gift: Vec<(Thing, u8)>, pub end: PeaceEnd, /** what was done stays done: a deed (a bell rung, a rush faced), not a mood */ pub keep: bool, pub ops: Vec<ArenaOp> }
impl Default for PeaceDef { fn default() -> Self { PeaceDef { when: Vec::new(), need: 12, title: String::new(), line: String::new(), hint: String::new(), gift: Vec::new(), end: PeaceEnd::Leaves, keep: false, ops: Vec::new() } } }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FinishDef { /** what it does when it can take no more: shown while it waits for the last blow */ pub cue: String, pub title: String, pub line: String, pub ops: Vec<ArenaOp> }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum Hours { #[default] Any, Night, Day }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BossDef {
    pub key: Sym, /** the species it is (NONE = same as key) */ pub species: Sym, pub name: String, pub epithet: String,
    /// Story bosses bring their own body; it is registered in the world the first time it is needed.
    pub story: bool, pub body: Option<SpeciesDef>, /** the Leaf or place it stands before (the story's key) */ pub leaf: Sym,
    /// Structure it is met in (NONE = `arena_<key>`), radius of a fight in the open, days before it returns.
    pub place: Sym, pub arena: f32, pub returns: u16, pub hours: Hours,
    /// Never starts the fight itself.
    pub gentle: bool, /** made of what you have done: borrows moves from your own history */ pub author: bool,
    /// Percent of its species' endurance and bite in a fight (0 = 100).
    pub tough: u16, pub bite: u16,
    pub phases: Vec<PhaseDef>, pub trick: TrickDef, pub peace: PeaceDef, pub finish: FinishDef, /** boss, grief or wonder: rides on the style of its titles, where the soundscape reads it */ pub music: Sym,
}
impl BossDef {
    pub fn species_key(&self) -> Sym { if self.species.is_some() { self.species } else { self.key } }
    /// Title style: `boss`, `boss_felled`, or `boss_grief`, `boss_grief_felled` when it has its own music.
    fn style(&self, what: &str) -> Sym { let mut s = String::from("boss"); if self.music.is_some() && self.music.as_str() != "boss" { s.push('_'); s.push_str(self.music.as_str()); } if !what.is_empty() { s.push('_'); s.push_str(what); } Sym::new(&s) }
    pub fn place_key(&self) -> Sym { if self.place.is_some() { self.place } else { Sym::new(&["arena_", self.key.as_str()].concat()) } }
}

// ---------------------------------------------------------------- state

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum FightStage { /** its name is being written; nobody strikes */ #[default] Intro, Fight, /** a phase gave way: it reels */ Break, /** it can take no more and waits for the last blow, or for mercy */ Finish, /** at peace */ Calm, /** aftermath */ Over }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Job { pub due: u64, pub list: u8, pub idx: u8, pub i: u16 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fight {
    pub key: Sym, pub who: EntityId, pub stage: FightStage, pub phase: u8, pub began: u64, pub until: u64, pub center: [f32; 3], pub r: f32,
    pub calm: u16, pub struck_at: u64, pub exposed_until: u64, pub trick_ready: u64, pub tricks: u16, pub told: u8,
    pub jobs: Vec<Job>, pub summons: Vec<u32>,
    pub heard: Sym, pub heard_at: u64, pub parried_at: u64, pub wall_at: u64, pub fed_at: u64, pub tool_at: u64, pub tool: u8, pub braved_at: u64,
    pub away: u16, pub hp_seen: u16, pub dealt: u32, /** 1 felled, 2 spared, 3 gone */ pub outcome: u8,
}
/// Outcomes in `BossState::done`.
pub const FELLED: u8 = 1; pub const SPARED: u8 = 2; pub const GONE: u8 = 3;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BossState {
    pub fights: Vec<Fight>,
    /// (boss, outcome, tick), oldest first.
    pub done: Vec<(Sym, u8, u64)>,
    /// Bosses standing in their arenas, bodies waiting for the registry, bosses met, giants at peace.
    pub placed: Vec<(Sym, u32)>, pub waiting: Vec<(Sym, u64)>, pub met: Vec<Sym>, pub calmed: Vec<u32>,
}
impl BossState {
    pub fn fight_of(&self, who: EntityId) -> Option<usize> { self.fights.iter().position(|f| f.who == who) }
    pub fn outcome(&self, key: Sym) -> Option<u8> { self.done.iter().rev().find(|d| d.0 == key).map(|d| d.1) }
}

fn record(kind: &str, key: Sym) -> Sym { Sym::new(&[kind, ":", key.as_str()].concat()) }
fn phase_for(hp_pct: u32) -> u8 { if hp_pct > 66 { 0 } else if hp_pct > 33 { 1 } else { 2 } }

/// Give the mover the moves of a phase. The Author also takes what your own history offers.
fn set_phase(w: &World, m: &mut Mover, def: &BossDef, phase: u8) {
    let Some(p) = def.phases.get(phase as usize) else { return };
    m.set_moves(&p.moves); m.gap = p.gap.clamp(8, 200); m.poise_max = m.poise_max.max(120);
    if def.author && phase >= 1 {
        // the kind you killed most speaks through it
        if let Some(sp) = w.moves.nemesis.kills.iter().max_by_key(|k| (k.1, k.0)).map(|k| k.0) && let Some(s) = lib().of_species(sp) { for k in s.moves.iter().take(2) { m.add_move(*k); } }
        if phase >= 2 {
            if let Some(n) = &w.moves.nemesis.now { for k in &n.learned { m.add_move(*k); } }
            if let Some(last) = w.moves.bosses.done.iter().rev().find(|d| d.1 == FELLED && d.0 != def.key).and_then(|d| lib().boss(d.0)) && let Some(p3) = last.phases.get(2) { for k in p3.moves.iter().take(2) { m.add_move(*k); } }
        }
    }
}

/// Called when a creature gets its fight state: a giant fights as a boss even when it was met in the wild.
pub(crate) fn adopt(w: &World, e: &Entity, m: &mut Mover) {
    let Some(def) = lib().boss_of(e.species) else { return };
    m.set(flag::BOSS, true); m.habit = moves::Habit::Brawler;
    m.poise_max = (e.hp_max / 3).clamp(120, 400);
    if def.tough > 0 { m.tough = def.tough; } if def.bite > 0 { m.bite = def.bite; }
    set_phase(w, m, def, phase_for(e.hp as u32 * 100 / e.hp_max.max(1) as u32));
}

// ---------------------------------------------------------------- senses

fn any_block(w: &World, at: Vec3, r: i32, up: i32, mut f: impl FnMut(BlockId, Cell) -> bool) -> bool {
    let c = BlockPos::from_vec(at); let r = r.clamp(0, 6);
    for dy in -1..=up { for dz in -r..=r { for dx in -r..=r { let cell = w.get_cell(c.offset(dx, dy, dz)); if !cell.is_air() && f(cell.block(), cell) { return true; } } } }
    false
}
fn near_player(w: &World, e: &Entity, r: u8) -> bool { !w.player.dead && hdist(w.player.pos, e.pos) <= r as f32 + e.half_w && (w.player.pos.y - e.pos.y).abs() < 8.0 }

fn sense(w: &World, f: &Fight, e: &Entity, s: &Sense, window: u64) -> bool {
    let now = w.tick; let recent = |at: u64| at != 0 && now < at + window;
    let up = e.height.ceil() as i32 + 1;
    match s {
        Sense::ItemNear { prop, v, r } => { let mut hit = false; w.ents.for_near(e.pos, *r as f32 + e.half_w, |_, o| { if o.kind == EntKind::Item && !o.stack.is_empty() && w.reg.props(o.stack.thing).get(*prop) >= *v { hit = true; } }); hit }
        Sense::ItemKeyNear { item, r } => { let mut hit = false; w.ents.for_near(e.pos, *r as f32 + e.half_w, |_, o| { if o.kind == EntKind::Item && !o.stack.is_empty() && o.stack.thing.key == *item { hit = true; } }); hit }
        Sense::BlockNear { block, r } => { let id = w.reg.block_id(*block); !id.is_air() && any_block(w, e.pos, *r as i32, up, |b, _| b == id) }
        Sense::BlockPropNear { prop, v, r } => any_block(w, e.pos, *r as i32, up, |b, _| w.reg.bprops(b).get(*prop) >= *v),
        Sense::TagNear { tag, r } => any_block(w, e.pos, *r as i32, up, |b, _| w.reg.block(b).tags.contains(tag)),
        Sense::Under { block } => { let id = w.reg.block_id(*block); let c = BlockPos::from_vec(e.pos + Vec3::Y * 0.1); !id.is_air() && [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| w.block(c.offset(*dx, -1, *dz)) == id || w.block(c.offset(*dx, 0, *dz)) == id) }
        Sense::Light { cmp, v } => cmp.test(w.light_at(BlockPos::from_vec(e.pos + Vec3::Y * 0.6)), *v),
        Sense::PlayerLight { cmp, v, r } => near_player(w, e, *r) && cmp.test(w.light_at(BlockPos::from_vec(w.player.pos + Vec3::Y * 0.6)), *v),
        Sense::Signal(sig) => f.heard == *sig && recent(f.heard_at),
        Sense::SelfProp { prop, cmp, v } => cmp.test(e.props.get(*prop), *v),
        Sense::Burning => e.flags & Flag::Burning as u8 != 0,
        Sense::Wet => wet(w, e),
        Sense::Dry => !wet(w, e) && !any_block(w, e.pos, 1, 1, |b, _| w.reg.bprops(b).has(Prop::Fluid)),
        Sense::Held { prop, v, r } => near_player(w, e, *r) && w.inv.get(w.player.selected).is_some_and(|st| w.reg.props(st.thing).get(*prop) >= *v),
        Sense::HeldKey { item, r } => near_player(w, e, *r) && w.inv.get(w.player.selected).is_some_and(|st| st.thing.key == *item),
        Sense::Unarmed { r } => near_player(w, e, *r) && moves_player::unarmed(w),
        Sense::Still { r } => near_player(w, e, *r) && (w.player.crouching || w.player.still_ticks >= 20) && (f.struck_at == 0 || now > f.struck_at + 100),
        Sense::HitBy(class) => f.tool == *class as u8 + 1 && recent(f.tool_at),
        Sense::Parried => recent(f.parried_at), Sense::WallHit => recent(f.wall_at), Sense::Fed => recent(f.fed_at), Sense::Braved => recent(f.braved_at),
        Sense::OwnZone => w.moves.zones.iter().any(|z| z.by == e.id && now > z.born + 30 && hdist(Vec3::from(z.at), e.pos) < z.r),
        Sense::SignNear { r } => { let c = e.block_pos(); let r2 = (*r as i64 + 1).pow(2); w.signs.keys().any(|p| p.dist2(c) <= r2) }
        Sense::Phase(p) => w.time.phase == *p,
        Sense::PlayerAbove { dy } => near_player(w, e, 14) && w.player.pos.y >= e.pos.y + *dy as f32,
    }
}
fn wet(w: &World, e: &Entity) -> bool { e.flags & Flag::Wet as u8 != 0 || e.in_water || (matches!(w.time.weather, WeatherKind::Rain | WeatherKind::Storm) && w.sees_sky(BlockPos::from_vec(e.pos + Vec3::Y * e.height))) }

// ---------------------------------------------------------------- hooks from the move system

/// Damage on its way to a boss. Its name protects it while it is written; the last blow is a moment of its own.
pub(crate) fn incoming(w: &mut World, e: &mut Entity, ix: usize, amt: u32, kind: DamageKind, by: EntityId) -> u32 {
    let now = w.tick;
    let Some(fi) = w.moves.bosses.fight_of(e.id) else { return amt };
    let Some(def) = lib().boss(w.moves.bosses.fights[fi].key) else { return amt };
    let mut amt = amt;
    let held = w.inv.get(w.player.selected).filter(|s| s.thing.kind == ThingKind::Item).and_then(|s| w.reg.item(s.thing.key)).map(|d| d.tool).unwrap_or(ToolClass::None);
    match w.moves.bosses.fights[fi].stage {
        FightStage::Intro | FightStage::Calm => return 0,
        FightStage::Over => return amt,
        FightStage::Finish => { if by != EntityId::PLAYER { return 0; } felled(w, fi, e, kind); return 60_000; }
        _ => {}
    }
    let f = &mut w.moves.bosses.fights[fi];
    if by == EntityId::PLAYER { f.struck_at = now; f.calm /= 2; f.dealt += amt; f.tool = held as u8 + 1; f.tool_at = now; }
    if now < f.exposed_until { amt = amt * (100 + def.trick.bonus as u32) / 100; }
    let quiet = matches!(kind, DamageKind::Hunger | DamageKind::Poison | DamageKind::Drown | DamageKind::Fall);
    let real = (amt * 100 / w.moves.movers[ix].tough.max(25) as u32).max(1);
    let dealt = if quiet { real } else { combat::after_armor(real, e.props.get(Prop::Armor)) };
    // a phase is a chapter: one great blow ends this one, never the next as well, and it is tougher while it reels
    if f.stage == FightStage::Break { return (amt / 4).max(1); }
    if f.phase < 2 {
        let floor = e.hp_max as u32 * if f.phase == 0 { 66 } else { 33 } / 100;
        let room = (e.hp as u32).saturating_sub(floor).max(1);
        if dealt > room { amt = (amt * room / dealt).max(1); }
        return amt;
    }
    if dealt >= e.hp as u32 && e.hp > 0 {
        // it does not simply fall over: it kneels, and the ending is yours to choose
        f.stage = FightStage::Finish; f.until = now + 100; e.hp = 1;
        let m = &mut w.moves.movers[ix]; m.cancel(); m.hold_until = now + 100; m.shield_until = 0; m.stagger_until = 0;
        e.target = EntityId::NONE; e.brain.cd = 120; e.vel = Vec3::ZERO;
        let at = e.center();
        w.render.push(RenderEvent::Title { text: def.finish.cue.clone(), sub: String::new(), style: sym!("finish") });
        moves::impact(w, at, Vec3::ZERO, 95, kind, e.id, by, false);
        moves::telegraph(w, e.id, moves::MoveKind::Shield, e.pos, Vec3::ZERO, e.half_w + 1.2, 0.0, 100, 0xF2E3A0);
        w.sound(at, sym!("heartbeat"), 1.0, 0.8); w.render.push(RenderEvent::Shake { at, power: 0.5 });
        return 0;
    }
    amt
}

/// The last blow.
fn felled(w: &mut World, fi: usize, e: &Entity, kind: DamageKind) {
    let now = w.tick; let key = w.moves.bosses.fights[fi].key;
    let Some(def) = lib().boss(key) else { return };
    let at = e.center();
    { let f = &mut w.moves.bosses.fights[fi]; f.stage = FightStage::Over; f.until = now + 240; f.outcome = FELLED; f.jobs.clear(); schedule(f, 3, &def.finish.ops, now + 6); }
    w.moves.stats.finishers += 1;
    w.moves.bosses.done.push((key, FELLED, now)); if w.moves.bosses.done.len() > 256 { w.moves.bosses.done.remove(0); }
    w.render.push(RenderEvent::Title { text: def.finish.title.clone(), sub: def.finish.line.clone(), style: def.style("felled") });
    moves::impact(w, at, Vec3::ZERO, 100, kind, e.id, EntityId::PLAYER, true);
    w.render.push(RenderEvent::Shake { at, power: 0.8 });
    w.emit(e.block_pos(), EntityId::PLAYER, EventKind::Recorded { kind: record("boss_felled", key) });
    moves::clear_temp(w);
}

pub(crate) fn died(w: &mut World, who: EntityId, by: EntityId) {
    let now = w.tick;
    w.moves.bosses.placed.retain(|p| p.1 != who.0); w.moves.bosses.calmed.retain(|c| *c != who.0);
    let Some(fi) = w.moves.bosses.fight_of(who) else { return };
    let key = w.moves.bosses.fights[fi].key;
    if w.moves.bosses.fights[fi].stage != FightStage::Over {
        // it died some other way (fire, a fall, the dawn): no ceremony, but the record is kept
        let out = if by == EntityId::PLAYER { FELLED } else { GONE };
        let f = &mut w.moves.bosses.fights[fi]; f.stage = FightStage::Over; f.until = now + 100; f.outcome = out; f.jobs.clear();
        if out == FELLED && let Some(def) = lib().boss(key) { schedule(f, 3, &def.finish.ops, now + 6); w.render.push(RenderEvent::Title { text: def.finish.title.clone(), sub: def.finish.line.clone(), style: def.style("felled") }); w.emit(BlockPos::from_vec(Vec3::from(w.moves.bosses.fights[fi].center)), EntityId::PLAYER, EventKind::Recorded { kind: record("boss_felled", key) }); }
        w.moves.bosses.done.push((key, out, now));
        moves::clear_temp(w);
    }
}
pub(crate) fn player_died(w: &mut World) {
    let mut fights = std::mem::take(&mut w.moves.bosses.fights);
    for f in fights.iter_mut() { if !matches!(f.stage, FightStage::Over | FightStage::Calm) { reset(w, f); } }
    fights.retain(|f| matches!(f.stage, FightStage::Over | FightStage::Calm));
    w.moves.bosses.fights = fights;
}
pub(crate) fn heard(w: &mut World, signal: Sym, pos: BlockPos) {
    let now = w.tick; let p = pos.center();
    for i in 0..w.moves.bosses.fights.len() { let f = &w.moves.bosses.fights[i]; let near = w.ents.get(f.who).is_some_and(|e| hdist(e.pos, p) < 20.0); if near { let f = &mut w.moves.bosses.fights[i]; f.heard = signal; f.heard_at = now; } }
}
pub(crate) fn fed(w: &mut World, who: EntityId) { let now = w.tick; if let Some(i) = w.moves.bosses.fight_of(who) { w.moves.bosses.fights[i].fed_at = now; } }
pub(crate) fn parried(w: &mut World, by: EntityId) { let now = w.tick; if let Some(i) = w.moves.bosses.fight_of(by) { w.moves.bosses.fights[i].parried_at = now; } }
pub(crate) fn wall_hit(w: &mut World, id: EntityId) { let now = w.tick; if let Some(i) = w.moves.bosses.fight_of(id) { w.moves.bosses.fights[i].wall_at = now; } }
pub(crate) fn braved(w: &mut World, id: EntityId) { let now = w.tick; if moves_player::unarmed(w) && let Some(i) = w.moves.bosses.fight_of(id) { w.moves.bosses.fights[i].braved_at = now; } }
pub(crate) fn summoned(w: &mut World, boss: EntityId, id: EntityId) { if let Some(i) = w.moves.bosses.fight_of(boss) && w.moves.bosses.fights[i].summons.len() < 16 { w.moves.bosses.fights[i].summons.push(id.0); } }

// ---------------------------------------------------------------- the tick

pub(crate) fn step(w: &mut World) {
    let now = w.tick;
    if now.is_multiple_of(40) { arrivals(w); }
    if now.is_multiple_of(10) { notice(w); }
    let mut i = 0;
    while i < w.moves.bosses.fights.len() {
        let mut f = std::mem::take(&mut w.moves.bosses.fights[i]);
        let keep = run(w, &mut f);
        if keep { w.moves.bosses.fights[i] = f; i += 1; } else { w.moves.bosses.fights.remove(i); }
    }
    let (who, hp, ph) = view_key(w);
    w.moves.hud_sig = rng::hash2(who as u64 | (hp as u64) << 32 | (ph as u64) << 40, 0xB055);
}

/// Open floor for a big body at or near the middle of an arena: the middle itself may hold a mound, a desk or a pan.
pub(crate) fn stand_near(w: &World, c: Vec3) -> Option<Vec3> {
    let mut rough = None;
    for ring in 0..8 { let n = if ring == 0 { 1 } else { ring * 6 }; for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU; let (x, z) = ((c.x + a.cos() * ring as f32 * 1.5).floor() + 0.5, (c.z + a.sin() * ring as f32 * 1.5).floor() + 0.5);
        let Some(y) = floor_y(w, x, z, c.y + 1.0).filter(|y| (y - c.y).abs() <= 3.5) else { continue };
        let at = Vec3::new(x, y, z); if rough.is_none() { rough = Some(at); }
        if crate::physics::box_free(w, at, 1.2, 4.0) { return Some(at); }
    } }
    rough
}

/// Giants and story bosses stand in their arenas (ws-gen places one per world): when you come near one
/// that is due, it is there.
fn arrivals(w: &mut World) {
    if w.player.dead { return; }
    let l = lib(); let now = w.tick; let pp = BlockPos::from_vec(w.player.pos); let day = w.settings.ticks_per_day();
    let night = w.time.is_night();
    for b in &l.bosses {
        match b.hours { Hours::Night if !night => continue, Hours::Day if night => continue, _ => {} }
        if let Some(d) = w.moves.bosses.done.iter().rev().find(|d| d.0 == b.key) && (b.story || b.returns == 0 || now < d.2 + b.returns as u64 * day) { continue; }
        if w.moves.bosses.placed.iter().any(|p| p.0 == b.key && w.ents.get(EntityId(p.1)).is_some()) { continue; }
        let Some(place) = w.generator.story_place(b.place_key()) else { continue };
        let (dx, dz) = ((place.x - pp.x) as i64, (place.z - pp.z) as i64);
        if dx * dx + dz * dz > 56 * 56 || !w.is_loaded(place) { continue; }
        let sp = b.species_key();
        if !w.reg.species_ix.contains_key(&sp) {
            // a story body the world has not met yet: register it, come back when the registry has it
            if let Some(body) = &b.body && !w.moves.bosses.waiting.iter().any(|x| x.0 == b.key) { let mut d = body.clone(); d.key = sp; crate::ops::register(w, Creation::Species(d), Origin::Director); w.moves.bosses.waiting.push((b.key, now)); }
            continue;
        }
        if w.creatures.kinds.len() != w.reg.species.len() || !w.creatures.ready { continue; }
        let c = place.center();
        let Some(at) = stand_near(w, Vec3::new(c.x, place.y as f32, c.z)) else { continue };
        if let Some(id) = spawn::spawn_creature(w, sp, at) {
            w.moves.bosses.placed.retain(|p| p.0 != b.key); w.moves.bosses.placed.push((b.key, id.0)); w.moves.bosses.waiting.retain(|x| x.0 != b.key);
            if let Some(e) = w.ents.get_mut(id) { e.persist = true; e.brain.home = place; e.brain.food = 9000; }
        }
    }
}

/// A boss within sight of the player and no fight yet: begin.
fn notice(w: &mut World) {
    if w.player.dead { return; }
    let l = lib(); let pp = w.player.pos;
    let mut found: ArrayVec<(EntityId, Sym), 4> = ArrayVec::new();
    w.ents.for_near(pp, 36.0, |_, e| { if !found.is_full() && e.kind == EntKind::Creature && e.brain.state != State::Dead && (e.pos.y - pp.y).abs() < 14.0 && let Some(d) = l.boss_of(e.species) && (!d.gentle || hdist(e.pos, pp) < 22.0) { found.push((e.id, d.key)); } });
    for (id, key) in found {
        if w.moves.bosses.fight_of(id).is_some() || w.moves.bosses.calmed.contains(&id.0) || w.moves.bosses.fights.len() >= 3 { continue; }
        start(w, id, key);
    }
}

fn arena_of(w: &World, def: &BossDef, at: Vec3) -> (Vec3, f32) {
    if let Some(p) = w.generator.story_place(def.place_key()) && hdist(p.center(), at) < 72.0 {
        let r = w.reg.structure(def.place_key()).map(|s| s.size.0.max(s.size.2) as f32 * 0.5).unwrap_or(def.arena);
        return (Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5), r.clamp(10.0, 32.0));
    }
    // met in the open: the ground you stand on is the arena, not the hole it may be sitting in
    let y = if w.player.on_ground && (w.player.pos.y - at.y).abs() < 12.0 { at.y.max(w.player.pos.y) } else { at.y };
    (Vec3::new(at.x, y, at.z), def.arena.clamp(12.0, 32.0))
}

fn start(w: &mut World, id: EntityId, key: Sym) {
    let now = w.tick;
    let Some(def) = lib().boss(key) else { return };
    let Some(k) = w.ents.get(id).and_then(|e| moves::kind_of(w, e)) else { return };
    let Some(ix) = entity::with_entity(w, id, |w, e| moves::ensure(w, e, &k)).flatten() else { return };
    let Some(e) = w.ents.get(id) else { return };
    let (pos, hp) = (e.pos, e.hp as u32 * 100 / e.hp_max.max(1) as u32);
    let (center, r) = arena_of(w, def, pos); let phase = phase_for(hp);
    let mut m = w.moves.movers[ix].clone();
    m.set(flag::BOSS, true); m.cancel(); set_phase(w, &mut m, def, phase); m.hold_until = now + 50; m.next_at = now + 70;
    w.moves.movers[ix] = m;
    let mut f = Fight { key, who: id, stage: FightStage::Intro, phase, began: now, until: now + 50, center: center.into(), r, ..Default::default() };
    if let Some(p) = def.phases.get(phase as usize) { schedule(&mut f, phase, &p.arena, now + 30); }
    w.render.push(RenderEvent::Title { text: def.name.clone(), sub: def.epithet.clone(), style: def.style("") });
    w.sound(pos, sym!("roar"), 1.0, 0.6); w.render.push(RenderEvent::Shake { at: pos, power: 0.3 });
    if !w.moves.bosses.met.contains(&key) { w.moves.bosses.met.push(key); w.emit(BlockPos::from_vec(pos), EntityId::PLAYER, EventKind::Recorded { kind: record("boss_met", key) }); }
    if let Some(e) = w.ents.get_mut(id) { e.persist = true; }
    w.moves.bosses.fights.push(f);
}

fn schedule(f: &mut Fight, list: u8, ops: &[ArenaOp], start: u64) {
    let mut due = start;
    for (i, op) in ops.iter().enumerate().take(64) { if let ArenaOp::Wait(t) = op { due += *t as u64; continue; } if f.jobs.len() < 48 { f.jobs.push(Job { due, list, idx: i as u8, i: 0 }); } }
}
fn ops_of(def: &BossDef, list: u8) -> &[ArenaOp] { match list { 0..=2 => def.phases.get(list as usize).map(|p| &p.arena[..]).unwrap_or(&[]), 3 => &def.finish.ops, _ => &def.peace.ops } }

/// Back to how it was: the player left or died. It keeps what it lost, less a quarter healed.
fn reset(w: &mut World, f: &mut Fight) {
    let who = f.who;
    if let Some(m) = w.moves.mover_mut(who) { m.cancel(); m.hold_until = 0; m.stagger_until = 0; }
    if let Some(e) = w.ents.get_mut(who) { e.hp = (e.hp + e.hp_max / 4).min(e.hp_max).max(e.hp); e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; if !e.brain.has(bit::FORCED) { e.brain.go(State::Idle); } }
    dismiss(w, f); w.moves.zones.retain(|z| z.by != who); moves::clear_temp(w);
    f.jobs.clear();
}
fn dismiss(w: &mut World, f: &mut Fight) {
    for id in f.summons.drain(..) { if let Some(o) = w.ents.get(EntityId(id)) && o.brain.state != State::Dead && o.owner.is_none() { let p = o.center(); w.fx(p, sym!("smoke"), 0, 6); w.ents.remove(EntityId(id)); } }
}

fn pacify(w: &mut World, f: &mut Fight, def: &BossDef, mercy: bool) {
    let now = w.tick; let who = f.who;
    f.stage = FightStage::Calm; f.until = now + 200; f.outcome = SPARED; f.jobs.clear();
    schedule(f, 4, &def.peace.ops, now + 10);
    if let Some(m) = w.moves.mover_mut(who) { m.cancel(); m.hold_until = now + 80; m.stagger_until = 0; m.enrage_until = m.enrage_until.min(now); }
    let mut at = Vec3::from(f.center);
    if let Some(e) = w.ents.get_mut(who) { at = e.pos; e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; e.brain.bits &= !bit::FORCED; e.brain.go(State::Idle); e.brain.cd = 200; e.props.set(Prop::Aggressive, 0); e.hp = e.hp.max(e.hp_max / 3); }
    if !w.moves.bosses.calmed.contains(&who.0) { w.moves.bosses.calmed.push(who.0); if w.moves.bosses.calmed.len() > 32 { w.moves.bosses.calmed.remove(0); } }
    w.moves.bosses.done.push((f.key, SPARED, now)); if w.moves.bosses.done.len() > 256 { w.moves.bosses.done.remove(0); }
    for (t, n) in &def.peace.gift { w.give(EntityId::PLAYER, *t, *n as u16); }
    let title = if def.peace.title.is_empty() { format!("{} is at peace", def.name) } else { def.peace.title.clone() };
    w.render.push(RenderEvent::Title { text: title, sub: if mercy && def.peace.line.is_empty() { "You stayed your hand.".into() } else { def.peace.line.clone() }, style: def.style("spared") });
    w.emit(BlockPos::from_vec(at), EntityId::PLAYER, EventKind::Recorded { kind: record("boss_spared", f.key) });
    w.sound(at, sym!("bell"), 0.8, 0.7); w.fx(at + Vec3::Y * 2.0, sym!("glow_motes"), 0xF2E3A0, 12);
    dismiss(w, f); w.moves.zones.retain(|z| z.by != who); moves::clear_temp(w);
}

/// One fight, one tick. False = forget it.
fn run(w: &mut World, f: &mut Fight) -> bool {
    let now = w.tick;
    let Some(def) = lib().boss(f.key) else { return false };
    jobs(w, f, def);
    if f.stage == FightStage::Over { return now < f.until || !f.jobs.is_empty(); }
    let Some(e) = w.ents.get(f.who).filter(|e| e.brain.state != State::Dead) else {
        // dead bodies are settled by `died` a tick later; a boss that simply is not there any more is gone
        if w.ents.get(f.who).is_some() { return true; }
        if f.stage != FightStage::Calm { w.moves.bosses.done.push((f.key, GONE, now)); }
        moves::clear_temp(w); w.moves.zones.retain(|z| z.by != f.who);
        return false;
    };
    let (pos, hp, who) = (e.pos, e.hp as u32 * 100 / e.hp_max.max(1) as u32, e.id);
    let center = Vec3::from(f.center); let pd = hdist(w.player.pos, center);
    // the player walked away or died: after ten seconds it is over, and it heals a little
    if w.player.dead || pd > f.r * 2.0 + 20.0 { f.away += 1; } else { f.away = 0; }
    if f.away > 200 && !matches!(f.stage, FightStage::Calm) { reset(w, f); return false; }
    match f.stage {
        FightStage::Intro => { if now >= f.until { f.stage = FightStage::Fight; } }
        FightStage::Break => { if now >= f.until { f.stage = FightStage::Fight; } }
        FightStage::Finish => { if now >= f.until { pacify(w, f, def, true); } return true; }
        FightStage::Calm => {
            if now < f.until { return true; }
            match def.peace.end {
                PeaceEnd::Leaves => { let p = w.ents.get(who).map(|e| e.center()).unwrap_or(center); w.fx(p, sym!("smoke"), 0, 12); w.ents.remove(who); w.moves.bosses.placed.retain(|x| x.1 != who.0); w.moves.bosses.calmed.retain(|c| *c != who.0); }
                PeaceEnd::Sleeps => crate::creatures::set_goal(w, who, GoalKind::Sleep, EntityId::NONE, BlockPos::from_vec(pos), 6000, 100),
                PeaceEnd::Stays => {}
            }
            f.stage = FightStage::Over; f.until = now + 40; return true;
        }
        FightStage::Fight => {
            let want = phase_for(hp);
            if want > f.phase { next_phase(w, f, def, pos); return true; }
        }
        FightStage::Over => {}
    }
    if f.stage != FightStage::Fight && f.stage != FightStage::Intro { return true; }
    // what mends it (its own rules: the sun, the wood, the wet) mends it as slowly as it is hurt
    if let Some(e) = w.ents.get_mut(who) { if f.hp_seen != 0 && e.hp > f.hp_seen { let up = (e.hp - f.hp_seen) as u32 * 100 / def.tough.max(100) as u32; e.hp = f.hp_seen + up.max(1) as u16; } f.hp_seen = e.hp; }
    // in a fight it fights: no rule of its own sends it wandering off, and nothing makes it lose interest
    let provoked = !def.gentle || (f.struck_at != 0 && now < f.struck_at + 600);
    if f.stage == FightStage::Fight && provoked && f.calm == 0 && !w.player.dead && w.settings.mode == GameMode::Survival && pd < f.r + 10.0 && hdist(pos, center) <= f.r + 6.0 && let Some(e) = w.ents.get_mut(who) && !matches!(e.brain.state, State::Chase | State::Attack | State::Circle | State::Dead) {
        e.brain.bits &= !bit::FORCED; e.goal = GoalKind::Idle; e.goal_ticks = 0; e.target = EntityId::PLAYER; e.brain.foe = EntityId::PLAYER; e.brain.foe_until = now + 600; e.brain.go(State::Chase);
    }
    // the trick: any of its senses, and it is helpless for a while
    if f.stage == FightStage::Fight && now.is_multiple_of(10) && now >= f.trick_ready && !def.trick.when.is_empty() {
        let hit = { let Some(e) = w.ents.get(who) else { return true }; def.trick.when.iter().any(|s| sense(w, f, e, s, 40)) };
        if hit {
            let win = def.trick.window.clamp(20, 200);
            f.exposed_until = now + win as u64; f.trick_ready = now + win as u64 + def.trick.cd as u64; f.tricks += 1;
            let at = pos + Vec3::Y * 2.0;
            moves::stagger(w, who, win, at); moves::impact(w, at, Vec3::ZERO, 80, DamageKind::Magic, who, EntityId::PLAYER, false);
            if f.told & 1 == 0 { f.told |= 1; if !def.trick.hint.is_empty() { w.render.push(RenderEvent::Toast { title: def.name.clone(), text: def.trick.hint.clone(), icon: sym!("page"), entry: EntryId(0) }); } w.emit(BlockPos::from_vec(pos), EntityId::PLAYER, EventKind::Recorded { kind: record("boss_trick", f.key) }); }
        }
    }
    if now.is_multiple_of(20) {
        // the way through without blood: all of its senses, for long enough, and no blow from you
        let quiet = f.struck_at == 0 || now > f.struck_at + 200;
        let ok = quiet && !def.peace.when.is_empty() && { let Some(e) = w.ents.get(who) else { return true }; def.peace.when.iter().all(|s| sense(w, f, e, s, 21)) };
        if ok {
            f.calm += 1;
            // and so does everyone it called: they look to it to see what is going on
            let mut ids: ArrayVec<EntityId, 12> = ArrayVec::new();
            w.ents.for_near(pos, 26.0, |_, o| { if !ids.is_full() && o.kind == EntKind::Creature && o.id != who && o.target == EntityId::PLAYER && o.owner.is_none() && o.brain.state != State::Dead { ids.push(o.id); } });
            for id in ids { if let Some(o) = w.ents.get_mut(id) { o.target = EntityId::NONE; o.brain.foe = EntityId::NONE; } if let Some(m) = w.moves.mover_mut(id) { m.cancel(); } crate::creatures::set_goal(w, id, GoalKind::Idle, EntityId::NONE, BlockPos::from_vec(pos), 40, 100); }
            // it hesitates while you keep it up
            if let Some(m) = w.moves.mover_mut(who) { m.next_at = m.next_at.max(now + 30); }
            if f.calm * 2 >= def.peace.need && f.told & 2 == 0 { f.told |= 2; if !def.peace.hint.is_empty() { w.render.push(RenderEvent::Toast { title: def.name.clone(), text: def.peace.hint.clone(), icon: sym!("page"), entry: EntryId(0) }); } }
            if f.calm >= def.peace.need.max(1) { pacify(w, f, def, false); return true; }
        } else if f.calm > 0 && !def.peace.keep && now.is_multiple_of(80) { f.calm -= 1; }
        // a nudge after a minute of plain fighting
        if f.stage == FightStage::Fight && f.tricks == 0 && f.told & 4 == 0 && f.struck_at != 0 && now > f.began + 1200 && !def.trick.clue.is_empty() { f.told |= 4; w.render.push(RenderEvent::Toast { title: def.name.clone(), text: def.trick.clue.clone(), icon: sym!("page"), entry: EntryId(0) }); }
        // carried off its ground altogether (a leap, a throw, a hole it blew itself): it is simply back
        let off = hdist(pos, center);
        if (off > f.r + 14.0 || pos.y < center.y - 3.8) && w.moves.mover(who).is_some_and(|m| m.cur.is_none() || off > f.r + 18.0) && let Some(back) = stand_near(w, center) {
            if let Some(m) = w.moves.mover_mut(who) { m.cancel(); }
            w.fx(pos + Vec3::Y, sym!("smoke"), 0, 12); if let Some(e) = w.ents.get_mut(who) { e.pos = back; e.prev = e.pos; e.vel = Vec3::ZERO; e.brain.route.clear(); } w.fx(center + Vec3::Y, sym!("smoke"), 0, 12);
            return true;
        }
        // it keeps to its ground, and it does not lose interest in whoever came to fight it
        if hdist(pos, center) > f.r + 6.0 && w.moves.mover(who).is_some_and(|m| m.cur.is_none()) { crate::creatures::set_goal(w, who, GoalKind::Seek, EntityId::NONE, BlockPos::from_vec(center + Vec3::Y), 60, 100); }
    }
    true
}

fn next_phase(w: &mut World, f: &mut Fight, def: &BossDef, pos: Vec3) {
    let now = w.tick; let who = f.who;
    f.phase += 1; f.stage = FightStage::Break; f.until = now + 44;
    let mut m = match w.moves.mover(who) { Some(m) => m.clone(), None => return };
    m.cancel(); set_phase(w, &mut m, def, f.phase); m.stagger_until = now + 40; m.poise = 0; m.poise_free = now + 160; m.shield_until = 0; m.next_at = now + 50;
    if let Some(x) = w.moves.mover_mut(who) { *x = m; }
    // the ground of the last phase goes, the next one comes
    f.jobs.retain(|j| j.list > 2); moves::clear_temp(w);
    let Some(p) = def.phases.get(f.phase as usize) else { return };
    schedule(f, f.phase, &p.arena, now + 30);
    let at = pos + Vec3::Y * 2.0;
    w.render.push(RenderEvent::Title { text: p.title.clone(), sub: def.name.clone(), style: sym!("phase") });
    moves::impact(w, at, Vec3::ZERO, 100, DamageKind::Blunt, who, EntityId::PLAYER, false);
    w.render.push(RenderEvent::Shake { at, power: 0.6 }); w.sound(at, sym!("roar"), 1.0, 0.5 + 0.1 * f.phase as f32); w.fx(at, sym!("stars"), 0xF2E3A0, 12);
}

fn jobs(w: &mut World, f: &mut Fight, def: &BossDef) {
    if f.jobs.is_empty() { return; }
    let now = w.tick; let mut i = 0;
    while i < f.jobs.len() {
        let mut j = f.jobs[i];
        if j.due > now { i += 1; continue; }
        let done = match ops_of(def, j.list).get(j.idx as usize) { Some(op) => do_op(w, f, op, &mut j), None => true };
        if done { f.jobs.remove(i); } else { f.jobs[i] = j; i += 1; }
    }
}

/// One step of one arena op. True when it is finished.
fn do_op(w: &mut World, f: &mut Fight, op: &ArenaOp, j: &mut Job) -> bool {
    let now = w.tick; let center = Vec3::from(f.center); let who = f.who;
    let at = w.ents.get(who).map(|e| e.pos).unwrap_or(center);
    let seed = (j.list as u64) << 8 | j.idx as u64;
    let world_seed = w.seed;
    let rnd = |i: u64| Rng::new(world_seed, f.began, who.0 as u64, seed ^ i << 16);
    let cell = |w: &World, p: Vec3| floor_y(w, p.x, p.z, center.y + 1.0).map(|y| BlockPos::new(p.x.floor() as i32, y as i32, p.z.floor() as i32));
    let free = |w: &World, q: BlockPos| { let c = q.center(); let p = w.player.pos; let mut any = (p.x - c.x).abs() < 1.2 && (p.z - c.z).abs() < 1.2 && (p.y - c.y).abs() < 2.5; w.ents.for_near(c, 1.6, |_, o| { if o.is_being() { any = true; } }); !any };
    match op {
        ArenaOp::Ring { block, r, n } => {
            let b = w.reg.block_id(*block); let n = (*n).clamp(1, 48) as u16; if b.is_air() { return true; }
            for _ in 0..3 { if j.i >= n || w.moves.edits_left == 0 { break; } let a = j.i as f32 / n as f32 * std::f32::consts::TAU + (seed % 7) as f32; j.i += 1; let p = center + Vec3::new(a.cos(), 0.0, a.sin()) * *r as f32; if let Some(q) = cell(w, p) && free(w, q) { moves::place_temp(w, q, b, now + 6000); } }
            j.i >= n
        }
        ArenaOp::Pillars { block, n, r, h } => {
            let b = w.reg.block_id(*block); let (n, h) = ((*n).clamp(1, 12) as u16, (*h).clamp(1, 6) as u16); if b.is_air() { return true; }
            for _ in 0..3 { if j.i >= n * h || w.moves.edits_left == 0 { break; } let (pi, lv) = (j.i / h, j.i % h); j.i += 1; let mut g = rnd(pi as u64); let a = g.frange(0.0, std::f32::consts::TAU); let d = g.frange(*r as f32 * 0.35, *r as f32); let p = center + Vec3::new(a.cos(), 0.0, a.sin()) * d; if let Some(base) = cell(w, p) { let _ = lv; let top = (0..6).map(|k| base.offset(0, k, 0)).find(|c| w.replaceable(*c)).unwrap_or(base); if free(w, top) { moves::place_temp(w, top, b, now + 6000); } } }
            j.i >= n * h
        }
        ArenaOp::Scatter { block, n, r } => {
            let b = w.reg.block_id(*block); let n = (*n).clamp(1, 32) as u16; if b.is_air() { return true; }
            for _ in 0..3 { if j.i >= n || w.moves.edits_left == 0 { break; } let mut g = rnd(j.i as u64); j.i += 1; let a = g.frange(0.0, std::f32::consts::TAU); let d = g.frange(1.5, (*r as f32).max(2.0)); let p = center + Vec3::new(a.cos(), 0.0, a.sin()) * d; if let Some(q) = cell(w, p) && free(w, q) { moves::place_temp(w, q, b, now + 6000); } }
            j.i >= n
        }
        ArenaOp::Zone { r, dmg, hurt, status, ticks, n, spread, color, fx } => {
            for i in 0..(*n).clamp(1, 8) as u64 { let mut g = rnd(i); let a = g.frange(0.0, std::f32::consts::TAU); let d = g.frange(0.0, *spread as f32); let p = if *spread == 0 { at } else { center + Vec3::new(a.cos(), 0.0, a.sin()) * d }; let y = floor_y(w, p.x, p.z, center.y + 1.0).unwrap_or(p.y); moves::add_zone(w, Zone { at: [p.x, y, p.z], r: r.clamp(0.5, 8.0), until: now + *ticks as u64, born: now, dmg: *dmg, kind: *hurt, status: *status, by: who, species: w.ents.get(who).map(|e| e.species).unwrap_or(Sym::NONE), color: *color, fx: *fx }); }
            true
        }
        ArenaOp::Weather(kind, ticks) => { crate::time::set_weather(w, *kind, *ticks); true }
        ArenaOp::Summon { species, n } => {
            let now = w.tick;
            for i in 0..(*n).min(4) as u64 {
                if f.summons.len() >= 8 { break; }
                let mut g = rnd(i); let a = g.frange(0.0, std::f32::consts::TAU); let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * g.frange(3.0, 6.0);
                let Some(y) = floor_y(w, p.x, p.z, at.y) else { continue };
                if let Some(id) = spawn::spawn_creature(w, *species, Vec3::new(p.x, y, p.z)) { f.summons.push(id.0); if let Some(o) = w.ents.get_mut(id) { o.target = EntityId::PLAYER; o.brain.go(State::Chase); o.brain.foe = EntityId::PLAYER; o.brain.foe_until = now + 600; o.brain.food = 9000; } w.fx(Vec3::new(p.x, y + 0.5, p.z), sym!("smoke"), 0, 8); }
            }
            true
        }
        ArenaOp::Wave { len, dmg, push } => { let sp = w.ents.get(who).map(|e| e.species).unwrap_or(Sym::NONE); moves::add_wave(w, Wave { at: at.into(), r: 1.0, speed: 0.4, max: len.clamp(3.0, 32.0), dmg: *dmg as u16, kind: DamageKind::Blunt, push: *push, by: who, species: sp, starts: now, hit_player: false, color: 0xC9B36A, status: Status::None }); true }
        ArenaOp::Fx { fx, color, n, r } => { for i in 0..(*n).clamp(1, 12) as u64 { let mut g = rnd(i ^ now); let a = g.frange(0.0, std::f32::consts::TAU); let d = g.frange(0.0, *r as f32); w.fx(center + Vec3::new(a.cos() * d, g.frange(0.3, 2.5), a.sin() * d), *fx, *color, 6); } true }
        ArenaOp::Sound { sound, pitch } => { w.sound(at, *sound, 1.0, if pitch.is_finite() && *pitch > 0.0 { *pitch } else { 1.0 }); true }
        ArenaOp::Signal(s) => { w.emit(BlockPos::from_vec(at), who, EventKind::SignalFired { signal: *s }); true }
        ArenaOp::Shake(p) => { w.render.push(RenderEvent::Shake { at, power: p.clamp(0.0, 1.0) }); true }
        ArenaOp::Line { title, text } => { w.render.push(RenderEvent::Title { text: title.clone(), sub: text.clone(), style: sym!("line") }); true }
        ArenaOp::Clear => { moves::clear_temp(w); w.moves.zones.retain(|z| z.by != who); true }
        ArenaOp::Rout { r } => {
            let mut ids: ArrayVec<EntityId, 16> = ArrayVec::new();
            w.ents.for_near(at, *r as f32, |_, o| { if !ids.is_full() && o.kind == EntKind::Creature && o.id != who && o.owner.is_none() && o.brain.state != State::Dead { ids.push(o.id); } });
            for id in ids { crate::creatures::set_goal(w, id, GoalKind::Flee, who, BlockPos::from_vec(at), 200, 100); }
            true
        }
        ArenaOp::Dismiss => { dismiss(w, f); true }
        ArenaOp::Drop { item, n } => { if w.reg.exists(*item) { let mut g = rnd(1); w.drop_item(at + Vec3::Y * 1.5, ItemStack::new(*item, (*n).max(1) as u16), Vec3::new(g.frange(-1.0, 1.0), 3.0, g.frange(-1.0, 1.0))); } true }
        ArenaOp::Wait(_) => true,
    }
}

// ---------------------------------------------------------------- what the HUD shows

/// (who, health %, phase) of what `view` would show, without building it.
fn view_key(w: &World) -> (u32, u8, u8) {
    let pp = w.player.pos; let mut best: Option<(f32, (u32, u8, u8))> = None;
    for f in &w.moves.bosses.fights {
        if f.stage == FightStage::Over { continue; }
        let Some(e) = w.ents.get(f.who) else { continue }; let d = hdist(e.pos, pp);
        if d > f.r * 2.0 + 24.0 { continue; }
        if best.is_none_or(|b| d < b.0) { best = Some((d, (f.who.0, (e.hp as u32 * 100 / e.hp_max.max(1) as u32) as u8, f.phase + 1 + 8 * f.stage as u8))); }
    }
    if let Some(b) = best { return b.1; }
    if let Some((id, hp, rank)) = nemesis::view_key(w) { return (id, hp, rank); }
    for m in &w.moves.movers { if m.elite.is_some() && let Some(e) = w.ents.get(EntityId(m.id)) && e.target == EntityId::PLAYER && e.brain.state != State::Dead && hdist(e.pos, pp) < 24.0 { return (m.id, (e.hp as u32 * 100 / e.hp_max.max(1) as u32) as u8, 1); } }
    (0, 0, 0)
}

/// The boss bar: the nearest fight, else the Nemesis when it hunts you, else an elite that is after you.
pub fn view(w: &World) -> Option<BossView> {
    let (who, hp, _) = view_key(w);
    if who == 0 { return None; }
    let id = EntityId(who);
    if let Some(i) = w.moves.bosses.fight_of(id) { let f = &w.moves.bosses.fights[i]; let def = lib().boss(f.key)?; return Some(BossView { who: id, name: def.name.clone(), epithet: def.epithet.clone(), hp_pct: hp, phase: f.phase + 1, phases: 3 }); }
    if let Some(v) = nemesis::view(w) { return Some(v); }
    let (name, line) = moves::elite_name(w, id)?;
    Some(BossView { who: id, name, epithet: line, hp_pct: hp, phase: 1, phases: 1 })
}

impl World {
    /// For the bot and for tests: the nearest `species` is left with `pct` of its health, so that its phases and its end can be seen
    /// without a five-minute fight. The fight itself notices as it would after any blow.
    pub fn wound(&mut self, species: Sym, pct: u8) -> bool {
        let at = self.player.pos;
        let Some(e) = self.ents.list.iter_mut().filter(|e| e.alive && e.species == species).min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at))) else { return false };
        e.hp = ((e.hp_max as i64 * pct.min(100) as i64) / 100).max(1) as _; true
    }
}
