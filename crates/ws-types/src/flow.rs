//! What flows between threads and crates: Commands in, Events and Ops inside, Snapshot and RenderEvents out.
use crate::{coords::*, law::*, props::Props, registry::Registry, rules::*, settings::*, sym::Sym, things::*};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Movement intent for one tick. Coalesced: only the last one per tick counts.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct MoveInput { /** strafe right, forward; -1..=1 */ pub dir: [f32; 2], pub yaw: f32, pub pitch: f32, pub jump: bool, pub sprint: bool, pub crouch: bool, /** flying up/down */ pub rise: f32 }

/// The only way anything outside the simulation changes it. Logged, so replays are exact.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Command {
    Move(MoveInput), /** Hold to dig the targeted block or attack; the sim raycasts from the player's eyes. */ Dig(bool), Attack, Use, /** Place the selected block at the raycast target. */ Place, Pick,
    SelectSlot(u8), MoveStack { from: u8, to: u8, count: u16 }, DropSlot { slot: u8, all: bool }, /** Slot -> armour or back. */ Equip { slot: u8 }, Eat { slot: u8 }, SetFly(bool),
    Craft { recipe: Sym, count: u8, /** slot of the workable material, 255 = none */ material: u8 }, Fuse { a: u8, b: u8, /** 255 = none */ binder: u8 }, Describe { words: String }, CreativeGive { thing: Thing, count: u16 },
    CrateMove { crate_at: BlockPos, from_crate: bool, slot: u8, count: u16 },
    Say { to: EntityId, words: String }, Give { to: EntityId, slot: u8, count: u16 }, Trade { with: EntityId, offer: u8, count: u16, want: Thing }, RingBell { at: BlockPos }, Mount { target: EntityId }, Sleep { at: BlockPos },
    Cast { spell: Sym }, LearnSpell { spell: SpellDef }, Respawn,
    LawStatus { law: LawId, status: LawStatus }, SetOptions(Box<WorldSettings>), SetLook(Box<PlayerProfile>), RetireCreation(Thing), PlaceBuilding { key: Sym, at: BlockPos, turn: u8 }, Import(Box<Creation>), SaveBuilding { a: BlockPos, b: BlockPos, name: String },
    /** AI results arrive as data and are validated like any import. */ Ai(Box<AiReply>),
    /** Creative, or with the matching gift; a plain sentence becomes a law. */ WriteLaw { words: String }, SetWeather(WeatherKind),
    /** Lawspeaking 2: strengthen or weaken one law a little. */ NudgeLaw { law: LawId, up: bool }, /** Take a made thing apart. */ Dismantle { slot: u8 }, /** Words on a sign. */ WriteSign { at: BlockPos, text: String },
    PinQuest(Sym), DropQuest(Sym), LinkClues { a: Sym, b: Sym }, /** Change something you made, in words: "bigger", "make it follow me". */ Tweak { thing: Thing, words: String }, /** Back to an earlier version. */ Untweak { thing: Thing }, AskHelp,
    /** Debug and playtest bots only. */ Teleport { x: f32, y: f32, z: f32 }, SkipTicks(u32), SetTime(u32),
    /** The player walked away from the conversation (closed the Talk panel). */ EndTalk,
}

/// A shareable creation. The same record is used by fusion, describe, AI, the library and world files.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Creation { Block(BlockDef), Item(ItemDef), Species(SpeciesDef), Spell(SpellDef), Building(StructureDef) }
impl Creation {
    pub fn thing(&self) -> Thing { match self { Creation::Block(d) => Thing::block(d.key), Creation::Item(d) => Thing::item(d.key), Creation::Species(d) => Thing::creature(d.key), Creation::Spell(d) => Thing::spell(d.key), Creation::Building(d) => Thing { kind: ThingKind::Building, key: d.key } } }
    pub fn name(&self) -> &str { match self { Creation::Block(d) => &d.name, Creation::Item(d) => &d.name, Creation::Species(d) => &d.name, Creation::Spell(d) => &d.name, Creation::Building(d) => &d.name } }
}

/// Something asked of the AI thread. Never blocks: every request already has a procedural answer in play.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum AiRequest { Enrich { id: u32, words: String, draft: Box<Creation> }, Dialogue { id: u32, villager: EntityId, persona: String, context: String, said: String, draft: String }, Flavor { id: u32, entry: EntryId, title: String, text: String }, WorldFromWords { id: u32, words: String } }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum AiReply { Enriched { id: u32, creation: Creation }, /** A whole small mod, best draft first; every part goes through the Proving Ground. */ Pack { id: u32, drafts: Vec<Vec<Creation>>, laws: Vec<Law>, note: String }, Dialogue { id: u32, villager: EntityId, line: String }, Flavor { id: u32, entry: EntryId, title: String, text: String }, World { id: u32, settings: Box<WorldSettings>, truth: String }, Failed { id: u32 } }

/// Facts about what happened this tick. Read by ws-law (ledger), ws-mind (witnesses), Director, audio and the rule engine.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Event { pub tick: u64, pub pos: BlockPos, /** Who did it; PLAYER for player deeds, NONE for nature. */ pub actor: EntityId, pub kind: EventKind }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum EventKind {
    BlockBroken { block: Sym }, BlockPlaced { block: Sym }, BlockChanged { from: Sym, to: Sym }, TreeFelled { tree: Sym, logs: u16 }, Ignited { block: Sym }, Exploded { r: u8 },
    Hurt { who: EntityId, species: Sym, amount: u16, kind: DamageKind }, Killed { who: EntityId, species: Sym }, Born { who: EntityId, species: Sym }, Tamed { who: EntityId, species: Sym }, Fed { who: EntityId, species: Sym, item: Sym },
    PlayerDied { kind: DamageKind }, Respawned, Slept, Ate { item: Sym }, Crafted { thing: Thing, count: u16 }, Harvested { crop: Sym }, Planted { crop: Sym }, Moved { meters: u16 }, IdleFor { ticks: u32 }, Landmark { key: Sym }, BiomeEntered { biome: Sym },
    Said { to: EntityId, words: String }, ClaimMade { topic: Sym, text: String, believed: u8 }, ConvictionSpread { topic: Sym, text: String, holders: u8, of: u8 }, Gave { to: EntityId, thing: Thing, count: u16 }, Traded { with: EntityId, thing: Thing }, Stole { from: EntityId, thing: Thing }, BellRung, VillagerMood { who: EntityId, mood: Mood },
    Created { thing: Thing, how: Verb, words: String }, CreationStage { thing: Thing, stage: u8 }, Cast { spell: Sym, clean: bool }, Miscast { spell: Sym, severity: u8 }, Omen { text: String }, LawBorn { law: LawId, key: Sym }, LawChanged { law: LawId, status: LawStatus },
    DayPhase(Phase), WeatherStarted(WeatherKind), SeasonStarted(u8), SignalFired { signal: Sym }, Recorded { kind: Sym }, BaseFound { blocks: u16 }, GiftEarned { gift: Gift, level: u8, how: String },
}

/// Changes requested by the thinking crates (mind, law, Director, magic). ws-sim validates and applies them in order. Deterministic, not logged.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Op {
    Goal { who: EntityId, goal: GoalKind, target: EntityId, at: BlockPos, ticks: u16, speed_pct: u8 }, Speech { who: EntityId, text: String, mood: Mood, /** true = shown in the talk box, false = bubble only */ reply: bool }, SetMood { who: EntityId, mood: Mood, strength: u8 },
    ProposeLaw(Box<Law>), SetLaw { law: LawId, status: LawStatus, why: String }, Record(Box<HistoryEntry>), Toast { title: String, text: String, icon: Sym },
    Spawn { species: Sym, at: BlockPos, count: u8, r: u8 }, SpawnVillager(Box<AuthoredVillager>), Kill { who: EntityId }, Hurt { who: EntityId, amount: u16, kind: DamageKind, by: EntityId }, Register(Box<Creation>), Retire(Thing),
    SetBlock { at: BlockPos, to: Sym, /** only if the target is replaceable: air, fluid, plants */ soft: bool }, Ignite { at: BlockPos }, Stamp { structure: Sym, at: BlockPos, turn: u8, /** blocks per tick */ rate: u16 }, Weather { kind: WeatherKind, ticks: u32 }, Explode { at: BlockPos, r: u8, power: u8 },
    Fx { at: BlockPos, fx: Sym, color: u32, sound: Sym }, Forming { at: BlockPos, kind: ThingKind, ticks: u16, color: u32 }, Ripple { at: BlockPos, color: u32 }, GiveItem { to: EntityId, thing: Thing, count: u16 }, TakeItem { from: EntityId, thing: Thing, count: u16 }, Ai(Box<AiRequest>), Emit(Box<Event>),
}

/// Read access to the simulated world for the thinking crates. Implemented by ws-sim.
pub trait WorldRead {
    fn tick(&self) -> u64; fn seed(&self) -> u64; fn settings(&self) -> &WorldSettings; fn registry(&self) -> &Registry;
    /// AIR when not loaded.
    fn cell(&self, p: BlockPos) -> Cell; fn loaded(&self, p: BlockPos) -> bool; /** 0..=15, sky and block light combined for the current time of day. */ fn light(&self, p: BlockPos) -> u8;
    /// First standable y at or below the top of the column, or None when unloaded.
    fn surface_y(&self, x: i32, z: i32) -> Option<i32>; fn biome(&self, x: i32, z: i32) -> Sym;
    /// Entities within r metres, nearest first, at most max.
    fn near(&self, p: Vec3, r: f32, max: usize, out: &mut Vec<EntityInfo>); fn entity(&self, id: EntityId) -> Option<EntityInfo>;
    fn time_of_day(&self) -> f32; fn weather(&self) -> WeatherKind; fn laws(&self) -> &[Law]; fn dial(&self, d: Dial) -> u32;
    /// Player-built areas: centre, radius, block count.
    fn bases(&self) -> &[(BlockPos, u16, u32)];
    fn count_species(&self, s: Sym) -> u32;
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EntityInfo { pub id: EntityId, pub kind: Kinds, pub species: Sym, pub pos: Vec3, pub hp_pct: u8, pub hunger_pct: u8, pub goal: GoalKind, pub target: EntityId, pub props: Props, pub flags: u8, pub owner: EntityId }

// ---------- sim -> render ----------
/// Published every tick. Continuous state only; may be skipped by the renderer.
#[derive(Clone, Default)]
pub struct Snapshot { pub tick: u64, /** Stamped by the tick runner, not sim state. */ pub publish_ns: u64, pub player: PlayerView, pub ents: Vec<EntView>, pub sky: SkyState, pub hud: Arc<HudView>, pub paused: bool }
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerView { /** feet */ pub prev: Vec3, pub pos: Vec3, pub eye: f32, pub on_ground: bool, pub in_water: bool, pub flying: bool, pub hurt_flash: f32, pub target: Option<(BlockPos, Face)>, pub target_entity: EntityId, /** 0..=1 dig progress */ pub dig: f32, pub swing: u8, pub speed: f32, pub dead: bool, /** 0..=15 light the player gives off (worn or held) */ pub glow: u8 }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntView { /** sky << 4 | block light where it stands */ pub light: u8, /** 0..=15 light it gives off */ pub glow: u8, /** what it is looking at, NONE = ahead */ pub look_at: EntityId, pub id: EntityId, /** index into Registry::species, or see kind */ pub def: u16, pub kind: EntKind, pub prev: Vec3, pub pos: Vec3, pub yaw_prev: f32, pub yaw: f32, pub head_pitch: f32, pub scale: f32, pub speed: f32, pub anim: Anim, pub mood: Mood, pub mood_strength: u8, pub flags: u8, pub tint: u32, /** ticks since hurt, 255 = never */ pub hurt: u8, /** row in RenderEvent::Person tables */ pub look: u16, /** dropped item or thrown thing */ pub thing: Thing }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum EntKind { #[default] Creature, Villager, Item, Projectile, FallingBlock, Orb }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Anim { #[default] Idle, Walk, Run, Swim, Fly, Attack, Eat, Sleep, Work, Talk, Worship, Dead, Sit }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyState { /** 0..1, 0 = sunrise, 0.25 noon, 0.5 sunset, 0.75 midnight */ pub time: f32, pub day: u32, pub moon_phase: f32, pub moon_size: f32, pub moons: u8, pub stars: f32, pub cloud: f32, pub wind: [f32; 2], pub weather: WeatherKind, pub weather_strength: f32, pub wetness: f32, pub snow: f32, pub fog: f32, pub season: u8, pub sky_tint: u32, pub grass_tint: u32, pub water_tint: u32, pub fog_tint: u32, pub lightning: f32, pub underwater: bool, pub in_cave: f32 }
impl Default for SkyState { fn default() -> Self { SkyState { time: 0.08, day: 0, moon_phase: 0.0, moon_size: 1.0, moons: 1, stars: 1.0, cloud: 0.3, wind: [0.4, 0.1], weather: WeatherKind::Clear, weather_strength: 0.0, wetness: 0.0, snow: 0.0, fog: 1.0, season: 0, sky_tint: 0, grass_tint: 0, water_tint: 0, fog_tint: 0, lightning: 0.0, underwater: false, in_cave: 0.0 } } }

/// Text and inventory state. Rebuilt only when something in it changes.
#[derive(Clone, Default)]
pub struct HudView {
    pub hp: u16, pub hp_max: u16, pub food: u16, pub food_max: u16, pub stamina: u16, pub sway: u16, pub sway_max: u16, pub breath: Option<u16>,
    /// 0..9 hotbar, 9..45 bag, 45..49 armour (head, chest, legs, feet).
    pub slots: Vec<ItemStack>, pub selected: u8, pub target_name: String, pub target_note: String, pub mode: GameMode, pub spells: Vec<SpellDef>, pub spell: u8, pub strain: u8,
    pub known_recipes: Vec<Sym>, pub stations: Vec<StationKind>, pub crafting: Option<(Sym, f32)>, pub crate_open: Option<(BlockPos, Vec<ItemStack>)>, pub talk: Option<TalkView>, pub laws: Vec<Law>, pub history: Arc<Vec<HistoryEntry>>, pub pressures: Vec<Pressure>, pub settings: Arc<WorldSettings>, pub biome: String, pub pos: BlockPos, pub creations: Vec<Thing>, pub hint: String, pub gifts: Vec<GiftView>, pub wonder: u16, pub quests: Vec<QuestView>, pub clues: Vec<ClueView>, pub boss: Option<BossView>, pub making: Option<MakingView>, /** three ideas for "what can I do?" */ pub ideas: Vec<String>, /** met things, for the bestiary */ pub met: Arc<Vec<Thing>>,
}
pub const HOTBAR: usize = 9; pub const BAG: usize = 36; pub const ARMOR_AT: usize = HOTBAR + BAG; pub const SLOTS: usize = ARMOR_AT + 4;
/// A law that may be forming, for the book's "Forming" page.
#[derive(Clone, Debug, Default, PartialEq)] pub struct Pressure { pub title: String, pub hint: String, pub pct: u8, pub kind: CauseKind }
#[derive(Clone, Debug, Default, PartialEq)] pub struct TalkView { pub who: EntityId, pub name: String, pub job: String, pub mood: String, pub affinity: i8, pub trust: u8, /** (from player, text) */ pub lines: Vec<(bool, String)>, pub chips: Vec<String>, pub beliefs: Vec<(String, u8)>, pub wares: Vec<(Thing, u16)>, pub thinking: bool, /** What the last thing said did, in plain words: "Dov believes this. 1 of 12 in Wrenfold." */ pub readout: String, /** 0..=100 how much they believe the last claim, None = no claim */ pub belief: Option<u8> }

/// Discrete, must not be lost.
#[derive(Clone)]
pub enum RenderEvent {
    Fx { at: Vec3, fx: Sym, color: u32, n: u8 }, Sound { at: Vec3, sound: Sym, gain: f32, pitch: f32 }, Bubble { who: EntityId, text: String, mood: Mood }, Toast { title: String, text: String, icon: Sym, /** opens the book here */ entry: EntryId },
    Forming { at: Vec3, size: f32, kind: ThingKind, ticks: u16, color: u32 }, Ripple { at: Vec3, color: u32 }, Shake { at: Vec3, power: f32 }, Registry(Arc<Registry>), People(Arc<Vec<Appearance>>), Ai(Box<AiRequest>), Died, Saved,
    /** A blow landed. power 0..=100; >= 70 earns an impact frame. */ Impact { at: Vec3, dir: Vec3, power: u8, kind: DamageKind, who: EntityId, by: EntityId, kill: bool },
    /** Weapon swing, step = place in the combo. */ Slash { by: EntityId, weapon: Sym, material: Sym, step: u8 },
    /** A move is coming: shape on the ground or a body tell. */ Telegraph { by: EntityId, mv: Sym, at: Vec3, dir: Vec3, r: f32, len: f32, ticks: u16, color: u32 },
    /** One spell stage: charge, release, travel, impact. */ Spell { by: EntityId, spell: Sym, form: SpellForm, verb: SpellVerb, from: Vec3, to: Vec3, stage: SpellStage, power: u8, color: u32 },
    /** Words across the sky or screen: a boss arrives, a law is born, an act begins. */ Title { text: String, sub: String, style: Sym },
    /** Tree or structure falls as one piece. */ Topple { at: Vec3, dir: Vec3, height: u8, trunk: Sym, leaf: Sym },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum SpellStage { Charge, Release, Travel, Impact, Fizzle }
/// An open errand or mystery thread, for the book.
#[derive(Clone, Debug, Default, PartialEq)] pub struct QuestView { pub key: Sym, pub title: String, pub text: String, /** (what, done) */ pub steps: Vec<(String, bool)>, pub from: String, pub story: bool, pub at: Option<BlockPos>, pub pinned: bool, pub done: bool }
#[derive(Clone, Debug, Default, PartialEq)] pub struct ClueView { pub key: Sym, pub title: String, pub text: String, pub sketch: Sym, pub links: Vec<Sym> }
#[derive(Clone, Debug, Default, PartialEq)] pub struct BossView { pub who: EntityId, pub name: String, pub epithet: String, pub hp_pct: u8, pub phase: u8, pub phases: u8 }
/// The making page while something is being proven.
#[derive(Clone, Debug, Default, PartialEq)] pub struct MakingView { pub name: String, pub words: String, /** 0..=100 */ pub pct: u8, /** (promise, None = untested, Some(kept)) */ pub promises: Vec<(String, Option<bool>)>, pub notes: Vec<String>, pub done: bool, pub thing: Option<Thing> }
