//! Laws, causes and the World History book.
use crate::{coords::{BlockPos, ColumnPos}, props::Prop, rules::*, settings::choice, sym::Sym, things::{EntityId, Thing}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] #[serde(transparent)] pub struct LawId(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] #[serde(transparent)] pub struct EntryId(pub u32);

/// 128 m square (4x4 columns). Used by the ledger, budgets, Director and strain.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)] pub struct RegionId { pub x: i32, pub z: i32 }
impl RegionId { pub fn of(p: BlockPos) -> Self { RegionId { x: p.x >> 7, z: p.z >> 7 } } pub fn of_column(c: ColumnPos) -> Self { RegionId { x: c.x >> 2, z: c.z >> 2 } } pub fn center(self) -> (i32, i32) { ((self.x << 7) + 64, (self.z << 7) + 64) } }

/// Changes a property on everything the selector matches, including things invented later.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct PropMod { pub sel: Sel, pub prop: Prop, pub op: Math, pub v: u8 }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct LawRule { pub host: Sel, pub rule: Rule }
choice!(
/// World dials a law can turn. Values are percentages, 100 = unchanged, multiplied across laws; tints are 0xRRGGBB (last wins, 0 = none).
Dial { Gravity = "gravity", DayLength = "day length", NightLength = "night length", GrowthRate = "growth", HungerRate = "hunger", CreatureRate = "creatures", PredatorRate = "predators", DarkRate = "night creatures", RainRate = "rain", StormRate = "storms", Warmth = "warmth", MagicStrength = "magic", MiscastRate = "miscasts", TradePrice = "prices", GossipSpeed = "gossip", VillagerJoy = "villager joy", MoonSize = "moon size", MoonCount = "moons", StarDensity = "stars", SkyTint = "sky colour", GrassTint = "grass colour", WaterTint = "water colour", FogDensity = "fog", MusicMood = "music", WaterReach = "water reach", FireSpeed = "fire", DecayRate = "decay", DropRate = "yield", XpWonder = "wonder", BuildCopy = "copied buildings" } default Gravity);
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] pub struct DialMod { pub dial: Dial, pub v: u32 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)] pub enum LawScope { #[default] World, Region(RegionId), Sphere { center: BlockPos, r: u16 } }
impl LawScope { pub fn contains(&self, p: BlockPos) -> bool { match self { LawScope::World => true, LawScope::Region(r) => RegionId::of(p) == *r, LawScope::Sphere { center, r } => center.dist2(p) <= *r as i64 * *r as i64 } } }
choice!(LawStatus { Active = "Active", Locked = "Locked", Reverted = "Reverted", Expired = "Faded" } default Active);
choice!(CauseKind { Deed = "What you did", Words = "What you said", Creation = "What you made", Neglect = "What you left alone", Belief = "What they believe", Magic = "Magic", Director = "Fate", Setting = "Your choice", Origin = "How the world began" } default Deed);

/// Why something happened. Every law and history entry has one.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)] #[serde(default)]
pub struct Cause {
    pub kind: CauseKind,
    /// Who: "you", a villager's or species' name.
    pub actor: String, pub actor_id: EntityId,
    /// Plain sentence with the real numbers: "You felled 34 trees by the river."
    pub line: String,
    pub at: BlockPos,
    /// Earlier entries this grew out of.
    pub from: Vec<EntryId>,
    /// What was counted, e.g. ("trees felled", 34).
    pub counts: Vec<(String, u32)>,
    pub thing: Option<Thing>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Law {
    pub id: LawId, /** Template key; two laws with the same key do not coexist. */ pub key: Sym,
    pub name: String, /** One sentence in plain words. */ pub text: String,
    pub icon: Sym, pub tags: Vec<Sym>, pub rules: Vec<LawRule>, pub mods: Vec<PropMod>, pub dials: Vec<DialMod>,
    pub scope: LawScope, pub status: LawStatus, pub cause: Cause, pub born: u64, pub expires: Option<u64>, /** 0..=100; scales chances and mod strength at compile time. */ pub strength: u8, /** Laws this one replaces. */ pub replaces: Vec<Sym>, pub entry: EntryId,
}

choice!(EntryKind { Law = "Law", Omen = "Omen", Birth = "New kind", Death = "Ending", Faith = "Faith", Feud = "Feud", Disaster = "Disaster", Miracle = "Miracle", Legend = "Legend", Deed = "Deed", Magic = "Magic", Discovery = "Discovery", Setting = "World option", Revert = "Undone", Rumor = "Rumour" } default Deed);
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default)]
pub struct HistoryEntry { pub id: EntryId, pub tick: u64, pub kind: EntryKind, pub title: String, pub text: String, pub cause: Cause, pub law: Option<LawId>, /** What villagers wrongly think caused it. */ pub believed: Option<String>, /** 0..=100, used for the timeline and toasts. */ pub weight: u8 }

/// A deed counter row. Owned by ws-law; saved with the world.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)] pub struct TallyKey { pub verb: Verb, pub what: Sym, pub region: Option<RegionId> }
choice!(Verb { Dig = "dug", Place = "placed", Fell = "felled", Kill = "killed", Hurt = "hurt", Plant = "planted", Harvest = "harvested", Craft = "crafted", Fuse = "fused", Describe = "imagined", Cast = "cast", Miscast = "miscast", Talk = "spoke", Claim = "claimed", Give = "gave", Steal = "stole", Trade = "traded", Feed = "fed", Tame = "tamed", Burn = "burned", Eat = "ate", Sleep = "slept", Walk = "walked", Swim = "swam", Discover = "found", Die = "died", Idle = "waited", Neglect = "neglected", Light = "lit", Build = "built", Worship = "worshipped", Break = "broke" } default Dig);

// ---------- law templates (content/laws/*.ron) ----------
choice!(Tier { Minor = "Minor", Major = "Major", Epochal = "Epochal" } default Minor);
choice!(LawGroup { Fauna = "Fauna", Flora = "Flora", Folk = "Folk", Faith = "Faith", Sky = "Sky", Earth = "Earth", Craft = "Craft", Self_ = "Self" } default Fauna);
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum FeedSrc { Deed(Verb), /** folk, crops, tamed, home, night, far, creation, wild */ Neglect(Sym), /** predicate key such as is_god */ Belief(Sym), LawActive(Sym) }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(deny_unknown_fields)]
pub struct Feed { pub src: FeedSrc, #[serde(default)] pub sel: Sel, /** percent of the deed's base points */ #[serde(default = "hundred")] pub pts_pct: u16 }
fn hundred() -> u16 { 100 }
/// Needs at least `min` recent units of a deed matching `sel` before the law can ripen.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] #[serde(deny_unknown_fields)]
pub struct Gate { pub verb: Verb, #[serde(default)] pub sel: Sel, pub min: u32 }
/// Parametric law. The key `bind` (in `Sel::id`, `BlockRef::Id`, `SpawnRef::Species`...) is replaced by the thing that fed it,
/// and `{s}` / `{ss}` in texts by its name / plural, so one template covers wolves, oaks and things the player invented.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct LawTemplate {
    pub law: Law, pub tier: Tier, /** 1 tame .. 4 unhinged */ pub wild: u8, pub group: LawGroup, /** Laws with the same (bound thing, aspect) conflict. */ pub aspect: Sym,
    pub feeds: Vec<Feed>, pub gates: Vec<Gate>, /** Shown in the book while it is forming; must be observable in the world. */ pub omen: String, pub omen_rules: Vec<LawRule>,
    /** What a villager mutters while it is forming. */ pub murmur: String, pub next: Sym,
}
pub const BIND: &str = "bind";
