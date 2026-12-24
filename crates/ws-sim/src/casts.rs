//! OWNER: moves agent. Who is at home: the first time a structure loads, its cast is put into it (content/casts), asleep, at its post,
//! hidden or going about its business, until somebody disturbs it. Once per place. The dead stay dead; what left at dawn is back
//! at its post the next night; a cast far behind you is put away whole and brought back. Notes: docs/build/casts.md.
use crate::{entity::{bit, hdist, State}, moves, physics, spawn, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, sync::OnceLock};
use ws_gen::structures::Place;
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Post { /** until you are close, or loud */ #[default] Asleep, /** until it sees you inside */ Posted, /** left to its own rules: mimics, statues */ Hidden, /** goes about its business, never far */ Roaming }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CastDef { /** structure key or tag */ pub key: Sym, /** percent of such places that have anybody */ pub chance: u8, /** said once, when you first come in */ pub line: String, pub who: Vec<(Sym, u8, u8, u8, Post)> }

pub struct Book { pub casts: Vec<CastDef>, pub errors: Vec<String> }
pub fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| { let mut e = Vec::new(); let casts: Vec<CastDef> = ws_content::load_folder("casts", &mut e); let mut seen = BTreeSet::new(); for c in &casts { if c.key.is_none() || !seen.insert(c.key) { e.push(format!("casts: missing or duplicate key {:?}", c.key)); } if c.who.is_empty() || c.chance == 0 { e.push(format!("casts: {} is empty", c.key)); } } Book { casts, errors: e } })
}
/// The record for a structure: its own key, else its last tag that has one. Arenas have their boss and nothing else.
pub fn record(reg: &Registry, key: Sym) -> Option<&'static CastDef> {
    let by = |k: Sym| book().casts.iter().find(|c| c.key == k);
    if let Some(c) = by(key) { return Some(c); }
    let d = reg.structure(key)?; if d.tags.iter().any(|t| matches!(t.as_str(), "arena" | "clue" | "built")) { return None; }
    d.tags.iter().rev().find_map(|t| by(*t))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Member { pub id: u32, pub species: Sym, pub post: Post, pub at: [f32; 3], pub yaw: f32, pub dead: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cast { pub key: Sym, pub lo: BlockPos, pub hi: BlockPos, pub who: Vec<Member>, /** woken, and when it was last bothered */ pub awake: bool, pub seen: u64, pub made: u64, pub told: bool, pub stored: Vec<Entity> }
/// `MoveState::casts`: saved and hashed with the moves.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CastState { pub done: BTreeSet<BlockPos>, pub out: BTreeMap<BlockPos, Cast>, pub asked: Option<BlockPos>, pub todo: Vec<BlockPos> }

pub const MAX_CASTS: usize = 96; pub const MAX_DONE: usize = 8192; pub const MAX_WHO: usize = 12; /** posted bodies in the world at once */ pub const MAX_BODIES: usize = 96;
/// Metres at which a place's cast is made, put away, and brought back.
const MAKE: i32 = 112; const AWAY: f32 = 220.0; const BACK: f32 = 180.0;

pub(crate) fn step(w: &mut World) {
    let now = w.tick;
    if w.pocket || w.settings.creature_pct == 0 { return; }
    if now.is_multiple_of(10) { if let Some(at) = w.player.crate_open { noise(w, at); } keep(w); }
    if now.is_multiple_of(40) { distance(w); }
    if now % 40 == 20 && !w.player.dead { arrive(w); }
}
pub(crate) fn died(w: &mut World, who: EntityId) { for c in w.moves.casts.out.values_mut() { for m in &mut c.who { if m.id == who.0 { m.dead = true; m.id = 0; c.awake = true; } } } }
/// A crate opened or a bell rung inside a place is a disturbance.
pub(crate) fn noise(w: &mut World, at: BlockPos) { let now = w.tick; for c in w.moves.casts.out.values_mut() { if inside(c, at, 2) { c.awake = true; c.seen = now; } } }
fn inside(c: &Cast, p: BlockPos, pad: i32) -> bool { p.x >= c.lo.x - pad && p.x <= c.hi.x + pad && p.z >= c.lo.z - pad && p.z <= c.hi.z + pad && p.y >= c.lo.y - pad && p.y <= c.hi.y + pad + 2 }
fn mid(c: &Cast) -> Vec3 { Vec3::new((c.lo.x + c.hi.x) as f32 * 0.5, c.lo.y as f32, (c.lo.z + c.hi.z) as f32 * 0.5) }

// ---------------------------------------------------------------- making

/// One place a turn: the nearest known one that has not been looked at and whose ground is loaded.
fn arrive(w: &mut World) {
    let at = BlockPos::from_vec(w.player.pos);
    if w.moves.casts.asked.is_none_or(|a| a.dist2(at) > 40 * 40) { w.moves.casts.asked = Some(at); }
    else if w.moves.casts.todo.is_empty() { return; }
    let mut places = w.generator.places_near(at.x, at.z, MAKE); settlements(&w.generator, at, &mut places);
    let inside = |p: &BlockPos| p.x.unsigned_abs() < WORLD_LIMIT as u32 - 64 && p.z.unsigned_abs() < WORLD_LIMIT as u32 - 64;
    places.retain(|p| inside(&p.anchor) && !spawn::first_day(w, p.anchor.center()) && !w.moves.casts.done.contains(&p.anchor));
    w.moves.casts.todo = places.iter().take(16).map(|p| p.anchor).collect();
    let bodies: usize = w.moves.casts.out.values().map(|c| c.who.iter().filter(|m| m.id != 0 && c.stored.is_empty()).count()).sum();
    if bodies >= MAX_BODIES { return; }
    let Some(p) = places.into_iter().find(|p| ready(w, p)) else { return };
    w.moves.casts.done.insert(p.anchor); while w.moves.casts.done.len() > MAX_DONE { w.moves.casts.done.pop_first(); }
    w.moves.casts.todo.retain(|a| *a != p.anchor);
    make(w, &p);
}
/// Settlements join the list under two keys: `settlement` and `abandoned`.
fn settlements(g: &ws_gen::Generator, at: BlockPos, out: &mut Vec<Place>) {
    for s in g.settlements_near(at.x, at.z, MAKE) { let c = s.center; out.push(Place { key: if s.abandoned { sym!("abandoned") } else { sym!("settlement") }, anchor: c, lo: c.offset(-26, -4, -26), hi: c.offset(26, 8, 26), underground: false }); }
}
fn ready(w: &World, p: &Place) -> bool { let y = p.anchor.y; [(p.lo.x, p.lo.z), (p.hi.x, p.lo.z), (p.lo.x, p.hi.z), (p.hi.x, p.hi.z), (p.anchor.x, p.anchor.z)].iter().all(|c| w.is_loaded(BlockPos::new(c.0, y, c.1))) }

/// Standing room inside a place: floor cells, a fixed shuffle, at most `n` looked at closely.
fn floors(w: &World, p: &Place, wet: bool, rng: &mut Rng, n: usize) -> Vec<Vec3> {
    let (sx, sy, sz) = ((p.hi.x - p.lo.x + 1) as i32, (p.hi.y - p.lo.y + 2).max(1), (p.hi.z - p.lo.z + 1) as i32);
    let mut out = Vec::new(); let tries = (sx * sz).clamp(60, 900);
    for _ in 0..tries {
        if out.len() >= n { break; }
        let (x, z) = (p.lo.x + rng.range(1.min(sx - 1), (sx - 2).max(0)), p.lo.z + rng.range(1.min(sz - 1), (sz - 2).max(0))); let y0 = rng.range(0, sy - 1);
        // from a random height down to the first floor
        for dy in 0..8 {
            let q = BlockPos::new(x, p.lo.y + y0 - dy, z); if q.y < p.lo.y { break; }
            let c = w.get_cell(q); let fluid = w.reg.bprops(c.block()).has(Prop::Fluid) && !c.is_air();
            if wet && fluid { out.push(q.center() - Vec3::Y * 0.4); break; }
            if !w.solid(q) && w.solid(q.down()) { if !fluid && !w.solid(q.up()) && w.reg.bprops(w.block(q.down())).get(Prop::Heat) < 30 { out.push(Vec3::new(x as f32 + 0.5, q.y as f32, z as f32 + 0.5)); } break; }
        }
    }
    out
}

fn make(w: &mut World, p: &Place) {
    let reg = w.reg.clone(); let Some(def) = record(&reg, p.key) else { return };
    let mut rng = Rng::new(w.seed, rng::hash2(p.anchor.x as u32 as u64 | (p.anchor.z as u32 as u64) << 32, p.anchor.y as u64), 0xCA57, 1);
    if rng.below(100) >= def.chance as u32 || w.moves.casts.out.len() >= MAX_CASTS { return; }
    let mut cast = Cast { key: p.key, lo: p.lo, hi: p.hi, made: w.tick, told: def.line.is_empty(), ..Default::default() };
    // the guard stands by what is worth guarding
    let chest = chief(w, p); let mut taken: ArrayVec<Vec3, 16> = ArrayVec::new();
    for (sp, lo, hi, pct, post) in &def.who {
        let Some(&ix) = reg.species_ix.get(sp) else { continue };
        if rng.below(100) >= *pct as u32 { continue; }
        // fewer in a thin world, never more in a thick one: a cast is a cast
        let mut n = rng.range(*lo as i32, (*hi).max(*lo) as i32); if w.settings.creature_pct < 60 { n = n.min(1); }
        let sd = &reg.species[ix as usize]; let wet = sd.habitat.in_water; let k = w.creatures.kinds.get(ix as usize).copied().unwrap_or_default();
        let size = 0.25 + 3.75 * sd.props.get(Prop::Size) as f32 / 100.0; let (hw, h) = ((k.w * size).clamp(0.12, 1.3), (k.h * size).clamp(0.2, 6.0));
        let mut spots = floors(w, p, wet, &mut rng, 48); spots.retain(|s| wet || physics::box_free(w, *s, hw, h));
        if let (Post::Posted, Some(c)) = (post, chest) { spots.sort_by(|a, b| { let d = |v: &Vec3| ((v.distance(c) - 2.0).abs() * 8.0) as i32; d(a).cmp(&d(b)).then(a.x.total_cmp(&b.x)).then(a.z.total_cmp(&b.z)) }); }
        for _ in 0..n {
            if cast.who.len() >= MAX_WHO || taken.is_full() { break; }
            let Some(i) = spots.iter().position(|s| taken.iter().all(|t| t.distance(*s) > 1.6 + hw)) else { break };
            let at = spots.remove(i); taken.push(at);
            let yaw = match chest { Some(c) if *post == Post::Posted => crate::entity::yaw_of(at - c), _ => rng.below(4) as f32 * std::f32::consts::FRAC_PI_2 };
            cast.who.push(Member { id: 0, species: *sp, post: *post, at: at.into(), yaw, dead: false });
        }
    }
    if cast.who.is_empty() { return; }
    for m in &mut cast.who { embody(w, m); }
    // a leader brings its own people: they take posts too (see `keep`)
    w.moves.casts.out.insert(p.anchor, cast);
}
/// Where the crate that matters is.
fn chief(w: &World, p: &Place) -> Option<Vec3> {
    if matches!(p.key.as_str(), "settlement" | "abandoned") { return None; }
    let mut best: Option<(bool, BlockPos)> = None; let strong = w.reg.block_id(sym!("strongbox"));
    for y in p.lo.y..=p.hi.y { for z in p.lo.z..=p.hi.z { for x in p.lo.x..=p.hi.x { let q = BlockPos::new(x, y, z); let b = w.block(q); if b.is_air() { continue; } let s = b == strong; if s || w.reg.block(b).role == BlockRole::Crate { if best.is_none_or(|x| s && !x.0) { best = Some((s, q)); } if s { return Some(q.center()); } } } } }
    best.map(|b| b.1.center())
}
fn embody(w: &mut World, m: &mut Member) -> bool {
    let Some(id) = spawn::spawn_creature(w, m.species, Vec3::from(m.at)) else { return false };
    if let Some(e) = w.ents.get_mut(id) { e.persist = true; e.yaw = m.yaw; e.yaw_prev = m.yaw; e.brain.food = 9000; e.brain.home = BlockPos::from_vec(Vec3::from(m.at) + Vec3::Y * 0.1); }
    m.id = id.0; true
}

// ---------------------------------------------------------------- keeping

fn keep(w: &mut World) {
    if w.moves.casts.out.is_empty() { return; }
    let now = w.tick; let pp = w.player.pos; let pc = BlockPos::from_vec(pp + Vec3::Y * 0.1); let alive = !w.player.dead;
    let loud = alive && !w.player.crouching && { let v = w.player.vel; v.x * v.x + v.z * v.z > 0.5 };
    let night = w.time.is_night();
    let keys: ArrayVec<BlockPos, 32> = w.moves.casts.out.iter().filter(|(_, c)| c.stored.is_empty() && hdist(mid(c), pp) < 72.0 + (c.hi.x - c.lo.x) as f32 * 0.5).map(|(k, _)| *k).take(32).collect();
    for key in keys {
        let Some(mut c) = w.moves.casts.out.remove(&key) else { continue };
        let within = alive && inside(&c, pc, 1);
        if within && !c.told { c.told = true; if let Some(l) = record(&w.reg.clone(), c.key).map(|d| d.line.clone()).filter(|l| !l.is_empty()) { w.render.push(RenderEvent::Title { text: String::new(), sub: l, style: sym!("line") }); } }
        // those a leader called in its first moments belong to the place as well
        if now < c.made + 60 { adopt(w, &mut c); }
        // is somebody being bothered?
        let mut woke: Option<Vec3> = None;
        if !c.awake { for m in &c.who {
            let Some(e) = w.ents.get(EntityId(m.id)).filter(|_| m.id != 0) else { continue }; let d = e.pos.distance(pp);
            let hurt = e.hp < e.hp_max || e.target == EntityId::PLAYER || (!e.brain.foe.is_none() && e.brain.foe_until > now);
            let near = alive && match m.post { Post::Asleep => d < 2.2 + e.half_w || (loud && d < 7.0), Post::Posted => within && d < if loud { 11.0 } else { 6.0 } && clear(w, e, pp), Post::Hidden => false, Post::Roaming => false };
            if hurt || near { woke = Some(e.pos + Vec3::Y * e.height); break; }
        } }
        if let Some(at) = woke { c.awake = true; w.fx(at, sym!("anger"), 0, 4); }
        if c.awake && (within || (alive && hdist(mid(&c), pp) < 30.0 && c.who.iter().any(|m| w.ents.get(EntityId(m.id)).is_some_and(|e| e.target == EntityId::PLAYER)))) { c.seen = now; }
        // half a minute with nobody there and they go back to what they were doing
        if c.awake && now > c.seen + 600 { c.awake = false; for m in &c.who { if let Some(e) = w.ents.get_mut(EntityId(m.id)) { e.brain.foe = EntityId::NONE; e.target = EntityId::NONE; e.hp = (e.hp + e.hp_max / 3).min(e.hp_max); } } }
        for i in 0..c.who.len() {
            let m = c.who[i].clone(); if m.dead { continue; }
            let id = EntityId(m.id); let post = Vec3::from(m.at);
            let Some(e) = w.ents.get(id).filter(|e| m.id != 0 && e.kind == EntKind::Creature) else {
                // it left by its own rule (dawn, a tall tale, a paid debt): at night, unwatched, it is there again
                c.who[i].id = 0;
                if night && now.is_multiple_of(200) && hdist(post, pp) > 20.0 && w.is_loaded(BlockPos::from_vec(post)) { let mut n = m; if embody(w, &mut n) { c.who[i] = n; } }
                continue;
            };
            if e.owner.0 != 0 { c.who[i].dead = true; continue; } // somebody's now
            if e.brain.state == State::Dead { continue; }
            let off = hdist(e.pos, post); let busy = !e.target.is_none() && matches!(e.brain.state, State::Chase | State::Attack | State::Circle | State::Stalk | State::Flee); let forced = e.brain.has(bit::FORCED); let left = e.goal_ticks;
            match m.post {
                Post::Hidden => {}
                Post::Roaming => { let r = (c.hi.x - c.lo.x).max(c.hi.z - c.lo.z) as f32 * 0.5 + 10.0; if !busy && hdist(e.pos, mid(&c)) > r && !(forced && left > 20) { crate::creatures::set_goal(w, id, GoalKind::Seek, EntityId::NONE, BlockPos::from_vec(post + Vec3::Y * 0.1), 200, 60); } }
                Post::Asleep | Post::Posted if !c.awake => {
                    if off > 1.6 { if !(forced && left > 20) { crate::creatures::set_goal(w, id, GoalKind::Seek, EntityId::NONE, BlockPos::from_vec(post + Vec3::Y * 0.1), 200, 70); } }
                    else if !forced || left <= 20 { crate::creatures::set_goal(w, id, if m.post == Post::Asleep { GoalKind::Sleep } else { GoalKind::Idle }, EntityId::NONE, BlockPos::default(), 60, 100); if m.post == Post::Posted && let Some(e) = w.ents.get_mut(id) { e.yaw = crate::entity::turn(e.yaw, m.yaw, 0.6); } }
                }
                _ => {
                    // awake: the hold is let go; what bothers it now is its own affair, and a guard knows what it is for
                    if let Some(e) = w.ents.get_mut(id) && forced && matches!(e.goal, GoalKind::Idle | GoalKind::Sleep) && e.target.is_none() {
                        e.brain.bits &= !bit::FORCED; e.goal = GoalKind::Idle; e.goal_ticks = 0; e.brain.go(State::Idle);
                        if within && w.settings.mode == GameMode::Survival && e.props.get(Prop::Aggressive) >= 40 { e.target = EntityId::PLAYER; e.brain.foe = EntityId::PLAYER; e.brain.foe_until = now + 300; e.brain.go(State::Chase); }
                    }
                }
            }
        }
        if c.who.iter().any(|m| !m.dead) { w.moves.casts.out.insert(key, c); }
    }
}
fn clear(w: &World, e: &Entity, pp: Vec3) -> bool { let from = e.pos + Vec3::Y * (e.height * 0.8); let v = pp + Vec3::Y * 1.2 - from; let d = v.length(); d < 0.5 || physics::raycast(w, from, v / d, d, false).is_none() }
fn adopt(w: &World, c: &mut Cast) {
    let Some(first) = c.who.iter().map(|m| m.id).filter(|i| *i != 0).min() else { return };
    let tags: ArrayVec<Sym, 16> = c.who.iter().filter_map(|m| w.reg.species(m.species)).flat_map(|d| d.tags.iter().copied()).filter(|t| matches!(t.as_str(), "barrow_guard" | "toll" | "keeper" | "undead")).take(16).collect();
    if tags.is_empty() { return; }
    let post = c.who[0].post;
    for e in &w.ents.list {
        if c.who.len() >= MAX_WHO { break; }
        if e.id.0 <= first || !e.alive || e.kind != EntKind::Creature || e.born < c.made || e.born > c.made + 40 || !inside(c, e.block_pos(), 6) || c.who.iter().any(|m| m.id == e.id.0) { continue; }
        if w.reg.species(e.species).is_some_and(|d| d.tags.iter().any(|t| tags.contains(t))) { c.who.push(Member { id: e.id.0, species: e.species, post, at: e.pos.into(), yaw: e.yaw, dead: false }); }
    }
}

/// Far behind: the bodies are put away as they are. Near again: they are back.
fn distance(w: &mut World) {
    let pp = w.player.pos;
    let keys: ArrayVec<(BlockPos, bool), 8> = w.moves.casts.out.iter().filter_map(|(k, c)| { let d = hdist(mid(c), pp); if c.stored.is_empty() && d > AWAY && c.who.iter().any(|m| m.id != 0) { Some((*k, true)) } else if !c.stored.is_empty() && d < BACK && w.is_loaded(*k) { Some((*k, false)) } else { None } }).take(8).collect();
    for (key, away) in keys {
        let Some(mut c) = w.moves.casts.out.remove(&key) else { continue };
        if away {
            for m in &c.who { if m.id == 0 || m.dead { continue; } if let Some(e) = w.ents.get(EntityId(m.id)) && e.owner.is_none() && e.brain.state != State::Dead && let Some(mut b) = w.ents.take_out(EntityId(m.id)) { b.target = EntityId::NONE; b.brain.foe = EntityId::NONE; c.stored.push(b); } }
            c.awake = false; if c.stored.is_empty() { for m in &mut c.who { m.id = 0; } }
        } else { for b in std::mem::take(&mut c.stored) { let id = b.id; if !w.ents.restore(b) { for m in &mut c.who { if m.id == id.0 { m.id = 0; } } } else { let _ = moves::elite_name(w, id); } } }
        w.moves.casts.out.insert(key, c);
    }
    // the oldest empty records go first when the table is full
    while w.moves.casts.out.len() > MAX_CASTS { w.moves.casts.out.pop_first(); }
}

/// Hostile save data: positions inside the world, sizes inside the limits.
pub(crate) fn sanitize(s: &mut CastState) {
    let ok = |p: &BlockPos| p.x.unsigned_abs() < WORLD_LIMIT as u32 && p.z.unsigned_abs() < WORLD_LIMIT as u32 && p.in_height();
    s.done.retain(ok); while s.done.len() > MAX_DONE { s.done.pop_last(); } s.todo.truncate(16); if s.asked.is_some_and(|p| p.x.unsigned_abs() > WORLD_LIMIT as u32 || p.z.unsigned_abs() > WORLD_LIMIT as u32 || p.y.unsigned_abs() > 1024) { s.asked = None; }
    s.out.retain(|k, c| ok(k) && ok(&c.lo) && ok(&c.hi) && c.hi.x >= c.lo.x && c.hi.z >= c.lo.z && c.hi.y >= c.lo.y && c.hi.x - c.lo.x < 96 && c.hi.z - c.lo.z < 96); while s.out.len() > MAX_CASTS { s.out.pop_last(); }
    for c in s.out.values_mut() { c.who.truncate(MAX_WHO); c.stored.truncate(MAX_WHO); c.who.retain(|m| m.at.iter().all(|v| v.is_finite()) && m.yaw.is_finite()); }
}
