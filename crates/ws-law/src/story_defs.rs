//! What the mystery is made of, as data: `content/clues`, `content/story`. Notes: docs/build/story.md.
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;

fn r4() -> u8 { 4 }
fn r6() -> u8 { 6 }
fn one() -> u16 { 1 }

/// One way of coming by a clue. A clue lists several; any one is enough.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Find {
    /// Stand within `r` of a spot. Valley coordinates as built; `y` only when the height matters (a roof, a cellar).
    /// `hours` is a window of the day on the village clock (6 = sunrise, 12 = noon, 18 = sunset), wrapping past midnight.
    At { x: i32, z: i32, #[serde(default)] y: Option<i32>, #[serde(default = "r4")] r: u8, #[serde(default)] hours: Option<(u8, u8)> },
    /// The sim's landmark fact: a place of the valley, or the first generated structure of that key the player reaches.
    Landmark(Sym),
    /// A crate opened in a structure of that key.
    Opened(Sym),
    /// The strongbox of a Leaf's own place.
    Box(Sym),
    /// Words said to a villager (`who` empty = anyone) that contain one of these.
    Ask { #[serde(default)] who: Sym, words: Vec<String> },
    /// Standing within `r` of that villager, optionally during `hours`.
    With { who: Sym, #[serde(default = "r6")] r: u8, #[serde(default)] hours: Option<(u8, u8)> },
    /// A block broken near a spot. Empty `tag` = any block.
    Break { #[serde(default)] tag: Sym, x: i32, z: i32, #[serde(default = "r4")] r: u8 },
    /// A block placed near a spot.
    Place { #[serde(default)] block: Sym, x: i32, z: i32, #[serde(default = "r4")] r: u8 },
    Kill { #[serde(default)] species: Sym, #[serde(default)] tag: Sym, #[serde(default = "one")] n: u16 },
    Tame { #[serde(default)] species: Sym, #[serde(default)] tag: Sym },
    Feed { #[serde(default)] species: Sym, #[serde(default)] tag: Sym, #[serde(default = "one")] n: u16 },
    /// Things given to that villager, counted over the whole game.
    Give { to: Sym, #[serde(default = "one")] n: u16 },
    /// The bell was rung by the player.
    Bell,
    Died, DiedOf(DamageKind), Slept,
    /// The first law of this world, the first one the player undid, locked, or wrote in words.
    LawBorn, Reverted, Locked, WroteLaw,
    /// The law with this key undone by the player; a thing made by hand or at a station.
    Undid(Sym), Craft(Sym),
    /// That many different villagers spoken to.
    Talked(u8),
    /// That many clues, links, leaves, or minutes played.
    Clues(u8), Links(u8), Leaves(u8), Minutes(u32),
    /// Only handed over by an errand or a truth.
    Given,
}

/// One of the Nine: a law of the First Shaper on a torn page.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Leaf {
    /// The Shaper's own numbering, 1..=9.
    pub n: u8,
    pub law: String,
    /// The gift the page teaches, if it teaches one.
    pub gift: Option<Gift>,
    /// The villager who says it was never so, and what they say.
    pub denier: Sym, pub denial: String,
    /// The line in the Nine Leaves list before the page is found. A riddle, never a waypoint.
    pub riddle: String,
    /// What became of it, a day after the player gave it to {who}.
    pub given: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClueDef {
    pub key: Sym, pub title: String,
    /// What the card says, in the chronicler's hand.
    pub text: String,
    /// The same outside the authored valley, when the card can be found there and the words must differ.
    pub wild: String,
    /// What the sketch shows (the book draws it from this key).
    pub sketch: Sym,
    /// 1 the Struck Page, 2 the Nine Leaves, 3 the Author.
    pub act: u8,
    /// Needs Wrenfold.
    pub classic: bool,
    pub find: Vec<Find>,
    pub leaf: Option<Leaf>,
    /// Said aloud by a villager when the clue comes from one (the bubble over their head).
    pub says: String,
    /// A sound at a place when it is found: (sound, x, z). The bell that answers from The Count.
    pub echo: Option<(Sym, i32, i32)>,
}

/// A red thread that holds. Linking the two cards writes `line` beside it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadDef { pub a: Sym, pub b: Sym, pub line: String }

/// Something worked out: a card that appears once enough of its threads are tied.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TruthDef { pub key: Sym, pub title: String, pub text: String, pub sketch: Sym, pub needs: Vec<(Sym, Sym)>, pub min: u8, /** leaves that must have been found before the chronicler will say it */ pub leaves: u8 }

/// A pool of the chronicler's lines for one occasion. `{slots}` are filled by the caller.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceDef { pub key: Sym, pub lines: Vec<String> }

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActDef { pub n: u8, pub title: String, /** The entry written when the act opens. */ pub text: String, /** The thread in the Errands ribbon. */ pub quest: String, /** (what, the cards any one of which ticks it) */ pub steps: Vec<(String, Vec<Sym>)> }

/// One way the Hearing ends. Nothing here ends the save.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EndingDef {
    pub key: Sym, pub title: String,
    /// How it is chosen, as written in the Hearing's list.
    pub how: String,
    pub text: String,
    /// The law it leaves in the book (dials and property changes only), under the cause "Your choice".
    pub law: Option<Law>,
    /// Blocks set for good: (place key, dx, dy, dz, block). Places are valley places; skipped outside the valley.
    pub blocks: Vec<(Sym, i8, i8, i8, Sym)>,
    /// Lines the chronicler has from then on, one a day at most.
    pub after: Vec<String>,
}

#[derive(Default)]
pub struct StoryLib {
    pub clues: Vec<ClueDef>, pub clue_ix: FxHashMap<Sym, u16>,
    pub threads: Vec<ThreadDef>, pub truths: Vec<TruthDef>, pub voice: FxHashMap<Sym, Vec<String>>, pub acts: Vec<ActDef>, pub endings: Vec<EndingDef>,
    /// Clue indices by how they are found, so a tick only looks at what could fire.
    pub spots: Vec<u16>, pub with: Vec<u16>, pub by_event: Vec<u16>, pub by_count: Vec<u16>,
    pub errors: Vec<String>,
}
impl StoryLib {
    pub fn clue(&self, k: Sym) -> Option<&ClueDef> { self.clue_ix.get(&k).map(|i| &self.clues[*i as usize]) }
    pub fn truth(&self, k: Sym) -> Option<&TruthDef> { self.truths.iter().find(|t| t.key == k) }
    pub fn ending(&self, k: Sym) -> Option<&EndingDef> { self.endings.iter().find(|t| t.key == k) }
    pub fn act(&self, n: u8) -> Option<&ActDef> { self.acts.iter().find(|a| a.n == n) }
    pub fn thread(&self, a: Sym, b: Sym) -> Option<&ThreadDef> { self.threads.iter().find(|t| (t.a == a && t.b == b) || (t.a == b && t.b == a)) }
    pub fn lines(&self, pool: &str) -> &[String] { self.voice.get(&Sym::new(pool)).map(|v| &v[..]).unwrap_or(&[]) }
    /// One line of a pool, never the one used last time for the same `turn`.
    pub fn line(&self, pool: &str, seed: u64, turn: u32) -> &str {
        let l = self.lines(pool); if l.is_empty() { return ""; }
        // a walk through a seeded shuffle: no repeats until the pool is used up
        let n = l.len() as u64; let round = turn as u64 / n; let mut order: Vec<usize> = (0..l.len()).collect();
        Rng::from_seed(rng::hash2(seed ^ rng::hash_str(pool), round)).shuffle(&mut order);
        &l[order[(turn as u64 % n) as usize]]
    }
    pub fn leaves(&self) -> impl Iterator<Item = &ClueDef> { self.clues.iter().filter(|c| c.leaf.is_some()) }
}

pub fn story_lib() -> &'static StoryLib { static L: OnceLock<StoryLib> = OnceLock::new(); L.get_or_init(load) }

fn load() -> StoryLib {
    let mut lib = StoryLib::default(); let mut e = Vec::new();
    macro_rules! list { ($t:ty, $text:expr, $w:expr) => { match ws_content::parse_list::<$t>($text) { Ok(v) => v, Err(x) => { e.push(format!("{}: {x}", $w)); Vec::new() } } }; }
    for (d, f, text) in ws_content::FILES {
        let w = format!("{d}/{f}.ron");
        match *d {
            "clues" => lib.clues.extend(list!(ClueDef, text, w)),
            "story" => {
                if f.starts_with("threads") { lib.threads.extend(list!(ThreadDef, text, w)); } else if f.starts_with("truths") { lib.truths.extend(list!(TruthDef, text, w)); }
                else if f.starts_with("acts") { lib.acts.extend(list!(ActDef, text, w)); } else if f.starts_with("endings") { lib.endings.extend(list!(EndingDef, text, w)); }
                else { for v in list!(VoiceDef, text, w) { lib.voice.entry(v.key).or_default().extend(v.lines); } }
            }
            _ => {}
        }
    }
    lib.clues.truncate(4096);
    for (i, c) in lib.clues.iter().enumerate() {
        if c.key.is_none() || lib.clue_ix.insert(c.key, i as u16).is_some() { e.push(format!("clues: missing or duplicate key {:?}", c.key)); }
        let mut kinds = [false; 4];
        for f in &c.find { match f {
            Find::At { .. } => kinds[0] = true, Find::With { .. } => kinds[1] = true,
            Find::Clues(_) | Find::Links(_) | Find::Leaves(_) | Find::Minutes(_) | Find::Talked(_) | Find::Give { .. } => kinds[3] = true,
            Find::Given => {}
            _ => kinds[2] = true,
        } }
        let i = i as u16;
        if kinds[0] { lib.spots.push(i); }
        if kinds[1] { lib.with.push(i); }
        if kinds[2] { lib.by_event.push(i); }
        if kinds[3] { lib.by_count.push(i); }
    }
    check(&lib, &mut e);
    lib.errors = e; lib
}

/// Every reference inside the story's own content must resolve; texts must fit where they are shown.
fn check(lib: &StoryLib, e: &mut Vec<String>) {
    let card = |k: Sym| lib.clue_ix.contains_key(&k) || lib.truths.iter().any(|t| t.key == k);
    for c in &lib.clues {
        if c.title.is_empty() || c.text.is_empty() { e.push(format!("clue {}: no title or text", c.key)); }
        if c.text.chars().count() > 420 || c.wild.chars().count() > 420 { e.push(format!("clue {}: text over 420 characters", c.key)); }
        if c.find.is_empty() { e.push(format!("clue {}: cannot be found", c.key)); }
        if !(1..=3).contains(&c.act) { e.push(format!("clue {}: act {}", c.key, c.act)); }
        if let Some(l) = &c.leaf && (!(1..=9).contains(&l.n) || l.law.is_empty() || l.riddle.is_empty() || l.denial.is_empty() || l.given.is_empty()) { e.push(format!("leaf {}: incomplete", c.key)); }
    }
    let mut ns: Vec<u8> = lib.leaves().filter_map(|c| c.leaf.as_ref().map(|l| l.n)).collect(); ns.sort();
    if !lib.clues.is_empty() && ns != (1..=9).collect::<Vec<u8>>() { e.push(format!("the Nine Leaves are numbered {ns:?}")); }
    let mut seen = rustc_hash::FxHashSet::default();
    for t in &lib.threads {
        if !card(t.a) || !card(t.b) || t.a == t.b { e.push(format!("thread {} - {}: unknown card", t.a, t.b)); }
        let k = if t.a < t.b { (t.a, t.b) } else { (t.b, t.a) };
        if !seen.insert(k) { e.push(format!("thread {} - {}: written twice", t.a, t.b)); }
        if t.line.is_empty() || t.line.chars().count() > 240 { e.push(format!("thread {} - {}: line empty or over 240", t.a, t.b)); }
    }
    for t in &lib.truths {
        if lib.clue_ix.contains_key(&t.key) { e.push(format!("truth {}: a clue has that key", t.key)); }
        if t.needs.is_empty() || t.min == 0 || t.min as usize > t.needs.len() { e.push(format!("truth {}: needs {} of {}", t.key, t.min, t.needs.len())); }
        for (a, b) in &t.needs { if lib.thread(*a, *b).is_none() { e.push(format!("truth {}: no thread {} - {}", t.key, a, b)); } }
    }
    for a in &lib.acts { for (_, keys) in &a.steps { for k in keys { if !card(*k) { e.push(format!("act {}: unknown card {k}", a.n)); } } } }
    for n in 1..=3 { if !lib.clues.is_empty() && lib.act(n).is_none() { e.push(format!("act {n} is missing")); } }
    for en in &lib.endings { if en.title.is_empty() || en.text.is_empty() || en.how.is_empty() { e.push(format!("ending {}: incomplete", en.key)); } }
}

/// Clock hour (6 = sunrise) of a time of day (0 = sunrise, 0.25 = noon).
pub fn clock(time_of_day: f32) -> f32 { (time_of_day.rem_euclid(1.0) * 24.0 + 6.0) % 24.0 }
/// Inside a window of clock hours that may wrap past midnight. None = always.
pub fn in_hours(h: Option<(u8, u8)>, time_of_day: f32) -> bool {
    let Some((a, b)) = h else { return true };
    let c = clock(time_of_day); let (a, b) = (a as f32, b as f32);
    if a <= b { c >= a && c < b } else { c >= a || c < b }
}
