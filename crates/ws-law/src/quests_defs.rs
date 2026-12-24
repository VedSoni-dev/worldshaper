//! What an errand is made of, as data: `content/quests`. Notes: docs/build/story.md.
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;

fn one() -> u16 { 1 }
fn r8() -> u8 { 8 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Who { /** whoever asked */ #[default] Giver, /** a villager by key */ V(Sym), Anyone }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum What { #[default] Any, Key(Sym), Tag(Sym), /** the thing a generated errand is about */ Bound }

/// One thing to do. Counted from the facts of the world; nothing is ticked by hand.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Goal {
    Give { #[serde(default)] to: Who, #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    Kill { #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    Tame { #[serde(default)] what: What },
    Feed { #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    /// Reach a landmark (valley place or structure key).
    Reach(Sym),
    /// Stand at a spot of the valley, optionally during clock hours.
    At { x: i32, z: i32, #[serde(default = "r8")] r: u8, #[serde(default)] hours: Option<(u8, u8)> },
    /// With `n` over 1: that many different people.
    Say { #[serde(default)] to: Who, #[serde(default)] words: Vec<String>, #[serde(default = "one")] n: u16 },
    Break { #[serde(default)] what: What, #[serde(default = "one")] n: u16, #[serde(default)] at: Option<(i32, i32, u8)> },
    Place { #[serde(default)] what: What, #[serde(default = "one")] n: u16, #[serde(default)] at: Option<(i32, i32, u8)> },
    Craft { #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    Harvest { #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    Plant { #[serde(default)] what: What, #[serde(default = "one")] n: u16 },
    Trade { #[serde(default)] with: Who, #[serde(default = "one")] n: u16 },
    Hurt { #[serde(default)] who: Who },
    Steal { #[serde(default)] from: Who },
    Sleep, Bell, Cast, Create, Die,
    /// Undo, lock, or cause a law while the errand is open.
    Revert, Lock, Law,
    /// Ticks since the errand was taken on. Doing nothing is a way too.
    Wait(u32),
    /// A clue found (before or after the errand began).
    Clue(Sym),
}

/// What must be true before an errand is offered. All of them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Need {
    Classic, Wild, Act(u8), Minutes(u32), Clue(Sym), NoClue(Sym), Done(Sym), Failed(Sym), Ended(Sym), Flag(Sym), NoFlag(Sym), Hours(u8, u8),
    /// Things given to or traded with the giver so far.
    Kind(u16),
    /// The player has hit the giver / never has.
    Harmed, Unharmed,
    Laws(u8), Deaths(u8), Leaves(u8), Killed(What, u16), Visited(Sym), Weather(WeatherKind), Ending(Sym), NoEnding,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum How { /** said to you by the giver when you come near */ #[default] Given, /** come upon at a place */ Found, /** two people talking, not to you */ Overheard, /** your own doing: a law, a death, a habit */ Caused }

/// What an ending of an errand does. Every one writes a line in the History book.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outcome {
    pub title: String, pub text: String, pub kind: EntryKind,
    /// The giver's last word on it, over their head.
    pub says: String, pub mood: Option<Mood>,
    /// Items or blocks handed over: (key, count).
    pub gives: Vec<(Sym, u16)>,
    /// A clue card that comes with it.
    pub clue: Sym,
    pub flag: Sym, pub unflag: Sym,
    /// Something the village starts to say because of it: (topic, text). ws-mind decides who believes it.
    pub claim: Option<(Sym, String)>,
    /// A law that lasts a while: key in `quests/favours.ron`.
    pub favour: Sym,
    /// How the giver's regard for you moves (-100..=100), in the errand engine's own count.
    pub regard: i8,
    pub weather: Option<WeatherKind>,
    /// Creatures that turn up: (species, count).
    pub brings: Option<(Sym, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Way { /** The line in the errand's list. */ pub name: String, pub goals: Vec<Goal>, pub end: Outcome }

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fail { /** Ticks until it lapses; 0 = never. */ pub after: u32, /** Any of these done = failed. */ pub on: Vec<Goal>, pub end: Outcome }

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ErrandDef {
    pub key: Sym, pub title: String,
    /// Villager key of the giver; empty for found and caused errands.
    pub from: Sym,
    /// For overheard errands: the other voice.
    pub with: Sym,
    pub how: How,
    /// What is said or found. For `Overheard`, both voices on one line.
    pub ask: String,
    pub when: Vec<Need>,
    /// Where a found errand lies: a landmark key (any world) or a valley spot.
    pub place: Sym, pub spot: Option<(i32, i32, u8)>,
    pub ways: Vec<Way>, pub fail: Fail,
    /// May come round again after this many ticks; 0 = once.
    pub again: u32,
}

/// What a generated errand grows from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, serde::Serialize)]
pub enum Src {
    /// A villager near you is hungry / hurt / afraid / mourning.
    #[default] Hungry, Wounded, Afraid, Grieving,
    /// You hit them / took from them.
    Struck, Robbed,
    /// Half the village holds a belief; bound = its subject.
    Belief,
    /// A law of yours was born; bound = what it is about.
    Law,
    /// The Director: an omen in the book, a disaster, a miracle, a new kind (bound), a feud.
    Omen, Disaster, Miracle, NewKind, Feud,
    /// The kind that has killed you most (bound), or that you have killed most (bound).
    Nemesis, Wronged,
    /// You died somewhere.
    Death,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenDef { pub src: Src, pub errand: ErrandDef }

/// A law lent for a while as thanks.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FavourDef { pub law: Law, pub ticks: u32 }

#[derive(Default)]
pub struct QuestLib { pub errands: Vec<ErrandDef>, pub ix: FxHashMap<Sym, u16>, pub gens: Vec<GenDef>, pub gen_ix: FxHashMap<Sym, u16>, pub favours: Vec<FavourDef>, pub errors: Vec<String> }
impl QuestLib {
    /// An authored errand or the template of a generated one.
    pub fn def(&self, k: Sym) -> Option<&ErrandDef> { self.ix.get(&k).map(|i| &self.errands[*i as usize]).or_else(|| self.gen_ix.get(&k).map(|i| &self.gens[*i as usize].errand)) }
    pub fn favour(&self, k: Sym) -> Option<&FavourDef> { self.favours.iter().find(|f| f.law.key == k) }
}
pub fn quest_lib() -> &'static QuestLib { static L: OnceLock<QuestLib> = OnceLock::new(); L.get_or_init(load) }

fn load() -> QuestLib {
    let mut lib = QuestLib::default(); let mut e = Vec::new();
    macro_rules! list { ($t:ty, $text:expr, $w:expr) => { match ws_content::parse_list::<$t>($text) { Ok(v) => v, Err(x) => { e.push(format!("{}: {x}", $w)); Vec::new() } } }; }
    for (d, f, text) in ws_content::FILES {
        if *d != "quests" { continue; }
        let w = format!("{d}/{f}.ron");
        if f.starts_with("gen") { lib.gens.extend(list!(GenDef, text, w)); } else if f.starts_with("favours") { lib.favours.extend(list!(FavourDef, text, w)); } else { lib.errands.extend(list!(ErrandDef, text, w)); }
    }
    lib.errands.truncate(4096); lib.gens.truncate(1024);
    for (i, d) in lib.errands.iter().enumerate() { if d.key.is_none() || lib.ix.insert(d.key, i as u16).is_some() { e.push(format!("quests: missing or duplicate key {:?}", d.key)); } }
    for (i, g) in lib.gens.iter().enumerate() { let k = g.errand.key; if k.is_none() || lib.ix.contains_key(&k) || lib.gen_ix.insert(k, i as u16).is_some() { e.push(format!("quests: missing or duplicate generated key {k:?}")); } }
    for d in lib.errands.iter().chain(lib.gens.iter().map(|g| &g.errand)) { check(d, &lib, &mut e); }
    lib.errors = e; lib
}

fn check(d: &ErrandDef, lib: &QuestLib, e: &mut Vec<String>) {
    let k = d.key;
    if d.title.is_empty() || d.ask.is_empty() { e.push(format!("errand {k}: no title or ask")); }
    if d.title.chars().count() > 60 || d.ask.chars().count() > 240 { e.push(format!("errand {k}: title over 60 or ask over 240")); }
    if d.ways.len() < 2 { e.push(format!("errand {k}: fewer than two ways to finish")); }
    if d.how == How::Given && d.from.is_none() && !lib.gen_ix.contains_key(&k) { e.push(format!("errand {k}: given by nobody")); }
    if d.how == How::Found && d.place.is_none() && d.spot.is_none() { e.push(format!("errand {k}: found nowhere")); }
    let out = |o: &Outcome, what: &str, e: &mut Vec<String>| {
        if o.title.is_empty() || o.text.is_empty() { e.push(format!("errand {k}: {what} leaves nothing in the book")); }
        if o.title.chars().count() > 80 || o.text.chars().count() > 440 || o.says.chars().count() > 220 { e.push(format!("errand {k}: {what} text too long")); }
        if o.favour.is_some() && lib.favour(o.favour).is_none() { e.push(format!("errand {k}: unknown favour {}", o.favour)); }
    };
    for w in &d.ways { if w.name.is_empty() || w.goals.is_empty() { e.push(format!("errand {k}: a way without a name or goals")); } out(&w.end, "a way", e); }
    if d.fail.after > 0 || !d.fail.on.is_empty() { out(&d.fail.end, "failing", e); } else { e.push(format!("errand {k}: cannot fail")); }
}
