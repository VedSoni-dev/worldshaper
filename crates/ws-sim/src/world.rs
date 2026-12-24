//! The World struct and everything the three ws-sim agents share: column storage, cell access with dirty
//! tracking, entity storage with a spatial grid, events, render events. Read docs/build/sim-internals.md first.
use crate::{creatures::CreatureState, entity::Brain, inventory::Inventory, light::Light, player::Player, rules::RuleState, time::TimeState};
use glam::Vec3;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};
use ws_types::*;
use ws_voxel::{Column, Section};

// ---------------------------------------------------------------- columns

/// Columns live in a 32x32 wrap-around window (no hashing per voxel). All loaded columns lie within
/// R_UNLOAD of the player, so two loaded columns never share a slot.
pub const WIN: i32 = 32;
#[inline] fn slot_of(c: ColumnPos) -> usize { ((c.x & (WIN - 1)) | ((c.z & (WIN - 1)) << 5)) as usize }

/// One active column plus its bookkeeping. Bit i of every mask = section y index i.
pub struct Loaded {
    pub col: Column,
    /// Sections that differ from what the generator made (ever edited). These are what a save stores.
    pub edited: u8,
    /// Edited since the last `take_dirty`.
    pub save_dirty: u8,
    /// Blocks or light changed since the renderer was last told.
    pub mesh_dirty: u8,
    /// Of those, changed by the player's hand: remesh first.
    pub urgent: u8,
    pub version: [u32; 8],
    /// Tick at which the column became active.
    pub since: u64,
}

pub struct ColumnMap {
    slots: Vec<Option<Box<Loaded>>>,
    /// Active columns, sorted. Iterate this for deterministic order.
    pub order: Vec<ColumnPos>,
    /// Provided but not yet inside R_BLOCK: invisible to the sim until the player gets there.
    pub staged: BTreeMap<ColumnPos, Column>,
    /// Columns told to the renderer as gone, drained by `voxel_events`.
    pub gone: Vec<ColumnPos>,
    /// Sections waiting for a `VoxelEvent` (column, section y). Kept sorted and deduplicated by the masks.
    pub any_mesh_dirty: bool,
}
impl Default for ColumnMap { fn default() -> Self { ColumnMap { slots: (0..(WIN * WIN) as usize).map(|_| None).collect(), order: Vec::new(), staged: BTreeMap::new(), gone: Vec::new(), any_mesh_dirty: false } } }
impl ColumnMap {
    #[inline] pub fn get(&self, c: ColumnPos) -> Option<&Loaded> { match &self.slots[slot_of(c)] { Some(l) if l.col.pos == c => Some(l), _ => None } }
    #[inline] pub fn get_mut(&mut self, c: ColumnPos) -> Option<&mut Loaded> { match &mut self.slots[slot_of(c)] { Some(l) if l.col.pos == c => Some(l), _ => None } }
    #[inline] pub fn has(&self, c: ColumnPos) -> bool { self.get(c).is_some() }
    pub fn len(&self) -> usize { self.order.len() }
    pub fn is_empty(&self) -> bool { self.order.is_empty() }
    /// Insert an active column. Returns a column that had to make room (wrap collision after a teleport).
    pub(crate) fn insert(&mut self, col: Column, tick: u64) -> Option<Box<Loaded>> {
        let pos = col.pos; let s = slot_of(pos);
        let old = self.slots[s].take();
        if let Some(o) = &old { if let Ok(i) = self.order.binary_search(&o.col.pos) { self.order.remove(i); } self.gone.push(o.col.pos); }
        self.slots[s] = Some(Box::new(Loaded { col, edited: 0, save_dirty: 0, mesh_dirty: 0xFF, urgent: 0, version: [1; 8], since: tick }));
        if let Err(i) = self.order.binary_search(&pos) { self.order.insert(i, pos); }
        self.any_mesh_dirty = true;
        old
    }
    pub(crate) fn remove(&mut self, c: ColumnPos) -> Option<Box<Loaded>> {
        if !self.has(c) { return None; }
        if let Ok(i) = self.order.binary_search(&c) { self.order.remove(i); }
        self.gone.push(c);
        self.slots[slot_of(c)].take()
    }
}

/// One cell edit of this tick, in the order they happened. The rule engine drains `World::changes`
/// (neighbour triggers, active cells, census); nothing else may clear it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellChange { pub pos: BlockPos, pub old: Cell, pub new: Cell }

/// An edited section of a column that is not loaded right now (read-your-writes for headless runs and for
/// columns that come back before the save thread has them).
pub struct Parked { pub section: Arc<Section>, /** handed out by `take_dirty` at this tick */ pub taken: Option<u64> }

// ---------------------------------------------------------------- entities

mod kind_u8 {
    use serde::{Deserialize, Deserializer, Serializer}; use ws_types::EntKind;
    pub fn serialize<S: Serializer>(k: &EntKind, s: S) -> Result<S::Ok, S::Error> { s.serialize_u8(*k as u8) }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<EntKind, D::Error> {
        Ok(match u8::deserialize(d)? { 1 => EntKind::Villager, 2 => EntKind::Item, 3 => EntKind::Projectile, 4 => EntKind::FallingBlock, 5 => EntKind::Orb, _ => EntKind::Creature })
    }
}

/// Everything that moves except the player. Body fields are shared; `brain` belongs to the creatures agent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    #[serde(with = "kind_u8")] pub kind: EntKind,
    /// Index into `Registry::species` (creatures, villagers). Re-resolved from `species` on load.
    pub def: u16, pub species: Sym,
    /// Feet centre.
    pub pos: Vec3, pub prev: Vec3, pub vel: Vec3, pub yaw: f32, pub yaw_prev: f32, pub head_pitch: f32,
    pub half_w: f32, pub height: f32, pub scale: f32,
    pub on_ground: bool, pub in_water: bool,
    /// False = remove at the end of this tick. Never remove from `Entities::list` yourself.
    pub alive: bool,
    pub hp: u16, pub hp_max: u16, pub hunger_pct: u8,
    /// Instance properties: effective species props plus personal changes.
    pub props: Props,
    /// `Flag` bits.
    pub flags: u8,
    pub goal: GoalKind, pub target: EntityId, pub goal_at: BlockPos, pub goal_ticks: u16, pub speed_pct: u8,
    pub owner: EntityId,
    #[serde(skip)] pub anim: Anim,
    pub mood: Mood, pub mood_strength: u8,
    /// Tick of the last damage taken (0 = never).
    pub hurt_at: u64, pub born: u64, pub tint: u32,
    /// Row in the People table (villagers).
    pub look: u16,
    /// Payload of a dropped item, projectile or falling block.
    pub stack: ItemStack,
    /// Simulation LOD tier 0..=2, written by the creatures agent.
    pub tier: u8,
    /// Never despawned by distance (named, tamed, villagers, cairn loot).
    pub persist: bool,
    /// Ready-ticks for rule cooldowns (rule engine).
    pub cool: [u32; 16],
    pub brain: Brain,
}
impl Entity {
    pub fn new(kind: EntKind, pos: Vec3) -> Entity {
        Entity { id: EntityId::NONE, kind, def: 0, species: Sym::NONE, pos, prev: pos, vel: Vec3::ZERO, yaw: 0.0, yaw_prev: 0.0, head_pitch: 0.0, half_w: 0.3, height: 0.9, scale: 1.0,
            on_ground: false, in_water: false, alive: true, hp: 1, hp_max: 1, hunger_pct: 100, props: Props::EMPTY, flags: 0, goal: GoalKind::Idle, target: EntityId::NONE, goal_at: BlockPos::default(), goal_ticks: 0, speed_pct: 100,
            owner: EntityId::NONE, anim: Anim::Idle, mood: Mood::Content, mood_strength: 0, hurt_at: 0, born: 0, tint: 0, look: 0, stack: ItemStack::default(), tier: 0, persist: false, cool: [0; 16], brain: Brain::default() }
    }
    #[inline] pub fn kinds(&self) -> Kinds { match self.kind { EntKind::Creature => Kinds::CREATURE, EntKind::Villager => Kinds::VILLAGER, EntKind::Item => Kinds::ITEM, _ => Kinds(0x40) } }
    #[inline] pub fn block_pos(&self) -> BlockPos { BlockPos::from_vec(self.pos) }
    #[inline] pub fn center(&self) -> Vec3 { self.pos + Vec3::new(0.0, self.height * 0.5, 0.0) }
    #[inline] pub fn is_being(&self) -> bool { matches!(self.kind, EntKind::Creature | EntKind::Villager) }
    pub fn info(&self) -> EntityInfo {
        EntityInfo { id: self.id, kind: self.kinds(), species: self.species, pos: self.pos, hp_pct: if self.hp_max == 0 { 0 } else { (self.hp as u32 * 100 / self.hp_max as u32).min(100) as u8 }, hunger_pct: self.hunger_pct, goal: self.goal, target: self.target, props: self.props, flags: self.flags, owner: self.owner }
    }
}

const GRID_N: i32 = 64; // cells of 16 m, centred on the player: 1024 m square
/// Slot storage in id order (ids only grow, new entities are pushed at the end). Slots are stable within a
/// tick: removal happens only in `sweep`.
pub struct Entities {
    pub list: Vec<Entity>,
    index: FxHashMap<u32, u32>,
    pub next_id: u32,
    /// Loaded creatures per species def index (dead ones excluded after `sweep`).
    pub census: Vec<u32>,
    grid_origin: (i32, i32), grid_start: Vec<u32>, grid_items: Vec<u32>,
}
impl Default for Entities { fn default() -> Self { Entities { list: Vec::new(), index: FxHashMap::default(), next_id: 2, census: Vec::new(), grid_origin: (0, 0), grid_start: vec![0; (GRID_N * GRID_N) as usize + 1], grid_items: Vec::new() } } }
impl Entities {
    #[inline] pub fn slot(&self, id: EntityId) -> Option<usize> { self.index.get(&id.0).map(|i| *i as usize) }
    #[inline] pub fn get(&self, id: EntityId) -> Option<&Entity> { self.slot(id).map(|i| &self.list[i]).filter(|e| e.alive) }
    #[inline] pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Entity> { match self.slot(id) { Some(i) if self.list[i].alive => Some(&mut self.list[i]), _ => None } }
    pub fn len(&self) -> usize { self.list.len() }
    pub fn is_empty(&self) -> bool { self.list.is_empty() }
    /// Adds the entity and gives it an id. None at the hard cap (`limits::ENTITIES`).
    pub fn spawn(&mut self, mut e: Entity) -> Option<EntityId> {
        if self.list.len() >= limits::ENTITIES { return None; }
        let id = EntityId(self.next_id); self.next_id += 1;
        e.id = id; e.alive = true; e.prev = e.pos; e.yaw_prev = e.yaw;
        if e.is_being() { let d = e.def as usize; if self.census.len() <= d { self.census.resize(d + 1, 0); } self.census[d] += 1; }
        self.index.insert(id.0, self.list.len() as u32); self.list.push(e);
        Some(id)
    }
    /// Put back an entity that was taken out with its id (settlers stored while the player was far). Only
    /// between ticks' phases that hold no slots: the list is re-sorted and re-indexed.
    pub(crate) fn restore(&mut self, mut e: Entity) -> bool {
        if self.list.len() >= limits::ENTITIES || e.id.0 < 2 || self.index.contains_key(&e.id.0) { return false; }
        e.alive = true; e.prev = e.pos; e.yaw_prev = e.yaw;
        self.next_id = self.next_id.max(e.id.0 + 1);
        let at = self.list.partition_point(|x| x.id < e.id);
        self.list.insert(at, e);
        self.reindex(); true
    }
    /// Take an entity out of the world, keeping it whole (the other half of `restore`).
    pub(crate) fn take_out(&mut self, id: EntityId) -> Option<Entity> {
        let i = self.slot(id)?; let e = self.list.remove(i); self.reindex(); Some(e)
    }
    /// Mark for removal at the end of the tick.
    pub fn remove(&mut self, id: EntityId) { if let Some(i) = self.slot(id) { self.list[i].alive = false; } }
    /// Drop dead entities, rebuild the id index and the census. Called once per tick by the lead.
    pub(crate) fn sweep(&mut self) {
        // nothing leaves the world: a save would refuse it
        let lim = WORLD_LIMIT as f32 - 1.0; for e in &mut self.list { if e.pos.x.abs() > lim || e.pos.z.abs() > lim { e.pos.x = e.pos.x.clamp(-lim, lim); e.pos.z = e.pos.z.clamp(-lim, lim); e.vel.x = 0.0; e.vel.z = 0.0; } }
        if self.list.iter().all(|e| e.alive) { return; }
        self.list.retain(|e| e.alive);
        self.reindex();
    }
    pub(crate) fn reindex(&mut self) {
        self.index.clear(); self.census.fill(0);
        for (i, e) in self.list.iter().enumerate() {
            self.index.insert(e.id.0, i as u32);
            if e.is_being() { let d = e.def as usize; if self.census.len() <= d { self.census.resize(d + 1, 0); } self.census[d] += 1; }
        }
    }
    #[inline] fn cell_of(&self, x: f32, z: f32) -> usize {
        let cx = (((x.floor() as i32) >> 4) - self.grid_origin.0).clamp(0, GRID_N - 1); let cz = (((z.floor() as i32) >> 4) - self.grid_origin.1).clamp(0, GRID_N - 1);
        (cx + cz * GRID_N) as usize
    }
    /// Counting sort of all live entities into 16 m cells. No allocation once warm.
    pub(crate) fn rebuild_grid(&mut self, center: Vec3) {
        self.grid_origin = (((center.x.floor() as i32) >> 4) - GRID_N / 2, ((center.z.floor() as i32) >> 4) - GRID_N / 2);
        self.grid_start.fill(0);
        for i in 0..self.list.len() { if self.list[i].alive { let c = self.cell_of(self.list[i].pos.x, self.list[i].pos.z); self.grid_start[c + 1] += 1; } }
        for i in 1..self.grid_start.len() { self.grid_start[i] += self.grid_start[i - 1]; }
        self.grid_items.clear(); self.grid_items.resize(*self.grid_start.last().unwrap_or(&0) as usize, 0);
        // fill from the back so that each cell lists slots in ascending order
        for i in (0..self.list.len()).rev() { if self.list[i].alive { let c = self.cell_of(self.list[i].pos.x, self.list[i].pos.z); self.grid_start[c + 1] -= 1; let at = self.grid_start[c + 1] as usize; self.grid_items[at] = i as u32; } }
        // grid_start[c + 1] now holds the start of cell c; shift down by one
        for c in 0..(GRID_N * GRID_N) as usize { self.grid_start[c] = self.grid_start[c + 1]; }
        let n = (GRID_N * GRID_N) as usize; self.grid_start[n] = self.grid_items.len() as u32;
    }
    /// Calls `f(slot, entity)` for every live entity whose feet are within `r` of `p`, in a fixed order
    /// (cell by cell, slots ascending). Entities spawned this tick are not in the grid yet.
    pub fn for_near(&self, p: Vec3, r: f32, mut f: impl FnMut(usize, &Entity)) {
        let r2 = r * r;
        let c0 = (((((p.x - r).floor() as i32) >> 4) - self.grid_origin.0).clamp(0, GRID_N - 1), ((((p.z - r).floor() as i32) >> 4) - self.grid_origin.1).clamp(0, GRID_N - 1));
        let c1 = (((((p.x + r).floor() as i32) >> 4) - self.grid_origin.0).clamp(0, GRID_N - 1), ((((p.z + r).floor() as i32) >> 4) - self.grid_origin.1).clamp(0, GRID_N - 1));
        for cz in c0.1..=c1.1 { for cx in c0.0..=c1.0 {
            let c = (cx + cz * GRID_N) as usize;
            for k in self.grid_start[c]..self.grid_start[c + 1] {
                let i = self.grid_items[k as usize] as usize;
                if let Some(e) = self.list.get(i) && e.alive && e.pos.distance_squared(p) <= r2 { f(i, e); }
            }
        } }
    }
}

// ---------------------------------------------------------------- deferred work owned by the lead

/// A creation that is still forming in the world (fusion.md 8).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FormingJob { pub id: u32, pub creation: Creation, pub at: BlockPos, pub done_at: u64, pub deadline: u64, pub how: Verb, pub words: String, pub color: u32, pub instability: u8, pub waiting_ai: bool, pub count: u16, /** given back if it is cancelled */ pub inputs: Vec<ItemStack>, pub from: Vec3, pub started: u64, /** the result already exists in this world */ pub known: bool, /** things the sentence invented on the way; registered before the creation itself */ pub parts: Vec<Creation>, /** Wonder paid, given back if it is cancelled */ pub wonder: u16 }
/// A structure being stamped a few blocks per tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StampJob { pub structure: Sym, pub at: BlockPos, pub turn: u8, pub rate: u16, pub next: u32, pub by: EntityId }
/// A station job (hearth, kiln...) or hand craft in progress.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CraftJob { pub recipe: Sym, pub left: u8, pub ticks_left: u16, pub total: u16, pub material: Sym }
/// Contents of a crate or cairn block.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chest { pub slots: Vec<ItemStack>, pub cairn: bool, pub made: u64 }

/// The people of one settlement of the wild: bodies in the world, or put by while the player is far away.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settled { pub center: BlockPos, pub out: Vec<EntityId>, pub stored: Vec<Entity> }

/// Cached lookups that depend on the registry. Rebuilt whenever the registry is.
#[derive(Clone, Default)]
pub struct Ids { pub cairn: BlockId, /** per block id: `physics::L_*` bits */ pub shape: Vec<u8> }

pub struct World {
    // ---- identity
    pub settings: WorldSettings, pub profile: PlayerProfile, pub seed: u64,
    /// Number of the tick being simulated (first tick = 1). `tick - 1` ticks are complete.
    pub tick: u64,
    pub reg: Arc<Registry>,
    /// Runtime definitions in registration order, with the block id each block got.
    pub creations: Vec<(u16, Creation)>,
    pub ids: Ids,
    pub generator: ws_gen::Generator,
    // ---- voxels
    pub cols: ColumnMap,
    pub changes: Vec<CellChange>,
    pub edits_this_tick: u32,
    pub lightq: Light,
    pub parked: BTreeMap<SectionPos, Parked>,
    /// Columns that were active when the world was saved and must be back before the first tick.
    pub must_have: Vec<ColumnPos>,
    /// True while columns of a loaded save are being put back (`on_column` hooks: rebuild derived data only,
    /// nothing was away, do not catch up or repopulate).
    pub restoring: bool,
    /// True until the first tick of a new or loaded world: provided columns go straight in (stream.rs).
    pub booting: bool,
    /// Columns put in place while booting; their hooks run at the next tick, in sorted order.
    pub(crate) boot_new: Vec<ColumnPos>, pub(crate) boot_restoring: bool,
    // ---- things that move
    pub ents: Entities, pub player: Player, pub inv: Inventory,
    // ---- facts of this tick and the last
    pub events: Vec<Event>, pub events_prev: Vec<Event>,
    pub(crate) carry: usize, pub(crate) carry_prev: usize, pub(crate) think_mark: usize,
    pub ops: Vec<Op>,
    pub render: Vec<RenderEvent>,
    // ---- systems
    pub time: TimeState,
    pub law: ws_law::LawState, pub mind: ws_mind::MindState, pub magic: ws_create::magic::MagicState, pub director: ws_law::director::Director,
    pub rules: RuleState, pub creatures: CreatureState, pub gifts: crate::gifts::GiftState, /** help for beginners (guide.rs) */ pub guide: crate::guide::GuideState, /** moves, bosses, the Nemesis (moves.rs) */ pub moves: crate::moves::MoveState, /** makings on trial (proving.rs) */ pub proving: crate::proving::ProvingState, /** the mystery and the errands (story.rs) */ pub story: ws_law::story::Story, /** decisions that come back */ pub echo: ws_law::echo::EchoState, /** the village looks after its own (village.rs) */ pub village: crate::village::VillageState,
    // ---- derived, refreshed when laws change
    pub dials: [u32; Dial::ALL.len()],
    pub laws_view: Vec<Law>,
    pub(crate) law_sig: u64,
    /// Changes when the gifts shown in the HUD may have changed (bump it from gifts.rs).
    pub gifts_sig: u64,
    /// Every spell of the registry, compiled: the Creative spell book.
    pub(crate) all_spells: Vec<SpellDef>,
    /// Some active law changes properties only inside a region or sphere.
    pub has_scoped: bool,
    pub bases: Vec<(BlockPos, u16, u32)>,
    // ---- lead-owned gameplay state
    pub forming: Vec<FormingJob>, pub(crate) forming_serial: u32, pub stamps: Vec<StampJob>,
    pub chests: BTreeMap<BlockPos, Chest>,
    /// Saddlebags of tame pack animals by entity id, with where the animal last stood.
    pub packs: BTreeMap<u32, (BlockPos, Chest)>,
    /// Authored key of each villager body (`EntityInfo::species` for villagers), by entity id.
    pub villager_keys: BTreeMap<u32, Sym>,
    /// Crates of generated structures that have paid out their loot.
    pub looted: std::collections::BTreeSet<BlockPos>,
    /// Settlements of the wild that have been peopled, by settlement id (never invented twice).
    pub settled: BTreeMap<u64, Settled>, pub(crate) settled_at: BlockPos,
    /// What is written on signs.
    pub signs: BTreeMap<BlockPos, String>,
    /// Creations the player retired: still defined, no longer offered or spreading.
    pub retired: Vec<Thing>,
    /// Ticks still to run without input (Command::SkipTicks).
    pub skip: u32,
    pub(crate) stations: Vec<StationKind>, pub(crate) pressures: Vec<Pressure>, pub(crate) pressures_at: u64, pub(crate) pressures_sig: u64,
    pub(crate) settings_ver: u32, pub(crate) settings_arc: Arc<WorldSettings>,
    pub(crate) history_arc: Arc<Vec<HistoryEntry>>, pub(crate) history_len: usize, pub(crate) history_sig: u64,
    pub people: Vec<Appearance>, pub(crate) people_dirty: bool,
    pub(crate) hud: Arc<HudView>, pub(crate) hud_dirty: bool, pub(crate) hud_sig: u64,
    pub(crate) registry_dirty: bool,
    pub paused: bool,
    /// A pocket world of the Proving Ground: no landmarks, no hints, nobody watching.
    pub pocket: bool,
    pub(crate) scratch_cols: Vec<ColumnPos>,
    /// Per-phase microseconds of the last tick when profiling is on (telemetry, not simulation state).
    pub(crate) phase_us: Option<Vec<(&'static str, u32)>>,
}

impl World {
    // ------------------------------------------------------------ cells
    /// Active column at this position.
    #[inline] pub fn column(&self, c: ColumnPos) -> Option<&Loaded> { self.cols.get(c) }
    #[inline] pub fn is_loaded(&self, p: BlockPos) -> bool { self.cols.has(p.column()) }
    /// AIR when not loaded or outside the height range.
    #[inline] pub fn get_cell(&self, p: BlockPos) -> Cell {
        if (p.y as u32) >= WORLD_HEIGHT as u32 { return Cell::AIR; }
        match self.cols.get(p.column()) { Some(l) => l.col.sections[(p.y >> SECTION_BITS) as usize].get(p.local()), None => Cell::AIR }
    }
    #[inline] pub fn block(&self, p: BlockPos) -> BlockId { self.get_cell(p).block() }
    /// Effective properties of the block at `p`.
    #[inline] pub fn bprops(&self, p: BlockPos) -> &Props { self.reg.bprops(self.get_cell(p).block()) }
    #[inline] pub fn def_at(&self, p: BlockPos) -> &BlockDef { self.reg.block(self.get_cell(p).block()) }
    /// Collides as a full cube.
    #[inline] pub fn solid(&self, p: BlockPos) -> bool { let c = self.get_cell(p); !c.is_air() && self.reg.bprops(c.block()).get(Prop::Solid) >= 50 }
    /// Air, fluid or a plant: may be overwritten by soft placement.
    pub fn replaceable(&self, p: BlockPos) -> bool {
        let c = self.get_cell(p); if c.is_air() { return true; }
        let pr = self.reg.bprops(c.block()); pr.get(Prop::Solid) < 50 && (pr.has(Prop::Fluid) || pr.get(Prop::Hard) <= 5 || matches!(self.reg.block(c.block()).shape, Shape::Cross | Shape::Tuft))
    }
    /// The only way to change a voxel. Returns the old cell when something changed; None when the position
    /// is not loaded, out of range or already holds `c`. Marks the section for saving and remeshing, keeps
    /// the height map, queues light and appends to `changes`.
    pub fn set_cell(&mut self, p: BlockPos, c: Cell) -> Option<Cell> { self.set_cell_ex(p, c, false) }
    /// Same, flagged as a hand edit so that the renderer remeshes it first.
    pub fn set_cell_urgent(&mut self, p: BlockPos, c: Cell) -> Option<Cell> { self.set_cell_ex(p, c, true) }
    fn set_cell_ex(&mut self, p: BlockPos, c: Cell, urgent: bool) -> Option<Cell> {
        if (p.y as u32) >= WORLD_HEIGHT as u32 || p.x.unsigned_abs() >= WORLD_LIMIT as u32 || p.z.unsigned_abs() >= WORLD_LIMIT as u32 { return None; }
        let sy = (p.y >> SECTION_BITS) as usize; let li = p.local();
        let l = self.cols.get_mut(p.column())?;
        let old = l.col.sections[sy].get(li);
        if old == c { return None; }
        Arc::make_mut(&mut l.col.sections[sy]).set(li, c);
        let bit = 1u8 << sy;
        l.edited |= bit; l.save_dirty |= bit; l.mesh_dirty |= bit; if urgent { l.urgent |= bit; }
        l.version[sy] = l.version[sy].wrapping_add(1);
        // height map: y of the highest non-air cell + 1
        let hi = ((p.x & 31) | ((p.z & 31) << 5)) as usize; let h = l.col.height[hi] as i32;
        if !c.is_air() { if p.y + 1 > h { l.col.height[hi] = (p.y + 1) as u16; } }
        else if p.y + 1 == h {
            let mut y = p.y - 1;
            while y >= 0 && l.col.sections[(y >> SECTION_BITS) as usize].get(BlockPos::new(p.x, y, p.z).local()).is_air() { y -= 1; }
            l.col.height[hi] = (y + 1) as u16;
        }
        self.cols.any_mesh_dirty = true;
        // sections that see this cell in their one-cell border must remesh too
        let (lx, ly, lz) = (p.x & 31, p.y & 31, p.z & 31);
        if lx == 0 || lx == 31 || ly == 0 || ly == 31 || lz == 0 || lz == 31 {
            let rng = |v: i32| -> (i32, i32) { (if v == 0 { -1 } else { 0 }, if v == 31 { 1 } else { 0 }) };
            let (xr, yr, zr) = (rng(lx), rng(ly), rng(lz)); let me = p.section();
            for dz in zr.0..=zr.1 { for dx in xr.0..=xr.1 { for dy in yr.0..=yr.1 {
                if dx == 0 && dy == 0 && dz == 0 { continue; }
                self.touch_section(SectionPos::new(me.x + dx, me.y + dy, me.z + dz), urgent);
            } } }
        }
        self.edits_this_tick += 1;
        self.changes.push(CellChange { pos: p, old, new: c });
        self.lightq.engine.edit(p, old, c); self.lightq.touched(p.column());
        Some(old)
    }
    /// Replace only the block id, keeping level 0 and no flags.
    #[inline] pub fn set_block(&mut self, p: BlockPos, b: BlockId) -> Option<Cell> { self.set_cell(p, Cell::new(b)) }
    /// Ask for a remesh of a section without changing it.
    pub fn touch_section(&mut self, s: SectionPos, urgent: bool) {
        if !s.in_height() { return; }
        if let Some(l) = self.cols.get_mut(s.column()) { let bit = 1u8 << s.y; l.mesh_dirty |= bit; if urgent { l.urgent |= bit; } l.version[s.y as usize] = l.version[s.y as usize].wrapping_add(1); self.cols.any_mesh_dirty = true; }
    }
    /// Raw light byte: sky in the high nibble, block light in the low. 0xF0 when not loaded.
    #[inline] pub fn light_raw(&self, p: BlockPos) -> u8 {
        if p.y >= WORLD_HEIGHT { return 0xF0; }
        if p.y < 0 { return 0; }
        match self.cols.get(p.column()) { Some(l) => l.col.light[(p.y >> SECTION_BITS) as usize].raw(p.local()), None => 0xF0 }
    }
    /// 0..=15: block light and sky light scaled by the time of day and weather.
    #[inline] pub fn light_at(&self, p: BlockPos) -> u8 { ws_voxel::effective_light(self.light_raw(p), 15 - self.time.sky_light.min(15)) }
    /// y of the highest non-air cell + 1, None when not loaded.
    #[inline] pub fn height_at(&self, x: i32, z: i32) -> Option<i32> { self.cols.get(ColumnPos::new(x >> 5, z >> 5)).map(|l| l.col.height[((x & 31) | ((z & 31) << 5)) as usize] as i32) }
    /// Feet y of the highest place to stand in this column of cells (solid below, not solid there).
    pub fn stand_y(&self, x: i32, z: i32) -> Option<i32> {
        let mut y = self.height_at(x, z)?;
        while y > 0 && !self.solid(BlockPos::new(x, y - 1, z)) { y -= 1; }
        Some(y)
    }
    /// True when nothing but air and see-through cells are above `p`.
    #[inline] pub fn sees_sky(&self, p: BlockPos) -> bool { self.light_raw(p.up()) >> 4 == 15 }
    pub fn biome_at(&self, x: i32, z: i32) -> Sym {
        match self.cols.get(ColumnPos::new(x >> 5, z >> 5)) { Some(l) => self.reg.biomes.get(l.col.biomes[((x & 31) | ((z & 31) << 5)) as usize] as usize).map(|b| b.key).unwrap_or(Sym::NONE), None => Sym::NONE }
    }

    // ------------------------------------------------------------ facts
    /// Record a fact of this tick. Read next tick by the rule engine (`last_events`) and this tick by
    /// mind, magic, law and Director. Dropped silently over `limits::EVENTS_PER_TICK`.
    pub fn emit(&mut self, pos: BlockPos, actor: EntityId, kind: EventKind) {
        if self.events.len() < limits::EVENTS_PER_TICK { self.events.push(Event { tick: self.tick, pos, actor, kind }); }
    }
    /// Events emitted so far during this tick.
    #[inline] pub fn events_this_tick(&self) -> &[Event] { &self.events[self.carry.min(self.events.len())..] }
    /// Every event emitted during the previous tick, each exactly once.
    #[inline] pub fn last_events(&self) -> &[Event] { &self.events_prev[self.carry_prev.min(self.events_prev.len())..] }
    pub fn fx(&mut self, at: Vec3, fx: Sym, color: u32, n: u8) { self.render.push(RenderEvent::Fx { at, fx, color, n }); }
    pub fn sound(&mut self, at: Vec3, sound: Sym, gain: f32, pitch: f32) { self.render.push(RenderEvent::Sound { at, sound, gain, pitch }); }
    pub fn toast(&mut self, title: &str, text: &str, icon: Sym) { self.render.push(RenderEvent::Toast { title: title.into(), text: text.into(), icon, entry: EntryId(0) }); }
    /// Counter-based randomness for this tick. `salt` distinguishes call sites.
    #[inline] pub fn rng(&self, entity: u64, salt: u64) -> Rng { Rng::new(self.seed, self.tick, entity, salt) }

    // ------------------------------------------------------------ entities
    /// Player first when in range, then entities nearest first. `out` is cleared.
    pub fn near_infos(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>) {
        out.clear();
        if !self.player.dead && self.player.pos.distance_squared(p) <= r * r { out.push(self.player_info()); }
        self.ents.for_near(p, r, |_, e| out.push(self.info_of(e)));
        out.sort_by(|a, b| a.pos.distance_squared(p).total_cmp(&b.pos.distance_squared(p)).then(a.id.cmp(&b.id)));
        out.truncate(max);
    }
    /// `Entity::info`, with a villager's own key as its species (who it is, not what it is).
    pub fn info_of(&self, e: &Entity) -> EntityInfo {
        let mut i = e.info();
        if e.kind == EntKind::Villager && let Some(k) = self.villager_keys.get(&e.id.0) { i.species = *k; }
        i
    }
    pub fn player_info(&self) -> EntityInfo {
        let pl = &self.player;
        EntityInfo { id: EntityId::PLAYER, kind: Kinds::PLAYER, species: Sym::NONE, pos: pl.pos, hp_pct: (pl.hp / 1000).clamp(0, 100) as u8, hunger_pct: (pl.food / 1000).clamp(0, 100) as u8, goal: GoalKind::Idle, target: pl.target_entity, props: pl.eff, flags: pl.flags, owner: EntityId::NONE }
    }
    /// Position of any entity including the player.
    pub fn pos_of(&self, id: EntityId) -> Option<Vec3> { if id == EntityId::PLAYER { Some(self.player.pos) } else { self.ents.get(id).map(|e| e.pos) } }
    /// Write on a sign-role block (empty text wipes it). The command for it does not exist in ws-types yet.
    pub fn set_sign(&mut self, at: BlockPos, text: &str) -> bool {
        if !self.is_loaded(at) || self.def_at(at).role != BlockRole::Sign { return false; }
        let text = ws_types::text::clean(text, 120);
        if text.is_empty() { self.signs.remove(&at); } else { if self.signs.len() >= 4096 && !self.signs.contains_key(&at) { return false; } self.signs.insert(at, text); }
        self.hud_dirty = true; true
    }
    /// Drop an item stack into the world as an entity. Returns its id.
    pub fn drop_item(&mut self, at: Vec3, stack: ItemStack, vel: Vec3) -> Option<EntityId> {
        if stack.is_empty() { return None; }
        let mut e = Entity::new(EntKind::Item, at); e.half_w = 0.15; e.height = 0.3; e.vel = vel; e.born = self.tick; e.stack = stack;
        self.ents.spawn(e)
    }
}
