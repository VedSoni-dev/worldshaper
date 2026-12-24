//! Engine state and the per-tick driver. Generic over `Sim` so that it runs against the real `World`
//! (adapter in rules.rs) and against the small test world (rules/testworld.rs).
use super::{eval, index::*};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, VecDeque}, sync::Arc};
use ws_types::{glam::Vec3, limits as l, rng::{hash2, mix}, *};

/// Block mask bits above the 25 trigger bits.
pub const BIT_NATIVE: u32 = 1 << 31;
pub const BIT_FLUID: u32 = 1 << 30;
pub const BIT_LOOSE: u32 = 1 << 29;
/// Has the Charged property: a permanent charge source.
pub const BIT_SOURCE: u32 = 1 << 28;
/// Slab, stairs, door or ladder: the level nibble holds its facing and must be left alone.
pub const BIT_ORIENT: u32 = 1 << 27;

/// Cell reads spent on `Near`, `Ring`, `RandomNear` and signal scans per tick. Past it they find nothing.
pub const PROBES_PER_TICK: u32 = 40_000;
/// Sections a world-wide trigger (day phase, weather, counter) visits per tick while it sweeps block hosts.
pub const SWEEP_SECTIONS_PER_TICK: usize = 4;
/// Block hosts one section or one signal delivers to.
pub const HOSTS_PER_DELIVERY: usize = 64;
pub const FIRE_CELLS_PER_TICK: usize = 512;
pub const FALL_CELLS_PER_TICK: usize = 1024;
pub const WATER_ACTIVE_CAP: usize = 65_536;
pub const FIRE_ACTIVE_CAP: u32 = 16_384;
pub const FIRE_REGION_CAP: u32 = 4096;
/// Ticks between support checks of a charged cell.
pub const CHARGE_CHECK: u64 = 6;
const GLOBAL_CAP: u32 = l::GLOBAL_UNITS_PER_SEC;
/// Bucket units per token: 1200 ticks per minute x 16, so that fatigue can halve the refill four times exactly.
const TOKEN: u32 = 1200 * 16;
/// Section lanes refill fully in 1200 ticks.
const LANE: u32 = 1200;
const SEC_REFILL_TICKS: u64 = 1200;
/// Running cooldowns kept at once (cell rules keep one per cell).
pub(crate) const COOLDOWNS: usize = 65_536;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Change { pub pos: BlockPos, pub old: Cell, pub new: Cell }

/// Anything a rule can be hosted by or act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
pub enum Subject {
    #[default] None,
    Cell(BlockPos),
    Ent(EntityId),
    /// An item in someone's hands; `item` indexes `Registry::items`.
    Held { holder: EntityId, item: u16 },
    Spell { caster: EntityId, spell: u16 },
}
impl Subject {
    pub fn ent(self) -> Option<EntityId> { if let Subject::Ent(e) = self { Some(e) } else { None } }
    /// The living thing behind it: the entity, the holder or the caster.
    pub fn actor(self) -> EntityId { match self { Subject::Ent(e) => e, Subject::Held { holder, .. } => holder, Subject::Spell { caster, .. } => caster, _ => EntityId::NONE } }
    pub fn key(self) -> u64 {
        match self {
            Subject::None => 0, Subject::Cell(p) => cell_key(p), Subject::Ent(e) => e.0 as u64,
            Subject::Held { holder, item } => holder.0 as u64 | (item as u64) << 32 | 1 << 62,
            Subject::Spell { caster, spell } => caster.0 as u64 | (spell as u64) << 32 | 1 << 61,
        }
    }
}

/// What the engine needs to know about an entity (or the player).
#[derive(Clone, Copy, Debug)]
pub struct EntRef {
    pub id: EntityId, pub kind: Kinds,
    /// Index into `Registry::species` (creatures, villagers) or `Registry::items` (dropped items).
    pub def: u16,
    pub key: Sym,
    /// Feet.
    pub pos: Vec3,
    pub facing: Vec3,
    pub props: Props, pub flags: u8, pub hp: u16, pub hp_max: u16,
    pub owner: EntityId, pub target: EntityId, pub holding: Thing,
}
impl EntRef { #[inline] pub fn cell(&self) -> BlockPos { BlockPos::from_vec(self.pos) } }

/// A trigger that happened, with the payload the matching `Trigger` variant is compared against.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Trig {
    RandomTick, Every, Placed, Broken, NeighborChanged, Touched, Hit, Strikes, Used, Eaten, Ate, FlagSet(Flag), FlagCleared(Flag), LevelMax,
    Born, Hurt, Died, Killed, Sees, Hears(u8), DayPhase(Phase), Weather(WeatherKind), Counter { key: CounterKey, old: i32, new: i32 }, Spoken(Sym), Signal(Sym),
}
impl Trig {
    pub const fn index(&self) -> usize {
        use Trig::*;
        match self { RandomTick => 0, Every => 1, Placed => 2, Broken => 3, NeighborChanged => 4, Touched => 5, Hit => 6, Strikes => 7, Used => 8, Eaten => 9, Ate => 10, FlagSet(_) => 11, FlagCleared(_) => 12, LevelMax => 13, Born => 14, Hurt => 15, Died => 16, Killed => 17, Sees => 18, Hears(_) => 19, DayPhase(_) => 20, Weather(_) => 21, Counter { .. } => 22, Spoken(_) => 23, Signal(_) => 24 }
    }
    /// From `Trigger::index()`; payload-carrying kinds take it from `flag` (a `Flag` bit) or are given neutral values.
    pub fn from_index(i: u8, flag: u8) -> Option<Trig> {
        use Trig::*;
        let f = match flag { 2 => Flag::Wet, 4 => Flag::Charged, 8 => Flag::Hexed, _ => Flag::Burning };
        Some(match i { 0 => RandomTick, 1 => Every, 2 => Placed, 3 => Broken, 4 => NeighborChanged, 5 => Touched, 6 => Hit, 7 => Strikes, 8 => Used, 9 => Eaten, 10 => Ate, 11 => FlagSet(f), 12 => FlagCleared(f), 13 => LevelMax,
            14 => Born, 15 => Hurt, 16 => Died, 17 => Killed, 18 => Sees, 19 => Hears(flag), 23 => Spoken(Sym::NONE), _ => return None })
    }
}

/// One queued trigger. `host == None` is a broadcast: to everything within `r` of `pos`, or (r = 0) to the
/// region of `pos` when `region` is set, else to the whole simulated area.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ev {
    pub trig: Trig, pub host: Subject, pub other: Subject, pub target: Subject, pub pos: BlockPos,
    /// Definition slot to use when the host no longer exists (broken block, dead creature). u32::MAX = look it up.
    pub slot: u32,
    /// The same for `other` (the creature that was killed).
    pub oslot: u32,
    /// Definition slot of a thing that took part besides `other` (what was eaten). u32::MAX = none.
    pub thing: u32,
    pub r: u8, pub region: bool, pub depth: u8,
}
impl Ev {
    pub fn on(trig: Trig, host: Subject, pos: BlockPos) -> Ev { Ev { trig, host, other: Subject::None, target: Subject::None, pos, slot: u32::MAX, oslot: u32::MAX, thing: u32::MAX, r: 0, region: false, depth: 0 } }
    pub fn cell(trig: Trig, pos: BlockPos) -> Ev { Ev::on(trig, Subject::Cell(pos), pos) }
    pub fn all(trig: Trig) -> Ev { Ev::on(trig, Subject::None, BlockPos::default()) }
    pub fn area(trig: Trig, pos: BlockPos, r: u8) -> Ev { Ev { r: r.max(1), ..Ev::on(trig, Subject::None, pos) } }
    pub fn by(mut self, other: Subject) -> Ev { self.other = other; self }
    pub fn aim(mut self, target: Subject) -> Ev { self.target = target; self }
    pub fn slot(mut self, slot: u32) -> Ev { self.slot = slot; self }
    pub fn oslot(mut self, slot: u32) -> Ev { self.oslot = slot; self }
    pub fn thing(mut self, slot: u32) -> Ev { self.thing = slot; self }
    pub fn depth(mut self, d: u8) -> Ev { self.depth = d; self }
}

/// The world as the rule engine sees it. Everything the engine reads or changes goes through here.
pub trait Sim {
    fn tick(&self) -> u64;
    fn seed(&self) -> u64;
    fn toggles(&self) -> RuleToggles;
    /// 100 = unchanged.
    fn dial(&self, d: Dial) -> u32;
    /// Is it this phase of the day right now (broad phases and the short ones: Noon, Midnight, Moonrise)?
    fn is_phase(&self, p: Phase) -> bool;
    fn weather(&self) -> WeatherKind;
    fn biome(&self, x: i32, z: i32) -> Sym;
    /// 0..=15 combined for the time of day.
    fn light(&self, p: BlockPos) -> u8;
    /// Sky in the high nibble, block light in the low nibble, not scaled by the time of day.
    fn light_raw(&self, p: BlockPos) -> u8;
    /// The places where some law changes properties locally (`LawScope::Region` / `Sphere` with PropMods). Appends to `out`.
    fn scopes(&self, _out: &mut Vec<LawScope>) {}
    /// Apply those laws to the effective properties of block `b` standing at `at`.
    fn scoped_props(&self, _at: BlockPos, _b: BlockId, _props: &mut Props) {}

    /// AIR when not loaded.
    fn cell(&self, p: BlockPos) -> Cell;
    fn loaded(&self, p: BlockPos) -> bool;
    /// True when the voxel changed. Every change, by anyone, must come back through `drain_changes`.
    fn set_cell(&mut self, p: BlockPos, c: Cell) -> bool;
    /// Voxel edits since the last call, in order. Appends to `out`.
    fn drain_changes(&mut self, out: &mut Vec<Change>);
    /// Cells of one loaded section by local index. False when the section is not loaded.
    fn section_cells(&self, s: SectionPos, idx: &[u16], out: &mut [Cell]) -> bool;
    /// Distinct cells with counts, in a deterministic order. Appends to `out`.
    fn section_palette(&self, s: SectionPos, out: &mut Vec<(Cell, u32)>) -> bool;
    fn section_count(&self, s: SectionPos, b: BlockId) -> u32;
    /// All 32768 cells in `local_index` order.
    fn section_unpack(&self, s: SectionPos, out: &mut [Cell]) -> bool;
    /// Columns that get block ticks, sorted. Appends to `out`.
    fn tick_columns(&self, out: &mut Vec<ColumnPos>);

    /// Entities and the player.
    fn ent(&self, id: EntityId) -> Option<EntRef>;
    /// Everything alive incl. the player, ascending id: (id, kind, def). Appends to `out`.
    fn ents(&self, out: &mut Vec<(EntityId, Kinds, u16)>);
    /// Ids within `r` metres, in a deterministic order, at most `max`. Appends to `out`.
    fn near(&self, at: Vec3, r: f32, max: usize, out: &mut Vec<EntityId>);
    fn species_count(&self, def: u16) -> u32;
    fn creature_count(&self) -> u32;
    fn set_ent_flag(&mut self, id: EntityId, f: Flag, on: bool) -> bool;
    fn set_ent_prop(&mut self, id: EntityId, p: Prop, v: u8);
    fn hurt(&mut self, id: EntityId, amount: u16, kind: DamageKind, by: EntityId);
    fn heal(&mut self, id: EntityId, amount: u16);
    /// Direction times force (0..=100).
    fn push(&mut self, id: EntityId, impulse: Vec3);
    fn teleport(&mut self, id: EntityId, to: Vec3);
    fn goal(&mut self, id: EntityId, goal: GoalKind, target: EntityId, at: BlockPos, ticks: u16);
    /// Gone without death, drops or events.
    fn remove(&mut self, id: EntityId);
    fn transform(&mut self, id: EntityId, into: Sym) -> bool;
    /// One creature. None at a cap. The world raises `Born`.
    fn spawn(&mut self, species: Sym, at: Vec3, parent: EntityId) -> Option<EntityId>;
    fn drop_item(&mut self, at: Vec3, thing: Thing, count: u16);
    /// The block's own drops, as if dug by hand.
    fn drop_loot(&mut self, at: BlockPos, block: BlockId);
    /// Remove one of `item` from what `holder` holds.
    fn take_held(&mut self, holder: EntityId, item: Sym) -> bool;

    fn feel(&mut self, who: EntityId, mood: Mood, delta: i8);
    fn remember(&mut self, who: EntityId, fact: Sym, about: Subject, at: BlockPos);
    fn set_weather(&mut self, kind: WeatherKind, ticks: u16);
    fn fx(&mut self, at: BlockPos, fx: Sym, sound: Sym);
    fn say(&mut self, who: Subject, at: BlockPos, line: Sym);
    /// A fact for the ledger, minds, Director and audio.
    fn emit(&mut self, at: BlockPos, actor: EntityId, kind: EventKind);
    fn history(&mut self, title: String, text: String, at: BlockPos, thing: Sym);
    /// A loose block starts to fall: take it out of the grid and let it fall as a body the player can watch.
    /// False = not here (too far away, too many already): the engine then moves it cell by cell.
    fn fall_entity(&mut self, _at: BlockPos, _c: Cell, _up: bool) -> bool { false }
    /// How many such bodies are in flight.
    fn falling_bodies(&self) -> u32 { 0 }
    /// Blocks of a grown tree rooted at `at` (the sapling's cell), trunk first.
    fn tree(&self, tree: u16, at: BlockPos, out: &mut Vec<(BlockPos, BlockId)>);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane { Rule, Native }

/// Counters of the tick in progress plus running totals. Deterministic (operation counts, never time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    // this tick
    pub evals: u32, pub fired: u32, pub events: u32, pub edits: u32, pub picks: u32, pub probes: u32,
    pub water: u32, pub fire: u32, pub falling: u32,
    // gauges
    pub queued_events: u32, pub water_active: u32, pub water_backlog: u32, pub burning: u32, pub sections: u32, pub ticking: u32, pub sweeps: u32,
    // totals
    pub dropped_events: u64, pub refused_edits: u64, pub skipped_picks: u64, pub denied_rule: u64, pub denied_region: u64, pub denied_global: u64,
    pub ignitions: u64, pub spreads: u64, pub runaways: u32, pub explosions: u64,
}

/// Budget of one rule. `acc` is in 1/19200 tokens so that refill needs no fractions.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Bucket {
    pub acc: u32, pub tick: u64, pub init: bool, pub fatigue: u8, pub runaway: bool, pub told: bool,
    /// Last tick the bucket ran dry or refused a charge (anything else is a quiet tick).
    pub pressed: u64,
    /// Tick fatigue reached 4.
    pub held: u64,
}
impl Bucket { pub fn tokens(&self) -> u32 { self.acc / TOKEN } }

/// Personal property changes made by `Effect::ModProp`.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Mods { /** (prop index, total drift) of permanent changes */ pub perm: Vec<(u8, i8)>, /** timed changes still running */ pub timed: u8 }

/// Everything that is saved and hashed. Ordered containers only.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub buckets: BTreeMap<u64, Bucket>,
    /// (scope, scope key, id) -> value.
    pub counters: BTreeMap<(u8, i64, Sym), i32>,
    /// Rules taught to an entity, by rule name.
    pub learned: BTreeMap<u32, Vec<Sym>>,
    pub mods: BTreeMap<u32, Mods>,
    /// (expiry tick, entity, prop index, sequence) -> delta to take back.
    pub timed: BTreeMap<(u64, u32, u8, u32), i8>,
    pub timed_seq: u32,
    pub global: u32, pub global_tick: u64,
    pub runaways: u32,
    /// Entities whose Born / Died triggers already ran.
    pub born: Vec<u32>, pub died: Vec<u32>,
    /// Tick at which a column was last dropped, for the catch-up when it comes back.
    pub left: BTreeMap<(i32, i32), u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Sec {
    pub pos: SectionPos, pub key: u64, pub live: bool,
    /// Any palette entry with a RandomTick rule, a native tick property or a flag.
    pub ticking: bool,
    /// Union of the block masks in the palette (never shrinks until the next recheck).
    pub mask: u32,
    pub rule_acc: u32, pub nat_acc: u32, pub tick: u64,
}

/// 64 slots of cells to revisit, one slot per tick (performance.md section 10). A cell is in the wheel at
/// most once; the byte rides along (cells fallen, etc).
#[derive(Clone, Default)]
pub(crate) struct Wheel { slots: Vec<Vec<BlockPos>>, pub queued: FxHashMap<BlockPos, u8> }
impl Wheel {
    fn ensure(&mut self) { if self.slots.is_empty() { self.slots = vec![Vec::new(); 64]; } }
    pub fn len(&self) -> usize { self.queued.len() }
    /// Queue `p` to be visited `delay` ticks from now (1..=63). False when full.
    pub fn push(&mut self, now: u64, delay: u64, p: BlockPos, tag: u8, cap: usize) -> bool {
        if self.queued.contains_key(&p) { return true; }
        if self.queued.len() >= cap { return false; }
        self.ensure();
        self.queued.insert(p, tag);
        self.slots[((now + delay.clamp(1, 63)) & 63) as usize].push(p);
        true
    }
    /// The cells due now. Give the vector back with `done`.
    pub fn take(&mut self, now: u64) -> Vec<BlockPos> { self.ensure(); std::mem::take(&mut self.slots[(now & 63) as usize]) }
    /// Remove a due cell from the bookkeeping and return its tag.
    pub fn pop(&mut self, p: BlockPos) -> u8 { self.queued.remove(&p).unwrap_or(0) }
    /// `rest` were due but over the cap: they go first in the next slot.
    /// Slot by slot with each cell's tag, for the save.
    pub fn snapshot(&self) -> Vec<Vec<(BlockPos, u8)>> { self.slots.iter().map(|s| s.iter().map(|p| (*p, self.queued.get(p).copied().unwrap_or(0))).collect()).collect() }
    pub fn restore(v: Vec<Vec<(BlockPos, u8)>>) -> Wheel {
        let mut w = Wheel::default();
        if v.len() != 64 { return w; }
        w.ensure();
        for (i, slot) in v.into_iter().enumerate() { for (p, tag) in slot { if w.queued.len() < WATER_ACTIVE_CAP && w.queued.insert(p, tag).is_none() { w.slots[i].push(p); } } }
        w
    }
    pub fn done(&mut self, now: u64, mut due: Vec<BlockPos>, from: usize) {
        if from < due.len() { let next = &mut self.slots[((now + 1) & 63) as usize]; next.splice(0..0, due.drain(from..)); }
        due.clear();
        let slot = &mut self.slots[(now & 63) as usize];
        if slot.is_empty() { *slot = due; }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EditOp { Block(BlockId), Flag(Flag, bool), Level(i8), Break { drop: bool } }
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edit { key: u64, idx: u16, seq: u32, inv: u32, pos: BlockPos, op: EditOp, by: Subject }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boom { pub pos: BlockPos, pub r: u8, pub power: u8, pub depth: u8, pub by: EntityId, pub paid: bool, pub tries: u8 }

#[derive(Clone, Copy, Debug)]
struct Sweep { ev: Ev, cursor: usize }

/// One section's budget lanes and tick flags, as saved.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct SecSave { pub pos: SectionPos, pub mask: u32, pub ticking: bool, pub rule_acc: u32, pub nat_acc: u32, pub tick: u64 }
/// Everything that is under way: queued triggers, sweeps, the wheels of cells to revisit, pending explosions.
/// Saved with `Saved`, so that a loaded world goes on exactly as if it had never been saved.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Queues {
    pub events: Vec<Ev>, pub sweeps: Vec<(Ev, u32)>,
    /// water, fire, falling, charge hop, charge check, charge source: 64 slots each of (cell, tag).
    pub wheels: Vec<Vec<Vec<(BlockPos, u8)>>>,
    pub every: Vec<Vec<(BlockPos, u64)>>,
    pub booms: Vec<Boom>, pub boom_waiting: bool, pub matured: Vec<BlockPos>, pub water_slow: bool,
    pub scan_q: Vec<SectionPos>, pub catch_q: Vec<(SectionPos, u64)>, pub rt_cursor: u32,
    pub secs: Vec<SecSave>, pub stale: bool, pub rescan: bool,
    /// Signals rules emitted this tick: they are also world facts, and must not come back in as triggers.
    pub emitted: Vec<(Sym, BlockPos)>,
    /// Running cooldowns, sorted: ((cooldown owner, rule uid), first tick it may run again).
    pub cool: Vec<((u64, u64), u64)>,
}

/// Effective properties of a block where it stands: the registry's, or a local copy changed by laws that hold there.
pub(crate) enum Pr<'a> { G(&'a Props), L(Props) }
impl std::ops::Deref for Pr<'_> { type Target = Props; #[inline] fn deref(&self) -> &Props { match self { Pr::G(p) => p, Pr::L(p) => p } } }

/// Per-tick copy of the settings the natives read.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub now: u64, pub seed: u64, pub weather: WeatherKind,
    pub fire_spreads: bool, pub water_flows: bool, pub plants_grow: bool, pub creations_spread: bool,
    /// Dials in percent.
    pub growth: u32, pub fire: u32, pub decay: u32, pub reach: u32,
}
impl Default for Env {
    fn default() -> Self { Env { now: 0, seed: 0, weather: WeatherKind::Clear, fire_spreads: true, water_flows: true, plants_grow: true, creations_spread: true, growth: 100, fire: 100, decay: 100, reach: 100 } }
}

#[derive(Clone, Default)]
pub struct Engine {
    pub sv: Saved,
    pub ix: SharedIndex,
    pub env: Env,
    pub stats: Stats,
    // sections
    pub(crate) secs: Vec<Sec>,
    pub(crate) sec_ix: FxHashMap<SectionPos, u32>,
    sec_free: Vec<u32>,
    order: Vec<u32>, tick_cols: Vec<ColumnPos>, order_dirty: bool, rt_cursor: usize,
    scan_q: VecDeque<SectionPos>,
    pub(crate) catch_q: VecDeque<(SectionPos, u64)>,
    /// Cells of each block over all active sections.
    pub census: Vec<u32>,
    pub(crate) burning: u32,
    pub(crate) burning_in: FxHashMap<RegionId, u32>,
    // triggers waiting for the next rule phase
    events: VecDeque<Ev>, incoming: Vec<Ev>, sweeps: Vec<Sweep>,
    // deferred voxel edits of the rule phase
    edits: Vec<Edit>, seq: u32, pub(crate) inv: u32,
    // things to revisit
    pub(crate) water: Wheel, pub(crate) fire: Wheel, pub(crate) fall: Wheel, pub(crate) hop: Wheel, pub(crate) chk: Wheel, pub(crate) src: Wheel,
    every: Vec<Vec<(BlockPos, u64)>>, every_set: FxHashSet<BlockPos>,
    pub(crate) booms: Vec<Boom>,
    pub(crate) emitted: Vec<(Sym, BlockPos)>,
    /// (cooldown owner, rule uid) -> first tick it may run again. Looked up only, never walked in order.
    pub(crate) cool: FxHashMap<(u64, u64), u64>,
    pub(crate) boom_waiting: bool,
    pub(crate) matured: Vec<BlockPos>,
    pub(crate) water_slow: bool,
    /// (tick, loose blocks in flight as bodies), counted once per tick.
    pub(crate) bodies: (u64, u32),
    // per tick
    /// Take Born, Died and Killed from the world's fact list (off when the creature code raises them itself).
    pub lifecycle_from_events: bool,
    /// The index was recompiled: section masks are refreshed at the start of the next rule phase.
    stale: bool, rescan: bool,
    /// Freshly loaded from a save: the first compile and the restored columns must not rescan or recount.
    from_save: bool, restored: BTreeMap<SectionPos, SecSave>,
    /// Where laws change properties locally, refreshed every tick.
    pub(crate) scopes: Vec<LawScope>,
    /// Count per rule uid: got past trigger and chance, fired, effects that did something (law audit; off by default).
    pub audit: bool, pub hits: BTreeMap<u64, [u32; 3]>,
    /// Properties of villagers and of the player for the next compile (set by the world).
    pub people: People,
    pub(crate) starved: bool, pub(crate) fizzles: u8, notes: u8,
    /// A scan ran into the probe budget: the rule being evaluated cannot know and does not fire.
    pub(crate) scan_cut: bool,
    /// Copies queued by Spread this tick that the census has not seen yet.
    pub(crate) copies: u32,
    spawn_tick: u64, spawned: Vec<(u16, SectionPos)>,
    news: Vec<u64>,
    // scratch, reused
    pub(crate) pal: Vec<(Cell, u32)>, pub(crate) buf: Vec<Cell>, pub(crate) ids: Vec<EntityId>, list: Vec<(EntityId, Kinds, u16)>,
    pub(crate) changes: Vec<Change>, cols: Vec<ColumnPos>, pub(crate) shape: Vec<(BlockPos, BlockId)>, hosts: Vec<(BlockPos, Cell)>,
}

#[inline] pub fn cell_key(p: BlockPos) -> u64 { 1 << 63 | ((p.y as u64 & 0x1FF) << 42) | (((p.z + WORLD_LIMIT) as u64 & 0x1F_FFFF) << 21) | ((p.x + WORLD_LIMIT) as u64 & 0x1F_FFFF) }
fn spread_bits(v: u32) -> u64 { let mut x = v as u64 & 0xFFFF_FFFF; x = (x | x << 16) & 0x0000_FFFF_0000_FFFF; x = (x | x << 8) & 0x00FF_00FF_00FF_00FF; x = (x | x << 4) & 0x0F0F_0F0F_0F0F_0F0F; x = (x | x << 2) & 0x3333_3333_3333_3333; (x | x << 1) & 0x5555_5555_5555_5555 }
/// Morton order over columns, then height.
#[inline] pub fn sec_key(s: SectionPos) -> u64 { ((spread_bits((s.x + (1 << 20)) as u32) | spread_bits((s.z + (1 << 20)) as u32) << 1) << 3) | (s.y as u64 & 7) }
#[inline] pub fn roll(seed: u64, tick: u64, key: u64, salt: u64) -> u64 { hash2(hash2(seed, tick), hash2(key, salt)) }
#[inline] pub fn region_key(r: RegionId) -> i64 { ((r.x as i64) << 32) | (r.z as u32 as i64) }

/// Bring a bucket up to date: fatigue fades after quiet time, the refill is halved per step of fatigue, and
/// fatigue 4 held for 12 000 ticks is a runaway. Returns (became a runaway, stopped being one).
fn touch(b: &mut Bucket, now: u64, cap: u32, regen: u32) -> (bool, bool) {
    if !b.init { *b = Bucket { acc: cap * TOKEN, tick: now, init: true, pressed: now, ..*b }; }
    let mut cleared = false;
    while b.fatigue > 0 && now.saturating_sub(b.pressed) >= 6000 { b.fatigue -= 1; b.pressed += 6000; if b.fatigue == 0 && b.runaway { b.runaway = false; cleared = true; } }
    let dt = now.saturating_sub(b.tick);
    b.acc = (b.acc as u64 + dt.min(1 << 20) * ((regen * 16) >> b.fatigue) as u64).min((cap * TOKEN) as u64) as u32;
    b.tick = now;
    let became = b.fatigue >= 4 && !b.runaway && now.saturating_sub(b.held) >= 12_000;
    if became { b.runaway = true; }
    (became, cleared)
}
/// The bucket just ran dry: one more step of fatigue.
fn emptied(b: &mut Bucket, now: u64) {
    b.pressed = now;
    if b.fatigue < 4 { b.fatigue += 1; if b.fatigue == 4 { b.held = now; } }
}

impl Engine {
    pub fn new() -> Engine { Engine::default() }
    /// Loaded and not compiled yet.
    pub fn from_save(&self) -> bool { self.from_save }

    // ------------------------------------------------------------ registry and laws
    /// Recompile after any definition or law change. Budgets, cooldowns and queues survive.
    pub fn compile(&mut self, reg: Arc<Registry>, laws: &[Law]) {
        let new = RuleIndex::compile(reg, laws, &self.people);
        // cells that host an `Every` rule or are charge sources are found by scanning: only when that set moved
        let keep = 1 << T_EVERY | BIT_SOURCE;
        let moved = (0..new.nb.max(self.ix.nb)).any(|b| (new.mask_block(BlockId(b as u16)) ^ self.ix.mask_block(BlockId(b as u16))) & keep != 0);
        self.ix = SharedIndex(Arc::new(new));
        if self.census.len() < self.ix.nb as usize { self.census.resize(self.ix.nb as usize, 0); }
        // the first compile after a load sees the definitions the save was made with: nothing to refresh
        if self.from_save { self.from_save = false; } else { self.stale = true; self.rescan |= moved; }
        self.sanitize();
    }
    /// Clamp loaded state so that a hostile save cannot break invariants.
    pub fn sanitize(&mut self) {
        let sv = &mut self.sv;
        for b in sv.buckets.values_mut() { b.fatigue = b.fatigue.min(4); b.acc = b.acc.min(l::BUDGET_CAP as u32 * TOKEN); }
        while sv.buckets.len() > 8192 { sv.buckets.pop_last(); }
        while sv.counters.len() > 8192 { sv.counters.pop_last(); }
        while sv.learned.len() > l::ENTITIES { sv.learned.pop_last(); }
        for v in sv.learned.values_mut() { v.truncate(4); }
        while sv.mods.len() > 4 * l::ENTITIES { sv.mods.pop_last(); }
        for m in sv.mods.values_mut() { m.perm.truncate(8); m.perm.retain(|x| (x.0 as usize) < PROP_COUNT); for x in &mut m.perm { x.1 = x.1.clamp(-60, 60); } m.timed = m.timed.min(8); }
        while sv.timed.len() > 8 * l::ENTITIES { sv.timed.pop_last(); }
        sv.global = sv.global.min(GLOBAL_CAP);
        sv.runaways = sv.buckets.values().filter(|b| b.runaway).count() as u32;
        sv.born.sort_unstable(); sv.born.dedup(); sv.born.truncate(4 * l::ENTITIES);
        sv.died.sort_unstable(); sv.died.dedup(); sv.died.truncate(4 * l::ENTITIES);
        while sv.left.len() > 4096 { sv.left.pop_first(); }
    }

    /// What is under way, for the save.
    pub fn queues(&self) -> Queues {
        let mut secs: Vec<SecSave> = self.secs.iter().filter(|s| s.live).map(|s| SecSave { pos: s.pos, mask: s.mask, ticking: s.ticking, rule_acc: s.rule_acc, nat_acc: s.nat_acc, tick: s.tick }).collect();
        secs.sort_unstable_by_key(|s| s.pos);
        Queues {
            events: self.events.iter().chain(&self.incoming).copied().collect(), sweeps: self.sweeps.iter().map(|s| (s.ev, s.cursor as u32)).collect(),
            wheels: [&self.water, &self.fire, &self.fall, &self.hop, &self.chk, &self.src].iter().map(|w| w.snapshot()).collect(),
            every: self.every.clone(), booms: self.booms.clone(), boom_waiting: self.boom_waiting, matured: self.matured.clone(), water_slow: self.water_slow,
            scan_q: self.scan_q.iter().copied().collect(), catch_q: self.catch_q.iter().copied().collect(), rt_cursor: self.rt_cursor as u32,
            secs, stale: self.stale, rescan: self.rescan, emitted: self.emitted.clone(),
            cool: { let mut v: Vec<_> = self.cool.iter().map(|(k, r)| (*k, *r)).collect(); v.sort_unstable(); v },
        }
    }
    /// An engine that continues from saved state. Sizes are clamped: the bytes may be hostile.
    pub fn from_saved(sv: Saved, mut q: Queues) -> Engine {
        let mut e = Engine { sv, from_save: true, ..Engine::default() };
        q.events.truncate(2 * l::EVENTS_PER_TICK);
        e.events = q.events.into();
        e.sweeps = q.sweeps.into_iter().take(8).map(|(ev, c)| Sweep { ev, cursor: c as usize }).collect();
        let mut wheels = q.wheels.into_iter().map(Wheel::restore);
        let mut next = || wheels.next().unwrap_or_default();
        (e.water, e.fire, e.fall, e.hop, e.chk, e.src) = (next(), next(), next(), next(), next(), next());
        if q.every.len() == 256 {
            let mut left = WATER_ACTIVE_CAP;
            for slot in &mut q.every { slot.truncate(left); left -= slot.len(); for (p, _) in slot.iter() { e.every_set.insert(*p); } }
            e.every = q.every;
        }
        q.booms.truncate(256); q.matured.truncate(256); q.scan_q.truncate(4096); q.catch_q.truncate(4096); q.secs.truncate(8192);
        for b in &mut q.booms { b.r = b.r.clamp(1, l::EFFECT_RADIUS); b.power = b.power.min(100); }
        (e.booms, e.boom_waiting, e.matured, e.water_slow) = (q.booms, q.boom_waiting, q.matured, q.water_slow);
        (e.scan_q, e.catch_q, e.rt_cursor) = (q.scan_q.into(), q.catch_q.into_iter().map(|(s, t)| (s, t.min(24_000))).collect(), q.rt_cursor as usize);
        e.restored = q.secs.into_iter().map(|s| (s.pos, s)).collect();
        (e.stale, e.rescan) = (q.stale, q.rescan);
        q.emitted.truncate(64);
        e.emitted = q.emitted;
        q.cool.truncate(COOLDOWNS);
        e.cool = q.cool.into_iter().collect();
        e.sanitize();
        e
    }

    // ------------------------------------------------------------ properties where a block stands
    /// Ask the world where laws change properties locally. Done every tick and before anything that acts between ticks.
    pub(crate) fn see_scopes<W: Sim>(&mut self, w: &W) { self.scopes.clear(); w.scopes(&mut self.scopes); self.scopes.truncate(32); }
    /// Effective properties of block `b` at `at`, with laws that hold only there.
    #[inline] pub(crate) fn props<'a, W: Sim>(&self, ix: &'a RuleIndex, w: &W, at: BlockPos, b: BlockId) -> Pr<'a> {
        if self.scopes.is_empty() || b.is_air() || !self.scopes.iter().any(|s| s.contains(at)) { return Pr::G(ix.bprops(b)); }
        let mut p = *ix.bprops(b);
        w.scoped_props(at, b, &mut p);
        Pr::L(p)
    }
    /// The block's mask at `at`: a local law can make stone loose or wood wet, which changes what must tick.
    #[inline] pub(crate) fn mask<W: Sim>(&self, ix: &RuleIndex, w: &W, at: BlockPos, b: BlockId) -> u32 {
        let m = ix.mask_block(b);
        if self.scopes.is_empty() || b.is_air() || !self.scopes.iter().any(|s| s.contains(at)) { return m; }
        (m & !(BIT_NATIVE | BIT_FLUID | BIT_LOOSE | BIT_SOURCE)) | native_bits(&self.props(ix, w, at, b))
    }

    // ------------------------------------------------------------ sections
    #[inline] pub(crate) fn sec(&self, s: SectionPos) -> Option<&Sec> { self.sec_ix.get(&s).map(|i| &self.secs[*i as usize]) }
    /// A column became active or is about to be dropped; remembers when it left so that growth can catch up.
    pub fn column_event<W: Sim>(&mut self, w: &W, c: ColumnPos, loaded: bool) {
        let now = w.tick();
        self.env.now = now; self.env.seed = w.seed();
        if loaded { let away = self.sv.left.remove(&(c.x, c.z)).map(|t| now.saturating_sub(t)).unwrap_or(0); self.column(w, c, true, away); }
        else {
            self.column(w, c, false, 0);
            if self.sv.left.len() >= 4096 { self.sv.left.pop_first(); }
            // what it had not caught up with yet is still owed to it
            let owed = self.catch_q.iter().filter(|(s, _)| s.column() == c).map(|(_, t)| *t).max().unwrap_or(0);
            self.catch_q.retain(|(s, _)| s.column() != c);
            self.sv.left.insert((c.x, c.z), now.saturating_sub(owed));
        }
    }
    /// This column is inside the ring where blocks tick (as of this tick's rule phase).
    pub(crate) fn ticks_in(&self, c: ColumnPos) -> bool { self.tick_cols.binary_search(&c).is_ok() }
    /// Take over what was queued on another engine value (triggers raised while this one was taken out of the world).
    pub fn absorb(&mut self, mut other: Engine) {
        for ev in other.incoming.drain(..) { self.push(ev); }
        for b in other.booms.drain(..) { self.boom(b); }
    }
    /// A column became active or is about to be dropped.
    pub fn column<W: Sim>(&mut self, w: &W, c: ColumnPos, loaded: bool, away_ticks: u64) {
        for y in 0..COLUMN_SECTIONS { let s = c.section(y); if loaded { self.section_loaded(w, s, away_ticks); } else { self.section_unloading(w, s); } }
    }
    pub fn section_loaded<W: Sim>(&mut self, w: &W, s: SectionPos, away_ticks: u64) {
        if self.sec_ix.contains_key(&s) { return; }
        let mut pal = std::mem::take(&mut self.pal); pal.clear();
        if !w.section_palette(s, &mut pal) { self.pal = pal; return; }
        let now = w.tick();
        let mut sec = Sec { pos: s, key: sec_key(s), live: true, ticking: false, mask: 0, rule_acc: l::SECTION_RULE_UNITS * LANE, nat_acc: l::SECTION_NATIVE_UNITS * LANE, tick: now };
        let (mut scan, mut burning) = (false, 0);
        for &(c, n) in &pal {
            let b = c.block(); if b.is_air() { continue; }
            if self.census.len() <= b.0 as usize { self.census.resize(b.0 as usize + 1, 0); }
            self.census[b.0 as usize] += n;
            let m = self.ix.mask_block(b);
            sec.mask |= m;
            if m & (BIT_NATIVE | 1 << T_RANDOM) != 0 || c.flags() != 0 { sec.ticking = true; }
            if c.has(Flag::Burning) { burning += n; }
            if c.flags() & (Flag::Burning as u8 | Flag::Charged as u8) != 0 || m & (1 << T_EVERY | BIT_SOURCE) != 0 || (m & BIT_FLUID != 0 && c.level() != 0) { scan = true; }
        }
        self.pal = pal;
        if burning > 0 { self.burning += burning; *self.burning_in.entry(RegionId::of(s.origin())).or_default() += burning; }
        // a section that comes back from a save continues with what it had: its wheels were saved too
        let mut away_ticks = away_ticks;
        if let Some(old) = self.restored.remove(&s) {
            (sec.mask, sec.ticking, sec.rule_acc, sec.nat_acc, sec.tick) = (old.mask, old.ticking, old.rule_acc.min(l::SECTION_RULE_UNITS * LANE), old.nat_acc.min(l::SECTION_NATIVE_UNITS * LANE), old.tick.min(now));
            scan = false; away_ticks = 0;
        }
        let i = match self.sec_free.pop() { Some(i) => { self.secs[i as usize] = sec; i } None => { self.secs.push(sec); self.secs.len() as u32 - 1 } };
        self.sec_ix.insert(s, i);
        self.order_dirty = true;
        if scan { self.scan_q.push_back(s); }
        if away_ticks >= 100 { self.catch_q.push_back((s, away_ticks.min(24_000))); }
    }
    pub fn section_unloading<W: Sim>(&mut self, w: &W, s: SectionPos) {
        let Some(i) = self.sec_ix.remove(&s) else { return };
        let mut pal = std::mem::take(&mut self.pal); pal.clear();
        w.section_palette(s, &mut pal);
        let mut burning = 0;
        for &(c, n) in &pal {
            if let Some(x) = self.census.get_mut(c.block().0 as usize) { *x = x.saturating_sub(n); }
            if c.has(Flag::Burning) { burning += n; }
        }
        self.pal = pal;
        if burning > 0 { self.burning = self.burning.saturating_sub(burning); if let Some(x) = self.burning_in.get_mut(&RegionId::of(s.origin())) { *x = x.saturating_sub(burning); } }
        self.secs[i as usize].live = false;
        self.sec_free.push(i);
        self.order_dirty = true;
    }
    /// Recompute what a section's palette says about ticking.
    fn recheck<W: Sim>(&mut self, w: &W, i: usize) {
        let mut pal = std::mem::take(&mut self.pal); pal.clear();
        if w.section_palette(self.secs[i].pos, &mut pal) {
            let (mut mask, mut ticking) = (0, false);
            for &(c, _) in &pal { if c.is_air() { continue; } let m = self.ix.mask_block(c.block()); mask |= m; ticking |= m & (BIT_NATIVE | 1 << T_RANDOM) != 0 || c.flags() != 0; }
            self.secs[i].mask = mask; self.secs[i].ticking = ticking;
        }
        self.pal = pal;
    }
    fn refresh_order<W: Sim>(&mut self, w: &W) {
        let mut cols = std::mem::take(&mut self.cols); cols.clear();
        w.tick_columns(&mut cols);
        if cols != self.tick_cols || self.order_dirty {
            self.order.clear();
            for c in &cols { for y in 0..COLUMN_SECTIONS { if let Some(i) = self.sec_ix.get(&c.section(y)) { self.order.push(*i); } } }
            let secs = &self.secs;
            self.order.sort_unstable_by_key(|i| secs[*i as usize].key);
            std::mem::swap(&mut self.tick_cols, &mut cols);
            self.order_dirty = false;
        }
        self.cols = cols;
    }

    // ------------------------------------------------------------ budgets
    fn refill_global(&mut self, now: u64) {
        let dt = now.saturating_sub(self.sv.global_tick);
        if self.sv.global_tick == 0 { self.sv.global = GLOBAL_CAP; } // a new world starts with a full bucket
        if dt > 0 { self.sv.global = (self.sv.global as u64 + dt.min(1000) * (GLOBAL_CAP as u64 / 20)).min(GLOBAL_CAP as u64) as u32; self.sv.global_tick = now; }
    }
    /// Charge the three buckets (rule, section lane, global) for `cost` units at `at`, or none of them.
    /// A cost above a bucket's size needs that bucket full and empties it.
    pub(crate) fn charge(&mut self, rule: Option<&CRule>, at: BlockPos, lane: Lane, cost: u32) -> bool {
        if cost == 0 { return true; }
        let now = self.env.now;
        let Some(&si) = self.sec_ix.get(&at.section()) else { return false };
        if let Some(cr) = rule {
            let cap = (cr.rule.budget.cap.clamp(1, l::BUDGET_CAP)) as u32;
            let b = self.sv.buckets.entry(cr.uid).or_default();
            let (became, cleared) = touch(b, now, cap, cr.rule.budget.regen.min(l::BUDGET_REGEN) as u32);
            let short = b.acc < cost.min(cap) * TOKEN;
            if short { b.pressed = now; }
            if became { self.sv.runaways += 1; self.stats.runaways += 1; if !b.told { b.told = true; self.news.push(cr.uid); } }
            if cleared { self.sv.runaways = self.sv.runaways.saturating_sub(1); }
            if short { self.stats.denied_rule += 1; return false; }
        }
        self.refill_global(now);
        // an explosion that is waiting for the global bucket goes first
        if lane == Lane::Native && self.boom_waiting { self.stats.denied_global += 1; return false; }
        let sec = &mut self.secs[si as usize];
        let dt = now.saturating_sub(sec.tick).min(SEC_REFILL_TICKS);
        if dt > 0 {
            sec.rule_acc = (sec.rule_acc + dt as u32 * l::SECTION_RULE_UNITS).min(l::SECTION_RULE_UNITS * LANE);
            sec.nat_acc = (sec.nat_acc + dt as u32 * l::SECTION_NATIVE_UNITS).min(l::SECTION_NATIVE_UNITS * LANE);
            sec.tick = now;
        }
        let (acc, cap) = match lane { Lane::Rule => (&mut sec.rule_acc, l::SECTION_RULE_UNITS), Lane::Native => (&mut sec.nat_acc, l::SECTION_NATIVE_UNITS) };
        let need = cost.min(cap) * LANE;
        if *acc < need { self.stats.denied_region += 1; return false; }
        let g = cost.min(GLOBAL_CAP);
        if self.sv.global < g { self.stats.denied_global += 1; return false; }
        *acc -= need; self.sv.global -= g;
        if let Some(cr) = rule && let Some(b) = self.sv.buckets.get_mut(&cr.uid) {
            let cap = (cr.rule.budget.cap.clamp(1, l::BUDGET_CAP)) as u32;
            b.acc -= cost.min(cap) * TOKEN;
            if b.acc < TOKEN { emptied(b, now); }
        }
        true
    }
    /// Native lane only (no rule): spread, ignition, corrosion, and the creature natives (breeding, burrowing).
    pub fn charge_native(&mut self, at: BlockPos, cost: u32) -> bool { self.charge(None, at, Lane::Native, cost) }
    /// Explosions of explosive blocks and ops pay the global bucket only (at most 100 units): a section's
    /// native lane refills too slowly for something that must go off now, and what an explosion can do per
    /// tick is already bounded by the edit cap, the queue of 256 and the chain depth.
    pub(crate) fn charge_boom(&mut self, r: u8) -> bool {
        self.refill_global(self.env.now);
        let g = (r as u32).pow(3).min(100);
        if self.sv.global < g { self.stats.denied_global += 1; return false; }
        self.sv.global -= g;
        true
    }
    pub fn bucket(&self, uid: u64) -> Option<&Bucket> { self.sv.buckets.get(&uid) }
    /// Crowding for anything that copies a block into a section: chance scale in 1/65536 and whether the census allows it.
    pub(crate) fn crowding<W: Sim>(&self, w: &W, b: BlockId, at: BlockPos) -> u32 {
        let runtime = b.0 >= FIRST_RUNTIME_BLOCK;
        if runtime && self.census.get(b.0 as usize).copied().unwrap_or(0) + self.copies >= l::RUNTIME_BLOCK_CELLS { return 0; }
        let cap = if runtime { l::SECTION_COPIES_RUNTIME } else { l::SECTION_COPIES } as u64;
        let n = (w.section_count(at.section(), b) + self.copies) as u64;
        if n >= cap { return 0; }
        (((cap - n) * (cap - n)) * 65_536 / (cap * cap)) as u32
    }

    // ------------------------------------------------------------ counters
    fn counter_key(key: CounterKey, at: BlockPos, me: u64) -> (u8, i64, Sym) {
        match key.scope { Scope::World => (0, 0, key.id), Scope::Region => (1, region_key(RegionId::of(at)), key.id), Scope::Me => (2, me as i64, key.id) }
    }
    pub fn counter(&self, key: CounterKey, at: BlockPos, me: Subject) -> i32 { self.sv.counters.get(&Self::counter_key(key, at, me.key())).copied().unwrap_or(0) }
    /// Add to a counter and raise `Counter` triggers whose threshold it crossed.
    pub fn count(&mut self, key: CounterKey, at: BlockPos, me: Subject, delta: i32) -> i32 {
        let k = Self::counter_key(key, at, me.key());
        let old = self.sv.counters.get(&k).copied().unwrap_or(0);
        let new = old.saturating_add(delta);
        if new == old { return new; }
        if new == 0 { self.sv.counters.remove(&k); } else if self.sv.counters.len() < 8192 || self.sv.counters.contains_key(&k) { self.sv.counters.insert(k, new); } else { return old; }
        let ix = self.ix.clone();
        if ix.watches.iter().any(|(wk, cmp, v)| *wk == key && !cmp.test(old, *v) && cmp.test(new, *v)) {
            let trig = Trig::Counter { key, old, new };
            let ev = match key.scope { Scope::World => Ev::all(trig), Scope::Region => Ev { region: true, ..Ev::on(trig, Subject::None, at) }, Scope::Me => Ev::on(trig, me, at) };
            self.push(ev);
        }
        new
    }

    // ------------------------------------------------------------ triggers in
    /// Queue a trigger for the next rule phase.
    pub fn push(&mut self, ev: Ev) {
        let n = self.incoming.len() + self.events.len();
        if n >= l::EVENTS_PER_TICK && (matches!(ev.trig, Trig::NeighborChanged | Trig::Touched | Trig::Sees) || n >= 2 * l::EVENTS_PER_TICK) { self.stats.dropped_events += 1; return; }
        match ev.trig { // a thing is born once and dies once, whoever reports it
            Trig::Born => if let Subject::Ent(e) = ev.host { match self.sv.born.binary_search(&e.0) { Ok(_) => return, Err(i) => self.sv.born.insert(i, e.0) } },
            Trig::Died => if let Subject::Ent(e) = ev.host && e != EntityId::PLAYER { match self.sv.died.binary_search(&e.0) { Ok(_) => return, Err(i) => self.sv.died.insert(i, e.0) } },
            _ => {}
        }
        self.incoming.push(ev);
    }
    /// Facts other systems recorded last tick that are triggers too.
    pub fn observe(&mut self, e: &Event) {
        let ix = self.ix.clone();
        let species_slot = |s: Sym| ix.reg.species_ix.get(&s).map(|i| ix.nb + *i as u32).unwrap_or(u32::MAX);
        let actor = if e.actor.is_none() { Subject::None } else { Subject::Ent(e.actor) };
        match &e.kind {
            EventKind::DayPhase(p) => self.push(Ev::all(Trig::DayPhase(*p))),
            EventKind::WeatherStarted(k) => self.push(Ev::all(Trig::Weather(*k))),
            EventKind::ClaimMade { topic, .. } => self.push(Ev::area(Trig::Spoken(*topic), e.pos, 12).by(actor)),
            // signals raised outside the rules (lightning, the Director, whispers) are heard like any other;
            // the ones a rule emitted went out as facts too and are already on their way
            EventKind::SignalFired { signal } => if !self.emitted.contains(&(*signal, e.pos)) { self.push(Ev::area(Trig::Signal(*signal), e.pos, 16).by(actor)); },
            // the player is nobody's creature: these two always come from the fact list
            EventKind::Hurt { who, .. } if *who == EntityId::PLAYER => self.push(Ev::on(Trig::Hurt, Subject::Ent(*who), e.pos).by(actor)),
            EventKind::PlayerDied { .. } => self.push(Ev::on(Trig::Died, Subject::Ent(EntityId::PLAYER), e.pos).by(actor).slot(ix.slot_player())),
            _ if !self.lifecycle_from_events => {}
            EventKind::Born { who, species } => self.push(Ev::on(Trig::Born, Subject::Ent(*who), e.pos).by(actor).slot(species_slot(*species))),
            EventKind::Killed { who, species } => {
                self.push(Ev::on(Trig::Died, Subject::Ent(*who), e.pos).by(actor).slot(species_slot(*species)));
                if !e.actor.is_none() && e.actor != *who { self.push(Ev::on(Trig::Killed, actor, e.pos).by(Subject::Ent(*who)).oslot(species_slot(*species))); }
            }
            _ => {}
        }
    }
    pub fn wants_block(&self, b: BlockId, trig: usize) -> bool { self.ix.mask_block(b) & (1 << trig) != 0 }
    pub fn wants_ent(&self, kind: Kinds, def: u16, trig: usize) -> bool { self.ix.mask_of(self.ix.slot_ent(kind, def)) & (1 << trig) != 0 }

    // ------------------------------------------------------------ voxel writes
    /// Change a voxel now. Bookkeeping happens when the change comes back through `sync`.
    pub(crate) fn write<W: Sim>(&mut self, w: &mut W, p: BlockPos, c: Cell) -> bool {
        if w.set_cell(p, c) { self.stats.edits += 1; true } else { false }
    }
    #[inline] pub(crate) fn edits_full(&self) -> bool { self.stats.edits as usize + self.edits.len() >= l::EDITS_PER_TICK }
    /// Queue a voxel edit of the rule phase. All edits of one rule firing (or one native visit) share `inv`;
    /// when several firings want the same cell this tick, the first one wins all of it.
    pub(crate) fn edit<W: Sim>(&mut self, w: &W, pos: BlockPos, op: EditOp, by: Subject) -> bool {
        if self.edits_full() { self.stats.refused_edits += 1; return false; }
        if !w.loaded(pos) || !pos.in_height() { return false; }
        self.seq += 1;
        self.edits.push(Edit { key: sec_key(pos.section()), idx: pos.local() as u16, seq: self.seq, inv: self.inv, pos, op, by });
        true
    }
    /// What a cell becomes under one edit. Shared by deferred edits and direct natives.
    pub(crate) fn apply_op<W: Sim>(&self, ix: &RuleIndex, w: &W, at: BlockPos, cur: Cell, op: EditOp) -> Cell {
        let free = ix.free_level(cur.block());
        // putting a fire out forgets the fuel count, but never the facing of a door or stair
        let out = |c: Cell| { let c = c.set_flag(Flag::Burning, false); if free { c.set_level(0) } else { c } };
        match op {
            EditOp::Block(b) => if b == cur.block() { cur } else { Cell::new(b) },
            EditOp::Break { .. } => Cell::AIR,
            EditOp::Level(d) => cur.set_level((cur.level() as i32 + d as i32).clamp(0, 15) as u8),
            EditOp::Flag(Flag::Burning, true) => eval::ignited(self, ix, w, at, cur).unwrap_or(cur),
            EditOp::Flag(Flag::Burning, false) => if cur.has(Flag::Burning) { out(cur) } else { cur },
            EditOp::Flag(Flag::Wet, true) => { let c = cur.set_flag(Flag::Wet, true); if c.has(Flag::Burning) { out(c) } else { c } }
            EditOp::Flag(Flag::Charged, true) => {
                if cur.is_air() || cur.has(Flag::Charged) { cur }
                else if eval::stores_level(self, ix, w, at, cur) { cur.set_flag(Flag::Charged, true).set_level((self.props(ix, w, at, cur.block()).get(Prop::Conductive) / 5).min(15)) }
                else { cur.set_flag(Flag::Charged, true) }
            }
            EditOp::Flag(Flag::Charged, false) => if cur.has(Flag::Charged) { let c = cur.set_flag(Flag::Charged, false); if eval::stores_level(self, ix, w, at, cur) { c.set_level(0) } else { c } } else { cur },
            EditOp::Flag(f, on) => if cur.is_air() { cur } else { cur.set_flag(f, on) },
        }
    }
    fn apply_edits<W: Sim>(&mut self, w: &mut W) {
        if self.edits.is_empty() { return; }
        let ix = self.ix.clone();
        let mut edits = std::mem::take(&mut self.edits);
        edits.sort_unstable_by_key(|e| (e.key, e.idx, e.seq));
        let mut i = 0;
        while i < edits.len() {
            let first = edits[i];
            let old = w.cell(first.pos);
            let mut cur = old;
            let mut j = i;
            while j < edits.len() && edits[j].key == first.key && edits[j].idx == first.idx {
                let e = edits[j];
                if e.inv == first.inv {
                    if let EditOp::Break { drop } = e.op && !cur.is_air() {
                        if drop { w.drop_loot(e.pos, cur.block()); }
                        self.push(Ev::cell(Trig::Broken, e.pos).by(e.by).slot(cur.block().0 as u32));
                    }
                    cur = self.apply_op(&ix, w, e.pos, cur, e.op);
                }
                j += 1;
            }
            if cur != old && self.write(w, first.pos, cur) && cur.block() != old.block() && ix.mask_block(cur.block()) & (1 << T_PLACED) != 0 { self.push(Ev::cell(Trig::Placed, first.pos).by(first.by)); }
            i = j;
        }
        edits.clear();
        self.edits = edits;
        self.sync(w);
    }
    /// React to every voxel change since the last call, whoever made it: census, neighbour and flag triggers,
    /// waking fluids, loose blocks, fire and charge.
    pub fn sync<W: Sim>(&mut self, w: &mut W) {
        let mut ch = std::mem::take(&mut self.changes); ch.clear();
        w.drain_changes(&mut ch);
        if !ch.is_empty() { let ix = self.ix.clone(); for c in &ch { self.on_change(&ix, w, *c); } }
        ch.clear();
        self.changes = ch;
    }
    pub(crate) fn water_delay(&self, fluid: u8) -> u64 { let d = (12 - (fluid / 10) as u64).clamp(5, 12); if self.water_slow { d * 2 } else { d } }
    pub(crate) fn fire_delay(&self, p: BlockPos) -> u64 { ((10 + roll(self.env.seed, self.env.now, cell_key(p), 0xF12E) % 21) * 100 / self.env.fire.clamp(25, 400) as u64).clamp(2, 60) }
    fn on_change<W: Sim>(&mut self, ix: &RuleIndex, w: &W, ch: Change) {
        let (ob, nb, now, pos) = (ch.old.block(), ch.new.block(), self.env.now, ch.pos);
        let nm = self.mask(ix, w, pos, nb);
        let np = self.props(ix, w, pos, nb);
        let block_changed = ob != nb;
        if block_changed {
            if let Some(x) = self.census.get_mut(ob.0 as usize) { *x = x.saturating_sub(1); }
            if !nb.is_air() { if self.census.len() <= nb.0 as usize { self.census.resize(nb.0 as usize + 1, 0); } self.census[nb.0 as usize] += 1; }
        }
        let Some(&si) = self.sec_ix.get(&pos.section()) else { return };
        let sec = &mut self.secs[si as usize];
        sec.mask |= nm;
        if nm & (BIT_NATIVE | 1 << T_RANDOM) != 0 || ch.new.flags() != 0 { sec.ticking = true; }
        if block_changed || (nm & BIT_FLUID != 0 && ch.old.level() != ch.new.level()) {
            for f in Face::ALL {
                let q = pos.step(f);
                let c = w.cell(q);
                if c.is_air() { continue; }
                let m = self.mask(ix, w, q, c.block());
                if block_changed && m & (1 << T_NEIGHBOR) != 0 { self.push(Ev::cell(Trig::NeighborChanged, q).by(Subject::Cell(pos))); }
                if m & BIT_FLUID != 0 { let d = self.water_delay(self.props(ix, w, q, c.block()).get(Prop::Fluid)); self.water.push(now, d, q, 0, WATER_ACTIVE_CAP); }
                if m & BIT_LOOSE != 0 { self.fall.push(now, 2, q, 0, WATER_ACTIVE_CAP); }
            }
        }
        if ch.old.has(Flag::Burning) != ch.new.has(Flag::Burning) {
            let r = self.burning_in.entry(RegionId::of(pos)).or_default();
            if ch.new.has(Flag::Burning) { self.burning += 1; *r += 1; } else { self.burning = self.burning.saturating_sub(1); *r = r.saturating_sub(1); }
        }
        if nb.is_air() { return; }
        if block_changed {
            if nm & (1 << T_EVERY) != 0 { self.enrol_every(ix, pos, nb); }
            if nm & BIT_SOURCE != 0 { self.src.push(now, 10, pos, 0, WATER_ACTIVE_CAP); }
        }
        if nm & BIT_FLUID != 0 { let d = self.water_delay(np.get(Prop::Fluid)); self.water.push(now, d, pos, 0, WATER_ACTIVE_CAP); }
        if nm & BIT_LOOSE != 0 { self.fall.push(now, 2, pos, 0, WATER_ACTIVE_CAP); }
        let (of, nf) = (if block_changed { 0 } else { ch.old.flags() }, ch.new.flags());
        let (gained, lost) = (nf & !of, of & !nf);
        if gained & Flag::Burning as u8 != 0 { let d = self.fire_delay(pos); self.fire.push(now, d, pos, 0, usize::MAX); }
        if gained & Flag::Charged as u8 != 0 { self.hop.push(now, 1, pos, 0, WATER_ACTIVE_CAP); self.chk.push(now, CHARGE_CHECK, pos, 0, WATER_ACTIVE_CAP); }
        if gained & (Flag::Burning as u8 | Flag::Charged as u8) != 0 && np.has(Prop::Explosive) {
            let v = np.get(Prop::Explosive);
            self.boom(Boom { pos, r: (v / 12).clamp(1, 8), power: v, depth: 0, by: EntityId::NONE, paid: false, tries: 0 });
        }
        if (gained | lost) != 0 && nm & (1 << T_FLAG_SET | 1 << T_FLAG_CLEARED) != 0 {
            for f in [Flag::Burning, Flag::Wet, Flag::Charged, Flag::Hexed] {
                if gained & f as u8 != 0 && nm & (1 << T_FLAG_SET) != 0 { self.push(Ev::cell(Trig::FlagSet(f), pos)); }
                if lost & f as u8 != 0 && nm & (1 << T_FLAG_CLEARED) != 0 { self.push(Ev::cell(Trig::FlagCleared(f), pos)); }
            }
        }
        if !block_changed && ch.new.level() == 15 && ch.old.level() != 15 && !ch.new.has(Flag::Burning) && nm & (BIT_FLUID | BIT_ORIENT) == 0 && ch.new.flags() & Flag::Charged as u8 == 0 {
            if nm & (1 << T_LEVEL_MAX) != 0 { self.push(Ev::cell(Trig::LevelMax, pos)); }
            if np.has(Prop::Growth) { self.matured.push(pos); }
        }
    }
    pub(crate) fn boom(&mut self, b: Boom) { if self.booms.len() < 256 && !self.booms.iter().any(|x| x.pos == b.pos) { self.booms.push(b); } }

    // ------------------------------------------------------------ Every
    fn every_due(ix: &RuleIndex, slot: u32, key: u64, now: u64) -> Option<u64> {
        ix.rules_of(slot, T_EVERY).iter().filter_map(|ri| if let Trigger::Every { ticks } = ix.rules[*ri as usize].rule.on { let t = ticks.max(l::MIN_EVERY) as u64; Some(now + t - (now + key % t) % t) } else { None }).min()
    }
    fn enrol_every(&mut self, ix: &RuleIndex, pos: BlockPos, b: BlockId) {
        if self.every_set.len() >= WATER_ACTIVE_CAP || self.every_set.contains(&pos) { return; }
        let Some(due) = Self::every_due(ix, b.0 as u32, cell_key(pos), self.env.now) else { return };
        if self.every.is_empty() { self.every = vec![Vec::new(); 256]; }
        self.every_set.insert(pos);
        self.every[(due & 255) as usize].push((pos, due));
    }
    fn run_every<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        if self.every.is_empty() { return; }
        let now = self.env.now;
        let mut due = std::mem::take(&mut self.every[(now & 255) as usize]);
        let mut keep = 0;
        for i in 0..due.len() {
            let (pos, at) = due[i];
            if at > now || self.starved { due[keep] = (pos, at.max(now + 256)); keep += 1; continue; }
            let c = w.cell(pos);
            if c.is_air() || ix.mask_block(c.block()) & (1 << T_EVERY) == 0 { self.every_set.remove(&pos); continue; }
            // outside the ring where blocks tick it waits; it asks again when its slot comes round
            if !self.ticks_in(pos.column()) { due[keep] = (pos, now + 256); keep += 1; continue; }
            let cx = eval::Ctx::cell(pos, c);
            eval::fire(self, ix, w, &cx, &Trig::Every);
            match Self::every_due(ix, c.block().0 as u32, cell_key(pos), now) {
                Some(next) if next & 255 == now & 255 => { due[keep] = (pos, next); keep += 1; }
                Some(next) => self.every[(next & 255) as usize].push((pos, next)),
                None => { self.every_set.remove(&pos); }
            }
        }
        due.truncate(keep);
        let slot = &mut self.every[(now & 255) as usize];
        if slot.is_empty() { *slot = due; } else { slot.extend(due); }
    }

    // ------------------------------------------------------------ the rule phase
    fn begin_tick<W: Sim>(&mut self, w: &W) {
        let t = w.toggles();
        self.env = Env { now: w.tick(), seed: w.seed(), weather: w.weather(), fire_spreads: t.fire_spreads, water_flows: t.water_flows, plants_grow: t.plants_grow, creations_spread: t.creations_spread,
            growth: w.dial(Dial::GrowthRate), fire: w.dial(Dial::FireSpeed), decay: w.dial(Dial::DecayRate), reach: w.dial(Dial::WaterReach) };
        let s = &mut self.stats;
        (s.evals, s.fired, s.events, s.edits, s.picks, s.probes, s.water, s.fire, s.falling) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
        self.starved = false; self.fizzles = 0; self.notes = 0; self.seq = 0; self.copies = 0;
        self.emitted.clear();
        self.see_scopes(w);
        if !self.restored.is_empty() { self.restored.clear(); }
        self.refresh_order(w);
    }
    /// Tick phase "rule engine": last tick's triggers, timers, world-wide sweeps, random ticks, entity ticks,
    /// then every deferred edit at once.
    pub fn step_rules<W: Sim>(&mut self, w: &mut W) {
        let ix = self.ix.clone();
        self.begin_tick(w);
        if self.stale {
            // one palette read per active section, once per law or definition change
            // in the order of the land: slots are handed out by arrival, which a load does not repeat
            let mut all: Vec<(u64, usize)> = self.secs.iter().enumerate().filter(|(_, s)| s.live).map(|(i, s)| (s.key, i)).collect(); all.sort_unstable();
            for (_, i) in all {
                self.recheck(w, i);
                if self.rescan && self.secs[i].mask & (1 << T_EVERY | BIT_SOURCE) != 0 { let p = self.secs[i].pos; if !self.scan_q.contains(&p) { self.scan_q.push_back(p); } }
            }
            self.stale = false; self.rescan = false;
        }
        self.sync(w);
        self.expire_mods(w);
        self.scan_sections(&ix, w);
        self.events.extend(self.incoming.drain(..));
        let mut n = 0;
        // triggers may use three quarters of the evaluation cap (the rest is for timers, random ticks and
        // entity ticks), and stop a little short so that no trigger is cut off half way through its rules
        while n < l::EVENTS_PER_TICK && !self.starved && self.stats.evals + 64 <= l::RULE_EVALS_PER_TICK / 4 * 3 {
            let Some(ev) = self.events.pop_front() else { break };
            n += 1;
            self.deliver(&ix, w, &ev);
        }
        self.stats.events = n as u32;
        self.run_every(&ix, w);
        self.run_sweeps(&ix, w);
        self.random_ticks(&ix, w);
        self.entity_ticks(&ix, w);
        self.apply_edits(w);
        self.housekeeping(&ix, w);
        let s = &mut self.stats;
        s.queued_events = (self.events.len() + self.incoming.len()) as u32;
        s.sections = self.sec_ix.len() as u32; s.sweeps = self.sweeps.len() as u32; s.burning = self.burning;
    }
    /// Run a rule list right now on one host, outside the index (spell casts). Edits land immediately.
    pub fn run_now<W: Sim>(&mut self, w: &mut W, rules: &[Rule], ev: &Ev, power: u8, salt: u64) {
        let ix = self.ix.clone();
        self.env.now = w.tick(); self.env.seed = w.seed();
        self.see_scopes(w);
        self.sync(w);
        let Some(cx) = self.ctx(&ix, w, ev) else { return };
        self.inv += 1;
        for (j, r) in rules.iter().enumerate() {
            if r.on.index() != ev.trig.index() { continue; }
            let cr = CRule { rule: r.clone(), uid: hash2(salt, j as u64), law: LawId(0), from_law: false, scope: LawScope::World, chance: r.chance.min(10_000), owner: Sym::NONE, dead: false };
            eval::one(self, &ix, w, &cx, &ev.trig, &cr, false, power);
        }
        self.apply_edits(w);
    }
    pub(crate) fn ctx<W: Sim>(&self, ix: &RuleIndex, w: &W, ev: &Ev) -> Option<eval::Ctx> {
        let mut cx = match ev.host {
            Subject::None => return None,
            Subject::Cell(p) => {
                // a block that is gone by now (Broken) still stands in for itself: `Me` and `Form` mean what it was
                let c = w.cell(p);
                let c = if ev.slot != u32::MAX && ev.slot != c.block().0 as u32 && ev.slot < ix.nb { Cell::new(BlockId(ev.slot as u16)) } else { c };
                if c.is_air() { return None; }
                eval::Ctx::cell(p, c)
            }
            Subject::Ent(id) => match w.ent(id) {
                Some(e) => eval::Ctx { host: ev.host, slot: ix.slot_ent(e.kind, e.def), pos: e.cell(), key: ev.host.key(), other: Subject::None, target: Subject::None, depth: 0, oslot: u32::MAX, thing: u32::MAX, cell: Cell::AIR, me: Some(e) },
                None if ev.slot != u32::MAX => eval::Ctx { host: ev.host, slot: ev.slot, pos: ev.pos, key: ev.host.key(), other: Subject::None, target: Subject::None, depth: 0, oslot: u32::MAX, thing: u32::MAX, cell: Cell::AIR, me: None },
                None => return None,
            },
            Subject::Held { holder, item } => eval::Ctx { host: ev.host, slot: ix.slot_item(item), pos: w.ent(holder).map(|e| e.cell()).unwrap_or(ev.pos), key: ev.host.key(), other: Subject::None, target: Subject::None, depth: 0, oslot: u32::MAX, thing: u32::MAX, cell: Cell::AIR, me: None },
            Subject::Spell { caster, spell } => eval::Ctx { host: ev.host, slot: ix.slot_spell(spell), pos: w.ent(caster).map(|e| e.cell()).unwrap_or(ev.pos), key: ev.host.key(), other: Subject::None, target: Subject::None, depth: 0, oslot: u32::MAX, thing: u32::MAX, cell: Cell::AIR, me: None },
        };
        cx.other = ev.other; cx.target = ev.target; cx.depth = ev.depth; cx.oslot = ev.oslot; cx.thing = ev.thing;
        if cx.target == Subject::None && let Some(e) = &cx.me && !e.target.is_none() { cx.target = Subject::Ent(e.target); }
        Some(cx)
    }
    fn deliver<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W, ev: &Ev) {
        if ev.host != Subject::None {
            if let Some(cx) = self.ctx(ix, w, ev) { self.inv += 1; eval::fire(self, ix, w, &cx, &ev.trig); }
            return;
        }
        let bit = 1u32 << ev.trig.index();
        // entities and the player
        let mut ids = std::mem::take(&mut self.ids); ids.clear();
        if ev.r > 0 { w.near(ev.pos.center(), ev.r as f32, HOSTS_PER_DELIVERY, &mut ids); }
        else {
            let mut list = std::mem::take(&mut self.list); list.clear();
            w.ents(&mut list);
            ids.extend(list.iter().filter(|x| ix.mask_of(ix.slot_ent(x.1, x.2)) & bit != 0).map(|x| x.0));
            self.list = list;
        }
        let region = RegionId::of(ev.pos);
        for &id in &ids {
            let Some(e) = w.ent(id) else { continue };
            if ix.mask_of(ix.slot_ent(e.kind, e.def)) & bit == 0 || (ev.region && RegionId::of(e.cell()) != region) || Subject::Ent(id) == ev.other { continue; }
            let one = Ev { host: Subject::Ent(id), r: 0, ..*ev };
            if let Some(cx) = self.ctx(ix, w, &one) { self.inv += 1; eval::fire(self, ix, w, &cx, &ev.trig); }
        }
        ids.clear(); self.ids = ids;
        // block hosts
        if ix.any_block & bit == 0 { return; }
        if ev.r == 0 { if self.sweeps.len() < 8 { self.sweeps.push(Sweep { ev: *ev, cursor: 0 }); } else { self.stats.dropped_events += 1; } return; }
        let Trig::Signal(sig) = ev.trig else { return };
        let r = (ev.r as i32).min(16);
        let (lo, hi) = (ev.pos.offset(-r, -r, -r).section(), ev.pos.offset(r, r, r).section());
        let lo_i = ix.signal_blocks.partition_point(|x| x.0 < sig);
        let listeners = ix.signal_blocks[lo_i..].iter().take_while(|x| x.0 == sig);
        let mut any = false;
        'find: for (_, b) in listeners { for sy in lo.y..=hi.y { for sz in lo.z..=hi.z { for sx in lo.x..=hi.x { if w.section_count(SectionPos::new(sx, sy, sz), *b) > 0 { any = true; break 'find; } } } } }
        if !any { return; }
        let mut hosts = std::mem::take(&mut self.hosts); hosts.clear();
        'scan: for dy in -r..=r { for dz in -r..=r { for dx in -r..=r {
            if self.stats.probes >= PROBES_PER_TICK || hosts.len() >= HOSTS_PER_DELIVERY { break 'scan; }
            self.stats.probes += 1;
            let p = ev.pos.offset(dx, dy, dz);
            let c = w.cell(p);
            if !c.is_air() && ix.mask_block(c.block()) & bit != 0 && Subject::Cell(p) != ev.other { hosts.push((p, c)); }
        } } }
        for &(p, c) in &hosts {
            let cx = eval::Ctx { other: ev.other, depth: ev.depth, ..eval::Ctx::cell(p, c) };
            self.inv += 1;
            eval::fire(self, ix, w, &cx, &ev.trig);
        }
        hosts.clear(); self.hosts = hosts;
    }
    /// World-wide triggers reach block hosts a few sections per tick.
    fn run_sweeps<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        if self.sweeps.is_empty() { return; }
        let mut budget = SWEEP_SECTIONS_PER_TICK;
        let mut buf = std::mem::take(&mut self.buf);
        if buf.len() != SECTION_VOLUME { buf.resize(SECTION_VOLUME, Cell::AIR); }
        while budget > 0 && !self.sweeps.is_empty() && !self.starved {
            let Sweep { ev, mut cursor } = self.sweeps[0];
            let bit = 1u32 << ev.trig.index();
            let region = RegionId::of(ev.pos);
            let mut hit = None;
            while cursor < self.order.len() {
                let sec = &self.secs[self.order[cursor] as usize];
                cursor += 1;
                if sec.live && sec.mask & bit != 0 && (!ev.region || RegionId::of(sec.pos.origin()) == region) { hit = Some((sec.pos, sec.key)); break; }
            }
            if cursor >= self.order.len() && hit.is_none() { self.sweeps.remove(0); continue; }
            self.sweeps[0].cursor = cursor;
            let Some((spos, key)) = hit else { continue };
            budget -= 1;
            if !w.section_unpack(spos, &mut buf) { continue; }
            let start = (roll(self.env.seed, self.env.now, key, 0x5EE9) & 32_767) as usize;
            let (origin, mut fired) = (spos.origin(), 0);
            for k in 0..SECTION_VOLUME {
                let i = (start + k) & 32_767;
                let c = buf[i];
                if c.is_air() || ix.mask_block(c.block()) & bit == 0 { continue; }
                let (x, y, z) = local_from_index(i);
                let p = origin.offset(x as i32, y as i32, z as i32);
                let cx = eval::Ctx { other: ev.other, ..eval::Ctx::cell(p, c) };
                self.inv += 1;
                eval::fire(self, ix, w, &cx, &ev.trig);
                fired += 1;
                if fired >= HOSTS_PER_DELIVERY || self.starved { break; }
            }
        }
        self.buf = buf;
    }
    fn random_ticks<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        let n = self.order.len();
        if n == 0 { return; }
        let (now, seed) = (self.env.now, self.env.seed);
        let start = self.rt_cursor % n;
        let (mut ticking, mut cut) = (0, None);
        let scoped = !self.scopes.is_empty();
        let (mut idx, mut cells) = ([0u16; l::RANDOM_TICKS_PER_SECTION as usize], [Cell::AIR; l::RANDOM_TICKS_PER_SECTION as usize]);
        for k in 0..n {
            let si = self.order[(start + k) % n] as usize;
            let sec = &self.secs[si];
            // with local property laws around, any block may tick there: look everywhere
            if !sec.live || !(sec.ticking || scoped) { continue; }
            ticking += 1;
            let (spos, key) = (sec.pos, sec.key);
            if (now + key) & 2047 == 0 { self.recheck(w, si); }
            let h = hash2(hash2(seed, now), key);
            for (i, x) in idx.iter_mut().enumerate() { *x = (mix(h.wrapping_add(i as u64)) & 32_767) as u16; }
            if !w.section_cells(spos, &idx, &mut cells) { continue; }
            self.stats.picks += idx.len() as u32;
            let origin = spos.origin();
            for i in 0..idx.len() {
                let c = cells[i];
                if c.is_air() { continue; }
                let (x, y, z) = local_from_index(idx[i] as usize);
                let pos = origin.offset(x as i32, y as i32, z as i32);
                let m = if scoped { self.mask(ix, w, pos, c.block()) } else { ix.mask_block(c.block()) };
                if m & (BIT_NATIVE | 1 << T_RANDOM) == 0 && c.flags() == 0 { continue; }
                self.inv += 1;
                // natives never starve; rules do once the evaluation cap of the tick is reached
                if m & BIT_NATIVE != 0 || c.flags() != 0 { self.native_tick(ix, w, pos, c); }
                if m & (1 << T_RANDOM) == 0 { continue; }
                if self.starved { self.stats.skipped_picks += 1; continue; }
                eval::fire(self, ix, w, &eval::Ctx::cell(pos, c), &Trig::RandomTick);
                if self.starved { cut = Some(start + k); }
            }
        }
        // the next tick starts with the section whose rules were cut short
        if let Some(c) = cut { self.rt_cursor = c; } else if !self.starved { self.rt_cursor = 0; }
        self.stats.ticking = ticking;
    }
    fn entity_ticks<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        let mut list = std::mem::take(&mut self.list); list.clear();
        w.ents(&mut list);
        let (now, seed) = (self.env.now, self.env.seed);
        let (touchy, watched) = (ix.any_block & (1 << T_TOUCHED) != 0, ix.any_block & (1 << T_SEES) != 0);
        for &(id, kind, def) in &list {
            if self.starved { break; }
            let slot = ix.slot_ent(kind, def);
            let m = ix.mask_of(slot);
            let random = roll(seed, now, id.0 as u64, 0xE471) & 63 == 0;
            let every = m & (1 << T_EVERY) != 0 && ix.rules_of(slot, T_EVERY).iter().any(|ri| if let Trigger::Every { ticks } = ix.rules[*ri as usize].rule.on { let t = ticks.max(l::MIN_EVERY) as u64; (now + id.0 as u64 % t).is_multiple_of(t) } else { false });
            // creatures, villagers and things lying about touch the cell they are in, or else the one under them
            // (the player's touches are raised by the player code)
            if touchy && kind.0 & (Kinds::CREATURE.0 | Kinds::VILLAGER.0 | Kinds::ITEM.0) != 0 && (now + id.0 as u64) & 3 == 0 && let Some(e) = w.ent(id) {
                let feet = BlockPos::from_vec(e.pos + Vec3::new(0.0, 0.1, 0.0));
                for p in [feet, feet.down()] {
                    let c = w.cell(p);
                    if c.is_air() { continue; }
                    if ix.mask_block(c.block()) & (1 << T_TOUCHED) != 0 { self.push(Ev::cell(Trig::Touched, p).by(Subject::Ent(id))); }
                    break;
                }
            }
            // seeing, twice a second: what creatures see of other beings their own code reports; blocks they
            // look for, what villagers and the player see, and who comes near a block that watches, are found here
            let living = kind.0 & Kinds::LIVING.0 != 0;
            if living && m & (1 << T_SEES) != 0 && (now + id.0 as u64 * 3).is_multiple_of(10) && let Some(e) = w.ent(id) { self.look_around(ix, w, &e, slot); }
            if living && watched && (now + id.0 as u64 * 7).is_multiple_of(if kind == Kinds::PLAYER { 5 } else { 10 }) && let Some(e) = w.ent(id) { self.be_seen(ix, w, &e); }
            if !random && !every { continue; }
            let ev = Ev::on(Trig::RandomTick, Subject::Ent(id), BlockPos::default());
            let Some(cx) = self.ctx(ix, w, &ev) else { continue };
            self.inv += 1;
            if random {
                if let Some(e) = &cx.me { self.native_entity_tick(ix, w, e); }
                if m & (1 << T_RANDOM) != 0 { eval::fire(self, ix, w, &cx, &Trig::RandomTick); }
            }
            if every { eval::fire(self, ix, w, &cx, &Trig::Every); }
        }
        self.list = list;
    }
    /// `Sees` for what the creature code does not report. A host whose `Sees` rule names blocks looks at 24
    /// cells around it (6 m to the sides, a little up and down): the first that one of its rules names is
    /// seen, as `Other`. Villagers and the player also see up to four beings or things within 10 m.
    fn look_around<W: Sim>(&mut self, ix: &RuleIndex, w: &W, e: &EntRef, slot: u32) {
        let host = Subject::Ent(e.id);
        let at = BlockPos::from_vec(e.pos + Vec3::new(0.0, 0.5, 0.0));
        let wants_cells = |r: &Rule| matches!(&r.on, Trigger::Sees { what } if !eval::sel_any(what) && (what.kinds.0 & Kinds::BLOCK.0 != 0 || (what.kinds.0 == 0 && (what.id.is_none() || ix.reg.block_ix.contains_key(&what.id)))));
        if ix.rules_of(slot, T_SEES).iter().any(|ri| wants_cells(&ix.rules[*ri as usize].rule)) {
            let h = roll(self.env.seed, self.env.now, e.id.0 as u64, 0x5EE5);
            'look: for k in 0..24u64 {
                let r = mix(h ^ k);
                let p = at.offset((r % 13) as i32 - 6, ((r >> 8) % 6) as i32 - 2, ((r >> 16) % 13) as i32 - 6);
                let c = w.cell(p);
                if c.is_air() { continue; }
                for ri in ix.rules_of(slot, T_SEES) {
                    if let Trigger::Sees { what } = &ix.rules[*ri as usize].rule.on && wants_cells(&ix.rules[*ri as usize].rule) && eval::sel_cell(self, ix, w, p, what, c) { self.push(Ev::on(Trig::Sees, host, at).by(Subject::Cell(p))); break 'look; }
                }
            }
        }
        if e.kind.0 & (Kinds::VILLAGER.0 | Kinds::PLAYER.0) != 0 {
            let mut ids = std::mem::take(&mut self.ids); ids.clear();
            w.near(e.pos, 10.0, 5, &mut ids);
            for id in ids.iter().filter(|id| **id != e.id).take(4) { self.push(Ev::on(Trig::Sees, host, at).by(Subject::Ent(*id))); }
            ids.clear(); self.ids = ids;
        }
    }
    /// A block with a `Sees` rule sees who comes within 5 m, sampled: eight cells around each being (32 around
    /// the player) are looked at, and a watching block among them gets the trigger with the being as `Other`.
    fn be_seen<W: Sim>(&mut self, ix: &RuleIndex, w: &W, e: &EntRef) {
        let at = BlockPos::from_vec(e.pos + Vec3::new(0.0, 0.5, 0.0));
        // nothing that watches in the sections around: nothing to look for
        let (lo, hi) = (at.offset(-5, -3, -5).section(), at.offset(5, 3, 5).section());
        let mut any = false;
        for sy in lo.y..=hi.y { for sz in lo.z..=hi.z { for sx in lo.x..=hi.x { any |= self.sec(SectionPos::new(sx, sy, sz)).is_some_and(|s| s.mask & (1 << T_SEES) != 0); } } }
        if !any { return; }
        let h = roll(self.env.seed, self.env.now, e.id.0 as u64, 0x5EE6);
        for k in 0..if e.kind == Kinds::PLAYER { 32u64 } else { 8 } {
            let r = mix(h ^ k);
            let p = at.offset((r % 11) as i32 - 5, ((r >> 8) % 7) as i32 - 3, ((r >> 16) % 11) as i32 - 5);
            let c = w.cell(p);
            if !c.is_air() && ix.mask_block(c.block()) & (1 << T_SEES) != 0 { self.push(Ev::cell(Trig::Sees, p).by(Subject::Ent(e.id))); }
        }
    }
    /// Enrol the active cells of freshly activated sections (burning, charged, flowing, `Every` hosts).
    fn scan_sections<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        if self.scan_q.is_empty() { return; }
        let mut buf = std::mem::take(&mut self.buf);
        if buf.len() != SECTION_VOLUME { buf.resize(SECTION_VOLUME, Cell::AIR); }
        let now = self.env.now;
        for _ in 0..4 {
            let Some(s) = self.scan_q.pop_front() else { break };
            let Some(&si) = self.sec_ix.get(&s) else { continue };
            self.recheck(w, si as usize);
            if !w.section_unpack(s, &mut buf) { continue; }
            let origin = s.origin();
            for (i, &c) in buf.iter().enumerate() {
                if c.is_air() { continue; }
                let (x, y, z) = local_from_index(i);
                let p = origin.offset(x as i32, y as i32, z as i32);
                let m = if self.scopes.is_empty() { ix.mask_block(c.block()) } else { self.mask(ix, w, p, c.block()) };
                let active = c.flags() & (Flag::Burning as u8 | Flag::Charged as u8) != 0 || m & (1 << T_EVERY | BIT_SOURCE) != 0 || (m & BIT_FLUID != 0 && c.level() != 0);
                if !active { continue; }
                if c.has(Flag::Burning) { let d = self.fire_delay(p); self.fire.push(now, d, p, 0, usize::MAX); }
                if c.has(Flag::Charged) { self.chk.push(now, CHARGE_CHECK, p, 0, WATER_ACTIVE_CAP); }
                if m & (1 << T_EVERY) != 0 { self.enrol_every(ix, p, c.block()); }
                if m & BIT_SOURCE != 0 { self.src.push(now, 10, p, 0, WATER_ACTIVE_CAP); }
                if m & BIT_FLUID != 0 && c.level() != 0 { let d = self.water_delay(self.props(ix, w, p, c.block()).get(Prop::Fluid)); self.water.push(now, d, p, 0, WATER_ACTIVE_CAP); }
            }
        }
        self.buf = buf;
    }
    fn housekeeping<W: Sim>(&mut self, ix: &RuleIndex, w: &mut W) {
        let now = self.env.now;
        for uid in std::mem::take(&mut self.news) {
            let Some(cr) = ix.rules.iter().find(|r| r.uid == uid) else { continue };
            let name = name_of(&ix.reg, cr.owner);
            w.history("The valley pushes back".into(), format!("The valley pushes back against {name}: it tried to multiply faster than the land allows, and the land has stopped listening."), BlockPos::default(), cr.owner);
        }
        if now & 63 == 0 { self.cool.retain(|_, ready| *ready > now); }
        if now & 255 == 0 {
            if self.burning == 0 { self.burning_in.clear(); }
        }
        if now & 1023 == 0 {
            let gone = |id: u32, w: &W| w.ent(EntityId(id)).is_none();
            self.sv.learned.retain(|id, _| !gone(*id, w));
            self.sv.mods.retain(|id, _| !gone(*id, w));
            self.sv.born.retain(|id| !gone(*id, w));
            if self.sv.died.len() > 512 { let cut = self.sv.died.len() - 512; self.sv.died.drain(..cut); }
            self.sv.counters.retain(|k, _| k.0 != 2 || k.1 < 0 || !gone(k.1 as u32, w) || k.1 >> 32 != 0);
        }
    }

    // ------------------------------------------------------------ personal property changes
    /// `Effect::ModProp` on an entity. Permanent changes drift at most 60 per property; at most 8 timed ones run at once.
    pub(crate) fn mod_prop<W: Sim>(&mut self, w: &mut W, e: &EntRef, prop: Prop, op: Math, v: u8, dur: u16) -> bool {
        let old = e.props.get(prop) as i32;
        let v = if dur == 0 { v.min(25) } else { v.min(100) } as i32;
        let mut new = match op { Math::Add => old + v, Math::Sub => old - v, Math::Set => v, Math::Min => old.min(v), Math::Max => old.max(v) }.clamp(0, 100);
        if dur == 0 && matches!(op, Math::Set | Math::Min | Math::Max) { new = new.clamp(old - 25, old + 25); }
        let m = self.sv.mods.entry(e.id.0).or_default();
        if dur == 0 {
            let drift = m.perm.iter().find(|x| x.0 == prop as u8).map(|x| x.1 as i32).unwrap_or(0);
            let total = (drift + new - old).clamp(-60, 60);
            new = (old + total - drift).clamp(0, 100);
            if new == old { return false; }
            match m.perm.iter().position(|x| x.0 == prop as u8) { Some(i) => m.perm[i].1 = (drift + new - old) as i8, None if m.perm.len() < 8 => m.perm.push((prop as u8, (new - old) as i8)), None => return false }
        } else {
            if new == old || m.timed >= 8 { return false; }
            m.timed += 1;
            self.sv.timed_seq = self.sv.timed_seq.wrapping_add(1);
            self.sv.timed.insert((self.env.now + dur as u64, e.id.0, prop as u8, self.sv.timed_seq), (new - old) as i8);
        }
        w.set_ent_prop(e.id, prop, new as u8);
        true
    }
    fn expire_mods<W: Sim>(&mut self, w: &mut W) {
        let now = self.env.now;
        while let Some((&k, &d)) = self.sv.timed.first_key_value() {
            if k.0 > now { break; }
            self.sv.timed.remove(&k);
            if let Some(m) = self.sv.mods.get_mut(&k.1) { m.timed = m.timed.saturating_sub(1); }
            if let (Some(e), Some(p)) = (w.ent(EntityId(k.1)), Prop::from_index(k.2)) { w.set_ent_prop(e.id, p, (e.props.get(p) as i32 - d as i32).clamp(0, 100) as u8); }
        }
    }
    /// Add this entity's personal changes to freshly computed instance properties (after a registry rebuild).
    pub fn apply_mods(&self, id: EntityId, props: &mut Props) {
        if let Some(m) = self.sv.mods.get(&id.0) { for &(p, d) in &m.perm { if let Some(p) = Prop::from_index(p) { props.set(p, (props.get(p) as i32 + d as i32).clamp(0, 100) as u8); } } }
        for (k, d) in self.sv.timed.iter().filter(|(k, _)| k.1 == id.0) { if let Some(p) = Prop::from_index(k.2) { props.set(p, (props.get(p) as i32 + *d as i32).clamp(0, 100) as u8); } }
    }
    /// A child made with `inherit` starts with its parent's permanent changes.
    pub(crate) fn inherit<W: Sim>(&mut self, w: &mut W, parent: &EntRef, child: EntityId) {
        let (Some(m), Some(now)) = (self.sv.mods.get(&parent.id.0), w.ent(parent.id)) else { return };
        let perm = m.perm.clone();
        for &(p, _) in &perm { if let Some(p) = Prop::from_index(p) { w.set_ent_prop(child, p, now.props.get(p)); } }
        self.sv.mods.insert(child.0, Mods { perm, timed: 0 });
    }

    // ------------------------------------------------------------ creature caps
    /// Room for one more of a species at `at`: 48 loaded, 6 per section, 600 creatures in all.
    pub fn spawn_room<W: Sim>(&mut self, w: &W, def: u16, at: BlockPos) -> bool {
        if self.spawn_tick != self.env.now { self.spawn_tick = self.env.now; self.spawned.clear(); }
        let mine = self.spawned.iter().filter(|x| x.0 == def).count() as u32;
        if w.species_count(def) + mine >= l::PER_SPECIES as u32 || w.creature_count() + self.spawned.len() as u32 >= l::CREATURES as u32 { return false; }
        let s = at.section();
        let mut ids = std::mem::take(&mut self.ids); ids.clear();
        w.near(s.origin().offset(16, 16, 16).center(), 28.0, 128, &mut ids);
        let here = ids.iter().filter_map(|id| w.ent(*id)).filter(|e| e.kind == Kinds::CREATURE && e.def == def && e.cell().section() == s).count() + self.spawned.iter().filter(|x| x.0 == def && x.1 == s).count();
        ids.clear(); self.ids = ids;
        here < 6
    }
    pub(crate) fn note_spawn(&mut self, def: u16, at: BlockPos) { self.spawned.push((def, at.section())); }
    pub(crate) fn fizzle<W: Sim>(&mut self, w: &mut W, at: BlockPos) { if self.fizzles < 8 { self.fizzles += 1; w.fx(at, sym!("fizzle"), Sym::NONE); } }
    /// A few world facts per tick about what natives did, so the ledger hears of fires and floods without a flood of events.
    pub(crate) fn note<W: Sim>(&mut self, w: &mut W, at: BlockPos, kind: EventKind) { if self.notes < 16 { self.notes += 1; w.emit(at, EntityId::NONE, kind); } }
    /// Fingerprint of everything that decides the future (saved state, queues and wheels, census), for determinism tests.
    pub fn state_hash(&self) -> u64 {
        let mut h = postcard::to_allocvec(&(&self.sv, &self.queues())).map(|b| b.chunks(8).fold(0u64, |h, c| { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); hash2(h, u64::from_le_bytes(x)) })).unwrap_or(0);
        for (i, c) in self.census.iter().enumerate() { if *c != 0 { h = hash2(h, (i as u64) << 32 | *c as u64); } }
        hash2(h, self.burning as u64)
    }
}

pub(crate) fn name_of(reg: &Registry, key: Sym) -> String {
    for kind in [ThingKind::Block, ThingKind::Creature, ThingKind::Item, ThingKind::Spell] { let t = Thing { kind, key }; if reg.exists(t) { return reg.name(t).to_lowercase(); } }
    key.as_str().replace('_', " ")
}
pub(crate) fn facing_or_up(v: Vec3) -> Vec3 { if v.length_squared() > 1e-6 { v.normalize() } else { Vec3::Y } }
