//! OWNER: moves agent. The player's side of a fight: the dodge with its moment of safety, the guard and the
//! parry, strings of three per weapon family, charged blows, being grabbed and being staggered.
//! Nothing here needs a new Command: a dodge is jump while crouched and moving, a guard is crouching with a
//! shield, weapon or tool in hand, the string advances while the attack button is held.
use crate::{bosses, entity::hdist, moves::{self, flag, lib, MoveKind, Status}, nemesis, physics::{self, Body}, world::World};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Ticks a dodge carries you, how many of them nothing can touch you, the wait before the next, what it costs.
pub const DODGE_TICKS: u8 = 7; pub const DODGE_SAFE: u16 = 6; pub const DODGE_CD: u8 = 16; pub const DODGE_COST: i32 = 12_000; pub const DODGE_SPEED: f32 = 8.5;
/// A blow that lands within this many ticks of raising the guard is turned back on its owner.
pub const PARRY_TICKS: u16 = 6;
/// Stamina per point of damage held on the guard.
pub const GUARD_COST: i32 = 700;

/// One blow of a string.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Step { pub name: String, /** percent of the weapon's damage, of its cooldown, of its poise damage */ pub dmg: u16, pub cd: u16, pub poise: u16, pub push: u8, /** degrees swept: everything in it is cut (0 = one target) */ pub arc: u16, /** runs through everything in a line this long */ pub pierce: f32, pub lunge: f32, pub hits: u8, pub status: Status, pub shake: u8 }
impl Default for Step { fn default() -> Self { Step { name: String::new(), dmg: 100, cd: 100, poise: 100, push: 0, arc: 0, pierce: 0.0, lunge: 0.0, hits: 1, status: Status::None, shake: 0 } } }
/// Three blows that feel like one weapon. Chosen by the held item's icon.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeaponString { pub key: Sym, pub name: String, pub icons: Vec<Sym>, pub steps: Vec<Step>, /** percent of a frontal blow the guard turns */ pub guard: u8 }

/// What a move's blow carries besides its damage; applied when the blow really lands on the player.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pending { pub by: EntityId, pub push: [f32; 3], pub status: Status, pub power: u8, pub kind: DamageKind, pub mv: u8, pub tick: u64 }

/// `World::moves.player`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fighter {
    pub dodge_left: u8, pub dodge_cd: u8, pub dodge_dir: [f32; 2], pub jump_was: bool,
    pub guard_t: u16, pub guard_broken: u16,
    /// Next step of the string (0..=2), until when it holds, and for which weapon.
    pub combo: u8, pub combo_until: u64, pub combo_item: Sym, pub cd_fix: u8,
    pub poise_mul: u16, pub heavy_at: u64,
    pub grabbed_by: EntityId, pub grab_until: u64,
    pub pending: Option<Pending>, pub dodged_at: u64, pub dodged_mv: u8, pub parried_at: u64, pub hit_at: u64, pub hit_mv: u8,
    /// How this player fights, for the Nemesis to learn from.
    pub dodges: u32, pub guards: u32, pub parries: u32, pub strings: u32, pub charged: u32,
}

fn held(w: &World) -> Option<(&ItemStack, &ItemDef)> { let st = w.inv.get(w.player.selected)?; if st.thing.kind != ThingKind::Item { return None; } Some((st, w.reg.item(st.thing.key)?)) }

/// The string of whatever is in the hand: by icon, then by how the thing handles.
pub fn string_of(w: &World) -> Option<&'static WeaponString> {
    let l = lib(); let by = |k: &str| l.strings.iter().find(|s| s.key.as_str() == k);
    let Some((_, d)) = held(w) else { return by("fist") };
    if !matches!(d.role, ItemRole::Weapon | ItemRole::Tool) { return by("fist"); }
    if let Some(s) = l.strings.iter().find(|s| s.icons.contains(&d.icon)) { return Some(s); }
    if d.cooldown <= 8 { by("dagger") } else if d.reach_dm >= 40 { by("spear") } else if d.cooldown >= 18 { by("maul") } else if d.role == ItemRole::Tool { by("tool") } else { by("blade") }
}

/// Percent of a frontal blow the raised guard turns: 0 = not guarding.
pub fn guard_pct(w: &World) -> u8 {
    let p = &w.player;
    if !p.crouching || p.dead || p.flying || w.moves.player.guard_broken > 0 || w.moves.player.dodge_left > 0 { return 0; }
    match held(w) { Some((_, d)) => match d.role { ItemRole::Shield => 80, ItemRole::Weapon => string_of(w).map(|s| s.guard).filter(|g| *g > 0).unwrap_or(50), ItemRole::Tool => 35, _ => 0 }, None => 0 }
}
#[inline] pub fn guarding(w: &World) -> bool { guard_pct(w) > 0 }
/// Inside the safe part of a dodge.
#[inline] pub fn dodging(w: &World) -> bool { w.moves.player.dodge_left > 0 && w.player.invuln > 0 }
/// Holding nothing that cuts, digs or shoots.
pub fn unarmed(w: &World) -> bool { !held(w).is_some_and(|(_, d)| matches!(d.role, ItemRole::Weapon | ItemRole::Tool | ItemRole::Bow)) }
fn look_flat(w: &World) -> Vec3 { let (s, c) = w.player.yaw.sin_cos(); Vec3::new(s, 0.0, -c) }

/// Start a dodge in a direction (world x, z). Returns false when it cannot be done now. This is what a
/// `Command::Dodge` would call; today `step` calls it for jump while crouched and moving.
pub fn dodge(w: &mut World, dir: Vec3) -> bool {
    let creative = w.settings.mode == GameMode::Creative;
    let p = &w.player; let f = &w.moves.player;
    if p.dead || p.flying || p.in_water || p.sleeping || !p.mounted.is_none() || f.dodge_cd > 0 || f.dodge_left > 0 || (!creative && p.stamina < DODGE_COST) { return false; }
    let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero(); let d = if d == Vec3::ZERO { -look_flat(w) } else { d };
    let f = &mut w.moves.player;
    f.dodge_left = DODGE_TICKS; f.dodge_cd = DODGE_CD; f.dodge_dir = [d.x, d.z]; f.dodges += 1; f.combo = 0;
    // a roll tears you out of any grip
    f.grabbed_by = EntityId::NONE;
    let p = &mut w.player;
    if !creative { p.stamina -= DODGE_COST; }
    p.invuln = p.invuln.max(DODGE_SAFE); p.vel.y = p.vel.y.min(2.5);
    let at = p.pos; w.fx(at + Vec3::Y * 0.2, sym!("dust"), 0, 5); w.sound(at, sym!("whoosh"), 0.6, 1.3);
    true
}

/// Once per tick, after the player and the creatures moved.
pub(crate) fn step(w: &mut World) {
    let now = w.tick;
    if w.player.dead { return; }
    let inp = w.player.input;
    // the string's own rhythm replaces the item's flat cooldown
    if w.moves.player.cd_fix > 0 { w.player.attack_cd = w.moves.player.cd_fix; w.moves.player.cd_fix = 0; }
    let edge = inp.jump && !w.moves.player.jump_was; w.moves.player.jump_was = inp.jump;
    if edge && inp.crouch && (inp.dir[0] != 0.0 || inp.dir[1] != 0.0) {
        let fwd = look_flat(w); let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        dodge(w, right * inp.dir[0] + fwd * inp.dir[1]);
    }
    { let f = &mut w.moves.player; if f.dodge_cd > 0 { f.dodge_cd -= 1; } if f.guard_broken > 0 { f.guard_broken -= 1; } }
    if w.moves.player.dodge_left > 0 {
        w.moves.player.dodge_left -= 1;
        let d = Vec3::new(w.moves.player.dodge_dir[0], 0.0, w.moves.player.dodge_dir[1]);
        let p = &w.player;
        let mut b = Body { pos: p.pos, vel: d * DODGE_SPEED, half_w: p.half_w(), height: p.height(), on_ground: p.on_ground, ..Body::default() };
        physics::move_body(w, &mut b, 0.6);
        if b.pos.is_finite() { let lim = w.settings.size.half_extent() as f32 - 1.0; w.player.pos = Vec3::new(b.pos.x.clamp(-lim, lim), b.pos.y, b.pos.z.clamp(-lim, lim)); }
    }
    let g = guarding(w);
    { let f = &mut w.moves.player; f.guard_t = if g { f.guard_t.saturating_add(1) } else { 0 }; }
    // a grip ends by itself; the one who grips may be gone
    if !w.moves.player.grabbed_by.is_none() && (now > w.moves.player.grab_until || w.ents.get(w.moves.player.grabbed_by).is_none()) { w.moves.player.grabbed_by = EntityId::NONE; }
}
pub(crate) fn reset(w: &mut World) { let f = &mut w.moves.player; f.dodge_left = 0; f.combo = 0; f.grabbed_by = EntityId::NONE; f.pending = None; f.guard_t = 0; f.guard_broken = 0; }

/// Called by player.rs just before the blow of a swing lands on `target`. Returns the damage of this step of
/// the string, cuts whatever else the step reaches, and tells the renderer which stroke it was.
pub fn swing(w: &mut World, target: EntityId, raw: u32, kind: DamageKind) -> u32 {
    let now = w.tick;
    let Some(s) = string_of(w) else { return raw };
    if s.steps.is_empty() { return raw; }
    let (item, material, base_cd) = match held(w) { Some((st, d)) => (st.thing.key, st.material, d.cooldown.max(4)), None => (Sym::NONE, Sym::NONE, 10) };
    let charged = w.player.hold_ticks >= 12;
    let f = &mut w.moves.player;
    let step = if now <= f.combo_until && f.combo_item == item { (f.combo as usize).min(s.steps.len() - 1) } else { 0 };
    let st = &s.steps[step]; let last = step + 1 == s.steps.len();
    let cd = (base_cd as u32 * st.cd as u32 / 100).clamp(4, 60) as u8;
    f.combo = if last { 0 } else { step as u8 + 1 }; f.combo_until = now + cd as u64 + 14; f.combo_item = item; f.cd_fix = cd;
    f.poise_mul = (st.poise as u32 * if charged { 2 } else { 1 }).min(1000) as u16;
    if charged || last { f.heavy_at = now; }
    if last { f.strings += 1; } if charged { f.charged += 1; }
    let dmg = (raw * st.dmg as u32 / 100).max(1);
    let (pos, look) = (w.player.pos, look_flat(w));
    let tpos = w.pos_of(target).unwrap_or(pos + look);
    // a step forward with the blow
    if st.lunge > 0.0 && w.player.on_ground { w.player.vel += look * (st.lunge * 5.0); }
    // everything else the stroke reaches (never people, never your own animals)
    if st.arc > 0 || st.pierce > 0.0 {
        let reach = held(w).map(|(_, d)| d.reach_dm as f32 / 10.0).unwrap_or(3.0).max(2.5) + st.pierce;
        let cos = (st.arc as f32 * 0.5).to_radians().cos(); let line = st.pierce > 0.0;
        let mut also: arrayvec::ArrayVec<EntityId, 6> = arrayvec::ArrayVec::new();
        w.ents.for_near(pos, reach + 1.0, |_, o| {
            if also.is_full() || o.id == target || o.kind != EntKind::Creature || o.owner == EntityId::PLAYER || o.brain.state == crate::entity::State::Dead || (o.pos.y - pos.y).abs() > 2.5 { return; }
            let to = Vec3::new(o.pos.x - pos.x, 0.0, o.pos.z - pos.z); let d = to.length(); if d > reach + o.half_w { return; }
            let ok = if line { let along = to.dot(look); along > 0.0 && (to - look * along).length() < 0.8 + o.half_w } else { d < 0.4 || look.dot(to / d) > cos };
            if ok { also.push(o.id); }
        });
        for id in also { w.hurt(id, (dmg * 7 / 10).clamp(1, u16::MAX as u32) as u16, kind, EntityId::PLAYER); }
    }
    for _ in 1..st.hits.clamp(1, 3) { w.hurt(target, (dmg / 2).clamp(1, u16::MAX as u32) as u16, DamageKind::Magic, EntityId::PLAYER); }
    if st.push > 0 && let Some(o) = w.ents.get_mut(target) { let k = 1.0 / (1.0 + o.props.get(Prop::Mass) as f32 / 25.0); o.vel += moves::push_vec(pos, tpos, st.push, 0.5) * k; }
    if st.status != Status::None { moves::apply_status(w, tpos, target, st.status, EntityId::PLAYER); }
    if st.shake > 0 { w.render.push(RenderEvent::Shake { at: tpos, power: st.shake as f32 / 100.0 }); }
    w.render.push(RenderEvent::Slash { by: EntityId::PLAYER, weapon: item, material, step: step as u8 });
    let hp = w.ents.get(target).map(|o| (o.hp, o.hp_max)).unwrap_or((1, 1));
    let power = (25 + step as u32 * 15 + if charged { 25 } else { 0 } + if last { 10 } else { 0 } + (dmg * 60 / hp.1.max(1) as u32).min(30)).min(100) as u8;
    moves::impact(w, tpos + Vec3::Y * 0.8, look, power, kind, target, EntityId::PLAYER, dmg >= hp.0 as u32);
    dmg
}

/// Called by player.rs before the player takes damage. Returns what gets through (0 = nothing: dodged, parried).
pub fn incoming(w: &mut World, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
    if by.is_none() || by == EntityId::PLAYER || matches!(kind, DamageKind::Hunger | DamageKind::Drown | DamageKind::Poison | DamageKind::Fall) { return amount; }
    let now = w.tick;
    if dodging(w) { w.moves.stats.dodged += 1; w.moves.player.dodged_at = now; return 0; }
    let pend = w.moves.player.pending.take().filter(|p| p.by == by && p.tick + 1 >= now);
    let pos = w.player.pos; let from = w.pos_of(by);
    let pct = guard_pct(w); let mut amount = amount as u32; let mut held_back = false;
    if pct > 0 {
        let frontal = from.is_none_or(|f| { let to = Vec3::new(f.x - pos.x, 0.0, f.z - pos.z).normalize_or_zero(); to == Vec3::ZERO || look_flat(w).dot(to) > 0.2 });
        if frontal {
            let grip = pend.is_some_and(|p| p.mv == MoveKind::Grab as u8);
            if w.moves.player.guard_t <= PARRY_TICKS && !grip {
                // the blow comes back on the one who threw it
                w.moves.stats.parried += 1; w.moves.player.parried_at = now; w.moves.player.parries += 1;
                let at = from.unwrap_or(pos) + Vec3::Y;
                if w.moves.mover(by).is_some_and(|m| !m.has(flag::BOSS) || !lib().get(m.cur).is_some_and(|d| d.unstoppable)) { let boss = w.moves.mover(by).is_some_and(|m| m.has(flag::BOSS)); moves::stagger(w, by, if boss { 26 } else { 36 }, at); }
                bosses::parried(w, by);
                moves::impact(w, pos + Vec3::Y * 1.2, Vec3::ZERO, 75, kind, by, EntityId::PLAYER, false);
                w.fx(pos + look_flat(w) * 0.6 + Vec3::Y * 1.2, sym!("spark"), 0xF2E3A0, 8); w.sound(pos, sym!("equip"), 1.0, 1.5);
                return 0;
            }
            let cost = amount as i32 * GUARD_COST;
            if w.player.stamina >= cost || w.settings.mode == GameMode::Creative {
                w.player.stamina -= cost; w.moves.stats.guarded += 1; w.moves.player.guards += 1; held_back = true;
                amount = amount * (100 - pct as u32) / 100;
                w.fx(pos + look_flat(w) * 0.5 + Vec3::Y * 1.1, sym!("spark"), 0xE8E0C8, 4); w.sound(pos, sym!("thunk"), 0.8, 1.2);
                // a hand that closes does not care for shields
                if grip { held_back = false; }
            } else {
                // the guard gives way
                w.player.stamina = 0; w.player.winded = w.player.winded.max(20); w.moves.player.guard_broken = 30;
                w.sound(pos, sym!("break_wood"), 0.9, 0.9);
            }
        }
    }
    match pend {
        Some(p) => {
            let k = if held_back { 0.3 } else { 1.0 } / (1.0 + w.player.eff.get(Prop::Mass) as f32 / 25.0);
            w.player.vel += Vec3::from(p.push) * k;
            if !held_back && p.status != Status::None { moves::apply_status(w, pos, EntityId::PLAYER, p.status, by); }
            // a heavy blow breaks your rhythm
            if !held_back && p.power >= 60 { w.player.attack_cd = w.player.attack_cd.max(8); w.moves.player.combo = 0; }
            w.moves.player.hit_at = now; w.moves.player.hit_mv = p.mv;
            if amount > 0 { moves::impact(w, pos + Vec3::Y, Vec3::from(p.push).normalize_or_zero(), if held_back { p.power / 2 } else { p.power }, kind, EntityId::PLAYER, by, false); }
        }
        None => { if amount > 0 { let d = from.map(|f| (pos - f).normalize_or_zero()).unwrap_or(Vec3::ZERO); moves::impact(w, pos + Vec3::Y, d, (15 + amount * 2).min(65) as u8, kind, EntityId::PLAYER, by, false); } }
    }
    if w.moves.mover(by).is_some_and(|m| m.has(flag::NEMESIS)) { nemesis::struck_player(w, amount as u16); }
    amount.min(u16::MAX as u32) as u16
}

/// A move that does no damage reached the player (a roar, a gust): its push and status still count.
pub(crate) fn land_harmless(w: &mut World, by: EntityId, from: Vec3) {
    let Some(p) = w.moves.player.pending.take() else { return };
    let pos = w.player.pos;
    if guard_pct(w) > 0 { let to = Vec3::new(from.x - pos.x, 0.0, from.z - pos.z).normalize_or_zero(); if look_flat(w).dot(to) > 0.2 { w.moves.stats.guarded += 1; return; } }
    w.player.vel += Vec3::from(p.push) / (1.0 + w.player.eff.get(Prop::Mass) as f32 / 25.0);
    if p.status != Status::None { moves::apply_status(w, pos, EntityId::PLAYER, p.status, by); }
    w.moves.player.hit_at = w.tick; w.moves.player.hit_mv = p.mv;
    if hdist(pos, from) < 48.0 { moves::impact(w, pos + Vec3::Y, Vec3::from(p.push).normalize_or_zero(), p.power / 2, p.kind, EntityId::PLAYER, by, false); }
}
