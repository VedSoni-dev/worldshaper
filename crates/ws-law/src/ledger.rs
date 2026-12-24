//! The deed ledger: what was done, by whom, to what, how recently. Aggregated cells, never a per-deed log.
use crate::state::Who;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_types::*;

pub const CELL_CAP: usize = 512;
pub const REGIONAL_CAP: usize = 1024;
pub const NAMED_CAP: usize = 64;
pub const BELIEF_CAP: usize = 64;
pub const BASELINE_CAP: usize = 64;
pub const VISIT_CAP: usize = 256;
pub const VERBS: usize = 32;

/// `total` never decays; `recent_q8` halves every 5 divergence-minutes.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell { pub total: u32, pub recent_q8: u32, pub first_tick: u64, pub last_tick: u64 }
impl Cell { pub fn recent(&self) -> u32 { self.recent_q8 >> 8 } }

/// Something that changes when it is left alone. Times are on the divergence clock.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neg { pub exists: bool, pub since_dc: u64, pub touch_dc: u64 }

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Belief { pub pred: Sym, pub subject: Sym, pub rest: Sym, pub holders: u8, pub of: u8, pub text: String, pub first_tick: u64, pub yours: bool }
impl Belief { pub fn adoption(&self) -> u32 { if self.of == 0 { 0 } else { (self.holders as u32 * 100 / self.of as u32).min(100) } } }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    pub cells: BTreeMap<(Who, Verb, Thing), Cell>,
    /// Your deeds only, per 128 m region.
    pub regional: BTreeMap<(RegionId, Verb, Sym), Cell>,
    pub verb_total: [u32; VERBS],
    /// folk, crops, tamed, home, night, far.
    pub neglect: [Neg; 6],
    /// (6 = creation, 7 = wild species, key).
    pub named: BTreeMap<(u8, Sym), Neg>,
    pub beliefs: BTreeMap<Sym, Belief>,
    /// Population of a species the first time one was killed.
    pub baseline: BTreeMap<Sym, u32>,
    pub visits: BTreeMap<RegionId, u64>,
    pub bed: Option<BlockPos>, pub region: Option<RegionId>,
    /// Every point ever credited. The Director reads the difference between two looks.
    pub magnitude: u64,
    pub walked: u32, pub idle_seen: u32, pub idle_ticks: u32, pub folk_near: u8, pub night_out: u32, pub night_of: u64, pub was_night: bool,
    /// Where the player's time goes (attend.rs).
    pub attention: crate::attend::Attention,
    /// Logs broken by hand that a later `TreeFelled` must not count again.
    pub fell_credit: BTreeMap<(Who, Sym), u32>,
}

impl Ledger {
    /// Returns how many of these units are among the first three ever (they count double).
    pub fn add(&mut self, who: Who, verb: Verb, what: Thing, n: u32, pos: BlockPos, tick: u64) -> u32 {
        let key = (who, verb, what);
        if !self.cells.contains_key(&key) && self.cells.len() >= CELL_CAP { evict(&mut self.cells); }
        let c = self.cells.entry(key).or_insert(Cell { first_tick: tick, ..Cell::default() });
        let novel = 3u32.saturating_sub(c.total).min(n);
        bump(c, n, tick);
        if who == Who::You {
            let i = verb as usize; if i < VERBS { self.verb_total[i] = self.verb_total[i].saturating_add(n); }
            let rk = (RegionId::of(pos), verb, what.key);
            if !self.regional.contains_key(&rk) && self.regional.len() >= REGIONAL_CAP { evict(&mut self.regional); }
            bump(self.regional.entry(rk).or_insert(Cell { first_tick: tick, ..Cell::default() }), n, tick);
        }
        novel
    }
    /// Every law step: half-life of five divergence-minutes.
    pub fn decay(&mut self) {
        for c in self.cells.values_mut() { c.recent_q8 = (c.recent_q8 as u64 * 977 / 1000) as u32; }
        for c in self.regional.values_mut() { c.recent_q8 = (c.recent_q8 as u64 * 977 / 1000) as u32; }
        self.attention.decay();
    }
    pub fn cell(&self, who: Who, verb: Verb, what: Thing) -> Cell { self.cells.get(&(who, verb, what)).copied().unwrap_or_default() }
    /// Recent units of one deed on one thing: yours in full, the villagers' at a quarter.
    pub fn recent(&self, verb: Verb, what: Thing) -> u32 { self.cell(Who::You, verb, what).recent() + self.cell(Who::Folk, verb, what).recent() / 4 }
    /// All of one actor's cells for a verb, in key order.
    pub fn of_verb(&self, who: Who, verb: Verb) -> impl Iterator<Item = (Thing, &Cell)> + '_ {
        self.cells.range((who, verb, Thing::default())..).take_while(move |(k, _)| k.0 == who && k.1 == verb).map(|(k, c)| (k.2, c))
    }
    pub fn touch(&mut self, subject: usize, dc: u64) { if let Some(n) = self.neglect.get_mut(subject) { if !n.exists { n.exists = true; n.since_dc = dc; } n.touch_dc = dc; } }
    pub fn touch_named(&mut self, kind: u8, key: Sym, dc: u64) {
        if key.is_none() { return; }
        if !self.named.contains_key(&(kind, key)) && self.named.len() >= NAMED_CAP {
            let Some(old) = self.named.iter().min_by_key(|(_, n)| n.touch_dc).map(|(k, _)| *k) else { return };
            self.named.remove(&old);
        }
        let n = self.named.entry((kind, key)).or_insert(Neg { exists: true, since_dc: dc, touch_dc: dc });
        n.touch_dc = dc;
    }
    /// Clamp an untrusted ledger to its caps.
    pub fn sanitize(&mut self) {
        while self.cells.len() > CELL_CAP { self.cells.pop_last(); }
        while self.regional.len() > REGIONAL_CAP { self.regional.pop_last(); }
        while self.named.len() > NAMED_CAP { self.named.pop_last(); }
        while self.beliefs.len() > BELIEF_CAP { self.beliefs.pop_last(); }
        while self.baseline.len() > BASELINE_CAP { self.baseline.pop_last(); }
        while self.visits.len() > VISIT_CAP { self.visits.pop_last(); }
        while self.fell_credit.len() > 16 { self.fell_credit.pop_last(); }
        self.named.retain(|k, _| k.0 == 6 || k.0 == 7);
        for b in self.beliefs.values_mut() { b.text = ws_types::text::clean(&b.text, limits::SAY_LEN); b.holders = b.holders.min(b.of); }
    }
}
fn bump(c: &mut Cell, n: u32, tick: u64) { c.total = c.total.saturating_add(n); c.recent_q8 = c.recent_q8.saturating_add(n.saturating_mul(256)); c.last_tick = tick; }
fn evict<K: Ord + Copy>(m: &mut BTreeMap<K, Cell>) {
    if let Some(k) = m.iter().min_by_key(|(_, c)| (c.recent_q8, c.last_tick)).map(|(k, _)| *k) { m.remove(&k); }
}

/// The parts of a belief topic as ws-mind names them: "is_god:moon", "not_is_friend:wolf", "stole:jun.dov", "is_forbidden:founders_oak.cut".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Topic { /** with its "not_" when denied */ pub pred: Sym, pub subject: Sym, /** everything after the colon; equals `subject` for one-term claims */ pub rest: Sym }
pub fn is_pred(x: &str) -> bool { let x = x.strip_prefix("not_").unwrap_or(x); x.starts_with("is_") || matches!(x, "causes" | "stole" | "killed" | "lied" | "helped" | "owns" | "loves") }
/// Also accepts the subject first ("moon:is_god") and a bare predicate or subject.
pub fn split_topic(topic: Sym) -> Topic {
    let s = topic.as_str();
    let Some((a, b)) = s.split_once(':') else { return if is_pred(s) { Topic { pred: topic, subject: Sym::NONE, rest: Sym::NONE } } else { Topic { pred: Sym::NONE, subject: topic, rest: topic } } };
    let (pred, rest) = if is_pred(a) || !is_pred(b) { (a, b) } else { (b, a) };
    Topic { pred: Sym::new(pred), subject: Sym::new(rest.split('.').next().unwrap_or(rest)), rest: Sym::new(rest) }
}
