//! Echo content: growth steps and bloom shapes (docs/ECHOES.md). Data in ws-content `content/echoes/*.ron`:
//! files starting `steps` hold `Step`, `laws` hold `Law`, everything else holds `Bloom`. Nothing here is a script:
//! a step or a shape names *slots*, and the engine fills them from the live graph (who saw, who loved whom, what it
//! was made of, where it lies, what the player values now).
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ws_types::*;

macro_rules! names { ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
    $(#[$m])* #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
    pub enum $n { #[default] $($v),+ }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; pub const fn name(self) -> &'static str { match self { $($n::$v => stringify!($v)),+ } } }
}; }
names!(
/// What a weighty deed was. Each can be planted as kind or as harm.
Deed { KilledPerson, HurtPerson, SavedPerson, Robbed, Gifted, Slandered, Taught, PromiseBroken, PromiseKept, KilledParent, Spared, AbandonedPet, AbandonedMake, MadePower, UsedPower, CastAway, GavePower, Burned, Restored, BeliefBegan, SlewGiant });
names!(
/// Who or what a seed can live in, or a line can name. Filled from the world, never authored.
Slot { Subject, Kin, Child, Rival, Friend, Witness, Blamed, Heir, Successor, Holder, Smith, Stranger, Beast, Young, Pack, Item, Grave, Place, Tale, Home, Valued, Player });
names!(
/// The world's own events that make a seed grow.
When { Dawn, Dusk, Night, Rain, Storm, Talk, Meet, Away, Return, Death, Kill, Birth, Theft, Trade, Gift, Feed, Tame, Hurt, Use, Drop, Fire, Plant, Build, Sleep, Died, Law, Cast, Day1, Day3, Day7 });
names!(Place { Anywhere, Home, Near, Village, Wild, AtPlace });
names!(Hour { Any, Day, Dusk, Night });
names!(OutKind { Kind, Fair, Hard, Away });
names!(
/// The ways power has gravity (docs/ECHOES.md). A made thing feels each in turn before it feels one twice.
Force { None, Want, Copy, Adapt, Cost, Wake });

/// Something the player can notice and later explain.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Sign {
    Say(Slot, Vec<String>), Mood(Slot, Mood), /** A block left at a slot's spot (soft: never replaces anything). */ Leave(Slot, Sym),
    /** Follows at a distance for a while. */ Watch(Slot), Avoid(Slot), Fx(Slot, Sym, Sym), /** Walks to a place and stands there. */ Visit(Slot, Slot), Give(Sym),
}
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Step {
    pub id: Sym, pub when: When, /** Empty = any deed. */ pub deeds: Vec<Deed>, pub has: Vec<Slot>, pub lacks: Vec<Slot>,
    pub secret: Option<bool>, pub good: Option<bool>, pub min_ripe: u8, /** 0 = no upper bound. */ pub max_ripe: u8,
    /// A new carrier drawn from the graph. The step only happens when the draw succeeds.
    pub adds: Option<Slot>, pub ripen: i8, pub sign: Option<Sign>,
    /// What the book says about this moment once the thread is drawn back.
    pub note: String, /** Percent, 0 = always. */ pub chance: u8, /** How often per seed, 0 = once. */ pub times: u8,
}
/// How the player answers a bloom.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum By {
    Say(Slot), /** Words of owning up or regret said to them. */ Sorry(Slot), Gift(Slot, u8), GiftTag(Slot, Sym, u8), Hurt(Slot), Kill(Slot), Feed(Slot), Trade(Slot),
    /** Blocks with this tag (or key) placed near the place. */ Build(Sym, u8), Plant(u8), /** Ticks spent more than 96 m away. */ Leave(u32), /** Ticks spent within 16 m of them. */ Stay(Slot, u32),
    /** The thing is back in the pack. */ Take, /** The thing is used again before witnesses. */ Use, /** The thing leaves the pack. */ Drop, Dig(u8), /** A claim made about them (setting it straight). */ Claim(Slot),
}
/// What the world does. Slots that cannot be filled make the line a no-op, never an error.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Do {
    Come(Slot), Say(Slot, String), Mood(Slot, Mood, u8), /** n of a slot's kind (Pack, Young, Beast). */ Spawn(Slot, u8), SpawnKind(Sym, u8),
    /** Someone new walks in: a grown child, an heir, a stranger with the dead one's eyes. */ Arrive(String),
    Give(Sym, u8), /** Takes it from the pack: the made thing, or what the player values. */ Take(Slot), GiveBack, Block(Slot, Sym),
    /** A law body from content/echoes/laws*.ron, for so many ticks (0 = lasting). */ Law(Sym, u32),
    /** Hands a grudge to the Director's feuds. */ Grudge(Slot), /** Hands a creature to Nemesis. */ Nemesis(Slot),
    /** Young of the slot's kind are born resistant to what the made thing does. */ Adapt(Slot),
    /** A seed of its own. */ Plant(Deed, Slot, bool), Tale(String), Fx(Slot, Sym, Sym), /** The made thing gets a name. */ Name, /** What it is made of comes due. */ Cost, Ripen(i8), /** The made thing in somebody else's hands: the player is hit, n health, never to death. */ Strike(Slot, u8),
}
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Out { pub id: Sym, pub kind: OutKind, pub by: Option<By>, pub text: String, pub then: Vec<Do> }
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Bloom {
    pub id: Sym, /** One big bloom at a time, about one per two to three hours. */ pub big: bool,
    pub deeds: Vec<Deed>, pub has: Vec<Slot>, pub lacks: Vec<Slot>, pub secret: Option<bool>, pub good: Option<bool>,
    /// Subject's job, when the shape is about a role ("healer"); empty = any.
    pub role: Sym, pub min_ripe: u8, /** Signs that must have been shown first; 0 = three when it harms, else two. */ pub min_signs: u8,
    /// Only when the animals it is about are hunters.
    pub fierce: bool, /** which pull of a powerful thing this is */ pub force: Force, pub place: Place, pub near: Slot, pub hour: Hour, /** Takes or breaks something of the player's. */ pub harm: bool, pub weight: u8,
    pub title: String, pub text: Vec<String>, pub open: Vec<Do>, pub outs: Vec<Out>,
    /// What happens when the player answers with nothing.
    pub after: u32, pub silence: Out,
}
impl Bloom { pub fn signs(&self) -> u8 { if self.min_signs > 0 { self.min_signs } else if self.harm { 3 } else { 2 } } pub fn ripe(&self) -> u8 { if self.min_ripe > 0 { self.min_ripe } else { 60 } } }

/// More ways to say what a step has to say. `deeds` empty = fits any deed; a line for the deed is used before a general one.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Lines { pub step: Sym, pub deeds: Vec<Deed>, pub notes: Vec<String>, pub says: Vec<String> }
/// What a neighbour says about something you did. Pools: `<Deed>.kind`, `<Deed>.hard`, and names given by ws-sim.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)] #[serde(default, deny_unknown_fields)]
pub struct Pool { pub pool: Sym, pub lines: Vec<String> }

#[derive(Default)]
pub struct Library { pub lines: Vec<Lines>, pub pools: Vec<Pool>,  pub steps: Vec<Step>, pub blooms: Vec<Bloom>, pub laws: Vec<Law>, pub errors: Vec<String> }
impl Library { pub fn law(&self, k: Sym) -> Option<&Law> { self.laws.iter().find(|l| l.key == k) } }
pub fn library() -> &'static Library { static L: OnceLock<Library> = OnceLock::new(); L.get_or_init(load) }

fn load() -> Library {
    let mut lib = Library::default(); let mut e = Vec::new();
    for (d, f, text) in ws_content::FILES {
        if *d != "echoes" { continue; }
        let w = format!("echoes/{f}.ron");
        macro_rules! list { ($t:ty) => { match ws_content::parse_list::<$t>(text) { Ok(v) => v, Err(x) => { e.push(format!("{w}: {x}")); Vec::new() } } }; }
        if f.starts_with("lines") { lib.lines.extend(list!(Lines)); } else if f.starts_with("remarks") { lib.pools.extend(list!(Pool)); } else if f.starts_with("steps") { lib.steps.extend(list!(Step)); } else if f.starts_with("laws") { lib.laws.extend(list!(Law)); } else { lib.blooms.extend(list!(Bloom)); }
    }
    for b in &mut lib.blooms { needs(b); }
    check(&lib, &mut e); lib.errors = e; lib
}
/// A bloom needs everyone its ways out and its words are about, whether or not its author remembered to say so.
fn needs(b: &mut Bloom) {
    let add = |s: Slot, b_has: &mut Vec<Slot>, open: &[Do]| if !b_has.contains(&s) && !matches!(s, Slot::Grave | Slot::Place | Slot::Home | Slot::Player | Slot::Valued | Slot::Tale) && !(s == Slot::Stranger && open.iter().any(|d| matches!(d, Do::Arrive(_)))) && !(s == Slot::Young && open.iter().any(|d| matches!(d, Do::Adapt(_)))) { b_has.push(s) };
    for o in &b.outs { match &o.by { Some(By::Say(s) | By::Sorry(s) | By::Gift(s, _) | By::GiftTag(s, ..) | By::Hurt(s) | By::Kill(s) | By::Feed(s) | By::Trade(s) | By::Stay(s, _) | By::Claim(s)) => add(*s, &mut b.has, &b.open), Some(By::Take | By::Use | By::Drop) => add(Slot::Item, &mut b.has, &b.open), _ => {} } }
    for (w, s) in [("{witness}", Slot::Witness), ("{kin}", Slot::Kin), ("{child}", Slot::Child), ("{rival}", Slot::Rival), ("{friend}", Slot::Friend), ("{blamed}", Slot::Blamed), ("{heir}", Slot::Heir), ("{successor}", Slot::Successor), ("{holder}", Slot::Holder), ("{smith}", Slot::Smith), ("{item}", Slot::Item)] { if b.title.contains(w) || b.text.iter().any(|t| t.contains(w)) { add(s, &mut b.has, &b.open); } }
}
fn slots_in(text: &str, e: &mut Vec<String>, w: &str) {
    let mut rest = text;
    while let Some(a) = rest.find('{') { let Some(b) = rest[a..].find('}') else { e.push(format!("{w}: unclosed brace")); return }; let name = &rest[a + 1..a + b]; if !super::graph::WORDS.contains(&name) { e.push(format!("{w}: unknown word {{{name}}}")); } rest = &rest[a + b + 1..]; }
}
/// The craft rules, as checks: three ways out and a kind one, signs before harm, every text and law resolves.
fn check(lib: &Library, e: &mut Vec<String>) {
    let mut seen = rustc_hash::FxHashSet::default();
    for s in &lib.steps {
        let w = format!("step {}", s.id);
        if s.id.is_none() || !seen.insert(("step", s.id)) { e.push(format!("{w}: missing or duplicate id")); }
        if s.note.is_empty() && !lib.lines.iter().any(|l| l.step == s.id && !l.notes.is_empty()) && (s.sign.is_some() || s.adds.is_some() || s.ripen > 10) { e.push(format!("{w}: needs a note for the book")); } slots_in(&s.note, e, &w); if s.note.contains('|') && s.note.split(" | ").any(|n| n.is_empty()) { e.push(format!("{w}: empty note")); }
        if let Some(Sign::Say(_, lines)) = &s.sign { if lines.is_empty() { e.push(format!("{w}: nothing to say")); } for l in lines { slots_in(l, e, &w); } }
        if s.sign.is_none() && s.adds.is_none() && s.ripen == 0 { e.push(format!("{w}: does nothing")); }
    }
    for l in &lib.lines { let w = format!("lines for {}", l.step); if !lib.steps.iter().any(|s| s.id == l.step) { e.push(format!("{w}: no such step")); } for t in l.notes.iter().chain(&l.says) { slots_in(t, e, &w); if t.is_empty() || t.chars().count() > 230 { e.push(format!("{w}: empty or over 230 characters: {t}")); } } if !l.says.is_empty() && !lib.steps.iter().any(|s| s.id == l.step && matches!(s.sign, Some(Sign::Say(..)))) { e.push(format!("{w}: nobody speaks in that step")); } }
    let mut all = rustc_hash::FxHashSet::default(); for t in lib.steps.iter().flat_map(|s| s.note.split(" | ")).chain(lib.lines.iter().flat_map(|l| l.notes.iter().chain(&l.says).map(|s| s.as_str()))).chain(lib.pools.iter().flat_map(|p| p.lines.iter().map(|s| s.as_str()))) { if !t.is_empty() && !all.insert(t) { e.push(format!("written twice: {t}")); } }
    for p in &lib.pools { let w = format!("remarks {}", p.pool); if p.lines.len() < 3 { e.push(format!("{w}: fewer than three lines")); } for t in &p.lines { slots_in(t, e, &w); if t.chars().count() > 200 { e.push(format!("{w}: too long to say: {t}")); } } }
    let dos = |v: &[Do], w: &str, e: &mut Vec<String>| for d in v { match d { Do::Say(_, t) | Do::Tale(t) | Do::Arrive(t) => slots_in(t, e, w), Do::Law(k, _) if lib.law(*k).is_none() => e.push(format!("{w}: unknown law {k}")), _ => {} } };
    for b in &lib.blooms {
        let w = format!("bloom {}", b.id);
        if b.id.is_none() || !seen.insert(("bloom", b.id)) { e.push(format!("{w}: missing or duplicate id")); }
        if b.title.is_empty() || b.text.is_empty() { e.push(format!("{w}: needs a title and a text")); }
        slots_in(&b.title, e, &w);
        for t in &b.text { slots_in(t, e, &w); if t.chars().count() > 265 { e.push(format!("{w}: text over 265 characters")); } }
        if b.outs.len() < 3 { e.push(format!("{w}: needs at least three ways out, has {}", b.outs.len())); }
        if !b.outs.iter().any(|o| o.kind == OutKind::Kind) { e.push(format!("{w}: needs a kind way out")); }
        if b.silence.text.is_empty() { e.push(format!("{w}: needs a text for doing nothing")); }
        for o in b.outs.iter().chain(std::iter::once(&b.silence)) { if o.text.is_empty() { e.push(format!("{w}: way out {} has no text", o.id)); } slots_in(&o.text, e, &w); dos(&o.then, &w, e); }
        for o in &b.outs { if o.by.is_none() { e.push(format!("{w}: way out {} cannot be taken", o.id)); } }
        dos(&b.open, &w, e);
        if b.open.is_empty() { e.push(format!("{w}: nothing happens when it blooms")); }
    }
    for l in &lib.laws { if l.key.is_none() || !seen.insert(("law", l.key)) || l.name.is_empty() || l.text.is_empty() { e.push(format!("echo law {}: needs a unique key, a name and a text", l.key)); } }
}
