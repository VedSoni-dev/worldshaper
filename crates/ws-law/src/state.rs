//! Saved state of the divergence system. Only `Vec`, `BTreeMap` and plain values: the bytes must be identical across runs.
use crate::{ledger::Ledger, sig::Signature, whisper::WhisperState};
use serde::{Deserialize, Serialize};
use ws_types::*;

/// One divergence minute in clock units: 1200 ticks at 100 % change speed.
pub const DC_MIN: u64 = 120_000;
/// The law step runs every 200 clock ticks (10 s at Normal).
pub const DC_STEP: u64 = 20_000;
pub const DC_SEC: u64 = 2_000;
/// Minute at which slot k (1-based) opens, then +20 each.
pub const SLOT_MIN: [u64; 24] = [10, 20, 31, 43, 56, 70, 85, 101, 117, 134, 151, 168, 186, 204, 222, 241, 259, 278, 296, 314, 332, 350, 368, 387];
pub const THETA: [u32; 3] = [1000, 2500, 6000];
pub const TIER_WEIGHT: [u16; 3] = [1, 3, 8];
/// Slot number at which a tier may first be enacted.
pub const TIER_UNLOCK: [u16; 3] = [1, 3, 8];
pub const RECORD_CAP: usize = 96;
pub const QUEUE_CAP: usize = 8;
pub const LOCK_CAP: usize = 12;
pub const GROUP_CAP: usize = 6;
pub const FAMILY_CAP: usize = 3;
pub const RULE_CAP: usize = 256;
pub const LOOMING_CAP: usize = 3;
pub const STIRRING_CAP: usize = 6;
pub const CUSTOM_CAP: usize = 64;
pub const SEAL_CAP: usize = 64;
pub const MINUTE_CAP: u32 = 300;
/// Before the first law the world is impressionable: deeds count this much and the minute cap is wider.
pub const FIRST_BOOST: u64 = 400;
pub const FIRST_MINUTE_CAP: u32 = 500;
pub const START_STRENGTH: u8 = 60;
pub const FAINT_STRENGTH: u8 = 45;
/// Ids of omen pseudo-laws handed to the rule engine start here.
pub const OMEN_ID_BASE: u32 = 0x4000_0000;

pub fn active_cap(wild: u8) -> usize { [16, 24, 32, 40][(wild.clamp(1, 4) - 1) as usize] }
pub fn max_tier(wild: u8) -> Tier { if wild <= 1 { Tier::Major } else { Tier::Epochal } }
pub fn wild_of(pct: u16) -> u8 { if pct < 60 { 1 } else if pct < 140 { 2 } else if pct < 200 { 3 } else { 4 } }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Who { #[default] You, Folk }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Stage { #[default] Dormant, Stirring, Looming, Ready, Proposed }
impl Stage { pub fn shows_omen(self) -> bool { matches!(self, Stage::Looming | Stage::Ready | Stage::Proposed) } }

/// `Contrib::sub`: 0..=7 neglect subject, or one of these.
pub const SUB_NONE: u8 = 255;
pub const SUB_BELIEF: u8 = 100;
pub const SUB_CHAIN: u8 = 101;
pub const NEGLECT: [&str; 8] = ["folk", "crops", "tamed", "home", "night", "far", "creation", "wild"];
/// Divergence-minutes a subject may be left alone before it counts as neglected, and points per minute after that.
pub const NEGLECT_GRACE: [u64; 8] = [5, 8, 10, 20, 0, 60, 15, 30];
pub const NEGLECT_RATE: [u32; 8] = [150, 150, 120, 150, 900, 60, 120, 100];
/// Omens showing at once: still forming, and in all (forming plus waiting for a slot).
pub const OMEN_CAP: usize = 6;
/// After the first three laws, one slot in four is kept for the best proposal from outside.
pub const LANE_AFTER: u16 = 3;
pub const LANE_EVERY: u8 = 3;
pub const NOTE_CAP: usize = 6;
pub const PAGE_LEN: usize = 480;

/// One line of a cause: who did what to what, how often, and how much it weighed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Contrib { pub who: Who, pub verb: Verb, pub what: Thing, pub sub: u8, pub pts: u32, /** units; ticks for neglect and chains; believers for beliefs */ pub count: u32 }

/// Words for the bound thing: name, plural, and the unit that deeds count ("paleleaf", "paleleaf trees", "paleleaf log", "paleleaf logs").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Names { pub s: String, pub ss: String, pub u: String, pub uu: String, /** what the villagers say, for laws that come from a belief */ pub q: String }

/// A law that may be forming for one (template, bound thing).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub tpl: Sym, pub bind: Thing, pub names: Names, pub pts: u32, pub stage: Stage, pub stage_tick: u64, pub first_tick: u64, pub fed_dc: u64,
    pub contrib: ArrayVec<Contrib, 4>, pub other_pts: u32, pub win_tick: u64, pub win_pts: u32, pub blocked_dc: u64, pub reverts: u8,
    pub sx: i64, pub sy: i64, pub sz: i64, pub sw: u64, pub omen_entry: Option<EntryId>, pub serial: u32, pub forced: bool, pub held: Option<LawId>,
    pub parent: Option<LawId>, pub witness: EntityId, pub murmur_due: bool, pub quote: String, pub of: (u8, u8),
    /// This record is an existing law growing into its `next`: it shows its omen for a minute, then replaces the law without a slot.
    pub escalating: bool,
    /// Two laws that touch the same thing are producing a consequence: this record is it, fed while both hold.
    pub weave: Option<(LawId, LawId)>,
    /// When its omen first showed (0 = never).
    pub omen_tick: u64,
}
impl Record {
    pub fn centroid(&self, fallback: BlockPos) -> BlockPos {
        if self.sw == 0 { return fallback; }
        let w = self.sw as i64;
        BlockPos::new((self.sx / w) as i32, (self.sy / w) as i32, (self.sz / w) as i32)
    }
}

/// What ws-law knows about a law beyond the shared `Law` record. Same order as `LawState::laws`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LawMeta {
    pub id: LawId, pub tpl: Sym, pub bind: Thing, pub names: Names, pub tier: Tier, pub group: LawGroup, pub aspect: Sym, pub parent: Option<LawId>, pub depth: u8,
    /// Strength the rule engine last saw; the version only moves when it drifts by 5.
    pub applied: u8, pub acc: u32, pub fed_dc: u64, pub ebb_dc: u64, pub born_dc: u64, pub win_tick: u64, pub win_pts: u32, pub reverts: u8, pub sealed: bool,
    /// Frozen at enactment.
    pub cause: ArrayVec<Contrib, 4>, pub shares: ArrayVec<u8, 4>,
    /// Keeps counting after enactment (used when the law grows into its `next`).
    pub contrib: ArrayVec<Contrib, 4>,
    pub first_tick: u64, pub enact_tick: u64, pub fade_tick: Option<u64>, pub slot: bool, pub omen_entry: Option<EntryId>, pub quote: String, pub of: (u8, u8),
    /// Templates this law grew out of. Deeds that fed those now feed this law instead of starting the old stage again.
    pub stages: ArrayVec<Sym, 4>,
    /// It was about nothing the player did on purpose when it came (attend.rs).
    pub faint: bool,
    /// The second law a consequence stands on (the first is `parent`).
    pub parent2: Option<LawId>,
    pub omen_tick: u64,
    /// The law's page in the book: what it said when it became law, and what has happened to it since (newest last).
    pub base: String, pub notes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum How { #[default] Slot, Turning, Forced, Escalation, Queue, Weave }

/// A proposal this crate sent as `Op::ProposeLaw` and expects back through `enact` in the same tick.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Approved { pub key: Sym, pub tpl: Sym, pub bind: Thing, pub supersede: ArrayVec<LawId, 4>, pub retire: Option<LawId>, pub slot: bool, pub how: How, pub tick: u64, pub from: Option<LawId>, pub tier: Tier, pub group: LawGroup, pub aspect: Sym }

/// A law proposed by mind, magic or the Director that is waiting for a slot.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Queued { pub law: Law, pub tick: u64, pub tries: u8 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Notice { Toast { title: String, text: String, icon: Sym }, Fx { at: BlockPos, fx: Sym, sound: Sym, color: u32 }, Ripple { at: BlockPos, color: u32 }, Changed { law: LawId, status: LawStatus } }

/// The pacing governor: one shared counter for every lasting law, whoever proposed it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gov {
    pub used: u16, pub skipped: u16, pub seen: u16, pub bonus: u16, pub last_enact_dc: u64, pub open_since_dc: u64, pub was_open: bool,
    pub g_fb: u8, pub last_bonus_dc: u64, pub hold: bool, pub first_law_tick: Option<u64>, pub forming_shown: bool, pub last_escalation_dc: u64, pub d_now: u16, pub retry_dc: u64,
    /// Slot laws from the player's own deeds since the last one from outside (Director, magic, a village custom).
    pub since_outside: u8, pub last_weave_dc: u64, /** the last lasting law made by magic */ pub last_bend_dc: u64,
}
impl Default for Gov {
    fn default() -> Self { Gov { used: 0, skipped: 0, seen: 0, bonus: 0, last_enact_dc: 0, open_since_dc: 0, was_open: false, g_fb: 100, last_bonus_dc: 0, hold: false, first_law_tick: None, forming_shown: false, last_escalation_dc: 0, d_now: 0, retry_dc: 0, since_outside: 0, last_weave_dc: 0, last_bend_dc: 0 } }
}

/// Everything saved besides `laws` and `history`.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Core {
    pub dc: u64, pub next_law: u32, pub next_entry: u32, pub next_serial: u32, pub version: u32,
    pub speed: u16, pub wild_pct: u16, pub day_ticks: u64, pub classic: bool,
    pub meta: Vec<LawMeta>, pub ledger: Ledger, pub records: Vec<Record>, pub queue: Vec<Queued>, pub approved: Vec<Approved>, pub notices: Vec<Notice>,
    pub gov: Gov, pub whisper: WhisperState, pub sig0: Signature, pub sig0_done: bool, pub dlog: Vec<(u32, u16)>,
    pub custom: Vec<LawTemplate>, pub sealed: Vec<(Sym, Thing)>,
    /// Blocks placed minus blocks removed, per block key and 128 m region, in first-seen order. Slot 0 collects everything past the cap.
    /// Where a world was changed is part of what it has become: two builders in different valleys do not have the same world.
    pub terrain: Vec<(Sym, RegionId, i32)>,
}
