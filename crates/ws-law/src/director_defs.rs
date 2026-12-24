//! Director content: templates, grammar, law bodies, species recipes, stamps, prehistory.
//! All of it is data in ws-content (`content/events/*.ron`, `content/grammar/*.ron`), parsed once.
//! Files in `content/events` are typed by the start of their file name:
//! `laws*` = `Law`, `recipes*` = `SpeciesRecipe`, `traits*` = `TraitRule`, `structures*` = `StructureDef`,
//! `prehistory*` = `Prehistory`, anything else = `EventTemplate`.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};
use ws_types::*;

macro_rules! plain { ($(#[$m:meta])* $n:ident { $($v:ident),+ } default $d:ident) => {
    $(#[$m])* #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
    pub enum $n { $($v),+ }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; #[inline] pub fn ix(self) -> usize { self as usize }
        pub const fn name(self) -> &'static str { match self { $($n::$v => stringify!($v)),+ } } }
    impl Default for $n { fn default() -> Self { $n::$d } }
}; }
plain!(EvKind { Species, Feud, Disaster, Miracle, Legend } default Legend);
plain!(
/// Whisper, Stir, Turn, Upheaval.
EvTier { W, S, T, U } default W);
plain!(Tone { Any, Warm, Wry, Grim, Wild } default Any);
plain!(
/// The twelve pressures the Director reads, per 128 m region.
Channel { Hunt, Fell, Mine, Build, Farm, Kind, Cruel, Preach, Create, Magic, Neglect, Roam } default Hunt);
plain!(OmenCh { Ambient, Creatures, Villager, Sky, Rumour } default Ambient);
plain!(Distort { Plain, CountX3, WrongCause, SwapActor, AddOmen } default Plain);
plain!(
/// Derived numbers a template may test.
Fact { DirectorSpecies, GroundItems, RecentLaws, GiftGap, TopTrades, CreationNeglect, Bases, TopPressure, Pending, Villagers, CropShare, Wildness, Robbed, Lost, BuildNearFolk, Strangers, Day } default Bases);

impl EvKind {
    pub fn entry(self) -> EntryKind { match self { EvKind::Species => EntryKind::Birth, EvKind::Feud => EntryKind::Feud, EvKind::Disaster => EntryKind::Disaster, EvKind::Miracle => EntryKind::Miracle, EvKind::Legend => EntryKind::Legend } }
    pub fn tag(self) -> Sym { match self { EvKind::Species => sym!("species"), EvKind::Feud => sym!("feud"), EvKind::Disaster => sym!("disaster"), EvKind::Miracle => sym!("miracle"), EvKind::Legend => sym!("legend") } }
}
/// Per tier: drama cost, minimum gap, live cap, minimum warned ticks, unlock tick.
pub const TIER_COST: [u32; 4] = [0, 15, 50, 120];
/// The design's 600 for Whispers read as chatter in five-hour stories (a book entry every 30 s); 1800 keeps them welcome.
pub const TIER_GAP: [u64; 4] = [3000, 2400, 4800, 14_400];
pub const TIER_LIVE: [usize; 4] = [6, 4, 2, 1];
pub const TIER_OMEN: [u32; 4] = [0, 200, 1200, 3600];
pub const TIER_UNLOCK: [u64; 4] = [600, 2400, 7200, 24_000];
pub const TIER_WEIGHT: [u8; 4] = [15, 35, 65, 90];

/// Percent multipliers of one storyteller. `kind` is indexed by `EvKind`, `tone` by Warm, Wry, Grim, Wild.
#[derive(Clone, Copy, Debug)]
pub struct Persona { pub kind: [u32; 5], pub tone: [u32; 4], pub peak: u8, pub cycle: u64, pub omen_x: u32, pub base_dmg: u8 }
pub const fn persona(k: DirectorKind) -> Persona {
    use DirectorKind::*;
    let (kind, tone, peak, cycle, omen_x, base_dmg) = match k {
        Balanced => ([100, 100, 100, 100, 100], [100, 100, 100, 100], 65, 7200, 100, 3),
        Gentle => ([100, 60, 20, 200, 150], [200, 100, 25, 50], 45, 9600, 150, 0),
        Trickster => ([120, 150, 50, 80, 150], [80, 300, 40, 120], 55, 6000, 100, 0),
        Tragedian => ([80, 180, 160, 50, 150], [60, 50, 250, 80], 85, 9600, 200, 5),
        // The Warden guards: long warnings, few disasters, many wards and guardians, never touches a base.
        Warden => ([90, 60, 40, 160, 120], [160, 100, 60, 50], 55, 8400, 175, 0),
        Naturalist => ([250, 40, 80, 120, 80], [120, 100, 60, 100], 50, 8400, 100, 1),
        Chaotic => ([150, 100, 150, 150, 50], [80, 120, 80, 300], 75, 3600, 75, 5),
        Silent => ([0, 0, 0, 0, 100], [100, 100, 100, 100], 0, 7200, 100, 0),
    };
    Persona { kind, tone, peak, cycle, omen_x, base_dmg }
}
impl Persona { pub fn tone_pct(&self, t: Tone) -> u32 { match t { Tone::Any => 100, Tone::Warm => self.tone[0], Tone::Wry => self.tone[1], Tone::Grim => self.tone[2], Tone::Wild => self.tone[3] } } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Need {
    /// World pressure of a channel is at least n (0..=100).
    Pressure(Channel, u8),
    /// The player did `verb` to `target` (a key, a tag-like word such as "sapling", or "" for anything) at least n times.
    Tally(Verb, Sym, u32),
    /// Something tagged so happened at least this many ticks ago.
    Hist(Sym, u32),
    /// Something tagged so happened within this many ticks.
    Recent(Sym, u32),
    LawTag(Sym), Belief(u8), Grudge(u8), Fact(Fact, u32),
    /// The player stands in this biome.
    Biome(Sym),
    /// Not before this tick: some things belong to a world that has been lived in.
    After(u32),
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Forbid { LiveKind(EvKind), /** Tag seen within ticks. */ Recent(Sym, u32), Mode(GameMode), Fact(Fact, u32) }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Selector {
    RegionMaxPressure(Channel), /** The species the player fed most. */ SpeciesMaxFed, /** Most killed species; the word filters by creature tag, "" = any. */ SpeciesMaxTally(Sym), /** A living species near the player with this tag. */ LocalSpecies(Sym), /** nth species the Director made that still lives. */ DirectorSpecies(u8), /** This very species, if the world has it. */ Species(Sym), /** Counts what the player did (verb, word) as the cause; binds nothing else. */ Tallied(Verb, Sym), /** Any shipped species with this tag, at home in the local biome if one is; which one depends on the place. */ Kind(Sym),
    VillagerMaxGifts, VillagerLeastGifts, VillagerByGrudge, VillagerMaxTrades, VillagerRobbed, /** nth nearest villager to the player. */ VillagerNear(u8),
    BeliefMaxFollowers, /** Latest past event with this tag, "" = any. */ PastEvent(Sym), PendingEvent, NeglectedCreation, DeathSite, /** Adds the top deeds of a channel in the bound place to the cause. */ TopDeeds(Channel, Sym, u8), RecentLaw, /** Latest milestone with this tag. */ Mark(Sym), /** Oldest milestone with this tag. */ OldMark(Sym), /** The channel the player leans on hardest, everywhere. */ TopChannel, Base, Player,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] pub struct Slot(pub Sym, pub Selector);
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, Default)]
pub enum Site { /** The whole 128 m region of a slot. */ Region(Sym), /** A sphere around the slot's spot. */ Sphere(Sym, u16), #[default] World }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum EffectDef {
    /// A law from `content/events/laws*.ron` that expires. `budget` scales its rule budgets.
    TempLaw { law: Sym, #[serde(default)] site: Site, ticks: u32, #[serde(default)] budget: u16 },
    /// A lasting law with the event's cause; History can revert or lock it.
    ProposeLaw { law: Sym, #[serde(default)] site: Site },
    SpawnSpecies { recipe: Sym }, SpawnGroup { slot: Sym, count: u8 }, StartFeud, SetGrudge { v: u8 },
    /// Hands a retelling to the villagers; `text` is a grammar symbol.
    SeedBelief { text: Sym, #[serde(default)] distort: Distort },
    Stamp { structure: Sym }, GiveTitle, Mood { mood: Mood, strength: u8 }, Weather { kind: WeatherKind, ticks: u32 }, ReturnItem, Cue { fx: Sym, sound: Sym },
    /// Aftermath: tell this event as a legend of the given template.
    Legend(Sym),
    /// Soft-place blocks around the spot ("sapling" = the local tree's sapling).
    Scatter { block: Sym, count: u8, r: u8 },
    /// Leave a milestone other templates can read with `Hist`.
    Mark(Sym),
    /// Use up the milestones with this tag.
    Clear(Sym),
    /// Part of the village walks out to a camp.
    Exodus { pct: u8 },
    /// Damage inside a base, only ever through the base rail and its cap.
    BaseDamage { to: Sym },
    /// Turns the bound law inside out for a while.
    InvertLaw { ticks: u32 },
    /// Counts as a warning for the pending event.
    Warn { ticks: u16 },
    /// Someone new walks into the village and stays: `role` picks the job and the texts (`stranger.<role>.bio`).
    Stranger { role: Sym, #[serde(default)] job: Sym },
    /// Something put into the player's pack.
    Gift { item: Sym, #[serde(default = "one")] count: u8 },
}
fn one() -> u8 { 1 }
plain!(AvertKind { PlaceTagged, Plant, Quiet, Gift, GiftBoth, Feed, Dig, Lock, Say, TradeBoth, Attend, Tame, Trade, Steal, Kill } default Attend);
/// A counter-deed during the omens. `Deed(kind, word, n, slot)`: word is a block tag, crop, or verb where it applies; slot "place" limits it to the bound region.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)] pub enum Avert { Deed(AvertKind, Sym, u32, Sym) }

/// What the player can do about a quarrel once it runs: end it, feed it, or make something out of it.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct FeudDef { pub mend: Option<Avert>, pub worsen: Option<Avert>, pub profit: Option<Avert>, /** Run once when the profit deed is done. */ pub reward: Vec<EffectDef> }

#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct EventTemplate {
    pub id: Sym, pub kind: EvKind, pub tier: EvTier, pub tone: Tone, pub weight: u16, pub cooldown: u32, pub max_per_world: u8,
    /// Disasters are harmful unless stated.
    pub harmful: Option<bool>,
    pub needs: Vec<Need>, pub forbids: Vec<Forbid>, pub binds: Vec<Slot>, pub omens: Vec<(OmenCh, Sym)>, pub effects: Vec<EffectDef>, pub avert: Option<Avert>, pub aftermath: Vec<EffectDef>,
    /// Ticks the event stays Active.
    pub active: u32, pub tags: Vec<Sym>, pub cause: CauseKind,
    /// A looser grouping than `kind`, for reports and tuning: festival, stranger, migration, prophecy, mystery, giant...
    pub family: Sym, pub feud: Option<FeudDef>,
}
impl EventTemplate {
    pub fn is_harmful(&self) -> bool { self.harmful.unwrap_or(self.kind == EvKind::Disaster) }
    /// Turns and Upheavals wait for the Peak; miracles and legends do not.
    pub fn needs_peak(&self) -> bool { self.tier >= EvTier::T && !matches!(self.kind, EvKind::Miracle | EvKind::Legend) }
    pub fn active_ticks(&self) -> u64 { if self.active > 0 { self.active as u64 } else { [0, 600, 1200, 1200][self.tier.ix()] } }
    pub fn slot(&self, name: Sym) -> Option<&Selector> { self.binds.iter().find(|s| s.0 == name).map(|s| &s.1) }
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Grammar { pub rules: BTreeMap<String, Vec<(u16, Tone, String)>> }
#[derive(Clone, PartialEq, Debug)] pub struct Alt { pub w: u16, pub tone: Tone, pub text: String }

plain!(ParentSel { Bound, Local } default Bound);
plain!(Donor { None, Biome, Creation } default None);
plain!(Near { Place, Villagers, Base, Player } default Place);
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct SpeciesRecipe {
    pub key: Sym, pub parent: ParentSel, /** Used when nothing is bound or the bound parent is gone. */ pub fallback: Sym, pub channel: Channel,
    /// Added to the channel's delta row.
    pub deltas: Vec<(Prop, i8)>, pub donor: Donor,
    /// Name root; "" = the parent's name.
    pub root: String, pub tags: Vec<Sym>, pub plan: Option<BodyPlan>, pub size_pct: u8, pub tint: u32,
    /// Lasting law that carries its breeding and habits; reverting it lets the kind die out. `bind` = the new species.
    pub law: Sym, pub founders: Near,
}
#[derive(Clone, PartialEq, Debug, Deserialize)] #[serde(deny_unknown_fields)]
pub struct TraitRule { pub prop: Prop, pub up: bool, pub rule: Rule }
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Prehistory { pub key: Sym, pub kind: EntryKind, pub title: String, pub text: String, pub line: String, /** Blocks from the world origin. */ pub at: (i32, i32), /** Names the region. */ pub place: String, pub tags: Vec<Sym>, pub species: Sym, /** How long before tick 0 it happened. */ pub ago: u32, pub count: (String, u32) }

/// Channel delta rows of the composition recipe, mapped to the real properties.
pub fn delta_row(ch: Channel) -> &'static [(Prop, i8)] {
    use Prop::*;
    match ch {
        Channel::Hunt => &[(Fearful, 25), (Nocturnal, 20), (Social, 10)], Channel::Fell => &[(Burrow, 20), (Curious, 25), (Fearful, 10)],
        Channel::Mine => &[(Nocturnal, 25), (Burrow, 20), (Size, -10)], Channel::Farm => &[(Stealth, 25), (Tameable, 15), (Hunger, 10)],
        Channel::Kind => &[(Tameable, 30), (Social, 20), (Fearful, -20)], Channel::Build => &[(Curious, 25), (Smart, 15), (Fearful, -10)],
        Channel::Cruel => &[(Aggressive, 25), (Dread, 15), (Tameable, -20)], Channel::Preach => &[(Sacred, 25), (Glow, 15), (Charm, 10)],
        Channel::Neglect => &[(Aggressive, 15), (Speed, 15), (Tameable, -20)], Channel::Roam => &[(Speed, 20), (Senses, 15)],
        Channel::Create | Channel::Magic => &[],
    }
}

#[derive(Default)]
pub struct Library {
    pub templates: Vec<EventTemplate>, pub grammar: BTreeMap<String, Vec<Alt>>, pub laws: Vec<Law>, pub recipes: Vec<SpeciesRecipe>, pub traits: Vec<TraitRule>,
    pub structures: Vec<StructureDef>, pub prehistory: Vec<Prehistory>, pub errors: Vec<String>,
}
impl Library {
    pub fn index(&self, id: Sym) -> Option<usize> { self.templates.iter().position(|t| t.id == id) }
    pub fn template(&self, id: Sym) -> Option<&EventTemplate> { self.templates.iter().find(|t| t.id == id) }
    pub fn law(&self, k: Sym) -> Option<&Law> { self.laws.iter().find(|l| l.key == k) }
    pub fn recipe(&self, k: Sym) -> Option<&SpeciesRecipe> { self.recipes.iter().find(|l| l.key == k) }
    pub fn structure(&self, k: Sym) -> Option<&StructureDef> { self.structures.iter().find(|l| l.key == k) }
    pub fn has(&self, symbol: &str) -> bool { self.grammar.contains_key(symbol) }
}
pub fn library() -> &'static Library { static L: OnceLock<Library> = OnceLock::new(); L.get_or_init(load) }

pub const SLOT_NAMES: &[&str] = &["place", "species", "other", "victim", "actor", "belief", "event", "law", "thing", "deed"];

fn load() -> Library {
    let mut lib = Library::default(); let mut e = Vec::new();
    macro_rules! list { ($t:ty, $text:expr, $w:expr) => { match ws_content::parse_list::<$t>($text) { Ok(v) => v, Err(x) => { e.push(format!("{}: {x}", $w)); Vec::new() } } }; }
    for (d, f, text) in ws_content::FILES {
        let w = format!("{d}/{f}.ron");
        match *d {
            "grammar" => for g in list!(Grammar, text, w) { for (k, alts) in g.rules { lib.grammar.entry(k).or_default().extend(alts.into_iter().map(|(w, tone, text)| Alt { w: w.max(1), tone, text })); } },
            "events" => {
                if f.starts_with("laws") { lib.laws.extend(list!(Law, text, w)); } else if f.starts_with("recipes") { lib.recipes.extend(list!(SpeciesRecipe, text, w)); }
                else if f.starts_with("traits") { lib.traits.extend(list!(TraitRule, text, w)); } else if f.starts_with("structures") { lib.structures.extend(list!(StructureDef, text, w)); }
                else if f.starts_with("prehistory") { lib.prehistory.extend(list!(Prehistory, text, w)); } else { lib.templates.extend(list!(EventTemplate, text, w)); }
            }
            _ => {}
        }
    }
    check(&lib, &mut e);
    lib.errors = e; lib
}

/// Every reference inside the Director's own content must resolve. Keys of the world registry are checked at run time.
fn check(lib: &Library, e: &mut Vec<String>) {
    let mut seen = rustc_hash::FxHashSet::default();
    for l in &lib.laws { if l.key.is_none() || !seen.insert(("law", l.key)) { e.push(format!("director law: missing or duplicate key {}", l.key)); }
    if l.name.is_empty() || l.text.is_empty() { e.push(format!("director law {}: needs name and text", l.key)); } }
    for r in &lib.recipes { if r.key.is_none() || !seen.insert(("recipe", r.key)) { e.push(format!("recipe: missing or duplicate key {}", r.key)); }
    if lib.law(r.law).is_none() { e.push(format!("recipe {}: unknown law {}", r.key, r.law)); } }
    for s in &lib.structures { let (x, y, z) = s.size; if s.key.is_none() || !seen.insert(("structure", s.key)) || x == 0 || y == 0 || z == 0 || x > 5 || y > 5 || z > 5 { e.push(format!("stamp {}: needs a unique key and a size of at most 5x5x5", s.key)); } }
    for p in &lib.prehistory { if p.key.is_none() || !seen.insert(("prehistory", p.key)) || p.title.is_empty() || p.text.is_empty() { e.push(format!("prehistory {}: needs a unique key, title and text", p.key)); } }
    let slot_ok = |s: Sym| SLOT_NAMES.contains(&s.as_str());
    for t in &lib.templates {
        let w = format!("event {}", t.id);
        if t.id.is_none() || !seen.insert(("event", t.id)) { e.push(format!("{w}: missing or duplicate id")); continue; }
        if t.weight == 0 { e.push(format!("{w}: weight 0")); }
        for s in [format!("t.{}", t.id), format!("x.{}", t.id)] { if !lib.has(&s) { e.push(format!("{w}: grammar symbol {s} is missing")); } }
        if t.avert.is_some() && !lib.has(&format!("av.{}", t.id)) { e.push(format!("{w}: grammar symbol av.{} is missing", t.id)); }
        if t.avert.is_some() && t.omens.is_empty() { e.push(format!("{w}: an avert needs omens")); }
        if t.tier >= EvTier::S && t.omens.is_empty() && t.kind != EvKind::Legend { e.push(format!("{w}: tier {} needs at least one omen", t.tier.name())); }
        if t.tier == EvTier::U && !matches!(t.omens.last(), Some((OmenCh::Villager | OmenCh::Rumour, _))) { e.push(format!("{w}: the last omen of an Upheaval must be in words")); }
        if t.omens.len() > 4 { e.push(format!("{w}: at most 4 omens")); }
        for (_, s) in &t.omens { if !lib.has(s.as_str()) { e.push(format!("{w}: omen symbol {s} is missing")); } }
        for b in &t.binds { if !slot_ok(b.0) { e.push(format!("{w}: unknown slot {}", b.0)); }
        if let Selector::TopDeeds(_, s, _) = &b.1 && !slot_ok(*s) { e.push(format!("{w}: unknown slot {s}")); } }
        if let Some(Avert::Deed(_, _, n, s)) = &t.avert && (*n == 0 || (s.is_some() && !slot_ok(*s))) { e.push(format!("{w}: bad avert")); }
        if let Some(fd) = &t.feud { if t.kind != EvKind::Feud { e.push(format!("{w}: feud levers on something that is not a feud")); } for part in ["mended.t", "mended.x"] { if fd.mend.is_some() && !lib.has(&format!("{}.{part}", t.id)) { e.push(format!("{w}: grammar symbol {}.{part} is missing", t.id)); } } if fd.worsen.is_some() && !lib.has(&format!("{}.worse.x", t.id)) { e.push(format!("{w}: grammar symbol {}.worse.x is missing", t.id)); }
        if fd.profit.is_some() && !lib.has(&format!("{}.profit.x", t.id)) { e.push(format!("{w}: grammar symbol {}.profit.x is missing", t.id)); } }
        for f in t.effects.iter().chain(&t.aftermath).chain(t.feud.iter().flat_map(|f| &f.reward)) { match f {
            EffectDef::TempLaw { law, ticks, .. } => { if lib.law(*law).is_none() { e.push(format!("{w}: unknown law {law}")); }
            if *ticks == 0 { e.push(format!("{w}: temp law without ticks")); } }
            EffectDef::ProposeLaw { law, .. } => if lib.law(*law).is_none() { e.push(format!("{w}: unknown law {law}")); },
            EffectDef::SpawnSpecies { recipe } => if lib.recipe(*recipe).is_none() { e.push(format!("{w}: unknown recipe {recipe}")); },
            EffectDef::Stamp { structure } => if lib.structure(*structure).is_none() { e.push(format!("{w}: unknown stamp {structure}")); },
            EffectDef::SeedBelief { text, .. } => if !lib.has(text.as_str()) { e.push(format!("{w}: belief symbol {text} is missing")); },
            EffectDef::Legend(id) => if !lib.templates.iter().any(|x| x.id == *id && x.kind == EvKind::Legend) { e.push(format!("{w}: unknown legend {id}")); },
            EffectDef::Stranger { role, .. } => if !lib.has(&format!("stranger.{role}.bio")) { e.push(format!("{w}: grammar symbol stranger.{role}.bio is missing")); },
            EffectDef::SpawnGroup { slot, .. } if !slot_ok(*slot) => e.push(format!("{w}: unknown slot {slot}")),
            _ => {}
        } }
    }
}
