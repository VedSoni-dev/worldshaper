//! OWNER: creatures agent. Damage to creatures and villagers, deaths, drops, projectiles.
use crate::{entity::{self, bit, fire, flush_fires, hdist, with_entity, yaw_of, State, K_HUNTER}, path::{Grid, P_SOLID}, physics, world::{Entity, World}};
use glam::Vec3;
use ws_types::*;

/// Ticks during which a second blow does nothing (progression.md 10).
pub const IFRAMES: u64 = 10;
/// Ticks a body lies before it is removed.
pub const CORPSE_TICKS: u16 = 20;

/// A blow that lands after the attacker's own update is finished (so that both sides are in the list).
#[derive(Clone, Copy, Debug)]
pub struct Blow { pub who: EntityId, pub by: EntityId, pub amount: u16, pub kind: DamageKind, /** attacker's Toxic */ pub toxic: u8 }

/// `final = max(1, raw * 60 / (60 + Guard))`, Guard = the Armor prop.
#[inline] pub fn after_armor(raw: u32, armor: u8) -> u32 { (raw * 60 / (60 + armor as u32)).max(1) }
#[inline] fn melee(k: DamageKind) -> bool { matches!(k, DamageKind::Blunt | DamageKind::Pierce) }
/// In a fight or running: no sneak-attack bonus.
#[inline] pub fn aware(e: &Entity) -> bool { matches!(e.brain.state, State::Chase | State::Attack | State::Flee | State::Circle | State::Stalk) }

/// Called by the lead and the rule engine for anything that is not the player (the lead routes `World::hurt`).
/// Applies armour, flinch, events (Hurt/Killed), death and drops. Returns damage dealt.
pub fn hurt(w: &mut World, who: EntityId, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
    let d = with_entity(w, who, |w, e| hurt_ent(w, e, amount, kind, by)).unwrap_or(0);
    flush_fires(w);
    d
}
/// Called by the lead (Op::Kill): die now, with drops and events.
pub fn kill(w: &mut World, who: EntityId, by: EntityId) {
    with_entity(w, who, |w, e| if e.is_being() && e.brain.state != State::Dead { die(w, e, by, DamageKind::Magic) });
    flush_fires(w);
}

/// Damage to an entity that is currently taken out of the list (see `entity::with_entity`).
pub(crate) fn hurt_ent(w: &mut World, e: &mut Entity, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
    if !e.is_being() || !e.alive || e.brain.state == State::Dead || amount == 0 || e.hp == 0 { return 0; }
    // somebody on the ground is past the reach of anything but the player's own hand; and people learn to step round a thorn
    if e.kind == EntKind::Villager && by != EntityId::PLAYER && (e.brain.has(bit::DOWN) || (by.0 == 0 && melee(kind) && e.hp * 5 <= e.hp_max * 2)) { return 0; }
    if melee(kind) && e.hurt_at != 0 && w.tick < e.hurt_at + IFRAMES { return 0; }
    // moves agent hook: shields, poise and stagger, boss stages, the Nemesis's hide
    let amount = crate::moves::incoming(w, e, amount, kind, by); if amount == 0 { return 0; }
    let mut raw = amount as u32;
    if e.brain.resist & (1 << kind as u16) != 0 { raw = (raw * 3 / 4).max(1); }
    if !e.stack.is_empty() && e.props.get(Prop::Smart) >= 30 && melee(kind) { raw = after_armor(raw, w.reg.props(e.stack.thing).get(Prop::Armor)); }
    if by == EntityId::PLAYER && melee(kind) && e.kind == EntKind::Creature && !aware(e) && e.brain.foe != EntityId::PLAYER { raw *= 2; }
    let mut dealt = if matches!(kind, DamageKind::Blunt | DamageKind::Pierce | DamageKind::Fire | DamageKind::Cold | DamageKind::Shock | DamageKind::Magic) { after_armor(raw, e.props.get(Prop::Armor)) } else { raw }.min(e.hp as u32) as u16;
    if e.kind == EntKind::Villager && !w.settings.rules.villagers_can_die && dealt >= e.hp { dealt = e.hp - 1; if dealt == 0 { return 0; } }
    // people do not die of a wolf: they go down, and can be saved (village.rs)
    let down = e.kind == EntKind::Villager && by != EntityId::PLAYER && dealt >= e.hp; if down { dealt = e.hp - 1; }
    e.hp -= dealt;
    let quiet = matches!(kind, DamageKind::Hunger | DamageKind::Poison | DamageKind::Drown);
    if !quiet || by.0 != 0 { e.hurt_at = w.tick; }
    let at = e.block_pos();
    if by.0 != 0 && by != e.id {
        if melee(kind) && let Some(from) = w.pos_of(by) {
            // knocked away from the attacker, less the heavier it is
            let d = Vec3::new(e.pos.x - from.x, 0.0, e.pos.z - from.z).normalize_or_zero();
            let imp = 7.0 / (1.0 + e.props.get(Prop::Mass) as f32 / 25.0);
            e.vel += d * imp + Vec3::Y * (imp * 0.6).min(4.0); e.on_ground = false;
        }
        e.brain.foe = by; e.brain.foe_until = w.tick + 600;
        let now = w.tick; e.brain.remember(by, entity::M_HURT, now);
        if e.kind == EntKind::Creature && e.hp > 0 {
            if (e.hp as u32) * 100 < e.hp_max as u32 * 35 { e.brain.set(bit::WAS_LOW, true); }
            // enough of one kind of harm survived makes it (and its young) harder to hurt that way,
            // and it will know the weapon again
            if by == EntityId::PLAYER {
                e.brain.took = e.brain.took.saturating_add(dealt);
                if e.brain.took as u32 * 2 >= e.hp_max as u32 {
                    e.brain.resist |= 1 << kind as u16;
                    if let Some(t) = w.inv.get(w.player.selected).map(|s| s.thing).filter(|t| t.kind == ThingKind::Item) { e.brain.fear_item = t.key; }
                }
            }
        }
        // flinch: a blow during the wind-up spoils the attack
        if e.brain.state == State::Attack && !e.brain.has(bit::STRUCK) { e.brain.state = State::Chase; e.brain.t = 0; }
        e.brain.cd = e.brain.cd.max(4);
        if e.brain.state == State::Sleep { e.brain.go(State::Idle); }
        if e.kind == EntKind::Creature && !e.brain.has(bit::FORCED) && e.props.get(Prop::Fearful) > e.props.get(Prop::Aggressive) { e.brain.go(State::Flee); e.brain.t = 0; e.target = by; }
        if by == EntityId::PLAYER && e.owner != EntityId::PLAYER { w.creatures.pet_foe = e.id; w.creatures.pet_foe_until = w.tick + 400; }
        else if e.owner == EntityId::PLAYER && by != EntityId::PLAYER { w.creatures.pet_foe = by; w.creatures.pet_foe_until = w.tick + 400; }
    }
    w.emit(at, by, EventKind::Hurt { who: e.id, species: e.species, amount: dealt, kind });
    if !quiet && e.tier == 0 { let p = e.center(); w.sound(p, sym!("hurt"), 0.6, (1.4 - e.scale * 0.25).clamp(0.6, 1.6)); }
    fire(w, &Trigger::Hurt, e.id, at, by);
    if by.0 != 0 { fire(w, &Trigger::Hit { by: Sel::default() }, e.id, at, by); }
    if e.hp == 0 { if e.kind == EntKind::Villager { crate::village::dead(w, e.id); } die(w, e, by, kind); } else if down { crate::village::fall(w, e, by); }
    dealt.max(down as u16)
}

/// The entity dies: body stays for a second, drops fall, the killer eats. `e` is out of the list.
pub(crate) fn die(w: &mut World, e: &mut Entity, by: EntityId, kind: DamageKind) {
    if e.brain.state == State::Dead { return; }
    let at = e.block_pos(); let was_baby = e.brain.has(bit::BABY);
    e.hp = 0; e.brain.go(State::Dead); e.brain.bits &= !bit::FORCED; e.goal = GoalKind::Idle; e.target = EntityId::NONE; e.anim = Anim::Dead; e.vel.x *= 0.3; e.vel.z *= 0.3; e.brain.coast = [0.0; 3];
    w.emit(at, by, EventKind::Killed { who: e.id, species: e.species });
    fire(w, &Trigger::Died { by: Sel::default() }, e.id, at, by);
    if w.player.mounted == e.id { w.player.mounted = EntityId::NONE; }
    if !e.stack.is_empty() { let st = std::mem::take(&mut e.stack); w.drop_item(e.center(), st, Vec3::new(0.0, 2.0, 0.0)); }
    if e.kind != EntKind::Creature { return; }
    if by == EntityId::PLAYER { mourn(w, e); }
    // the young that were with it are orphans now: they stay by this place and remember who did it
    if by.0 != 0 && !was_baby {
        let (def, pos, now) = (e.def, e.pos, w.tick); let mut made = arrayvec::ArrayVec::<EntityId, 8>::new();
        for o in w.ents.list.iter_mut() {
            if o.alive && o.kind == EntKind::Creature && o.def == def && o.brain.has(bit::BABY) && o.brain.state != State::Dead && o.pos.distance_squared(pos) < 20.0 * 20.0 {
                o.brain.set(bit::ORPHAN, true); o.brain.home = at; o.brain.remember(by, entity::M_KIN, now); if o.brain.pack != 0 && by == EntityId::PLAYER { o.brain.pack = 0; }
                let _ = made.try_push(o.id);
            }
        }
        for id in made { entity::note(w, id, pos, sym!("animal_orphaned")); }
    }
    // who killed it decides what is left: a wild hunter eats its kill, anyone else leaves the drops
    let mut eaten = false;
    if by.0 != 0 && by != EntityId::PLAYER {
        let hunter_def = w.ents.get(by).filter(|k| k.kind == EntKind::Creature && k.owner.is_none() && k.props.has(Prop::Hunger)).map(|k| (k.def, k.pos));
        if let Some((def, pos)) = hunter_def {
            let ed = e.props.get(Prop::Edible);
            if w.creatures.kinds.get(def as usize).is_some_and(|k| k.bits & K_HUNTER != 0) || ed >= 30 {
                eaten = true; w.creatures.kills_by_creatures += 1;
                // the pack shares the meal
                for o in w.ents.list.iter_mut() { if o.alive && o.kind == EntKind::Creature && o.def == def && o.brain.state != State::Dead && o.pos.distance_squared(pos) < 64.0 { o.brain.feed(if o.id == by { ed } else { ed / 2 }); } }
                if let Some(k) = w.ents.get_mut(by) { if !k.brain.has(bit::FORCED) { k.brain.go(State::Idle); k.target = EntityId::NONE; } k.brain.cd = 60; k.anim = Anim::Eat; }
                fire(w, &Trigger::Ate { what: Sel::default() }, by, at, e.id);
            }
        }
        fire(w, &Trigger::Killed { what: Sel::default() }, by, at, e.id);
    }
    if eaten || was_baby || kind == DamageKind::Hunger { return; }
    let reg = w.reg.clone(); let Some(def) = reg.species.get(e.def as usize) else { return };
    let mut rng = w.rng(e.id.0 as u64, 0x6472); let rate = w.dial(Dial::DropRate).min(400);
    for d in &def.drops {
        if rng.below(100) >= d.chance_pct as u32 { continue; }
        let n = (rng.range(d.min as i32, d.max.max(d.min) as i32) as u32 * rate).div_ceil(100).min(32) as u16;
        if n == 0 || !reg.exists(d.item) { continue; }
        let v = Vec3::new(rng.frange(-1.5, 1.5), 3.0, rng.frange(-1.5, 1.5));
        w.drop_item(e.center(), ItemStack::new(d.item, n), v);
    }
}

/// The player killed one of a social kind: the others that are near learn. Each loss makes them warier of
/// people; after three they hide by day, go darker and quieter. This is the animal's own memory; the law
/// engine may make the same change permanent for the whole kind.
fn mourn(w: &mut World, dead: &Entity) {
    if dead.props.get(Prop::Social) < 50 { return; }
    let (def, pos, now, day) = (dead.def, dead.pos, w.tick, w.settings.ticks_per_day());
    let mut losses = 1u16; let pack = dead.brain.pack;
    if dead.brain.pack != 0 && let Some(p) = w.creatures.packs.get_mut(dead.brain.pack as usize - 1) { p.losses = p.losses.saturating_add(1); losses = p.losses; p.next_birth = now + day * (1 + p.losses.min(6) as u64); }
    let mut any = false;
    for o in w.ents.list.iter_mut() {
        if !o.alive || o.kind != EntKind::Creature || o.def != def || o.brain.state == State::Dead || o.owner.0 != 0 || !((pack != 0 && o.brain.pack == pack) || o.pos.distance_squared(pos) <= 56.0 * 56.0) { continue; }
        any = true;
        let aggr = o.props.get(Prop::Aggressive);
        // wary: from the second loss on they run from people instead of standing their ground
        let fear = (o.props.get(Prop::Fearful) + 20).max(if losses >= 2 || o.brain.pack == 0 { aggr.saturating_add(10) } else { 0 }).min(95);
        o.props.set(Prop::Fearful, fear);
        if losses >= 3 { o.props.set(Prop::Nocturnal, o.props.get(Prop::Nocturnal).max(80)); o.props.set(Prop::Stealth, (o.props.get(Prop::Stealth) + 20).min(90)); o.tint = 0x4A4E58; }
        o.brain.foe = EntityId::PLAYER; o.brain.foe_until = now + day * 2; o.brain.remember(EntityId::PLAYER, entity::M_KIN, now);
        if !o.brain.has(bit::FORCED) { o.brain.go(State::Flee); o.target = EntityId::PLAYER; }
    }
    if any { w.sound(pos, sym!("howl"), 1.0, 0.8); }
}

/// Land the blows queued while their attackers were being updated.
pub(crate) fn apply_blows(w: &mut World) {
    let mut i = 0;
    while i < w.creatures.blows.len() {
        let b = w.creatures.blows[i]; i += 1;
        let at = w.pos_of(b.who); let dealt = w.hurt(b.who, b.amount, b.kind, b.by);
        if dealt == 0 { continue; }
        if b.toxic >= 10 { w.hurt(b.who, (b.toxic / 10) as u16, DamageKind::Poison, b.by); }
        let p = at.unwrap_or_default();
        fire(w, &Trigger::Strikes { what: Sel::default() }, b.by, BlockPos::from_vec(p), b.who);
        if let Some(item) = w.ents.get(b.by).filter(|a| !a.stack.is_empty() && a.stack.thing.kind == ThingKind::Item && a.props.get(Prop::Smart) >= 30).map(|a| a.stack.thing.key) && w.creatures.fires.len() < 512 { let at = BlockPos::from_vec(p); w.creatures.fires.push(crate::rules::Fire::new(&Trigger::Strikes { what: Sel::default() }, crate::rules::Host::Item { holder: b.by, item }, at).by(b.who).aim(b.who, at)); }
        if at.is_some() && hdist(p, w.player.pos) < 48.0 { w.sound(p, sym!("hit"), 0.8, 1.0); }
    }
    w.creatures.blows.clear();
}

/// Loose a projectile (arrow, thrown spear, sling stone, spit). `dmg` is raw damage; `stack` is what may be
/// picked up again where it lands (empty = nothing).
pub fn shoot(w: &mut World, by: EntityId, from: Vec3, vel: Vec3, stack: ItemStack, dmg: u16) -> Option<EntityId> {
    if !from.is_finite() || !vel.is_finite() { return None; }
    let mut e = Entity::new(EntKind::Projectile, from);
    e.half_w = 0.1; e.height = 0.2; e.vel = vel.clamp_length_max(80.0); e.owner = by; e.stack = stack; e.born = w.tick; e.brain.dmg = dmg; e.yaw = yaw_of(vel);
    w.ents.spawn(e)
}

/// Segment against a box. Returns the entry distance along `d` (unit) within `max`.
fn seg_box(from: Vec3, d: Vec3, max: f32, lo: Vec3, hi: Vec3) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, max);
    for a in 0..3 {
        if d[a].abs() < 1e-6 { if from[a] < lo[a] || from[a] > hi[a] { return None; } }
        else { let (mut ta, mut tb) = ((lo[a] - from[a]) / d[a], (hi[a] - from[a]) / d[a]); if ta > tb { std::mem::swap(&mut ta, &mut tb); } t0 = t0.max(ta); t1 = t1.min(tb); if t0 > t1 { return None; } }
    }
    Some(t0)
}

pub(crate) fn update_projectile(w: &mut World, e: &mut Entity) {
    if w.tick > e.born + 600 || !w.is_loaded(e.block_pos()) || e.pos.y < -8.0 { e.alive = false; return; }
    e.vel.y = (e.vel.y - physics::gravity(w) * 0.6 * TICK_DT).max(-physics::TERMINAL);
    let step = e.vel * TICK_DT; let len = step.length();
    if len < 1e-4 || !step.is_finite() { e.alive = false; return; }
    let d = step / len;
    // plants and other passable cells do not stop it
    let wall = { let n = (len / 0.25).ceil().max(1.0) as i32; (1..=n).map(|i| len * i as f32 / n as f32).find(|t| w.flags(BlockPos::from_vec(e.pos + d * *t)) & P_SOLID != 0) };
    let reach = wall.unwrap_or(len);
    let mut hit = physics::ray_entity(w, e.pos, d, reach, e.owner);
    if e.owner != EntityId::PLAYER && !w.player.dead {
        let p = w.player.pos;
        if let Some(t) = seg_box(e.pos, d, reach, p - Vec3::new(0.35, 0.0, 0.35), p + Vec3::new(0.35, w.player.height(), 0.35)) && hit.is_none_or(|h| t < h.1) { hit = Some((EntityId::PLAYER, t)); }
    }
    if let Some((id, t)) = hit {
        e.pos += d * t; e.alive = false;
        let dealt = w.hurt(id, e.brain.dmg.max(1), DamageKind::Pierce, e.owner);
        // the arrow or stone itself may carry rules (fire arrows, poisoned darts)
        if !e.stack.is_empty() && e.stack.thing.kind == ThingKind::Item && w.creatures.fires.len() < 512 { let at = BlockPos::from_vec(e.pos); w.creatures.fires.push(crate::rules::Fire::new(&Trigger::Strikes { what: Sel::default() }, crate::rules::Host::Item { holder: e.owner, item: e.stack.thing.key }, at).by(id).aim(id, at)); }
        if dealt > 0 { let p = e.pos; w.sound(p, sym!("hit"), 0.7, 1.2); }
        // a spent arrow sometimes survives
        if !e.stack.is_empty() && w.rng(e.id.0 as u64, 0x6172).below(100) < 30 { let st = std::mem::take(&mut e.stack); w.drop_item(e.pos, st, Vec3::new(0.0, 1.5, 0.0)); }
        return;
    }
    if let Some(t) = wall {
        e.pos += d * (t - 0.05).max(0.0);
        let p = e.pos; w.fx(p, sym!("dust"), 0, 2);
        if !e.stack.is_empty() && w.rng(e.id.0 as u64, 0x6172).below(100) < 70 {
            // stuck in the block: becomes a dropped item the lead's item pass collects
            e.kind = EntKind::Item; e.vel = Vec3::ZERO; e.born = w.tick; e.half_w = 0.15; e.height = 0.3; e.owner = EntityId::NONE;
        } else { e.alive = false; }
        return;
    }
    e.pos += step; e.yaw = yaw_of(d); e.head_pitch = d.y.asin(); e.anim = Anim::Fly;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn worked_examples_of_progression_10() {
        // bellmetal blade, charged, on a Stonehusk (Guard 40): 35 -> 21
        assert_eq!(after_armor(35, 40), 21);
        // a wolf (12) biting through full russet (Guard 24): 8
        assert_eq!(after_armor(12, 24), 8);
        assert_eq!(after_armor(1, 100), 1);
    }
    #[test] fn segment_box() {
        let lo = Vec3::new(1.0, 0.0, -0.5); let hi = Vec3::new(2.0, 2.0, 0.5);
        assert!(seg_box(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 3.0, lo, hi).is_some_and(|t| (t - 1.0).abs() < 1e-4));
        assert!(seg_box(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 0.5, lo, hi).is_none());
        assert!(seg_box(Vec3::new(0.0, 3.0, 0.0), Vec3::X, 3.0, lo, hi).is_none());
    }
}
