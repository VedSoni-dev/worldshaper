//! OWNER: moves agent. A scripted fighter for the boss fights: it reads tells the way a person does (late, wrong the
//! first time, sloppy now and then), hits in the rests, heals when it is hurt, and can work the trick or the way through.
//! Headless and deterministic. Used by the tests below and by `bosses_report` to tune content/bosses. Notes: docs/build/moves.md.
use crate::{bosses::{self, FightStage, Sense, SPARED}, entity::{hdist, State}, moves::{self, flag, lib, MoveKind, Stage}, moves_run::floor_y, player, proving::arena as pocket, spawn, world::World};
use glam::Vec3;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use ws_types::*;

/// What the bot is out to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim { /** hit it until it kneels */ Fight, /** the same, and work the trick whenever it is ready */ Trick, /** end it without a blow */ Peace }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum End { #[default] TimeUp, Felled, Spared, Gone, GaveUp }
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub boss: Sym, pub end: End, /** ticks from the first word of its name to the end */ pub ticks: u32, pub taken: u32, pub deaths: u32, pub salves: u32, pub tricks: u32,
    pub phase: u8, pub landed: u32, pub dodged: u32, pub staggers: u32, pub used: Vec<Sym>, pub titles: Vec<String>, pub worst_hit: u16,
}

fn stack(key: &str, material: &str, n: u16) -> ItemStack { ItemStack { material: if material.is_empty() { Sym::NONE } else { Sym::new(material) }, ..ItemStack::new(Thing::item(Sym::new(key)), n) } }

/// The arena of a boss stamped into a flat pocket world at the hour it keeps. Returns the middle of its floor.
pub fn stage(def: &bosses::BossDef, difficulty: Difficulty) -> (World, Vec3) {
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]); let reg = Arc::new(reg);
    let mut w = pocket::pocket(&reg, &[]); w.pocket = false; // here the fights are the point
    w.settings.difficulty = difficulty; w.settings_arc = Arc::new(w.settings.clone());
    let c = BlockPos::new(pocket::C.0, pocket::G, pocket::C.1);
    if let Some(d) = reg.structure(def.place_key()) { stamp(&mut w, d, c); }
    let pm = match def.hours { bosses::Hours::Night => 640u32, _ => 200 };
    let t = { let half = w.time.day_half; let nh = w.time.night_half; if pm < 500 { pm * half / 500 } else { half + (pm - 500) * nh / 500 } }; crate::time::set_clock(&mut w, t);
    for _ in 0..40 { w.step(&[]); }
    (w, c.center())
}
/// Lay a structure with the middle of its footprint at `c` (its top ground block), like ws-gen does.
fn stamp(w: &mut World, d: &StructureDef, c: BlockPos) {
    let reg = w.reg.clone();
    for (y, layer) in d.layers.iter().enumerate() { for (z, row) in layer.iter().enumerate() { for (x, b) in row.bytes().enumerate() {
        let Some(key) = validate::palette_index(b).and_then(|i| d.palette.get(i)) else { continue };
        let p = c.offset(x as i32 - d.size.0 as i32 / 2, y as i32 - d.sink as i32, z as i32 - d.size.2 as i32 / 2);
        let id = if key.as_str() == "air" { BlockId::AIR } else { reg.block_id(*key) };
        if w.is_loaded(p) { w.set_cell(p, Cell::new(id)); }
    } } }
}
/// An open spot on the arena floor about `r` from the middle.
fn spot(w: &World, c: Vec3, r: f32, half: (f32, f32)) -> Vec3 {
    for k in 0..4 { for i in 0..16 {
        let a = i as f32 * 2.399; let q = c + Vec3::new(a.cos(), 0.0, a.sin()) * (r - k as f32 * 2.0).max(2.0);
        if (q.x - c.x).abs() > half.0 || (q.z - c.z).abs() > half.1 { continue; }
        if let Some(y) = floor_y(w, q.x, q.z, c.y + 1.0) && (y - c.y).abs() < 2.0 { let at = Vec3::new(q.x.floor() + 0.5, y, q.z.floor() + 0.5); if crate::physics::box_free(w, at, 0.3, 1.8) && !w.reg.bprops(w.block(BlockPos::from_vec(at))).has(Prop::Fluid) { return at; } }
    } }
    c + Vec3::Y
}

/// How the bot plays: ticks before it reacts, and how often (percent) it gets a move wrong that it knows.
#[derive(Clone, Copy, Debug)]
pub struct Skill { pub react: u16, pub slip: u32, pub gear: &'static str, pub salves: u16 }
impl Default for Skill { fn default() -> Self { Skill { react: 5, slip: 14, gear: "harrow", salves: 6 } } }

struct Fighter { skill: Skill, seen: FxHashMap<Sym, u32>, cur: (Sym, u64), wrong: bool, side: f32, stuck: u8, last: Vec3, eat: bool, hp_was: i32, plan_at: u64 }

fn yaw_to(from: Vec3, to: Vec3) -> (f32, f32) { pocket::yaw_pitch(from, to) }

impl Fighter {
    fn equip(&self, w: &mut World) {
        let g = self.skill.gear;
        for s in w.inv.slots.iter_mut() { *s = ItemStack::default(); }
        w.inv.slots[0] = stack("blade", g, 1); w.inv.slots[1] = stack("mendwort_salve", "", self.skill.salves); w.inv.slots[2] = stack("pick", g, 1); w.inv.slots[4] = stack("water_bucket", "", 1);
        for (i, k) in ["helm", "vest", "leggings", "boots"].iter().enumerate() { w.inv.slots[ARMOR_AT + i] = stack(k, g, 1); }
        w.inv.touch(); w.player.selected = 0;
        let p = &mut w.player; p.hp = p.hp_max; p.food = player::FULL; p.stamina = player::FULL; p.poison = 0; p.flags = 0;
    }
    /// One tick of a fight against `boss`: what the hands do.
    fn think(&mut self, w: &mut World, boss: EntityId, cmds: &mut Vec<Command>) {
        let now = w.tick; let (pos, eye) = (w.player.pos, w.player.eye_pos());
        let Some(e) = w.ents.get(boss) else { return };
        let (bp, bw, bc) = (e.pos, e.half_w, e.center()); let d = (hdist(pos, bp) - bw - 0.3).max(0.0);
        let aim = Vec3::new(bc.x, bc.y.min(bp.y + 1.2), bc.z); let (yaw, pitch) = yaw_to(eye, aim);
        let m = w.moves.mover(boss).cloned().unwrap_or_default(); let def = lib().get(m.cur);
        let rot = |a: f32| [a.sin(), a.cos()]; // local move direction: 0 = toward the boss, PI = away
        let mut dir: Option<[f32; 2]> = None; let (mut sprint, mut jump, mut crouch, mut hit) = (false, false, false, false);
        // a new move: has it been seen before, and is this one of the times the hands are slow?
        if let Some(df) = def && (self.cur.0 != df.key || (m.stage == Stage::Tell && m.t <= 1 && self.cur.1 + 4 < now)) {
            let n = self.seen.entry(df.key).or_insert(0); *n += 1;
            let mut r = Rng::new(w.seed, now, boss.0 as u64, 0xB07);
            // the first sight of a move is a guess, the second already half learned
            self.wrong = r.below(100) < match *n { 1 => 60, 2 => 30, _ => self.skill.slip }; self.side = if r.below(2) == 0 { 1.0 } else { -1.0 };
            self.cur = (df.key, now);
        }
        let can_roll = w.moves.player.dodge_cd == 0 && w.moves.player.dodge_left == 0 && w.player.stamina > crate::moves_player::DODGE_COST;
        let mut roll = false;
        let quarter = std::f32::consts::FRAC_PI_2;
        let react = self.skill.react;
        if let Some(df) = def && !self.wrong {
            let left = m.tell.saturating_sub(m.t); let ready = m.t >= react;
            match (m.stage, df.kind) {
                (Stage::Tell, MoveKind::Slam | MoveKind::Sweep | MoveKind::Roar | MoveKind::Grab) if ready => { let reach = df.r + if df.kind == MoveKind::Slam { df.r } else { 0.0 }; if d < reach + 1.0 { dir = Some(rot(std::f32::consts::PI)); sprint = true; roll = left <= 2; } }
                (Stage::Tell, MoveKind::Spin) if ready => { if d < df.r + 4.0 { dir = Some(rot(std::f32::consts::PI)); sprint = true; } }
                (Stage::Act, MoveKind::Spin) => { dir = Some(rot(std::f32::consts::PI)); sprint = true; roll = d < df.r + 0.8; }
                (Stage::Tell, MoveKind::Charge | MoveKind::Trail) if ready => { dir = Some(rot(quarter * self.side)); if m.has(flag::LOCKED) { roll = left <= 2; } }
                (Stage::Act, MoveKind::Charge | MoveKind::Trail) => { dir = Some(rot(quarter * self.side)); roll = d < 2.0; }
                (Stage::Tell, MoveKind::Leap) if m.has(flag::LOCKED) => { dir = Some(rot(quarter * self.side)); sprint = true; }
                (Stage::Act, MoveKind::Leap) => { dir = Some(rot(quarter * self.side)); roll = m.t + 3 >= m.act; }
                (Stage::Tell, MoveKind::Beam) if ready => { dir = Some(rot(quarter * self.side)); roll = left <= 1; }
                (Stage::Act, MoveKind::Beam) => { dir = Some(rot(quarter * self.side * if d > 3.0 { 0.8 } else { 1.0 })); }
                (Stage::Tell | Stage::Act, MoveKind::Volley) if ready || m.stage == Stage::Act => { dir = Some(rot(quarter * self.side * 0.9)); }
                (Stage::Act, MoveKind::Burrow) => { dir = Some(rot(quarter * self.side)); let total = m.act.max(24); let gone = total.saturating_sub(m.t); roll = gone <= 2; if gone > 12 { dir = Some(rot(quarter * self.side)); } else { sprint = true; } }
                _ => {}
            }
        }
        // the ring on the ground: over it, or through it
        for v in &w.moves.waves {
            if v.hit_player || now < v.starts { continue; }
            let wd = hdist(pos, Vec3::from(v.at)); let eta = (wd - 0.6 - v.r) / v.speed.max(0.05);
            if !self.wrong && eta > 0.0 && eta <= 3.0 && wd < v.max { jump = true; }
        }
        // out of whatever is on the floor
        if dir.is_none() && let Some(z) = w.moves.zones.iter().find(|z| hdist(pos, Vec3::from(z.at)) < z.r + 0.6) { let away = pos - Vec3::from(z.at); let (y2, _) = yaw_to(Vec3::ZERO, Vec3::new(away.x, 0.0, away.z + 0.01)); let a = y2 - yaw; dir = Some([a.sin(), a.cos()]); }
        if !w.moves.player.grabbed_by.is_none() && now.is_multiple_of(4) { roll = true; dir = dir.or(Some(rot(std::f32::consts::PI))); }
        let fight = w.moves.bosses.fight_of(boss).map(|i| (w.moves.bosses.fights[i].stage, w.moves.bosses.fights[i].exposed_until));
        let open = m.stage == Stage::Rest || m.stage == Stage::Idle || m.staggered(now) || matches!(fight, Some((FightStage::Finish | FightStage::Break, _)));
        // a salve, when there is a moment for it
        let low = w.player.hp < w.player.hp_max * 45 / 100 && !matches!(fight, Some((FightStage::Finish, _))); let salve = w.inv.get(1).is_some_and(|s| !s.is_empty());
        if self.eat && w.player.eating.is_none() { self.eat = false; }
        if !self.eat && low && salve && (d > 4.0 || m.stage == Stage::Rest) && dir.is_none() { self.eat = true; cmds.push(Command::SelectSlot(1)); cmds.push(Command::Eat { slot: 1 }); }
        else if low && salve && dir.is_none() && !self.eat { dir = Some(rot(std::f32::consts::PI)); sprint = true; }
        if !self.eat && w.player.selected == 1 { cmds.push(Command::SelectSlot(0)); }
        if dir.is_none() && !self.eat {
            let reach = 2.3;
            if d > reach { if open || d > 5.0 { dir = Some(rot(0.0)); sprint = d > 5.0 && w.player.stamina > 40_000; } } else if open || self.wrong { hit = w.player.attack_cd == 0; if d < 0.4 { dir = Some(rot(std::f32::consts::PI)); } }
            // a slow hand keeps swinging into the tell
        }
        // round whatever is in the way
        if dir.is_some() && hdist(pos, self.last) < 0.03 { self.stuck = self.stuck.saturating_add(1); } else { self.stuck = 0; }
        if self.stuck > 6 { jump = true; if self.stuck > 20 { self.side = -self.side; self.stuck = 0; } if let Some(v) = &mut dir { let s = self.side; *v = [v[0] * 0.5 + s * 0.8, v[1] * 0.5]; } }
        self.last = pos;
        if roll && can_roll && !self.wrong { crouch = true; jump = true; if dir.is_none() { dir = Some(rot(std::f32::consts::PI)); } }
        // a jump is a press, not a lean
        if w.player.jump_was && !crouch && self.stuck == 0 && w.player.on_ground { jump = false; }
        if crouch && w.moves.player.jump_was { jump = false; }
        cmds.push(Command::Move(MoveInput { dir: dir.unwrap_or([0.0, 0.0]), yaw, pitch, jump, sprint, crouch, rise: 0.0 }));
        cmds.push(Command::Dig(hit));
    }
}

// ---------------------------------------------------------------- the trick and the way through, done with what a player has

fn near_floor(w: &World, p: Vec3, dx: i32, dz: i32) -> Option<BlockPos> { let y = floor_y(w, p.x + dx as f32, p.z + dz as f32, p.y)?; Some(BlockPos::new((p.x + dx as f32).floor() as i32, y as i32, (p.z + dz as f32).floor() as i32)) }
fn canonical(p: Prop) -> &'static str { match p { Prop::Sacred => "grave_salt", Prop::Fuel => "char", Prop::Value => "keening", _ => "grave_salt" } }
fn heavy_stone(w: &World, v: u8) -> Option<Thing> { ["stone", "deepstone", "mutestone", "standing_stone"].iter().map(|k| Thing::block(Sym::new(k))).find(|t| w.reg.exists(*t) && w.reg.props(*t).get(Prop::Mass) >= v) }

/// Bring about what a sense waits for, by a means a player has (drop it, build it, light it, ring it, hold it, lure it).
/// False = nothing a player could do here.
fn enact(w: &mut World, boss: EntityId, s: &Sense) -> bool {
    let Some(e) = w.ents.get(boss) else { return false };
    let (at, h, spec) = (e.pos, e.height, e.species); let _ = spec;
    let drop = |w: &mut World, t: Thing| { if !w.reg.exists(t) { return false; } let mut have = false; w.ents.for_near(at, 3.0, |_, o| if o.kind == EntKind::Item && o.stack.thing == t { have = true; }); if !have { w.drop_item(at + Vec3::new(0.6, 0.5, 0.0), ItemStack::new(t, 1), Vec3::ZERO); } true };
    let place = |w: &mut World, key: Sym, under: bool| { let id = w.reg.block_id(key); if id.is_air() { return false; }
        let fl = BlockPos::from_vec(at + Vec3::Y * 0.1);
        if under { w.set_cell(if w.solid(fl.down()) { fl.down() } else { fl }, Cell::new(id)).is_some() || w.block(fl.down()) == id }
        else { for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2), (1, 1)] { if let Some(q) = near_floor(w, at, dx, dz) { if w.block(q) == id { return true; } if w.replaceable(q) && hdist(q.center(), w.player.pos) > 1.2 { if w.reg.bprops(id).has(Prop::Growth) { let soil = w.reg.block_id(sym!("loam")); w.set_cell(q.down(), Cell::new(soil)); } w.set_cell(q, Cell::new(id)); return true; } } } false } };
    let ring = |w: &mut World, sig: Sym| { w.emit(BlockPos::from_vec(at), EntityId::PLAYER, EventKind::SignalFired { signal: sig }); true };
    let slot = |w: &mut World, i: u8| { w.player.selected = i; true };
    let roof = |w: &mut World, c: Vec3, up: i32| { let id = w.reg.block_id(sym!("stone")); let b = BlockPos::from_vec(c); for dx in -3..=3 { for dz in -3..=3 { let q = b.offset(dx, up, dz); if w.get_cell(q).is_air() { w.set_cell(q, Cell::new(id)); } } } true };
    match s {
        Sense::ItemNear { prop: Prop::Mass, v, .. } => heavy_stone(w, *v).is_some_and(|t| drop(w, t)),
        Sense::ItemNear { prop, v, .. } => { let t = Thing::item(Sym::new(canonical(*prop))); w.reg.props(t).get(*prop) >= *v && drop(w, t) }
        Sense::ItemKeyNear { item, .. } => drop(w, Thing::item(*item)),
        Sense::BlockNear { block, .. } => place(w, *block, false),
        Sense::BlockPropNear { .. } => false,
        Sense::TagNear { tag, .. } => { let k = w.reg.blocks.iter().find(|b| b.tags.contains(tag)).map(|b| b.key); k.is_some_and(|k| place(w, k, false)) }
        Sense::Under { block } => place(w, *block, true),
        Sense::Light { cmp: Cmp::Ge | Cmp::Gt, .. } => { let k = w.reg.blocks.iter().filter(|b| b.props.get(Prop::Glow) >= 90 && b.props.get(Prop::Solid) >= 50 && !b.props.has(Prop::Fluid) && !b.props.has(Prop::Heat) && b.rules.is_empty()).map(|b| b.key).next(); k.is_some_and(|k| place(w, k, false)) }
        Sense::Light { .. } => roof(w, at, h.ceil() as i32 + 1),
        Sense::PlayerLight { cmp: Cmp::Ge | Cmp::Gt, .. } => false,
        Sense::PlayerLight { .. } => { let p = w.player.pos; roof(w, p, 3); true }
        Sense::Signal(sig) => ring(w, *sig),
        Sense::SelfProp { .. } => false,
        Sense::Burning => { if let Some(e) = w.ents.get_mut(boss) { e.flags |= Flag::Burning as u8; } true }
        Sense::Wet => { if let Some(e) = w.ents.get_mut(boss) { e.flags |= Flag::Wet as u8; } true }
        Sense::Dry => { let c = BlockPos::from_vec(at); for dx in -4..=4 { for dz in -4..=4 { for dy in -2..=2 { let q = c.offset(dx, dy, dz); if w.reg.bprops(w.block(q)).has(Prop::Fluid) { w.set_cell(q, Cell::AIR); } } } } if let Some(e) = w.ents.get_mut(boss) { e.flags &= !(Flag::Wet as u8); } true }
        Sense::Held { .. } => false,
        Sense::HeldKey { item, .. } => { let i = (0..9u8).find(|i| w.inv.get(*i).is_some_and(|s| s.thing.key == *item)); i.is_some_and(|i| slot(w, i)) }
        Sense::Unarmed { .. } => slot(w, 7),
        Sense::Still { .. } => true,
        Sense::HitBy(ToolClass::Mine) => slot(w, 2),
        Sense::HitBy(_) => false,
        Sense::Parried => { bosses::parried(w, boss); true }
        Sense::WallHit => { bosses::wall_hit(w, boss); true }
        Sense::OwnZone => { let now = w.tick; w.moves.zones.push(moves::Zone { at: at.into(), r: 2.0, until: now + 80, born: now.saturating_sub(40), dmg: 0, kind: DamageKind::Magic, status: moves::Status::None, by: boss, species: spec, color: 0, fx: Sym::NONE }); true }
        Sense::Braved => { bosses::braved(w, boss); true }
        Sense::Fed => { bosses::fed(w, boss); true }
        Sense::SignNear { .. } => { let Some(q) = near_floor(w, at, 2, 0) else { return false }; let id = w.reg.blocks.iter().position(|b| b.role == BlockRole::Sign).map(|i| w.reg.block_id(w.reg.blocks[i].key)); if let Some(id) = id { w.set_cell(q, Cell::new(id)); } w.signs.insert(q, "Here.".into()); true }
        Sense::Phase(_) => false,
        Sense::PlayerAbove { dy } => { let id = w.reg.block_id(sym!("stone")); let p = w.player.pos; let b = BlockPos::from_vec(Vec3::new(p.x, at.y + 0.1, p.z)); if w.player.pos.y < at.y + *dy as f32 + 0.5 { for i in 0..=*dy as i32 { let q = b.offset(0, i, 0); if w.get_cell(q).is_air() { w.set_cell(q, Cell::new(id)); } } let y = b.y as f32 + *dy as f32 + 1.0; w.player.pos = Vec3::new(b.x as f32 + 0.5, y, b.z as f32 + 0.5); w.player.prev = w.player.pos; w.player.air_peak = y; } true }
    }
}
/// Does the boss's own arena hold what this sense needs, so that a player who brought nothing can still do it?
pub fn arena_offers(reg: &Registry, def: &bosses::BossDef, s: &Sense) -> bool {
    let Some(d) = reg.structure(def.place_key()) else { return false };
    let has = |f: &dyn Fn(&BlockDef) -> bool| d.palette.iter().skip(1).any(|k| reg.block_ix.contains_key(k) && f(reg.block(reg.block_id(*k))));
    match s {
        Sense::ItemNear { prop, v, .. } => has(&|b| b.props.get(*prop) >= *v || b.drops.iter().any(|x| reg.props(x.item).get(*prop) >= *v)),
        Sense::BlockNear { block, .. } | Sense::Under { block } => has(&|b| b.key == *block),
        Sense::Light { cmp: Cmp::Ge | Cmp::Gt, .. } => has(&|b| b.key.as_str().contains("lamp") || b.props.get(Prop::Glow) >= 60 || b.tags.iter().any(|t| t.as_str() == "lever")),
        Sense::Light { .. } | Sense::PlayerLight { .. } => d.size.1 >= 4,
        Sense::Signal(sig) => match sig.as_str() { "bell_rung" => has(&|b| b.key.as_str().contains("bell")), "chime" => has(&|b| b.key.as_str().contains("chime") || b.key.as_str() == "keening_shard"), _ => false },
        Sense::Burning => has(&|b| b.props.get(Prop::Flammable) >= 40 || b.key.as_str() == "brazier"),
        Sense::Wet => has(&|b| b.key.as_str() == "water"), Sense::Dry => has(&|b| b.key.as_str().contains("grate")),
        Sense::WallHit => has(&|b| b.props.get(Prop::Solid) >= 50 && b.props.get(Prop::Hard) >= 20), Sense::OwnZone | Sense::Parried | Sense::Braved | Sense::Unarmed { .. } | Sense::Still { .. } => true,
        Sense::PlayerAbove { .. } => has(&|b| b.key.as_str().starts_with("kick_plate")),
        _ => false,
    }
}

/// Run one boss from its entrance to its end. `limit` in ticks.
pub fn run(key: Sym, difficulty: Difficulty, aim: Aim, skill: Skill, limit: u32) -> Option<Report> {
    let def = lib().boss(key)?;
    let (mut w, c) = stage(def, difficulty);
    let stand = bosses::stand_near(&w, c).unwrap_or(c + Vec3::Y * 0.5);
    let boss = spawn::spawn_creature(&mut w, def.species_key(), stand)?;
    if let Some(e) = w.ents.get_mut(boss) { e.persist = true; e.brain.food = 9000; }
    let peace_r = def.peace.when.iter().filter_map(|s| match s { Sense::Still { r } | Sense::Unarmed { r } | Sense::HeldKey { r, .. } => Some(*r as f32), _ => None }).fold(14.0f32, f32::min);
    let half = w.reg.structure(def.place_key()).map(|s| { let n = |v: u8| if v < 25 { 4.0 } else { v as f32 * 0.5 - 4.0 }; (n(s.size.0), n(s.size.2)) }).unwrap_or((20.0, 20.0));
    let start = spot(&w, c, if aim == Aim::Peace { (peace_r - 3.0).clamp(4.0, 11.0) } else { 12.0 }, half);
    let mut f = Fighter { skill, seen: FxHashMap::default(), cur: (Sym::NONE, 0), wrong: false, side: 1.0, stuck: 0, last: start, eat: false, hp_was: 0, plan_at: 0 };
    f.equip(&mut w);
    w.player.pos = start; w.player.prev = start; w.player.spawn = start; w.player.air_peak = start.y; w.player.vel = Vec3::ZERO;
    let mut r = Report { boss: key, ..Default::default() }; f.hp_was = w.player.hp;
    let mut cmds: Vec<Command> = Vec::new(); let salves0 = skill.salves;
    // a gentle one has to be struck before there is a fight at all
    for _ in 0..12 { w.step(&[]); }
    for t in 0..limit {
        cmds.clear(); r.ticks = t;
        let fight = w.moves.bosses.fight_of(boss).map(|i| w.moves.bosses.fights[i].clone());
        if let Some(x) = &fight { r.phase = r.phase.max(x.phase); r.tricks = r.tricks.max(x.tricks as u32); }
        if let Some(d) = w.moves.bosses.done.last().filter(|d| d.0 == key) {
            r.end = match d.1 { bosses::FELLED => End::Felled, SPARED => End::Spared, _ => End::Gone };
            // let the ending play
            if fight.as_ref().is_none_or(|x| x.stage == FightStage::Over && x.jobs.is_empty()) || t > limit { break; }
        }
        if w.player.dead { r.deaths += 1; if r.deaths >= 6 { r.end = End::GaveUp; break; } w.step(&[Command::Respawn]); let s = skill.salves; f.equip(&mut w); w.inv.slots[1].count = s; w.player.pos = start; w.player.prev = start; f.hp_was = w.player.hp; continue; }
        let over = r.end != End::TimeUp;
        match aim {
            Aim::Peace => {
                let (yaw, pitch) = yaw_to(w.player.eye_pos(), w.ents.get(boss).map(|e| e.center()).unwrap_or(c));
                cmds.push(Command::Move(MoveInput { yaw, pitch, crouch: true, ..Default::default() }));
                let hold = def.peace.when.iter().any(|s| matches!(s, Sense::HeldKey { .. }));
                if w.player.selected != 7 && !hold { cmds.push(Command::SelectSlot(7)); }
                if !over && t >= 60 && w.tick.is_multiple_of(10) { for s in &def.peace.when { if matches!(s, Sense::Braved) && !w.tick.is_multiple_of(100) { continue; } if matches!(s, Sense::Signal(_)) && !w.tick.is_multiple_of(40) { continue; } enact(&mut w, boss, s); } }
            }
            _ => {
                if !over { f.think(&mut w, boss, &mut cmds); }
                if aim == Aim::Trick && let Some(x) = &fight && x.stage == FightStage::Fight && w.tick >= x.trick_ready && w.tick > x.began + 160 && w.tick >= f.plan_at {
                    // it takes a while to lure it, light it or ring it
                    f.plan_at = w.tick + 60; for s in &def.trick.when { if enact(&mut w, boss, s) { break; } }
                }
                // down out of the high pan again, on the side where it is helpless
                if fight.as_ref().is_some_and(|x| w.tick < x.exposed_until) && let Some(e) = w.ents.get(boss) && w.player.pos.y > e.pos.y + 3.0 { let q = e.pos + Vec3::new(e.half_w + 1.5, 0.0, 0.0); if let Some(y) = floor_y(&w, q.x, q.z, e.pos.y) { w.player.pos = Vec3::new(q.x, y, q.z); w.player.prev = w.player.pos; w.player.air_peak = y; } }
                if w.player.selected == 2 && fight.as_ref().is_some_and(|x| w.tick < x.trick_ready) { cmds.push(Command::SelectSlot(0)); }
                // the first blow at something that would rather not
                if fight.as_ref().is_some_and(|x| x.struck_at == 0 && x.stage == FightStage::Fight && def.gentle) && hdist(w.player.pos, w.ents.get(boss).map(|e| e.pos).unwrap_or(c)) > 40.0 { r.end = End::GaveUp; break; }
            }
        }
        w.step(&cmds);
        #[cfg(test)] if t % 40 == 0 && std::env::var("TRACE").is_ok() && let Some(e) = w.ents.get(boss) { println!("{t:>5} you {:.1?} it {:.1?} {:?} hp {} cur {} {:?} you hp {} fight {:?}", w.player.pos, e.pos, e.brain.state, e.hp, w.moves.mover(boss).map(|m| m.cur).unwrap_or(Sym::NONE), w.moves.mover(boss).map(|m| m.stage), w.player.hp / 1000, w.moves.bosses.fights.first().map(|f| (f.stage, f.phase, f.calm))); }
        for ev in w.render.drain(..) { if let RenderEvent::Title { text, .. } = ev && r.titles.len() < 32 { r.titles.push(text); } }
        if let Some(m) = w.moves.mover(boss) && m.cur.is_some() && !r.used.contains(&m.cur) { r.used.push(m.cur); }
        let hp = w.player.hp; if hp < f.hp_was { let lost = ((f.hp_was - hp) / 1000) as u32; r.taken += lost; r.worst_hit = r.worst_hit.max(lost as u16); } f.hp_was = hp;
        if w.ents.get(boss).is_none_or(|e| e.brain.state == State::Dead) && w.moves.bosses.done.is_empty() { r.end = End::Gone; break; }
    }
    r.salves = (salves0 as u32).saturating_sub(w.inv.get(1).map(|s| s.count as u32).unwrap_or(0));
    r.landed = w.moves.stats.landed; r.dodged = w.moves.stats.dodged; r.staggers = w.moves.stats.staggers;
    Some(r)
}

#[cfg(test)] #[path = "bosses_tests.rs"] mod tests;
