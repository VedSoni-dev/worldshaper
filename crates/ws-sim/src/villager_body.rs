//! OWNER: creatures agent. Villager bodies (minds live in ws-mind).
//!
//! A body does what `Op::Goal` says: walk somewhere (A* with doors and ladders), then work, sit, sleep,
//! worship, talk, follow, flee or fight there. It never decides anything itself.
use crate::{combat::Blow, creatures::{self, Scratch, RECOVER, WINDUP}, entity::{bit, dir_of, hdist, tgt, turn, yaw_of, Kind, Pl, State}, path::{self, Caps, Found, Grid, P_BED, P_DOOR, P_SEAT, P_SOLID}, physics, world::{Entity, World}};
use glam::Vec3;
use ws_types::*;

/// Species index used when the content has no `villager` species.
pub const NO_DEF: u16 = u16::MAX;
pub const DOOR_OPEN: u8 = 4;

pub fn kind() -> Kind { Kind { hp: 100, dmg: 5, bits: 0, cat: 0, w: 0.3, h: 1.8, voice: sym!("voice_mid") } }
pub fn base_props() -> Props { Props::of(&[(Prop::Alive, 100), (Prop::Speed, 54), (Prop::Jump, 30), (Prop::Swimming, 40), (Prop::Mass, 30), (Prop::Smart, 100), (Prop::Senses, 60), (Prop::Flammable, 15), (Prop::Social, 60)]) }

/// Called by the lead (world start, Op::SpawnVillager): make the body. The lead then calls `mind.add(id, v)`
/// and stores the appearance row. Set `Entity::look` from `look_row`.
pub fn spawn_villager(w: &mut World, v: &AuthoredVillager, look_row: u16) -> Option<EntityId> {
    let home = BlockPos::new(v.home.0, v.home.1, v.home.2);
    let at = if w.is_loaded(home) { path::settle(w, home, &Caps::PERSON).unwrap_or(home) } else { home };
    let mut e = Entity::new(EntKind::Villager, Vec3::new(at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5));
    let vs = sym!("villager");
    e.species = vs; e.def = w.reg.species_ix.get(&vs).copied().unwrap_or(NO_DEF);
    e.props = w.reg.eff_species.get(e.def as usize).copied().unwrap_or_else(base_props);
    let h = v.look.height_pct.clamp(60, 130) as f32 / 100.0;
    e.scale = h; e.half_w = 0.3; e.height = 1.8 * h; e.hp_max = 100; e.hp = 100; e.look = look_row; e.persist = true; e.born = w.tick;
    e.brain.home = home; e.brain.food = 10_000; e.brain.air = 300; e.brain.dmg = 5;
    e.yaw = (rng::hash2(w.seed, v.key.stable_hash()) % 628) as f32 / 100.0;
    w.ents.spawn(e)
}

#[inline] fn has_at(e: &Entity) -> bool { e.goal_at != BlockPos::default() }
#[inline] fn floor_of(b: BlockPos) -> Vec3 { Vec3::new(b.x as f32 + 0.5, b.y as f32, b.z as f32 + 0.5) }

/// A new goal arrived (creatures::set_goal filled the goal fields).
pub(crate) fn on_goal(e: &mut Entity, _at_loaded: bool) {
    let timed = e.goal_ticks > 0;
    let b = &mut e.brain;
    b.state = State::Seek; b.t = 0; b.cd = 0; b.route.clear(); b.repath_at = 0; b.stuck = 0;
    b.bits &= !(bit::SEATED | bit::STRUCK | bit::EATING); b.set(bit::FORCED, timed);
}

pub(crate) fn update(w: &mut World, e: &mut Entity, sc: &mut Scratch, pl: &Pl, dt: u32) {
    let k = w.creatures.villager;
    if e.brain.state == State::Dead { e.brain.t = e.brain.t.saturating_add(dt as u16); e.anim = Anim::Dead; if e.brain.t >= 60 { e.alive = false; } else if dt == 1 { creatures::locomote(w, e, &k, Vec3::ZERO, 0.0, false); } return; }
    if e.brain.has(bit::DOWN) { e.anim = Anim::Sleep; if dt == 1 { creatures::locomote(w, e, &k, Vec3::ZERO, 0.0, false); } return; }
    e.brain.t = e.brain.t.saturating_add(dt as u16); e.brain.cd = e.brain.cd.saturating_sub(dt as u16);
    if e.brain.foe.0 != 0 && w.tick >= e.brain.foe_until { e.brain.foe = EntityId::NONE; }
    if e.brain.has(bit::FORCED) {
        e.goal_ticks = e.goal_ticks.saturating_sub(dt as u16);
        if e.goal_ticks == 0 { e.brain.set(bit::FORCED, false); e.goal = GoalKind::Idle; e.goal_at = BlockPos::default(); e.target = EntityId::NONE; e.brain.go(State::Idle); }
    }
    if !w.is_loaded(e.block_pos()) {
        // far tier: no body to simulate; be where the schedule says when the place loads again
        if has_at(e) && !matches!(e.goal, GoalKind::Flee | GoalKind::Attack) { e.pos = floor_of(e.goal_at); e.prev = e.pos; }
        e.vel = Vec3::ZERO; e.brain.coast = [0.0; 3]; e.anim = Anim::Idle; return;
    }
    let tk = w.tick + e.id.0 as u64;
    if tk % 20 < dt as u64 { upkeep(w, e); if e.brain.state == State::Dead { return; } }
    let home = floor_of(e.brain.home); let at = if has_at(e) { floor_of(e.goal_at) } else { e.pos };
    let other = tgt(w, pl, e.target);
    // (where, how near counts as there, pose when there)
    let (mut dest, mut near, mut pose, mut face): (Option<Vec3>, f32, Anim, Option<Vec3>) = (None, 0.7, Anim::Idle, None);
    let mut run = 1.0;
    match e.goal {
        GoalKind::Idle => { if has_at(e) { dest = Some(at); } }
        GoalKind::Wander => {
            let anchor = if has_at(e) { at } else { home };
            if e.brain.state != State::Wander || hdist(e.brain.dest(), e.pos) < 0.8 || e.brain.t > 300 {
                if e.brain.state != State::Wander || e.brain.t > 60 {
                    let mut rng = w.rng(e.id.0 as u64, 0x7677); let a = rng.f32() * std::f32::consts::TAU; let d = rng.frange(2.0, 7.0);
                    let c = BlockPos::from_vec(anchor + Vec3::new(a.cos() * d, 0.5, a.sin() * d));
                    if let Some(q) = path::settle(w, c, &Caps::PERSON) { e.brain.state = State::Wander; e.brain.t = 0; e.brain.route.clear(); e.brain.set_dest(floor_of(q)); }
                }
            } else { dest = Some(e.brain.dest()); }
            run = 0.6;
        }
        GoalKind::Flee => {
            let from = other.map(|t| t.pos).unwrap_or(at);
            let away = Vec3::new(e.pos.x - from.x, 0.0, e.pos.z - from.z).normalize_or_zero();
            let away = if away == Vec3::ZERO { dir_of(e.yaw) } else { away };
            dest = Some(e.pos + away * 8.0); near = 0.0;
        }
        GoalKind::Attack | GoalKind::Guard => {
            let foe = if e.goal == GoalKind::Guard { guard_scan(w, e, tk, dt); tgt(w, pl, e.target) } else { other };
            match foe {
                Some(t) => { dest = Some(t.pos); near = e.half_w + t.half_w + 0.8; face = Some(t.pos); pose = Anim::Attack; }
                None => if has_at(e) { dest = Some(at); near = 1.2; },
            }
        }
        GoalKind::Follow => { if let Some(t) = other { dest = Some(t.pos); near = 2.4; face = Some(t.pos); } }
        GoalKind::Talk => { match other { Some(t) => { dest = Some(t.pos); near = 2.2; face = Some(t.pos); } None => if has_at(e) { dest = Some(at); near = 1.5; } } pose = Anim::Talk; }
        GoalKind::Take => { match w.ents.get(e.target).filter(|o| o.kind == EntKind::Item).map(|o| o.pos) { Some(p) => { dest = Some(p); near = 1.1; } None => if has_at(e) { dest = Some(at); } } }
        GoalKind::Return => { dest = Some(if has_at(e) { at } else { home }); }
        GoalKind::Seek => { dest = Some(at); }
        GoalKind::Gather => { dest = Some(at); near = 2.5; face = Some(at); }
        GoalKind::Work => { dest = Some(at); near = 1.7; pose = Anim::Work; face = Some(at + Vec3::Y * 0.5); }
        GoalKind::Worship => { dest = Some(at); near = 2.6; pose = Anim::Worship; face = Some(at); }
        GoalKind::Sleep => { dest = Some(at); near = 1.3; pose = Anim::Sleep; }
        GoalKind::Graze => { dest = Some(at); near = 1.2; pose = Anim::Eat; }
    }
    let speed = 8.0 * e.props.get(Prop::Speed) as f32 / 100.0 * e.speed_pct.clamp(10, 200) as f32 / 100.0 * run * (100 - e.brain.slow.min(90)) as f32 / 100.0;
    let mut dir = Vec3::ZERO; let mut arrived = dest.is_none();
    if e.brain.state == State::Attack { arrived = true; }
    else if let Some(d) = dest {
        if hdist(d, e.pos) <= near.max(0.35) && (d.y - e.pos.y).abs() < 2.5 { arrived = true; e.brain.route.clear(); }
        else { dir = navigate(w, e, sc, &k, d, near, dt); }
    }
    let moving = dir.x != 0.0 || dir.z != 0.0 || dir.y.abs() > 0.3;
    if moving { e.brain.set(bit::SEATED, false); }
    if dt == 1 { creatures::locomote(w, e, &k, dir, if moving { speed } else { 0.0 }, false); } else { creatures::snap_move(w, e, &k, dir, if moving { speed } else { 0.0 }, dt, false); }
    let mut anim;
    if arrived {
        if e.brain.state != State::Act && e.brain.state != State::Attack && e.goal != GoalKind::Wander { e.brain.state = State::Act; e.brain.t = 0; }
        anim = pose;
        match e.goal {
            GoalKind::Attack | GoalKind::Guard => { anim = Anim::Idle; if let Some(t) = tgt(w, pl, e.target) { anim = fight(w, e, &t); } }
            GoalKind::Take => { take(w, e); }
            GoalKind::Sleep => {
                // lie on the bed if there is one
                let c = BlockPos::from_vec(at + Vec3::Y * 0.1);
                if has_at(e) && !e.brain.has(bit::SEATED) && (w.flags(c) | w.flags(c.down())) & P_BED != 0 { e.pos.x = at.x; e.pos.z = at.z; e.brain.set(bit::SEATED, true); }
            }
            GoalKind::Idle | GoalKind::Gather | GoalKind::Talk | GoalKind::Return | GoalKind::Seek => {
                let c = BlockPos::from_vec(e.pos + Vec3::Y * 0.1);
                let seat = (w.flags(c) | w.flags(c.down())) & P_SEAT != 0;
                if seat || (e.goal == GoalKind::Gather && e.brain.t > 100) { e.brain.set(bit::SEATED, true); if anim == Anim::Idle { anim = Anim::Sit; } }
            }
            _ => {}
        }
        if let Some(f) = face { let d = f - e.pos; if d.x * d.x + d.z * d.z > 0.01 { e.yaw = turn(e.yaw, yaw_of(d), 0.3 * dt as f32); e.head_pitch = (d.y - e.height * 0.8).atan2((d.x * d.x + d.z * d.z).sqrt()).clamp(-0.7, 0.7); } }
    } else {
        if e.brain.state == State::Act { e.brain.state = State::Seek; e.brain.t = 0; }
        if dir.x != 0.0 || dir.z != 0.0 { e.yaw = turn(e.yaw, yaw_of(dir), 0.4 * dt as f32); }
        e.head_pitch = 0.0;
        let v = (e.vel.x * e.vel.x + e.vel.z * e.vel.z).sqrt();
        anim = if e.in_water && e.brain.depth > 50 { Anim::Swim } else if v > 3.2 { Anim::Run } else if v > 0.15 || e.brain.climb > 0 { Anim::Walk } else { Anim::Idle };
    }
    e.anim = anim;
}

/// Burning, drowning, hot floors, slow regrowth of health. Hunger and age are the mind's business.
fn upkeep(w: &mut World, e: &mut Entity) {
    if e.flags & Flag::Burning as u8 != 0 { if e.in_water { e.flags &= !(Flag::Burning as u8); } else { crate::combat::hurt_ent(w, e, 1, DamageKind::Fire, EntityId::NONE); } }
    if e.tier <= 1 {
        let c = physics::contact(w, e.pos, e.half_w, e.height);
        e.brain.slow = c.slow_pct.max(c.sticky).min(90);
        if c.wet { e.flags &= !(Flag::Burning as u8); }
        if c.heat >= 40 { crate::combat::hurt_ent(w, e, (c.heat / 20) as u16, DamageKind::Fire, EntityId::NONE); }
        if c.corrosive > 0 { crate::combat::hurt_ent(w, e, (c.corrosive / 10).max(1) as u16, DamageKind::Poison, EntityId::NONE); }
    }
    let head = w.flags(BlockPos::from_vec(e.pos + Vec3::new(0.0, e.height * 0.85, 0.0))) & path::P_FLUID != 0;
    if head { e.brain.air = e.brain.air.saturating_sub(20); if e.brain.air == 0 { crate::combat::hurt_ent(w, e, 2, DamageKind::Drown, EntityId::NONE); } } else { e.brain.air = 300; }
    if e.hp > 0 && e.hp < e.hp_max && w.tick > e.hurt_at + 200 && w.rng(e.id.0 as u64, 0x7568).below(2) == 0 { e.hp += 1; }
    e.hunger_pct = 100;
}

/// Unit direction to walk in. Finds a route when the straight line is not walkable, opens doors on it.
fn navigate(w: &mut World, e: &mut Entity, sc: &mut Scratch, k: &Kind, dest: Vec3, near: f32, dt: u32) -> Vec3 {
    let from = BlockPos::from_vec(e.pos + Vec3::Y * 0.1); let to = BlockPos::from_vec(dest + Vec3::Y * 0.1);
    // the target moved away from where the route ends
    if let Some(last) = e.brain.route.last() && (last.x - to.x).abs().max((last.z - to.z).abs()) > 3 + near as i32 && w.tick >= e.brain.repath_at { e.brain.route.clear(); }
    if e.brain.route.is_empty() && w.tick >= e.brain.repath_at && (e.on_ground || e.in_water || dt > 1) {
        if path::straight(w, from, to, &Caps::PERSON, 12) { e.brain.repath_at = w.tick + 20; }
        else {
            let mut r = std::mem::take(&mut e.brain.route);
            let found = sc.pf.find(w, from, to, Caps::PERSON, near as i32, &mut r);
            e.brain.route = r;
            e.brain.repath_at = w.tick + match found { Found::None => 10 + (e.id.0 % 7) as u64, Found::Partial => 40, Found::Full => 100 };
        }
        e.brain.stuck = 0;
    }
    if e.brain.stuck > 25 { e.brain.route.clear(); e.brain.stuck = 0; e.brain.repath_at = e.brain.repath_at.min(w.tick + 5); }
    // doors on the way
    if let Some(&wp) = e.brain.route.first() && hdist(floor_of(wp), e.pos) < 1.7 { open_door(w, wp); open_door(w, wp.up()); }
    creatures::steer(w, e, k, dest, false, false, dt)
}

fn open_door(w: &mut World, p: BlockPos) {
    let c = w.get_cell(p); if c.is_air() { return; }
    let f = w.creatures.lut.get(c.block().0 as usize).copied().unwrap_or(0);
    if f & P_DOOR == 0 || f & P_SOLID == 0 || c.level() & DOOR_OPEN != 0 { return; }
    w.set_cell(p, c.set_level(c.level() | DOOR_OPEN));
    w.sound(p.center(), sym!("open"), 0.5, 1.0);
    if w.creatures.doors.len() < 64 { w.creatures.doors.push((p, w.tick + 40)); }
}

/// Doors villagers opened swing shut once nobody stands in them.
pub(crate) fn close_doors(w: &mut World) {
    let mut i = 0;
    while i < w.creatures.doors.len() {
        let (p, due) = w.creatures.doors[i];
        if w.tick < due { i += 1; continue; }
        let c = p.center(); let mut busy = hdist(w.player.pos, c) < 1.2 && (w.player.pos.y - p.y as f32).abs() < 2.5;
        w.ents.for_near(c, 1.6, |_, o| { if o.is_being() && hdist(o.pos, c) < 1.2 { busy = true; } });
        if busy { w.creatures.doors[i].1 = w.tick + 20; i += 1; continue; }
        let cell = w.get_cell(p);
        if !cell.is_air() && w.creatures.lut.get(cell.block().0 as usize).is_some_and(|f| f & P_DOOR != 0) && cell.level() & DOOR_OPEN != 0 { w.set_cell(p, cell.set_level(cell.level() & !DOOR_OPEN)); w.sound(c, sym!("close"), 0.4, 1.0); }
        w.creatures.doors.swap_remove(i);
    }
}

/// On guard: pick up anything that is attacking people nearby.
fn guard_scan(w: &World, e: &mut Entity, tk: u64, dt: u32) {
    if tk % 20 >= dt as u64 { return; }
    let mut best: Option<(f32, EntityId)> = None; let pos = e.pos;
    w.ents.for_near(pos, 10.0, |_, o| {
        if o.kind != EntKind::Creature || !matches!(o.brain.state, State::Chase | State::Attack | State::Circle) { return; }
        let on_people = o.target == EntityId::PLAYER || w.ents.get(o.target).is_some_and(|t| t.kind == EntKind::Villager);
        let d = o.pos.distance(pos); if on_people && best.is_none_or(|b| d < b.0) { best = Some((d, o.id)); }
    });
    e.target = best.map(|b| b.1).unwrap_or(EntityId::NONE);
}

/// In reach of the target: a telegraphed blow, like the animals'.
fn fight(w: &mut World, e: &mut Entity, t: &crate::entity::Tgt) -> Anim {
    if e.brain.state != State::Attack { if e.brain.cd > 0 { return Anim::Idle; } e.brain.state = State::Attack; e.brain.t = 0; e.brain.set(bit::STRUCK, false); }
    if e.brain.t >= WINDUP && !e.brain.has(bit::STRUCK) {
        e.brain.set(bit::STRUCK, true);
        let reach = e.half_w + t.half_w + 1.3;
        if hdist(t.pos, e.pos) <= reach && w.creatures.blows.len() < 256 { w.creatures.blows.push(Blow { who: e.target, by: e.id, amount: e.brain.dmg.max(1), kind: DamageKind::Blunt, toxic: 0 }); }
    }
    if e.brain.t >= WINDUP + RECOVER { e.brain.state = State::Act; e.brain.t = 0; e.brain.cd = 10; }
    Anim::Attack
}

/// Standing over a dropped stack with empty hands: pick it up.
fn take(w: &mut World, e: &mut Entity) {
    if !e.stack.is_empty() { return; }
    let Some(o) = w.ents.get_mut(e.target) else { return };
    if o.kind != EntKind::Item || o.stack.is_empty() || o.pos.distance(e.pos) > 1.8 { return; }
    e.stack = std::mem::take(&mut o.stack); o.alive = false;
    let p = e.pos; w.sound(p, sym!("pickup"), 0.4, 1.0);
}
