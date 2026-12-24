//! The pocket world of the Proving Ground: a flat 96 m meadow with a small stage, a scripted visitor (the player
//! of that world) who touches, uses, strikes, eats, wears and casts through the ordinary commands, and a log of
//! everything that could be seen to happen. Nothing here is saved or shown; it lives for a few milliseconds.
use crate::{ops, world::World};
use glam::Vec3;
use std::sync::Arc;
use ws_types::*;
use ws_voxel::Column;

/// Top of the ground; things stand at `G + 1`.
pub const G: i32 = 63;
/// Middle of the stage.
pub const C: (i32, i32) = (16, 16);

/// What the visitor is doing to the thing right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stim { Made, Idle, Seen, Touch, Use, Hit, Strike, Eat, Wear, Cast, Wet, Burning, Charged, Company, Kill, Death, Break }
/// The moment an observation was made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ctx { pub stim: Stim, pub phase: Option<Phase>, pub night: bool, pub weather: WeatherKind }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Subject, You, Folk, Beast, Other, Nobody }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seen {
    Hurt { who: Role, kind: DamageKind, by: Role }, Healed { who: Role }, Died { who: Role }, Born { same: bool }, Flag { who: Role, flag: Flag, on: bool }, Prop { who: Role, prop: Prop, up: bool },
    Goal { who: Role, goal: GoalKind, at: Role }, Mood { who: Role, mood: Mood }, Jumped { who: Role }, Tossed { who: Role }, Shoved { who: Role, toward: bool }, Turned { who: Role }, Gone { who: Role },
    Exploded, Ignited, Cell { from: BlockId, to: BlockId }, CellFlag { flag: Flag, on: bool }, CellLevel { up: bool }, Fx(Sym), Sound(Sym), Weather(WeatherKind), Signal, Drop(Thing), Cast { clean: bool }, SpellShow,
}
#[derive(Clone, Copy, Debug)]
pub struct Obs { pub t: u32, pub ctx: Ctx, pub seen: Seen }

#[derive(Clone)]
struct Track { id: EntityId, role: Role, pos: Vec3, vel: Vec3, hp: u16, flags: u8, goal: GoalKind, target: EntityId, props: Props, species: Sym, mood: Mood, alive: bool }

pub struct Lab {
    pub w: World, pub log: Vec<Obs>, pub ctx: Ctx,
    /// The thing on trial and where it is: entity ids (creatures), cells (blocks), inventory slot (items).
    pub subject: Thing, pub subs: Vec<EntityId>, pub cells: Vec<BlockPos>, pub slot: u8,
    pub folk: EntityId, pub beast: EntityId,
    tracks: Vec<Track>, you: Track, you_hp: i32, you_food: i32,
    scan_lo: BlockPos, scan: Vec<Cell>, seen_ents: u32,
    /// Metres the subject covered on its own, ticks it spent off the ground, closest and farthest it got to the visitor.
    pub walked: f32, pub air: u32, pub ticks: u32,
    /// Refusals the world gave the visitor ("You cannot ..."), for diagnosis.
    pub denied: Vec<String>,
    /// Peaks of the rule engine while the trial ran.
    pub peak_evals: u32, pub peak_edits: u32,
    pub cmds: Vec<Command>,
    /// The animal that plays the enemy: a sheep, unless the thing is particular about whom it acts on.
    pub prey: Sym,
}

pub fn pocket_settings() -> WorldSettings {
    WorldSettings { seed: 0x9E0F, classic_valley: false, terrain: TerrainStyle::Flat, mode: GameMode::Survival, creature_pct: 0, villager_count: 0, director: DirectorKind::Silent, ai_enabled: false, powers: Powers::Given, seasons: false, weather: WeatherMode::Calm, difficulty: Difficulty::Fair,
        rules: RuleToggles { laws_enabled: false, disasters: false, magicians: false, hunger: false, ..Default::default() }, ..Default::default() }
}

/// A flat meadow, three columns a side, holding this world's definitions and its laws.
pub fn pocket(reg: &Arc<Registry>, laws: &[Law]) -> World {
    let mut w = World::fresh(pocket_settings(), &PlayerProfile::default());
    w.pocket = true;
    w.reg = Arc::new(Registry::clone(reg));
    let reg = w.reg.clone();
    let (stone, turf) = (Cell::new(reg.block_id(sym!("stone"))), Cell::new(reg.block_id(sym!("meadow_turf"))));
    let bi = reg.biome_ix.get(&sym!("home_valley")).copied().unwrap_or(0) as u8;
    for cz in -1..=1 { for cx in -1..=1 {
        let mut col = Column::from_fn(ColumnPos::new(cx, cz), |_, y, _| if y < G { stone } else if y == G { turf } else { Cell::AIR });
        col.biomes = Arc::new([bi; 1024]);
        w.provide(col);
    } }
    let p = Vec3::new(C.0 as f32 - 19.5, G as f32 + 1.0, C.1 as f32 - 19.5);
    w.player.pos = p; w.player.prev = p; w.player.spawn = p; w.player.populated = true; w.player.on_ground = true;
    for l in laws.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.scope == LawScope::World) { let mut l = l.clone(); l.id = LawId(0); l.expires = None; let _ = w.law.enact(l, 0); }
    ops::refresh_laws(&mut w, true);
    // clear weather that holds until the trial changes it, mid-morning
    w.time.weather = WeatherKind::Clear; w.time.weather_left = 40_000;
    { let t = w.time.day_len() / 8; crate::time::set_clock(&mut w, t); }
    w.render.clear();
    w
}

pub fn yaw_pitch(from: Vec3, to: Vec3) -> (f32, f32) { let d = (to - from).normalize_or_zero(); (d.x.atan2(-d.z), d.y.clamp(-1.0, 1.0).asin().clamp(-1.5, 1.5)) }
fn at(dx: i32, dy: i32, dz: i32) -> BlockPos { BlockPos::new(C.0 + dx, G + 1 + dy, C.1 + dz) }
fn feet(p: BlockPos) -> Vec3 { Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5) }

impl Lab {
    pub fn new(reg: &Arc<Registry>, laws: &[Law]) -> Lab {
        let w = pocket(reg, laws);
        let you = Track { id: EntityId::PLAYER, role: Role::You, pos: w.player.pos, vel: Vec3::ZERO, hp: 0, flags: 0, goal: GoalKind::Idle, target: EntityId::NONE, props: w.player.eff, species: Sym::NONE, mood: Mood::Content, alive: true };
        let ctx = Ctx { stim: Stim::Made, phase: None, night: false, weather: WeatherKind::Clear };
        let (hp, food) = (w.player.hp, w.player.food);
        let mut l = Lab { w, log: Vec::new(), ctx, subject: Thing::default(), subs: vec![], cells: vec![], slot: 0, folk: EntityId::NONE, beast: EntityId::NONE, tracks: vec![], you, you_hp: hp, you_food: food, scan_lo: at(-9, -3, -9), scan: Vec::new(), seen_ents: 0, walked: 0.0, air: 0, ticks: 0, denied: vec![], peak_evals: 0, peak_edits: 0, cmds: vec![], prey: sym!("woolback") };
        l.w.step(&[]);
        l.rescan(false);
        l
    }
    pub fn key(&self, k: &str) -> BlockId { self.w.reg.block_id(Sym::new(k)) }
    pub fn set(&mut self, p: BlockPos, k: &str) { let b = self.key(k); if !b.is_air() || k == "air" { self.w.set_cell(p, Cell::new(b)); } }
    /// Register a creation the way the real world would (validated), so the trial sees what play would see.
    pub fn register(&mut self, c: &Creation) -> Option<Thing> {
        let t = ops::register(&mut self.w, c.clone(), Origin::Player { parents: vec![], words: String::new() })?;
        ops::refresh_laws(&mut self.w, false);
        Some(t)
    }
    /// What grows, burns, melts, freezes and can be eaten, within reach of a thing at the middle.
    pub fn dress_stage(&mut self) {
        for (dx, dz) in [(3, -1), (3, 0), (3, 1)] { self.set(at(dx, -1, dz), "water"); }
        self.set(at(-3, 0, -1), "ice"); self.set(at(-3, 0, 1), "paleleaf_log"); self.set(at(-3, 0, 2), "plank"); self.set(at(-2, 0, -3), "snow");
        self.set(at(3, 0, -3), "sand"); self.set(at(4, 0, -3), "loam");
        for (dx, dz) in [(1, 2), (-1, 2), (2, -2), (-2, 2), (-1, -2), (1, -1), (-1, 1)] { self.set(at(dx, 0, dz), "tall_grass"); }
        for dx in -1..=1 { self.set(at(dx, -1, 4), "tilled_soil"); self.set(at(dx, 0, 4), "hullgrain_crop"); }
        self.set(at(2, 0, 3), "daisy"); self.set(at(-2, 0, -2), "mushroom");
    }
    /// A creature subject at the middle (in the pond when it is a swimmer).
    pub fn place_creature(&mut self, key: Sym, n: usize) -> bool {
        self.subject = Thing::creature(key);
        let swims = self.w.reg.species(key).is_some_and(|d| d.habitat.in_water || d.body.plan == BodyPlan::Fish);
        if swims { for dx in -2..=2 { for dz in -2..=2 { self.set(at(dx, -1, dz), "water"); self.set(at(dx, -2, dz), "water"); } } }
        for i in 0..n { let p = feet(at(i as i32 % 2, if swims { -1 } else { 0 }, i as i32 / 2)); if let Some(id) = crate::spawn::spawn_creature(&mut self.w, key, p) { if let Some(e) = self.w.ents.get_mut(id) { e.persist = true; } self.subs.push(id); self.watch(id, Role::Subject); } }
        !self.subs.is_empty()
    }
    /// A patch of a block subject on the ground at the middle (in a pit when it flows).
    pub fn place_block(&mut self, key: Sym, r: i32) -> bool {
        self.subject = Thing::block(key);
        let id = self.w.reg.block_id(key); if id.is_air() { return false; }
        let fluid = self.w.reg.bprops(id).get(Prop::Fluid) > 0 && self.w.reg.bprops(id).get(Prop::Solid) < 50;
        for dx in -r..=r { for dz in -r..=r { let p = at(dx, if fluid { -1 } else { 0 }, dz); self.w.set_cell(p, Cell::new(id)); self.cells.push(p); } }
        true
    }
    /// An item subject in the visitor's hand.
    pub fn hold(&mut self, t: Thing, count: u16) -> bool {
        self.subject = t;
        let st = ItemStack::new(t, count.max(1));
        self.w.inv.slots[0] = st; self.w.inv.touch(); self.w.player.selected = 0; self.slot = 0;
        true
    }
    pub fn watch(&mut self, id: EntityId, role: Role) { if let Some(e) = self.w.ents.get(id) { self.tracks.push(Track { id, role, pos: e.pos, vel: e.vel, hp: e.hp, flags: e.flags, goal: e.goal, target: e.target, props: e.props, species: e.species, mood: e.mood, alive: true }); } }
    pub fn role(&self, id: EntityId) -> Role { if id == EntityId::PLAYER { Role::You } else if id.is_none() { Role::Nobody } else { self.tracks.iter().find(|t| t.id == id).map(|t| t.role).unwrap_or(Role::Other) } }
    pub fn sub(&self) -> Option<&crate::world::Entity> { self.subs.iter().find_map(|id| self.w.ents.get(*id).filter(|e| e.alive)) }
    pub fn sub_pos(&self) -> Vec3 { self.sub().map(|e| e.pos).or_else(|| self.cells.first().map(|c| feet(*c))).unwrap_or_else(|| feet(at(0, 0, 0))) }
    /// Cast the enemy to suit the rules ("burns monsters", "scares wolves").
    pub fn cast_prey(&mut self, c: &Creation) {
        let reg = self.w.reg.clone(); let fits = |s: &Sel, d: &SpeciesDef| s.matches(Kinds::CREATURE, d.key, &d.tags, &reg.props(Thing::creature(d.key)));
        let picky = ws_create::make::rules(c).iter().flat_map(|r| r.conds.iter().filter_map(|x| if let Cond::Is { who: Who::Target | Who::Other, sel } = &x.c && !x.not { Some(sel.clone()) } else { None }).chain(match &r.on { Trigger::Strikes { what: s } | Trigger::Sees { what: s } | Trigger::Touched { by: s } => Some(s.clone()), _ => None }))
            .find(|s| s.kinds.0 & Kinds::CREATURE.0 != 0 && (s.id.is_some() || s.tag.is_some() || !s.need.is_empty()) && reg.species(self.prey).is_some_and(|d| !fits(s, d)));
        if let Some(s) = picky && let Some(d) = reg.species.iter().filter(|d| d.origin == Origin::Core && d.body.plan == BodyPlan::Quadruped && d.props.get(Prop::Size) <= 45 && fits(&s, d)).min_by_key(|d| (d.hp, d.key)) { self.prey = d.key; }
    }
    /// A grazer to be the "enemy", the "animal", the one struck.
    pub fn bring_beast(&mut self, d: (i32, i32)) -> EntityId {
        if !self.beast.is_none() && self.w.ents.get(self.beast).is_some_and(|e| e.alive) { return self.beast; }
        let p = feet(at(d.0, 0, d.1));
        if let Some(id) = crate::spawn::spawn_creature(&mut self.w, self.prey, p) { if let Some(e) = self.w.ents.get_mut(id) { e.persist = true; } self.beast = id; self.watch(id, Role::Beast); }
        self.beast
    }
    pub fn bring_folk(&mut self, d: (i32, i32)) -> EntityId {
        if !self.folk.is_none() { return self.folk; }
        let home = at(d.0, 0, d.1);
        let v = ws_mind::MindState::invent(self.w.seed, 0, home);
        if let Some(id) = ops::spawn_villager(&mut self.w, &v) { self.folk = id; self.watch(id, Role::Folk); }
        self.folk
    }

    // ------------------------------------------------------------ the visitor
    pub fn park(&mut self) { self.stand(Vec3::new(C.0 as f32 - 19.5, G as f32 + 1.0, C.1 as f32 - 19.5), None); }
    /// Put the visitor somewhere, looking at something.
    pub fn stand(&mut self, p: Vec3, look: Option<Vec3>) {
        let pl = &mut self.w.player; pl.pos = p; pl.prev = p; pl.vel = Vec3::ZERO; pl.air_peak = p.y;
        if let Some(t) = look { let (yaw, pitch) = yaw_pitch(p + Vec3::new(0.0, pl.eye, 0.0), t); pl.yaw = yaw; pl.pitch = pitch; pl.input.yaw = yaw; pl.input.pitch = pitch; }
        self.you.pos = p; self.you.vel = Vec3::ZERO;
    }
    /// Each part of a trial stands for a visit of its own: the budgets a place has are full again.
    pub fn rest(&mut self) { let e = &mut self.w.rules.0; for s in e.secs.iter_mut() { s.rule_acc = u32::MAX / 4; s.nat_acc = u32::MAX / 4; } e.sv.buckets.clear(); }
    /// Stand a little way off the subject, looking at it.
    pub fn face(&mut self, dist: f32) {
        let s = self.sub_pos(); let h = self.sub().map(|e| e.height * 0.5).unwrap_or(0.5);
        // beside it, at the height of a flyer when it is in the air
        let mut p = s + Vec3::new(dist, 0.0, 0.0); p.y = ((G + 1) as f32).max(s.y + h - 1.3);
        if self.sub().is_some_and(|e| e.in_water) { p = s + Vec3::new(0.05, 1.2, 0.0); }
        if self.sub().is_none() && !self.cells.is_empty() { p.x = (C.0 as f32) + 0.5 + dist.max(2.6); }
        self.stand(p, Some(s + Vec3::new(0.0, h, 0.0)));
    }
    /// Everyone but the thing itself has had a bad day: then healing shows.
    pub fn wound(&mut self) {
        let p = &mut self.w.player; p.hp = p.hp_max * 6 / 10; self.you_hp = p.hp;
        for t in self.tracks.iter_mut().filter(|t| t.alive && matches!(t.role, Role::Folk | Role::Beast)) { if let Some(e) = self.w.ents.get_mut(t.id) && e.brain.state != crate::entity::State::Dead { e.hp = (e.hp_max * 6 / 10).max(1); t.hp = e.hp; } }
    }
    /// A creature that fell on the way is stood up again, so that one early death does not end the trial.
    pub fn revive(&mut self) {
        if self.subject.kind != ThingKind::Creature || self.sub().is_some_and(|e| e.brain.state != crate::entity::State::Dead) { return; }
        for t in self.tracks.iter_mut().filter(|t| t.role == Role::Subject) { t.alive = false; }
        self.subs.clear(); let key = self.subject.key; self.place_creature(key, 1);
    }
    /// Rank, sway and a steady hand for the next cast.
    pub fn master(&mut self) { let mut m = std::mem::take(&mut self.w.magic); m.master(&self.w, EntityId::PLAYER); self.w.magic = m; self.w.player.spell_cd = 0; }
    fn look_cmd(&self) -> Command { let p = &self.w.player; Command::Move(MoveInput { yaw: p.yaw, pitch: p.pitch, ..Default::default() }) }
    pub fn heal_you(&mut self) { let p = &mut self.w.player; if p.dead { crate::player::respawn(&mut self.w); } let p = &mut self.w.player; p.hp = p.hp_max; p.poison = 0; p.flags = 0; p.stamina = crate::player::FULL; self.you_hp = self.w.player.hp; }

    // ------------------------------------------------------------ time
    pub fn run(&mut self, n: u32) { for _ in 0..n { self.tick(); } }
    pub fn tick(&mut self) {
        let mut cmds = std::mem::take(&mut self.cmds);
        cmds.insert(0, self.look_cmd());
        self.w.step(&cmds);
        cmds.clear(); self.cmds = cmds;
        self.ticks += 1;
        self.observe();
    }
    /// One command, then a tick.
    pub fn act(&mut self, c: Command) { self.cmds.push(c); self.tick(); }
    /// Jump the clock to just before a mark of the day and run through it.
    pub fn pass(&mut self, ph: Phase, after: u32) {
        let pm = match ph { Phase::Dawn => 0u64, Phase::Day => 50, Phase::Noon => 250, Phase::Dusk => 500, Phase::Night => 550, Phase::Moonrise => 580, Phase::Midnight => 750 };
        let len = self.w.time.day_len() as u64; let half = self.w.time.day_half as u64; let nh = self.w.time.night_half as u64;
        let clock = if pm < 500 { pm * half / 500 } else { half + (pm - 500) * nh / 500 };
        crate::time::set_clock(&mut self.w, ((clock + len - 3) % len) as u32);
        self.gather();
        self.ctx.phase = Some(ph); self.ctx.night = matches!(ph, Phase::Night | Phase::Moonrise | Phase::Midnight);
        self.run(6 + after);
    }
    pub fn morning(&mut self) { let c = self.w.time.day_len() / 8; crate::time::set_clock(&mut self.w, c); self.ctx.phase = None; self.ctx.night = false; self.run(2); }
    /// Whoever is about stands within a few steps of the thing: what it does to those near it needs somebody near.
    pub fn gather(&mut self) {
        // a creature that wandered off the stage is brought back to where it can be seen
        if let Some(id) = self.subs.first().copied() && let Some(e) = self.w.ents.get_mut(id) && (e.pos.x - C.0 as f32).hypot(e.pos.z - C.1 as f32) > 6.0 { let p = Vec3::new(C.0 as f32 + 0.5, e.pos.y.clamp((G + 1) as f32, (G + 4) as f32), C.1 as f32 + 0.5); e.pos = p; e.prev = p; if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) { t.pos = p; } }
        let s = self.sub_pos(); for (id, d) in [(self.folk, Vec3::new(2.0, 0.0, 1.0)), (self.beast, Vec3::new(-2.0, 0.0, 1.0))] { if let Some(e) = self.w.ents.get_mut(id) && e.pos.distance(s) > 4.0 { let mut p = s + d; p.y = p.y.max((G + 1) as f32); e.pos = p; e.prev = p; if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) { t.pos = p; } } } }
    pub fn weather(&mut self, k: WeatherKind, ticks: u32) { self.gather(); crate::time::set_weather(&mut self.w, k, 4000); self.ctx.weather = k; self.run(ticks); }

    // ------------------------------------------------------------ watching
    fn note(&mut self, seen: Seen) { if self.log.len() < 4000 { self.log.push(Obs { t: self.ticks, ctx: self.ctx, seen }); } }
    fn near_stage(&self, p: Vec3) -> bool { (p.x - C.0 as f32).abs() < 14.0 && (p.z - C.1 as f32).abs() < 14.0 }
    fn rescan(&mut self, log: bool) {
        let lo = self.scan_lo; let mut i = 0; let fresh = self.scan.is_empty();
        if fresh { self.scan.resize(19 * 12 * 19, Cell::AIR); }
        let mut found: Vec<Seen> = Vec::new();
        for y in 0..12 { for z in 0..19 { for x in 0..19 {
            let c = self.w.get_cell(lo.offset(x, y, z)); let old = self.scan[i];
            if c != old && log && !fresh {
                if c.block() != old.block() { found.push(Seen::Cell { from: old.block(), to: c.block() }); }
                else { for f in [Flag::Burning, Flag::Wet, Flag::Charged] { if c.has(f) != old.has(f) { found.push(Seen::CellFlag { flag: f, on: c.has(f) }); } } if c.level() != old.level() && !self.w.reg.bprops(c.block()).has(Prop::Fluid) { found.push(Seen::CellLevel { up: c.level() > old.level() }); } }
            }
            self.scan[i] = c; i += 1;
        } } }
        found.truncate(64);
        for s in found { self.note(s); }
    }
    fn observe(&mut self) {
        // facts of this tick
        let from = self.w.carry.min(self.w.events.len());
        let evs: Vec<Event> = self.w.events[from..].to_vec();
        for e in evs {
            let near = self.near_stage(e.pos.center());
            match e.kind {
                EventKind::Exploded { .. } if near => self.note(Seen::Exploded), EventKind::Ignited { .. } if near => self.note(Seen::Ignited),
                EventKind::Hurt { who, kind, .. } => { let (who, by) = (self.role(who), self.role(e.actor)); self.note(Seen::Hurt { who, kind, by }); }
                EventKind::Killed { who, .. } => { let who = self.role(who); self.note(Seen::Died { who }); }
                EventKind::PlayerDied { kind } => { self.note(Seen::Hurt { who: Role::You, kind, by: self.role(e.actor) }); self.note(Seen::Died { who: Role::You }); }
                EventKind::Born { species, who } => { let same = self.subject.kind == ThingKind::Creature && species == self.subject.key; if !self.subs.contains(&who) || self.ticks > 2 { self.note(Seen::Born { same }); } }
                EventKind::WeatherStarted(k) => self.note(Seen::Weather(k)), EventKind::SignalFired { .. } if near => self.note(Seen::Signal),
                EventKind::Recorded { kind } if near => { let s = kind.as_str(); if let Some(rest) = s.strip_prefix("feel:") { let mood = match rest.split(':').next().unwrap_or("") { "joy" => Mood::Joy, "anger" => Mood::Anger, "fear" => Mood::Fear, "sorrow" => Mood::Sorrow, "awe" => Mood::Awe, "disgust" => Mood::Disgust, "curiosity" => Mood::Curiosity, _ => Mood::Content }; let who = self.role(e.actor); self.note(Seen::Mood { who, mood }); } }
                EventKind::Cast { clean, .. } => self.note(Seen::Cast { clean }), EventKind::Miscast { .. } => self.note(Seen::Cast { clean: false }),
                _ => {}
            }
        }
        // what a watcher would see and hear
        let rend = std::mem::take(&mut self.w.render);
        for r in &rend {
            match r {
                RenderEvent::Fx { at, fx, .. } if self.near_stage(*at) => self.note(Seen::Fx(*fx)), RenderEvent::Sound { at, sound, .. } if self.near_stage(*at) && !sound.as_str().starts_with("step_") => self.note(Seen::Sound(*sound)),
                RenderEvent::Spell { stage: SpellStage::Impact | SpellStage::Release, .. } => self.note(Seen::SpellShow),
                RenderEvent::Toast { title, text, .. } => if self.denied.len() < 8 { self.denied.push(format!("{title}: {text}")) },
                _ => {}
            }
        }
        if self.w.player.hint_until > self.w.tick && self.denied.len() < 8 && !self.w.player.hint.is_empty() && self.denied.last() != Some(&self.w.player.hint) { self.denied.push(self.w.player.hint.clone()); }
        let st = self.w.rules.stats(); self.peak_evals = self.peak_evals.max(st.evals); self.peak_edits = self.peak_edits.max(st.edits);
        // bodies
        let mut tracks = std::mem::take(&mut self.tracks);
        let you_pos = self.w.player.pos;
        for t in tracks.iter_mut() {
            if !t.alive { continue; }
            let Some(e) = self.w.ents.get(t.id).filter(|e| e.alive).cloned() else { t.alive = false; self.note(Seen::Gone { who: t.role }); continue };
            let role = t.role;
            if e.species != t.species { self.note(Seen::Turned { who: role }); t.species = e.species; }
            for f in [Flag::Burning, Flag::Wet, Flag::Charged, Flag::Hexed] { let (a, b) = (t.flags & f as u8 != 0, e.flags & f as u8 != 0); if a != b { self.note(Seen::Flag { who: role, flag: f, on: b }); } }
            if e.props != t.props { for &p in Prop::ALL { let (a, b) = (t.props.get(p), e.props.get(p)); if a != b { self.note(Seen::Prop { who: role, prop: p, up: b > a }); } } }
            if e.hp > t.hp + 1 { self.note(Seen::Healed { who: role }); }
            if e.goal != t.goal || (e.target != t.target && e.goal != GoalKind::Idle) { let at = self.role(e.target); self.note(Seen::Goal { who: role, goal: e.goal, at }); }
            if e.mood != t.mood && e.mood != Mood::Content { self.note(Seen::Mood { who: role, mood: e.mood }); }
            let d = e.pos - t.pos; let flat = Vec3::new(d.x, 0.0, d.z).length();
            if d.length() > 1.6 { self.note(Seen::Jumped { who: role }); }
            else {
                let still = role != Role::Subject && matches!(e.goal, GoalKind::Idle | GoalKind::Graze | GoalKind::Sleep);
                if e.vel.y - t.vel.y > if still { 1.8 } else { 3.5 } { self.note(Seen::Tossed { who: role }); }
                let dv = Vec3::new(e.vel.x - t.vel.x, 0.0, e.vel.z - t.vel.z);
                if dv.length() > if still { 1.0 } else { 4.0 } { let s = self.subs.first().and_then(|id| self.w.ents.get(*id)).map(|s| s.pos).or_else(|| self.cells.first().map(|c| feet(*c))).unwrap_or(you_pos); let toward = dv.dot(s - e.pos) > 0.0; self.note(Seen::Shoved { who: role, toward }); }
                if role == Role::Subject && self.subs.first() == Some(&t.id) { self.walked += flat; if !e.on_ground && !e.in_water && e.pos.y > (G + 1) as f32 + 0.9 { self.air += 1; } }
            }
            t.pos = e.pos; t.vel = e.vel; t.hp = e.hp; t.flags = e.flags; t.goal = e.goal; t.target = e.target; t.props = e.props; t.mood = e.mood;
        }
        self.tracks = tracks;
        // the visitor
        let (hp, food, eff, flags, vel, pos) = { let p = &self.w.player; (p.hp, p.food, p.eff, p.flags, p.vel, p.pos) };
        if hp > self.you_hp + 1000 { self.note(Seen::Healed { who: Role::You }); }
        if food > self.you_food { self.note(Seen::Healed { who: Role::You }); }
        self.you_hp = hp; self.you_food = food;
        if eff != self.you.props { for &p in Prop::ALL { let (a, b) = (self.you.props.get(p), eff.get(p)); if a != b { self.note(Seen::Prop { who: Role::You, prop: p, up: b > a }); } } self.you.props = eff; }
        for f in [Flag::Burning, Flag::Wet, Flag::Charged, Flag::Hexed] { let (a, b) = (self.you.flags & f as u8 != 0, flags & f as u8 != 0); if a != b { self.note(Seen::Flag { who: Role::You, flag: f, on: b }); } }
        self.you.flags = flags;
        if (pos - self.you.pos).length() > 1.6 { self.note(Seen::Jumped { who: Role::You }); } else { if vel.y - self.you.vel.y > 1.5 && vel.y > 0.5 { self.note(Seen::Tossed { who: Role::You }); } let dv = Vec3::new(vel.x - self.you.vel.x, 0.0, vel.z - self.you.vel.z); if dv.length() > 0.9 { let toward = dv.dot(self.sub_pos() - pos) > 0.0; self.note(Seen::Shoved { who: Role::You, toward }); } }
        self.you.pos = pos; self.you.vel = vel;
        // things that appeared
        let next = self.w.ents.next_id;
        if self.seen_ents == 0 { self.seen_ents = next; }
        if next > self.seen_ents {
            let fresh: Vec<(EntKind, Thing, Vec3)> = self.w.ents.list.iter().filter(|e| e.alive && e.id.0 >= self.seen_ents && !self.tracks.iter().any(|t| t.id == e.id)).map(|e| (e.kind, if e.kind == EntKind::Creature { Thing::creature(e.species) } else { e.stack.thing }, e.pos)).collect();
            for (kind, thing, p) in fresh { if kind == EntKind::Item && self.near_stage(p) { self.note(Seen::Drop(thing)); } else if kind == EntKind::Creature { let same = thing == self.subject; self.note(Seen::Born { same }); } }
            self.seen_ents = next;
        }
        if self.ticks.is_multiple_of(4) { self.rescan(true); }
        let wk = self.w.time.weather; if wk != self.ctx.weather && !self.log.iter().rev().take(40).any(|o| o.seen == Seen::Weather(wk)) { self.note(Seen::Weather(wk)); }
    }
    /// Look at the watched box right now (counts are taken from the last look).
    pub fn rescan_now(&mut self) { self.rescan(true); }
    /// Blocks of one kind in the watched box.
    pub fn count_block(&self, b: BlockId) -> u32 { self.scan.iter().filter(|c| c.block() == b).count() as u32 }
    pub fn count_species(&self, key: Sym) -> u32 { self.w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.species == key && e.brain.state != crate::entity::State::Dead).count() as u32 }
}
