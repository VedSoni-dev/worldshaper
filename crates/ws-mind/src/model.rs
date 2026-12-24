//! Plain data of a mind. Fixed-size, no heap in anything a think touches.
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Index into `MindState::people`.
pub type Vid = u8;
/// Speaker / source ids that are not villagers.
pub const PLAYER: Vid = 254;
pub const NOBODY: Vid = 255;
pub const NO_CLAIM: u16 = u16::MAX;
pub const MAX_CLAIMS: usize = 512;
pub const MAX_COINED: usize = 48;

pub const BOLD: usize = 0; pub const KIND: usize = 1; pub const CURIOUS: usize = 2; pub const DEVOUT: usize = 3; pub const GREEDY: usize = 4; pub const TALKATIVE: usize = 5;
pub const HUNGER: usize = 0; pub const REST: usize = 1; pub const SAFETY: usize = 2; pub const COMPANY: usize = 3; pub const PURPOSE: usize = 4; pub const WONDER: usize = 5;
pub const NEED_NAMES: [&str; 6] = ["hunger", "rest", "safety", "company", "purpose", "wonder"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum TermKind { None, Player, Village, Person, Creature, Block, Item, #[default] Concept, Place, Act, Coined }

/// Anything a sentence can be about.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Term { pub kind: TermKind, pub key: Sym }
impl Default for Term { fn default() -> Self { Term::NONE } }
impl Term {
    pub const NONE: Term = Term { kind: TermKind::None, key: Sym::NONE };
    pub const YOU: Term = Term { kind: TermKind::Player, key: Sym::NONE };
    pub const VILLAGE: Term = Term { kind: TermKind::Village, key: Sym::NONE };
    pub fn new(kind: TermKind, key: Sym) -> Term { Term { kind, key } }
    pub fn person(key: Sym) -> Term { Term { kind: TermKind::Person, key } }
    pub fn is_none(self) -> bool { self.kind == TermKind::None }
    pub fn is_some(self) -> bool { self.kind != TermKind::None }
    pub fn thing(self) -> Option<Thing> {
        match self.kind { TermKind::Creature => Some(Thing::creature(self.key)), TermKind::Block => Some(Thing::block(self.key)), TermKind::Item => Some(Thing::item(self.key)), _ => None }
    }
    pub fn of_thing(t: Thing) -> Term {
        Term { kind: match t.kind { ThingKind::Creature => TermKind::Creature, ThingKind::Block => TermKind::Block, ThingKind::Item => TermKind::Item, _ => TermKind::Concept }, key: t.key }
    }
}

macro_rules! preds { ($($v:ident = $k:literal),+ $(,)?) => {
    /// The twenty things a villager can believe about something (SPEC "Predicates").
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)] #[repr(u8)]
    pub enum Pred { #[default] $($v),+ }
    impl Pred {
        pub const ALL: &'static [Pred] = &[$(Pred::$v),+];
        pub const fn key(self) -> &'static str { match self { $(Pred::$v => $k),+ } }
        pub fn from_key(k: Sym) -> Option<Pred> { let s = k.as_str(); Pred::ALL.iter().copied().find(|p| p.key() == s) }
    }
}; }
preds!(IsGod = "is_god", IsSacred = "is_sacred", IsCursed = "is_cursed", IsLucky = "is_lucky", IsFriend = "is_friend", IsEnemy = "is_enemy", IsDangerous = "is_dangerous", IsSafe = "is_safe",
    IsFood = "is_food", IsPoison = "is_poison", IsValuable = "is_valuable", IsForbidden = "is_forbidden", IsWise = "is_wise", Causes = "causes", Stole = "stole", Killed = "killed", Lied = "lied", Helped = "helped", Owns = "owns", Loves = "loves");
impl Pred {
    /// Says something about a person's deeds: needs facts, not faith.
    pub fn is_charge(self) -> bool { matches!(self, Pred::Stole | Pred::Killed | Pred::Lied) }
    pub fn is_faith(self) -> bool { matches!(self, Pred::IsGod | Pred::IsSacred | Pred::IsCursed | Pred::IsLucky) }
    /// The belief that cannot be held together with this one.
    pub fn rival(self) -> Option<Pred> {
        Some(match self { Pred::IsFriend => Pred::IsEnemy, Pred::IsEnemy => Pred::IsFriend, Pred::IsDangerous => Pred::IsSafe, Pred::IsSafe => Pred::IsDangerous, Pred::IsFood => Pred::IsPoison, Pred::IsPoison => Pred::IsFood, Pred::IsCursed => Pred::IsLucky, Pred::IsLucky => Pred::IsCursed, Pred::IsSacred => Pred::IsCursed, _ => return None })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Claim {
    pub subj: Term, pub pred: Pred,
    /// Whom it concerns: the victim, the friend of, the thing caused.
    pub obj: Term,
    /// The thing taken, or the act that is forbidden.
    pub what: Term,
    pub neg: bool,
    /// Exaggerated in the retelling: "stole everything".
    pub all: bool,
}
impl Claim {
    pub fn new(subj: Term, pred: Pred) -> Claim { Claim { subj, pred, ..Default::default() } }
    pub fn about(mut self, obj: Term) -> Claim { self.obj = obj; self }
    pub fn with(mut self, what: Term) -> Claim { self.what = what; self }
    pub fn negated(mut self) -> Claim { self.neg = true; self }
    /// Same statement with the sign flipped.
    pub fn denial(mut self) -> Claim { self.neg = !self.neg; self }
    /// Same thing said, ignoring detail that drifts in gossip.
    pub fn same_core(&self, o: &Claim) -> bool { self.subj == o.subj && self.pred == o.pred && self.neg == o.neg && (self.obj == o.obj || self.obj.is_none() || o.obj.is_none()) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ClaimRec {
    pub claim: Claim,
    /// Claim this one drifted from in gossip.
    pub parent: u16,
    /// Who first said it here.
    pub origin: Vid,
    pub born: u32,
    pub topic: Sym,
    /// Part of how Wrenfold was before you: never proposes a law by itself.
    pub old: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum MemKind { #[default] Told, Harmed, Helped, Gifted, Robbed, Insulted, Praised, Threatened, SawKill, SawTheft, SawMiracle, SawBuild, SawDestroy, Lied, Traded, Death, Feast, Promise, Broke, SawPlant, SawWear }
impl MemKind { pub fn bad(self) -> bool { matches!(self, MemKind::Harmed | MemKind::Robbed | MemKind::Insulted | MemKind::Threatened | MemKind::Lied | MemKind::Broke) } }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Memory {
    pub tick: u32, pub kind: MemKind,
    /// Who did it.
    pub who: Term,
    pub what: Term, pub claim: u16, pub valence: i8, pub weight: u8,
    /// Who told them, or NOBODY when they saw it themselves.
    pub src: Vid,
    /// 1 + index of an authored memory text in the persona, 0 = none.
    pub text: u8,
    /// Already retold at a gathering.
    pub shared: bool,
    /// A count that goes with it (how many felled), or 1 + the person a gift went to.
    pub n: u16,
    /// The thing was the rememberer's own.
    pub mine: bool,
}

pub const R_KIN: u8 = 1; pub const R_SPOUSE: u8 = 2; pub const R_FRIEND: u8 = 4; pub const R_RIVAL: u8 = 8; pub const R_GRUDGE: u8 = 16; pub const R_MENTOR: u8 = 32; pub const R_CORE: u8 = 64; pub const R_MET: u8 = 128;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Relation {
    pub other: Vid, pub affinity: i8, pub trust: u8, pub fear: u8, pub debt: i16, pub flags: u8,
    /// What they are to each other, as a word list key: "spouse", "sister".
    pub tie: Sym,
    /// Value lost to them, for the gift that buys forgiveness.
    pub loss: u16,
    pub confront_day: u32,
    /// The player has owned up to what they did to this one: where forgiveness starts.
    pub owned: bool,
}

pub const B_DISSENT: u8 = 1; pub const B_SEEN: u8 = 2; pub const B_ACTED: u8 = 4;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Belief {
    pub claim: u16, pub conf: u8,
    /// Who they have it from.
    pub src: Vid,
    pub since: u32,
    /// The two most recent tellers and how often each told it in the current 24 h window.
    pub heard: [(Vid, u8); 2], pub heard_tick: u32,
    pub told: u8, pub flags: u8,
}
impl Belief { pub fn held(&self) -> bool { self.conf >= 30 } pub fn conviction(&self) -> bool { self.conf >= 70 } }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Activity { #[default] Idle, Sleep, Eat, Work, Haul, Gather, Socialize, Worship, Trade, Wander, Flee, Hide, Mourn, Confront, Follow, Secret, Watch, /** sent somewhere on a job: `errand` says where and how */ Errand }
impl Activity { pub fn can_talk(self) -> bool { matches!(self, Activity::Socialize | Activity::Gather | Activity::Work | Activity::Trade | Activity::Wander | Activity::Idle | Activity::Haul | Activity::Worship) } }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum MoodKind { Afraid, Grieving, Angry, Awed, Joyful, #[default] Content, Uneasy, Low, Miserable }
impl MoodKind {
    pub fn word(self) -> &'static str { match self { MoodKind::Afraid => "afraid", MoodKind::Grieving => "grieving", MoodKind::Angry => "angry", MoodKind::Awed => "awed", MoodKind::Joyful => "joyful", MoodKind::Content => "content", MoodKind::Uneasy => "uneasy", MoodKind::Low => "low", MoodKind::Miserable => "miserable" } }
    pub fn face(self) -> Mood { match self { MoodKind::Afraid => Mood::Fear, MoodKind::Grieving | MoodKind::Low | MoodKind::Miserable => Mood::Sorrow, MoodKind::Angry => Mood::Anger, MoodKind::Awed => Mood::Awe, MoodKind::Joyful => Mood::Joy, MoodKind::Content => Mood::Content, MoodKind::Uneasy => Mood::Curiosity } }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Good { #[default] None, Grain, Bread, Meat, Logs, Wool, Tool, Remedy, Food }
pub const GOODS: usize = 9;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Ledger { pub stock: [u32; GOODS], pub day: u32, pub lean: bool }
impl Ledger {
    /// Stock is kept in tenths.
    pub fn food(&self) -> u32 { (self.stock[Good::Bread as usize] + self.stock[Good::Meat as usize] + self.stock[Good::Food as usize]) / 10 }
    pub fn take_food(&mut self) -> bool {
        for g in [Good::Bread, Good::Meat, Good::Food] { let s = &mut self.stock[g as usize]; if *s >= 10 { *s -= 10; return true; } }
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum FactionKind { #[default] Clan, Religion, Feud, Doubters }
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Faction {
    pub kind: FactionKind, pub name: String, pub tenets: ArrayVec<u16, 4>, pub founder: Vid,
    /// Feud: the two clans. Others: unused.
    pub sides: (u8, u8),
    pub shrine: BlockPos, pub rite: Rite, pub fervor: u8, pub born: u32, pub low_days: u8,
    /// Feud: -20 slight, -40 cold, -60 open.
    pub heat: i8,
    pub alive: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Rite { #[default] None, Vigil, Tending, Feeding, Procession, Tribute }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum Stage { #[default] None, Rumor, Custom, Dogma }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct ClaimStat { pub holders: u8, pub strong: u8, pub convinced: u8, pub stage: Stage, pub dogma_days: u8, pub fade_days: u8, pub told_stage: Stage, pub told_holders: u8, /** tick a villager last said it aloud in passing */ pub barked: u32 }

/// Something that really happened or is really going on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Fact { pub claim: Claim, pub tick: u32, /** who keeps doing it in secret */ pub by: Vid, pub ongoing: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct GossipRec { pub tick: u32, pub from: Vid, pub to: Vid, pub claim: u16, pub delta: i8 }
pub const GOSSIP_RING: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Request { pub thing: Thing, pub qty: u8, pub expires: u32, pub asked: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PromiseKind { #[default] Word, Bring, Spare, Guard }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Promise { pub kind: PromiseKind, pub what: Term, pub due: u32, pub made: u32 }

/// What the villager last asked, so a bare "yes" means something.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Pending { #[default] None, Request, Trade, Claim(u16), /** asked to borrow the famous thing */ Lend }

/// How someone carries a death.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum GriefForm { #[default] None, Silence, Drink, Prayer, Revenge, Forgiveness, Work }
impl GriefForm { pub fn key(self) -> &'static str { match self { GriefForm::None => "", GriefForm::Silence => "silence", GriefForm::Drink => "drink", GriefForm::Prayer => "prayer", GriefForm::Revenge => "revenge", GriefForm::Forgiveness => "forgiveness", GriefForm::Work => "work" } } }

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Convo {
    /// (from the player, text), newest last, at most 6.
    pub lines: Vec<(bool, String)>,
    pub last_ref: Term, pub last_claim: u16, pub last_delta: i8, pub pending: Pending,
    pub last_tick: u32, pub said: u16, pub greeted_day: u32, pub sorry_tick: u32, pub thanks_tick: u32, pub praise_tick: u32,
    pub ai_until: u32, pub readout: String,
}

pub const S_PLAYER_KNOWS: u8 = 1; pub const S_PUBLIC: u8 = 2; pub const S_CONFESSED: u8 = 4; pub const S_VICTIM_KNOWS: u8 = 8; pub const S_NOTICED: u8 = 16;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Villager {
    pub id: EntityId, pub key: Sym, pub name: String, pub first: String, pub clan_name: String, pub age: u8,
    pub job: Sym, pub voice: Sym, pub look: Appearance, pub home: BlockPos, pub work: BlockPos, pub bio: String, pub secret_text: String,
    pub traits: [u8; 6],
    /// 0..=25_600, 256 per point.
    pub needs: [u16; 6],
    pub mood: MoodKind, pub mood_val: i8, pub low_days: u8, pub mood_day: u32,
    pub mem: ArrayVec<Memory, 24>, pub rel: ArrayVec<Relation, 16>, pub beliefs: ArrayVec<Belief, 12>,
    /// Indexes into `MindState::factions`, 255 = none.
    pub clan: u8, pub faith: u8,
    pub stock: [u8; 4],
    /// How good they are at their job, 0..=100. Newcomers to a dead person's work start low.
    #[serde(default = "full")] pub skill: u8,
    pub activity: Activity, pub act_until: u32, pub goal_tick: u32, pub goal: GoalKind, pub goal_at: BlockPos, pub goal_target: EntityId,
    /// Long walks are done in legs: where the journey ends and what to do there.
    pub journey: (BlockPos, GoalKind),
    /// Where they were when last seen to make headway, and when; someone stuck is sent round by the square.
    pub headway: (BlockPos, u32), pub detour_until: u32,
    pub pos: BlockPos, pub loaded: bool, pub near_player: bool,
    pub last_think: u32, pub talk_cd: u32, pub bark_cd: u32, pub last_partner: Vid,
    /// Lines said lately: (hash, tick). Nothing in here is said again within a day.
    pub said: ArrayVec<(u32, u32), 32>,
    /// Lines since their verbal tic last showed.
    pub tic_gap: u8,
    /// Claim they are burning to pass on.
    pub eager: u16,
    pub follow_until: u32, pub request: Option<Request>, pub promise: Option<Promise>, pub request_day: u32,
    pub secret_state: u8, pub secret_day: u32, pub secret_days: u16,
    /// Watching for a thief at this hour window.
    pub watch: Vid,
    pub sick_until: u32, pub tried_day: u32, pub confess_day: u32, pub threat_until: u32,
    /// Where an errand takes them and what they do there; valid while `act_until` is ahead.
    pub errand: (BlockPos, GoalKind),
    /// Index into the personas content (their own, or a template for invented people); u16::MAX = none.
    pub persona: u16,
    /// The other party of their secret, when it has one.
    pub victim: Sym,
    pub dead: bool,
    pub convo: Convo,
    /// How they grieve, for whom, since which day.
    pub grief: (GriefForm, Vid, u32),
    /// How far short of the job they fall, in percent of its output: 0 for someone who has always done it.
    pub green: u8,
    /// Took up a dead person's work without wanting it; what they did before.
    pub unwilling: bool, pub old_job: Sym,
    /// What came to them from the dead: whose trade, and the stock on the shelf.
    pub legacy: (Sym, [u8; 4]),
    /// Who else is in on their secret (bit per villager).
    pub secret_known: u64,
    /// What they watched the player do while young: kills, kindnesses, makings, harms.
    pub shaped: [u8; 4], pub growing: bool,
    /// Put out of the village by a trial.
    pub outcast: bool,
}

impl Villager {
    pub fn need(&self, i: usize) -> u8 { (self.needs[i] >> 8).min(100) as u8 }
    pub fn add_need(&mut self, i: usize, d: i32) { self.needs[i] = (self.needs[i] as i32 + d * 256).clamp(0, 25_600) as u16; }
    pub fn rel(&self, other: Vid) -> Option<&Relation> { self.rel.iter().find(|r| r.other == other) }
    pub fn belief(&self, claim: u16) -> Option<&Belief> { self.beliefs.iter().find(|b| b.claim == claim) }
    pub fn conf(&self, claim: u16) -> u8 { self.belief(claim).map(|b| b.conf).unwrap_or(0) }
    pub fn is_child(&self) -> bool { self.age < 14 }
    pub fn grudge(&self, other: Vid) -> bool { self.rel(other).is_some_and(|r| r.flags & R_GRUDGE != 0) }
    pub fn affinity(&self, other: Vid) -> i8 { self.rel(other).map(|r| r.affinity).unwrap_or(0) }
}

/// What the village knows of you.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct PlayerRec {
    pub epithet: String, pub epithet_rank: u8, pub words: u32, pub claims: u32, pub lies: u16,
    pub felled: u32, pub dug: u32, pub placed: u32, pub top_placed: Sym, pub kills: ArrayVec<(Sym, u16), 8>, pub hits: u16, pub gifts: u16, pub deaths: u16, pub made: u16, pub casts: u16, pub trades: u16,
    pub planted: u32, pub wear_day: u32,
    pub last_made: String, pub outcast: bool, pub first_subject: Term, pub bell_tick: u32, pub bells: u16, pub idle_poked: bool, pub copied_block: bool, pub pos: BlockPos, pub seen: bool,
}

/// A thing the player named into being.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Coined { pub key: Sym, pub name: String }

fn full() -> u8 { 100 }
