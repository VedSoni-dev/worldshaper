//! OWNER: moves agent. Data-driven moves for every creature: what a move is, who has which, when one is chosen,
//! what it does to whoever stands in it, poise and stagger, habits, elites, lingering zones and shockwaves.
//! The per-kind execution is in moves_run.rs, the player's side in moves_player.rs, giants in bosses.rs,
//! the Nemesis in nemesis.rs. Notes for other agents: docs/build/moves.md.
use crate::{bosses::{self, BossState}, combat::Blow, entity::{self, bit, dir_of, hdist, Kind, Pl, State, Tgt}, moves_player::{self, Fighter, WeaponString}, nemesis::{self, NemesisState}, physics, rules::{self, Fire, Host}, world::{Entity, World}};
use arrayvec::ArrayVec;
use glam::Vec3;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ws_types::*;

// ---------------------------------------------------------------- data

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum MoveKind { #[default] Charge, Slam, Sweep, Leap, Beam, Volley, Burrow, Summon, Grab, Roar, Spin, Trail, Shockwave, Blink, Shield, Enrage }
impl MoveKind {
    pub const ALL: [MoveKind; 16] = [MoveKind::Charge, MoveKind::Slam, MoveKind::Sweep, MoveKind::Leap, MoveKind::Beam, MoveKind::Volley, MoveKind::Burrow, MoveKind::Summon, MoveKind::Grab, MoveKind::Roar, MoveKind::Spin, MoveKind::Trail, MoveKind::Shockwave, MoveKind::Blink, MoveKind::Shield, MoveKind::Enrage];
    pub const fn name(self) -> &'static str { match self { MoveKind::Charge => "charge", MoveKind::Slam => "slam", MoveKind::Sweep => "sweep", MoveKind::Leap => "leap", MoveKind::Beam => "beam", MoveKind::Volley => "volley", MoveKind::Burrow => "burrow", MoveKind::Summon => "summon", MoveKind::Grab => "grab", MoveKind::Roar => "roar", MoveKind::Spin => "spin", MoveKind::Trail => "trail", MoveKind::Shockwave => "shockwave", MoveKind::Blink => "blink", MoveKind::Shield => "shield", MoveKind::Enrage => "enrage" } }
    /// The key a `RenderEvent::Telegraph` carries in `mv`: the renderer picks the ground shape from it.
    pub fn sym(self) -> Sym { Sym::new(self.name()) }
    pub fn from_sym(s: Sym) -> Option<MoveKind> { MoveKind::ALL.into_iter().find(|k| k.name() == s.as_str()) }
}
/// What a hit leaves on its victim.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Status { #[default] None, Slow, Chill, Burn, Poison, Fear, Lift, Hex, Daze, /** armour gives way for a while */ Sunder }
/// What a move does to the ground, always within the budgets of `may_edit`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Terrain { #[default] None, /** breaks soft blocks where it lands */ Crack, /** sets what burns alight */ Scorch, /** freezes fluid */ Freeze, /** leaves `what` blocks behind for a while */ Raise }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum When { #[default] Fight, Flee, Both }
/// One quirk of character per species. Each is a few knobs of the chooser, nothing is keyed to a species.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Habit {
    /** closes in and stays in */ #[default] Brawler, /** strafes round its prey before the first move */ Circler, /** its opening move hits half again as hard */ Ambusher,
    /** backs off after every move */ Skirmisher, /** calls its kind to the fight */ PackCaller, /** runs when badly hurt, comes back */ Coward,
    /** the first rush stops short */ Bluffer, /** warns before it fights */ Territorial, /** never chases far from home */ Sentinel,
    /** keeps its distance and prefers what reaches */ Kiter, /** faster the more it bleeds */ Berserker, /** covers up when struck */ Turtle,
    /** climbs away between passes */ Diver, /** when one starts, all start */ Stampeder, /** rages when one of its kind dies near it */ Avenger,
    /** is somewhere else when struck */ Trickster, /** bolts at the first blow, never straight */ Skittish, /** scatters, then gathers again */ Schooler,
    /** cannot move while you look at it, and is closer when you look away */ Unwatched,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoveDef {
    pub key: Sym, pub name: String, pub kind: MoveKind,
    /// Ticks: the tell shown before it lands, how long it is live, the rest afterwards (the punish window), and
    /// how long before the same move may come again.
    pub tell: u16, pub act: u16, pub rest: u16, pub cd: u16,
    /// Metres between the two bodies at which it may be chosen.
    pub near: f32, pub far: f32,
    /// Damage as a percentage of the creature's own blow (0 = harmless) and what kind (None = tooth or fist).
    pub dmg: u16, pub hurt: Option<DamageKind>,
    /// Radius or half width, length or travel, arc in degrees, speed factor, how many (shots, waves, summons).
    pub r: f32, pub len: f32, pub arc: u16, pub speed: f32, pub count: u8,
    /// 0..=100 knock-back.
    pub push: u8,
    /// Species to summon or block to leave (NONE = its own kind / nothing).
    pub what: Sym,
    pub terrain: Terrain, pub status: Status, pub when: When,
    /// Chance weight, and "only below this percentage of health".
    pub weight: u8, pub hp_below: u8,
    /// Low to the ground: whoever is in the air is missed. A move that cannot be staggered out of.
    pub low: bool, pub unstoppable: bool,
    /// Shield: percentage of damage turned. Enrage: percentage of extra speed and bite.
    pub amount: u8,
    pub color: u32, pub sound: Sym, pub fx: Sym,
    /// A creature nobody wrote moves for gets this one when it has all of these properties.
    pub needs: Vec<(Prop, u8)>,
}
impl Default for MoveDef {
    fn default() -> Self { MoveDef { key: Sym::NONE, name: String::new(), kind: MoveKind::Charge, tell: 12, act: 6, rest: 24, cd: 160, near: 0.0, far: 5.0, dmg: 100, hurt: None, r: 2.0, len: 0.0, arc: 120, speed: 1.0, count: 1, push: 40, what: Sym::NONE,
        terrain: Terrain::None, status: Status::None, when: When::Fight, weight: 10, hp_below: 100, low: false, unstoppable: false, amount: 50, color: 0, sound: Sym::NONE, fx: Sym::NONE, needs: Vec::new() } }
}
impl MoveDef {
    pub fn damage_kind(&self, sharp: u8) -> DamageKind { self.hurt.unwrap_or(if sharp >= 15 { DamageKind::Pierce } else { DamageKind::Blunt }) }
    pub fn tint(&self) -> u32 { if self.color != 0 { self.color } else { kind_color(self.hurt.unwrap_or(DamageKind::Blunt)) } }
}
/// Ink colours of the telegraphs: one per kind of harm.
pub fn kind_color(k: DamageKind) -> u32 { match k { DamageKind::Fire => 0xE0692B, DamageKind::Cold => 0x7FB7D9, DamageKind::Shock => 0xE9D66B, DamageKind::Poison => 0x7FA04A, DamageKind::Magic => 0x8E6BD1, _ => 0x8C2A1E } }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpeciesMoves { pub species: Sym, pub moves: Vec<Sym>, pub habit: Habit }

/// A rare, stronger individual with a twist you can see from across a field.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EliteDef {
    pub key: Sym, /** "Ashen": written before the species name */ pub title: String, pub line: String,
    pub tint: u32, pub glow: u8, /** added to Size */ pub size: u8, /** percent */ pub tough: u16, pub bite: u16,
    pub adds: Vec<Sym>, pub aura: Sym, pub color: u32, pub needs: Vec<(Prop, u8)>, pub weight: u8,
}
impl Default for EliteDef { fn default() -> Self { EliteDef { key: Sym::NONE, title: String::new(), line: String::new(), tint: 0, glow: 0, size: 8, tough: 200, bite: 130, adds: Vec::new(), aura: Sym::NONE, color: 0, needs: Vec::new(), weight: 10 } } }

/// One record of content/moves/*.ron.
#[derive(Clone, Debug, Deserialize)]
pub enum Record { Move(MoveDef), Species(SpeciesMoves), Elite(EliteDef), Weapon(WeaponString) }

pub struct Library {
    pub moves: Vec<MoveDef>, ix: FxHashMap<Sym, u16>, species: FxHashMap<Sym, u16>, pub species_list: Vec<SpeciesMoves>,
    pub elites: Vec<EliteDef>, pub strings: Vec<WeaponString>, pub bosses: Vec<bosses::BossDef>, boss_ix: FxHashMap<Sym, u16>, boss_species: FxHashMap<Sym, u16>,
    generic: Vec<u16>, pub errors: Vec<String>,
}
impl Library {
    #[inline] pub fn get(&self, k: Sym) -> Option<&MoveDef> { self.ix.get(&k).map(|i| &self.moves[*i as usize]) }
    pub fn of_species(&self, s: Sym) -> Option<&SpeciesMoves> { self.species.get(&s).map(|i| &self.species_list[*i as usize]) }
    pub fn boss(&self, key: Sym) -> Option<&bosses::BossDef> { self.boss_ix.get(&key).map(|i| &self.bosses[*i as usize]) }
    pub fn boss_of(&self, species: Sym) -> Option<&bosses::BossDef> { self.boss_species.get(&species).map(|i| &self.bosses[*i as usize]) }
    pub fn elite(&self, key: Sym) -> Option<&EliteDef> { self.elites.iter().find(|e| e.key == key) }
}
/// Everything in content/moves and content/bosses, read once.
pub fn lib() -> &'static Library { static L: OnceLock<Library> = OnceLock::new(); L.get_or_init(load) }

fn load() -> Library {
    let mut e = Vec::new();
    let mut l = Library { moves: Vec::new(), ix: FxHashMap::default(), species: FxHashMap::default(), species_list: Vec::new(), elites: Vec::new(), strings: Vec::new(), bosses: Vec::new(), boss_ix: FxHashMap::default(), boss_species: FxHashMap::default(), generic: Vec::new(), errors: Vec::new() };
    for r in ws_content::load_folder::<Record>("moves", &mut e) {
        match r {
            Record::Move(mut d) => {
                if d.key.is_none() || l.ix.contains_key(&d.key) { e.push(format!("moves: missing or duplicate move {:?}", d.key)); continue; }
                d.tell = d.tell.clamp(4, 60); d.act = d.act.clamp(1, 200); d.rest = d.rest.min(200); d.r = fin(d.r, 0.2, 12.0); d.len = fin(d.len, 0.0, 32.0); d.speed = fin(d.speed, 0.2, 4.0); d.near = fin(d.near, 0.0, 40.0); d.far = fin(d.far, 0.5, 48.0).max(d.near + 0.5); d.count = d.count.clamp(1, 8); d.arc = d.arc.clamp(20, 360); d.amount = d.amount.min(90);
                if d.name.is_empty() { d.name = d.key.as_str().replace('_', " "); }
                if !d.needs.is_empty() { l.generic.push(l.moves.len() as u16); }
                l.ix.insert(d.key, l.moves.len() as u16); l.moves.push(d);
            }
            Record::Species(s) => { if s.species.is_none() || l.species.contains_key(&s.species) { e.push(format!("moves: missing or duplicate species {:?}", s.species)); continue; } l.species.insert(s.species, l.species_list.len() as u16); l.species_list.push(s); }
            Record::Elite(d) => l.elites.push(d),
            Record::Weapon(d) => l.strings.push(d),
        }
    }
    for s in &l.species_list { for m in &s.moves { if !l.ix.contains_key(m) { e.push(format!("moves: {} uses unknown move {}", s.species, m)); } } if s.moves.len() < 2 { e.push(format!("moves: {} has fewer than two moves", s.species)); } }
    for d in &l.elites { for m in &d.adds { if !l.ix.contains_key(m) { e.push(format!("moves: elite {} uses unknown move {}", d.key, m)); } } }
    for b in ws_content::load_folder::<bosses::BossDef>("bosses", &mut e) {
        if b.key.is_none() || l.boss_ix.contains_key(&b.key) { e.push(format!("bosses: missing or duplicate key {:?}", b.key)); continue; }
        for p in &b.phases { for m in &p.moves { if !l.ix.contains_key(m) { e.push(format!("bosses: {} uses unknown move {}", b.key, m)); } } }
        if b.phases.len() != 3 { e.push(format!("bosses: {} needs three phases", b.key)); }
        l.boss_ix.insert(b.key, l.bosses.len() as u16); l.boss_species.insert(b.species_key(), l.bosses.len() as u16); l.bosses.push(b);
    }
    l.errors = e; l
}
fn fin(v: f32, lo: f32, hi: f32) -> f32 { if v.is_finite() { v.clamp(lo, hi) } else { lo } }

/// Moves and a habit for a creature nobody wrote any for (described, fused, imported, Director-made):
/// every generic move whose `needs` its properties meet, strongest fit first.
pub fn derive(p: &Props, dmg: u8) -> (ArrayVec<Sym, 10>, Habit) {
    let l = lib(); let harmless = dmg == 0;
    let mut cand: ArrayVec<(u32, u16), 48> = ArrayVec::new();
    for &i in &l.generic {
        let d = &l.moves[i as usize];
        if !d.needs.iter().all(|(pr, v)| p.get(*pr) >= *v) || (harmless && d.when == When::Fight) { continue; }
        let score = d.needs.iter().map(|(pr, _)| p.get(*pr) as u32).sum::<u32>() / d.needs.len() as u32 + d.needs.len() as u32 * 12;
        let _ = cand.try_push((score, i));
    }
    cand.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out: ArrayVec<Sym, 10> = ArrayVec::new(); let (mut fight, mut flee) = (0, 0);
    let mut kinds: ArrayVec<MoveKind, 10> = ArrayVec::new();
    for &(_, i) in &cand {
        let d = &l.moves[i as usize];
        if kinds.contains(&d.kind) { continue; }
        let f = d.when == When::Flee;
        if (f && flee >= 2) || (!f && fight >= if harmless { 1 } else { 4 }) { continue; }
        if f { flee += 1 } else { fight += 1 }
        kinds.push(d.kind); out.push(d.key);
        if out.len() >= 6 { break; }
    }
    for k in if harmless { ["bolt", "shy_kick"] } else { ["lunge", "shove"] } { if out.len() < 2 || (!harmless && fight == 0) { let s = Sym::new(k); if l.ix.contains_key(&s) && !out.contains(&s) { out.push(s); fight += 1; } } }
    let (ag, fe) = (p.get(Prop::Aggressive), p.get(Prop::Fearful));
    let habit = if harmless && p.get(Prop::Social) >= 80 { Habit::Schooler } else if harmless || fe > ag + 20 { Habit::Skittish }
        else if p.get(Prop::Stealth) >= 60 { Habit::Ambusher } else if p.get(Prop::Flying) >= 15 { Habit::Diver } else if p.get(Prop::Magic) >= 50 { Habit::Trickster }
        else if p.get(Prop::Armor) >= 50 { Habit::Turtle } else if p.get(Prop::Social) >= 60 { Habit::PackCaller } else if p.get(Prop::Speed) >= 80 { Habit::Skirmisher }
        else if ag >= 80 { Habit::Berserker } else if p.get(Prop::Curious) >= 50 { Habit::Bluffer } else if fe > ag { Habit::Coward } else { Habit::Brawler };
    (out, habit)
}

// ---------------------------------------------------------------- state

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Stage { #[default] Idle, Tell, Act, Rest }

pub mod flag {
    /** has met its foe: openers and warnings are spent */ pub const ENGAGED: u16 = 1; /** the running move is a bluff: no blow at the end of the tell */ pub const FEINT: u16 = 2;
    /** next move hits harder (ambush) */ pub const OPENER: u16 = 4; /** struck since it last chose: a reflex is due */ pub const REFLEX: u16 = 8;
    /** under the ground or otherwise out of reach */ pub const UNDER: u16 = 16; /** this pass already landed on its target */ pub const HIT: u16 = 32;
    /** one of the 14 giants or a story boss: bosses.rs runs its fight */ pub const BOSS: u16 = 64; /** the Nemesis */ pub const NEMESIS: u16 = 128;
    /** one of its kind died beside it */ pub const GRIEF: u16 = 256; /** warned once already */ pub const WARNED: u16 = 512;
    /** ran into something hard during a rush */ pub const WALL: u16 = 1024; /** aim is locked for this move */ pub const LOCKED: u16 = 2048;
    /** has let the player know it is there */ pub const NOTICED: u16 = 4096;
}

/// Fight state of one creature. Exists only while it matters (in a fight, an elite, a boss, the Nemesis).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mover {
    pub id: u32, pub moves: ArrayVec<Sym, 10>, pub ready: ArrayVec<u64, 10>, pub habit: Habit,
    pub cur: Sym, pub stage: Stage, pub t: u16, pub tell: u16, pub act: u16, pub rest: u16, pub n: u8,
    pub aim: [f32; 3], pub from: [f32; 3], pub dir: [f32; 2], pub target: EntityId, pub gone: f32,
    pub last: Sym, pub next_at: u64, pub seen: u64, pub flags: u16,
    pub poise: u16, pub poise_max: u16, pub poise_at: u64, pub poise_free: u64, pub stagger_until: u64,
    pub shield_until: u64, pub shield_pct: u8, pub enrage_until: u64, pub rage_pct: u8, pub speed_add: u8, pub base_tint: u32,
    pub hold_until: u64, pub retreat_until: u64, pub warn_until: u64,
    pub grabbed: EntityId, pub elite: Sym, /** percent: 200 takes half damage */ pub tough: u16, /** percent of its bite */ pub bite: u16, /** ticks between moves */ pub gap: u16,
}
impl Mover {
    #[inline] pub fn has(&self, f: u16) -> bool { self.flags & f != 0 }
    #[inline] pub fn set(&mut self, f: u16, on: bool) { if on { self.flags |= f } else { self.flags &= !f } }
    #[inline] pub fn aim(&self) -> Vec3 { Vec3::from(self.aim) }
    #[inline] pub fn dir3(&self) -> Vec3 { Vec3::new(self.dir[0], 0.0, self.dir[1]) }
    #[inline] pub fn staggered(&self, now: u64) -> bool { now < self.stagger_until }
    #[inline] pub fn enraged(&self, now: u64) -> bool { now < self.enrage_until }
    /// Replace the moveset (bosses change theirs with the phase).
    pub fn set_moves(&mut self, keys: &[Sym]) { self.moves.clear(); self.ready.clear(); for k in keys.iter().take(10) { if lib().get(*k).is_some() && !self.moves.contains(k) { self.moves.push(*k); self.ready.push(0); } } }
    pub fn add_move(&mut self, k: Sym) { if lib().get(k).is_some() && !self.moves.contains(&k) && !self.moves.is_full() { self.moves.push(k); self.ready.push(0); } }
    /// Stop whatever it is doing. The cooldown of the move still counts.
    pub fn cancel(&mut self) { self.cur = Sym::NONE; self.stage = Stage::Idle; self.t = 0; self.flags &= !(flag::FEINT | flag::HIT | flag::UNDER | flag::LOCKED | flag::WALL); self.grabbed = EntityId::NONE; }
}

/// Harm that stays on the ground for a while (fire, spores, ink, frost).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Zone { pub at: [f32; 3], pub r: f32, pub until: u64, pub born: u64, pub dmg: u8, pub kind: DamageKind, pub status: Status, pub by: EntityId, pub species: Sym, pub color: u32, pub fx: Sym }
/// A ring that runs outward along the ground. Jump it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wave { pub at: [f32; 3], pub r: f32, pub speed: f32, pub max: f32, pub dmg: u16, pub kind: DamageKind, pub push: u8, pub by: EntityId, pub species: Sym, pub starts: u64, pub hit_player: bool, pub color: u32, pub status: Status }
/// A block a move or an arena put down, and what was there before.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Temp { pub pos: BlockPos, pub old: Cell, pub new: Cell, pub until: u64 }

/// Counters for tests, the bot and the bench. Saved with the rest so that a loaded world hashes the same.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats { pub started: [u32; 16], pub landed: u32, pub dodged: u32, pub guarded: u32, pub parried: u32, pub staggers: u32, pub elites: u32, pub edits: u32, pub finishers: u32 }

pub const MAX_MOVERS: usize = 192; pub const MAX_ZONES: usize = 48; pub const MAX_WAVES: usize = 16; pub const MAX_TEMP: usize = 1024;
/// Voxel edits moves and arenas may make per tick, all together.
pub const EDITS_PER_TICK: u8 = 10;

/// `World::moves`: everything this system keeps. Vec only, saved as blob "moves" and hashed.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct MoveState {
    /// Sorted by id.
    pub movers: Vec<Mover>,
    pub zones: Vec<Zone>, pub waves: Vec<Wave>, pub temp: Vec<Temp>,
    pub player: Fighter, pub bosses: BossState, pub nemesis: NemesisState, /** who is at home in the structures (casts.rs) */ pub casts: crate::casts::CastState,
    /// Entities with an id below this have been looked at for elite promotion.
    pub seen_id: u32, pub edits_left: u8, pub hud_sig: u64, pub stats: Stats,
}
impl MoveState {
    #[inline] pub fn find(&self, id: EntityId) -> Option<usize> { self.movers.binary_search_by_key(&id.0, |m| m.id).ok() }
    pub fn mover(&self, id: EntityId) -> Option<&Mover> { self.find(id).map(|i| &self.movers[i]) }
    pub fn mover_mut(&mut self, id: EntityId) -> Option<&mut Mover> { self.find(id).map(|i| &mut self.movers[i]) }
    /// True while the creature is out of reach of any blow (under the ground).
    pub fn untouchable(&self, id: EntityId) -> bool { self.mover(id).is_some_and(|m| m.has(flag::UNDER)) }
}

// ---------------------------------------------------------------- helpers shared with moves_run, bosses, nemesis

/// (tell %, rest %, gap %) for the world's difficulty. Fairness over difficulty: Gentle shows more, Brutal less.
pub fn pace(w: &World) -> (u32, u32, u32) { match w.settings.difficulty { Difficulty::Gentle => (125, 130, 140), Difficulty::Fair => (100, 100, 100), Difficulty::Hard => (90, 90, 85), Difficulty::Brutal => (80, 80, 70) } }

pub(crate) fn kind_of(w: &World, e: &Entity) -> Option<Kind> { w.creatures.kinds.get(e.def as usize).copied() }

/// May a move or an arena write this cell now? `hard` = it destroys something (needs `creatures_grief`).
/// Never inside a player base, never a crate, bed, door, station or sign, never past the tick's budget.
pub fn may_edit(w: &World, p: BlockPos, hard: bool) -> bool {
    if w.moves.edits_left == 0 || !p.in_height() || !w.is_loaded(p) || w.edits_this_tick as usize >= limits::EDITS_PER_TICK / 2 { return false; }
    if hard && !w.settings.rules.creatures_grief { return false; }
    let c = w.get_cell(p);
    if !c.is_air() { let d = w.reg.block(c.block()); if d.role != BlockRole::None || d.station != StationKind::Hand { return false; } if hard && w.reg.bprops(c.block()).get(Prop::Hard) >= 100 { return false; } }
    !w.bases.iter().any(|b| { let g = (b.1 as i64).max(16) + 4; let (dx, dz) = ((b.0.x - p.x) as i64, (b.0.z - p.z) as i64); dx * dx + dz * dz <= g * g })
}
/// Put a block where something soft or nothing is, to be taken back at `until`. Returns whether it went in.
pub fn place_temp(w: &mut World, p: BlockPos, block: BlockId, until: u64) -> bool {
    if block.is_air() || w.moves.temp.len() >= MAX_TEMP || !w.replaceable(p) || !may_edit(w, p, false) { return false; }
    let old = w.get_cell(p); if old.block() == block { return false; }
    if w.set_cell(p, Cell::new(block)).is_none() { return false; }
    w.moves.edits_left -= 1; w.moves.stats.edits += 1;
    w.moves.temp.push(Temp { pos: p, old, new: Cell::new(block), until }); true
}
/// Break one block for good (drops fall, rules hear it). Only what is softer than `max_hard`.
pub fn crack(w: &mut World, p: BlockPos, max_hard: u8, by: EntityId) -> bool {
    let c = w.get_cell(p); if c.is_air() { return false; }
    let bp = w.reg.bprops(c.block());
    if bp.has(Prop::Fluid) || bp.get(Prop::Hard) > max_hard || !may_edit(w, p, true) { return false; }
    crate::player::break_block(w, p, true, by);
    w.moves.edits_left = w.moves.edits_left.saturating_sub(1); w.moves.stats.edits += 1; true
}

pub(crate) fn impact(w: &mut World, at: Vec3, dir: Vec3, power: u8, kind: DamageKind, who: EntityId, by: EntityId, kill: bool) {
    if hdist(at, w.player.pos) < 64.0 { w.render.push(RenderEvent::Impact { at, dir, power: power.min(100), kind, who, by, kill }); }
}
pub(crate) fn telegraph(w: &mut World, by: EntityId, mv: MoveKind, at: Vec3, dir: Vec3, r: f32, len: f32, ticks: u16, color: u32) {
    if hdist(at, w.player.pos) < 64.0 && at.is_finite() { w.render.push(RenderEvent::Telegraph { by, mv: mv.sym(), at, dir, r, len, ticks, color }); }
}

/// Leave a status on whoever was hit. Timed property changes go through the rule engine so that they expire.
pub(crate) fn apply_status(w: &mut World, at: Vec3, who: EntityId, st: Status, from: EntityId) {
    let mut fx: ArrayVec<Effect, 4> = ArrayVec::new();
    match st {
        Status::None => return,
        Status::Slow => fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Speed, op: Math::Sub, v: 20, dur: 60 }),
        Status::Chill => { fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Speed, op: Math::Sub, v: 30, dur: 80 }); fx.push(Effect::Fx { fx: sym!("frost"), sound: Sym::NONE }); }
        Status::Burn => fx.push(Effect::SetFlag { at: Where::Other, flag: Flag::Burning, on: true }),
        Status::Poison => { if who == EntityId::PLAYER { w.player.poison = w.player.poison.max(100); } else { fx.push(Effect::Damage { who: Who::Other, amount: 2, kind: DamageKind::Poison }); } fx.push(Effect::Fx { fx: sym!("poison"), sound: Sym::NONE }); }
        Status::Fear => { if who == EntityId::PLAYER { fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Speed, op: Math::Sub, v: 15, dur: 60 }); } else { let p = BlockPos::from_vec(at); crate::creatures::set_goal(w, who, GoalKind::Flee, from, p, 100, 100); return; } }
        Status::Lift => { fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Levity, op: Math::Add, v: 40, dur: 24 }); fx.push(Effect::Push { who: Who::Other, dir: PushDir::Up, force: 35 }); }
        Status::Hex => fx.push(Effect::SetFlag { at: Where::Other, flag: Flag::Hexed, on: true }),
        Status::Sunder => fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Armor, op: Math::Sub, v: 25, dur: 100 }),
        Status::Daze => { if who == EntityId::PLAYER { w.player.attack_cd = w.player.attack_cd.max(14); fx.push(Effect::ModProp { who: Who::Other, prop: Prop::Speed, op: Math::Sub, v: 25, dur: 40 }); } else if let Some(m) = w.moves.mover_mut(who) { m.stagger_until = m.stagger_until.max(w.tick + 30); return; } else { return; } }
    }
    let on = Trigger::Strikes { what: Sel::default() }; let p = BlockPos::from_vec(at);
    let rule = Rule { id: Sym::NONE, on: on.clone(), conds: ArrayVec::new(), effects: fx, chance: 10_000, cooldown: 0, budget: Budget::default() };
    rules::run(w, std::slice::from_ref(&rule), Fire::new(&on, Host::Cell(p), p).by(who).aim(who, p), 100);
}

/// Everybody a move of `e` can hurt inside a shape: `inside(feet, half width, on the ground)`.
pub(crate) fn victims(w: &World, e: &Entity, m: &Mover, pl: &Pl, center: Vec3, bound: f32, inside: impl Fn(Vec3, f32, bool) -> bool) -> ArrayVec<(EntityId, Vec3), 12> {
    let mut out: ArrayVec<(EntityId, Vec3), 12> = ArrayVec::new();
    let mine = e.owner == EntityId::PLAYER;
    if pl.prey && !mine { let p = &w.player; if p.pos.distance_squared(center) <= (bound + 1.0) * (bound + 1.0) && inside(p.pos, p.half_w(), p.on_ground) { out.push((EntityId::PLAYER, p.pos)); } }
    let (me, def, tgt) = (e.id, e.def, m.target);
    w.ents.for_near(center, bound + 1.5, |_, o| {
        if out.is_full() || !o.is_being() || o.id == me || o.brain.state == State::Dead || (o.kind == EntKind::Creature && o.def == def) { return; }
        if o.kind == EntKind::Villager && o.id != tgt { return; }
        if o.id != tgt && ((mine && o.owner == EntityId::PLAYER) || (o.target == tgt && !tgt.is_none()) || o.owner == me) { return; }
        if inside(o.pos, o.half_w, o.on_ground || o.in_water) { out.push((o.id, o.pos)); }
    });
    out
}

/// What a blow of this move is worth in health points.
pub(crate) fn amount(e: &Entity, k: &Kind, m: &Mover, def: &MoveDef, now: u64) -> u16 {
    if def.dmg == 0 { return 0; }
    let base = if k.dmg > 0 { k.dmg as u32 } else { (e.props.get(Prop::Strength) as u32 / 12).max(1) };
    let mut a = base * def.dmg as u32 / 100 * m.bite.max(10) as u32 / 100;
    if e.brain.has(bit::BABY) { a /= 2; }
    if m.has(flag::OPENER) { a = a * 3 / 2; }
    if m.enraged(now) { a = a * (100 + m.rage_pct as u32 / 2) / 100; }
    a.clamp(1, 400) as u16
}

/// One blow of a move on one body. Queued like any creature's bite, so armour, guard, dodging, rules
/// (`Strikes`) and knock-back all work as they do for teeth. Returns false when it was dodged or refused.
pub(crate) fn strike(w: &mut World, e: &Entity, m: &Mover, def: &MoveDef, who: EntityId, at: Vec3, dmg: u16, push: Vec3) -> bool {
    let kind = def.damage_kind(e.props.get(Prop::Sharp));
    if who == EntityId::PLAYER {
        if w.player.dead || w.settings.mode != GameMode::Survival { return false; }
        if moves_player::dodging(w) { w.moves.stats.dodged += 1; w.moves.player.dodged_at = w.tick; w.moves.player.dodged_mv = def.kind as u8; return false; }
        w.moves.player.pending = Some(moves_player::Pending { by: e.id, push: push.into(), status: def.status, power: power_of(def, dmg, 100), kind, mv: def.kind as u8, tick: w.tick });
        if dmg == 0 { moves_player::land_harmless(w, e.id, e.pos); return true; }
    } else {
        if let Some(o) = w.ents.get_mut(who) { let k = 1.0 / (1.0 + o.props.get(Prop::Mass) as f32 / 25.0); o.vel += push * k; if push.y > 0.5 { o.on_ground = false; } }
        if def.status != Status::None { apply_status(w, at, who, def.status, e.id); }
        let hp = w.ents.get(who).map(|o| o.hp_max).unwrap_or(1);
        impact(w, at + Vec3::Y * 0.8, push.normalize_or_zero(), power_of(def, dmg, hp), kind, who, e.id, false);
    }
    w.moves.stats.landed += 1;
    if dmg > 0 && w.creatures.blows.len() < 256 { w.creatures.blows.push(Blow { who, by: e.id, amount: dmg, kind, toxic: if def.status == Status::Poison { e.props.get(Prop::Toxic).max(20) } else { 0 } }); }
    true
}
/// 0..=100 for `RenderEvent::Impact`: how much of the victim's health and how heavy the move.
pub(crate) fn power_of(def: &MoveDef, dmg: u16, victim_hp: u16) -> u8 {
    let share = (dmg as u32 * 100 / victim_hp.max(1) as u32).min(60);
    let weight = match def.kind { MoveKind::Slam | MoveKind::Leap | MoveKind::Charge | MoveKind::Burrow => 35, MoveKind::Shockwave | MoveKind::Beam | MoveKind::Grab => 25, _ => 15 };
    (share + weight + def.push as u32 / 5).min(100) as u8
}
#[inline] pub(crate) fn push_vec(from: Vec3, to: Vec3, force: u8, up: f32) -> Vec3 { let d = Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or_zero(); d * (force as f32 * 0.09) + Vec3::Y * up * (force as f32 * 0.04).min(5.0) }

// ---------------------------------------------------------------- one creature

/// Make (or find) the fight state of a creature. None when the table is full.
pub fn ensure(w: &mut World, e: &Entity, k: &Kind) -> Option<usize> {
    if let Some(i) = w.moves.find(e.id) { return Some(i); }
    if w.moves.movers.len() >= MAX_MOVERS || e.kind != EntKind::Creature { return None; }
    let l = lib();
    let mut m = Mover { id: e.id.0, tough: 100, bite: 100, gap: 70, seen: w.tick, base_tint: e.tint, ..Default::default() };
    match l.of_species(e.species) { Some(s) => { m.set_moves(&s.moves); m.habit = s.habit; } None => { let (mv, h) = derive(&e.props, k.dmg); m.set_moves(&mv); m.habit = h; } }
    m.poise_max = (16 + e.props.get(Prop::Mass) as u16 / 2 + e.props.get(Prop::Size) as u16 / 2 + e.hp_max / 8).min(400);
    bosses::adopt(w, e, &mut m);
    nemesis::adopt(w, e, &mut m);
    let at = w.moves.movers.binary_search_by_key(&m.id, |x| x.id).unwrap_or_else(|i| i);
    w.moves.movers.insert(at, m);
    Some(at)
}

/// Called by creatures.rs for every near-tier creature before its own thinking. True = the move system moved
/// it this tick (it is in a tell, a move, a rest or a stagger) and the native state machine must not.
pub fn drive(w: &mut World, e: &mut Entity, k: &Kind, pl: &Pl) -> bool {
    // a boss in its fight does not shy at a hot brazier or a loud noise
    if e.brain.state == State::Flee && e.brain.foe == EntityId::PLAYER && !w.player.dead && w.moves.mover(e.id).is_some_and(|m| m.has(flag::BOSS)) && w.moves.bosses.fight_of(e.id).is_some() { e.target = EntityId::PLAYER; e.brain.bits &= !bit::FORCED; e.brain.go(State::Chase); }
    let st = e.brain.state;
    let fight = matches!(st, State::Chase | State::Attack | State::Circle | State::Stalk); let flee = st == State::Flee;
    let ix = match w.moves.find(e.id) {
        Some(i) => i,
        None => { if !(fight || flee) || e.target.is_none() || e.brain.has(bit::BABY) || e.owner == EntityId::PLAYER && e.target == EntityId::PLAYER { return false; } match ensure(w, e, k) { Some(i) => i, None => return false } }
    };
    let mut m = w.moves.movers[ix].clone();
    m.seen = w.tick;
    let took = think(w, e, k, pl, &mut m, fight, flee);
    if took { e.brain.coast = [0.0; 3]; }
    if let Some(i) = w.moves.find(e.id) { let cur = &w.moves.movers[i]; if cur.poise_at > m.poise_at { m.poise = cur.poise; m.poise_at = cur.poise_at; m.stagger_until = m.stagger_until.max(cur.stagger_until); } w.moves.movers[i] = m; }
    took
}

/// Stand where it is (falls, floats and hovers as usual).
pub(crate) fn stand(w: &mut World, e: &mut Entity, k: &Kind) {
    let air = e.props.get(Prop::Flying) >= 15 && !e.on_ground;
    crate::creatures::locomote(w, e, k, Vec3::ZERO, 0.0, air);
}
pub(crate) fn face(e: &mut Entity, to: Vec3, max: f32) { let d = to - e.pos; if d.x * d.x + d.z * d.z > 0.01 { e.yaw = entity::turn(e.yaw, entity::yaw_of(d), max); } }
pub(crate) fn run_speed(e: &Entity) -> f32 { (8.0 * e.props.get(Prop::Speed) as f32 / 100.0 * (100 - e.brain.slow.min(90)) as f32 / 100.0).max(1.5) }

fn expire(e: &mut Entity, m: &mut Mover, now: u64) {
    if m.enrage_until != 0 && now >= m.enrage_until {
        m.enrage_until = 0; m.rage_pct = 0;
        if m.speed_add > 0 { e.props.set(Prop::Speed, e.props.get(Prop::Speed).saturating_sub(m.speed_add)); m.speed_add = 0; }
        if m.elite.is_none() && !m.has(flag::NEMESIS) { e.tint = m.base_tint; }
    }
    if m.poise > 0 && now > m.poise_at + 60 { m.poise = 0; }
}

fn think(w: &mut World, e: &mut Entity, k: &Kind, pl: &Pl, m: &mut Mover, fight: bool, flee: bool) -> bool {
    let now = w.tick;
    expire(e, m, now);
    if m.staggered(now) {
        if m.cur.is_some() { finish(w, m, true); }
        stand(w, e, k); e.anim = Anim::Idle; e.brain.cd = e.brain.cd.max(3);
        if e.tier == 0 && (now + e.id.0 as u64).is_multiple_of(10) { let p = e.pos + Vec3::Y * (e.height + 0.3); w.fx(p, sym!("stars"), 0xF2E3A0, 3); }
        return true;
    }
    if m.habit == Habit::Unwatched && fight && e.target == EntityId::PLAYER && m.stage != Stage::Act && watched(w, e) {
        // seen: whatever it was about to do, it was not doing it
        if m.cur.is_some() { m.cancel(); }
        m.next_at = m.next_at.max(now + 8); stand(w, e, k); e.anim = Anim::Idle; e.brain.cd = e.brain.cd.max(6); e.brain.t = 0;
        return true;
    }
    if m.cur.is_some() {
        return match lib().get(m.cur) { Some(def) => { crate::moves_run::run(w, e, k, pl, m, def); true } None => { m.cancel(); false } };
    }
    // a boss between acts (arriving, breaking, kneeling, at peace) stands and looks at you
    if now < m.hold_until { stand(w, e, k); if let Some(t) = entity::tgt(w, pl, e.target) { face(e, t.pos, 0.2); } e.anim = Anim::Idle; e.brain.cd = e.brain.cd.max(3); return true; }
    if !(fight || flee) { m.set(flag::ENGAGED, false); if hdist(pl.pos, e.pos) > 18.0 { m.set(flag::NOTICED, false); } return false; }
    let Some(t) = entity::tgt(w, pl, e.target) else { return false };
    if fight && e.target == EntityId::PLAYER && !pl.prey { return false; }
    let d = (hdist(t.pos, e.pos) - e.half_w - t.half_w).max(0.0);
    let hp = e.hp as u32 * 100 / e.hp_max.max(1) as u32;
    // habits that move the body between moves
    if now < m.retreat_until && fight {
        let away = Vec3::new(e.pos.x - t.pos.x, 0.0, e.pos.z - t.pos.z).normalize_or_zero();
        let air = e.props.get(Prop::Flying) >= 15;
        let mut dir = if away == Vec3::ZERO { dir_of(e.yaw) } else { away }; if air { dir.y = if m.habit == Habit::Diver { 0.8 } else { 0.0 }; }
        let dir = crate::creatures::room(w, e, k, dir);
        crate::creatures::locomote(w, e, k, dir, run_speed(e) * 0.8, air);
        face(e, e.pos + dir, 0.3); e.anim = if air { Anim::Fly } else { Anim::Run };
        if d > 11.0 { m.retreat_until = now; }
        return true;
    }
    if now < m.warn_until && fight {
        // a territorial animal gives you three seconds to leave
        stand(w, e, k); face(e, t.pos, 0.3); e.anim = Anim::Attack; e.brain.cd = e.brain.cd.max(3);
        if d > 9.0 { m.warn_until = 0; m.set(flag::ENGAGED, false); e.brain.go(State::Idle); e.target = EntityId::NONE; e.brain.cd = 100; }
        return true;
    }
    if fight && !m.has(flag::ENGAGED) && d < 14.0 { m.set(flag::ENGAGED, true); if engage(w, e, k, m, &t, d) { return true; } }
    // Fair warning: whatever comes for the player first lets itself be heard and seen, and holds its first blow. A horror and an elite
    // for a second and a half, anything else for a second. Not when the player began it
    if fight && e.target == EntityId::PLAYER && d < 14.0 && !m.has(flag::NOTICED | flag::BOSS | flag::NEMESIS) {
        m.set(flag::NOTICED, true);
        if e.brain.foe != EntityId::PLAYER {
            let grim = m.elite.is_some() || w.reg.species(e.species).is_some_and(|s| s.tags.iter().any(|t| t.as_str() == "horror"));
            let hold = (if grim { 34 } else { 22 }) * pace(w).0 / 100;
            m.next_at = m.next_at.max(now + hold as u64); e.brain.cd = e.brain.cd.max(hold as u16);
            if e.brain.state == State::Attack && !e.brain.has(bit::STRUCK) { e.brain.state = State::Chase; e.brain.t = 0; }
            let v = if k.voice.is_some() { k.voice } else { sym!("growl") }; w.sound(e.pos, v, 1.0, if grim { 0.6 } else { 0.85 }); w.fx(e.pos + Vec3::Y * (e.height + 0.2), sym!("anger"), 0, 3);
        }
    }
    if fight {
        match m.habit {
            Habit::Sentinel if hdist(e.pos, e.brain.home.center()) > 22.0 && !m.has(flag::BOSS) => { e.brain.go(State::Return); let h = e.brain.home.center(); e.brain.set_dest(h); e.target = EntityId::NONE; m.set(flag::ENGAGED, false); return false; }
            Habit::Coward if hp < 30 && !e.brain.has(bit::FORCED) && e.brain.foe == e.target => { e.brain.go(State::Flee); e.brain.t = 0; return false; }
            Habit::Kiter if d < 3.5 && now >= m.next_at.saturating_sub(20) => { m.retreat_until = now + 24; return true; }
            _ => {}
        }
    }
    if m.has(flag::BOSS) {
        // a giant fights with its moves only: every blow has a tell you can read
        e.brain.cd = e.brain.cd.max(6);
        if e.brain.state == State::Attack { e.brain.state = State::Chase; e.brain.t = 0; }
    } else if e.brain.state == State::Attack && !e.brain.has(bit::STRUCK) { return false; }
    if m.has(flag::REFLEX) {
        m.set(flag::REFLEX, false);
        let want = match m.habit { Habit::Turtle => Some(MoveKind::Shield), Habit::Trickster => Some(MoveKind::Blink), Habit::Skittish | Habit::Schooler => Some(MoveKind::Charge), _ => None };
        if let Some(kind) = want && let Some(i) = (0..m.moves.len()).find(|i| now >= m.ready[*i] && lib().get(m.moves[*i]).is_some_and(|d| d.kind == kind && (d.when != When::Fight || fight))) && w.rng(e.id.0 as u64, 0x7266).below(100) < 60 { begin(w, e, k, m, i, &t); return true; }
    }
    if now < m.next_at { return false; }
    match choose(w, e, m, d, flee, hp, &t) { Some(i) => { begin(w, e, k, m, i, &t); stand(w, e, k); true } None => false }
}

/// The player's eyes are on it, with nothing solid between.
pub fn watched(w: &World, e: &Entity) -> bool {
    let p = &w.player; if p.dead || p.sleeping { return false; }
    let from = p.eye_pos(); let v = e.center() - from; let d = v.length();
    if !(0.3..=48.0).contains(&d) { return d < 0.3; }
    p.look().dot(v / d) > 0.55 && physics::raycast(w, from, v / d, d, false).is_none()
}

/// First meeting with this foe. True when the habit used the tick.
fn engage(w: &mut World, e: &mut Entity, k: &Kind, m: &mut Mover, t: &Tgt, d: f32) -> bool {
    let now = w.tick;
    m.next_at = m.next_at.max(now + 10);
    match m.habit {
        Habit::Ambusher => { m.set(flag::OPENER, true); m.next_at = now; }
        Habit::Bluffer => { m.set(flag::FEINT, true); }
        Habit::Territorial if !m.has(flag::WARNED) && e.brain.foe != e.target && d > 2.5 => {
            m.set(flag::WARNED, true); m.warn_until = now + 60;
            if e.tier == 0 { let v = if k.voice.is_some() { k.voice } else { sym!("growl") }; w.sound(e.pos, v, 1.0, 0.8); w.fx(e.pos + Vec3::Y * e.height, sym!("anger"), 0, 3); telegraph(w, e.id, MoveKind::Roar, e.pos, Vec3::ZERO, 8.0, 0.0, 60, 0xC9A227); }
            return true;
        }
        Habit::Circler if d > 3.0 && d < 9.0 && e.brain.state == State::Chase => { e.brain.state = State::Circle; e.brain.t = 0; m.next_at = now + 30; }
        Habit::PackCaller | Habit::Stampeder => {
            // the others of its kind in earshot join in
            let (def, me, tg, pos) = (e.def, e.id, e.target, e.pos); let mut n = 0;
            for o in w.ents.list.iter_mut() {
                if n >= 5 || !o.alive || o.kind != EntKind::Creature || o.def != def || o.id == me || o.brain.state == State::Dead || o.brain.has(bit::FORCED | bit::BABY) || !o.target.is_none() || o.owner.0 != 0 || o.pos.distance_squared(pos) > 18.0 * 18.0 { continue; }
                o.target = tg; o.brain.go(State::Chase); o.brain.foe = tg; o.brain.foe_until = now + 400; n += 1;
            }
            if n > 0 && e.tier == 0 { w.sound(e.pos, if m.habit == Habit::PackCaller { sym!("howl") } else if k.voice.is_some() { k.voice } else { sym!("growl") }, 1.0, 1.0); }
        }
        _ => {}
    }
    let _ = t;
    false
}

fn choose(w: &World, e: &Entity, m: &Mover, d: f32, flee: bool, hp: u32, t: &Tgt) -> Option<usize> {
    let l = lib(); let now = w.tick;
    let mut wts: ArrayVec<u32, 10> = ArrayVec::new(); let mut any = false;
    let guarding = e.target == EntityId::PLAYER && moves_player::guarding(w); let boss = m.has(flag::BOSS);
    for (i, key) in m.moves.iter().enumerate() {
        let Some(def) = l.get(*key) else { wts.push(0); continue };
        let ok = match def.when { When::Fight => !flee, When::Flee => flee, When::Both => true } && now >= m.ready[i] && d >= if boss { def.near * 0.25 } else { def.near } && d <= def.far && hp <= def.hp_below as u32;
        if !ok { wts.push(0); continue; }
        let mut wt = def.weight as u32 * 8;
        if *key == m.last { wt /= 4; }
        // a boss shows you everything it has before it repeats itself
        if boss && m.ready[i] == 0 { wt *= 4; }
        match def.kind {
            MoveKind::Charge | MoveKind::Leap if t.fleeing => wt *= 2,
            MoveKind::Grab if guarding => wt *= 3,
            // only the one that saw it raises the alarm: whoever runs because it was told to does not tell the next
            MoveKind::Roar if flee && e.brain.has(bit::FORCED) => wt = 0,
            MoveKind::Shield if now < m.shield_until => wt = 0,
            MoveKind::Enrage if m.enraged(now) => wt = 0,
            MoveKind::Burrow if !e.on_ground || e.in_water => wt = 0,
            MoveKind::Blink | MoveKind::Shield | MoveKind::Summon if hp < 45 => wt = wt * 3 / 2,
            MoveKind::Beam | MoveKind::Volley => {
                // nothing solid in the way
                let from = e.center(); let to = t.pos + Vec3::Y * (t.height * 0.5); let v = to - from; let len = v.length();
                if len > 0.5 && physics::raycast(w, from, v / len, len, false).is_some() { wt = 0; }
                if m.habit == Habit::Kiter { wt *= 2; }
            }
            _ => {}
        }
        if m.habit == Habit::Brawler && def.far <= 4.0 { wt = wt * 3 / 2; }
        any |= wt > 0; wts.push(wt);
    }
    if !any { return None; }
    w.rng(e.id.0 as u64, 0x6d76).weighted(&wts)
}

/// Start move `slot`: lock on, show the tell.
pub(crate) fn begin(w: &mut World, e: &mut Entity, k: &Kind, m: &mut Mover, slot: usize, t: &Tgt) {
    let Some(def) = lib().get(m.moves[slot]) else { return };
    let now = w.tick; let (tp, rp, gp) = pace(w); let boss = m.has(flag::BOSS | flag::NEMESIS);
    let mut tell = def.tell as u32 * tp / 100; if m.enraged(now) { tell = tell * 85 / 100; }
    m.tell = if boss { tell.clamp(10, 24) } else { tell.clamp(8, 40) } as u16;
    m.act = def.act; m.rest = (def.rest as u32 * rp / 100).min(200) as u16;
    m.cur = def.key; m.stage = Stage::Tell; m.t = 0; m.n = 0; m.gone = 0.0; m.target = e.target; m.grabbed = EntityId::NONE;
    m.flags &= !(flag::HIT | flag::UNDER | flag::LOCKED | flag::WALL);
    let mut cd = def.cd as u32 * gp / 100; if m.habit == Habit::Berserker || m.enraged(now) { let hp = e.hp as u32 * 100 / e.hp_max.max(1) as u32; cd = cd * (50 + hp / 2) / 100; }
    m.ready[slot] = now + (m.tell + m.act + m.rest) as u64 + cd as u64;
    let flee = def.when == When::Flee || (def.when == When::Both && e.brain.state == State::Flee);
    let to = Vec3::new(t.pos.x - e.pos.x, 0.0, t.pos.z - e.pos.z).normalize_or_zero();
    let dir = if to == Vec3::ZERO { dir_of(e.yaw) } else if flee { -to } else { to };
    m.dir = [dir.x, dir.z]; m.from = e.pos.into();
    m.aim = if flee { (e.pos + dir * def.len.max(6.0)).into() } else { t.pos.into() };
    w.moves.stats.started[def.kind as usize] += 1;
    if e.tier == 0 {
        let pitch = (1.5 - e.scale * 0.22).clamp(0.5, 1.6);
        let snd = if def.sound.is_some() { def.sound } else if k.voice.is_some() { k.voice } else { sym!("growl") };
        w.sound(e.pos, snd, if boss { 1.0 } else { 0.8 }, pitch);
        if boss && matches!(def.kind, MoveKind::Slam | MoveKind::Charge | MoveKind::Leap | MoveKind::Roar | MoveKind::Shockwave | MoveKind::Enrage) { w.render.push(RenderEvent::Shake { at: e.pos, power: 0.15 }); }
    }
    crate::moves_run::show(w, e, m, def, m.tell);
    e.brain.look_at = e.target;
}

/// The move is over (or was broken off): cooldowns, the gap before the next, habits that follow a move.
pub(crate) fn finish(w: &mut World, m: &mut Mover, broken: bool) {
    let now = w.tick; let (_, _, gp) = pace(w);
    let kind = lib().get(m.cur).map(|d| d.kind);
    m.last = m.cur; m.cancel(); m.set(flag::OPENER, false);
    let mut gap = m.gap as u32 * gp / 100;
    if !m.has(flag::BOSS) { gap += w.rng(m.id as u64, 0x6761).below(40); }
    if m.enraged(now) { gap = gap * 6 / 10; }
    m.next_at = now + gap as u64;
    if broken { return; }
    match m.habit {
        Habit::Skirmisher => m.retreat_until = now + 36,
        Habit::Diver if !matches!(kind, Some(MoveKind::Shield | MoveKind::Enrage)) => m.retreat_until = now + 44,
        Habit::Kiter if matches!(kind, Some(MoveKind::Sweep | MoveKind::Slam | MoveKind::Charge)) => m.retreat_until = now + 30,
        _ => {}
    }
}

/// Knock a creature off balance: its move breaks, it sways for `ticks` and takes a quarter more.
pub fn stagger(w: &mut World, who: EntityId, ticks: u16, at: Vec3) {
    let now = w.tick;
    let Some(m) = w.moves.mover_mut(who) else { return };
    m.stagger_until = m.stagger_until.max(now + ticks as u64); m.poise = 0; m.poise_free = now + ticks as u64 + 100; m.shield_until = 0;
    w.moves.stats.staggers += 1;
    w.sound(at, sym!("thunk"), 1.0, 0.8); w.fx(at + Vec3::Y, sym!("stars"), 0xF2E3A0, 8);
}

// ---------------------------------------------------------------- being hurt

/// Called by combat.rs before a creature takes damage. Returns what really gets through (0 = nothing).
pub fn incoming(w: &mut World, e: &mut Entity, amount: u16, kind: DamageKind, by: EntityId) -> u16 {
    if e.kind != EntKind::Creature || amount == 0 { return amount; }
    let quiet = matches!(kind, DamageKind::Hunger | DamageKind::Poison | DamageKind::Drown | DamageKind::Fall);
    let now = w.tick;
    let ix = match w.moves.find(e.id) { Some(i) => i, None => {
        if by != EntityId::PLAYER || quiet { return amount; }
        let Some(k) = kind_of(w, e) else { return amount };
        match ensure(w, e, &k) { Some(i) => i, None => return amount }
    } };
    if w.moves.movers[ix].has(flag::UNDER) { return 0; }
    let mut amt = amount as u32;
    if w.moves.movers[ix].has(flag::BOSS) { amt = bosses::incoming(w, e, ix, amt, kind, by); if amt == 0 { return 0; } }
    let from = w.pos_of(by);
    let heavy = by == EntityId::PLAYER && w.moves.player.heavy_at == now;
    let pmul = if by == EntityId::PLAYER { w.moves.player.poise_mul.max(50) as u32 } else { 0 };
    let resist = if w.moves.movers[ix].has(flag::NEMESIS) { nemesis::resist(w, kind, by) } else { 0 };
    let (mut broke_shield, mut blocked, mut staggered) = (false, false, false);
    {
        let m = &mut w.moves.movers[ix];
        m.seen = now;
        if !quiet && now < m.shield_until {
            let behind = from.is_some_and(|f| { let to = Vec3::new(f.x - e.pos.x, 0.0, f.z - e.pos.z).normalize_or_zero(); dir_of(e.yaw).dot(to) < -0.3 });
            if heavy { m.shield_until = 0; broke_shield = true; } else if !behind { amt = (amt * (100 - m.shield_pct.min(90) as u32) / 100).max(1); blocked = true; }
        }
        amt = (amt * 100 / m.tough.max(25) as u32).max(1);
        if resist > 0 { amt = (amt * (100 - resist as u32) / 100).max(1); }
        if m.staggered(now) { amt = amt * 5 / 4; }
        if by.0 != 0 && !quiet {
            m.set(flag::REFLEX, true);
            if m.grabbed == by { m.grabbed = EntityId::NONE; }
            if pmul > 0 && now >= m.poise_free && !blocked {
                m.poise = m.poise.saturating_add((amt * pmul / 100).min(400) as u16); m.poise_at = now;
                let held = m.cur.is_some() && m.stage != Stage::Rest && lib().get(m.cur).is_some_and(|d| d.unstoppable);
                if m.poise >= m.poise_max && !held { staggered = true; }
            }
        }
    }
    let at = e.center();
    if broke_shield { stagger(w, e.id, 40, at); impact(w, at, Vec3::ZERO, 90, kind, e.id, by, false); w.sound(at, sym!("break_stone"), 1.0, 1.2); }
    else if blocked && e.tier == 0 { w.fx(at, sym!("spark"), 0xE8E0C8, 4); w.sound(at, sym!("thunk"), 0.6, 1.5); }
    if staggered { let boss = w.moves.movers[ix].has(flag::BOSS); stagger(w, e.id, if boss { 50 } else { 30 }, at); impact(w, at, Vec3::ZERO, 85, kind, e.id, by, false); }
    if w.moves.movers[ix].has(flag::NEMESIS) && by == EntityId::PLAYER { nemesis::learn_hit(w, kind); }
    amt.min(u16::MAX as u32) as u16
}

// ---------------------------------------------------------------- the tick

/// Called by the lead once per tick, right after `creatures::step`.
pub fn step(w: &mut World) {
    let now = w.tick;
    w.moves.edits_left = EDITS_PER_TICK;
    if w.moves.player.pending.is_some_and(|p| p.tick + 1 < now) { w.moves.player.pending = None; }
    facts(w);
    moves_player::step(w);
    zones(w); waves(w); temp(w);
    if now.is_multiple_of(20) { promote(w); sweep(w); }
    if !w.pocket { bosses::step(w); }
    if !w.pocket { nemesis::step(w); }
    if now.is_multiple_of(10) { auras(w); }
    crate::casts::step(w);
}

/// Last tick's facts that matter here: deaths, the player's death, sounds a boss listens for.
fn facts(w: &mut World) {
    let n = w.last_events().len();
    for i in 0..n {
        let ev = &w.last_events()[i]; let (pos, actor) = (ev.pos, ev.actor);
        match ev.kind {
            EventKind::Killed { who, species } => { crate::casts::died(w, who); died(w, who, species, actor, pos); if actor == EntityId::PLAYER { nemesis::kin_killed(w, who, species, pos.center()); } }
            EventKind::PlayerDied { .. } => { nemesis::player_died(w, actor); bosses::player_died(w); moves_player::reset(w); }
            EventKind::SignalFired { signal } => bosses::heard(w, signal, pos),
            // a bell rung by hand is heard like one that was struck: by bosses, and by every creature with a rule about bells
            EventKind::BellRung => { crate::casts::noise(w, pos); w.emit(pos, EntityId::NONE, EventKind::SignalFired { signal: sym!("bell_rung") }); }
            EventKind::Fed { who, .. } => { bosses::fed(w, who); nemesis::fed(w, who); }
            EventKind::Hurt { who, amount, .. } if actor == EntityId::PLAYER && who != EntityId::PLAYER => nemesis::wronged(w, who, amount),
            _ => {}
        }
    }
}

fn died(w: &mut World, who: EntityId, species: Sym, by: EntityId, pos: BlockPos) {
    let at = pos.center();
    if let Some(i) = w.moves.find(who) {
        let m = w.moves.movers.remove(i);
        if m.has(flag::BOSS) { bosses::died(w, who, by); }
        if m.has(flag::NEMESIS) { nemesis::died(w, who, by); }
        // an elite pays for the trouble: its drops again, and the mark of what it was
        if m.elite.is_some() && by == EntityId::PLAYER {
            let reg = w.reg.clone();
            if let Some(d) = reg.species(species) { let mut rng = w.rng(who.0 as u64, 0x656c); for dr in &d.drops { if reg.exists(dr.item) && rng.below(100) < dr.chance_pct as u32 { let n = rng.range(dr.min.max(1) as i32, dr.max.max(1) as i32) as u16; w.drop_item(at, ItemStack::new(dr.item, n), Vec3::new(rng.frange(-1.0, 1.0), 3.0, rng.frange(-1.0, 1.0))); } } }
            let ess = Thing::item(sym!("essence")); if reg.exists(ess) { w.drop_item(at, ItemStack::new(ess, 1), Vec3::new(0.0, 3.5, 0.0)); }
            impact(w, at, Vec3::ZERO, 80, DamageKind::Blunt, who, by, true);
        }
    }
    // those that rage when one of theirs falls
    let now = w.tick;
    let mut hit: ArrayVec<u32, 8> = ArrayVec::new();
    w.ents.for_near(at, 12.0, |_, o| { if !hit.is_full() && o.kind == EntKind::Creature && o.species == species && o.id != who && o.brain.state != State::Dead { hit.push(o.id.0); } });
    for id in hit { if let Some(m) = w.moves.mover_mut(EntityId(id)) && m.habit == Habit::Avenger && !m.enraged(now) { m.set(flag::GRIEF, true); m.enrage_until = now + 300; m.rage_pct = 40; m.next_at = now; if let Some(o) = w.ents.get_mut(EntityId(id)) { o.tint = 0xB0402E; } } }
}

fn zones(w: &mut World) {
    if w.moves.zones.is_empty() { return; }
    let now = w.tick;
    w.moves.zones.retain(|z| z.until > now);
    if !now.is_multiple_of(10) { return; }
    for i in 0..w.moves.zones.len() {
        let z = w.moves.zones[i]; let at = Vec3::from(z.at);
        if now.is_multiple_of(20) && hdist(at, w.player.pos) < 48.0 { w.fx(at + Vec3::Y * 0.2, if z.fx.is_some() { z.fx } else { sym!("smoke") }, z.color, 3); }
        let mut hit: ArrayVec<EntityId, 8> = ArrayVec::new();
        { let p = &w.player; if !p.dead && w.settings.mode == GameMode::Survival && hdist(p.pos, at) < z.r + 0.3 && (p.pos.y - at.y).abs() < 1.6 { hit.push(EntityId::PLAYER); } }
        w.ents.for_near(at, z.r + 0.5, |_, o| { if !hit.is_full() && o.is_being() && o.id != z.by && o.brain.state != State::Dead && o.species != z.species && o.kind == EntKind::Creature && (o.pos.y - at.y).abs() < 1.6 { hit.push(o.id); } });
        for id in hit {
            if id == EntityId::PLAYER && moves_player::dodging(w) { continue; }
            if z.dmg > 0 { w.hurt(id, z.dmg as u16, z.kind, EntityId::NONE); }
            if z.status != Status::None { apply_status(w, at, id, z.status, z.by); }
        }
    }
}
pub(crate) fn add_zone(w: &mut World, z: Zone) {
    if w.moves.zones.len() >= MAX_ZONES { w.moves.zones.remove(0); }
    let at = Vec3::from(z.at); let ticks = z.until.saturating_sub(w.tick).min(u16::MAX as u64) as u16;
    telegraph(w, z.by, MoveKind::Trail, at, Vec3::ZERO, z.r, 0.0, ticks, z.color);
    w.moves.zones.push(z);
}

fn waves(w: &mut World) {
    if w.moves.waves.is_empty() { return; }
    let now = w.tick;
    for i in 0..w.moves.waves.len() {
        let mut v = w.moves.waves[i];
        if now < v.starts { continue; }
        let at = Vec3::from(v.at); let (r0, r1) = (v.r, v.r + v.speed); v.r = r1;
        if now.is_multiple_of(2) && hdist(at, w.player.pos) < 56.0 { for a in 0..6 { let ang = a as f32 * 1.047 + r1 * 0.3; w.fx(at + Vec3::new(ang.cos() * r1, 0.15, ang.sin() * r1), sym!("dust"), v.color, 2); } }
        // the player: on the ground when the band passes under the feet
        { let p = &w.player; let d = hdist(p.pos, at);
          if !v.hit_player && !p.dead && w.settings.mode == GameMode::Survival && d >= r0 - 0.6 && d < r1 + 0.6 && (p.pos.y - at.y).abs() < 2.5 {
              v.hit_player = true;
              if p.on_ground && !moves_player::dodging(w) {
                  let push = push_vec(at, p.pos, v.push, 1.0);
                  w.moves.player.pending = Some(moves_player::Pending { by: v.by, push: push.into(), status: v.status, power: 60, kind: v.kind, mv: MoveKind::Shockwave as u8, tick: now });
                  w.hurt(EntityId::PLAYER, v.dmg.max(1), v.kind, v.by); w.moves.stats.landed += 1;
              } else { w.moves.stats.dodged += 1; w.moves.player.dodged_at = now; w.moves.player.dodged_mv = MoveKind::Shockwave as u8; }
          } }
        let mut hit: ArrayVec<(EntityId, Vec3), 8> = ArrayVec::new();
        w.ents.for_near(at, r1 + 0.6, |_, o| { let d = hdist(o.pos, at); if !hit.is_full() && d >= r0 && d < r1 && o.is_being() && o.id != v.by && o.species != v.species && o.kind == EntKind::Creature && o.brain.state != State::Dead && o.on_ground && (o.pos.y - at.y).abs() < 2.5 { hit.push((o.id, o.pos)); } });
        for (id, p) in hit { w.hurt(id, v.dmg.max(1), v.kind, v.by); let push = push_vec(at, p, v.push, 1.0); if let Some(o) = w.ents.get_mut(id) { o.vel += push / (1.0 + o.props.get(Prop::Mass) as f32 / 25.0); } }
        w.moves.waves[i] = v;
    }
    w.moves.waves.retain(|v| v.r < v.max);
}
pub(crate) fn add_wave(w: &mut World, v: Wave) {
    if w.moves.waves.len() >= MAX_WAVES { return; }
    let ticks = ((v.max - v.r) / v.speed.max(0.05)) as u16 + v.starts.saturating_sub(w.tick) as u16;
    telegraph(w, v.by, MoveKind::Shockwave, Vec3::from(v.at), Vec3::ZERO, v.speed, v.max, ticks, v.color);
    w.moves.waves.push(v);
}

/// Take back the blocks whose time is up (only where nobody changed them since).
fn temp(w: &mut World) {
    if w.moves.temp.is_empty() { return; }
    let now = w.tick; let mut left = 6;
    let mut i = 0;
    while i < w.moves.temp.len() && left > 0 {
        let t = w.moves.temp[i];
        if t.until > now { i += 1; continue; }
        if !w.is_loaded(t.pos) { i += 1; continue; }
        if w.get_cell(t.pos).block() == t.new.block() { w.set_cell(t.pos, t.old); left -= 1; }
        w.moves.temp.swap_remove(i);
    }
}
/// Take back every temporary block now (a fight ended).
pub(crate) fn clear_temp(w: &mut World) { let now = w.tick; for (i, t) in w.moves.temp.iter_mut().enumerate() { t.until = t.until.min(now + 20 + i as u64 / 4); } }

/// Forget the fight state of creatures that are gone or long at peace.
fn sweep(w: &mut World) {
    let now = w.tick;
    let mut i = 0;
    while i < w.moves.movers.len() {
        let m = &w.moves.movers[i]; let id = EntityId(m.id);
        let keep = match w.ents.get(id) { Some(e) => e.brain.state != State::Dead && (m.has(flag::BOSS | flag::NEMESIS) || m.elite.is_some() || m.cur.is_some() || now < m.seen + 600), None => false };
        if keep { i += 1; continue; }
        let m = w.moves.movers.remove(i);
        if m.speed_add > 0 && let Some(e) = w.ents.get_mut(id) { e.props.set(Prop::Speed, e.props.get(Prop::Speed).saturating_sub(m.speed_add)); e.tint = m.base_tint; }
    }
}

// ---------------------------------------------------------------- elites

/// Night and the deep places make a few creatures into something worse. Looked at once, when they appear.
fn promote(w: &mut World) {
    let first = w.moves.seen_id; let next = w.ents.next_id; w.moves.seen_id = next;
    if first == 0 || first >= next || w.settings.mode != GameMode::Survival || w.time.day < 1 { return; }
    let l = lib(); if l.elites.is_empty() { return; }
    let alive = w.moves.movers.iter().filter(|m| m.elite.is_some()).count();
    if alive >= 3 { return; }
    let night = w.time.is_night();
    let pct = match w.settings.difficulty { Difficulty::Gentle => 50, Difficulty::Fair => 100, Difficulty::Hard => 150, Difficulty::Brutal => 200 };
    let mut pick: Option<(EntityId, usize)> = None;
    let start = w.ents.list.partition_point(|e| e.id.0 < first);
    for e in &w.ents.list[start..] {
        if !e.alive || e.kind != EntKind::Creature || e.brain.has(bit::BABY) || e.owner.0 != 0 || e.persist { continue; }
        let Some(k) = w.creatures.kinds.get(e.def as usize) else { continue };
        if k.dmg == 0 || k.bits & entity::K_GIANT != 0 || l.boss_of(e.species).is_some() || (e.props.get(Prop::Aggressive) < 50 && k.cat == entity::CAT_GRAZER) { continue; }
        let p = e.block_pos();
        let deep = !w.sees_sky(p) && w.light_raw(p) >> 4 < 4;
        let dungeon = deep && w.generator.structure_at(p).is_some();
        if !(night || deep) { continue; }
        let mut rng = Rng::new(w.seed, e.id.0 as u64, 0x656c69, 1);
        if rng.below(10_000) >= (if dungeon { 2000 } else if deep { 900 } else { 600 }) * pct / 100 { continue; }
        let wts: ArrayVec<u32, 32> = l.elites.iter().take(32).map(|d| if d.needs.iter().all(|(pr, v)| e.props.get(*pr) >= *v) { d.weight as u32 } else { 0 }).collect();
        if let Some(i) = rng.weighted(&wts) { pick = Some((e.id, i)); break; }
    }
    if let Some((id, i)) = pick { make_elite(w, id, l.elites[i].key); }
}

/// Turn a creature into the named elite. Also used by tests and the Director's hook (`Recorded`-free: call it).
pub fn make_elite(w: &mut World, id: EntityId, key: Sym) -> bool {
    let Some(d) = lib().elite(key) else { return false };
    let Some(k) = w.ents.get(id).and_then(|e| kind_of(w, e)) else { return false };
    let Some(ix) = entity::with_entity(w, id, |w, e| ensure(w, e, &k)).flatten() else { return false };
    let Some(e) = w.ents.get_mut(id) else { return false };
    e.props.set(Prop::Size, (e.props.get(Prop::Size) + d.size).min(100)); if d.glow > 0 { e.props.set(Prop::Glow, e.props.get(Prop::Glow).max(d.glow)); }
    e.props.set(Prop::Aggressive, e.props.get(Prop::Aggressive).max(80));
    if d.tint != 0 { e.tint = d.tint; }
    let was = e.hp_max; entity::refresh_body(e, &k); if e.hp_max == was { e.hp = e.hp_max; }
    let tint = e.tint; let at = e.pos;
    let m = &mut w.moves.movers[ix];
    m.elite = d.key; m.tough = d.tough.max(100); m.bite = d.bite.max(100); m.gap = 45; m.base_tint = tint; m.poise_max = m.poise_max * 3 / 2;
    for a in &d.adds { m.add_move(*a); }
    w.moves.stats.elites += 1;
    w.fx(at + Vec3::Y, if d.aura.is_some() { d.aura } else { sym!("glow_motes") }, d.color, 10);
    true
}

/// What you see around an elite, a shielded or an enraged creature.
fn auras(w: &mut World) {
    let now = w.tick; let pp = w.player.pos;
    for i in 0..w.moves.movers.len() {
        let m = &w.moves.movers[i];
        let (elite, shield, rage) = (m.elite, now < m.shield_until, m.enraged(now));
        if elite.is_none() && !shield && !rage { continue; }
        let Some(e) = w.ents.get(EntityId(m.id)) else { continue };
        if e.tier != 0 || hdist(e.pos, pp) > 40.0 { continue; }
        let (at, h) = (e.pos, e.height);
        if shield && now.is_multiple_of(20) { let r = e.half_w + 0.8; let left = (w.moves.movers[i].shield_until - now).min(20) as u16; telegraph(w, EntityId(w.moves.movers[i].id), MoveKind::Shield, at, Vec3::ZERO, r, 0.0, left, 0xD9D2B0); }
        if rage && now.is_multiple_of(20) { w.fx(at + Vec3::Y * h, sym!("anger"), 0xB0402E, 2); }
        if elite.is_some() && now.is_multiple_of(20) && let Some(d) = lib().elite(elite) { w.fx(at + Vec3::Y * h * 0.6, if d.aura.is_some() { d.aura } else { sym!("glow_motes") }, d.color, 3); }
    }
}

/// "Ashen Wolf" for an elite, else None.
pub fn elite_name(w: &World, id: EntityId) -> Option<(String, String)> {
    let m = w.moves.mover(id)?; let d = lib().elite(m.elite)?; let e = w.ents.get(id)?;
    Some((format!("{} {}", d.title, w.reg.name(Thing::creature(e.species))), d.line.clone()))
}
