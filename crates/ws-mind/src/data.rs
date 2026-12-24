//! Content owned by ws-mind: words, predicates, voices, lines, personas and jobs. All RON under
//! `crates/ws-content/content/{synonyms,wordlists,predicates,voices,speech,personas,jobs}`. Loaded once.
use crate::model::*;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::sync::OnceLock;
use ws_types::*;

/// When a believer can point at the thing while talking about it (the `C` factor).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum Seen { #[default] Never, Always, Day, Night, Rain, Near }

/// One thing villagers can talk about that is not (only) a registry definition: the moon, the old oak, dancing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TermDef {
    pub key: Sym, pub kind: TermKind, pub name: String, pub plural: String,
    /// Said with an article: "the moon".
    pub the: bool,
    pub words: Vec<String>, pub tags: Vec<Sym>, pub props: Props, pub seen: Seen,
    /// Names a faith around it may take.
    pub faith: Vec<String>,
    /// What a custom about it does to the world when nothing in the registry carries the key.
    pub dial: Option<(Dial, u32)>,
    pub at: Option<(i32, i32, i32)>,
    /// Place is wherever the villager with this job works.
    pub work_of: Sym,
    /// What anyone knows about it.
    pub lore: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PredDef {
    pub key: Sym,
    /// "X is a <word>".
    pub words: Vec<String>,
    /// "X is not a <word>" said positively: "X is harmless" for is_dangerous.
    pub anti: Vec<String>,
    /// "S <verb> O".
    pub verbs: Vec<String>,
    /// "S <verb> O" meaning the opposite: hates for loves.
    pub anti_verbs: Vec<String>,
    /// "<verb> X!" / "we must <verb> X".
    pub orders: Vec<String>,
    pub salience: u8,
    /// Trait that makes a listener take to it, base and sign: F = base + sign * trait.
    pub fit: (u8, i8, u8),
    pub law_name: String, pub law_text: String, pub icon: Sym, pub group: LawGroup,
    /// Effect of the custom on the subject when it is a registry thing.
    pub mods: Vec<(Prop, Math, u8)>,
    pub dial: Option<(Dial, u32)>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceDef { pub key: Sym, pub openers: Vec<String>, pub closers: Vec<String>, pub swaps: Vec<(String, String)>, pub sound: Sym }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineDef {
    /// Speech act.
    pub a: Sym,
    /// Reason or situation; "" = general.
    pub w: Sym,
    /// Only this voice; "" = anyone.
    pub v: Sym,
    pub t: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum TicAt { #[default] Start, End, Action, Trail }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TicDef { pub text: String, pub at: TicAt, pub pct: u8 }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemDef { pub kind: MemKind, pub who: Sym, pub what: Sym, pub text: String, pub weight: u8, pub valence: i8 }

/// A true thing a person hides, with the hours they can be caught at it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecretDef {
    pub from: f32, pub to: f32,
    /// Where they go: a fixed spot, or the work/home of someone.
    pub at: Option<(i32, i32, i32)>, pub at_work_of: Sym, pub at_home: bool,
    /// Topic keys ("stole:jun.dov") that are simply true while this goes on.
    pub facts: Vec<String>,
    pub victim: String,
    /// Days until the victim notices a loss; 0 = at once, 255 = never.
    pub notice: u8,
    /// The victim can tell who did it.
    pub knows: bool,
    /// Topic that stops being believable once this is known.
    pub collapses: Sym,
    /// Topic this is living proof of.
    pub supports: Sym,
    /// Claims about subjects with this tag sound likelier to the holder.
    pub lean_tag: Sym, pub lean: u8,
    pub confess: String,
    /// What others say when asked for news.
    pub hint: String,
    /// Said when the player walks in on it.
    pub caught: String,
    /// What the victim says about the loss.
    pub loss: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PersonaDef {
    pub key: Sym, pub nick: Vec<String>, pub tic: TicDef,
    pub lines: Vec<LineDef>, pub memories: Vec<MemDef>, pub secret: Option<SecretDef>,
    /// Template for invented people: `{victim}` in facts is replaced by a neighbour.
    pub pool: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
pub enum WorkStyle { #[default] Work, Walk, Play, Tend, Stall }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JobDef {
    pub key: Sym, pub name: String, pub words: Vec<String>, pub style: WorkStyle,
    /// (good, tenths per hour worked)
    pub makes: Vec<(Good, u8)>,
    /// (good, tenths used per unit made)
    pub uses: Vec<(Good, u8)>,
    /// Work hours; empty = the default 06-12, 13-17.
    pub hours: Vec<(f32, f32)>,
    pub wake: f32,
    pub sells: Vec<Thing>, pub buys: Vec<Thing>,
    /// Buys anything cheap and sells dear.
    pub dealer: bool,
    /// Trusted a little more by everyone.
    pub respected: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WordList { pub key: Sym, pub words: Vec<String> }

pub struct Data {
    pub terms: Vec<TermDef>, pub preds: Vec<PredDef>, pub voices: Vec<VoiceDef>, pub lines: Vec<LineDef>,
    pub personas: Vec<PersonaDef>, pub jobs: Vec<JobDef>, pub pool: Vec<u16>,
    line_ix: FxHashMap<(Sym, Sym), Vec<u32>>, lists: FxHashMap<Sym, Vec<String>>, term_ix: FxHashMap<Sym, u16>, persona_ix: FxHashMap<Sym, u16>, job_ix: FxHashMap<Sym, u16>, voice_ix: FxHashMap<Sym, u8>,
    pub errors: Vec<String>,
}

static EMPTY: Vec<String> = Vec::new();
static NO_LINES: Vec<u32> = Vec::new();

impl Data {
    pub fn list(&self, key: &str) -> &[String] { Sym::try_new(key).and_then(|k| self.lists.get(&k)).unwrap_or(&EMPTY) }
    pub fn list_sym(&self, key: Sym) -> &[String] { self.lists.get(&key).unwrap_or(&EMPTY) }
    /// Line ids for an act and reason. Persona lines are separate (see `PersonaDef::lines`).
    pub fn lines_for(&self, act: Sym, why: Sym) -> &[u32] { self.line_ix.get(&(act, why)).unwrap_or(&NO_LINES) }
    pub fn term(&self, key: Sym) -> Option<&TermDef> { self.term_ix.get(&key).map(|i| &self.terms[*i as usize]) }
    pub fn persona(&self, key: Sym) -> Option<u16> { self.persona_ix.get(&key).copied() }
    pub fn job(&self, key: Sym) -> u8 { self.job_ix.get(&key).copied().unwrap_or(0) as u8 }
    pub fn voice(&self, key: Sym) -> u8 { self.voice_ix.get(&key).copied().unwrap_or(0) }
    pub fn pred(&self, p: Pred) -> &PredDef { &self.preds[p as usize] }
}

pub fn data() -> &'static Data { static D: OnceLock<Data> = OnceLock::new(); D.get_or_init(load) }

fn load() -> Data {
    let mut e = Vec::new();
    let terms: Vec<TermDef> = ws_content::load_folder("synonyms", &mut e);
    let raw_preds: Vec<PredDef> = ws_content::load_folder("predicates", &mut e);
    let mut voices: Vec<VoiceDef> = ws_content::load_folder("voices", &mut e);
    let lines: Vec<LineDef> = ws_content::load_folder("speech", &mut e);
    let personas: Vec<PersonaDef> = ws_content::load_folder("personas", &mut e);
    let mut jobs: Vec<JobDef> = ws_content::load_folder("jobs", &mut e);
    let lists_raw: Vec<WordList> = ws_content::load_folder("wordlists", &mut e);

    // Predicates in enum order; a missing file must not take the game down.
    let mut preds: Vec<PredDef> = Pred::ALL.iter().map(|p| PredDef { key: Sym::new(p.key()), salience: 40, fit: (100, 0, 0), ..Default::default() }).collect();
    for d in raw_preds { match Pred::from_key(d.key) { Some(p) => preds[p as usize] = d, None => e.push(format!("predicates: unknown predicate {}", d.key)) } }
    if voices.is_empty() { voices.push(VoiceDef { key: Sym::new("plain"), ..Default::default() }); }
    if jobs.is_empty() { jobs.push(JobDef { key: Sym::new("villager"), name: "Villager".into(), ..Default::default() }); }

    let mut line_ix: FxHashMap<(Sym, Sym), Vec<u32>> = FxHashMap::default();
    for (i, l) in lines.iter().enumerate() { if l.a.is_none() || l.t.is_empty() { e.push(format!("speech: line {i} needs an act and text")); continue; } line_ix.entry((l.a, l.w)).or_default().push(i as u32); }
    let mut lists: FxHashMap<Sym, Vec<String>> = FxHashMap::default();
    for l in lists_raw { lists.entry(l.key).or_default().extend(l.words); }
    let mut term_ix = FxHashMap::default();
    for (i, t) in terms.iter().enumerate() { if t.key.is_none() || term_ix.insert(t.key, i as u16).is_some() { e.push(format!("synonyms: missing or duplicate key {:?}", t.key)); } }
    let mut persona_ix = FxHashMap::default(); let mut pool = Vec::new();
    for (i, p) in personas.iter().enumerate() { if p.pool { pool.push(i as u16); } if p.key.is_none() || persona_ix.insert(p.key, i as u16).is_some() { e.push(format!("personas: missing or duplicate key {:?}", p.key)); } }
    let job_ix = jobs.iter().enumerate().map(|(i, j)| (j.key, i as u16)).collect();
    let voice_ix = voices.iter().enumerate().map(|(i, v)| (v.key, i as u8)).collect();
    Data { terms, preds, voices, lines, personas, jobs, pool, line_ix, lists, term_ix, persona_ix, job_ix, voice_ix, errors: e }
}
