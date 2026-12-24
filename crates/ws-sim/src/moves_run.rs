//! OWNER: moves agent. What each of the sixteen kinds of move does, tick by tick: the tell, the live part,
//! the rest. Everything a move touches goes through `moves::strike`, `moves::may_edit` and the spawn caps.
use crate::{bosses, combat, creatures::locomote, entity::{self, dir_of, hdist, rot, yaw_of, Kind, Pl, State, Tgt}, moves::{self, flag, *}, moves_player, physics, spawn, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use ws_types::*;

#[inline] fn mouth(e: &Entity) -> Vec3 { e.pos + Vec3::Y * (e.height * 0.75) + dir_of(e.yaw) * e.half_w }
#[inline] fn flat(v: Vec3) -> Vec3 { Vec3::new(v.x, 0.0, v.z) }

/// Feet height of the floor nearest to `y` in this column of cells (caves have more than one).
pub(crate) fn floor_y(w: &World, x: f32, z: f32, y: f32) -> Option<f32> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32); let y0 = y.floor() as i32 + 3;
    if !w.is_loaded(BlockPos::new(bx, 0, bz)) { return None; }
    (y0 - 10..=y0).rev().map(|yy| BlockPos::new(bx, yy, bz)).find(|p| !w.solid(*p) && w.solid(p.down())).map(|p| p.y as f32)
}

/// Where the ground mark of a move goes: (origin, direction, radius or half width, length; for arcs the angle).
fn shape(e: &Entity, m: &Mover, def: &MoveDef) -> (Vec3, Vec3, f32, f32) {
    let dir = m.dir3(); let reach = e.half_w + def.r;
    match def.kind {
        MoveKind::Charge | MoveKind::Trail => (e.pos, dir, e.half_w + 0.5, def.len.max(2.0)),
        MoveKind::Slam => (e.pos + dir * (e.half_w + def.r * 0.7), Vec3::ZERO, def.r, 0.0),
        MoveKind::Sweep | MoveKind::Grab => (e.pos, dir, reach, def.arc as f32),
        MoveKind::Leap | MoveKind::Blink => (m.aim(), Vec3::ZERO, def.r, 0.0),
        MoveKind::Burrow => (e.pos, Vec3::ZERO, e.half_w + 0.6, 0.0),
        MoveKind::Beam => (mouth(e), dir, def.r, def.len),
        MoveKind::Volley => (mouth(e), dir, 0.3, hdist(m.aim(), e.pos)),
        MoveKind::Shockwave => (e.pos, Vec3::ZERO, 0.4 * def.speed, def.len.max(4.0)),
        MoveKind::Summon | MoveKind::Roar | MoveKind::Spin | MoveKind::Shield | MoveKind::Enrage => (e.pos, Vec3::ZERO, reach, 0.0),
    }
}
/// Draw the tell of the running move for `ticks`.
pub(crate) fn show(w: &mut World, e: &Entity, m: &Mover, def: &MoveDef, ticks: u16) {
    if e.tier != 0 { return; }
    let (at, dir, r, len) = shape(e, m, def);
    moves::telegraph(w, e.id, def.kind, at, dir, r, len, ticks, def.tint());
}

pub(crate) fn run(w: &mut World, e: &mut Entity, k: &Kind, pl: &Pl, m: &mut Mover, def: &MoveDef) {
    m.t = m.t.saturating_add(1);
    let flee = e.brain.state == State::Flee;
    let tgt = entity::tgt(w, pl, m.target);
    // the chase clock stands still during a move, and the native bite waits
    e.brain.t = 0; e.brain.cd = e.brain.cd.max(4); e.brain.stuck = 0;
    if e.brain.state == State::Attack { e.brain.state = State::Chase; }
    e.brain.look_at = m.target;
    let own = matches!(def.kind, MoveKind::Shield | MoveKind::Enrage | MoveKind::Summon | MoveKind::Roar);
    match m.stage {
        Stage::Idle => {}
        Stage::Tell => {
            if tgt.is_none() && !flee && !own { finish(w, m, true); stand(w, e, k); return; }
            // some moves follow you through the whole tell, the fast ones commit early: that is when you step aside
            let lock = match def.kind { MoveKind::Charge | MoveKind::Leap | MoveKind::Beam | MoveKind::Trail => (m.tell * 7 / 10).max(1), _ => m.tell };
            if let Some(t) = &tgt && !flee && !m.has(flag::LOCKED) {
                let to = flat(t.pos - e.pos).normalize_or_zero();
                if to != Vec3::ZERO { m.dir = [to.x, to.z]; }
                m.aim = t.pos.into();
                if m.t >= lock && lock < m.tell { m.set(flag::LOCKED, true); let left = m.tell - m.t; show(w, e, m, def, left); }
            }
            let d = m.dir3(); face(e, e.pos + d, 0.5);
            stand(w, e, k); e.anim = Anim::Attack;
            if m.t >= m.tell {
                if m.has(flag::FEINT) { m.set(flag::FEINT, false); m.rest = 16; m.stage = Stage::Rest; m.t = 0; return; }
                m.stage = Stage::Act; m.t = 0; m.from = e.pos.into(); m.set(flag::LOCKED, true);
            }
        }
        Stage::Act => {
            if act(w, e, k, pl, m, def, tgt.as_ref(), flee) { m.stage = Stage::Rest; m.t = 0; m.set(flag::UNDER, false); }
        }
        Stage::Rest => {
            // the punish window: it stands, and for the first half it does not even turn
            stand(w, e, k); e.anim = Anim::Idle;
            if let Some(t) = &tgt && m.t > m.rest / 2 { face(e, t.pos, 0.15); }
            if m.t >= m.rest { finish(w, m, false); }
        }
    }
}

/// Everything inside a circle on the ground takes the blow. Dust, a shake, and what the move does to the ground.
fn land(w: &mut World, e: &Entity, pl: &Pl, m: &Mover, def: &MoveDef, c: Vec3, r: f32, dmg: u16, lift: f32) {
    let h = e.height.max(2.0); let low = def.low;
    if dmg > 0 || def.push > 0 || def.status != Status::None {
        let vs = victims(w, e, m, pl, c, r, |p, hw, ground| hdist(p, c) < r + hw && (p.y - c.y).abs() < h + 0.5 && (!low || ground));
        for (id, p) in vs { strike(w, e, m, def, id, p, dmg, push_vec(c, p, def.push, lift)); }
    }
    if e.tier != 0 { return; }
    let big = (e.scale / 4.0).clamp(0.1, 1.0);
    w.render.push(RenderEvent::Shake { at: c, power: (0.15 + 0.35 * big).min(0.6) });
    w.fx(c + Vec3::Y * 0.2, if def.fx.is_some() { def.fx } else { sym!("dust") }, 0, (6.0 + 10.0 * big) as u8);
    w.sound(c, sym!("thunk"), 1.0, (1.1 - big * 0.5).max(0.45));
    ground(w, e, def, c, r);
}

/// What a move leaves on the ground where it struck.
fn ground(w: &mut World, e: &Entity, def: &MoveDef, c: Vec3, r: f32) {
    let now = w.tick; let mut rng = w.rng(e.id.0 as u64, 0x6772);
    match def.terrain {
        Terrain::None => {}
        Terrain::Crack => {
            let hard = (e.props.get(Prop::Strength) / 2).max(e.props.get(Prop::Burrow)).min(70);
            for _ in 0..3 { let p = c + Vec3::new(rng.frange(-r, r) * 0.7, 0.0, rng.frange(-r, r) * 0.7); if let Some(y) = floor_y(w, p.x, p.z, c.y) { crack(w, BlockPos::new(p.x.floor() as i32, y as i32 - 1, p.z.floor() as i32), hard, e.id); } }
        }
        Terrain::Scorch => { let p = BlockPos::from_vec(c + Vec3::Y * 0.1); if may_edit(w, p, false) && w.settings.rules.fire_spreads && w.settings.rules.creatures_grief { w.ops.push(Op::Ignite { at: p.down() }); } }
        Terrain::Freeze => {
            for _ in 0..4 { let p = BlockPos::from_vec(c + Vec3::new(rng.frange(-r, r), -0.5, rng.frange(-r, r))); let cell = w.get_cell(p); if cell.is_air() || !w.reg.bprops(cell.block()).has(Prop::Fluid) { continue; } let to = w.reg.form(cell.block(), Form::Frozen); if to != cell.block() { place_temp_over(w, p, to, now + 600); } }
        }
        Terrain::Raise => {
            let b = w.reg.block_id(def.what); if b.is_air() { return; }
            for i in 0..def.count.max(3) as i32 { let a = i as f32 * 2.4 + rng.frange(0.0, 1.0); let p = c + Vec3::new(a.cos(), 0.0, a.sin()) * rng.frange(r * 0.3, r); if let Some(y) = floor_y(w, p.x, p.z, c.y) { let q = BlockPos::new(p.x.floor() as i32, y as i32, p.z.floor() as i32); if !occupied(w, q) { place_temp(w, q, b, now + 400); } } }
        }
    }
}
/// Like `place_temp` but may replace a fluid cell (ice over water).
fn place_temp_over(w: &mut World, p: BlockPos, block: BlockId, until: u64) -> bool { place_temp(w, p, block, until) }
/// Somebody stands in this cell (never wall anyone in).
fn occupied(w: &World, q: BlockPos) -> bool {
    let c = q.center(); let p = w.player.pos;
    if (p.x - c.x).abs() < 0.9 && (p.z - c.z).abs() < 0.9 && p.y < c.y + 0.6 && p.y + 1.9 > c.y - 0.5 { return true; }
    let mut any = false; w.ents.for_near(c, 1.2, |_, o| { if o.is_being() && (o.pos.y - c.y).abs() < 2.0 { any = true; } }); any
}

fn act(w: &mut World, e: &mut Entity, k: &Kind, pl: &Pl, m: &mut Mover, def: &MoveDef, tgt: Option<&Tgt>, flee: bool) -> bool {
    let now = w.tick; let mut dir = m.dir3(); let dmg = amount(e, k, m, def, now);
    let air = e.props.get(Prop::Flying) >= 15;
    e.anim = Anim::Attack;
    match def.kind {
        MoveKind::Charge | MoveKind::Trail => {
            let trail = def.kind == MoveKind::Trail;
            let v = (run_speed(e) * if trail { 1.3 } else { 1.6 } * def.speed).clamp(3.5, 22.0);
            // frightened things never run straight
            if flee && m.habit == Habit::Skittish { dir = rot(dir, if (m.t / 6) % 2 == 0 { 0.5 } else { -0.5 }); }
            let mut d3 = dir; if air { if let Some(t) = tgt { d3.y = ((t.pos.y + 0.4 - e.pos.y) * 0.6).clamp(-1.0, 1.0); } }
            let before = e.pos;
            locomote(w, e, k, d3, v, air);
            e.yaw = yaw_of(dir); e.anim = if air { Anim::Fly } else { Anim::Run };
            let made = hdist(e.pos, before); m.gone += made;
            if e.tier == 0 && m.t % 3 == 0 { w.fx(e.pos, sym!("dust"), 0, 3); }
            if trail {
                if m.t % 3 == 1 && m.n < 10 {
                    m.n += 1;
                    let kind = def.damage_kind(e.props.get(Prop::Sharp));
                    add_zone(w, Zone { at: e.pos.into(), r: def.r, until: now + 100 + def.amount as u64 * 2, born: now, dmg: (dmg / 5).clamp(if dmg > 0 { 1 } else { 0 }, 40) as u8, kind, status: def.status, by: e.id, species: e.species, color: def.tint(), fx: def.fx });
                    match def.terrain {
                        Terrain::Raise => { let b = w.reg.block_id(def.what); let q = BlockPos::from_vec(before + Vec3::Y * 0.1); if !occupied(w, q) { place_temp(w, q, b, now + 300); } }
                        Terrain::Scorch => ground(w, e, def, before, def.r),
                        _ => {}
                    }
                }
            } else if dmg > 0 || def.push > 0 {
                let reach = e.half_w + 0.6; let (pos, h) = (e.pos, e.height.max(1.8));
                let vs = victims(w, e, m, pl, pos, reach + 1.0, |p, hw, _| hdist(p, pos) < reach + hw && (p.y - pos.y).abs() < h + 0.5);
                for (id, p) in vs {
                    if id == m.target { if m.has(flag::HIT) { continue; } m.set(flag::HIT, true); } else if !now.is_multiple_of(8) { continue; }
                    strike(w, e, m, def, id, p, dmg, push_vec(pos - dir, p, def.push, 0.6));
                }
            }
            let wall = m.t > 2 && made < v * TICK_DT * 0.25;
            if wall && !flee && !trail && def.dmg > 0 {
                // it ran into something that does not give: that is your opening
                m.set(flag::WALL, true); m.rest = m.rest.saturating_add(30);
                if e.tier == 0 { w.render.push(RenderEvent::Shake { at: e.pos, power: 0.3 }); w.fx(e.pos + dir * e.half_w + Vec3::Y, sym!("crumble"), 0, 8); w.sound(e.pos, sym!("thunk"), 1.0, 0.6); }
                if def.terrain == Terrain::Crack { let base = BlockPos::from_vec(e.pos + dir * (e.half_w + 0.7) + Vec3::Y * 0.5); let hard = e.props.get(Prop::Strength) / 2; for q in [base, base.up()] { crack(w, q, hard, e.id); } }
                bosses::wall_hit(w, e.id);
                return true;
            }
            let done = wall || m.gone >= def.len.max(2.0) || m.t >= 80;
            // it went past and you stood your ground
            if done && !trail && !flee && m.target == EntityId::PLAYER && !m.has(flag::HIT) && def.dmg > 0 { bosses::braved(w, e.id); }
            done
        }
        MoveKind::Slam => {
            stand(w, e, k);
            if m.t == 1 { let c = e.pos + dir * (e.half_w + def.r * 0.7); land(w, e, pl, m, def, c, def.r, dmg, 0.8); }
            m.t >= m.act.min(8)
        }
        MoveKind::Sweep => {
            stand(w, e, k);
            if m.t == 1 {
                let reach = e.half_w + def.r; let cos = (def.arc as f32).to_radians().mul_add(0.5, 0.0).cos(); let (pos, h, low) = (e.pos, e.height.max(1.8), def.low);
                let vs = victims(w, e, m, pl, pos, reach, |p, hw, ground| { let to = flat(p - pos); let d = to.length(); d < reach + hw && (d < 0.4 || dir.dot(to / d) > cos) && (p.y - pos.y).abs() < h + 0.5 && (!low || ground) });
                for (id, p) in vs { strike(w, e, m, def, id, p, dmg, push_vec(pos, p, def.push, 0.5)); }
                if e.tier == 0 { for a in [-0.6f32, 0.0, 0.6] { let d = rot(dir, a); w.fx(pos + d * reach * 0.8 + Vec3::Y * 0.4, if def.fx.is_some() { def.fx } else { sym!("dust") }, 0, 3); } w.sound(pos, sym!("whoosh"), 0.8, (1.3 - e.scale * 0.15).max(0.5)); }
            }
            m.t >= m.act.min(8)
        }
        MoveKind::Leap => {
            if m.t == 1 {
                // not farther than it can jump, and onto ground
                let from = Vec3::from(m.from); let mut to = m.aim(); let f = flat(to - from); let max = def.len.max(4.0);
                if f.length() > max { to = from + f.normalize() * max; }
                let y = floor_y(w, to.x, to.z, to.y.max(from.y)).unwrap_or(from.y); m.aim = [to.x, y, to.z];
            }
            let n = m.act.max(6) as f32; let s = (m.t as f32 / n).min(1.0);
            let from = Vec3::from(m.from); let to = m.aim(); let peak = (flat(to - from).length() * 0.35).clamp(1.2, 6.0);
            let pos = from.lerp(to, s) + Vec3::Y * (4.0 * peak * s * (1.0 - s));
            let mut down = m.t >= m.act.max(6);
            if s < 0.15 || physics::box_free(w, pos, e.half_w * 0.8, e.height * 0.8) { e.pos = pos; } else { down = true; }
            e.vel = Vec3::ZERO; e.on_ground = false; e.yaw = yaw_of(dir); e.anim = if air { Anim::Fly } else { Anim::Run };
            if down { locomote(w, e, k, Vec3::ZERO, 0.0, false); let c = e.pos; land(w, e, pl, m, def, c, def.r, dmg, 0.8); }
            down
        }
        MoveKind::Beam => {
            stand(w, e, k);
            // the beam turns slowly: walk sideways and it trails behind you
            if let Some(t) = tgt && !flee { let want = flat(t.pos - e.pos); if want.length_squared() > 0.01 { let a = entity::turn(yaw_of(dir), yaw_of(want), 0.02 * def.speed); dir = dir_of(a); m.dir = [dir.x, dir.z]; m.aim[1] = t.pos.y + t.height * 0.5; } }
            e.yaw = yaw_of(dir);
            let from = mouth(e); let run = flat(m.aim() - from).length().max(2.0);
            let d3 = Vec3::new(dir.x, ((m.aim[1] - from.y) / run).clamp(-0.7, 0.7), dir.z).normalize();
            let hit = physics::raycast(w, from, d3, def.len, false);
            let len = hit.map(|h| h.t).unwrap_or(def.len);
            let kind = def.damage_kind(e.props.get(Prop::Sharp));
            if e.tier == 0 && m.t % 2 == 1 {
                let fx = if def.fx.is_some() { def.fx } else { match kind { DamageKind::Fire => sym!("flame"), DamageKind::Cold => sym!("frost"), DamageKind::Shock => sym!("spark"), DamageKind::Poison => sym!("poison"), _ => sym!("glow_motes") } };
                let n = (len / 2.5).ceil().clamp(1.0, 6.0) as i32; for i in 1..=n { w.fx(from + d3 * (len * i as f32 / n as f32), fx, def.tint(), 2); }
                if m.t % 10 == 1 { w.sound(from, sym!("hum"), 0.9, 0.8); }
            }
            if m.t % 4 == 1 {
                let r = def.r; let mid = from + d3 * (len * 0.5);
                let vs = victims(w, e, m, pl, mid, len * 0.5 + r, |p, hw, _| { let c = p + Vec3::Y * 0.9; let t = (c - from).dot(d3).clamp(0.0, len); (c - (from + d3 * t)).length() < r + hw + 0.3 });
                for (id, p) in vs { strike(w, e, m, def, id, p, (dmg / 3).max(1), d3 * (def.push as f32 * 0.03)); }
            }
            if m.t % 6 == 3 && let Some(h) = hit { ground(w, e, def, h.pos.center() + Vec3::Y * 0.6, 1.0); }
            m.t >= m.act
        }
        MoveKind::Volley => {
            stand(w, e, k);
            if let Some(t) = tgt { face(e, t.pos, 0.3); }
            let n = def.count as u16; let every = (m.act / n).max(2);
            if (m.t - 1) % every == 0 && (m.n as u16) < n && let Some(t) = tgt {
                let i = m.n as f32; m.n += 1;
                let from = mouth(e) + dir_of(e.yaw) * 0.3; let to = t.pos + Vec3::Y * (t.height * 0.6);
                let v = to - from; let dist = v.length().max(0.5); let s = (16.0 * def.speed).clamp(8.0, 40.0); let time = dist / s;
                let mut vel = v / time + Vec3::Y * (0.5 * physics::gravity(w) * 0.6 * time);
                if n > 1 { vel = rot(vel, 0.07 * (i - (n as f32 - 1.0) * 0.5)); }
                combat::shoot(w, e.id, from, vel, ItemStack::default(), dmg.max(1));
                if e.tier == 0 { w.sound(from, sym!("twang"), 0.7, 1.1); w.fx(from, if def.fx.is_some() { def.fx } else { sym!("dust") }, def.tint(), 2); }
            }
            m.t >= m.act.max(every * n)
        }
        MoveKind::Burrow => {
            let depth = e.height + 0.7; let sink = 6u16; let total = m.act.max(sink * 2 + 12);
            e.vel = Vec3::ZERO; e.on_ground = false; e.anim = Anim::Idle;
            if m.t <= sink {
                e.pos.y -= depth / sink as f32;
                if m.t == sink { m.set(flag::UNDER, true); }
                if e.tier == 0 { let s = Vec3::new(e.pos.x, m.from[1] + 0.1, e.pos.z); w.fx(s, sym!("crumble"), 0, 4); if m.t == 1 { w.sound(s, sym!("dig_soil"), 0.9, 0.8); } }
                return false;
            }
            let up_at = total - sink;
            if m.t <= up_at {
                // it follows you under the ground until half a second before it comes up; then the ground shows where
                let left = up_at - m.t;
                if left > 10 && !flee && let Some(t) = tgt { m.aim = t.pos.into(); }
                if left == 10 { let a = m.aim(); let gy = floor_y(w, a.x, a.z, a.y).unwrap_or(a.y); m.aim[1] = gy; if e.tier == 0 { moves::telegraph(w, e.id, MoveKind::Burrow, Vec3::new(a.x, gy, a.z), Vec3::ZERO, def.r, 0.0, 10 + sink, def.tint()); } }
                let to = m.aim(); let f = flat(to - e.pos); let dist = f.length(); let v = (run_speed(e) * 1.8 * def.speed).clamp(4.0, 16.0) * TICK_DT;
                let nx = e.pos + if dist > v { f / dist * v } else { f };
                match floor_y(w, nx.x, nx.z, e.pos.y + depth) {
                    Some(y) => { e.pos = Vec3::new(nx.x, y - depth, nx.z); if e.tier == 0 && m.t % 2 == 0 { w.fx(Vec3::new(nx.x, y + 0.1, nx.z), sym!("dust"), 0, 3); } }
                    None => { m.aim = [e.pos.x, e.pos.y + depth, e.pos.z]; }
                }
                return false;
            }
            let a = m.aim(); let gy = floor_y(w, a.x, a.z, a.y).unwrap_or(e.pos.y + depth);
            let up = (m.t - up_at) as f32 / sink as f32;
            e.pos = Vec3::new(a.x, gy - depth * (1.0 - up.min(1.0)), a.z);
            if m.t >= total {
                m.set(flag::UNDER, false); e.pos.y = gy; e.on_ground = true;
                if !physics::box_free(w, e.pos, e.half_w * 0.8, e.height * 0.8) { e.pos = Vec3::from(m.from); }
                let c = e.pos; land(w, e, pl, m, def, c, def.r, dmg, 1.4);
                return true;
            }
            false
        }
        MoveKind::Summon => {
            stand(w, e, k);
            if m.t == 1 { summon(w, e, m, def); }
            m.t >= m.act.min(10)
        }
        MoveKind::Grab => {
            let Some(t) = tgt else { return true };
            if m.t == 1 {
                let reach = e.half_w + def.r + t.half_w; let to = flat(t.pos - e.pos); let d = to.length();
                let ok = d < reach && (d < 0.4 || dir.dot(to / d) > 0.5) && (t.pos.y - e.pos.y).abs() < e.height.max(1.8) && !(m.target == EntityId::PLAYER && (!pl.prey || moves_player::dodging(w)));
                if !ok { m.rest = m.rest.saturating_add(16); if m.target == EntityId::PLAYER { w.moves.stats.dodged += 1; w.moves.player.dodged_at = now; w.moves.player.dodged_mv = MoveKind::Grab as u8; } return true; }
                m.grabbed = m.target;
                if m.target == EntityId::PLAYER { w.moves.player.grabbed_by = e.id; w.moves.player.grab_until = now + m.act as u64 + 2; }
                if e.tier == 0 { w.sound(e.pos, sym!("thunk"), 0.9, 1.2); }
            }
            if m.grabbed.is_none() || (m.grabbed == EntityId::PLAYER && w.moves.player.grabbed_by != e.id) { m.grabbed = EntityId::NONE; m.rest = m.rest.saturating_add(20); return true; }
            stand(w, e, k);
            let hold = e.pos + dir * (e.half_w + t.half_w + 0.5) + Vec3::Y * 0.2;
            let pull = ((hold - t.pos) * 6.0).clamp_length_max(6.0);
            if m.grabbed == EntityId::PLAYER { w.player.vel = pull; } else if let Some(o) = w.ents.get_mut(m.grabbed) { o.vel = pull; o.brain.cd = o.brain.cd.max(10); }
            if m.t % 10 == 5 { strike(w, e, m, def, m.grabbed, t.pos, (dmg / 3).max(1), Vec3::ZERO); }
            if m.t >= m.act {
                let push = push_vec(e.pos, t.pos, def.push, 1.0);
                if m.grabbed == EntityId::PLAYER { w.player.vel += push; w.moves.player.grabbed_by = EntityId::NONE; } else if let Some(o) = w.ents.get_mut(m.grabbed) { o.vel += push; }
                m.grabbed = EntityId::NONE; return true;
            }
            false
        }
        MoveKind::Roar => {
            stand(w, e, k);
            if m.t == 1 {
                let r = e.half_w + def.r; let pos = e.pos;
                if flee || def.when == When::Flee {
                    // an alarm: its own kind in earshot runs too
                    let (sp, me, from) = (e.def, e.id, m.target); let mut ids: ArrayVec<EntityId, 8> = ArrayVec::new();
                    w.ents.for_near(pos, r, |_, o| { if !ids.is_full() && o.kind == EntKind::Creature && o.def == sp && o.id != me && o.brain.state != State::Dead && o.owner.0 == 0 { ids.push(o.id); } });
                    for id in ids { crate::creatures::set_goal(w, id, GoalKind::Flee, from, BlockPos::from_vec(pos), 120, 100); }
                } else {
                    let vs = victims(w, e, m, pl, pos, r, |p, hw, _| hdist(p, pos) < r + hw && (p.y - pos.y).abs() < 4.0);
                    for (id, p) in vs { strike(w, e, m, def, id, p, dmg, push_vec(pos, p, def.push, 0.3)); }
                }
                if e.tier == 0 { w.render.push(RenderEvent::Shake { at: pos, power: (0.1 + e.scale * 0.06).min(0.5) }); w.fx(pos + Vec3::Y * e.height, if def.fx.is_some() { def.fx } else { sym!("anger") }, def.tint(), 6); }
            }
            m.t >= m.act.min(10)
        }
        MoveKind::Spin => {
            let d3 = tgt.map(|t| flat(t.pos - e.pos).normalize_or_zero()).unwrap_or(dir);
            locomote(w, e, k, d3, run_speed(e) * 0.6 * def.speed, air);
            e.yaw += 1.1; if e.yaw > std::f32::consts::PI { e.yaw -= std::f32::consts::TAU; }
            if m.t % 6 == 1 {
                let reach = e.half_w + def.r; let (pos, h, low) = (e.pos, e.height.max(1.8), def.low);
                let vs = victims(w, e, m, pl, pos, reach, |p, hw, ground| hdist(p, pos) < reach + hw && (p.y - pos.y).abs() < h + 0.5 && (!low || ground));
                for (id, p) in vs { strike(w, e, m, def, id, p, dmg, push_vec(pos, p, def.push, 0.4)); }
                if e.tier == 0 { w.fx(pos + Vec3::Y * 0.5, if def.fx.is_some() { def.fx } else { sym!("dust") }, 0, 4); w.sound(pos, sym!("whoosh"), 0.7, 1.0); }
            }
            m.t >= m.act
        }
        MoveKind::Shockwave => {
            stand(w, e, k);
            if m.t == 1 {
                let kind = def.damage_kind(0);
                for i in 0..def.count as u64 { add_wave(w, Wave { at: e.pos.into(), r: e.half_w, speed: (0.4 * def.speed).clamp(0.15, 1.2), max: def.len.max(4.0), dmg, kind, push: def.push, by: e.id, species: e.species, starts: now + i * 14, hit_player: false, color: def.tint(), status: def.status }); }
                if e.tier == 0 { w.render.push(RenderEvent::Shake { at: e.pos, power: 0.4 }); w.sound(e.pos, sym!("thunk"), 1.0, 0.5); w.fx(e.pos, sym!("dust"), 0, 12); }
            }
            m.t >= m.act.min(12)
        }
        MoveKind::Blink => {
            if m.t == 1 { blink(w, e, m, def, tgt, flee); }
            stand(w, e, k); e.anim = Anim::Idle;
            m.t >= m.act.min(6)
        }
        MoveKind::Shield => {
            stand(w, e, k);
            if m.t == 1 {
                m.shield_until = now + def.act as u64; m.shield_pct = def.amount.max(20);
                if e.tier == 0 { moves::telegraph(w, e.id, MoveKind::Shield, e.pos, Vec3::ZERO, e.half_w + 0.8, 0.0, def.act.min(20), 0xD9D2B0); w.sound(e.pos, sym!("equip"), 0.9, 0.7); w.fx(e.center(), sym!("spark"), 0xE8E0C8, 6); }
            }
            m.t >= 4
        }
        MoveKind::Enrage => {
            stand(w, e, k);
            if m.t == 1 {
                m.enrage_until = now + def.act as u64; m.rage_pct = def.amount;
                let add = (def.amount / 3).min(100 - e.props.get(Prop::Speed).min(100)); e.props.set(Prop::Speed, e.props.get(Prop::Speed) + add); m.speed_add = add;
                if m.elite.is_none() && !m.has(flag::NEMESIS) { e.tint = 0xB0402E; }
                if e.tier == 0 { w.render.push(RenderEvent::Shake { at: e.pos, power: 0.3 }); w.fx(e.pos + Vec3::Y * e.height, sym!("anger"), 0xB0402E, 8); }
            }
            m.t >= 8
        }
    }
}

fn summon(w: &mut World, e: &Entity, m: &Mover, def: &MoveDef) {
    let sp = if def.what.is_some() && w.reg.species_ix.contains_key(&def.what) { def.what } else { e.species };
    let Some(&sdef) = w.reg.species_ix.get(&sp) else { return };
    let (pos, me) = (e.pos, e.id); let mut have = 0u32;
    w.ents.for_near(pos, 20.0, |_, o| { if o.kind == EntKind::Creature && o.def == sdef && o.id != me && o.brain.state != State::Dead { have += 1; } });
    let cap = (def.count as u32 * 2).min(6); let now = w.tick;
    for i in 0..def.count as u32 {
        if have >= cap { break; }
        let a = e.yaw + 1.0 + i as f32 * 2.1; let p = pos + Vec3::new(a.cos(), 0.0, a.sin()) * (e.half_w + 2.0 + i as f32 * 0.7);
        let Some(y) = floor_y(w, p.x, p.z, pos.y) else { continue };
        let at = Vec3::new(p.x, y, p.z);
        if let Some(id) = spawn::spawn_creature(w, sp, at) {
            have += 1;
            if let Some(o) = w.ents.get_mut(id) { o.target = m.target; o.brain.go(State::Chase); o.brain.foe = m.target; o.brain.foe_until = now + 600; o.brain.food = 9000; o.hunger_pct = 90; o.yaw = e.yaw; }
            if m.has(flag::BOSS) { bosses::summoned(w, me, id); }
            w.fx(at + Vec3::Y * 0.5, if def.fx.is_some() { def.fx } else { sym!("smoke") }, def.tint(), 8);
        }
    }
}

fn blink(w: &mut World, e: &mut Entity, m: &mut Mover, def: &MoveDef, tgt: Option<&Tgt>, flee: bool) {
    let mut rng = w.rng(e.id.0 as u64, 0x626c);
    let (center, base, dist) = match tgt {
        Some(t) if !flee => (t.pos, dir_of(t.yaw) * -1.0, if def.len > 0.0 { def.len } else { 2.5 } + e.half_w + t.half_w),
        _ => (e.pos, m.dir3(), def.len.max(8.0)),
    };
    let start = rng.below(3) as f32 - 1.0;
    for i in 0..8 {
        let a = (start + i as f32 * if i % 2 == 0 { 0.5 } else { -0.5 }) * 0.8;
        let p = center + rot(base, a) * dist;
        let Some(y) = floor_y(w, p.x, p.z, center.y) else { continue };
        let to = Vec3::new(p.x, y, p.z);
        if !physics::box_free(w, to, e.half_w, e.height) { continue; }
        let old = e.center(); let fx = if def.fx.is_some() { def.fx } else { sym!("smoke") };
        e.pos = to; e.vel = Vec3::ZERO; e.brain.route.clear(); e.brain.stuck = 0;
        if let Some(t) = tgt { e.yaw = yaw_of(t.pos - to); let d = flat(t.pos - to).normalize_or_zero(); if d != Vec3::ZERO { m.dir = [d.x, d.z]; } }
        w.fx(old, fx, def.tint(), 8); w.fx(e.center(), fx, def.tint(), 8); w.sound(to, sym!("pop"), 0.8, 0.9);
        return;
    }
}
