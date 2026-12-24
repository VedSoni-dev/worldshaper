//! OWNER: story agent. A village looks after its own: it shouts, the bold go out together and the rest go in, and somebody
//! mauled by a beast goes down instead of dying. The player can save them; if not, a neighbour does. People die by the
//! player's hand, or because the player stood by and there was nobody else left. Notes: docs/build/village.md.
use crate::{combat, creatures, entity::{bit, hdist, State}, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Ticks before a neighbour comes (the player's chance), at which one with nobody left bleeds out, and to tend a wound.
const COME: u64 = 900; const LAST: u64 = 4800; const TEND: u16 = 200;
/// How far the village hears a shout, and how far from it a beast is chased.
const EARSHOT: f32 = 48.0; const CHASE: f32 = 44.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Down { pub id: EntityId, pub by: EntityId, pub species: Sym, pub since: u64, /** the player was near enough to know */ pub told: bool, pub helper: EntityId, pub tended: u16, pub knelt: u16 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Alarm { pub foe: EntityId, pub species: Sym, pub at: [f32; 3], pub since: u64, pub team: ArrayVec<EntityId, 5> }
/// Somebody saved: by the player, or by one of their own.
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Saved { pub who: EntityId, pub by: EntityId, pub species: Sym }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct VillageState {
    pub down: Vec<Down>, pub alarm: Option<Alarm>, /** nobody else may give these people orders until the tick */ held: Vec<(EntityId, u64)>, last_alarm: u64,
    /// Totals, for tests and tools.
    pub fallen: u32, pub saved_by_you: u32, pub saved_by_them: u32, pub lost: u32,
    /// For the echo engine, drained by story.rs.
    #[serde(skip)] pub news: Vec<Saved>,
}
impl VillageState {
    pub fn holds(&self, who: EntityId, tick: u64) -> bool { self.held.iter().any(|h| h.0 == who && h.1 > tick) || self.down.iter().any(|d| d.id == who) }
    pub fn sanitize(&mut self) { self.down.truncate(limits::VILLAGERS); self.held.truncate(limits::VILLAGERS * 2); if self.alarm.as_ref().is_some_and(|a| !a.at.iter().all(|v| v.is_finite())) { self.alarm = None; } }
    fn hold(&mut self, who: EntityId, until: u64) { match self.held.iter_mut().find(|h| h.0 == who) { Some(h) => h.1 = h.1.max(until), None => self.held.push((who, until)) } }
    fn free(&mut self, who: EntityId) { self.held.retain(|h| h.0 != who); }
}

fn cry(w: &mut World, who: EntityId, why: &str, extra: &[(&str, String)]) { let t = w.tick; let mut ops = std::mem::take(&mut w.ops); w.mind.cry(who, "alarm", why, extra, t, &mut ops); w.ops = ops; }
fn beast(w: &World, k: Sym) -> String { w.reg.species(k).map(|d| d.name.to_lowercase()).unwrap_or_else(|| "thing".into()) }
/// What the shout is about: the nearest fight between a beast and one of ours decides.
fn wild(w: &World, id: EntityId) -> bool { w.ents.get(id).is_some_and(|e| e.kind == EntKind::Creature && e.owner.is_none() && e.brain.state != State::Dead) }

/// Killed while lying there: nobody kneels by a corpse and wakes it.
pub(crate) fn dead(w: &mut World, who: EntityId) { w.village.down.retain(|d| d.id != who); w.village.free(who); }
/// Called from `combat::hurt_ent` (the entity is out of the list): what would have killed them put them on the ground.
pub(crate) fn fall(w: &mut World, e: &mut Entity, by: EntityId) {
    if e.brain.has(bit::DOWN) || e.brain.state == State::Dead { return; }
    e.hp = 1; e.brain.go(State::Idle); e.brain.bits = bit::DOWN; e.brain.route.clear(); e.goal = GoalKind::Idle; e.target = EntityId::NONE; e.goal_ticks = 0; e.mood = Mood::Fear; e.mood_strength = 100;
    let species = w.ents.get(by).map(|b| b.species).unwrap_or(Sym::NONE); let told = hdist(w.player.pos, e.pos) < EARSHOT;
    w.village.fallen += 1; w.village.free(e.id); w.village.down.push(Down { id: e.id, by, species, since: w.tick, told, ..Default::default() });
    w.emit(e.block_pos(), e.id, EventKind::Recorded { kind: sym!("villager_down") });
    // whatever did it has made its point: it goes, and it does not come straight back
    let (id, at) = (e.id, e.pos);
    for o in w.ents.list.iter_mut() { if o.alive && o.kind == EntKind::Creature && o.target == id && o.brain.state != State::Dead { o.target = EntityId::NONE; o.brain.foe = EntityId::NONE; o.brain.set(bit::FORCED, false); o.brain.go(State::Return); let h = o.brain.home.center(); let away = (o.pos - at).normalize_or_zero() * 30.0; let d = if hdist(h, at) > 40.0 { h } else { o.pos + away }; o.brain.set_dest(d); o.brain.cd = 200; } }
    if told {
        let name = w.mind.name(id).unwrap_or("Somebody").to_string();
        let text = if species.is_some() { format!("A {} has had them down. Food, a poultice, or just your hands and a little time will do it. If you can't, somebody will come.", beast(w, species)) } else { "They are bleeding, and they have stopped talking. Food, a poultice, or just your hands and a little time will do it.".to_string() };
        w.toast(&format!("{name} is badly hurt"), &text, sym!("heart")); w.sound(at, sym!("hurt"), 1.0, 0.7);
    }
}

pub(crate) fn step(w: &mut World) {
    // a shout: a beast has hurt one of ours, and nobody is out after it yet
    if w.village.alarm.is_none() && w.tick >= w.village.last_alarm + 200 {
        let hit = w.events_this_tick().iter().find_map(|e| match &e.kind { EventKind::Hurt { who, .. } if w.villager_keys.contains_key(&who.0) && wild(w, e.actor) => Some((*who, e.actor)), _ => None });
        if let Some((who, foe)) = hit { raise(w, who, foe); }
    }
    if !w.village.down.is_empty() && w.player.pos.is_finite() { gifts(w); }
    if !w.tick.is_multiple_of(20) { return; }
    let t = w.tick; w.village.held.retain(|h| h.1 > t);
    chase(w);
    if !w.village.down.is_empty() { tend(w); }
}

/// Everyone in earshot who can stand: (who, bold enough to go out, distance).
fn able(w: &World, at: Vec3, r: f32) -> Vec<(EntityId, i32, f32)> {
    let mut v = Vec::new();
    w.ents.for_near(at, r, |_, e| if e.kind == EntKind::Villager && e.brain.state != State::Dead && !e.brain.has(bit::DOWN) { v.push((e.id, 0, hdist(e.pos, at))); });
    for x in &mut v { let Some(a) = w.mind.about(x.0) else { continue }; let hp = w.ents.get(x.0).map(|e| e.hp * 100 / e.hp_max.max(1)).unwrap_or(0); x.1 = if a.age < 15 || a.age > 70 || hp < 35 { -1 } else { a.bold as i32 + match a.job.as_str() { "hunter" => 70, "smith" => 40, "woodcutter" | "builder" | "herder" | "farmer" => 20, _ => 0 } }; }
    v
}
fn raise(w: &mut World, who: EntityId, foe: EntityId) {
    let Some((at, species)) = w.ents.get(foe).map(|e| (e.pos, e.species)) else { return }; let tick = w.tick;
    let big = w.reg.species(species).is_some_and(|d| d.tags.iter().any(|t| t.as_str() == "giant")) || crate::moves::lib().boss_of(species).is_some();
    let mut near = able(w, at, EARSHOT); near.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)));
    // the bold go out, never one alone; the rest go in
    let bold = near.iter().filter(|v| v.1 >= 45 && v.0 != who).take(4).count(); let n = if big || bold < 2 { 0 } else { bold };
    let mut team: ArrayVec<EntityId, 5> = ArrayVec::new(); let extra = [("foe", beast(w, species))];
    for (i, v) in near.iter().filter(|v| v.0 != who).enumerate() {
        if i < n { team.push(v.0); if let Some(e) = w.ents.get_mut(v.0) { e.brain.dmg = 11; } creatures::set_goal(w, v.0, GoalKind::Attack, foe, BlockPos::from_vec(at), 600, 150); w.village.hold(v.0, tick + 600); }
        else { let home = w.ents.get(v.0).map(|e| e.brain.home).unwrap_or_default(); creatures::set_goal(w, v.0, GoalKind::Return, EntityId::NONE, home, 400, 150); w.village.hold(v.0, tick + 300); }
    }
    w.village.last_alarm = tick; w.village.alarm = Some(Alarm { foe, species, at: at.into(), since: tick, team: team.clone() });
    // the one it is on gets away while the others come
    if w.ents.get(who).is_some_and(|e| !e.brain.has(bit::DOWN)) { let home = w.ents.get(who).map(|e| e.brain.home).unwrap_or_default(); creatures::set_goal(w, who, GoalKind::Return, EntityId::NONE, home, 400, 170); w.village.hold(who, tick + 300); }
    if let Some(v) = near.iter().find(|v| v.0 != who) { cry(w, v.0, "shout", &extra); }
    if hdist(w.player.pos, at) < 96.0 { w.sound(at, sym!("bell"), 0.7, 1.15); }
    w.emit(BlockPos::from_vec(at), who, EventKind::Recorded { kind: sym!("village_alarm") });
}
fn chase(w: &mut World) {
    let Some(a) = w.village.alarm.clone() else { return }; let tick = w.tick; let at = Vec3::from(a.at);
    let foe = w.ents.get(a.foe).filter(|e| e.brain.state != State::Dead).map(|e| (e.pos, e.hp as u32 * 100 / e.hp_max.max(1) as u32)); let dead = foe.is_none();
    let standing: ArrayVec<EntityId, 5> = a.team.iter().copied().filter(|id| w.ents.get(*id).is_some_and(|e| !e.brain.has(bit::DOWN) && e.brain.state != State::Dead)).collect();
    let mut over = dead || tick > a.since + 900 || foe.is_some_and(|f| hdist(f.0, at) > CHASE) || (a.team.is_empty() && tick > a.since + 300);
    // two or three people with tools walking at it, together, is more than most wild things came for
    if let Some((p, hp)) = foe && !over && standing.len() >= 2 {
        let close = standing.iter().filter(|id| w.ents.get(**id).is_some_and(|e| hdist(e.pos, p) < 7.0)).count();
        let aggr = w.ents.get(a.foe).map(|e| e.props.get(Prop::Aggressive) as u32).unwrap_or(0);
        if close >= 2 && (close as u32 * 30 + (100 - hp)) > aggr.min(95) { let h = w.ents.get(a.foe).map(|e| e.brain.home).unwrap_or_default(); let goal = if hdist(h.center(), at) > 40.0 { GoalKind::Return } else { GoalKind::Flee }; creatures::set_goal(w, a.foe, goal, standing[0], h, 400, 120); if let Some(e) = w.ents.get_mut(a.foe) { e.brain.foe = EntityId::NONE; } over = true; }
    }
    if !over {
        for id in &standing { if w.ents.get(*id).is_some_and(|e| e.goal != GoalKind::Attack || e.target != a.foe) { creatures::set_goal(w, *id, GoalKind::Attack, a.foe, BlockPos::from_vec(at), 600, 150); } }
        return;
    }
    let k = w.creatures.villager.dmg as u16;
    for id in &a.team { if let Some(e) = w.ents.get_mut(*id) { e.brain.dmg = k; e.brain.foe = EntityId::NONE; } w.village.free(*id); if w.ents.get(*id).is_some_and(|e| e.goal == GoalKind::Attack) { let home = w.ents.get(*id).map(|e| e.brain.home).unwrap_or_default(); creatures::set_goal(w, *id, GoalKind::Idle, EntityId::NONE, home, 40, 100); } }
    w.village.alarm = None; w.village.last_alarm = tick; let extra = [("foe", beast(w, a.species))];
    if let Some(id) = standing.first() { cry(w, *id, if dead { "killed" } else { "gone" }, &extra); }
}

/// Something useful put into the hands of somebody on the ground.
fn gifts(w: &mut World) {
    let got = w.events_this_tick().iter().find_map(|e| match &e.kind { EventKind::Gave { to, thing, .. } if e.actor == EntityId::PLAYER && w.village.down.iter().any(|d| d.id == *to) => { let p = w.reg.props(*thing); (p.has(Prop::Healing) || p.has(Prop::Edible)).then_some(*to) } _ => None });
    if let Some(id) = got { raise_up(w, id, EntityId::PLAYER); }
}
fn tend(w: &mut World) {
    let tick = w.tick; let pp = w.player.pos;
    for d in w.village.down.clone() {
        let Some(pos) = w.ents.get(d.id).map(|e| e.pos) else { let gone = !w.settled.values().any(|s| s.stored.iter().any(|e| e.id == d.id)); if gone { w.village.down.retain(|x| x.id != d.id); } continue };
        if !w.is_loaded(BlockPos::from_vec(pos)) { raise_up(w, d.id, EntityId::NONE); continue; }
        let mut d = d; let pd = pp.distance(pos); d.told |= pd < 24.0;
        if pd < 2.6 && !w.player.dead { d.knelt += 20; if d.knelt >= TEND { raise_up(w, d.id, EntityId::PLAYER); continue; }
        if d.knelt == 40 { w.toast("Stay with them", "Hands on the wound. A little longer.", sym!("heart")); } }
        // a neighbour comes when the beast is gone, or when it has been long enough that waiting is worse
        let safe = w.village.alarm.is_none(); let mut help = w.ents.get(d.helper).filter(|e| !e.brain.has(bit::DOWN) && e.brain.state != State::Dead).map(|e| (e.id, e.pos));
        if help.is_none() && safe && tick >= d.since + COME { let mut v = able(w, pos, 96.0); v.retain(|x| x.1 >= 0); v.sort_by(|a, b| { let heals = |id| w.mind.about(id).is_some_and(|a| a.job.as_str() == "healer"); heals(b.0).cmp(&heals(a.0)).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)) }); if let Some(x) = v.first() { d.helper = x.0; help = w.ents.get(x.0).map(|e| (e.id, e.pos)); cry(w, x.0, "coming", &[]); } }
        if let Some((h, hp)) = help {
            w.village.hold(h, tick + 60);
            if hdist(hp, pos) < 2.8 { d.tended += 20; if d.tended >= TEND { raise_up(w, d.id, h); continue; }
            if w.ents.get(h).is_some_and(|e| e.goal != GoalKind::Work) { creatures::set_goal(w, h, GoalKind::Work, d.id, BlockPos::from_vec(pos), 400, 100); } }
            else if w.ents.get(h).is_some_and(|e| e.goal != GoalKind::Seek) { creatures::set_goal(w, h, GoalKind::Seek, d.id, BlockPos::from_vec(pos), 1200, 160); }
            // somebody is on the way but cannot get there
            if tick > d.since + LAST * 2 { raise_up(w, d.id, h); continue; }
        } else if tick > d.since + LAST {
            // Nobody left to come. If the player knew, this was theirs to stop.
            if d.told { w.village.lost += 1; w.village.down.retain(|x| x.id != d.id); if let Some(e) = w.ents.get_mut(d.id) { e.brain.set(bit::DOWN, false); } w.emit(BlockPos::from_vec(pos), EntityId::PLAYER, EventKind::Recorded { kind: sym!("left_to_die") }); combat::kill(w, d.id, d.by); }
            else { raise_up(w, d.id, EntityId::NONE); }
            continue;
        }
        if let Some(x) = w.village.down.iter_mut().find(|x| x.id == d.id) { *x = d; }
    }
}
/// On their feet, more or less, and sent to bed. `by`: the player, a neighbour, or nobody (they crawled home).
fn raise_up(w: &mut World, id: EntityId, by: EntityId) {
    let Some(i) = w.village.down.iter().position(|d| d.id == id) else { return }; let d = w.village.down.remove(i); let tick = w.tick;
    let Some((home, pos)) = w.ents.get_mut(id).map(|e| { e.brain.bits = 0; e.brain.go(State::Idle); e.brain.foe = EntityId::NONE; e.hp = (e.hp_max * 2 / 5).max(1); e.hurt_at = 0; e.mood = Mood::Content; (e.brain.home, e.pos) }) else { return };
    creatures::set_goal(w, id, GoalKind::Sleep, EntityId::NONE, home, 6000, 60); w.village.hold(id, tick + 6000); w.village.free(d.helper);
    let name = w.mind.name(id).unwrap_or("Somebody").to_string(); w.fx(pos + Vec3::Y, sym!("heal"), 0xF2E3A0, 10);
    if by == EntityId::PLAYER {
        w.village.saved_by_you += 1; w.mind.owes_life(id); cry(w, id, "saved", &[("foe", beast(w, d.species))]); w.emit(BlockPos::from_vec(pos), EntityId::PLAYER, EventKind::Recorded { kind: sym!("saved_life") });
        w.toast(&format!("{name} will live"), "You did that. They will be in bed a while, and then they will want to say something about it, and not know how.", sym!("heart"));
    } else if !by.is_none() { w.village.saved_by_them += 1; cry(w, by, "helped", &[("name", name)]); }
    w.village.news.push(Saved { who: id, by, species: d.species }); w.hud_dirty = true;
}
