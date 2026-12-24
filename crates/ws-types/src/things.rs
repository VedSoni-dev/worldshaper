//! Ids and content definitions. Everything the game contains is one of these data records.
use crate::{props::Props, rules::*, settings::{choice, Appearance}, sym::Sym};
use serde::{Deserialize, Serialize};

/// Voxel storage id. Only ws-voxel/ws-gen/mesher/registry use it; rules and laws use `Sym` keys.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] #[serde(transparent)] pub struct BlockId(pub u16);
impl BlockId { pub const AIR: BlockId = BlockId(0); #[inline] pub fn is_air(self) -> bool { self.0 == 0 } }
/// First id used for blocks created inside a world.
pub const FIRST_RUNTIME_BLOCK: u16 = 4096;

/// One voxel: block id in the low 16 bits, state in bits 16..24 (low nibble level, high nibble `Flag`s).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] #[serde(transparent)] pub struct Cell(pub u32);
impl Cell {
    pub const AIR: Cell = Cell(0);
    #[inline] pub const fn new(b: BlockId) -> Cell { Cell(b.0 as u32) }
    #[inline] pub const fn with(b: BlockId, level: u8, flags: u8) -> Cell { Cell(b.0 as u32 | ((level as u32 & 15) << 16) | ((flags as u32 & 15) << 20)) }
    #[inline] pub const fn block(self) -> BlockId { BlockId(self.0 as u16) }
    #[inline] pub const fn level(self) -> u8 { ((self.0 >> 16) & 15) as u8 }
    #[inline] pub const fn flags(self) -> u8 { ((self.0 >> 20) & 15) as u8 }
    #[inline] pub const fn has(self, f: Flag) -> bool { self.flags() & f as u8 != 0 }
    #[inline] pub fn set_level(self, l: u8) -> Cell { Cell::with(self.block(), l.min(15), self.flags()) }
    #[inline] pub fn set_flag(self, f: Flag, on: bool) -> Cell { Cell::with(self.block(), self.level(), if on { self.flags() | f as u8 } else { self.flags() & !(f as u8) }) }
    #[inline] pub const fn is_air(self) -> bool { self.0 as u16 == 0 }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] #[serde(transparent)] pub struct EntityId(pub u32);
impl EntityId { pub const NONE: EntityId = EntityId(0); pub const PLAYER: EntityId = EntityId(1); pub fn is_none(self) -> bool { self.0 == 0 } }

choice!(ThingKind { Block = "Block", Item = "Item", Creature = "Creature", Spell = "Spell", Building = "Building" } default Block);
/// A reference to any content.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] pub struct Thing { pub kind: ThingKind, pub key: Sym }
impl Thing {
    pub fn block(key: Sym) -> Self { Thing { kind: ThingKind::Block, key } }
    pub fn item(key: Sym) -> Self { Thing { kind: ThingKind::Item, key } }
    pub fn creature(key: Sym) -> Self { Thing { kind: ThingKind::Creature, key } }
    pub fn spell(key: Sym) -> Self { Thing { kind: ThingKind::Spell, key } }
}

/// Inventory slot. count 0 = empty.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct ItemStack { pub thing: Thing, pub count: u16, /** Damage taken. */ pub wear: u16, /** Tuned property overrides. */ #[serde(default)] pub tuned: arrayvec::ArrayVec<(crate::Prop, u8), 2>, /** Material key for made tools and armour. */ #[serde(default)] pub material: Sym }
impl ItemStack { pub fn new(thing: Thing, count: u16) -> Self { ItemStack { thing, count, ..Default::default() } } pub fn is_empty(&self) -> bool { self.count == 0 } }

choice!(
/// Code-generated surface grain. No bitmaps.
Pattern { Flat = "flat", Grain = "grain", Strata = "strata", Planks = "planks", Weave = "weave", Speckle = "speckle", Cracks = "cracks", Scales = "scales", Veins = "veins", Bricks = "bricks", Rings = "rings", Moss = "moss", Frost = "frost", Ripples = "ripples", Pores = "pores", Facets = "facets", Ash = "ash", Bark = "bark", Leaves = "leaves", Fur = "fur", Runes = "runes", Swirl = "swirl", Dots = "dots", Tiles = "tiles" } default Grain);

/// Two-colour painted material. Colours are 0xRRGGBB.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)] #[serde(default)]
pub struct Look { pub base: u32, pub accent: u32, pub pattern: Pattern, /** Contrast of the pattern 0..=100. */ pub contrast: u8, /** Extra colour for the top face; 0 = same as base. */ pub top: u32 }
impl Default for Look { fn default() -> Self { Look { base: 0x9A9488, accent: 0x7F7A70, pattern: Pattern::Grain, contrast: 50, top: 0 } } }

choice!(Shape { Cube = "cube", Slab = "slab", Cross = "cross plant", Crop = "crop rows", Tuft = "ground tuft", Post = "post", Fence = "fence", Torch = "torch", Pane = "pane", Carpet = "carpet", Ladder = "ladder", Stairs = "stairs", Door = "door", Crystal = "crystal cluster", Lump = "lump", Liquid = "liquid", Hanging = "hanging", Mushroom = "mushroom" } default Cube);
choice!(ToolClass { None = "hand", Dig = "spade", Chop = "axe", Mine = "pick", Cut = "sickle" } default None);
choice!(StationKind { Hand = "Hand", Bench = "Bench", Hearth = "Hearth", Kiln = "Kiln", Forge = "Forge", Loom = "Loom", Resonator = "Resonator" } default Hand);
// Functional block role implemented by the engine; content never names other code.
choice!(BlockRole { None = "none", Station = "station", Crate = "crate", Bed = "bed", Door = "door", Bell = "bell", Shrine = "shrine", Sign = "sign", Altar = "fusion altar", Lamp = "lamp", Waystone = "waystone", Cairn = "cairn" } default None);

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct DropDef { pub item: Thing, pub min: u8, pub max: u8, pub chance_pct: u8 }

/// Where a definition came from.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Origin { #[default] Core, /** Player fusion or description, with the parents and the words used. */ Player { parents: Vec<Thing>, words: String }, Director, Magic, Imported }

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct BlockDef {
    pub key: Sym, pub name: String, pub lore: String, pub tags: Vec<Sym>, pub props: Props, pub rules: Vec<Rule>, pub look: Look, pub shape: Shape,
    pub tool: ToolClass, pub role: BlockRole, pub station: StationKind,
    /// (form, block key). Missing: Burnt/Melted/Rotted = air, others = no change.
    pub forms: Vec<(Form, Sym)>,
    /// Empty = drops itself.
    pub drops: Vec<DropDef>, pub no_drop: bool, pub sound: Sym, pub origin: Origin,
}
choice!(ItemRole { Material = "material", Tool = "tool", Weapon = "weapon", Armor = "armor", Food = "food", Seed = "seed", Bucket = "bucket", Book = "book", Focus = "magic focus", Essence = "essence", Curio = "curio", Ammo = "ammo", Bow = "bow", Shield = "shield" } default Material);
choice!(ArmorSlot { None = "none", Head = "head", Chest = "chest", Legs = "legs", Feet = "feet" } default None);
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct ItemDef {
    pub key: Sym, pub name: String, pub lore: String, pub tags: Vec<Sym>, pub props: Props, pub rules: Vec<Rule>, pub look: Look, pub role: ItemRole, pub tool: ToolClass, pub slot: ArmorSlot,
    pub stack: u16, /** Weapon damage as % of the material. */ pub damage_pct: u16, pub cooldown: u8, pub reach_dm: u8, /** Silhouette key for the generated icon and held model. */ pub icon: Sym,
    /// Usable as a tool/armour material. Stats come from props: bite=Hard, speed=Sharp, endurance=Mass, guard=Armor.
    pub workable: bool, /** Block placed when used (seeds, buckets, doors). */ pub places: Sym, pub origin: Origin,
}
impl Default for ItemDef { fn default() -> Self { ItemDef { key: Sym::NONE, name: String::new(), lore: String::new(), tags: vec![], props: Props::EMPTY, rules: vec![], look: Look::default(), role: ItemRole::Material, tool: ToolClass::None, slot: ArmorSlot::None, stack: 64, damage_pct: 100, cooldown: 10, reach_dm: 30, icon: Sym::NONE, workable: false, places: Sym::NONE, origin: Origin::Core } } }

choice!(BodyPlan { Quadruped = "quadruped", Biped = "biped", Bird = "bird", Fish = "fish", Serpent = "serpent", Bug = "bug", Blob = "blob", Ray = "ray", Crab = "crab", Giant = "giant", Person = "person", Wisp = "wisp", Stalker = "stalker", Spider = "spider", Centipede = "centipede", Tentacled = "tentacled", Mask = "mask", Treant = "treant", Golem = "golem", Dragon = "dragon", Jelly = "jelly", Swarm = "swarm", Centaur = "centaur", Worm = "worm", Skeletal = "skeletal", Shade = "shade" } default Quadruped);
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
/// Proportions in percent, 100 = the plan's default. Parts are procedural boxes, no models.
pub struct BodyDef { pub plan: BodyPlan, pub leg_pct: u8, pub neck_pct: u8, pub tail_pct: u8, pub head_pct: u8, pub girth_pct: u8, pub horns: u8, pub ears: u8, pub wings: bool, pub spikes: bool, pub mane: bool, pub shell: bool, pub glow_eyes: bool, pub eyes: u8, /** arm length %, 0 = the plan's own */ pub arm_pct: u8, /** extra heads */ pub heads: u8, /** 0 none, 1 small, 2 wide, 3 far too wide, 4 vertical, 5 on the belly */ pub mouth: u8, /** showing bone, ribs, skull */ pub bones: bool, /** hanging cloth, hair or moss, 0..=100 */ pub veil: u8, /** 0 smooth .. 100 jerky, wrong way of moving */ pub twitch: u8, /** lantern, bell, chains, crown, antler-tree... */ pub carry: Sym, /** floats this many dm above ground */ pub hover: u8 }
impl Default for BodyDef { fn default() -> Self { BodyDef { plan: BodyPlan::Quadruped, leg_pct: 100, neck_pct: 100, tail_pct: 100, head_pct: 100, girth_pct: 100, horns: 0, ears: 1, wings: false, spikes: false, mane: false, shell: false, glow_eyes: false, eyes: 2, arm_pct: 0, heads: 0, mouth: 0, bones: false, veil: 0, twitch: 0, carry: Sym::NONE, hover: 0 } } }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Habitat { /** Biome keys, empty = anywhere. */ pub biomes: Vec<Sym>, pub weight: u8, pub group_min: u8, pub group_max: u8, pub y_min: u8, pub y_max: u8, pub light_min: u8, pub light_max: u8, pub in_water: bool, pub in_caves: bool }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct SpeciesDef {
    pub key: Sym, pub name: String, pub plural: String, pub lore: String, pub tags: Vec<Sym>, pub props: Props, pub rules: Vec<Rule>, pub look: Look, pub body: BodyDef,
    /// Real numbers win over the property-derived defaults when non-zero.
    pub hp: u16, pub damage: u8, pub drops: Vec<DropDef>, pub habitat: Habitat, pub voice: Sym, pub origin: Origin,
}

choice!(SpellForm { Touch = "Touch", Bolt = "Bolt", Burst = "Burst", Aura = "Aura", Rain = "Rain", Wall = "Wall", Self_ = "Self", Kind = "Kind" } default Bolt);
choice!(SpellVerb { Raise = "Raise", Lower = "Lower", Give = "Give", Steal = "Steal", Swap = "Swap", Fix = "Fix", Call = "Call", Send = "Send", Turn = "Turn", Reveal = "Reveal", Bind = "Bind", Unbind = "Unbind" } default Raise);
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct SpellDef { pub key: Sym, pub name: String, pub lore: String, pub tags: Vec<Sym>, pub form: SpellForm, pub verb: SpellVerb, pub subject: Option<crate::Prop>, /** Strength 0..=100. */ pub power: u8, pub sway: u8, pub range: u8, pub radius: u8, pub cooldown: u16, pub color: u32, pub props: Props, pub rules: Vec<Rule>, pub origin: Origin }

/// A stampable structure. Voxels index `palette`; 0 = leave the world alone.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct StructureDef { pub key: Sym, pub name: String, pub tags: Vec<Sym>, pub size: (u8, u8, u8), /** key per palette slot, slot 0 unused; "air" clears. */ pub palette: Vec<Sym>, /** Layers bottom up, each a list of rows (z) of characters (x). '.' = leave, 'a'.. = palette[1].. */ pub layers: Vec<Vec<String>>, pub sink: u8, /** What a finder reads in the book. */ pub lore: String, pub origin: Origin }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct StructureSpawn { pub structure: Sym, pub biomes: Vec<Sym>, pub spacing: u16, pub chance_pct: u8, pub y_min: u8, pub y_max: u8, pub underground: bool }

/// An ingredient is an exact thing or anything with a tag.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] pub enum Ingredient { Exact(Thing), Tag(Sym) }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(deny_unknown_fields)]
pub struct RecipeDef { pub key: Sym, pub inputs: Vec<(Ingredient, u8)>, #[serde(default)] pub station: StationKind, #[serde(default)] pub ticks: u16, #[serde(default)] pub fuel: u8, pub output: (Thing, u8), #[serde(default)] pub known: bool, /** Units of a workable material; output takes that material. */ #[serde(default)] pub material_units: u8 }

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct BiomeDef {
    pub key: Sym, pub name: String, /** 0..=100 climate position. */ pub heat: u8, pub wet: u8, pub height: u8, pub rough: u8, pub weird: u8, pub rarity: u8,
    pub surface: Sym, pub under: Sym, pub shore: Sym, pub stone: Sym, pub tree_density: u8, pub trees: Vec<(Sym, u8)>, pub plants: Vec<(Sym, u8)>,
    pub grass_tint: u32, pub fog_tint: u32, pub sky_tint: u32, pub music: Sym, pub ambience: Sym, pub cave: bool,
}
choice!(TreeShape { Round = "round", Cone = "cone", Tall = "tall", Umbrella = "umbrella", Weeping = "weeping", Dead = "dead", Giant = "giant", Palm = "palm", Spiral = "spiral", Shrub = "shrub", Columnar = "columnar", Coral = "coral" } default Round);
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct TreeDef { pub key: Sym, pub name: String, pub shape: TreeShape, pub trunk: Sym, pub leaf: Sym, pub fruit: Sym, pub h_min: u8, pub h_max: u8, pub crown: u8, pub sapling: Sym }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct OreDef { pub block: Sym, pub y_min: u8, pub y_max: u8, pub y_peak: u8, pub vein_min: u8, pub vein_max: u8, pub per_column_x100: u16, pub hosts: Vec<Sym>, pub biomes: Vec<Sym> }

/// A villager written by hand.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct AuthoredVillager { pub key: Sym, pub name: String, pub age: u8, pub job: Sym, pub traits: [u8; 6], pub look: Appearance, pub voice: Sym, pub home: (i32, i32, i32), pub work: (i32, i32, i32), pub bio: String, pub secret: String, pub relations: Vec<(Sym, i8, String)>, pub beliefs: Vec<(Sym, u8)> }

/// What a crate inside a structure holds the first time it is opened. `key` is a structure key or a structure tag; the key wins.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct LootDef { pub key: Sym, pub rolls_min: u8, pub rolls_max: u8, pub picks: Vec<LootPick> }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct LootPick { pub thing: Thing, pub min: u8, pub max: u8, pub weight: u16, /** Material for tools and armour. */ pub material: Sym }

choice!(
/// Powers a survival player earns. Design: docs/GIFTS.md.
Gift { Joining = "Joining", Imagining = "Imagining", Kinship = "Kinship", Spellcraft = "Spellcraft", Raising = "Raising", Lightness = "Lightness", Weathering = "Weathering", Voice = "Voice", Lawspeaking = "Lawspeaking" } default Joining);
#[derive(Clone, PartialEq, Debug, Default)]
pub struct GiftView { pub gift: Gift, /** 0 = not yet, up to 3 */ pub level: u8, /** Toward the next level. */ pub pct: u8, /** What it lets you do now. */ pub can: String, /** A hint, never a checklist. */ pub hint: String }

impl BodyPlan {
    /// The nearest of the twelve original plans, for code that has no own answer for a newer one.
    pub const fn base(self) -> BodyPlan { use BodyPlan::*; match self { Stalker | Skeletal | Shade => Biped, Spider | Centipede | Swarm => Bug, Tentacled | Jelly => Blob, Mask => Wisp, Treant | Golem => Giant, Dragon | Centaur => Quadruped, Worm => Serpent, x => x } }
}
