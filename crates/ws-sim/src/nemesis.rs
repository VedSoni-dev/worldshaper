//! OWNER: moves agent. The Nemesis: the creature that killed you, or that you wronged and let live, grows,
//! takes a name and an epithet, remembers how you fight and comes looking for you with what it learned.
//! One at a time. It can be killed, and it can be forgiven. Notes: docs/build/moves.md.
use crate::{entity::{self, bit, hdist, State}, moves::{self, flag, lib, Habit, Mover}, moves_run::floor_y, physics, spawn, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// A creature with a reason. The strongest reason becomes the Nemesis.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Grudge { pub id: u32, pub species: Sym, pub killed_you: u8, pub hurt: u16, pub kin: u8, pub at: u64 }
impl Grudge { pub fn score(&self) -> u32 { self.killed_you as u32 * 100 + (self.hurt.min(240) as u32) / 2 + self.kin.min(3) as u32 * 35 } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Nemesis {
    pub id: u32, pub species: Sym, pub name: String, pub epithet: String, /** 1..=5 */ pub rank: u8, /** 1 it killed you, 2 you wronged it */ pub why: u8,
    pub kills: u8, pub met: u16, pub spared: u8, pub fed: u8, pub since: u64, pub last_fight: u64, pub hunt_at: u64, pub yield_until: u64, pub yielded_at: u64, pub announced: bool,
    /// What it has learned: blows taken by kind of harm, from afar, and how often you slipped, held or turned its own.
    pub by_kind: [u16; 10], pub ranged: u16, pub dodged: u16, pub guarded: u16, pub parried: u16, pub strings: u16,
    /// Dodges, guards, parries and strings of yours when the fight began (to count this fight only).
    pub seen: [u32; 4],
    pub resist: u8, pub resist_pct: u8, pub learned: ArrayVec<Sym, 4>, pub bluff: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NemesisState {
    pub grudges: Vec<Grudge>, pub now: Option<Nemesis>, pub fallen: u32, pub befriended: u32, pub rest_until: u64,
    /// What you have killed, by kind (the 16 most).
    pub kills: Vec<(Sym, u32)>,
}

const KINDS: [DamageKind; 10] = [DamageKind::Blunt, DamageKind::Pierce, DamageKind::Fire, DamageKind::Cold, DamageKind::Shock, DamageKind::Poison, DamageKind::Fall, DamageKind::Drown, DamageKind::Hunger, DamageKind::Magic];
const FIRST: [&str; 16] = ["Skarn", "Morrow", "Old Hesk", "Vael", "Grimble", "Tarn", "Ashka", "Brindle", "Kesh", "Lorn", "Mother Ruk", "Odd", "Sorrel", "Thrace", "Wend", "Yarrow"];
const KILLED: [&str; 6] = ["Who Killed You", "the Twice-Fed", "Shaper's Bane", "Who Drank at Your Cairn", "the Patient", "Who Keeps Count"];
const WRONGED: [&str; 6] = ["Who Remembers", "the Unforgiving", "the Half-Slain", "Scar-Bearer", "Who Was Left Alive", "the Owed"];
const ORPHANED: [&str; 3] = ["the Last of Its Litter", "Who Watched", "the Bereaved"];

fn grudge(w: &mut World, id: EntityId) -> Option<&mut Grudge> {
    let e = w.ents.get(id)?;
    if e.kind != EntKind::Creature || e.owner.0 != 0 || e.brain.has(bit::BABY) || lib().boss_of(e.species).is_some() { return None; }
    let species = e.species; let now = w.tick; let gs = &mut w.moves.nemesis.grudges;
    let i = match gs.iter().position(|g| g.id == id.0) { Some(i) => i, None => { if gs.len() >= 12 { let weak = gs.iter().enumerate().min_by_key(|(_, g)| (g.score(), g.at)).map(|x| x.0)?; gs.swap_remove(weak); } gs.push(Grudge { id: id.0, species, at: now, ..Default::default() }); gs.len() - 1 } };
    gs[i].at = now; Some(&mut gs[i])
}

/// The player hurt a creature (last tick's fact).
pub(crate) fn wronged(w: &mut World, who: EntityId, amount: u16) {
    if w.moves.nemesis.now.as_ref().is_some_and(|n| n.id == who.0) { return; }
    if let Some(g) = grudge(w, who) { g.hurt = g.hurt.saturating_add(amount); }
}
/// The player killed one of a kind: those of it that stood near remember, and the tally of your kills grows.
pub(crate) fn kin_killed(w: &mut World, dead: EntityId, species: Sym, at: Vec3) {
    let ks = &mut w.moves.nemesis.kills;
    match ks.iter_mut().find(|k| k.0 == species) { Some(k) => k.1 += 1, None => { if ks.len() >= 16 { if let Some(i) = ks.iter().enumerate().min_by_key(|(_, k)| (k.1, k.0)).map(|x| x.0) { ks.swap_remove(i); } } ks.push((species, 1)); } }
    w.moves.nemesis.grudges.retain(|g| g.id != dead.0);
    let mut near: ArrayVec<(EntityId, bool), 4> = ArrayVec::new();
    w.ents.for_near(at, 24.0, |_, o| { if !near.is_full() && o.kind == EntKind::Creature && o.species == species && o.id != dead && o.brain.state != State::Dead && o.owner.0 == 0 { near.push((o.id, o.props.get(Prop::Social) >= 40)); } });
    for (id, social) in near { if social && let Some(g) = grudge(w, id) { g.kin = g.kin.saturating_add(1); } }
}
/// The player died; `by` is what killed them.
pub(crate) fn player_died(w: &mut World, by: EntityId) {
    let now = w.tick;
    if let Some(n) = w.moves.nemesis.now.as_mut() && n.id == by.0 { n.kills = n.kills.saturating_add(1); n.last_fight = now; rank_up(w, true); return; }
    if let Some(g) = grudge(w, by) { g.killed_you = g.killed_you.saturating_add(1); }
    // the one that did it does not wander out of the world before its day comes
    if let Some(e) = w.ents.get_mut(by) && e.kind == EntKind::Creature && lib().boss_of(e.species).is_none() { e.persist = true; }
}
pub(crate) fn fed(w: &mut World, who: EntityId) {
    let now = w.tick;
    let Some(n) = w.moves.nemesis.now.as_mut() else { return };
    if n.id != who.0 { return; }
    n.fed = n.fed.saturating_add(1);
    if now < n.yield_until || n.spared >= 1 { settle(w, true); }
}

/// Damage the Nemesis shrugs off, in percent, for this kind of harm.
pub(crate) fn resist(w: &World, kind: DamageKind, _by: EntityId) -> u8 { match &w.moves.nemesis.now { Some(n) if n.resist != 0 && KINDS[(n.resist - 1) as usize % 10] == kind => n.resist_pct, _ => 0 } }
/// You struck the Nemesis: it notes with what, and from how far.
pub(crate) fn learn_hit(w: &mut World, kind: DamageKind) {
    let now = w.tick; let pp = w.player.pos;
    let Some(n) = w.moves.nemesis.now.as_mut() else { return };
    let far = w.ents.get(EntityId(n.id)).is_some_and(|e| hdist(e.pos, pp) > 6.0 + e.half_w);
    let i = KINDS.iter().position(|k| *k == kind).unwrap_or(0);
    n.by_kind[i] = n.by_kind[i].saturating_add(1); if far { n.ranged = n.ranged.saturating_add(1); }
    n.last_fight = now;
    // struck while it knelt: there will be no second offer
    if now < n.yield_until { n.yield_until = 0; n.spared = 0; let id = EntityId(n.id); if let Some(m) = w.moves.mover_mut(id) { m.hold_until = 0; m.enrage_until = now + 400; m.rage_pct = 40; m.next_at = now; } if let Some(e) = w.ents.get_mut(id) { e.target = EntityId::PLAYER; e.brain.go(State::Chase); } }
}
pub(crate) fn struck_player(w: &mut World, _amount: u16) { let now = w.tick; if let Some(n) = w.moves.nemesis.now.as_mut() { n.last_fight = now; } }

/// Its fight state is being made: it carries its growth and everything it learned.
pub(crate) fn adopt(w: &World, e: &Entity, m: &mut Mover) {
    let Some(n) = &w.moves.nemesis.now else { return };
    if n.id != e.id.0 { return; }
    m.set(flag::NEMESIS, true);
    m.tough = 130 + 30 * n.rank as u16; m.bite = 105 + 12 * n.rank as u16; m.gap = 46u16.saturating_sub(4 * n.rank as u16).max(24); m.poise_max = m.poise_max * 2;
    for k in &n.learned { m.add_move(*k); }
    if n.bluff { m.habit = Habit::Bluffer; } else if matches!(m.habit, Habit::Coward | Habit::Skittish | Habit::Schooler) { m.habit = Habit::Brawler; }
}

fn name_for(w: &World, id: u32, why: u8, kin: bool) -> (String, String) {
    let mut r = Rng::new(w.seed, id as u64, 0x6e656d, w.moves.nemesis.fallen as u64);
    let first = FIRST[r.below(FIRST.len() as u32) as usize];
    let ep = if kin { ORPHANED[r.below(3) as usize] } else if why == 1 { KILLED[r.below(6) as usize] } else { WRONGED[r.below(6) as usize] };
    (first.to_string(), ep.to_string())
}

/// Make the creature the Nemesis.
pub fn crown(w: &mut World, id: EntityId, why: u8, kin: bool) -> bool {
    let now = w.tick;
    let Some(e) = w.ents.get(id) else { return false };
    if e.kind != EntKind::Creature || e.brain.state == State::Dead { return false; }
    let Some(k) = moves::kind_of(w, e) else { return false };
    let species = e.species;
    let (name, epithet) = name_for(w, id.0, why, kin);
    let (d, g, p, s) = { let f = &w.moves.player; (f.dodges, f.guards, f.parries, f.strings) };
    w.moves.nemesis.now = Some(Nemesis { id: id.0, species, name, epithet, rank: 1, why, since: now, hunt_at: now + 600, seen: [d, g, p, s], ..Default::default() });
    w.moves.nemesis.grudges.retain(|g| g.id != id.0);
    // a mover made earlier knows nothing of this: make it again
    if let Some(i) = w.moves.find(id) { w.moves.movers.remove(i); }
    if entity::with_entity(w, id, |w, e| moves::ensure(w, e, &k)).flatten().is_none() { w.moves.nemesis.now = None; return false; }
    grow(w, id, &k);
    true
}

/// Bigger, darker, braver, and it never folds away.
fn grow(w: &mut World, id: EntityId, k: &entity::Kind) {
    let Some(e) = w.ents.get_mut(id) else { return };
    e.props.set(Prop::Size, (e.props.get(Prop::Size) + 4).min(100));
    e.props.set(Prop::Aggressive, e.props.get(Prop::Aggressive).max(88)); e.props.set(Prop::Fearful, 0); e.props.set(Prop::Senses, e.props.get(Prop::Senses).max(80));
    e.persist = true; e.tint = 0x3B2F3A;
    let was = e.hp_max; entity::refresh_body(e, k); if e.hp_max == was { e.hp = e.hp_max; }
    if let Some(m) = w.moves.mover_mut(id) { m.base_tint = 0x3B2F3A; }
}

/// It won, or it lived through you again: a rank, and a lesson drawn from how you fought it.
fn rank_up(w: &mut World, won: bool) {
    let Some(n) = w.moves.nemesis.now.as_mut() else { return };
    let id = EntityId(n.id); let up = n.rank < 5;
    if up { n.rank += 1; }
    if won && n.kills >= 2 { n.epithet = "the Twice-Fed".into(); }
    learn(w);
    let Some(k) = w.ents.get(id).and_then(|e| moves::kind_of(w, e)) else { return };
    if up { grow(w, id, &k); }
    if let Some(i) = w.moves.find(id) { w.moves.movers.remove(i); }
    entity::with_entity(w, id, |w, e| moves::ensure(w, e, &k));
}

/// Turn what it saw of you into what it is: a hide against your favourite harm, and moves that answer your habits.
fn learn(w: &mut World) {
    let f = &w.moves.player; let now_seen = [f.dodges, f.guards, f.parries, f.strings];
    let l = lib();
    let Some(n) = w.moves.nemesis.now.as_mut() else { return };
    n.dodged = n.dodged.saturating_add((now_seen[0] - n.seen[0].min(now_seen[0])).min(999) as u16); n.guarded = n.guarded.saturating_add((now_seen[1] - n.seen[1].min(now_seen[1])).min(999) as u16);
    n.parried = n.parried.saturating_add((now_seen[2] - n.seen[2].min(now_seen[2])).min(999) as u16); n.strings = n.strings.saturating_add((now_seen[3] - n.seen[3].min(now_seen[3])).min(999) as u16);
    n.seen = now_seen;
    // the harm you lean on stops working so well
    let (top, hits) = n.by_kind.iter().enumerate().max_by_key(|(i, v)| (**v, 10 - *i)).map(|(i, v)| (i, *v)).unwrap_or((0, 0));
    if hits >= 4 { n.resist = top as u8 + 1; n.resist_pct = (30 + 10 * n.rank).min(70); }
    let mut add = |n: &mut Nemesis, key: &str| { let s = Sym::new(key); if l.get(s).is_some() && !n.learned.contains(&s) && !n.learned.is_full() { n.learned.push(s); } };
    // your own tricks, turned round
    match KINDS[top] { DamageKind::Fire if hits >= 3 => add(n, "ember_trail"), DamageKind::Cold if hits >= 3 => add(n, "frost_breath"), DamageKind::Poison if hits >= 3 => add(n, "venom_spit"), DamageKind::Shock if hits >= 3 => add(n, "spark_volley"), DamageKind::Magic if hits >= 3 => add(n, "blink_step"), _ => {} }
    if n.ranged >= 3 { add(n, "pounce"); }
    if n.guarded + n.parried >= 3 { add(n, "grapple"); }
    if n.strings >= 3 { add(n, "shell_up"); }
    if n.dodged >= 4 { n.bluff = true; add(n, "rake"); }
    if n.learned.is_empty() { add(n, "frenzy"); }
}

/// Peace with it, or the end of it. `friend` = it was fed while it yielded.
fn settle(w: &mut World, friend: bool) {
    let now = w.tick;
    let Some(n) = w.moves.nemesis.now.take() else { return };
    let id = EntityId(n.id);
    if let Some(i) = w.moves.find(id) { w.moves.movers.remove(i); }
    let Some(e) = w.ents.get_mut(id) else { return };
    let at = e.pos;
    e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; e.brain.go(State::Idle); e.props.set(Prop::Aggressive, e.props.get(Prop::Aggressive).min(40));
    if friend { e.owner = EntityId::PLAYER; e.brain.trust = 100; e.persist = true; e.tint = 0x6B5A4A; w.moves.nemesis.befriended += 1; let sp = e.species; w.emit(BlockPos::from_vec(at), EntityId::PLAYER, EventKind::Tamed { who: id, species: sp }); }
    w.moves.nemesis.rest_until = now + w.settings.ticks_per_day();
    w.render.push(RenderEvent::Title { text: n.name.clone(), sub: if friend { "walks with you now".into() } else { "lets it lie".into() }, style: sym!("nemesis_friend") });
    w.emit(BlockPos::from_vec(at), EntityId::PLAYER, EventKind::Recorded { kind: if friend { sym!("nemesis_befriended") } else { sym!("nemesis_spared") } });
    w.fx(at + Vec3::Y * 1.5, sym!("hearts"), 0, 8); w.sound(at, sym!("purr"), 0.9, 0.8);
}

pub(crate) fn died(w: &mut World, who: EntityId, by: EntityId) {
    let now = w.tick;
    let Some(n) = w.moves.nemesis.now.take() else { return };
    if n.id != who.0 { w.moves.nemesis.now = Some(n); return; }
    w.moves.nemesis.rest_until = now + w.settings.ticks_per_day();
    let Some(at) = w.pos_of(who) else { return };
    if by != EntityId::PLAYER { return; }
    w.moves.nemesis.fallen += 1;
    w.render.push(RenderEvent::Title { text: n.name.clone(), sub: format!("{} is no more", n.epithet), style: sym!("nemesis_felled") });
    moves::impact(w, at + Vec3::Y, Vec3::ZERO, 100, DamageKind::Blunt, who, by, true);
    w.emit(BlockPos::from_vec(at), EntityId::PLAYER, EventKind::Recorded { kind: sym!("nemesis_slain") });
    // what it carried, and something for each rank it earned
    let reg = w.reg.clone();
    if let Some(d) = reg.species(n.species) { let mut rng = w.rng(who.0 as u64, 0x6e64); for dr in &d.drops { if reg.exists(dr.item) { w.drop_item(at + Vec3::Y, ItemStack::new(dr.item, dr.max.max(1) as u16), Vec3::new(rng.frange(-1.0, 1.0), 3.0, rng.frange(-1.0, 1.0))); } } }
    let ess = Thing::item(sym!("essence")); if reg.exists(ess) { w.drop_item(at + Vec3::Y, ItemStack::new(ess, n.rank as u16), Vec3::new(0.0, 3.5, 0.0)); }
}

pub(crate) fn step(w: &mut World) {
    let now = w.tick;
    if !now.is_multiple_of(20) { return; }
    if w.moves.nemesis.now.is_none() { if now.is_multiple_of(100) { choose(w); } return; }
    let Some(n) = w.moves.nemesis.now.clone() else { return };
    let id = EntityId(n.id); let pp = w.player.pos;
    let Some(e) = w.ents.get(id).filter(|e| e.brain.state != State::Dead) else {
        // it was lost without a death (a world edge, a law): it comes back with the next hunt
        if w.ents.get(id).is_none() && now >= n.hunt_at && !w.player.dead { remake(w); }
        return;
    };
    let (pos, hp, target) = (e.pos, e.hp as u32 * 100 / e.hp_max.max(1) as u32, e.target);
    let d = hdist(pos, pp); let fighting = target == EntityId::PLAYER && d < 48.0;
    if fighting && !n.announced {
        if let Some(x) = w.moves.nemesis.now.as_mut() { x.announced = true; x.met += 1; x.last_fight = now; }
        w.render.push(RenderEvent::Title { text: n.name.clone(), sub: n.epithet.clone(), style: sym!("nemesis") });
        w.sound(pos, sym!("howl"), 1.0, 0.7);
    }
    // it yields once when it is nearly done: stay your hand and it goes; feed it and it stays
    if fighting && hp < 25 && n.yielded_at == 0 && w.moves.mover(id).is_some_and(|m| m.cur.is_none()) {
        if let Some(x) = w.moves.nemesis.now.as_mut() { x.yield_until = now + 120; x.yielded_at = now; }
        if let Some(m) = w.moves.mover_mut(id) { m.cancel(); m.hold_until = now + 120; }
        w.render.push(RenderEvent::Title { text: n.name.clone(), sub: "lowers its head".into(), style: sym!("finish") });
        w.sound(pos, sym!("cry_quadruped_hurt"), 0.9, 0.8);
    }
    if n.yield_until != 0 && now >= n.yield_until {
        // you let the moment pass without a blow
        let spared = n.spared + 1;
        if let Some(x) = w.moves.nemesis.now.as_mut() { x.yield_until = 0; x.spared = spared; x.announced = false; x.hunt_at = now + w.settings.ticks_per_day() * 2; }
        if spared >= 2 { settle(w, false); return; }
        if let Some(e) = w.ents.get_mut(id) { e.target = EntityId::NONE; e.brain.foe = EntityId::NONE; e.hp = e.hp.max(e.hp_max / 2); }
        crate::creatures::set_goal(w, id, GoalKind::Flee, EntityId::PLAYER, BlockPos::from_vec(pp), 400, 100);
        w.render.push(RenderEvent::Title { text: n.name.clone(), sub: "will remember this too".into(), style: sym!("nemesis") });
        return;
    }
    // the fight is over when you are far apart or it has lost you for a while: it thinks it over
    if n.announced && (d > 72.0 || w.player.dead || (!fighting && now > n.last_fight + 600)) {
        let lived = !w.player.dead;
        if let Some(x) = w.moves.nemesis.now.as_mut() { x.announced = false; x.yielded_at = 0; x.hunt_at = now + w.settings.ticks_per_day() / 2; }
        if lived { rank_up(w, false); }
        return;
    }
    if fighting { if let Some(x) = w.moves.nemesis.now.as_mut() { x.last_fight = now; } return; }
    // the hunt: it turns up near you, where you are not looking
    if now >= n.hunt_at && !w.player.dead && w.settings.mode == GameMode::Survival && w.moves.bosses.fights.is_empty() && n.yield_until == 0 {
        if d > 56.0 { if let Some(to) = ambush_spot(w) { if let Some(e) = w.ents.get_mut(id) { e.pos = to; e.prev = to; e.vel = Vec3::ZERO; e.brain.route.clear(); e.brain.coast = [0.0; 3]; e.hp = e.hp.max(e.hp_max * 3 / 4); } } else { return; } }
        if let Some(e) = w.ents.get_mut(id) { e.target = EntityId::PLAYER; e.brain.foe = EntityId::PLAYER; e.brain.foe_until = now + 1200; e.brain.bits &= !bit::FORCED; e.brain.go(State::Chase); }
        if let Some(x) = w.moves.nemesis.now.as_mut() { x.hunt_at = now + w.settings.ticks_per_day(); }
    }
}

/// A place 28 to 40 m from the player, behind them, on ground, with room.
fn ambush_spot(w: &World) -> Option<Vec3> {
    let p = w.player.pos; let back = w.player.yaw + std::f32::consts::PI;
    let mut r = w.rng(0x6e656d, 7);
    for _ in 0..8 {
        let a = back + r.frange(-1.0, 1.0); let d = r.frange(28.0, 40.0);
        let q = p + Vec3::new(a.sin(), 0.0, -a.cos()) * d;
        let Some(y) = floor_y(w, q.x, q.z, p.y) else { continue };
        let to = Vec3::new(q.x, y, q.z);
        if physics::box_free(w, to, 0.8, 2.0) { return Some(to); }
    }
    None
}

/// The body is gone but the grudge is not: the same creature walks again.
fn remake(w: &mut World) {
    let Some(n) = w.moves.nemesis.now.clone() else { return };
    let Some(to) = ambush_spot(w) else { return };
    let Some(id) = spawn::spawn_creature(w, n.species, to) else { return };
    if let Some(x) = w.moves.nemesis.now.as_mut() { x.id = id.0; x.announced = false; }
    let Some(k) = w.ents.get(id).and_then(|e| moves::kind_of(w, e)) else { return };
    entity::with_entity(w, id, |w, e| moves::ensure(w, e, &k));
    for _ in 0..n.rank { grow(w, id, &k); }
}

/// Is there a creature with reason enough?
fn choose(w: &mut World) {
    let now = w.tick; let day = w.settings.ticks_per_day();
    if now < w.moves.nemesis.rest_until || w.settings.mode != GameMode::Survival { return; }
    let ents = &w.ents;
    w.moves.nemesis.grudges.retain(|g| now < g.at + day * 2 && ents.get(EntityId(g.id)).is_some_and(|e| e.brain.state != State::Dead));
    let Some(g) = w.moves.nemesis.grudges.iter().copied().filter(|g| g.score() >= 100).max_by_key(|g| (g.score(), g.id)) else { return };
    // not while you are still fighting it: it has to get away first
    if g.killed_you == 0 && w.ents.get(EntityId(g.id)).is_some_and(|e| e.target == EntityId::PLAYER && hdist(e.pos, w.player.pos) < 24.0) { return; }
    crown(w, EntityId(g.id), if g.killed_you > 0 { 1 } else { 2 }, g.killed_you == 0 && g.kin >= 2);
}

pub(crate) fn view_key(w: &World) -> Option<(u32, u8, u8)> {
    let n = w.moves.nemesis.now.as_ref()?; let e = w.ents.get(EntityId(n.id))?;
    if e.brain.state == State::Dead || e.target != EntityId::PLAYER || hdist(e.pos, w.player.pos) > 48.0 { return None; }
    Some((n.id, (e.hp as u32 * 100 / e.hp_max.max(1) as u32) as u8, n.rank))
}
pub fn view(w: &World) -> Option<BossView> {
    let (id, hp, rank) = view_key(w)?; let n = w.moves.nemesis.now.as_ref()?;
    Some(BossView { who: EntityId(id), name: n.name.clone(), epithet: n.epithet.clone(), hp_pct: hp, phase: rank, phases: 5 })
}
