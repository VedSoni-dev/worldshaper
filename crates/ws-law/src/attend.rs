//! What you spend your time on. Everybody walks, finds places, stands about and leaves things alone; that is the background of every
//! life and makes the same laws for everyone. What fills the rest of the hours is yours, and it is what the world should answer.
//! Measured in seconds of attention, not in points or units, so an hour of laying bricks weighs the same as an hour of casting.
use crate::{ledger::VERBS, state::{Who, *}, LawState};
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Seconds (q8, half-life 30 divergence-minutes) spent at each verb, in all, and at nothing in particular.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attention { pub at: [u32; VERBS], pub last: [u64; VERBS], pub all: u32, pub idle: u32, /** seconds of standing about, by choice or for want of one */ pub still: u32, /** when something was last said, and what `last` was before that */ pub said: (u64, u64) }

/// How many seconds one deed keeps somebody occupied. 0 = background: it takes no attention.
fn holds(v: Verb) -> u64 {
    use Verb::*;
    match v { Walk | Swim | Discover | Idle | Eat | Die | Sleep | Light | Neglect => 0, Dig | Place | Fell | Break | Harvest => 6, Talk => 5, Plant | Craft | Cast | Miscast | Burn => 12, Claim | Worship => 12, Hurt | Trade | Give | Feed | Fuse | Describe => 20, Kill | Tame | Build => 45, Steal => 90 }
}
pub fn background(v: Verb) -> bool { holds(v) == 0 }

/// Weight under which a law is about nothing the player chose to do.
pub const FAINT: u32 = 50;
/// Background laws among the slot laws: at most one in this many, unless the background is who the player is.
const ONE_IN: u32 = 4;

impl Attention {
    pub fn note(&mut self, v: Verb, tick: u64) { if v == Verb::Talk && self.said.0 != tick { self.said = (tick, self.last[Verb::Talk as usize]); } if let Some(l) = self.last.get_mut(v as usize) && (!background(v) || v == Verb::Idle) { *l = tick.max(1); } }
    /// What was just said turned out to be a sermon, a claim or an offer: that is what it counts as.
    pub fn unsay(&mut self, tick: u64) { if self.said.0 != 0 && tick <= self.said.0 + 3 { self.last[Verb::Talk as usize] = self.said.1; self.said.0 = 0; } }
    /// Once a second.
    pub fn second(&mut self, tick: u64) {
        let mut any = false;
        for &v in Verb::ALL { let (h, i) = (holds(v), v as usize); if h > 0 && i < VERBS && self.last[i] != 0 && tick.saturating_sub(self.last[i]) < h * 20 { self.at[i] = self.at[i].saturating_add(256); any = true; } }
        let i = Verb::Idle as usize; if self.last[i] != 0 && tick.saturating_sub(self.last[i]) < 600 { self.still = self.still.saturating_add(256); }
        self.all = self.all.saturating_add(256); if !any { self.idle = self.idle.saturating_add(256); }
    }
    pub fn decay(&mut self) { for x in self.at.iter_mut().chain([&mut self.all, &mut self.idle, &mut self.still]) { *x = (*x as u64 * 9962 / 10_000) as u32; } }
    /// Three quarters of the time goes to nothing in particular: a wanderer, a hermit, somebody asleep.
    pub fn wanders(&self) -> bool { self.all as u64 * 3 <= self.idle as u64 * 4 }
    /// Weight of the background: faint for the busy, the whole person for a true wanderer, and in between for somebody who mostly
    /// walks but does have a trade (a thief between houses, a fisher along the shore).
    fn drift(&self) -> u32 { if !self.wanders() { 20 } else if self.at.iter().copied().max().unwrap_or(0) as u64 * 20 >= self.all as u64 { 100 } else { 240 } }
    /// 50..=300 for something done on purpose, by its share of the busiest; the background is faint unless it is the whole person.
    pub fn weight(&self, v: Verb) -> u32 {
        // Half a life spent sitting still is a way to live, whatever else is done in the other half.
        if matches!(v, Verb::Idle | Verb::Sleep) && self.wanders() { return self.drift().max((50 + 400 * self.still as u64 / self.all.max(1) as u64).min(300) as u32); }
        if background(v) { return self.drift(); }
        let top = self.at.iter().copied().max().unwrap_or(0); if top < 20 * 256 { return 100; }
        50 + (250 * self.at.get(v as usize).copied().unwrap_or(0) as u64 / top as u64) as u32
    }
}

impl LawState {
    fn line_weight(&self, c: &Contrib, parent: Option<LawId>, depth: u8) -> u32 {
        let a = &self.core.ledger.attention;
        match c.sub {
            SUB_NONE => if c.who == Who::You { a.weight(c.verb) } else { FAINT },
            // Beliefs: yours are your words at work. The rest is the village talking to itself.
            SUB_BELIEF => if c.who == Who::You { a.weight(c.verb) } else { FAINT + 10 },
            // What grows out of a law is as much yours as that law was.
            SUB_CHAIN => match parent.and_then(|p| self.core.meta.iter().find(|m| m.id == p)) { Some(m) if depth < 4 => self.weigh(&m.cause, m.parent, depth + 1), _ => FAINT },
            // Leaving alone what you made yourself is not the same as never having met the village.
            6 => a.weight(Verb::Fuse).max(a.weight(Verb::Describe)) * 2 / 3,
            _ => match a.drift() { 240 => 110, 100 => 55, _ => 15 },
        }
    }
    /// How much a cause is about what this player does, 100 = neither here nor there. The best-fed lines count most.
    pub(crate) fn weigh(&self, cause: &[Contrib], parent: Option<LawId>, depth: u8) -> u32 {
        let (mut sum, mut n) = (0u64, 0u64); for c in cause { let p = c.pts.max(1) as u64; sum += p * self.line_weight(c, parent, depth) as u64; n += p; }
        if n == 0 { 100 } else { (sum / n) as u32 }
    }
    pub(crate) fn weight_of(&self, r: &Record) -> u32 { self.weigh(&r.contrib, r.parent, 0) }
    /// Order among forming laws: how ripe, times how much it is yours, with a grain of chance that comes from when it began.
    pub(crate) fn rank(&self, r: &Record, pct: u32) -> u32 { pct.min(125) * self.weight_of(r) / 10 * (85 + (rng::hash2(r.tpl.stable_hash(), r.first_tick / 200) % 31) as u32) / 100 * 100 / (100 + 60 * self.answered_by(&r.contrib)) }
    /// How many laws in force already answer the same deed: somebody who trades, gives and talks should hear about all three.
    fn answered_by(&self, cause: &[Contrib]) -> u32 {
        let top = |c: &[Contrib]| c.iter().filter(|c| matches!(c.sub, SUB_NONE | SUB_BELIEF) && c.who == Who::You).max_by_key(|c| c.pts).map(|c| c.verb);
        let Some(v) = top(cause) else { return 0 }; self.laws.iter().zip(&self.core.meta).filter(|(l, m)| matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.expires.is_none() && top(&m.cause) == Some(v)).count().min(4) as u32
    }
    /// May another law about nothing in particular come now?
    pub(crate) fn faint_room(&self) -> bool {
        if self.core.ledger.attention.wanders() { return true; }
        let (mut all, mut faint) = (0u32, 0u32); for m in self.core.meta.iter().filter(|m| m.slot && m.tpl.is_some()) { all += 1; faint += m.faint as u32; }
        (faint + 1) * ONE_IN <= all + 1
    }
    /// The Director, magic and the village have the floor: it is their turn, or nothing of the player's own is close.
    pub(crate) fn outside_turn(&self) -> bool {
        if self.core.gov.since_outside as u32 + 1 >= ONE_IN { return true; }
        let g = self.ease(); let cp = &self.rt.cp;
        !self.core.records.iter().any(|r| r.held.is_none() && r.blocked_dc <= self.core.dc && cp.by_key.get(&r.tpl).is_some_and(|t| { let t = &cp.tpl[*t as usize].t; self.tier_open(t.tier) && self.pct(r, t.tier, g) >= 40 }) && self.weight_of(r) >= 100)
    }
    /// Seconds given to each deed done on purpose, most first. For tools and the Director.
    pub fn attention(&self) -> Vec<(Verb, u32)> { let a = &self.core.ledger.attention; let mut v: Vec<(Verb, u32)> = Verb::ALL.iter().filter(|v| (**v as usize) < VERBS).map(|v| (*v, a.at[*v as usize] / 256)).filter(|x| x.1 > 0).collect(); v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v }
}
