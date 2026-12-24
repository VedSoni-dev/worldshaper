//! Pressure -> omen -> law: stages, the pacing governor, the Turning, enactment, and what happens to laws afterwards.
use crate::state::Who;
use crate::state::*;
use crate::{attend, book, deeds, inst, merge_contrib, Compiled, LawState, Tpl};
use ws_types::*;

/// What a new law would claim, for conflict and cap checks.
pub(crate) struct Cand { pub key: Sym, pub aspect: Sym, pub bind: Thing, pub tier: Tier, pub group: LawGroup, pub rules: usize, pub replaces: Vec<Sym> }
pub(crate) enum Hold { Locked(LawId), Wait }
#[derive(Clone, Copy)]
enum End<'a> { Superseded(&'a str), Grew(&'a str), Crowded, Expired, Orphaned, Undone(&'a str), LetGo(&'a str) }

const GRACE_MIN: [u64; 8] = NEGLECT_GRACE;
const RATE: [u32; 8] = NEGLECT_RATE;
const LANTERN: u32 = 0xF0B45C;
fn sym(s: &str) -> Sym { Sym::new(s) }
fn is_on(s: LawStatus) -> bool { matches!(s, LawStatus::Active | LawStatus::Locked) }

/// Tier, group and aspect of a law that did not come from a template, read from its tags and cause.
fn outside_class(law: &Law) -> (Tier, LawGroup, Sym) {
    let (mut tier, mut group, mut aspect) = (Tier::Minor, match law.cause.kind { CauseKind::Belief => LawGroup::Faith, CauseKind::Words => LawGroup::Folk, CauseKind::Magic | CauseKind::Creation => LawGroup::Craft, CauseKind::Neglect => LawGroup::Self_, _ => LawGroup::Earth }, Sym::NONE);
    for t in &law.tags {
        let s = t.as_str();
        match s { "major" => tier = Tier::Major, "epochal" => tier = Tier::Epochal, _ => {} }
        if let Some(g) = LawGroup::ALL.iter().find(|g| g.label().eq_ignore_ascii_case(s)) { group = *g; }
        if let Some(a) = s.strip_prefix("aspect:") { aspect = Sym::new(a); }
    }
    (tier, group, aspect)
}

impl LawState {
    // ---------- numbers ----------
    pub(crate) fn theta(&self, tier: Tier, reverts: u8, g: u32) -> u64 {
        let t = THETA[tier as usize] as u64 * 100 / self.core.speed.max(1) as u64 * g as u64 / 100;
        (t << reverts.min(2)).max(1)
    }
    /// The governor's ease never helps back what the player has undone: that costs its full double price.
    pub(crate) fn pct(&self, r: &Record, tier: Tier, g: u32) -> u32 { let g = if r.reverts > 0 { 100 } else { g }; (r.pts as u64 * 100 / self.theta(tier, r.reverts, g)).min(999) as u32 }
    /// The Turning: the first sunset on the divergence clock (the real first sunset at Normal speed).
    fn turning_dc(&self) -> u64 { self.core.day_ticks / 2 * 100 }
    fn shift(&self) -> u64 { if self.core.classic { self.turning_dc().saturating_sub(10 * DC_MIN) } else { 0 } }
    /// Clock time at which slot k (1-based) opens.
    pub(crate) fn slot_dc(&self, k: u64) -> u64 {
        let min = if k == 0 { 0 } else if k <= 24 { SLOT_MIN[k as usize - 1] } else { 387 + (k - 24).min(1 << 30) * 20 };
        min * DC_MIN + self.shift()
    }
    fn regular_opened(&self, dc: u64) -> u64 {
        let m = dc.saturating_sub(self.shift()) / DC_MIN;
        if m >= 387 { 24 + (m - 387) / 20 } else { SLOT_MIN.iter().take_while(|s| **s <= m).count() as u64 }
    }
    pub(crate) fn slots_open(&self) -> i32 { let g = &self.core.gov; (g.seen as i32 + g.bonus as i32) - (g.used as i32 + g.skipped as i32) }
    fn catchup_window(&self, since: u64) -> u64 { (since.saturating_sub(self.shift()) * 3 / 10).clamp(3 * DC_MIN, 12 * DC_MIN) }
    /// The governor's ease `g` in percent: thresholds shrink while a slot stands open and unused, and while the world lags its target distance.
    pub(crate) fn ease(&self) -> u32 {
        let g = &self.core.gov;
        if g.first_law_tick.is_none() && self.core.classic { return 100; }
        let mut e = 100u64;
        if self.slots_open() > 0 && g.was_open {
            let win = self.catchup_window(g.open_since_dc).max(1);
            e = 100 - 75 * self.core.dc.saturating_sub(g.open_since_dc).min(win) / win;
        }
        (e * g.g_fb as u64 / 100).clamp(20, 100) as u32
    }
    /// Major opens with the third slot, Epochal with the eighth, whether or not the earlier slots were used: a player who does one thing
    /// all day still earns the big law for it. Tame worlds stop at Major.
    pub(crate) fn tier_open(&self, tier: Tier) -> bool { let g = &self.core.gov; tier <= max_tier(self.wild()) && TIER_UNLOCK[tier as usize] <= g.seen.max(g.used + 1) }
    fn slot_free_now(&self) -> bool {
        let g = &self.core.gov;
        self.core.approved.is_empty() && !(self.core.classic && g.first_law_tick.is_none()) && self.slots_open() >= 1 && (g.used == 0 || self.core.dc.saturating_sub(g.last_enact_dc) >= 2 * DC_MIN)
    }

    // ---------- the law step: every 200 clock ticks ----------
    pub(crate) fn law_step(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let cp = self.rt.cp.clone();
        self.core.ledger.decay();
        self.feed_quiet(&cp, w);
        self.tend_laws(&cp, w, ops);
        self.weave_step(&cp, w, ops);
        self.account_slots();
        let g = self.ease();
        self.stages(&cp, w, g, ops);
        self.govern(&cp, w, g, ops);
    }

    fn feed_rate(&mut self, cp: &Compiled, ti: u16, fi: u8, subject: Thing, sub: u8, rate: u32, ticks: u32, pos: BlockPos, w: &dyn WorldRead) {
        let tp = &cp.tpl[ti as usize];
        if tp.t.wild > self.wild() || (tp.parametric && subject.key.is_none()) { return; }
        if subject.key.is_some() && !self.matches(cp, ti, fi, subject, w.registry()) { return; }
        let bind = if tp.parametric { subject } else { Thing::default() };
        let pts = rate * tp.t.feeds[fi as usize].pts_pct as u32 / 100 / 6;
        self.feed(cp, ti, bind, Contrib { who: Who::You, verb: Verb::Neglect, what: bind, sub, pts, count: ticks }, pos, w, None);
    }
    /// Pressure that needs no deed: neglect, belief, and laws that feed other laws.
    fn feed_quiet(&mut self, cp: &Compiled, w: &dyn WorldRead) {
        let (dc, reg, wild) = (self.core.dc, w.registry(), self.wild());
        let ticks = (200 * 100 / self.core.speed.max(1) as u32).max(1);
        let pos = w.entity(EntityId::PLAYER).map(|i| BlockPos::from_vec(i.pos)).unwrap_or_default();
        for s in [0usize, 1, 2, 3, 5] {
            let n = self.core.ledger.neglect[s];
            if !n.exists || dc.saturating_sub(n.touch_dc) < GRACE_MIN[s] * DC_MIN || cp.by_neglect[s].is_empty() { continue; }
            self.rt.fed.clear();
            for &(ti, fi) in &cp.by_neglect[s] { self.feed_rate(cp, ti, fi, Thing::default(), s as u8, RATE[s], ticks, pos, w); }
        }
        if !(cp.by_neglect[6].is_empty() && cp.by_neglect[7].is_empty()) {
            let named: Vec<(u8, Sym)> = self.core.ledger.named.iter().filter(|(k, n)| dc.saturating_sub(n.touch_dc) >= GRACE_MIN[k.0 as usize & 7] * DC_MIN).map(|(k, _)| *k).collect();
            for (kind, key) in named {
                if kind == 7 && w.count_species(key) == 0 { continue; }
                let subject = if kind == 7 { Thing::creature(key) } else { deeds::thing_of(reg, key) };
                self.rt.fed.clear();
                for &(ti, fi) in &cp.by_neglect[kind as usize & 7] { self.feed_rate(cp, ti, fi, subject, kind, RATE[kind as usize & 7], ticks, pos, w); }
            }
        }
        if !cp.by_belief.is_empty() {
            let any = Sym::new("any");
            let held: Vec<(Sym, Sym, Sym, u32, u8, u8, bool, String)> = self.core.ledger.beliefs.values().filter(|b| b.adoption() >= 10 && b.pred.is_some()).map(|b| (b.pred, b.subject, b.rest, b.adoption(), b.holders, b.of, b.yours, b.text.clone())).collect();
            for (pred, subject, rest, adoption, holders, of, yours, text) in held {
                let about = deeds::thing_of(reg, subject);
                // A claim with a second term ("jun stole from dov") is its own subject, so it gets its own law.
                let subj = if rest == subject { about } else { Thing { kind: ThingKind::Building, key: rest } };
                let about_you = subject == cp.sy.you;
                let custom = holders as u32 * 2 >= of as u32 && holders >= 4.min(of);
                let known = cp.by_belief.iter().any(|&(ti, fi)| cp.tpl[ti as usize].generic && matches!(&cp.tpl[ti as usize].t.feeds[fi as usize].src, FeedSrc::Belief(p) if *p == pred));
                let mut matched = false;
                self.rt.fed.clear();
                // Shipped templates first; the village's own custom only when none of them is about this belief.
                for generic in [false, true] {
                    if generic && (matched || !custom) { break; }
                    for &(ti, fi) in &cp.by_belief {
                        let tp = &cp.tpl[ti as usize];
                        let f = &tp.t.feeds[fi as usize];
                        let FeedSrc::Belief(p) = &f.src else { continue };
                        if tp.generic != generic || !(*p == pred || (generic && !known && *p == any)) || tp.t.wild > wild || (tp.parametric && subj.key.is_none()) { continue; }
                        if !generic {
                            // The feed's selector says which subjects it is about. Beliefs about you only feed laws that ask for you.
                            let sel = &tp.feed_sel[fi as usize];
                            if about_you && !(sel.id == cp.sy.you || sel.kinds.0 & Kinds::PLAYER.0 != 0) { continue; }
                            if about.key.is_some() && !self.matches(cp, ti, fi, about, reg) { continue; }
                        }
                        matched = true;
                        let bind = if tp.parametric { subj } else { Thing::default() };
                        // A few believers can make the world look up, never make it so: under a third of the village (or four), the
                        // pressure stops at half. Belief becomes law when enough of them hold it.
                        if (adoption < 34 || holders < 4.min(of)) && self.record_ix(tp.t.law.key, bind).is_ok_and(|i| self.pct(&self.core.records[i], tp.t.tier, 100) >= 50) { continue; }
                        let pts = adoption * f.pts_pct as u32 / 100;
                        self.feed(cp, ti, bind, Contrib { who: if yours { Who::You } else { Who::Folk }, verb: deeds::said_as(pred), what: bind, sub: SUB_BELIEF, pts, count: holders as u32 }, pos, w, None);
                        if let Some(r) = self.record_mut(tp.t.law.key, bind) { if holders >= r.of.0 || of != r.of.1 { r.of = (holders, of); } if r.quote.is_empty() { r.names = inst::belief_names(reg, about, &text, tp.generic); r.quote = text.clone(); } }
                    }
                }
            }
        }
        if !cp.by_law.is_empty() {
            let mut fed: Vec<(Sym, Thing)> = Vec::new();
            for i in 0..self.laws.len() {
                if !is_on(self.laws[i].status) { continue; }
                let Some(m) = self.core.meta.get(i) else { continue };
                let (ptpl, pbind, pid, depth, at) = (m.tpl, m.bind, m.id, m.depth, self.laws[i].cause.at);
                if ptpl.is_none() || depth as u32 + 1 > wild as u32 { continue; }
                self.rt.fed.clear();
                for &(ti, fi) in &cp.by_law {
                    let tp = &cp.tpl[ti as usize];
                    let FeedSrc::LawActive(p) = &tp.t.feeds[fi as usize].src else { continue };
                    if *p != ptpl || tp.t.wild > wild || (tp.parametric && pbind.key.is_none()) { continue; }
                    let bind = if tp.parametric { pbind } else { Thing::default() };
                    let pts = tp.t.feeds[fi as usize].pts_pct as u32 / 6;
                    // Several laws may feed one child; the time lived under them is still counted once.
                    let again = fed.contains(&(tp.t.law.key, bind));
                    if !again { fed.push((tp.t.law.key, bind)); }
                    self.feed(cp, ti, bind, Contrib { who: Who::You, verb: Verb::Neglect, what: bind, sub: SUB_CHAIN, pts, count: if again { 0 } else { ticks } }, at, w, Some(pid));
                }
            }
        }
    }
    /// A night you never stepped outside.
    pub(crate) fn missed_night(&mut self, w: &dyn WorldRead) {
        let cp = self.rt.cp.clone();
        let pos = w.entity(EntityId::PLAYER).map(|i| BlockPos::from_vec(i.pos)).unwrap_or_default();
        self.rt.fed.clear();
        for &(ti, fi) in &cp.by_neglect[4] {
            let tp = &cp.tpl[ti as usize];
            if tp.t.wild > self.wild() || tp.parametric { continue; }
            let pts = RATE[4] * tp.t.feeds[fi as usize].pts_pct as u32 / 100;
            self.feed(&cp, ti, Thing::default(), Contrib { who: Who::You, verb: Verb::Neglect, what: Thing::default(), sub: 4, pts, count: 1 }, pos, w, None);
        }
    }

    /// A law that keeps being fed grows stronger: +1 per theta/20 points.
    pub(crate) fn strengthen(&mut self, i: usize, tier: Tier, c: Contrib, cap: u32, tick: u64) {
        let (dc, speed) = (self.core.dc, self.core.speed.max(1) as u32);
        let (Some(l), Some(m)) = (self.laws.get_mut(i), self.core.meta.get_mut(i)) else { return };
        let mut spill = 0;
        if tick.saturating_sub(m.win_tick) >= 1200 { m.win_tick = tick; m.win_pts = 0; }
        let add = c.pts.min(cap.saturating_sub(m.win_pts));
        m.win_pts += add; m.fed_dc = dc;
        merge_contrib(&mut m.contrib, &mut spill, Contrib { pts: add, ..c });
        let per = (THETA[tier as usize] * 100 / speed / 20).max(1);
        m.acc = m.acc.saturating_add(add);
        while m.acc >= per && l.strength < 100 { l.strength += 1; m.acc -= per; }
        if l.strength >= 100 { m.acc = m.acc.min(per); }
        if l.strength.abs_diff(m.applied) >= 5 || (l.strength == 100 && m.applied != 100) { m.applied = l.strength; self.core.version = self.core.version.wrapping_add(1); }
    }

    /// Unfed laws ebb, strong laws may grow into their `next`.
    fn tend_laws(&mut self, cp: &Compiled, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let dc = self.core.dc;
        let mut bump = false;
        for (l, m) in self.laws.iter_mut().zip(self.core.meta.iter_mut()) {
            if l.status != LawStatus::Active { continue; }
            if dc.saturating_sub(m.fed_dc.max(m.ebb_dc)) >= 15 * DC_MIN && l.strength > 30 { l.strength -= 1; m.ebb_dc = dc; }
            if l.strength.abs_diff(m.applied) >= 5 { m.applied = l.strength; bump = true; }
        }
        if bump { self.core.version = self.core.version.wrapping_add(1); }
        let g = &self.core.gov;
        if !self.core.approved.is_empty() || (g.last_escalation_dc != 0 && dc.saturating_sub(g.last_escalation_dc) < 10 * DC_MIN) { return; }
        // A law at full strength grows into its `next`: first the omen, a minute later the law, in place and without a slot.
        let (wild, tick) = (self.wild(), w.tick());
        for i in 0..self.laws.len() {
            if self.laws[i].status != LawStatus::Active || self.laws[i].strength < 90 { continue; }
            let Some(m) = self.core.meta.get(i) else { continue };
            let Some(tp) = cp.by_key.get(&m.tpl).map(|t| &cp.tpl[*t as usize]) else { continue };
            let Some(nt) = cp.by_key.get(&tp.t.next).map(|t| &cp.tpl[*t as usize]) else { continue };
            if nt.t.wild > wild || !self.tier_open(nt.t.tier) || (self.weigh(&m.cause, m.parent, 0) < attend::FAINT) { continue; }
            let (old, nkey, bind) = (m.id, nt.t.law.key, if nt.parametric { m.bind } else { Thing::default() });
            if (nt.parametric && bind.key.is_none()) || self.core.sealed.contains(&(nkey, bind)) { continue; }
            let ikey = inst::instance_key(nkey, bind);
            if self.laws.iter().any(|l| is_on(l.status) && l.key == ikey) { continue; }
            let found = self.record_ix(nkey, bind);
            if let Ok(ri) = found && self.core.records[ri].escalating {
                let r = &self.core.records[ri];
                if r.parent == Some(old) && r.stage == Stage::Looming && tick.saturating_sub(r.stage_tick) >= 1200 && r.blocked_dc <= dc {
                    // The parent kept counting while the omen showed: take its numbers, keep what only this record knows.
                    let mut fresh = m.contrib.clone();
                    for c in r.contrib.iter().filter(|c| c.sub != SUB_NONE) { if !fresh.iter().any(|x| x.sub == c.sub && x.what == c.what) { let _ = fresh.try_push(*c); } }
                    self.core.records[ri].contrib = fresh;
                    if self.propose_record(cp, nkey, bind, 999, How::Escalation, START_STRENGTH, w, ops) { self.core.gov.last_escalation_dc = dc; return; }
                }
                continue;
            }
            if self.laws[i].strength < 100 { continue; }
            let (names, contrib, first, quote, of, at) = (m.names.clone(), m.contrib.clone(), m.first_tick, m.quote.clone(), m.of, self.laws[i].cause.at);
            let ri = match found {
                Ok(ri) => ri,
                Err(pos) => { if self.core.records.len() >= RECORD_CAP { continue; } let serial = self.core.next_serial & 0x0FFF_FFFF; self.core.next_serial = serial + 1; self.core.records.insert(pos, Record { tpl: nkey, bind, names, serial, ..Record::default() }); pos }
            };
            let theta = self.theta(nt.t.tier, 0, 100).min(1 << 24) as u32;
            let r = &mut self.core.records[ri];
            if r.blocked_dc > dc || r.stage == Stage::Proposed || r.held.is_some() { continue; }
            r.contrib = contrib; r.first_tick = first; r.parent = Some(old); r.escalating = true; r.forced = true; r.pts = r.pts.max(theta); r.fed_dc = dc; r.quote = quote; r.of = of;
            if r.sw == 0 { r.sx = at.x as i64; r.sy = at.y as i64; r.sz = at.z as i64; r.sw = 1; }
            if r.stage == Stage::Ready { r.stage = Stage::Looming; }
            if !r.stage.shows_omen() { self.omen_begin(ri, nt, w, ops); }
            return;
        }
    }

    fn account_slots(&mut self) {
        let dc = self.core.dc;
        let open = self.regular_opened(dc).min(20_000) as u16;
        let g = &mut self.core.gov;
        while g.seen < open { g.seen += 1; if g.hold && g.used >= g.seen && g.first_law_tick.is_some() { g.skipped = g.skipped.saturating_add(1); } }
        let avail = (g.seen as i32 + g.bonus as i32) - (g.used as i32 + g.skipped as i32);
        // One open slot and two banked; the rest are forfeit.
        if avail > 3 { g.skipped = g.skipped.saturating_add((avail - 3) as u16); }
        if avail > 0 { if !g.was_open { g.was_open = true; g.open_since_dc = dc; } } else { g.was_open = false; }
    }

    // ---------- stages ----------
    fn cause_of_record(&self, i: usize, at: BlockPos, from: Vec<EntryId>) -> Cause {
        let r = &self.core.records[i];
        let mut contrib = r.contrib.clone(); contrib.sort_by_key(|c| std::cmp::Reverse(c.pts));
        let parent_kind = r.parent.and_then(|p| self.law(p)).map(|l| l.cause.kind);
        book::cause(book::CauseIn { contrib: &contrib, names: &r.names, bind: r.bind, at, quote: &r.quote, of: r.of, parent: self.parent_name(r.parent), parent_kind, from, witnessed: !r.witness.is_none() }).0
    }
    fn player_pos(w: &dyn WorldRead) -> BlockPos { w.entity(EntityId::PLAYER).map(|i| BlockPos::from_vec(i.pos)).unwrap_or_default() }

    /// The omen becomes visible: rules installed, pencilled into the book, said out loud by the next villager you pass.
    /// The pencil entry is the page the law will be inked on; an omen that passed and returned reuses its page.
    pub(crate) fn omen_begin(&mut self, i: usize, tp: &Tpl, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick();
        let at = self.core.records[i].centroid(Self::player_pos(w));
        let cause = self.cause_of_record(i, at, vec![]);
        let omen = inst::omen(&tp.t, &self.core.records[i].names);
        let text = format!("{} The world has started to take it personally. Keep going and it becomes a law. Ease off and it passes.", cause.line);
        let entry = match self.core.records[i].omen_entry.and_then(|e| self.entry_ix(e)) {
            Some(ix) => { let h = &mut self.history[ix]; h.title = text::clean(&omen, limits::NAME_LEN * 3); h.text = text::clean(&text, PAGE_LEN); h.cause = cause; h.weight = 35; h.kind = EntryKind::Omen; h.id }
            None => self.push_entry(tick, EntryKind::Omen, omen.clone(), text, cause, None, 35),
        };
        let r = &mut self.core.records[i];
        r.stage = Stage::Looming; r.stage_tick = tick; r.murmur_due = !tp.t.murmur.is_empty(); r.omen_entry = Some(entry);
        if r.omen_tick == 0 { r.omen_tick = tick; }
        ops.push(Op::Toast { title: "An omen".into(), text: format!("{omen}."), icon: if tp.t.law.icon.is_some() { tp.t.law.icon } else { sym("omen") } });
        ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: EntityId::NONE, kind: EventKind::Omen { text: omen } })));
        ops.push(Op::Fx { at, fx: sym("glow_motes"), color: 0, sound: sym("shiver") });
        self.core.version = self.core.version.wrapping_add(1);
    }
    /// The omen passes: its page says so (and is reused if it returns).
    pub(crate) fn omen_end(&mut self, i: usize, tp: &Tpl, tick: u64) {
        let at = self.core.records[i].centroid(BlockPos::default());
        let cause = self.cause_of_record(i, at, vec![]);
        let omen = inst::omen(&tp.t, &self.core.records[i].names);
        if let Some(ix) = self.core.records[i].omen_entry.and_then(|e| self.entry_ix(e)) {
            let day = self.day(tick);
            let h = &mut self.history[ix];
            h.title = text::clean(&format!("It passed: {}", inst::lower_first(&omen)), limits::NAME_LEN * 3);
            h.text = text::clean(&format!("{} Day {day}: you eased off, and the world let it go. For now.", cause.line), PAGE_LEN); h.cause = cause; h.weight = 15;
        }
        let r = &mut self.core.records[i];
        r.stage = Stage::Stirring; r.stage_tick = tick; r.forced = false; r.murmur_due = false;
        self.core.version = self.core.version.wrapping_add(1);
    }

    /// Every gate of the template holds for this thing: enough recent deeds of the right kind.
    fn gates_ok(&self, tp: &Tpl, bind: Thing, g: u32, reg: &Registry) -> bool {
        let sy = &self.rt.cp.sy; let led = &self.core.ledger;
        let first = if self.core.gov.first_law_tick.is_none() { 25 } else { 100 };
        tp.t.gates.iter().all(|gate| {
            let need = (gate.min as u64 * 100 / self.core.speed.max(1) as u64 * g as u64 / 100 * first / 100).max(1);
            let have: u64 = if gate.sel.id == sy.bind { if bind.key.is_none() { 0 } else { led.recent(gate.verb, bind) as u64 } } else {
                let hit = |t: Thing| { let (kind, tags, props) = deeds::facts(reg, t, sy); gate.sel.matches(kind, t.key, tags, &props) };
                // five different things taken are five thefts: the fractions are added before they are rounded
                led.of_verb(Who::You, gate.verb).filter(|(t, _)| hit(*t)).map(|(_, c)| c.recent_q8 as u64).sum::<u64>() / 256 + led.of_verb(Who::Folk, gate.verb).filter(|(t, _)| hit(*t)).map(|(_, c)| c.recent_q8 as u64).sum::<u64>() / 1024
            };
            have >= need
        })
    }

    fn stages(&mut self, cp: &Compiled, w: &dyn WorldRead, g: u32, ops: &mut Vec<Op>) {
        let (tick, dc) = (w.tick(), self.core.dc);
        // Rising records are promoted strongest first, so the cap never keeps the loudest omen waiting behind a quiet one.
        // Omens for what everybody does wait until such a law could come at all.
        let mut rising: Vec<(u32, usize, bool)> = Vec::new(); let faint_ok = self.faint_room();
        for i in 0..self.core.records.len() {
            let Some(tp) = cp.by_key.get(&self.core.records[i].tpl).map(|t| &cp.tpl[*t as usize]) else { continue };
            let held_gone = self.core.records[i].held.is_some_and(|h| self.law(h).is_none_or(|l| l.status != LawStatus::Locked));
            let orphan = self.core.records[i].escalating && self.core.records[i].weave.is_none() && self.core.records[i].parent.and_then(|p| self.law(p)).is_none_or(|l| l.status != LawStatus::Active);
            let held_cap = (self.theta(tp.t.tier, self.core.records[i].reverts, 100) * 99 / 100) as u32;
            let r = &mut self.core.records[i];
            if held_gone { r.held = None; }
            if orphan { r.escalating = false; r.forced = false; }
            // Held by a locked law: it waits at 99 %, however much more is done.
            if r.held.is_some() { r.pts = r.pts.min(held_cap); }
            if dc.saturating_sub(r.fed_dc) >= DC_STEP { r.pts = (r.pts as u64 * 9943 / 10_000) as u32; }
            let (stage, forced, since, held, bind, blocked) = (r.stage, r.forced, r.stage_tick, r.held.is_some() || r.escalating, r.bind, r.blocked_dc > dc);
            let pct = self.pct(&self.core.records[i], tp.t.tier, g);
            match stage {
                Stage::Dormant => if pct >= 30 && !blocked { rising.push((self.rank(&self.core.records[i], pct), i, false)); },
                // An omen says "this is coming": it only shows once the law could actually arrive.
                Stage::Stirring => if pct < 20 { self.core.records[i].stage = Stage::Dormant; } else if pct >= 65 && !blocked && self.gates_ok(tp, bind, g, w.registry()) && (faint_ok || self.weight_of(&self.core.records[i]) >= attend::FAINT) { rising.push((self.rank(&self.core.records[i], pct), i, true)); },
                Stage::Looming => if pct < 50 && !forced { self.omen_end(i, tp, tick); }
                    else if pct >= 100 && !held && tick.saturating_sub(since) >= 1200 && self.gates_ok(tp, bind, g, w.registry()) { self.core.records[i].stage = Stage::Ready; },
                Stage::Ready => if pct < 80 && !forced { self.core.records[i].stage = Stage::Looming; },
                Stage::Proposed => {}
            }
        }
        rising.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let count = |s: &Self, f: fn(&Record) -> bool| s.core.records.iter().filter(|r| f(r)).count();
        let (mut stirring, mut looming, mut omens) = (count(self, |r| r.stage == Stage::Stirring), count(self, |r| r.stage == Stage::Looming), count(self, |r| r.stage.shows_omen()));
        for (_, i, to_looming) in rising {
            if to_looming {
                // What the player is busy with is never kept waiting behind what merely happens to them.
                let own = self.weight_of(&self.core.records[i]) >= 100; if looming >= LOOMING_CAP + own as usize * 2 || omens >= OMEN_CAP + own as usize { continue; }
                let tp = &cp.tpl[cp.by_key[&self.core.records[i].tpl] as usize];
                looming += 1; omens += 1; stirring = stirring.saturating_sub(1);
                self.omen_begin(i, tp, w, ops);
            } else if stirring < STIRRING_CAP || (stirring < STIRRING_CAP * 2 && self.weight_of(&self.core.records[i]) >= 100) {
                stirring += 1;
                let r = &mut self.core.records[i]; r.stage = Stage::Stirring; r.stage_tick = tick;
                ops.push(Op::Fx { at: r.centroid(Self::player_pos(w)), fx: sym("glow_motes"), color: 0, sound: sym("hover") });
            }
        }
        self.core.records.retain(|r| cp.by_key.contains_key(&r.tpl) && !(r.pts == 0 && r.stage == Stage::Dormant && r.reverts == 0 && r.blocked_dc <= dc));
    }

    // ---------- admission: claims and caps ----------
    /// Which laws would have to make way, or why this one must wait.
    pub(crate) fn admit(&self, c: &Cand, pct: u32) -> Result<(ArrayVec<LawId, 4>, Option<LawId>), Hold> {
        let mut out: ArrayVec<LawId, 4> = ArrayVec::new();
        let metas = &self.core.meta;
        for (l, m) in self.laws.iter().zip(metas) {
            if !is_on(l.status) { continue; }
            let named = l.key == c.key || c.replaces.contains(&l.key);
            if !named && !(c.aspect.is_some() && m.aspect == c.aspect && m.bind == c.bind) { continue; }
            if l.status == LawStatus::Locked { return Err(Hold::Locked(l.id)); }
            // Higher tier wins; an equal needs 125 %. A smaller law takes ground from a bigger one only when it is overwhelming (200 %)
            // and the bigger one has gone unfed for 15 divergence-minutes: you stopped being that, and became this.
            let stale = self.core.dc.saturating_sub(m.fed_dc.max(m.born_dc)) >= 15 * DC_MIN;
            if !named && ((c.tier < m.tier && !(pct >= 200 && stale)) || (c.tier == m.tier && pct < 125)) { return Err(Hold::Wait); }
            if out.try_push(l.id).is_err() { return Err(Hold::Wait); }
        }
        let live = |l: &Law| l.status == LawStatus::Active && l.expires.is_none() && !out.contains(&l.id);
        let weakest = |group: Option<LawGroup>| self.laws.iter().zip(metas).filter(|(l, m)| live(l) && m.tier == Tier::Minor && group.is_none_or(|g| m.group == g)).min_by_key(|(l, _)| (l.strength, l.born, l.id)).map(|(l, _)| l.id);
        let mut retire = None;
        if self.laws.iter().zip(metas).filter(|(l, m)| live(l) && m.group == c.group).count() >= GROUP_CAP { retire = Some(weakest(Some(c.group)).ok_or(Hold::Wait)?); }
        if self.laws.iter().filter(|l| live(l)).count() - retire.is_some() as usize >= active_cap(self.wild()) { if retire.is_some() { return Err(Hold::Wait); } retire = Some(weakest(None).ok_or(Hold::Wait)?); }
        let gone = |id: LawId| out.contains(&id) || retire == Some(id);
        if c.bind.key.is_some() && self.laws.iter().zip(metas).filter(|(l, m)| is_on(l.status) && m.bind == c.bind && !gone(l.id)).count() >= FAMILY_CAP { return Err(Hold::Wait); }
        if self.laws.iter().filter(|l| is_on(l.status) && !gone(l.id)).map(|l| l.rules.len()).sum::<usize>() + c.rules > RULE_CAP { return Err(Hold::Wait); }
        Ok((out, retire))
    }
    /// The book keeps at most 256 law records: the oldest undone one that is not sealed makes room.
    fn prune_one(&mut self) -> bool {
        let Some(i) = self.laws.iter().zip(&self.core.meta).position(|(l, m)| !is_on(l.status) && !m.sealed) else { return false };
        self.laws.remove(i); self.core.meta.remove(i); true
    }

    // ---------- the governor ----------
    /// Send one record to the sim as a law. False when it cannot go now (it keeps waiting).
    fn propose_record(&mut self, cp: &Compiled, key: Sym, bind: Thing, pct: u32, how: How, strength: u8, w: &dyn WorldRead, ops: &mut Vec<Op>) -> bool {
        let (Ok(i), Some(tp)) = (self.record_ix(key, bind), cp.by_key.get(&key).map(|t| &cp.tpl[*t as usize])) else { return false };
        let (wild, dc) = (self.wild(), self.core.dc);
        if !self.tier_open(tp.t.tier) { return false; }
        let parent = self.core.records[i].parent;
        let depth = parent.and_then(|p| self.core.meta.iter().find(|m| m.id == p)).map(|m| m.depth + (how != How::Escalation) as u8).unwrap_or(0);
        if depth > wild { return false; }
        if self.laws.len() >= limits::ACTIVE_LAWS && !self.prune_one() { return false; }
        let Some(mut law) = inst::instantiate(&tp.t, bind, &self.core.records[i].names, w.registry(), &cp.sy) else { self.core.records[i].blocked_dc = dc + 30 * DC_MIN; return false };
        if how == How::Escalation && let Some(old) = parent.and_then(|p| self.law(p)) && !law.replaces.contains(&old.key) { law.replaces.push(old.key); }
        // A custom changes the thing itself when the thing exists in this world, and the village's mood about it otherwise.
        if tp.generic { if w.registry().exists(bind) && !law.mods.is_empty() { law.dials.clear(); } else { law.mods.clear(); law.rules.retain(|r| !matches!(r.rule.on, Trigger::Sees { .. })); } }
        let cand = Cand { key: law.key, aspect: tp.t.aspect, bind, tier: tp.t.tier, group: tp.t.group, rules: law.rules.len(), replaces: law.replaces.clone() };
        match self.admit(&cand, pct) {
            Err(Hold::Locked(id)) => {
                let cap = (self.theta(tp.t.tier, self.core.records[i].reverts, 100) * 99 / 100) as u32;
                let r = &mut self.core.records[i]; r.held = Some(id); r.pts = r.pts.min(cap); if r.stage == Stage::Ready { r.stage = Stage::Looming; }
                false
            }
            Err(Hold::Wait) => false,
            Ok((supersede, retire)) => {
                let r = &self.core.records[i];
                let at = r.centroid(Self::player_pos(w));
                let mut from: Vec<EntryId> = r.omen_entry.into_iter().collect();
                if let Some(p) = r.parent.and_then(|p| self.law(p)) { from.push(p.entry); }
                law.cause = self.cause_of_record(i, at, from); law.strength = strength;
                self.core.approved.push(Approved { key: law.key, tpl: key, bind, supersede, retire, slot: how != How::Escalation, how, tick: w.tick(), from: if how == How::Escalation { parent } else { None }, tier: tp.t.tier, group: tp.t.group, aspect: tp.t.aspect });
                self.core.records[i].stage = Stage::Proposed;
                ops.push(Op::ProposeLaw(Box::new(law)));
                true
            }
        }
    }
    /// Would there be room for it, before anything is said about it?
    fn fits(&self, tp: &Tpl, r: &Record, pct: u32) -> bool {
        let c = Cand { key: inst::instance_key(tp.t.law.key, r.bind), aspect: tp.t.aspect, bind: r.bind, tier: tp.t.tier, group: tp.t.group, rules: tp.t.law.rules.len(), replaces: tp.t.law.replaces.clone() };
        self.admit(&c, pct).is_ok()
    }
    fn propose_queued(&mut self, qi: usize, w: &dyn WorldRead, ops: &mut Vec<Op>) -> bool {
        let Some(q) = self.core.queue.get_mut(qi) else { return false };
        q.tries = q.tries.saturating_add(1);
        if q.tries > 3 { self.core.queue.remove(qi); return false; }
        let law = q.law.clone();
        let (tier, group, aspect) = outside_class(&law);
        let bind = law.cause.thing.unwrap_or_default();
        let cand = Cand { key: law.key, aspect, bind, tier, group, rules: law.rules.len(), replaces: law.replaces.clone() };
        match self.admit(&cand, 110) {
            Err(Hold::Locked(_)) => { self.core.queue.remove(qi); false }
            Err(Hold::Wait) => { if let Some(q) = self.core.queue.get_mut(qi) { q.tries -= 1; } false }
            Ok((supersede, retire)) => {
                self.core.approved.push(Approved { key: law.key, tpl: Sym::NONE, bind, supersede, retire, slot: true, how: How::Queue, tick: w.tick(), from: None, tier, group, aspect });
                ops.push(Op::ProposeLaw(Box::new(law)));
                true
            }
        }
    }

    /// One enactment per slot; early for the overwhelming, forced for the overdue.
    fn govern(&mut self, cp: &Compiled, w: &dyn WorldRead, g: u32, ops: &mut Vec<Op>) {
        let (dc, tick) = (self.core.dc, w.tick());
        let gov = &self.core.gov;
        if !self.core.approved.is_empty() || (self.core.classic && gov.first_law_tick.is_none()) { return; }
        if gov.used > 0 && dc.saturating_sub(gov.last_enact_dc) < 2 * DC_MIN { return; }
        let avail = self.slots_open();
        let early = avail <= 0;
        if early && (avail < 0 || gov.hold || (dc as u128) * 10 < (self.slot_dc(gov.seen as u64 + 1) as u128) * 8) { return; }
        // Ready records by pressure. Proposals from outside (the Director, magic) count as 110 % and gain a point a minute while they wait.
        // Once three laws exist, every fourth slot belongs to the best thing from outside: a proposal or a village custom.
        let lane = gov.used >= LANE_AFTER && gov.since_outside >= LANE_EVERY && !early;
        let mut cands: Vec<(bool, u32, Sym, Thing, usize)> = Vec::new();
        let faint_ok = self.faint_room();
        for r in self.core.records.iter().filter(|r| r.stage == Stage::Ready && r.blocked_dc <= dc && !r.escalating) {
            let Some(tp) = cp.by_key.get(&r.tpl).map(|t| &cp.tpl[*t as usize]) else { continue };
            let (pct, wt) = (self.pct(r, tp.t.tier, g), self.weight_of(r)); if (early && (pct < 150 || wt < 100)) || (wt < attend::FAINT && !faint_ok) { continue; }
            cands.push((lane && tp.generic, self.rank(r, pct), r.tpl, r.bind, usize::MAX));
        }
        for (qi, q) in self.core.queue.iter().enumerate() { if early { continue; } cands.push((lane, (110 + (tick.saturating_sub(q.tick) / 1200).min(60) as u32) * 10, q.law.key, Thing::default(), qi)); }
        cands.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        for (_, _, key, bind, qi) in cands {
            let pct = cp.by_key.get(&key).and_then(|t| Some(self.pct(&self.core.records[self.record_ix(key, bind).ok()?], cp.tpl[*t as usize].t.tier, g))).unwrap_or(110);
            if if qi == usize::MAX { self.propose_record(cp, key, bind, pct, How::Slot, START_STRENGTH, w, ops) } else { self.propose_queued(qi, w, ops) } { return; }
        }
        if early || !self.core.gov.was_open { return; }
        // Catch-up: the slot has stood open too long. Show what is coming, then let it land.
        let since = self.core.gov.open_since_dc;
        let (win, el) = (self.catchup_window(since), dc.saturating_sub(since));
        if el * 2 < win { return; }
        // Nothing of the player's own has come near for a good while: then what everybody does will have to do.
        let any = faint_ok || el >= win * 3;
        let mut forced = self.core.records.iter().position(|r| r.forced && !r.escalating && r.stage.shows_omen() && r.blocked_dc <= dc && (any || self.weight_of(r) >= attend::FAINT));
        if forced.is_none() {
            let wild = self.wild();
            let mut best: Option<(u32, usize)> = None;
            for (i, r) in self.core.records.iter().enumerate() {
                let Some(tp) = cp.by_key.get(&r.tpl).map(|t| &cp.tpl[*t as usize]) else { continue };
                if r.pts == 0 || r.blocked_dc > dc || r.held.is_some() || r.escalating || r.stage == Stage::Proposed || tp.t.wild > wild || !self.tier_open(tp.t.tier) || !self.gates_ok(tp, r.bind, g, w.registry()) { continue; }
                // What the player threw out comes back when it is earned in full, not because a slot is empty.
                if r.reverts > 0 && self.pct(r, tp.t.tier, 100) < 100 { continue; }
                if (!any && self.weight_of(r) < attend::FAINT) || !self.fits(tp, r, self.pct(r, tp.t.tier, g).max(125)) { continue; }
                let rank = self.rank(r, self.pct(r, tp.t.tier, g));
                if best.is_none_or(|b| rank > b.0) { best = Some((rank, i)); }
            }
            if let Some((_, i)) = best {
                self.core.records[i].forced = true;
                if !self.core.records[i].stage.shows_omen() { let tp = &cp.tpl[cp.by_key[&self.core.records[i].tpl] as usize]; self.omen_begin(i, tp, w, ops); }
                forced = Some(i);
            }
        }
        if el < win { return; }
        if let Some(i) = forced {
            let r = &self.core.records[i];
            if tick.saturating_sub(r.stage_tick) < 1200 { return; }
            let (key, bind) = (r.tpl, r.bind);
            let pct = cp.by_key.get(&key).map(|t| self.pct(r, cp.tpl[*t as usize].t.tier, g)).unwrap_or(0);
            if !self.propose_record(cp, key, bind, pct.max(125), How::Forced, START_STRENGTH, w, ops) && let Some(r) = self.core.records.get_mut(i) { r.forced = false; r.blocked_dc = r.blocked_dc.max(dc + 5 * DC_MIN); }
        }
    }

    // ---------- the Turning: the first law, at the first sunset ----------
    pub(crate) fn turning_tick(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let c = &self.core;
        if !c.classic || c.gov.first_law_tick.is_some() || !c.approved.is_empty() { return; }
        let (dc, t) = (c.dc, self.turning_dc());
        if dc < c.gov.retry_dc { return; }
        // Whoever leads later in the afternoon gets an omen too, so the bell never has to choose something nobody meant.
        if c.gov.forming_shown && dc < t.saturating_sub(DC_MIN) && dc / DC_STEP != dc.saturating_sub(c.speed as u64) / DC_STEP {
            let cp = self.rt.cp.clone();
            if let Some((key, bind, _, _)) = self.turning_order(&cp, w).first().copied() && let Ok(i) = self.record_ix(key, bind) && !self.core.records[i].stage.shows_omen() && self.core.records.iter().filter(|r| r.stage.shows_omen()).count() < OMEN_CAP {
                self.core.records[i].forced = true; let tp = &cp.tpl[cp.by_key[&key] as usize]; self.omen_begin(i, tp, w, ops);
            }
        }
        let c = &self.core;
        if !c.gov.forming_shown && (dc as u128) * 10 >= (t as u128) * 8 {
            // The book opens its Forming page for whatever leads.
            let cp = self.rt.cp.clone();
            if let Some((key, bind, _, _)) = self.turning_order(&cp, w).first().copied() && let Ok(i) = self.record_ix(key, bind) {
                self.core.gov.forming_shown = true;
                self.core.records[i].forced = true;
                if !self.core.records[i].stage.shows_omen() { let tp = &cp.tpl[cp.by_key[&key] as usize]; self.omen_begin(i, tp, w, ops); }
            } else { self.core.gov.retry_dc = dc + DC_STEP; }
        }
        if dc < t { return; }
        let cp = self.rt.cp.clone();
        let order = self.turning_order(&cp, w);
        // A proposal from mind or the Director that is already waiting counts as a strong candidate.
        let queued_first = !self.core.queue.is_empty() && order.first().is_none_or(|o| self.record_ix(o.0, o.1).is_ok_and(|i| self.weight_of(&self.core.records[i]) < 100));
        if queued_first && self.propose_queued(0, w, ops) { self.bell(w, ops, None); return; }
        // Only a law whose omen has been showing for a minute may land: the player must have had the chance to see it coming.
        let tick = w.tick();
        let shown = |s: &Self, key: Sym, bind: Thing| s.record_ix(key, bind).ok().map(|i| &s.core.records[i]).is_some_and(|r| r.stage.shows_omen() && tick.saturating_sub(r.stage_tick) >= 1200);
        let announced: Vec<(Sym, Thing, u32, bool)> = order.iter().copied().filter(|o| shown(self, o.0, o.1)).collect();
        for (key, bind, pct, strong) in announced {
            let strength = if strong && pct >= 100 { START_STRENGTH } else { FAINT_STRENGTH };
            if self.propose_record(&cp, key, bind, pct.max(125), How::Turning, strength, w, ops) {
                let at = self.record_ix(key, bind).ok().map(|i| self.core.records[i].centroid(Self::player_pos(w)));
                self.bell(w, ops, at);
                return;
            }
        }
        // Nothing has been announced yet (the player only just started doing anything): announce the leader now, land it a minute later.
        if !self.core.records.iter().any(|r| r.forced && r.stage.shows_omen() && tick.saturating_sub(r.stage_tick) < 1200) && let Some(&(key, bind, _, _)) = order.first() && let Ok(i) = self.record_ix(key, bind) {
            self.core.records[i].forced = true;
            if !self.core.records[i].stage.shows_omen() { let tp = &cp.tpl[cp.by_key[&key] as usize]; self.omen_begin(i, tp, w, ops); }
        }
        self.core.gov.retry_dc = dc + DC_STEP;
    }
    fn bell(&self, w: &dyn WorldRead, ops: &mut Vec<Op>, at: Option<BlockPos>) {
        let p = Self::player_pos(w);
        ops.push(Op::Fx { at: p, fx: sym("ripple"), color: LANTERN, sound: sym("bell") });
        ops.push(Op::Ripple { at: at.unwrap_or(p), color: LANTERN });
    }
    /// Candidates for the first law, best first: (template, thing, pct, strong). Strong = it earned its place (score 40 % or more
    /// with its gates met). After those come the quiet ones (idleness, neglect), then anything with pressure at all: it always lands.
    fn turning_order(&self, cp: &Compiled, w: &dyn WorldRead) -> Vec<(Sym, Thing, u32, bool)> {
        let (wild, dc) = (self.wild(), self.core.dc);
        let mut v: Vec<(u8, u32, Sym, Thing)> = Vec::new();
        for r in &self.core.records {
            let Some(tp) = cp.by_key.get(&r.tpl).map(|t| &cp.tpl[*t as usize]) else { continue };
            if r.pts == 0 || r.blocked_dc > dc || r.held.is_some() || r.escalating || tp.t.tier != Tier::Minor || tp.t.wild > wild { continue; }
            let pct = self.pct(r, tp.t.tier, 100);
            let ripe = pct >= 40 && self.gates_ok(tp, r.bind, 100, w.registry()); let faint = self.weight_of(r) < attend::FAINT;
            // What the player did on purpose first, even if it is only half done; then the background; then anything at all.
            let class = if ripe && !faint { 0 } else if !faint && !tp.quiet && pct >= 10 && self.gates_ok(tp, r.bind, 100, w.registry()) { 1 } else if ripe { 2 } else if tp.quiet { 3 } else { 4 };
            // Ripe enough to show itself is ripe enough: from there on it is only a question of whose it is.
            v.push((class, self.rank(r, pct.min(65)), r.tpl, r.bind));
        }
        v.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        v.into_iter().map(|(class, _, k, b)| { let pct = self.record_ix(k, b).ok().and_then(|i| Some(self.pct(&self.core.records[i], cp.tpl[*cp.by_key.get(&k)? as usize].t.tier, 100))).unwrap_or(0); (k, b, pct, matches!(class, 0 | 2)) }).collect()
    }

    // ---------- enactment ----------
    pub(crate) fn drop_stale_approvals(&mut self, tick: u64) {
        if self.core.approved.is_empty() { return; }
        let stale: Vec<Approved> = self.core.approved.extract_if(.., |a| a.tick != tick).collect();
        for a in stale { if let Some(r) = self.record_mut(a.tpl, a.bind) && r.stage == Stage::Proposed { r.stage = Stage::Ready; r.forced = false; } }
    }
    fn enqueue(&mut self, law: Law, tick: u64) {
        let q = &mut self.core.queue;
        q.retain(|x| x.law.key != law.key);
        if q.len() >= QUEUE_CAP { q.remove(0); }
        q.push(Queued { law, tick, tries: 0 });
    }
    pub(crate) fn enact_inner(&mut self, mut law: Law, tick: u64) -> Option<LawId> {
        if let Some(i) = self.core.approved.iter().position(|a| a.key == law.key) { let ap = self.core.approved.remove(i);
            // two of them can be on their way when there is room for one
            if self.laws.len() >= limits::ACTIVE_LAWS && !self.prune_one() { return None; }
            return self.install(law, ap, tick); }
        // From outside: mind, magic, the Director, or the player's own truths.
        if !crate::clamp_law(&mut law) { return None; }
        if self.laws.len() >= limits::ACTIVE_LAWS && !self.prune_one() { return None; }
        // Always let in: the world's founding truths, what the player says shall be so (WriteLaw), the player's own lasting magic, and rites.
        let spoken = law.cause.kind == CauseKind::Words && law.cause.actor_id == EntityId::PLAYER;
        let rite = law.tags.iter().any(|t| t.as_str() == "ritual");
        let never_refused = matches!(law.cause.kind, CauseKind::Setting | CauseKind::Origin) || (law.cause.kind == CauseKind::Magic && law.cause.actor_id == EntityId::PLAYER) || spoken || rite;
        let paced = !never_refused && law.expires.is_none();
        // They are never refused, but a spoken law or a rite still counts as the world's change for that slot when one is open.
        let counts = paced || ((spoken || rite) && law.expires.is_none() && self.core.gov.first_law_tick.is_some() && self.slots_open() >= 1);
        // Lasting magic is always let in, but a slip of the tongue every other minute may not fill the book: what follows closely wears off in a day.
        if law.expires.is_none() && law.cause.kind == CauseKind::Magic && self.core.gov.last_bend_dc != 0 && self.core.dc.saturating_sub(self.core.gov.last_bend_dc) < 25 * DC_MIN { law.expires = Some(tick + self.core.day_ticks); }
        else if law.cause.kind == CauseKind::Magic && law.expires.is_none() { self.core.gov.last_bend_dc = self.core.dc.max(1); }
        if paced && !(self.slot_free_now() && self.outside_turn()) { self.enqueue(law, tick); return None; }
        // Nothing comes twice under one name while the first stands. A passing copy gives way to the lasting law it was a taste of.
        if let Some(i) = self.laws.iter().position(|l| is_on(l.status) && l.name == law.name) {
            let (old, passing) = (self.laws[i].id, self.laws[i].expires.is_some());
            if passing && law.expires.is_none() { self.end_law(old, LawStatus::Expired, End::Expired, tick); } else if !never_refused { return None; }
        }
        let (tier, group, aspect) = outside_class(&law);
        let bind = law.cause.thing.unwrap_or_default();
        let cand = Cand { key: law.key, aspect, bind, tier, group, rules: law.rules.len(), replaces: law.replaces.clone() };
        let key = law.key;
        let ap = move |supersede, retire| Approved { key, tpl: Sym::NONE, bind, supersede, retire, slot: counts, how: How::Queue, tick, from: None, tier, group, aspect };
        match self.admit(&cand, 110) {
            Ok((supersede, retire)) => { let ap = ap(supersede, retire); self.install(law, ap, tick) }
            Err(Hold::Locked(_)) => None,
            Err(Hold::Wait) if never_refused => { let ap = ap(ArrayVec::new(), None); self.install(law, ap, tick) }
            Err(Hold::Wait) => { if paced { self.enqueue(law, tick); } None }
        }
    }
    fn install(&mut self, mut law: Law, ap: Approved, tick: u64) -> Option<LawId> {
        let dc = self.core.dc;
        let id = LawId(self.core.next_law.max(1)); self.core.next_law = id.0.saturating_add(1);
        let new_name = law.name.clone();
        let mut grew_from = String::new();
        let mut stages: ArrayVec<Sym, 4> = ArrayVec::new();
        for &old in &ap.supersede {
            // A law that gives way to its own next stage has grown up, whichever way the next stage arrived.
            let old_tpl = self.core.meta.iter().find(|x| x.id == old).map(|x| x.tpl).unwrap_or(Sym::NONE);
            let grew = (ap.how == How::Escalation && ap.from == Some(old)) || self.grows_into(old_tpl, ap.tpl);
            if grew {
                grew_from = self.law(old).map(|l| l.name.clone()).unwrap_or_default();
                if let Some(o) = self.core.meta.iter().find(|x| x.id == old) { for k in o.stages.iter().chain(std::iter::once(&o.tpl)) { if k.is_some() && !stages.contains(k) && *k != ap.tpl { let _ = stages.try_push(*k); } } }
            }
            self.end_law(old, LawStatus::Reverted, if grew { End::Grew(&new_name) } else { End::Superseded(&new_name) }, tick);
            // Pushed aside, not grown: it may win its ground back, but later and at twice the price, so two habits do not swap laws all day.
            if !grew { self.rebuff(old); }
        }
        if let Some(old) = ap.retire { self.end_law(old, LawStatus::Expired, End::Crowded, tick); }
        if law.strength == 0 { law.strength = START_STRENGTH; }
        let mut m = LawMeta { id, tpl: ap.tpl, bind: ap.bind, tier: ap.tier, group: ap.group, aspect: ap.aspect, applied: law.strength, ebb_dc: dc, born_dc: dc, enact_tick: tick, first_tick: tick, slot: ap.slot, stages, ..LawMeta::default() };
        let freeze = |m: &mut LawMeta, mut contrib: ArrayVec<Contrib, 4>| { contrib.sort_by_key(|c| std::cmp::Reverse(c.pts)); m.shares = book::shares(&contrib); m.cause = contrib.clone(); m.contrib = contrib; };
        let mut omen = String::new();
        if ap.tpl.is_some() && let Ok(ri) = self.record_ix(ap.tpl, ap.bind) {
            let r = self.core.records.remove(ri);
            if let Some(t) = self.rt.cp.by_key.get(&ap.tpl).map(|t| &self.rt.cp.tpl[*t as usize].t) { omen = inst::omen(t, &r.names); }
            m.depth = r.parent.and_then(|p| self.core.meta.iter().find(|x| x.id == p)).map(|x| x.depth + (ap.how != How::Escalation) as u8).unwrap_or(0);
            m.names = r.names; m.first_tick = r.first_tick; m.parent = r.parent; m.quote = r.quote; m.of = r.of; m.omen_entry = r.omen_entry; m.reverts = r.reverts; m.omen_tick = r.omen_tick;
            if ap.how == How::Weave { m.parent2 = ap.from; }
            m.faint = self.weigh(&r.contrib, r.parent, 0) < attend::FAINT; freeze(&mut m, r.contrib);
        }
        if ap.how == How::Queue { self.core.queue.retain(|q| q.law.key != law.key); }
        law.id = id; law.status = LawStatus::Active; law.born = tick;
        // The page. A law the Director made is written up by the Director; a law that had an omen is inked over its pencil entry.
        let director = law.tags.iter().any(|t| t.as_str() == "director");
        let weight = if law.expires.is_some() { 25 } else { [60u8, 80, 100][ap.tier as usize] };
        if director {
            law.entry = self.adopt_page(&law);
            if let Some(ix) = self.entry_ix(law.entry) { let h = &mut self.history[ix]; h.law = Some(id); m.base = h.text.clone(); }
        } else {
            m.base = self.page_base(&law, ap.how, &grew_from, m.first_tick, tick, &omen, ap.tpl.is_some());
            let believed = ap.tpl.is_some().then(|| book::folk_theory(law.key.stable_hash() ^ tick));
            // The pencilled omen pointed at nothing but itself; as a law its cause stands on its own.
            law.cause.from.retain(|e| Some(*e) != m.omen_entry);
            match m.omen_entry.and_then(|e| self.entry_ix(e)) {
                Some(ix) => { let h = &mut self.history[ix]; h.kind = EntryKind::Law; h.tick = tick; h.title = law.name.clone(); h.text = m.base.clone(); h.cause = law.cause.clone(); h.law = Some(id); h.weight = weight; h.believed = believed; law.entry = h.id; }
                None => { law.entry = self.push_entry(tick, EntryKind::Law, law.name.clone(), m.base.clone(), law.cause.clone(), Some(id), weight); if let Some(h) = self.history.last_mut() { h.believed = believed; } }
            }
            let because = if law.cause.line.is_empty() { law.text.clone() } else { format!("Because {}", inst::lower_first(&law.cause.line)) };
            self.core.notices.push(Notice::Toast { title: law.name.clone(), text: because, icon: if law.icon.is_some() { law.icon } else { sym("law") } });
        }
        self.core.notices.push(Notice::Fx { at: law.cause.at, fx: sym("glow_motes"), sound: sym("law"), color: LANTERN });
        if ap.how != How::Turning { self.core.notices.push(Notice::Ripple { at: law.cause.at, color: LANTERN }); }
        self.laws.push(law); self.core.meta.push(m);
        let g = &mut self.core.gov;
        if ap.slot {
            g.used = g.used.saturating_add(1); g.last_enact_dc = dc; g.open_since_dc = dc;
            if g.first_law_tick.is_none() { g.first_law_tick = Some(tick); g.seen = g.seen.max(1); }
            if ap.how == How::Queue || ap.tpl.as_str().starts_with("custom.") { g.since_outside = 0; } else { g.since_outside = g.since_outside.saturating_add(1); }
        }
        self.core.version = self.core.version.wrapping_add(1);
        Some(id)
    }

    /// Does template `from` lead to template `to` through `next` links?
    fn grows_into(&self, from: Sym, to: Sym) -> bool {
        let cp = &self.rt.cp;
        let mut cur = from;
        for _ in 0..4 {
            let Some(t) = cp.by_key.get(&cur).map(|i| &cp.tpl[*i as usize].t) else { return false };
            if t.next.is_none() { return false; }
            if t.next == to { return to.is_some(); }
            cur = t.next;
        }
        false
    }
    /// A law stops applying. Writes the entry, tells the sim, and starts the clock on laws that grew out of it.
    fn end_law(&mut self, id: LawId, status: LawStatus, why: End, tick: u64) {
        let Some(i) = self.laws.iter().position(|l| l.id == id) else { return };
        if !is_on(self.laws[i].status) { return; }
        self.laws[i].status = status;
        let temp = self.laws[i].expires.is_some();
        let (note, weight, chosen) = match why {
            End::Superseded(new) => (format!("gave way to {new}: the world follows who you are now. It can be restored."), 40, false),
            End::Grew(new) => (format!("grew into {new}."), 30, false),
            End::Crowded => ("faded to make room: the world holds only so many laws, and this was the weakest. It can be restored.".to_string(), 40, false),
            End::Expired => ("wore off. It was only ever borrowed.".to_string(), if temp { 15 } else { 30 }, false),
            End::Orphaned => ("faded: a law it stood on was undone, and it could not stand on its own.".to_string(), 35, false),
            End::Undone(by) => (format!("{} undid it. What it already changed stays changed; only the rule is gone.", if by == "You" { "you" } else { by }), 50, true),
            End::LetGo(by) if by.ends_with('.') => (format!("{by} So it faded. It can be restored."), 40, true),
            End::LetGo(by) => (format!("{} let it fade. It can be restored.", if by == "You" { "you" } else { by }), 40, true),
        };
        self.page_note(i, tick, &note, weight, chosen);
        for (l, m) in self.laws.iter().zip(self.core.meta.iter_mut()) { if (m.parent == Some(id) || m.parent2 == Some(id)) && l.status == LawStatus::Active && !matches!(why, End::Grew(_)) { m.fade_tick = Some(tick + 1200); } }
        self.core.notices.push(Notice::Changed { law: id, status });
        self.core.version = self.core.version.wrapping_add(1);
    }
    /// Borrowed laws run out; laws whose parent was undone fade a minute later.
    pub(crate) fn expire(&mut self, tick: u64) {
        let due: Vec<(LawId, bool)> = self.laws.iter().zip(&self.core.meta).filter(|(l, _)| l.status == LawStatus::Active).filter_map(|(l, m)| if l.expires.is_some_and(|t| t <= tick) { Some((l.id, true)) } else if m.fade_tick.is_some_and(|t| t <= tick) { Some((l.id, false)) } else { None }).collect();
        for (id, timed) in due { self.end_law(id, LawStatus::Expired, if timed { End::Expired } else { End::Orphaned }, tick); }
    }

    pub(crate) fn set_status_inner(&mut self, id: LawId, st: LawStatus, by: &str, tick: u64) -> bool {
        let Some(i) = self.laws.iter().position(|l| l.id == id) else { return false };
        let you = by.is_empty() || by.eq_ignore_ascii_case("you") || by.eq_ignore_ascii_case("player");
        let by = if you { "You".to_string() } else { inst::cap_first(&text::clean(by, if by.trim_end().ends_with('.') { 160 } else { limits::NAME_LEN })) };
        let (cur, dc) = (self.laws[i].status, self.core.dc);
        use LawStatus::*;
        match (cur, st) {
            (Active, Locked) => {
                if self.laws.iter().filter(|l| l.status == Locked).count() >= LOCK_CAP { return false; }
                self.laws[i].status = Locked; self.laws[i].expires = None;
                if let Some(m) = self.core.meta.get_mut(i) { m.fade_tick = None; }
                self.status_entry(i, tick, &by, you, "Locked", "locked it. Nothing can change or remove it now: not magic, not fate, not a better idea.", 70);
            }
            (Locked, Active) => {
                if !you { return false; }
                self.laws[i].status = Active;
                if let Some(m) = self.core.meta.get_mut(i) { m.ebb_dc = dc; }
                self.status_entry(i, tick, &by, you, "Unlocked", "unlocked it. It is fair game again.", 60);
            }
            (Active | Locked, Reverted) => {
                if cur == Locked && !you { return false; }
                self.end_law(id, Reverted, End::Undone(&by), tick);
                self.rebuff(id);
            }
            (Active, Expired) => self.end_law(id, Expired, End::LetGo(&by), tick),
            (Reverted | Expired, Active) => return self.restore(i, &by, you, tick),
            _ => return false,
        }
        true
    }
    /// A law that was undone or pushed aside: its pressure starts again from nothing, 30 divergence-minutes later, and twice as hard to earn (at most four times).
    fn rebuff(&mut self, id: LawId) {
        let dc = self.core.dc;
        let Some(m) = self.core.meta.iter_mut().find(|m| m.id == id) else { return };
        m.reverts = m.reverts.saturating_add(1).min(8);
        let (tpl, bind, names, reverts) = (m.tpl, m.bind, m.names.clone(), m.reverts);
        if tpl.is_none() { return; }
        match self.record_ix(tpl, bind) {
            Ok(ri) => { let r = &mut self.core.records[ri]; r.pts = 0; r.contrib.clear(); r.blocked_dc = dc + 30 * DC_MIN; r.reverts = reverts; r.stage = Stage::Dormant; r.forced = false; r.escalating = false; }
            Err(at) if self.core.records.len() < RECORD_CAP => { let serial = self.core.next_serial & 0x0FFF_FFFF; self.core.next_serial = serial + 1; self.core.records.insert(at, Record { tpl, bind, names, serial, blocked_dc: dc + 30 * DC_MIN, reverts, ..Record::default() }); }
            Err(_) => {}
        }
    }
    fn status_entry(&mut self, i: usize, tick: u64, by: &str, _you: bool, _word: &str, what: &str, weight: u8) {
        let (id, status) = (self.laws[i].id, self.laws[i].status);
        self.page_note(i, tick, &format!("{} {what}", if by == "You" { "you" } else { by }), weight, true);
        self.core.notices.push(Notice::Changed { law: id, status });
        self.core.version = self.core.version.wrapping_add(1);
    }
    /// Bring an undone law back with its original cause, at ordinary strength. Refused when sealed, when its ground is taken or when the world is full.
    fn restore(&mut self, i: usize, by: &str, you: bool, tick: u64) -> bool {
        let Some(m) = self.core.meta.get(i) else { return false };
        if m.sealed { return false; }
        let l = &self.laws[i];
        let cand = Cand { key: l.key, aspect: m.aspect, bind: m.bind, tier: m.tier, group: m.group, rules: l.rules.len(), replaces: vec![] };
        if !matches!(self.admit(&cand, 0), Ok((s, None)) if s.is_empty()) { return false; }
        let dc = self.core.dc;
        let l = &mut self.laws[i]; l.status = LawStatus::Active; l.strength = START_STRENGTH; l.expires = None;
        let m = &mut self.core.meta[i]; m.applied = START_STRENGTH; m.fade_tick = None; m.ebb_dc = dc; m.acc = 0;
        let (tpl, bind) = (m.tpl, m.bind);
        if let Ok(ri) = self.record_ix(tpl, bind) { self.core.records.remove(ri); }
        self.status_entry(i, tick, by, you, "Restored", "brought it back, with its original cause, at ordinary strength.", 60);
        true
    }
    pub(crate) fn seal_inner(&mut self, id: LawId, tick: u64) -> bool {
        let Some(i) = self.laws.iter().position(|l| l.id == id) else { return false };
        if is_on(self.laws[i].status) || self.core.sealed.len() >= SEAL_CAP { return false; }
        let Some(m) = self.core.meta.get_mut(i) else { return false };
        if m.sealed { return false; }
        m.sealed = true;
        let (tpl, bind) = (m.tpl, m.bind);
        if tpl.is_some() { self.core.sealed.push((tpl, bind)); if let Ok(ri) = self.record_ix(tpl, bind) { self.core.records.remove(ri); } }
        self.status_entry(i, tick, "You", true, "Sealed", "sealed it away. It will never form again in this world, whatever anyone does. You were quite sure.", 45);
        true
    }
}
