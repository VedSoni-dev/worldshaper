//! Beliefs: the claim table, the acceptance formula, evidence, gossip, and how a held belief becomes a custom, a faith or a law.
use crate::{data::*, model::*, voice::*, MindState};
use ws_types::rng::{hash2, hash_str};
use ws_types::*;

/// Why a claim landed the way it did, so the reply can say so.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Why { #[default] Plain, Trust, Memory, Opp, Repeat, Skeptic, NothingLost, Friend, FriendLoss, Victim, True, Sky, Devout, Heard, Sacred, Coined, SelfClaim, Grudge, Liar }

#[derive(Clone, Copy, Debug, Default)]
pub struct Heard { pub delta: i32, pub raw: i32, pub before: u8, pub conf: u8, pub why: Why, pub opp: u16, pub mem: Option<Memory>, pub t: u8, pub p: u8, pub f: u8 }

#[derive(Clone, Copy, Default)]
pub struct HearCtx { /** speaker is the Elder or Keeper addressing a gathering */ pub sermon: bool, /** distant villages: no sight, no crowd */ pub far: bool, /** the thing is in plain view */ pub visible: bool }

pub(crate) fn term_key(t: Term) -> &'static str { match t.kind { TermKind::Player => "you", TermKind::Village => "village", TermKind::None => "", _ => t.key.as_str() } }
fn benign(p: Pred) -> bool { matches!(p, Pred::IsFriend | Pred::IsSafe) }
fn hostile(p: Pred) -> bool { matches!(p, Pred::IsEnemy | Pred::IsDangerous) }
fn blessed(p: Pred) -> bool { matches!(p, Pred::IsGod | Pred::IsSacred | Pred::IsLucky) }
/// Two claims that cannot both be held comfortably.
pub(crate) fn opposes(a: &Claim, b: &Claim) -> bool {
    if a.pred == Pred::Stole && b.pred == Pred::Stole && !a.neg && !b.neg && a.subj != b.subj && a.obj.is_some() && a.obj == b.obj { return true; }
    if a.subj != b.subj { return false; }
    if a.pred == b.pred { return a.neg != b.neg && (a.obj == b.obj || a.obj.is_none() || b.obj.is_none()) && (a.pred != Pred::IsForbidden || a.what == b.what); }
    if a.neg || b.neg { return false; }
    (benign(a.pred) && hostile(b.pred)) || (hostile(a.pred) && benign(b.pred)) || (a.pred == Pred::IsFood && b.pred == Pred::IsPoison) || (a.pred == Pred::IsPoison && b.pred == Pred::IsFood)
        || (blessed(a.pred) && b.pred == Pred::IsCursed) || (a.pred == Pred::IsCursed && blessed(b.pred))
}

impl MindState {
    /// Stable public name of a claim: "is_god:moon", "not_is_friend:wolf", "stole:jun.dov", "is_forbidden:founders_oak.cut".
    pub fn topic_of(c: &Claim) -> Sym {
        let mut s = String::with_capacity(40);
        if c.neg { s.push_str("not_"); }
        s.push_str(c.pred.key()); s.push(':'); s.push_str(term_key(c.subj));
        let second = if c.pred == Pred::IsForbidden { c.what } else if c.obj.is_some() && !(matches!(c.pred, Pred::IsFriend | Pred::IsEnemy) && c.obj.kind == TermKind::Village) { c.obj } else if c.pred == Pred::Stole { c.what } else { Term::NONE };
        if second.is_some() { s.push('.'); s.push_str(term_key(second)); }
        Sym::try_new(&s).unwrap_or_else(|| Sym::new(&format!("{}:h{:x}", c.pred.key(), hash_str(&s) & 0xFFFF_FFFF)))
    }
    /// The inverse of `topic_of` for authored content.
    pub(crate) fn claim_from_topic(&self, topic: &str) -> Option<Claim> {
        let (neg, rest) = match topic.strip_prefix("not_") { Some(r) => (true, r), None => (false, topic) };
        let (pk, terms) = rest.split_once(':')?;
        let pred = Pred::from_key(Sym::try_new(pk)?)?;
        let mut it = terms.split('.');
        let lx = &self.cache.lex;
        let get = |k: &str| -> Term { match k { "you" => Term::YOU, "village" => Term::VILLAGE, "" => Term::NONE, k => Sym::try_new(k).map(|s| lx.by_key(s)).unwrap_or(Term::NONE) } };
        let subj = get(it.next()?); if subj.is_none() { return None; }
        let mut c = Claim { neg, ..Claim::new(subj, pred) };
        if let Some(second) = it.next() {
            let t = get(second);
            if pred == Pred::IsForbidden || (pred == Pred::Stole && !matches!(t.kind, TermKind::Person | TermKind::Player | TermKind::Village)) { c.what = t; } else { c.obj = t; }
        }
        Some(Self::canon(c))
    }
    /// One spelling per meaning, so "wolves are friends" and "wolves are our friends" are the same belief.
    pub(crate) fn canon(mut c: Claim) -> Claim {
        if matches!(c.pred, Pred::IsFriend | Pred::IsEnemy) && c.obj.is_none() && !matches!(c.subj.kind, TermKind::Village) { c.obj = Term::VILLAGE; }
        if !matches!(c.pred, Pred::Stole | Pred::IsForbidden | Pred::Lied) { c.what = Term::NONE; }
        if !matches!(c.pred, Pred::Stole) { c.all = false; }
        c
    }
    /// Intern a claim. NO_CLAIM when the table is full.
    pub(crate) fn claim_id(&mut self, c: Claim, origin: Vid, tick: u32, parent: u16, old: bool) -> u16 {
        let c = Self::canon(c);
        if let Some(i) = self.claims.iter().position(|r| r.claim == c) { return i as u16; }
        if self.claims.len() >= MAX_CLAIMS { return NO_CLAIM; }
        self.claims.push(ClaimRec { claim: c, parent, origin, born: tick, topic: Self::topic_of(&c), old });
        self.stats.push(ClaimStat::default());
        (self.claims.len() - 1) as u16
    }
    pub(crate) fn find_claim(&self, c: &Claim) -> u16 { let c = Self::canon(*c); self.claims.iter().position(|r| r.claim == c).map(|i| i as u16).unwrap_or(NO_CLAIM) }

    // ---------- relations and memories ----------
    pub(crate) fn default_rel(&self, v: Vid, other: Vid) -> Relation {
        if other == PLAYER { return Relation { other, affinity: 0, trust: 40, ..Default::default() }; }
        let respected = self.people.get(other as usize).is_some_and(|o| data().jobs[data().job(o.job) as usize].respected);
        let _ = v;
        Relation { other, affinity: 0, trust: 60 + if respected { 10 } else { 0 }, ..Default::default() }
    }
    pub(crate) fn rel_of(&self, v: Vid, other: Vid) -> Relation { self.people[v as usize].rel(other).copied().unwrap_or_else(|| self.default_rel(v, other)) }
    pub(crate) fn rel_mut(&mut self, v: Vid, other: Vid) -> &mut Relation {
        let def = self.default_rel(v, other);
        let p = &mut self.people[v as usize];
        if let Some(i) = p.rel.iter().position(|r| r.other == other) { return &mut p.rel[i]; }
        if p.rel.is_full() {
            let i = (0..p.rel.len()).filter(|i| p.rel[*i].flags & (R_KIN | R_SPOUSE | R_GRUDGE | R_FRIEND | R_RIVAL) == 0 && p.rel[*i].other != PLAYER).min_by_key(|i| p.rel[*i].affinity.unsigned_abs()).unwrap_or(p.rel.len() - 1);
            p.rel[i] = def; return &mut p.rel[i];
        }
        p.rel.push(def); let n = p.rel.len() - 1; &mut p.rel[n]
    }
    /// Change how `v` feels about `other`, then see whether a grudge starts or ends.
    pub(crate) fn affect(&mut self, v: Vid, other: Vid, aff: i32, trust: i32, fear: i32) {
        if v == other || v >= PLAYER { return; }
        let r = self.rel_mut(v, other);
        r.affinity = (r.affinity as i32 + aff).clamp(-100, 100) as i8; r.trust = (r.trust as i32 + trust).clamp(0, 100) as u8; r.fear = (r.fear as i32 + fear).clamp(0, 100) as u8;
        self.update_grudge(v, other);
    }
    fn update_grudge(&mut self, v: Vid, other: Vid) {
        let target = self.vid_term(other);
        let p = &self.people[v as usize];
        let core = p.mem.iter().any(|m| m.weight >= 80 && m.kind.bad() && m.who == target);
        let kind = p.traits[KIND];
        let Some(r) = p.rel(other).copied() else { return; };
        let had = r.flags & R_GRUDGE != 0; let before = r.flags & R_CORE != 0;
        // Unkind people and people wronged before do not wait for -50.
        let line = if before || kind < 50 { -35 } else { -50 };
        let now = if had { r.affinity <= -20 } else { core && r.affinity <= line };
        let r = self.rel_mut(v, other);
        if core { r.flags |= R_CORE; }
        if now { r.flags |= R_GRUDGE; } else { r.flags &= !R_GRUDGE; }
        if now && !had { self.on_grudge(v, other); }
    }
    /// Kin take half of it on; clans start to pull apart.
    fn on_grudge(&mut self, v: Vid, other: Vid) {
        let aff = self.rel_of(v, other).affinity as i32;
        let kin: ArrayVec<Vid, 8> = self.people[v as usize].rel.iter().filter(|r| r.flags & (R_KIN | R_SPOUSE) != 0 && r.other < PLAYER && r.other != other).map(|r| r.other).collect();
        for k in kin {
            let cur = self.rel_of(k, other).affinity as i32;
            if cur > aff / 2 { let r = self.rel_mut(k, other); r.affinity = (aff / 2) as i8; r.trust = r.trust.saturating_sub(15); }
        }
        if other < PLAYER { self.clan_strain(v, other, -20); }
    }
    pub(crate) fn remember(&mut self, v: Vid, m: Memory) {
        let h = self.hticks.max(1); let now = m.tick;
        let p = &mut self.people[v as usize];
        // The same thing again strengthens the memory instead of filling the head with copies.
        if let Some(old) = p.mem.iter_mut().find(|o| o.kind == m.kind && o.who == m.who && o.what == m.what && o.claim == m.claim && o.text == 0) {
            old.weight = old.weight.max(m.weight).saturating_add(if m.kind.bad() { 5 } else { 2 }).min(100); old.tick = m.tick; old.n = old.n.max(m.n); old.shared = false; old.valence = m.valence; return;
        }
        if !p.mem.is_full() { p.mem.push(m); return; }
        let score = |o: &Memory| -> u32 { if o.weight >= 80 { return u32::MAX; } let age_h = (now.saturating_sub(o.tick) / h).min(720); (o.weight as u32 * 1000) >> (age_h / 72).min(10) };
        let i = (0..p.mem.len()).min_by_key(|i| score(&p.mem[*i])).unwrap_or(0);
        if score(&p.mem[i]) == u32::MAX && m.weight < 80 { return; }
        p.mem[i] = m;
    }

    // ---------- plausibility, fit, trust ----------
    fn has_mem(&self, v: Vid, about: Term, bad: bool) -> Option<Memory> {
        self.people[v as usize].mem.iter().filter(|m| (m.who == about || m.what == about) && m.src == NOBODY && if bad { m.kind.bad() || m.kind == MemKind::SawKill } else { matches!(m.kind, MemKind::Helped | MemKind::Gifted | MemKind::Praised) }).max_by_key(|m| m.weight).copied()
    }
    pub(crate) fn fact_for(&self, c: &Claim) -> bool { self.facts.iter().any(|f| f.claim.subj == c.subj && f.claim.pred == c.pred && f.claim.neg == c.neg && (c.obj.is_none() || f.claim.obj.is_none() || f.claim.obj == c.obj || f.claim.what == c.obj)) }
    /// Someone has been taking from `v` and `v` does not know who.
    pub(crate) fn unsolved_loss(&self, v: Vid) -> bool {
        let key = self.people[v as usize].key;
        self.people.iter().any(|t| self.secret_of(t).is_some_and(|s| s.1 == key && !s.0.knows) && t.secret_state & S_NOTICED != 0 && t.secret_state & S_VICTIM_KNOWS == 0)
            || self.people[v as usize].mem.iter().any(|m| m.kind == MemKind::Robbed && m.who.is_none())
    }
    /// How likely the claim sounds to this listener, 5..=95, with the memory or reason that decided it.
    pub(crate) fn plausibility(&self, v: Vid, c: &Claim, reg: &Registry) -> (i32, Why, Option<Memory>) {
        let lx = &self.cache.lex; let p = &self.people[v as usize];
        let props = lx.props(c.subj, reg);
        let g = |x: Prop| props.get(x) as i32;
        let tag = |t: &str| Sym::try_new(t).is_some_and(|t| lx.has_tag(c.subj, t, reg));
        let aff_to = |t: Term| -> i32 { let o = self.term_vid(t); if o == NOBODY { 0 } else { self.rel_of(v, o).affinity as i32 } };
        let mut why = Why::Plain; let mut mem = None;
        let personal = matches!(c.subj.kind, TermKind::Person | TermKind::Player);
        let mut pl: i32 = match c.pred {
            Pred::IsGod | Pred::IsSacred => {
                if c.subj.kind == TermKind::Player { let miracles = p.mem.iter().filter(|m| m.kind == MemKind::SawMiracle && m.who == Term::YOU).count() as i32; why = Why::SelfClaim; 8 + 22 * miracles + aff_to(c.subj).max(0) / 4 }
                else if c.subj.kind == TermKind::Person { 10 + aff_to(c.subj).max(0) / 4 }
                else if c.subj.kind == TermKind::Coined { why = Why::Coined; 30 }
                else { 20 + g(Prop::Glow) / 2 + g(Prop::Size) / 4 + g(Prop::Sacred) / 4 + g(Prop::Magic) / 4 + if tag("sky") || tag("ancient") { 20 } else { 0 } }
            }
            Pred::IsCursed | Pred::IsLucky => {
                let bad = c.pred == Pred::IsCursed;
                let m = self.has_mem(v, c.subj, bad); if m.is_some() { mem = m; }
                50 + if m.is_some() { 20 } else { 0 } + if bad { g(Prop::Dread) / 4 } else { g(Prop::Charm) / 4 } - if c.subj.kind == TermKind::Coined { why = Why::Coined; 15 } else { 0 }
            }
            Pred::IsFriend | Pred::IsSafe => {
                if personal { 50 + aff_to(c.subj) / 2 } else {
                    let harmed = self.has_mem(v, c.subj, true); let helped = self.has_mem(v, c.subj, false);
                    if harmed.is_some() { mem = harmed; why = Why::Memory; }
                    70 - g(Prop::Aggressive) / 2 - g(Prop::Dread) / 4 - if harmed.is_some() { 30 } else { 0 } + if helped.is_some() { 20 } else { 0 } - if c.subj.kind == TermKind::Coined { why = Why::Coined; 30 } else { 0 }
                }
            }
            Pred::IsEnemy | Pred::IsDangerous => {
                if personal { 50 - aff_to(c.subj) / 2 } else {
                    let harmed = self.has_mem(v, c.subj, true);
                    if harmed.is_some() { mem = harmed; }
                    30 + g(Prop::Aggressive) / 2 + g(Prop::Dread) / 4 + if harmed.is_some() { 30 } else { 0 }
                }
            }
            Pred::IsFood => 30 + g(Prop::Edible) / 2 - g(Prop::Toxic) / 4 - if c.subj.kind == TermKind::Coined { why = Why::Coined; 10 } else { 0 },
            Pred::IsPoison => 30 + g(Prop::Toxic) / 2,
            Pred::IsValuable => 30 + g(Prop::Value) / 2 + g(Prop::Glow) / 8,
            Pred::Stole | Pred::Killed | Pred::Lied => {
                let me = Term::person(p.key);
                if c.subj == Term::YOU { why = Why::True; 90 }
                else if !personal { let harmed = self.has_mem(v, c.subj, true); if harmed.is_some() { mem = harmed; } 30 + g(Prop::Aggressive) / 2 + if harmed.is_some() { 30 } else { 0 } }
                else if self.fact_for(c) { why = Why::True; if c.obj == me && self.unsolved_loss(v) { why = Why::Victim; } 90 }
                else if c.obj == me && c.pred == Pred::Stole {
                    if self.unsolved_loss(v) { if aff_to(c.subj) >= 50 { why = Why::FriendLoss; 30 } else { why = Why::Victim; 95 } } else { why = Why::NothingLost; 10 }
                } else { let a = aff_to(c.subj); if a >= 40 { why = Why::Friend; } (50 - a / 2).clamp(10, 90) }
            }
            Pred::IsForbidden => {
                let holy = p.beliefs.iter().any(|b| b.held() && self.claims.get(b.claim as usize).is_some_and(|r| r.claim.subj == c.subj && !r.claim.neg && matches!(r.claim.pred, Pred::IsSacred | Pred::IsGod)));
                if holy { why = Why::Sacred; } 50 + if holy { 35 } else { 0 }
            }
            Pred::IsWise => if c.subj.kind == TermKind::Player { why = Why::SelfClaim; 25 + aff_to(c.subj) / 2 } else if personal { 50 + aff_to(c.subj) / 2 } else { 30 },
            _ => if self.fact_for(c) { why = Why::True; 90 } else { 50 },
        };
        if c.neg && !matches!(why, Why::True | Why::Victim) { pl = 100 - pl; if why == Why::Memory { why = Why::Plain; mem = None; } }
        // A private leaning: Tam and the sky.
        if let Some((s, _)) = self.secret_of(p) && s.lean > 0 && s.lean_tag.is_some() && lx.has_tag(c.subj, s.lean_tag, reg) && !c.neg { pl += s.lean as i32; if why == Why::Plain { why = Why::Devout; } }
        (pl.clamp(5, 95), why, mem)
    }
    pub(crate) fn fit(&self, v: Vid, c: &Claim) -> i32 {
        let p = &self.people[v as usize]; let (base, sign, tr) = data().pred(c.pred).fit;
        let mut f = base as i32 + sign as i32 * p.traits[(tr as usize).min(5)] as i32;
        if c.neg && sign != 0 { f = 200 - f; }
        if p.is_child() { f = f * 13 / 10; }
        f.clamp(20, 195)
    }
    pub(crate) fn trust_in(&self, v: Vid, speaker: Vid) -> i32 {
        let r = self.rel_of(v, speaker);
        if r.flags & R_GRUDGE != 0 { return 0; }
        let mut t = r.trust as i32;
        if speaker < PLAYER && self.people[v as usize].rel(speaker).is_none() { t = 60 + r.affinity as i32 / 4 + if data().jobs[data().job(self.people[speaker as usize].job) as usize].respected { 10 } else { 0 }; }
        t.clamp(0, 100)
    }
    fn opposing(&self, v: Vid, c: &Claim) -> (u8, u16) {
        self.people[v as usize].beliefs.iter().filter(|b| self.claims.get(b.claim as usize).is_some_and(|r| opposes(&r.claim, c))).map(|b| (b.conf, b.claim)).max().unwrap_or((0, NO_CLAIM))
    }
    pub(crate) fn population(&self) -> u32 { self.people.iter().filter(|p| !p.dead).count().max(1) as u32 }

    /// A listener hears a claim from a speaker. Applies the acceptance formula of villagers.md section 5 and returns what happened.
    pub(crate) fn hear(&mut self, v: Vid, speaker: Vid, cid: u16, ctx: HearCtx, reg: &Registry) -> Heard {
        let Some(rec) = self.claims.get(cid as usize).copied() else { return Heard::default(); };
        let c = rec.claim; let now = self.now; let day = self.hticks.max(1) * 24;
        // Nobody is talked into believing a charge against themselves. They remember who said it.
        if c.subj == self.vid_term(v) && c.pred.is_charge() && !c.neg {
            if speaker != NOBODY { let r = self.rel_mut(v, speaker); r.trust = r.trust.saturating_sub(8); self.affect(v, speaker, -8, 0, 0); }
            return Heard { why: Why::Friend, ..Default::default() };
        }
        let t = self.trust_in(v, speaker);
        let (p, mut why, mem) = self.plausibility(v, &c, reg);
        let f = self.fit(v, &c);
        let before = self.people[v as usize].conf(cid);
        // R: half for each time this speaker already said it to them in the last day.
        let times = self.people[v as usize].belief(cid).filter(|b| now.saturating_sub(b.heard_tick) < day).map(|b| b.heard.iter().find(|h| h.0 == speaker).map(|h| h.1).unwrap_or(0)).unwrap_or(0).min(6) as i64;
        let c15 = !ctx.far && (ctx.visible || ctx.sermon);
        let holders = self.stats.get(cid as usize).map(|s| s.holders as i64).unwrap_or(0);
        let s1000 = if ctx.far { 1000 } else { (1000 + holders * 1000 / self.population() as i64).min(1500) };
        let mut raw = 40i64 * t as i64 * p as i64 * f as i64 * s1000 * if c15 { 3 } else { 2 };
        raw >>= times;
        let raw = ((raw + 500_000_000) / 1_000_000_000) as i32; // /(100*50*100) /1000 /2, rounded
        let (opp, opp_id) = self.opposing(v, &c);
        // What they saw with their own eyes is not argued away.
        let seen_otherwise = opp_id != NO_CLAIM && self.people[v as usize].belief(opp_id).is_some_and(|b| b.flags & B_SEEN != 0);
        // Someone who has dug in against the whole square hears it at half strength and weighs their own view in full.
        let dug_in = opp_id != NO_CLAIM && self.people[v as usize].belief(opp_id).is_some_and(|b| b.flags & B_DISSENT != 0);
        let raw = if seen_otherwise { 0 } else if dug_in { raw / 2 } else { raw };
        let delta = raw - if dug_in { opp as i32 } else { opp as i32 / 2 };
        // Being told again by people they trust wears the objection down a little each time.
        if dug_in && delta <= 0 && t >= 70 && let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == opp_id) { b.conf = b.conf.saturating_sub(4); }
        // Why it fell short, most telling reason first.
        if delta < 25 {
            let grudge = self.people[v as usize].grudge(speaker);
            let liar = speaker != NOBODY && { let l = Claim::new(self.vid_term(speaker), Pred::Lied); let id = self.find_claim(&l); id != NO_CLAIM && self.people[v as usize].conf(id) >= 30 };
            why = if grudge { Why::Grudge } else if liar { Why::Liar } else if matches!(why, Why::NothingLost | Why::Friend | Why::FriendLoss | Why::Memory) { why } else if times > 0 { Why::Repeat } else if opp >= 30 { Why::Opp } else if matches!(why, Why::Coined | Why::SelfClaim) { why } else if f < 80 { Why::Skeptic } else if t < 55 { Why::Trust } else if p < 40 && mem.is_some() { Why::Memory } else { Why::Trust };
        } else if matches!(why, Why::Plain | Why::Devout) {
            why = if ctx.visible && c.pred.is_faith() { Why::Sky } else if c.pred.is_faith() && self.people[v as usize].traits[DEVOUT] >= 60 { Why::Devout } else if holders >= 2 { Why::Heard } else { Why::Plain };
        }
        let conf = (before as i32 + delta).clamp(0, 100) as u8;
        {
            let pp = &mut self.people[v as usize];
            let ix = match pp.beliefs.iter().position(|b| b.claim == cid) {
                Some(i) => Some(i),
                None if conf >= 10 => {
                    if pp.beliefs.is_full() { let i = (0..pp.beliefs.len()).min_by_key(|i| pp.beliefs[*i].conf).unwrap_or(0); if pp.beliefs[i].conf < conf && pp.beliefs[i].conf < 70 { pp.beliefs.swap_remove(i); } }
                    if !pp.beliefs.is_full() { pp.beliefs.push(Belief { claim: cid, conf: 0, src: speaker, since: now, heard: [(NOBODY, 0); 2], heard_tick: now, told: 0, flags: 0 }); Some(pp.beliefs.len() - 1) } else { None }
                }
                None => None,
            };
            if let Some(i) = ix {
                let b = &mut pp.beliefs[i];
                b.conf = conf;
                if now.saturating_sub(b.heard_tick) >= day { b.heard = [(NOBODY, 0); 2]; b.heard_tick = now; }
                if let Some(h) = b.heard.iter_mut().find(|h| h.0 == speaker) { h.1 = h.1.saturating_add(1); } else { b.heard[1] = b.heard[0]; b.heard[0] = (speaker, 1); }
                if b.conf < 10 { pp.beliefs.swap_remove(i); }
            }
            // What grows pushes its opposite back.
            if delta > 0 && opp_id != NO_CLAIM && let Some(i) = pp.beliefs.iter().position(|b| b.claim == opp_id) { let b = &mut pp.beliefs[i]; b.conf = b.conf.saturating_sub((delta / 2) as u8); if b.conf < 10 { pp.beliefs.swap_remove(i); } }
        }
        if delta <= 0 && speaker != NOBODY { let r = self.rel_mut(v, speaker); r.trust = r.trust.saturating_sub(3); }
        let rec = GossipRec { tick: now, from: speaker, to: v, claim: cid, delta: delta.clamp(-127, 127) as i8 };
        if self.gossip.len() < GOSSIP_RING { self.gossip.push(rec); } else { let at = self.gossip_at as usize % GOSSIP_RING; self.gossip[at] = rec; }
        self.gossip_at = self.gossip_at.wrapping_add(1);
        if delta >= 10 { self.remember(v, Memory { tick: now, kind: MemKind::Told, who: self.vid_term(speaker), claim: cid, weight: (10 + delta / 2).min(60) as u8, valence: 0, src: NOBODY, ..Default::default() }); }
        if conf >= 60 && before < 60 { self.charge_lands(v, cid); }
        Heard { delta, raw, before, conf, why, opp: opp_id, mem, t: t as u8, p: p as u8, f: f.min(255) as u8 }
    }

    /// Something seen settles what was only said. `test`: +1 the claim is borne out, -1 it is shown false.
    /// Returns (confirmed, contradicted) and collects barks through `out`.
    pub(crate) fn evidence(&mut self, v: Vid, test: &dyn Fn(&Claim) -> i8, create: Option<Claim>, out: &mut Vec<(Vid, &'static str, u16, Vid)>) -> (u8, u8) {
        let now = self.now; let mut hit = (0u8, 0u8); let mut held_one = false;
        for i in 0..self.people[v as usize].beliefs.len() {
            let b = self.people[v as usize].beliefs[i];
            let Some(rec) = self.claims.get(b.claim as usize).copied() else { continue; };
            let r = test(&rec.claim); if r == 0 { continue; }
            if r > 0 {
                held_one = true;
                let nb = &mut self.people[v as usize].beliefs[i]; nb.conf = (nb.conf as u32 + 25).min(100) as u8; nb.flags |= B_SEEN;
                if b.src != NOBODY && b.src != v && b.flags & B_SEEN == 0 { self.affect(v, b.src, 5, 10, 0); out.push((v, "proved", b.claim, b.src)); }
                hit.0 += 1;
            } else {
                let nb = &mut self.people[v as usize].beliefs[i]; nb.conf = nb.conf.saturating_sub(40);
                hit.1 += 1;
                if b.src != NOBODY && b.src != v && b.conf >= 20 {
                    // Caught lying: trust falls 25, the lie is remembered, and they will say so.
                    let r = self.rel_mut(v, b.src); r.trust = r.trust.saturating_sub(25); r.affinity = (r.affinity as i32 - 15).max(-100) as i8;
                    let liar = Claim::new(self.vid_term(b.src), Pred::Lied);
                    let lid = self.claim_id(liar, v, now, NO_CLAIM, false);
                    if lid != NO_CLAIM { self.set_conf(v, lid, 60, v); }
                    self.remember(v, Memory { tick: now, kind: MemKind::Lied, who: self.vid_term(b.src), claim: b.claim, weight: 70, valence: -40, src: NOBODY, ..Default::default() });
                    self.update_grudge(v, b.src);
                    if b.src == PLAYER { self.player.lies = self.player.lies.saturating_add(1); }
                    out.push((v, "lied", b.claim, b.src));
                }
            }
        }
        self.people[v as usize].beliefs.retain(|b| b.conf >= 10);
        if !held_one && let Some(c) = create { let id = self.claim_id(c, v, now, NO_CLAIM, false); if id != NO_CLAIM { let cur = self.people[v as usize].conf(id); self.set_conf(v, id, (cur as u32 + 25).min(100) as u8, v); hit.0 += 1; } }
        hit
    }
    /// Set a belief directly (authored start, things seen with their own eyes).
    pub(crate) fn set_conf(&mut self, v: Vid, cid: u16, conf: u8, src: Vid) {
        let now = self.now; let p = &mut self.people[v as usize];
        if let Some(b) = p.beliefs.iter_mut().find(|b| b.claim == cid) { b.conf = b.conf.max(conf); return; }
        if p.beliefs.is_full() { let i = (0..p.beliefs.len()).min_by_key(|i| p.beliefs[*i].conf).unwrap_or(0); if p.beliefs[i].conf >= conf { return; } p.beliefs.swap_remove(i); }
        p.beliefs.push(Belief { claim: cid, conf, src, since: now, heard: [(NOBODY, 0); 2], heard_tick: now, told: 0, flags: 0 });
    }

    // ---------- gossip ----------
    fn salience(&self, c: &Claim) -> u32 { data().pred(c.pred).salience.max(10) as u32 + if c.all { 10 } else { 0 } }
    /// The claim `v` most wants to tell `to`.
    pub(crate) fn pick_gossip(&self, v: Vid, to: Vid) -> u16 {
        let p = &self.people[v as usize];
        let to_term = self.vid_term(to); let me = self.vid_term(v);
        if p.eager != NO_CLAIM && p.conf(p.eager) >= 20 && self.people[to as usize].conf(p.eager) < 70 && self.claims.get(p.eager as usize).is_some_and(|r| r.claim.subj != to_term && r.claim.subj != me) { return p.eager; }
        let mut best = (0u32, NO_CLAIM);
        for b in p.beliefs.iter().filter(|b| b.held()) {
            let Some(rec) = self.claims.get(b.claim as usize) else { continue; };
            // People hear what is said about them last.
            if rec.claim.subj == to_term || (rec.claim.subj == me && rec.claim.pred.is_charge()) { continue; }
            let novelty = if self.people[to as usize].conf(b.claim) < 30 { 4 } else { 1 };
            let fresh = if rec.old { 1 } else { 2 };
            let score = b.conf as u32 * self.salience(&rec.claim) * novelty * fresh * (50 + p.traits[TALKATIVE] as u32) / 100;
            if score > best.0 { best = (score, b.claim); }
        }
        best.1
    }
    /// 6% of tellings (15% from a child) come out changed: another kind of thing, or bigger. Never the opposite.
    fn mutate(&mut self, v: Vid, cid: u16, reg: &Registry) -> u16 {
        let p = &self.people[v as usize];
        let mut rng = Rng::new(self.seed, self.now as u64, p.id.0 as u64, 0x6d75 ^ cid as u64);
        if rng.below(100) >= if p.is_child() { 15 } else { 6 } { return cid; }
        let Some(rec) = self.claims.get(cid as usize).copied() else { return cid; };
        if rec.old { return cid; }
        let mut c = rec.claim;
        if c.pred == Pred::Stole && !c.all { c.all = true; }
        else if c.subj.kind == TermKind::Creature {
            // Another creature sharing a tag.
            let tags = reg.tags(Thing::creature(c.subj.key));
            let n = reg.species.len() as u32; if n < 2 { return cid; }
            let start = rng.below(n) as usize;
            let Some(other) = (0..n as usize).map(|i| &reg.species[(start + i) % n as usize]).find(|s| s.key != c.subj.key && s.tags.iter().any(|t| tags.contains(t))) else { return cid; };
            c.subj = Term::new(TermKind::Creature, other.key);
        } else { return cid; }
        let id = self.claim_id(c, v, self.now, cid, false);
        if id == NO_CLAIM { cid } else { id }
    }
    /// One villager tells another. Returns the claim and how it landed.
    pub(crate) fn tell(&mut self, speaker: Vid, listener: Vid, cid: u16, ctx: HearCtx, reg: &Registry) -> (u16, Heard) {
        let cid = self.mutate(speaker, cid, reg);
        let own = self.people[speaker as usize].conf(cid);
        if own == 0 { let from = self.claims[cid as usize].parent; let c = self.people[speaker as usize].conf(from); self.set_conf(speaker, cid, c.max(30), speaker); }
        let h = self.hear(listener, speaker, cid, ctx, reg);
        if let Some(b) = self.people[speaker as usize].beliefs.iter_mut().find(|b| b.claim == cid) { b.told = b.told.saturating_add(1); }
        if self.people[speaker as usize].eager == cid { self.people[speaker as usize].eager = NO_CLAIM; }
        // Good news travels: someone newly persuaded cannot keep it in.
        if h.delta >= 25 && h.before < 30 { self.people[listener as usize].eager = cid; }
        // The victim naming who really did it settles the other names that were going round.
        let c = self.claims[cid as usize].claim;
        if c.pred == Pred::Stole && !c.neg && c.obj == self.vid_term(speaker) && h.conf >= 50 && self.fact_for(&c) {
            let mut liars: ArrayVec<Vid, 4> = ArrayVec::new();
            for i in 0..self.people[listener as usize].beliefs.len() {
                let b = self.people[listener as usize].beliefs[i];
                let Some(r) = self.claims.get(b.claim as usize) else { continue; };
                if r.claim.pred == Pred::Stole && !r.claim.neg && r.claim.obj == c.obj && r.claim.subj != c.subj { self.people[listener as usize].beliefs[i].conf = b.conf.saturating_sub(50); if b.src != NOBODY && b.src != listener && !liars.contains(&b.src) { let _ = liars.try_push(b.src); } }
            }
            self.people[listener as usize].beliefs.retain(|b| b.conf >= 10);
            for l in liars { let r = self.rel_mut(listener, l); r.trust = r.trust.saturating_sub(10); }
        }
        (cid, h)
    }

    /// Everybody at the square: each conviction is preached once by its strongest believer, and everyone present weighs it.
    pub(crate) fn gather_round(&mut self, present: &[Vid], reg: &Registry, ops: &mut Vec<Op>, tick: u64) {
        if present.len() < 2 { return; }
        // champion per claim
        let mut sermons: ArrayVec<(u16, Vid, u32), 12> = ArrayVec::new();
        for &v in present {
            let p = &self.people[v as usize];
            let mut best = (0u32, NO_CLAIM);
            for b in p.beliefs.iter().filter(|b| b.conviction()) {
                let Some(rec) = self.claims.get(b.claim as usize) else { continue; };
                let st = self.stats.get(b.claim as usize).copied().unwrap_or_default();
                let novelty = if (st.strong as u32) * 2 < self.population() { 3 } else { 1 };
                let fresh = if rec.old { 1 } else { 3 };
                let score = b.conf as u32 * self.salience(&rec.claim) * novelty * fresh;
                if score > best.0 { best = (score, b.claim); }
            }
            if best.1 == NO_CLAIM { continue; }
            let conf = p.conf(best.1) as u32 * 100 + p.traits[TALKATIVE] as u32;
            match sermons.iter_mut().find(|s| s.0 == best.1) { Some(s) => { if conf > s.2 { s.1 = v; s.2 = conf; } } None => { let _ = sermons.try_push((best.1, v, conf)); } }
        }
        // The newest idea is heard first (and is the one said aloud): fewest holders, then the surest preacher.
        sermons.sort_by(|a, b| { let h = |c: u16| self.stats.get(c as usize).map(|s| s.holders).unwrap_or(0); h(a.0).cmp(&h(b.0)).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)) });
        let mut spoken = 0;
        for (cid, champ, _) in sermons {
            let rec = self.claims[cid as usize];
            let respected = data().jobs[data().job(self.people[champ as usize].job) as usize].respected;
            let visible = self.visible(rec.claim.subj);
            let mut swayed: ArrayVec<(Vid, i32), 8> = ArrayVec::new(); let mut heard: ArrayVec<(Vid, Heard), 64> = ArrayVec::new();
            for &l in present {
                if l == champ || self.vid_term(l) == rec.claim.subj { continue; }
                let before = self.people[l as usize].conf(cid);
                if before >= 100 { continue; }
                let h = self.hear(l, champ, cid, HearCtx { sermon: respected, far: false, visible }, reg);
                if !rec.old { let _ = swayed.try_push((l, h.delta)); }
                let _ = heard.try_push((l, h));
            }
            self.recount(cid);
            // Once the square has nodded along, the ones it went against dig in.
            for (l, h) in heard.drain(..) { self.maybe_dissent(l, cid, &h); }
            // Let the player see and hear it: the sermon, one convert, one doubter.
            if !rec.old && spoken < 2 && self.people[champ as usize].loaded {
                spoken += 1;
                let why = if rec.claim.neg { "against" } else if rec.claim.pred.is_charge() { "charge" } else if visible { "sky" } else { "" };
                let s = Slots { claim: cid, to: NOBODY, ..Default::default() };
                self.speak(champ, "preach", why, &s, tick, cid as u64, false, ops);
                if let Some((l, _)) = swayed.iter().copied().filter(|x| x.1 >= 25).max_by_key(|x| x.1) { self.speak(l, "react", "believe", &s, tick, 7 + cid as u64, false, ops); }
                if let Some((l, _)) = swayed.iter().copied().filter(|x| x.1 < 10).min_by_key(|x| x.1) {
                    let d = rec.claim.pred.is_faith() && self.people[l as usize].beliefs.iter().any(|b| b.claim != cid && b.flags & B_DISSENT != 0);
                    self.speak(l, if d { "bark" } else { "react" }, if d { "dissent" } else if rec.claim.pred.is_faith() { "doubt" } else { "doubt_plain" }, &s, tick, 9 + cid as u64, false, ops);
                }
            }
        }
        // Stories about what you did travel here too, at half weight.
        for &v in present {
            let Some(i) = self.people[v as usize].mem.iter().position(|m| m.who == Term::YOU && !m.shared && m.src == NOBODY && m.weight >= 25 && m.kind != MemKind::Told) else { continue; };
            let m = self.people[v as usize].mem[i]; self.people[v as usize].mem[i].shared = true;
            // "Me" in the teller's memory is the teller in everyone else's.
            let what = if m.what.is_none() && matches!(m.kind, MemKind::Harmed | MemKind::Robbed | MemKind::Insulted | MemKind::Threatened) { self.vid_term(v) } else { m.what };
            let n = if m.kind == MemKind::Gifted && m.n == 0 { v as u16 + 1 } else { m.n };
            for &l in present { if l != v && self.vid_term(l) != what { self.remember(l, Memory { weight: m.weight / 2, src: v, shared: true, valence: m.valence / 2, what, n, mine: false, ..m }); } }
        }
    }
    /// Somebody who goes against their own grain while the square nods along digs in instead.
    fn maybe_dissent(&mut self, v: Vid, cid: u16, h: &Heard) {
        let rec = self.claims[cid as usize];
        if rec.old || !rec.claim.pred.is_faith() || h.conf >= 60 || h.f as i32 > 80 { return; }
        let strong = self.people.iter().filter(|p| p.conf(cid) >= 60).count() as u32;
        if strong * 2 < self.population() { return; }
        let nid = self.claim_id(rec.claim.denial(), v, self.now, NO_CLAIM, false);
        if nid == NO_CLAIM || self.people[v as usize].conf(nid) > 0 { return; }
        self.set_conf(v, nid, (40 + (80 - h.f as i32) / 2).clamp(40, 65) as u8, v);
        if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == nid) { b.flags |= B_DISSENT; }
        // They have made up their mind against it.
        if let Some(b) = self.people[v as usize].beliefs.iter_mut().find(|b| b.claim == cid) { b.conf = b.conf.min(25); }
    }

    // ---------- counting heads: rumour, custom, dogma, faded ----------
    pub(crate) fn recount(&mut self, cid: u16) {
        let (mut h, mut s, mut c) = (0u8, 0u8, 0u8);
        for p in self.people.iter().filter(|p| !p.dead) { let x = p.conf(cid); if x >= 30 { h += 1; }
        if x >= 60 { s += 1; }
        if x >= 70 { c += 1; } }
        if let Some(st) = self.stats.get_mut(cid as usize) { st.holders = h; st.strong = s; st.convinced = c; }
    }
    /// (topic hash, percent of villagers holding it) for the world signature.
    pub(crate) fn adoption_list(&self) -> Vec<(u64, u8)> {
        let n = self.population();
        let mut v: Vec<(u64, u8)> = self.claims.iter().zip(&self.stats).filter(|(_, s)| s.holders > 0).map(|(c, s)| (c.topic.stable_hash(), (s.holders as u32 * 100 / n).min(100) as u8)).collect();
        v.sort_unstable(); v
    }
    /// Once an hour: recount every claim and move it between stages.
    pub(crate) fn stage_check(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>, new_day: bool) {
        let n = self.population();
        for cid in 0..self.claims.len() as u16 {
            self.recount(cid);
            let rec = self.claims[cid as usize]; let st = self.stats[cid as usize];
            let custom = st.strong as u32 * 2 >= n && st.strong >= 4.min(n as u8);
            let dogma_now = self.people.iter().filter(|p| p.conf(cid) >= 80).count() as u32 * 5 >= n * 4;
            let mut stage = if custom { Stage::Custom } else if st.holders >= 2 { Stage::Rumor } else { Stage::None };
            let st = &mut self.stats[cid as usize];
            if new_day {
                st.dogma_days = if dogma_now && custom { st.dogma_days.saturating_add(1) } else { 0 };
                st.fade_days = if (st.holders as u32) * 4 < n { st.fade_days.saturating_add(1) } else { 0 };
            }
            if st.dogma_days >= 3 && custom { stage = Stage::Dogma; }
            if stage == Stage::Custom && st.stage == Stage::Dogma { stage = Stage::Dogma; }
            st.stage = stage;
            let st = *st;
            if !self.primed || rec.old { self.stats[cid as usize].told_stage = stage; self.stats[cid as usize].told_holders = st.holders; continue; }
            // Tell ws-law when the head count moved.
            if st.holders != st.told_holders && (st.holders >= 2 || st.told_holders >= 2) {
                self.emit_spread(cid, w, ops);
                let text = self.claim_text(&rec.claim, NOBODY, NOBODY);
                if st.told_stage == Stage::None && st.holders >= 2 && rec.origin == PLAYER {
                    self.stats[cid as usize].told_stage = Stage::Rumor;
                    let chain = self.chain_text(cid);
                    ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Rumor, title: format!("Word travels: {}", cap(&text)), text: format!("{} of {} in {} now hold that {}.", st.holders, n, self.village, text), cause: self.cause_for(cid, &chain, w), weight: 20, ..Default::default() })));
                }
            }
            // The same story in a changed telling is one custom, not two.
            let family_told = self.claims.iter().zip(&self.stats).enumerate().any(|(i, (c, s))| i as u16 != cid && s.told_stage >= Stage::Custom && (c.parent == cid || rec.parent == i as u16));
            if stage >= Stage::Custom && st.told_stage < Stage::Custom { self.stats[cid as usize].told_stage = Stage::Custom; if family_told { self.emit_spread(cid, w, ops); } else { self.propose(cid, 60, w, ops); } }
            if stage == Stage::Dogma && st.told_stage < Stage::Dogma { self.stats[cid as usize].told_stage = Stage::Dogma; self.propose(cid, 100, w, ops); }
            if st.told_stage >= Stage::Custom && st.fade_days >= 2 { self.stats[cid as usize].told_stage = Stage::Rumor; }
        }
        self.primed = true;
    }
    /// Who told whom, oldest first: "You told Tam. Tam told Sela and Jun."
    pub(crate) fn chain_text(&self, cid: u16) -> String {
        let mut recs: Vec<&GossipRec> = self.gossip.iter().filter(|g| (g.claim == cid || self.claims.get(g.claim as usize).is_some_and(|r| r.parent == cid)) && g.delta >= 10).collect();
        recs.sort_by_key(|g| (g.tick, g.from, g.to));
        let mut out = String::new(); let mut tellers: ArrayVec<Vid, 6> = ArrayVec::new();
        for g in &recs { if !tellers.contains(&g.from) && !tellers.is_full() { tellers.push(g.from); } }
        for t in tellers {
            let mut heard: ArrayVec<Vid, 4> = ArrayVec::new(); let mut more = 0;
            for g in recs.iter().filter(|g| g.from == t) { if heard.contains(&g.to) { continue; }
            if heard.is_full() { more += 1; } else { heard.push(g.to); } }
            let names: Vec<&str> = heard.iter().map(|v| self.first_name(*v)).collect();
            let who = if t == PLAYER { "You".to_string() } else { self.first_name(t).to_string() };
            let list = match names.len() { 0 => continue, 1 => names[0].to_string(), _ => format!("{} and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]) };
            if !out.is_empty() { out.push(' '); }
            out.push_str(&format!("{who} told {list}{}.", if more > 0 { format!(" and {more} more") } else { String::new() }));
            if out.len() > 180 { break; }
        }
        out
    }
    fn cause_for(&self, cid: u16, chain: &str, w: &dyn WorldRead) -> Cause {
        let rec = self.claims[cid as usize]; let st = self.stats[cid as usize];
        let by_player = rec.origin == PLAYER || self.claims.get(rec.parent as usize).is_some_and(|p| p.origin == PLAYER);
        let actor = if by_player { "you".to_string() } else if rec.origin < PLAYER { self.people[rec.origin as usize].name.clone() } else { self.village.clone() };
        let tellings = self.gossip.iter().filter(|g| g.claim == cid).count() as u32;
        let mut line = chain.to_string();
        if let Some(p) = self.claims.get(rec.parent as usize) { line = format!("It began as \"{}\" and changed in the telling. {line}", self.claim_text(&p.claim, NOBODY, NOBODY)); }
        Cause { kind: if by_player { CauseKind::Words } else { CauseKind::Belief }, actor, actor_id: if by_player { EntityId::PLAYER } else { self.people.get(rec.origin as usize).map(|p| p.id).unwrap_or(EntityId::NONE) }, line: ws_types::text::clean(&line, limits::LORE_LEN), at: self.square, from: vec![], counts: vec![("believers".into(), st.holders as u32), ("tellings".into(), tellings)], thing: rec.claim.subj.thing().filter(|t| w.registry().exists(*t)) }
    }
    /// Half the village holds it: a custom. It goes in the book; ws-law hears the head count and decides what the world does about it.
    fn propose(&mut self, cid: u16, strength: u8, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let rec = self.claims[cid as usize]; let st = self.stats[cid as usize];
        let n = self.population();
        let text = self.claim_text(&rec.claim, NOBODY, NOBODY);
        let chain = self.chain_text(cid);
        let cause = self.cause_for(cid, &chain, w);
        let title = if strength >= 100 { format!("{} will hear no doubt of it: {}", self.village, cap(&text)) } else { format!("{} takes it as custom: {}", self.village, cap(&text)) };
        ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: if rec.claim.pred.is_faith() { EntryKind::Faith } else { EntryKind::Rumor }, title, text: ws_types::text::clean(&format!("{} of {} hold it. {}", st.strong, n, chain), 400), cause, believed: None, weight: if strength >= 100 { 70 } else { 50 }, ..Default::default() })));
        self.emit_spread(cid, w, ops);
    }
    /// The head count of a claim, for ws-law. Denials are not reported: nobody holding "the moon is no god" feeds a moon faith.
    pub(crate) fn emit_spread(&mut self, cid: u16, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let rec = self.claims[cid as usize]; let st = self.stats[cid as usize];
        self.stats[cid as usize].told_holders = st.holders;
        if rec.claim.neg { return; }
        let text = self.claim_text(&rec.claim, NOBODY, NOBODY);
        ops.push(Op::Emit(Box::new(Event { tick: w.tick(), pos: self.square, actor: EntityId::NONE, kind: EventKind::ConvictionSpread { topic: Self::wire_topic(&rec.claim), text: cap(&text), holders: st.holders, of: self.population().min(255) as u8 } })));
    }
    /// The topic ws-law reads: `predicate:subject` and nothing else ("is_god:moon", "is_wise:you", "stole:jun"). Its `split_topic` takes it apart.
    pub fn wire_topic(c: &Claim) -> Sym {
        let s = format!("{}:{}", c.pred.key(), term_key(c.subj));
        Sym::try_new(&s).unwrap_or_else(|| Sym::new(c.pred.key()))
    }

    // ---------- factions ----------
    /// Clans from shared family names. Called when people are added.
    pub(crate) fn assign_clan(&mut self, v: Vid) {
        let name = self.people[v as usize].clan_name.clone(); if name.is_empty() { return; }
        let ix = match self.factions.iter().position(|f| f.kind == FactionKind::Clan && f.name == name) {
            Some(i) => i,
            None => { if self.factions.len() >= 32 { return; } self.factions.push(Faction { kind: FactionKind::Clan, name, founder: v, alive: true, born: self.now, ..Default::default() }); self.factions.len() - 1 }
        };
        self.people[v as usize].clan = ix as u8;
    }
    /// A quarrel between two people pulls their families apart; at -20 it has a name.
    pub(crate) fn clan_strain(&mut self, a: Vid, b: Vid, by: i32) {
        let (ca, cb) = (self.people[a as usize].clan, self.people[b as usize].clan);
        if ca == 255 || cb == 255 || ca == cb { return; }
        let (lo, hi) = (ca.min(cb), ca.max(cb));
        let ix = match self.factions.iter().position(|f| f.kind == FactionKind::Feud && f.sides == (lo, hi)) {
            Some(i) => i,
            None => {
                if self.factions.len() >= 32 { return; }
                let name = format!("{}–{} feud", self.factions[lo as usize].name, self.factions[hi as usize].name);
                self.factions.push(Faction { kind: FactionKind::Feud, name, founder: a, sides: (lo, hi), alive: true, born: self.now, ..Default::default() });
                self.new_feud = Some((self.factions.len() - 1) as u8);
                self.factions.len() - 1
            }
        };
        let f = &mut self.factions[ix]; f.heat = (f.heat as i32 + by).clamp(-100, 0) as i8; f.alive = true;
    }
    pub(crate) fn feud_between(&self, a: Vid, b: Vid) -> Option<&Faction> {
        if a >= PLAYER || b >= PLAYER { return None; }
        let (ca, cb) = (self.people[a as usize].clan, self.people[b as usize].clan);
        if ca == 255 || cb == 255 || ca == cb { return None; }
        self.factions.iter().find(|f| f.alive && f.kind == FactionKind::Feud && f.sides == (ca.min(cb), ca.max(cb)))
    }
    fn faith_name(&self, subj: Term, reg: &Registry, salt: u64) -> String {
        let lx = &self.cache.lex; let d = data();
        if let Some(def) = lx.info(subj).and_then(|i| i.def) { let names = &d.terms[def as usize].faith; if !names.is_empty() { let taken = |n: &String| self.factions.iter().any(|f| &f.name == n); if let Some(n) = names.iter().find(|n| !taken(n)) { return n.clone(); } } }
        let group = if subj.kind == TermKind::Player { "player" } else if lx.has_tag(subj, Sym::new("sky"), reg) { "sky" } else if lx.has_tag(subj, Sym::new("water"), reg) { "water" } else if lx.has_tag(subj, Sym::new("flora"), reg) || subj.kind == TermKind::Block { "flora" } else if subj.kind == TermKind::Creature { "fauna" } else if lx.has_tag(subj, Sym::new("object"), reg) || subj.kind == TermKind::Item { "object" } else { "other" };
        let (a, n) = (d.list(&format!("faith_adj_{group}")), d.list(&format!("faith_noun_{group}")));
        if a.is_empty() || n.is_empty() { return format!("The Followers of {}", cap(&self.term_name(subj, false))); }
        let h = hash2(self.seed ^ salt, hash_str(term_key(subj)));
        format!("The {} {}", a[(h % a.len() as u64) as usize], n[((h >> 20) % n.len() as u64) as usize])
    }
    /// Hourly: found faiths, split them, let them fade.
    pub(crate) fn faction_check(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>, new_day: bool) {
        let reg = w.registry();
        for cid in 0..self.claims.len() as u16 {
            let rec = self.claims[cid as usize]; let st = self.stats[cid as usize];
            if rec.old || st.convinced < 3 || !matches!(rec.claim.pred, Pred::IsGod | Pred::IsSacred) { continue; }
            if self.factions.iter().any(|f| f.alive && f.tenets.first() == Some(&cid)) { continue; }
            if self.factions.iter().filter(|f| f.alive && f.kind != FactionKind::Clan && f.kind != FactionKind::Feud).count() >= 6 { continue; }
            let members: Vec<Vid> = (0..self.people.len() as Vid).filter(|v| self.people[*v as usize].conf(cid) >= 70).collect();
            // Founder: who has believed longest.
            let founder = members.iter().copied().min_by_key(|v| (self.people[*v as usize].belief(cid).map(|b| b.since).unwrap_or(u32::MAX), *v)).unwrap_or(0);
            let doubters = rec.claim.neg;
            let name = if doubters { let l = data().list("doubter_names"); if l.is_empty() { "The Unconvinced".to_string() } else { l[(hash2(self.seed, cid as u64) % l.len() as u64) as usize].clone() } } else { self.faith_name(rec.claim.subj, reg, cid as u64) };
            let lx = &self.cache.lex; let subj = rec.claim.subj;
            let rite = if doubters { Rite::None } else if subj.kind == TermKind::Player { Rite::Tribute } else if lx.has_tag(subj, Sym::new("sky"), reg) { Rite::Vigil } else if lx.has_tag(subj, Sym::new("flora"), reg) || subj.kind == TermKind::Block { Rite::Tending } else if subj.kind == TermKind::Creature { Rite::Feeding } else { Rite::Procession };
            let shrine = self.place_of(Term::new(TermKind::Place, Sym::new("shrine"))).unwrap_or(self.square);
            let mut tenets = ArrayVec::new(); tenets.push(cid);
            self.factions.push(Faction { kind: if doubters { FactionKind::Doubters } else { FactionKind::Religion }, name: name.clone(), tenets, founder, sides: (0, 0), shrine, rite, fervor: 80, born: self.now, low_days: 0, heat: 0, alive: true });
            let fid = (self.factions.len() - 1) as u8;
            for &m in &members { self.people[m as usize].faith = fid; }
            if !doubters { self.raise_shrine(fid as usize, w, ops); }
            let text = self.claim_text(&rec.claim, NOBODY, NOBODY); let chain = self.chain_text(cid);
            let fname = self.people[founder as usize].name.clone();
            // A second faith that denies the first: schism.
            let rival = self.factions.iter().position(|f| f.alive && (f.kind == FactionKind::Religion || f.kind == FactionKind::Doubters) && f.tenets.first().is_some_and(|t| *t != cid && self.claims.get(*t as usize).is_some_and(|o| opposes(&o.claim, &rec.claim))));
            let (title, kind) = match rival { Some(r) => (format!("Schism: {} against {}", name, self.factions[r].name), EntryKind::Feud), None => (format!("A faith begins: {name}"), EntryKind::Faith) };
            let body = format!("{} of {} are sure that {}. {} was first among them. {}", members.len(), self.population(), text, fname, chain);
            ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind, title: title.clone(), text: ws_types::text::clean(&body, 400), cause: self.cause_for(cid, &chain, w), weight: 60, ..Default::default() })));
            ops.push(Op::Toast { title, text: format!("{} believers in {}.", members.len(), self.village), icon: Sym::new("faith") });
        }
        // Membership follows conviction; fervour is its mean.
        for fi in 0..self.factions.len() {
            let f = &self.factions[fi]; if !f.alive || !matches!(f.kind, FactionKind::Religion | FactionKind::Doubters) { continue; }
            let Some(&cid) = f.tenets.first() else { continue; };
            let (mut sum, mut n) = (0u32, 0u32);
            for v in 0..self.people.len() { let c = self.people[v].conf(cid); if c >= 70 { self.people[v].faith = fi as u8; }
            if self.people[v].faith == fi as u8 { if c < 30 { self.people[v].faith = 255; } else { sum += c as u32; n += 1; } } }
            let fervor = sum.checked_div(n).unwrap_or(0) as u8;
            // The founder's other devout convictions become tenets.
            let founder = f.founder; let mut add: ArrayVec<u16, 4> = ArrayVec::new();
            if (founder as usize) < self.people.len() { for b in self.people[founder as usize].beliefs.iter().filter(|b| b.conviction() && b.claim != cid) { if let Some(r) = self.claims.get(b.claim as usize) && !r.old && (r.claim.pred.is_faith() || r.claim.pred == Pred::IsForbidden || r.claim.pred == Pred::Causes) { let _ = add.try_push(b.claim); } } }
            let f = &mut self.factions[fi]; f.fervor = fervor;
            for a in add { if !f.tenets.contains(&a) { let _ = f.tenets.try_push(a); } }
            if new_day { f.low_days = if fervor < 30 || n < 2 { f.low_days.saturating_add(1) } else { 0 }; if f.low_days >= 3 { f.alive = false; let name = f.name.clone(); for p in &mut self.people { if p.faith == fi as u8 { p.faith = 255; } } ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Death, title: format!("{name} is no more"), text: "Too few still believed.".into(), cause: Cause { kind: CauseKind::Belief, actor: self.village.clone(), line: "The belief faded.".into(), at: self.square, ..Default::default() }, weight: 30, ..Default::default() }))); } }
        }
        if let Some(fi) = self.new_feud.take() {
            let f = &self.factions[fi as usize];
            let who = self.people.get(f.founder as usize).map(|p| p.name.clone()).unwrap_or_default();
            let mem = self.people.get(f.founder as usize).and_then(|p| p.mem.iter().filter(|m| m.weight >= 80 && m.kind.bad()).max_by_key(|m| m.tick).copied());
            let why = mem.and_then(|m| self.mem_text(f.founder, &m, NOBODY)).unwrap_or_else(|| "an old wrong".into());
            let by_player = mem.is_some_and(|m| m.src == PLAYER);
            ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Feud, title: format!("The {}", f.name), text: format!("{who} will not forgive it: {why}. Two families now stand on opposite sides of the square."), cause: Cause { kind: if by_player { CauseKind::Words } else { CauseKind::Neglect }, actor: if by_player { "you".into() } else { who.clone() }, line: cap(&format!("{why}.")), at: self.square, ..Default::default() }, weight: 55, ..Default::default() })));
            ops.push(Op::Toast { title: format!("A feud: the {}", f.name), text: cap(&format!("{why}.")), icon: Sym::new("feud") });
        }
    }
    /// Is the thing in plain view of the square right now?
    pub(crate) fn visible(&self, t: Term) -> bool {
        match self.cache.lex.info(t).map(|i| i.seen).unwrap_or(Seen::Never) {
            Seen::Always => true, Seen::Day => (6.0..18.0).contains(&self.hour) && !matches!(self.weather, WeatherKind::Storm | WeatherKind::Fog), Seen::Night => !(6.0..18.5).contains(&self.hour) && !matches!(self.weather, WeatherKind::Storm | WeatherKind::Fog | WeatherKind::Rain),
            Seen::Rain => matches!(self.weather, WeatherKind::Rain | WeatherKind::Storm), Seen::Near => self.seen_near.contains(&t), Seen::Never => false,
        }
    }
}
