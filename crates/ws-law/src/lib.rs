//! Divergence: deeds -> pressure -> omen -> law. Plus the History book and the hidden Director.
//! How it fits together and how to tune it: docs/build/law.md.
pub mod director;
pub mod echo;
pub mod quests;
pub mod story;
mod attend;
mod book;
mod customs;
mod deeds;
mod inst;
mod ledger;
mod page;
mod press;
mod sig;
mod state;
mod weave;
mod whisper;

use deeds::{Deed, Syms};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use state::Who;
use state::*;
use std::sync::Arc;
use ws_types::*;

pub use book::explain;
pub use deeds::said_as;
pub use ledger::Cell as DeedCell;
pub use sig::{components as distance_components, distance, distance_centi, target_centi, Signature};
pub use state::{Stage, Who as Actor, DC_MIN, OMEN_ID_BASE, SLOT_MIN};
pub use whisper::WHISPERS;

/// A template with everything worked out once: whether it binds, its feed selectors without the `bind` placeholder.
pub(crate) struct Tpl { pub t: LawTemplate, pub parametric: bool, pub feed_sel: Vec<Sel>, /** fed by idleness or neglect */ pub quiet: bool, /** built in: the custom a village makes of a belief no template covers */ pub generic: bool }

#[derive(Default)]
pub(crate) struct Compiled {
    pub tpl: Vec<Tpl>, pub by_key: FxHashMap<Sym, u16>, pub by_verb: Vec<Vec<(u16, u8)>>, pub by_neglect: [Vec<(u16, u8)>; 8], pub by_belief: Vec<(u16, u8)>, pub by_law: Vec<(u16, u8)>, pub sy: Syms,
}
/// Derived state. Never saved, rebuilt on first use.
#[derive(Clone, Default)]
pub(crate) struct Rt {
    pub ready: bool, pub cp: Arc<Compiled>, pub source: Option<Arc<Vec<LawTemplate>>>,
    pub matches: FxHashMap<(u16, u8, Thing), bool>, pub reg_version: u32, pub terrain_ix: FxHashMap<(Sym, RegionId), u32>,
    pub scratch: Vec<EntityInfo>, pub harvested: Vec<BlockPos>, pub planted: Vec<BlockPos>, pub witness: (u64, bool, EntityId), pub clean: bool,
    /// What the deed or minute being credited has already fed: a law index or a record key. One deed counts once per law, however many feeds lead to it.
    pub fed: Vec<(u32, Sym, Thing)>,
}

/// Complete saved state of the law system. Owned by ws-sim's World.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LawState { pub laws: Vec<Law>, pub history: Vec<HistoryEntry>, pub(crate) core: Core, #[serde(skip)] pub(crate) rt: Rt }

/// One line of a law's cause with its real count, for tests, tools and the book's cause table.
#[derive(Clone, Debug, PartialEq)]
pub struct CauseLine { pub actor: Actor, pub verb: Verb, pub what: Thing, /** 0..=7 neglect subject, 100 belief, 101 earlier law, 255 plain deed */ pub sub: u8, pub count: u32, pub pts: u32, pub share_pct: u8 }
#[derive(Clone, Debug, PartialEq)]
pub struct CauseDetail { pub template: Sym, pub bound: Thing, pub tier: Tier, pub group: LawGroup, pub aspect: Sym, pub lines: Vec<CauseLine>, pub first_tick: u64, pub enact_tick: u64, pub parent: Option<LawId>, /** the second law a consequence stands on */ pub parent2: Option<LawId>, pub omen: Option<EntryId>, /** when its omen first showed; None = it never had one */ pub omen_tick: Option<u64>, pub sealed: bool }
/// What the book shows before a revert is confirmed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RevertPreview { pub reverts: Vec<String>, /** ticks until it is gone */ pub ticks: u32, pub dependents: Vec<LawId>, pub note: String }
/// Where the pacing stands, for the Director, the debug overlay and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pacing { pub dc_min: u32, pub slots_open: i32, pub slots_used: u16, pub ease_pct: u8, pub first_law_tick: Option<u64>, pub next_slot_min: u32, pub distance_centi: u16, pub target_centi: u16, pub looming: u8, pub ready: u8, pub queued: u8 }
/// A forming law with its numbers, for tools and tests (`pressures()` is the player-facing view).
#[derive(Clone, Debug, PartialEq)]
pub struct Forming { pub template: Sym, pub bound: Thing, pub pts: u32, pub pct: u32, pub stage: Stage, pub blocked: bool }

impl LawState {
    pub fn new(s: &WorldSettings) -> Self { let mut l = Self::default(); l.core.next_law = 1; l.core.next_entry = 1; l.note_settings(s); l.ensure(); l }
    /// Like `new`, with these templates instead of the shipped `content/laws`. Tests and tools.
    pub fn with_templates(s: &WorldSettings, templates: Vec<LawTemplate>) -> Self { let mut l = Self::new(s); l.attach_templates(templates); l }
    /// Replace the template set (after `load`, templates are the shipped ones again until this is called).
    pub fn attach_templates(&mut self, templates: Vec<LawTemplate>) { self.rt = Rt { source: Some(Arc::new(templates)), ..Rt::default() }; self.ensure(); }

    /// Once per tick, after the sim produced its events. Reads the world, requests changes through ops.
    pub fn step(&mut self, w: &dyn WorldRead, events: &[Event], ops: &mut Vec<Op>) {
        self.ensure();
        let tick = w.tick();
        self.note_settings(w.settings());
        self.flush_notices(ops);
        self.drop_stale_approvals(tick);
        if tick.is_multiple_of(200) { self.expire(tick); }
        let speed = self.core.speed as u64;
        if speed == 0 { return; } // Frozen: nothing forms, nothing is counted, nothing is written.
        let before = self.core.dc;
        self.core.dc = before.saturating_add(speed).min(1 << 50);
        if w.registry().version != self.rt.reg_version { self.rt.reg_version = w.registry().version; self.rt.matches.clear(); }
        self.ingest(w, events);
        if tick % 20 == 7 { self.sample(w, ops); }
        self.whisper_tick(w, ops);
        self.turning_tick(w, ops);
        if self.core.dc / DC_STEP != before / DC_STEP { self.law_step(w, ops); }
        if tick % 1200 == 600 { self.feedback(w); }
        self.flush_notices(ops);
    }

    /// In place of `step` while laws are switched off: nothing forms, but what was already said is still said and the settings are known.
    pub fn idle(&mut self, s: &WorldSettings, ops: &mut Vec<Op>) { self.note_settings(s); self.flush_notices(ops); }

    /// The sim calls this when it accepts Op::ProposeLaw. Returns the id, or None when refused (cap, locked conflict)
    /// or when the law has to wait for a pacing slot: then it is queued and comes back as a new `Op::ProposeLaw` later.
    pub fn enact(&mut self, law: Law, tick: u64) -> Option<LawId> { self.ensure(); self.enact_inner(law, tick) }

    /// Player or magic changes a law's status. Writes the history entry.
    /// Reverted = undo, Locked = lock, Active = unlock or restore, Expired = let it fade. `by` is "you" for the player.
    pub fn set_status(&mut self, id: LawId, st: LawStatus, by: &str, tick: u64) -> bool { self.ensure(); self.set_status_inner(id, st, by, tick) }

    /// Add an entry written by someone else (mind, Director, sim). Text is cleaned, the id is assigned here.
    pub fn record(&mut self, mut e: HistoryEntry) -> EntryId {
        e.title = text::clean(&e.title, limits::NAME_LEN * 3); e.text = text::clean(&e.text, limits::LORE_LEN * 2); e.weight = e.weight.min(100);
        e.cause.line = text::clean(&e.cause.line, limits::LORE_LEN); e.cause.actor = text::clean(&e.cause.actor, limits::NAME_LEN); e.cause.counts.truncate(4); e.cause.from.truncate(8);
        if let Some(b) = &mut e.believed { *b = text::clean(b, limits::LORE_LEN); }
        // The Director writes the entry for its own events. If the law it proposed for one is already here without a page, this is the page.
        let orphan = if e.law.is_none() && !e.cause.line.is_empty() { self.laws.iter().position(|l| l.entry.0 == 0 && l.born + 40 >= e.tick && l.cause.line == e.cause.line && l.tags.iter().any(|t| t.as_str() == "director")) } else { None };
        if let Some(i) = orphan { e.law = Some(self.laws[i].id); }
        let id = self.push(e);
        if let Some(i) = orphan { self.laws[i].entry = id; if let (Some(m), Some(h)) = (self.core.meta.get_mut(i), self.history.last()) { m.base = h.text.clone(); } }
        id
    }

    /// Laws that currently apply.
    pub fn active(&self) -> impl Iterator<Item = &Law> { self.laws.iter().filter(|l| matches!(l.status, LawStatus::Active | LawStatus::Locked)) }

    /// Product of all active laws for a dial, clamped. 100 = unchanged. Tints: last wins, 0 = none.
    pub fn dial(&self, d: Dial) -> u32 {
        let mag = self.mag();
        if sig::is_tint(d) { return self.active().flat_map(|l| l.dials.iter()).filter(|m| m.dial == d && m.v != 0).last().map(|m| m.v & 0xFF_FFFF).unwrap_or(0); }
        let mut v = 100u64;
        for (l, m) in self.laws.iter().zip(&self.core.meta) {
            if !matches!(l.status, LawStatus::Active | LawStatus::Locked) { continue; }
            for dm in l.dials.iter().filter(|x| x.dial == d) { v = (v * inst::scaled_dial(*dm, m.applied.max(1), mag) as u64 / 100).min(100_000); }
        }
        validate::clamp_dial(d, v as u32)
    }

    /// For the book's "Forming" page, strongest first.
    pub fn pressures(&self) -> Vec<Pressure> {
        let cp = &self.rt.cp; let g = self.ease();
        let mut rows: Vec<(u32, Pressure)> = Vec::new(); let mut faint: Vec<(u32, Pressure)> = Vec::new();
        for r in &self.core.records {
            let Some(&ti) = cp.by_key.get(&r.tpl) else { continue };
            let tp = &cp.tpl[ti as usize];
            if r.pts == 0 && r.held.is_none() { continue; }
            let pct = if r.held.is_some() { self.pct(r, tp.t.tier, g).min(99) } else { self.pct(r, tp.t.tier, g) };
            let top = r.contrib.iter().max_by_key(|c| c.pts);
            let done = top.map(|c| { let (own, named) = book::names_for(c, r.bind); let p = book::phrase(c, own.as_ref().unwrap_or(&r.names), named, &r.quote, r.of, self.parent_name(r.parent)); if c.sub == SUB_BELIEF { inst::cap_first(&p) } else { format!("{} {p}", if c.who == Who::You { "You" } else { "The villagers" }) } }).unwrap_or_default();
            let omen = inst::omen(&tp.t, &r.names);
            let hint = if let Some(l) = r.held { format!("{done}. Blocked by a locked law: {}. Unlock that first, or leave things as they are.", self.law(l).map(|x| x.name.as_str()).unwrap_or("an older law")) }
                else { match r.stage {
                    Stage::Dormant => format!("{done}. Barely a rumour so far."),
                    Stage::Stirring => format!("{done}. Something has started to notice."),
                    Stage::Looming => format!("{done}. {omen}. Keep going and this becomes a law. Ease off and it passes."),
                    Stage::Ready | Stage::Proposed => format!("{done}. {omen}. This becomes a law the next time the world turns."),
                } };
            let rank = self.rank(r, pct);
            (if self.weight_of(r) < attend::FAINT { &mut faint } else { &mut rows }).push((rank, Pressure { title: inst::fill(&tp.t.law.name, &r.names, true), hint: text::clean(&hint, limits::LORE_LEN), pct: pct.min(100) as u8, kind: top.map(book::cause_kind).unwrap_or_default() }));
        }
        // What the player does comes first; of what merely happens to everybody, only the two nearest.
        faint.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title))); faint.truncate(2); rows.append(&mut faint);
        for q in &self.core.queue { rows.push((900, Pressure { title: q.law.name.clone(), hint: "Decided already. It is waiting for the world to have room for one more law.".into(), pct: 100, kind: q.law.cause.kind })); }
        rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
        rows.into_iter().map(|r| r.1).collect()
    }

    /// Laws that a revert would also end.
    pub fn dependents(&self, id: LawId) -> Vec<LawId> {
        let mut out: Vec<LawId> = Vec::new(); let mut i = 0;
        let mut frontier = vec![id];
        while i < frontier.len() && out.len() < 16 {
            let p = frontier[i]; i += 1;
            for (l, m) in self.laws.iter().zip(&self.core.meta) { if (m.parent == Some(p) || m.parent2 == Some(p)) && l.status == LawStatus::Active && !out.contains(&l.id) && l.id != id { out.push(l.id); frontier.push(l.id); } }
        }
        out
    }

    pub fn signature(&self, w: &dyn WorldRead) -> Signature {
        let reg = w.registry(); let mut s = Signature::default();
        for (l, m) in self.laws.iter().zip(&self.core.meta) {
            if matches!(l.status, LawStatus::Active | LawStatus::Locked) && s.laws.len() < sig::SIG_LAWS { s.laws.push((l.key.stable_hash(), TIER_WEIGHT[m.tier as usize] * l.strength.min(100) as u16)); }
        }
        s.laws.sort();
        let fam = |kind: ThingKind, key: Sym, base: &Props, eff: &Props, made: bool, out: &mut Vec<(u64, Props)>| {
            if out.len() + 2 > sig::SIG_PROPS || key.is_none() { return; }
            let k = sig::family_key(Thing { kind, key });
            if made { out.push((k, *eff)); return; }
            if base == eff { return; }
            let (mut up, mut down) = (Props::EMPTY, Props::EMPTY);
            for i in 0..63 { let (b, e) = (base.0[i], eff.0[i]); if e > b { up.0[i] = e - b } else { down.0[i] = b - e } }
            if up != Props::EMPTY { out.push((k, up)); }
            if down != Props::EMPTY { out.push((k ^ sig::NEG_SALT, down)); }
        };
        for (d, e) in reg.blocks.iter().zip(&reg.eff_blocks) { fam(ThingKind::Block, d.key, &d.props, e, d.origin != Origin::Core, &mut s.props); }
        for (d, e) in reg.species.iter().zip(&reg.eff_species) { fam(ThingKind::Creature, d.key, &d.props, e, d.origin != Origin::Core, &mut s.props); }
        for (d, e) in reg.items.iter().zip(&reg.eff_items) { fam(ThingKind::Item, d.key, &d.props, e, d.origin != Origin::Core, &mut s.props); }
        s.props.sort_by_key(|p| p.0);
        let counts: Vec<(u64, u32)> = reg.species.iter().map(|d| (sig::family_key(Thing::creature(d.key)), w.count_species(d.key))).filter(|c| c.1 > 0).collect();
        let total: u64 = counts.iter().map(|c| c.1 as u64).sum();
        if total > 0 { s.eco = counts.iter().map(|&(k, n)| (k, (n as u64 * 1000 / total) as u16)).filter(|e| e.1 > 0).take(sig::SIG_ECO).collect(); s.eco.sort(); }
        s.beliefs = self.core.ledger.beliefs.iter().filter(|(_, b)| b.adoption() > 0).map(|(k, b)| (k.stable_hash(), b.adoption() as u8)).take(sig::SIG_BELIEFS).collect(); s.beliefs.sort();
        for &d in Dial::ALL { let v = self.dial(d); if v != if sig::is_tint(d) { 0 } else { 100 } { s.dials.push((d, v)); } }
        s.terrain = self.core.terrain.iter().filter(|t| t.2 != 0).map(|&(k, r, n)| (rng::hash2(k.stable_hash(), (r.x as u32 as u64) << 32 | r.z as u32 as u64), n)).take(sig::SIG_TERRAIN).collect(); s.terrain.sort();
        s
    }

    // ---------- more than the stub asked for ----------
    /// Changes whenever the rule engine has to recompile: a law was enacted, changed status or strength, or an omen came or went.
    pub fn version(&self) -> u32 { self.core.version }
    /// What the rule engine should run: every Active/Locked law with its numbers already scaled by strength and wildness
    /// (their `strength` reads 100 so nothing is scaled twice), then the omen rules of laws that are forming, as pseudo-laws
    /// with ids from `OMEN_ID_BASE` and the tag `omen`. LawId order.
    pub fn engine_laws(&self, reg: &Registry) -> Vec<Law> {
        let mag = self.mag(); let cp = &self.rt.cp;
        let mut out: Vec<Law> = self.laws.iter().zip(&self.core.meta).filter(|(l, _)| matches!(l.status, LawStatus::Active | LawStatus::Locked)).map(|(l, m)| inst::scaled(l, m.applied.max(1), mag)).collect();
        for r in self.core.records.iter().filter(|r| r.stage.shows_omen()) {
            let Some(&ti) = cp.by_key.get(&r.tpl) else { continue };
            let t = &cp.tpl[ti as usize].t;
            let rules = inst::bind_rules(&t.omen_rules, r.bind, reg, &cp.sy);
            if rules.is_empty() { continue; }
            out.push(Law { id: LawId(OMEN_ID_BASE | r.serial), key: inst::instance_key(t.law.key, r.bind), name: text::clean(&inst::omen(t, &r.names), limits::NAME_LEN), text: String::new(), icon: t.law.icon, tags: vec![Sym::new("omen")], rules, strength: 100, born: r.stage_tick, ..Law::default() });
        }
        out
    }
    /// Property changes of World-scope laws, scaled, in LawId order: exactly what `Registry::rebuild` wants.
    pub fn prop_mods(&self) -> Vec<PropMod> {
        let mag = self.mag();
        self.laws.iter().zip(&self.core.meta).filter(|(l, _)| matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.scope == LawScope::World).flat_map(|(l, m)| l.mods.iter().map(move |pm| inst::scaled_mod(pm, m.applied.max(1), mag))).collect()
    }
    pub fn law(&self, id: LawId) -> Option<&Law> { self.laws.iter().find(|l| l.id == id) }
    /// The law a template would make for one bound thing in this world, as authored. None when the template is unknown or nothing in it
    /// would work here. For the Forming page ("what this would do") and for checking content.
    pub fn preview(&self, template: Sym, bind: Thing, reg: &Registry) -> Option<Law> {
        let cp = &self.rt.cp;
        let tp = &cp.tpl[*cp.by_key.get(&template)? as usize];
        let names = if tp.t.feeds.iter().any(|f| matches!(f.src, FeedSrc::Belief(_))) { inst::belief_names(reg, bind, "it is so", tp.generic) } else { inst::names(reg, bind) };
        inst::instantiate(&tp.t, if tp.parametric { bind } else { Thing::default() }, &names, reg, &cp.sy)
    }
    /// Keys of every template in play: shipped, added at run time, and the built-in customs.
    pub fn template_keys(&self) -> Vec<Sym> { self.rt.cp.tpl.iter().map(|t| t.t.law.key).collect() }
    /// The measured cause of a law: who did what, how many times, with what share.
    pub fn cause_detail(&self, id: LawId) -> Option<CauseDetail> {
        let m = self.core.meta.iter().find(|m| m.id == id)?;
        let lines = m.cause.iter().zip(m.shares.iter().chain(std::iter::repeat(&0))).map(|(c, s)| CauseLine { actor: c.who, verb: c.verb, what: c.what, sub: c.sub, count: c.count, pts: c.pts, share_pct: *s }).collect();
        Some(CauseDetail { template: m.tpl, bound: m.bind, tier: m.tier, group: m.group, aspect: m.aspect, lines, first_tick: m.first_tick, enact_tick: m.enact_tick, parent: m.parent, parent2: m.parent2, omen: m.omen_entry, omen_tick: (m.omen_tick != 0).then_some(m.omen_tick), sealed: m.sealed })
    }
    pub fn revert_preview(&self, id: LawId, reg: &Registry) -> Option<RevertPreview> {
        let l = self.law(id)?;
        Some(RevertPreview { reverts: explain(l, reg), ticks: 1, dependents: self.dependents(id), note: "Undoing a law removes the rule, at once. It does not put back blocks it changed or bring back anything that died. The law cannot re-form for a while, and next time it takes twice as much.".into() })
    }
    /// Never let this (template, thing) form again. Only for a law that is already undone.
    pub fn seal(&mut self, id: LawId, tick: u64) -> bool { self.ensure(); self.seal_inner(id, tick) }
    /// Add a template made at run time (AI). Validated against the caps and the world's wildness. False when refused.
    pub fn add_template(&mut self, mut t: LawTemplate) -> bool {
        self.ensure();
        if t.law.key.is_none() || t.law.key.as_str().starts_with("custom.") || weave::is_weave(t.law.key) || t.feeds.is_empty() || self.core.custom.len() >= CUSTOM_CAP || self.rt.cp.by_key.contains_key(&t.law.key) || t.wild > wild_of(self.core.wild_pct) { return false; }
        clamp_template(&mut t);
        if t.law.name.is_empty() || t.omen.is_empty() { return false; }
        self.core.custom.push(t);
        let source = self.rt.source.clone(); self.rt = Rt { source, ..Rt::default() }; self.ensure();
        true
    }
    pub fn pacing(&self) -> Pacing {
        let g = &self.core.gov; let dc = self.core.dc;
        let n = |s: Stage| self.core.records.iter().filter(|r| r.stage == s).count() as u8;
        Pacing { dc_min: (dc / DC_MIN) as u32, slots_open: self.slots_open(), slots_used: g.used, ease_pct: self.ease() as u8, first_law_tick: g.first_law_tick, next_slot_min: (self.slot_dc(g.seen as u64 + 1) / DC_MIN) as u32,
            distance_centi: g.d_now, target_centi: target_centi(dc / DC_MIN) as u16, looming: n(Stage::Looming), ready: n(Stage::Ready), queued: self.core.queue.len() as u8 }
    }
    pub fn forming(&self) -> Vec<Forming> {
        let cp = &self.rt.cp; let g = self.ease();
        self.core.records.iter().filter_map(|r| { let tp = &cp.tpl[*cp.by_key.get(&r.tpl)? as usize]; Some(Forming { template: r.tpl, bound: r.bind, pts: r.pts, pct: self.pct(r, tp.t.tier, g), stage: r.stage, blocked: r.held.is_some() || r.blocked_dc > self.core.dc }) }).collect()
    }
    /// (divergence minute, distance in centi-points), one sample a minute, thinned when long. For the Distance page.
    pub fn distance_log(&self) -> &[(u32, u16)] { &self.core.dlog }
    /// The fingerprint of this world when it began.
    pub fn origin_signature(&self) -> &Signature { &self.core.sig0 }

    // ---------- ledger views (Director, the "Your deeds" page) ----------
    /// Decayed count (half-life 5 divergence-minutes) of your deeds. `what` NONE = any thing; `region` None = everywhere.
    pub fn tally(&self, key: &TallyKey) -> u32 { self.tally_of(key, false) }
    /// Lifetime count of the same.
    pub fn tally_total(&self, key: &TallyKey) -> u32 { self.tally_of(key, true) }
    fn tally_of(&self, key: &TallyKey, total: bool) -> u32 {
        let led = &self.core.ledger; let val = |c: &DeedCell| if total { c.total } else { c.recent() };
        match key.region {
            Some(r) if key.what.is_some() => led.regional.get(&(r, key.verb, key.what)).map(val).unwrap_or(0),
            Some(r) => led.regional.range((r, key.verb, Sym::NONE)..).take_while(|(k, _)| k.0 == r && k.1 == key.verb).map(|(_, c)| val(c)).sum(),
            None => led.of_verb(Who::You, key.verb).filter(|(t, _)| key.what.is_none() || t.key == key.what).map(|(_, c)| val(c)).sum(),
        }
    }
    /// Your n largest ledger cells by recent count: (key, recent, lifetime). `verb` None = all deeds.
    pub fn top_deeds(&self, verb: Option<Verb>, region: Option<RegionId>, n: usize) -> Vec<(TallyKey, u32, u32)> {
        let led = &self.core.ledger;
        let mut v: Vec<(TallyKey, u32, u32)> = match region {
            Some(r) => led.regional.iter().filter(|(k, _)| k.0 == r && verb.is_none_or(|x| x == k.1)).map(|(k, c)| (TallyKey { verb: k.1, what: k.2, region }, c.recent(), c.total)).collect(),
            None => led.cells.iter().filter(|(k, _)| k.0 == Who::You && verb.is_none_or(|x| x == k.1)).map(|(k, c)| (TallyKey { verb: k.1, what: k.2.key, region: None }, c.recent(), c.total)).collect(),
        };
        v.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0))); v.truncate(n); v
    }
    /// Every point ever credited to a deed. Look twice and subtract to get "new magnitude since".
    pub fn magnitude(&self) -> u64 { self.core.ledger.magnitude }
    /// True while a forming law (omen showing or further) already answers this deed, so the Director need not.
    pub fn answered(&self, verb: Verb, what: Sym) -> bool { self.core.records.iter().any(|r| r.stage.shows_omen() && r.contrib.iter().any(|c| c.verb == verb && (what.is_none() || c.what.key == what || r.bind.key == what))) }
    /// Share of villagers holding a claim, by topic, as last reported by ws-mind.
    pub fn adoption(&self, topic: Sym) -> u8 { self.core.ledger.beliefs.get(&topic).map(|b| b.adoption() as u8).unwrap_or(0) }

    // ---------- saving ----------
    pub fn save(&self) -> Vec<u8> { postcard::to_allocvec(self).unwrap_or_default() }
    /// Untrusted bytes. Everything is clamped to the caps; nothing in a file is ever run.
    pub fn load(bytes: &[u8], s: &WorldSettings) -> Result<LawState, String> {
        let mut l: LawState = postcard::from_bytes(bytes).map_err(|e| format!("law state: {e}"))?;
        l.sanitize(); l.note_settings(s); l.ensure();
        Ok(l)
    }
    /// Stable hash of everything saved.
    pub fn state_hash(&self) -> u64 { let b = self.save(); let mut h = 0xcbf2_9ce4_8422_2325u64; for x in b { h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3); } rng::mix(h) }

    /// The saved state in named pieces with a hash each: which one differs between two worlds that should be equal (torture tests).
    pub fn parts(&self) -> Vec<(&'static str, u64)> {
        fn h<T: Serialize>(v: &T) -> u64 { postcard::to_allocvec(v).unwrap_or_default().iter().fold(7, |h, x| rng::hash2(h, *x as u64)) }
        let c = &self.core; let l = &c.ledger;
        vec![("laws", h(&self.laws)), ("history", h(&self.history)), ("counters", h(&(c.dc, c.next_law, c.next_entry, c.next_serial, c.version))), ("settings", h(&(c.speed, c.wild_pct, c.day_ticks, c.classic))), ("meta", h(&c.meta)), ("records", h(&c.records)), ("queue", h(&c.queue)), ("approved", h(&c.approved)), ("notices", h(&c.notices)),
            ("gov", h(&c.gov)), ("whisper", h(&c.whisper)), ("sig0", h(&(&c.sig0, c.sig0_done))), ("dlog", h(&c.dlog)), ("custom", h(&c.custom)), ("sealed", h(&c.sealed)), ("terrain", h(&c.terrain)),
            ("ledger.cells", h(&l.cells)), ("ledger.regional", h(&l.regional)), ("ledger.named", h(&l.named)), ("ledger.beliefs", h(&l.beliefs)), ("ledger.baseline", h(&l.baseline)), ("ledger.visits", h(&l.visits)), ("ledger.fell_credit", h(&l.fell_credit)), ("ledger", h(l))]
    }

    // ---------- internals ----------
    pub(crate) fn mag(&self) -> u32 { (self.core.wild_pct as u32).clamp(60, 200) }
    pub(crate) fn wild(&self) -> u8 { wild_of(self.core.wild_pct) }
    /// Every tick, laws on or off: what a loaded world reads from its settings must be what the running one already knew.
    fn note_settings(&mut self, s: &WorldSettings) {
        let c = &mut self.core;
        c.speed = if s.rules.laws_enabled { s.change_speed_pct.min(500) } else { 0 };
        if c.wild_pct != s.change_wildness_pct { c.wild_pct = s.change_wildness_pct; c.version = c.version.wrapping_add(1); }
        c.day_ticks = s.ticks_per_day().max(2); c.classic = s.classic_valley;
    }
    fn flush_notices(&mut self, ops: &mut Vec<Op>) {
        for n in self.core.notices.drain(..) {
            ops.push(match n {
                Notice::Toast { title, text, icon } => Op::Toast { title, text, icon }, Notice::Fx { at, fx, sound, color } => Op::Fx { at, fx, color, sound }, Notice::Ripple { at, color } => Op::Ripple { at, color },
                Notice::Changed { law, status } => Op::Emit(Box::new(Event { tick: 0, pos: BlockPos::default(), actor: EntityId::NONE, kind: EventKind::LawChanged { law, status } })),
            });
        }
    }
    pub(crate) fn push_entry(&mut self, tick: u64, kind: EntryKind, title: String, text: String, cause: Cause, law: Option<LawId>, weight: u8) -> EntryId {
        self.push(HistoryEntry { id: EntryId(0), tick, kind, title: text::clean(&title, limits::NAME_LEN * 3), text: text::clean(&text, limits::LORE_LEN * 2), cause, law, believed: None, weight })
    }
    fn push(&mut self, mut e: HistoryEntry) -> EntryId {
        let id = EntryId(self.core.next_entry.max(1)); self.core.next_entry = id.0.saturating_add(1); e.id = id;
        if self.history.len() >= limits::HISTORY_ENTRIES {
            // Make room: whispers and passed omens go first, then other omens, then the oldest tenth.
            let before = self.history.len(); let mut quota = before / 10;
            for limit in [15u8, 40, 255] {
                if before - self.history.len() >= before / 10 { break; }
                self.history.retain(|h| { let drop = quota > 0 && h.law.is_none() && h.weight <= limit; if drop { quota -= 1; } !drop });
            }
            if self.history.len() >= limits::HISTORY_ENTRIES { let cut = self.history.len() / 10; self.history.drain(..cut.max(1)); }
        }
        self.history.push(e);
        id
    }
    pub(crate) fn parent_name(&self, p: Option<LawId>) -> &str { p.and_then(|id| self.law(id)).map(|l| l.name.as_str()).unwrap_or("an earlier law") }

    /// Attach templates and rebuild everything derived. Runs once after `new`, `load` or plain deserialisation.
    fn ensure(&mut self) {
        if self.rt.ready { return; }
        if !self.rt.clean { self.sanitize(); }
        let sy = Syms::default();
        let source: Vec<LawTemplate> = match &self.rt.source { Some(s) => s.as_ref().clone(), None => ws_content::content().laws.clone() };
        let mut all: Vec<LawTemplate> = source.into_iter().chain(self.core.custom.iter().cloned()).filter(|t| t.law.key.is_some() && !t.feeds.is_empty() && !t.law.key.as_str().starts_with("custom.") && !weave::is_weave(t.law.key)).chain(customs::templates(&sy)).chain(weave::templates(&sy)).collect();
        all.sort_by_key(|t| t.law.key); all.dedup_by(|a, b| a.law.key == b.law.key); all.truncate(4096);
        let mut cp = Compiled { by_verb: vec![Vec::new(); ledger::VERBS], sy, ..Compiled::default() };
        for (ti, mut t) in all.into_iter().enumerate() {
            t.feeds.truncate(8); t.gates.truncate(4); t.wild = t.wild.max(1);
            let parametric = inst::parametric(&t, &sy);
            let mut quiet = false;
            let feed_sel = t.feeds.iter().enumerate().map(|(fi, f)| {
                let key = (ti as u16, fi as u8);
                match &f.src {
                    FeedSrc::Deed(v) => { cp.by_verb[*v as usize].push(key); quiet |= *v == Verb::Idle; }
                    FeedSrc::Neglect(s) => { quiet = true; if let Some(i) = NEGLECT.iter().position(|n| *n == s.as_str()) { cp.by_neglect[i].push(key); } }
                    FeedSrc::Belief(_) => cp.by_belief.push(key), FeedSrc::LawActive(_) => cp.by_law.push(key),
                }
                let mut s = f.sel.clone(); if s.id == sy.bind { s.id = Sym::NONE; } s
            }).collect();
            cp.by_key.insert(t.law.key, ti as u16);
            let generic = t.law.key.as_str().starts_with("custom.");
            cp.tpl.push(Tpl { t, parametric, feed_sel, quiet, generic });
        }
        self.rt.cp = Arc::new(cp);
        self.rt.terrain_ix = self.core.terrain.iter().enumerate().map(|(i, t)| ((t.0, t.1), i as u32)).collect();
        self.rt.ready = true;
    }

    /// Bring untrusted or old state inside every cap. Never panics, never grows anything.
    pub(crate) fn sanitize(&mut self) {
        let c = &mut self.core;
        c.dc = c.dc.min(1 << 50); c.next_law = c.next_law.max(1); c.next_entry = c.next_entry.max(1);
        // Laws: keep what still makes sense, note what did not.
        let mut rejected = 0u32; let mut seen: Vec<LawId> = Vec::new();
        self.laws.truncate(limits::ACTIVE_LAWS);
        self.laws.retain_mut(|l| { let ok = clamp_law(l) && l.id.0 != 0 && l.id.0 < OMEN_ID_BASE && !seen.contains(&l.id); if ok { seen.push(l.id); } else { rejected += 1; } ok });
        let mut locks = 0;
        for l in &mut self.laws { c.next_law = c.next_law.max(l.id.0.saturating_add(1)); if l.status == LawStatus::Locked { locks += 1; if locks > LOCK_CAP { l.status = LawStatus::Active; } } }
        let mut meta = Vec::with_capacity(self.laws.len());
        for l in &self.laws {
            let mut m = c.meta.iter().find(|m| m.id == l.id).cloned().unwrap_or_else(|| LawMeta { id: l.id, applied: l.strength, enact_tick: l.born, first_tick: l.born, ..LawMeta::default() });
            m.applied = m.applied.min(100); m.depth = m.depth.min(8); m.quote = text::clean(&m.quote, limits::SAY_LEN); clamp_names(&mut m.names);
            meta.push(m);
        }
        c.meta = meta;
        self.history.truncate(limits::HISTORY_ENTRIES);
        for h in &mut self.history { h.title = text::clean(&h.title, limits::NAME_LEN * 3); h.text = text::clean(&h.text, limits::LORE_LEN * 2); h.weight = h.weight.min(100); h.cause.line = text::clean(&h.cause.line, limits::LORE_LEN); h.cause.actor = text::clean(&h.cause.actor, limits::NAME_LEN); h.cause.counts.truncate(4); h.cause.from.truncate(8); c.next_entry = c.next_entry.max(h.id.0.saturating_add(1)); }
        c.records.truncate(RECORD_CAP); c.records.sort_by_key(|r| (r.tpl, r.bind)); c.records.dedup_by(|a, b| (a.tpl, a.bind) == (b.tpl, b.bind));
        for r in &mut c.records { clamp_names(&mut r.names); r.quote = text::clean(&r.quote, limits::SAY_LEN); r.reverts = r.reverts.min(8); r.pts = r.pts.min(1 << 24); r.serial &= 0x0FFF_FFFF; }
        c.queue.truncate(QUEUE_CAP); c.queue.retain_mut(|q| clamp_law(&mut q.law));
        c.approved.truncate(4); c.notices.truncate(64); c.custom.truncate(CUSTOM_CAP); for t in &mut c.custom { clamp_template(t); }
        c.custom.retain(|t| t.law.key.is_some() && !t.law.name.is_empty());
        c.sealed.truncate(SEAL_CAP); c.dlog.truncate(512); c.terrain.truncate(sig::SIG_TERRAIN); if c.terrain.is_empty() { c.terrain.push((Sym::NONE, RegionId::default(), 0)); }
        let mut keys: Vec<(Sym, RegionId)> = Vec::new(); c.terrain.retain(|t| { let new = !keys.contains(&(t.0, t.1)); if new { keys.push((t.0, t.1)); } new });
        for m in &mut c.meta { m.notes.truncate(NOTE_CAP); for n in &mut m.notes { *n = text::clean(n, 200); } m.base = text::clean(&m.base, PAGE_LEN); }
        c.gov.g_fb = c.gov.g_fb.clamp(40, 100); c.gov.used = c.gov.used.min(20_000); c.gov.skipped = c.gov.skipped.min(20_000); c.gov.seen = c.gov.seen.min(20_000); c.gov.bonus = c.gov.bonus.min(20_000);
        c.ledger.sanitize(); c.whisper.sanitize(); c.sig0.sanitize();
        self.rt.clean = true;
        if rejected > 0 {
            let cause = Cause { kind: CauseKind::Origin, actor: "the file".into(), line: format!("{rejected} law{} in this world's file made no sense.", if rejected == 1 { "" } else { "s" }), ..Cause::default() };
            self.push_entry(0, EntryKind::Revert, "A law did not survive the journey".into(), "Something in this world's file could not be a law, so it was left behind. Everything else came through.".into(), cause, None, 30);
        }
    }

    // ---------- reading the tick's events ----------
    fn ingest(&mut self, w: &dyn WorldRead, events: &[Event]) {
        if events.is_empty() { return; }
        let cp = self.rt.cp.clone();
        let (mut harvested, mut planted) = (std::mem::take(&mut self.rt.harvested), std::mem::take(&mut self.rt.planted));
        harvested.clear(); planted.clear();
        for e in events { match e.kind { EventKind::Harvested { .. } => harvested.push(e.pos), EventKind::Planted { .. } => planted.push(e.pos), _ => {} } }
        for e in events {
            // a fight is a fight, whether or not anything dies of it
            if let EventKind::Hurt { species, .. } = &e.kind && e.actor == EntityId::PLAYER && w.registry().species_ix.contains_key(species) { self.core.ledger.attention.note(Verb::Kill, w.tick()); }
            match &e.kind {
                EventKind::BlockBroken { block } => self.terrain(*block, e.pos, -1), EventKind::BlockPlaced { block } => self.terrain(*block, e.pos, 1),
                EventKind::BlockChanged { from, to } => { self.terrain(*from, e.pos, -1); self.terrain(*to, e.pos, 1); continue; }
                EventKind::ConvictionSpread { topic, text, holders, of } => { self.belief(*topic, text, *holders, *of, e); continue; }
                EventKind::ClaimMade { topic, text, .. } if e.actor == EntityId::PLAYER => self.belief(*topic, text, 0, 0, e),
                _ => {}
            }
            if e.actor.is_none() && !matches!(e.kind, EventKind::PlayerDied { .. }) { continue; }
            let cx = deeds::Ctx { w, sy: &cp.sy, harvested: &harvested, planted: &planted };
            // a sentence is counted for what it says, not also for having been said
            if let EventKind::ClaimMade { topic, .. } = &e.kind && e.actor == EntityId::PLAYER && deeds::said_as(ledger::split_topic(*topic).pred) != Verb::Talk { self.core.ledger.attention.unsay(w.tick()); }
            // what changes hands in a bargain is not a present
            if let EventKind::Gave { to, .. } = &e.kind && events.iter().any(|x| x.actor == e.actor && matches!(&x.kind, EventKind::Traded { with, .. } if with == to)) { continue; }
            if let Some(d) = deeds::classify(e, &cx, &mut self.core.ledger) { self.credit(&cp, w, &d, e); }
        }
        self.rt.harvested = harvested; self.rt.planted = planted;
    }
    fn terrain(&mut self, block: Sym, pos: BlockPos, delta: i32) {
        let c = &mut self.core;
        if c.terrain.is_empty() { c.terrain.push((Sym::NONE, RegionId::default(), 0)); }
        let key = (block, RegionId::of(pos));
        let i = match self.rt.terrain_ix.get(&key) { Some(i) => *i as usize, None if c.terrain.len() < sig::SIG_TERRAIN => { c.terrain.push((key.0, key.1, 0)); self.rt.terrain_ix.insert(key, c.terrain.len() as u32 - 1); c.terrain.len() - 1 } None => 0 };
        if let Some(t) = c.terrain.get_mut(i) { t.2 = t.2.saturating_add(delta); }
    }
    fn belief(&mut self, topic: Sym, text: &str, holders: u8, of: u8, e: &Event) {
        let led = &mut self.core.ledger;
        if !led.beliefs.contains_key(&topic) {
            if led.beliefs.len() >= ledger::BELIEF_CAP { let Some(k) = led.beliefs.iter().min_by_key(|(_, b)| (b.adoption(), b.first_tick)).map(|(k, _)| *k) else { return }; led.beliefs.remove(&k); }
            let t = ledger::split_topic(topic);
            led.beliefs.insert(topic, ledger::Belief { pred: t.pred, subject: t.subject, rest: t.rest, holders: 0, of: 0, text: text::clean(text, 120), first_tick: e.tick, yours: false });
        }
        if let Some(b) = led.beliefs.get_mut(&topic) {
            if of > 0 { b.holders = holders.min(of); b.of = of; }
            if e.actor == EntityId::PLAYER { b.yours = true; }
            if b.text.is_empty() { b.text = text::clean(text, 120); }
        }
    }

    /// One deed: into the ledger, toward a whisper, and into every template it feeds.
    fn credit(&mut self, cp: &Arc<Compiled>, w: &dyn WorldRead, d: &Deed, e: &Event) {
        self.rt.fed.clear();
        let (tick, dc, reg) = (w.tick(), self.core.dc, w.registry());
        let novel = self.core.ledger.add(d.who, d.verb, d.what, d.n, d.pos, tick);
        if d.who == Who::You {
            let led = &mut self.core.ledger; led.attention.note(d.verb, tick);
            use Verb::*;
            match d.verb {
                Talk | Claim | Give | Trade => led.touch(0, dc), Harvest | Plant => { if reg.block_by_key(d.what.key).is_some_and(|b| b.tags.contains(&cp.sy.crop)) { led.touch(1, dc); } }
                Feed => { if led.neglect[2].exists { led.touch(2, dc); } led.touch_named(7, d.what.key, dc); } Tame => { led.touch(2, dc); led.touch_named(7, d.what.key, dc); }
                Sleep => led.touch(3, dc), Place => {
                    if led.bed.is_some_and(|b| b.dist2(d.pos) <= 32 * 32) { led.touch(3, dc); }
                    if led.named.contains_key(&(6, d.what.key)) { led.touch_named(6, d.what.key, dc); }
                }
                Kill => led.touch_named(7, d.what.key, dc), Fuse | Describe => led.touch_named(6, d.what.key, dc), _ => {}
            }
            self.whisper_offer(d, e);
        }
        let base = deeds::base_pts(d.verb) as u64;
        if base == 0 { return; }
        let mut pts = base * (d.n as u64 + novel as u64) * d.extra as u64 / 100;
        if d.verb == Verb::Kill && d.what.kind == ThingKind::Creature {
            let pop = w.count_species(d.what.key);
            let led = &mut self.core.ledger;
            if !led.baseline.contains_key(&d.what.key) && led.baseline.len() < ledger::BASELINE_CAP { led.baseline.insert(d.what.key, pop.saturating_add(d.n)); }
            if let Some(&b) = led.baseline.get(&d.what.key) && b > 0 { pts = pts * (100 + 200 * (b.saturating_sub(pop)) as u64 / b as u64).clamp(100, 300) / 100; }
        }
        let witnessed = d.who == Who::You && matches!(d.verb, Verb::Kill | Verb::Hurt | Verb::Fell | Verb::Burn | Verb::Steal | Verb::Break | Verb::Cast | Verb::Miscast | Verb::Fuse | Verb::Describe) && self.witness(w, d.pos, tick).0;
        if witnessed { pts = pts * 150 / 100; }
        if d.who == Who::Folk { pts /= 4; }
        if matches!(w.settings().mode, GameMode::Creative) && matches!(d.verb, Verb::Dig | Verb::Place) { pts /= 4; }
        self.core.ledger.magnitude = self.core.ledger.magnitude.saturating_add(pts);
        let boost = if self.core.gov.first_law_tick.is_none() { FIRST_BOOST } else { 100 };
        let wild = self.wild();
        for &(ti, fi) in &cp.by_verb[d.verb as usize] {
            let tp = &cp.tpl[ti as usize];
            if tp.t.wild > wild || !self.matches(cp, ti, fi, d.what, reg) { continue; }
            if tp.parametric && d.what.key.is_none() { continue; }
            let bind = if tp.parametric { d.what } else { Thing::default() };
            let p = (pts * tp.t.feeds[fi as usize].pts_pct as u64 / 100 * boost / 100).min(1 << 20) as u32;
            // A feed that asks for one named thing keeps that thing in the cause ("placed 3 scarecrows", not "placed 3 blocks").
            let about = if !tp.parametric && tp.feed_sel[fi as usize].id.is_some() { d.what } else { bind };
            let c = Contrib { who: d.who, verb: d.verb, what: about, sub: SUB_NONE, pts: p, count: d.n };
            self.feed(cp, ti, bind, c, d.pos, w, None);
            let seen_by = self.rt.witness.2;
            if witnessed && let Some(r) = self.record_mut(tp.t.law.key, bind) { r.witness = seen_by; }
        }
    }
    fn matches(&mut self, cp: &Compiled, ti: u16, fi: u8, what: Thing, reg: &Registry) -> bool {
        if let Some(m) = self.rt.matches.get(&(ti, fi, what)) { return *m; }
        let sel = &cp.tpl[ti as usize].feed_sel[fi as usize];
        let (kind, tags, props) = deeds::facts(reg, what, &cp.sy);
        let m = sel.matches(kind, what.key, tags, &props);
        if self.rt.matches.len() < 8192 { self.rt.matches.insert((ti, fi, what), m); }
        m
    }
    /// Was a villager close enough to see it? One look per tick.
    fn witness(&mut self, w: &dyn WorldRead, pos: BlockPos, tick: u64) -> (bool, EntityId) {
        if self.rt.witness.0 != tick || tick == 0 {
            let mut near = std::mem::take(&mut self.rt.scratch); near.clear();
            w.near(pos.center(), 16.0, 8, &mut near);
            let who = near.iter().find(|i| i.kind == Kinds::VILLAGER).map(|i| i.id);
            self.rt.witness = (tick, who.is_some(), who.unwrap_or(EntityId::NONE));
            near.clear(); self.rt.scratch = near;
        }
        (self.rt.witness.1, self.rt.witness.2)
    }

    /// Once a second: who is near you, where you are, and whether tonight counts as spent outdoors.
    fn sample(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some(p) = w.entity(EntityId::PLAYER) else { return };
        let (dc, pos, sy) = (self.core.dc, BlockPos::from_vec(p.pos), self.rt.cp.sy);
        let mut near = std::mem::take(&mut self.rt.scratch); near.clear();
        w.near(p.pos, 16.0, 16, &mut near);
        let led = &mut self.core.ledger; led.attention.second(w.tick());
        let mut folk = false; let mut speaker = EntityId::NONE;
        for i in &near {
            if i.id == EntityId::PLAYER { continue; }
            let d2 = (i.pos - p.pos).length_squared();
            if i.kind == Kinds::VILLAGER {
                folk |= d2 <= 36.0;
                if speaker.is_none() { speaker = i.id; }
                continue;
            }
            if i.owner == EntityId::PLAYER && d2 <= 64.0 { led.touch(2, dc); }
            if led.named.contains_key(&(6, i.species)) { if d2 <= 64.0 { led.touch_named(6, i.species, dc); } } else if d2 <= 256.0 && i.kind == Kinds::CREATURE && i.species != sy.villager { led.touch_named(7, i.species, dc); }
        }
        near.clear(); self.rt.scratch = near;
        led.folk_near = if folk { led.folk_near.saturating_add(1) } else { 0 };
        if led.folk_near >= 5 || (!led.neglect[0].exists && w.settings().villager_count > 0) { led.touch(0, dc); }
        // Regions: staying put for an hour is its own kind of neglect.
        let region = RegionId::of(pos);
        if led.region != Some(region) {
            let fresh = led.visits.get(&region).is_none_or(|last| dc.saturating_sub(*last) >= 60 * DC_MIN);
            if fresh || !led.neglect[5].exists { led.touch(5, dc); }
            if !led.visits.contains_key(&region) && led.visits.len() >= ledger::VISIT_CAP && let Some(old) = led.visits.iter().min_by_key(|(_, t)| **t).map(|(k, _)| *k) { led.visits.remove(&old); }
            led.region = Some(region);
        }
        led.visits.insert(region, dc);
        // Nights: two minutes under the sky is enough to say you were out.
        let (day_ticks, tick) = (self.core.day_ticks, w.tick());
        let night = tick % day_ticks >= day_ticks / 2;
        if night {
            if !led.was_night { led.was_night = true; led.night_out = 0; led.night_of = tick / day_ticks; }
            if w.surface_y(pos.x, pos.z).is_none_or(|y| pos.y >= y - 2) { led.night_out += 20; }
        } else if led.was_night {
            led.was_night = false;
            if led.night_out >= 2400 { led.touch(4, dc); } else { if !led.neglect[4].exists { led.neglect[4] = ledger::Neg { exists: true, since_dc: dc, touch_dc: dc }; } self.missed_night(w); }
        }
        // A villager says out loud what is forming, once, when one is close enough to be heard.
        if !speaker.is_none() && let Some(i) = self.core.records.iter().position(|r| r.murmur_due && r.stage.shows_omen()) {
            let cp = self.rt.cp.clone(); let r = &mut self.core.records[i]; r.murmur_due = false;
            if let Some(&ti) = cp.by_key.get(&r.tpl) { let line = inst::cap_first(&inst::fill(&cp.tpl[ti as usize].t.murmur, &r.names, false)); if !line.is_empty() { ops.push(Op::Speech { who: speaker, text: text::clean(&line, limits::SAY_LEN), mood: Mood::Curiosity, reply: false }); } }
        }
    }

    /// The (template, thing) pressure record, if one exists.
    pub(crate) fn record_ix(&self, tpl: Sym, bind: Thing) -> Result<usize, usize> { self.core.records.binary_search_by(|r| (r.tpl, r.bind).cmp(&(tpl, bind))) }
    pub(crate) fn record_mut(&mut self, tpl: Sym, bind: Thing) -> Option<&mut Record> { let i = self.record_ix(tpl, bind).ok()?; self.core.records.get_mut(i) }

    /// Add pressure to one template for one bound thing. `c.pts` is what the deed is worth before the per-minute cap;
    /// `c.count` is always counted in full, so causes report real numbers even when points were capped.
    pub(crate) fn feed(&mut self, cp: &Compiled, ti: u16, bind: Thing, c: Contrib, pos: BlockPos, w: &dyn WorldRead, parent: Option<LawId>) {
        let tp = &cp.tpl[ti as usize]; let key = tp.t.law.key;
        let (tick, dc) = (w.tick(), self.core.dc);
        if self.core.sealed.contains(&(key, bind)) { return; }
        let first = self.core.gov.first_law_tick.is_none();
        // A raid or a taming is over in a minute and thought about for ten: it may count for more at once than a minute's chopping.
        let cap = if first { FIRST_MINUTE_CAP } else { MINUTE_CAP } * if c.sub == SUB_NONE && matches!(c.verb, Verb::Steal | Verb::Tame) { 2 } else { 1 };
        // Already a law for this thing: it grows stronger instead.
        if let Some(i) = self.laws.iter().zip(&self.core.meta).position(|(l, m)| (m.tpl == key || m.stages.contains(&key)) && m.bind == bind && matches!(l.status, LawStatus::Active | LawStatus::Locked)) {
            let target = (i as u32 + 1, Sym::NONE, Thing::default());
            if self.rt.fed.contains(&target) { return; }
            self.rt.fed.push(target);
            let tier = self.core.meta[i].tier; self.strengthen(i, tier, c, cap, tick); return;
        }
        if self.rt.fed.contains(&(0, key, bind)) { return; }
        self.rt.fed.push((0, key, bind));
        let i = match self.record_ix(key, bind) {
            Ok(i) => i,
            Err(at) => {
                let mut at = at;
                if self.core.records.len() >= RECORD_CAP {
                    // Full: the faintest rumour makes way, or the newcomer is dropped.
                    let Some(out) = self.core.records.iter().enumerate().filter(|(_, r)| r.stage == Stage::Dormant && r.reverts == 0 && r.blocked_dc <= dc && r.pts < c.pts.max(1)).min_by_key(|(_, r)| r.pts).map(|(i, _)| i) else { return };
                    self.core.records.remove(out); if out < at { at -= 1; }
                }
                let serial = self.core.next_serial & 0x0FFF_FFFF; self.core.next_serial = serial + 1;
                self.core.records.insert(at, Record { tpl: key, bind, names: inst::names(w.registry(), bind), serial, ..Record::default() });
                at
            }
        };
        let theta = THETA[tp.t.tier as usize] as u64 * 100 / self.core.speed.max(1) as u64;
        let r = &mut self.core.records[i];
        if r.blocked_dc > dc { return; }
        if r.contrib.is_empty() { r.first_tick = tick; r.win_tick = tick; r.win_pts = 0; }
        if tick.saturating_sub(r.win_tick) >= 1200 { r.win_tick = tick; r.win_pts = 0; }
        // A missed night arrives once a day in one piece: it is not rate-limited, and it must not fade before the next night can add to it.
        let nightly = c.sub == 4;
        let add = if nightly { c.pts } else { c.pts.min(cap.saturating_sub(r.win_pts)) }.min(((theta * 2).max(1) as u32).saturating_sub(r.pts));
        if !nightly { r.win_pts += add; }
        r.pts += add; r.fed_dc = if nightly { dc + self.core.day_ticks.saturating_mul(self.core.speed as u64) * 5 / 4 } else { dc.max(r.fed_dc) };
        if r.parent.is_none() { r.parent = parent; }
        merge_contrib(&mut r.contrib, &mut r.other_pts, Contrib { pts: add, ..c });
        if add > 0 { let wgt = add as i64; r.sx += pos.x as i64 * wgt; r.sy += pos.y as i64 * wgt; r.sz += pos.z as i64 * wgt; r.sw += add as u64; }
    }

    /// Compare the world with where it began; lean on the governor when it is drifting too slowly or too fast.
    fn feedback(&mut self, w: &dyn WorldRead) {
        let dc = self.core.dc;
        if !self.core.sig0_done { self.core.sig0 = self.signature(w); self.core.sig0.laws.clear(); self.core.sig0.dials.clear(); self.core.sig0.props.clear(); self.core.sig0.terrain.clear(); self.core.sig0.beliefs.clear(); self.core.sig0_done = true; }
        let now = self.signature(w);
        let d = distance_centi(&now, &self.core.sig0);
        let target = target_centi(dc / DC_MIN);
        let g = &mut self.core.gov;
        g.d_now = d as u16;
        if g.first_law_tick.is_some() {
            if d * 10 < target * 8 {
                g.g_fb = ((g.g_fb as u32 * 85 / 100) as u8).max(40);
                if dc.saturating_sub(g.last_bonus_dc) >= 30 * DC_MIN { g.bonus = g.bonus.saturating_add(1); g.last_bonus_dc = dc; }
            } else { g.g_fb = (g.g_fb + 5).min(100); }
            // Only a world well ahead of the curve is held back: early on, one law and a good hunt already overshoot a target of 3.
            // Herds that moved and ground that burnt count as distance too, so it never costs a law that is due.
            g.hold = d * 4 > target * 5 && d > target + 1000 && g.used >= g.seen;
        }
        let m = (dc / DC_MIN) as u32;
        if self.core.dlog.last().is_none_or(|l| l.0 != m) { self.core.dlog.push((m, d as u16)); }
        if self.core.dlog.len() >= 512 { let mut i = 0; self.core.dlog.retain(|_| { i += 1; i % 2 == 0 }); }
    }
}

pub(crate) fn merge_contrib(list: &mut ArrayVec<Contrib, 4>, other: &mut u32, c: Contrib) {
    if let Some(x) = list.iter_mut().find(|x| x.who == c.who && x.verb == c.verb && x.what == c.what && x.sub == c.sub) {
        x.pts = x.pts.saturating_add(c.pts);
        x.count = if c.sub == SUB_BELIEF { c.count } else { x.count.saturating_add(c.count) };
    } else if list.try_push(c).is_err() { *other = other.saturating_add(c.pts); }
}
fn clamp_names(n: &mut Names) { for s in [&mut n.s, &mut n.ss, &mut n.u, &mut n.uu] { *s = text::clean(s, limits::NAME_LEN + 8); } }
/// Registry-free clamp of an untrusted law. False when nothing usable is left.
pub(crate) fn clamp_law(l: &mut Law) -> bool {
    l.name = text::clean(&l.name, limits::NAME_LEN); l.text = text::clean(&l.text, limits::LORE_LEN);
    l.rules.truncate(limits::RULES_PER_LAW); l.mods.truncate(limits::MODS_PER_LAW); l.dials.truncate(limits::DIALS_PER_LAW); l.tags.truncate(8); l.replaces.truncate(8);
    for r in &mut l.rules { r.rule.chance = r.rule.chance.min(10_000); r.rule.budget.cap = r.rule.budget.cap.clamp(1, limits::BUDGET_CAP); r.rule.budget.regen = r.rule.budget.regen.min(limits::BUDGET_REGEN); if let Trigger::Every { ticks } = &mut r.rule.on { *ticks = (*ticks).max(limits::MIN_EVERY); } }
    l.rules.retain(|r| !r.rule.effects.is_empty());
    for m in &mut l.mods { m.v = m.v.min(100); }
    for d in &mut l.dials { d.v = validate::clamp_dial(d.dial, d.v); }
    l.strength = l.strength.min(100);
    l.cause.actor = text::clean(&l.cause.actor, limits::NAME_LEN); l.cause.line = text::clean(&l.cause.line, limits::LORE_LEN); l.cause.counts.truncate(4); l.cause.from.truncate(8);
    for c in &mut l.cause.counts { c.0 = text::clean(&c.0, limits::NAME_LEN); }
    l.key.is_some() && !l.name.is_empty() && !(l.rules.is_empty() && l.mods.is_empty() && l.dials.is_empty())
}
fn clamp_template(t: &mut LawTemplate) {
    clamp_law(&mut t.law);
    t.omen = text::clean(&t.omen, limits::LORE_LEN); t.murmur = text::clean(&t.murmur, limits::SAY_LEN); t.omen_rules.truncate(limits::RULES_PER_LAW); t.feeds.truncate(8); t.gates.truncate(4); t.wild = t.wild.clamp(1, 4);
    for f in &mut t.feeds { f.pts_pct = f.pts_pct.min(400); }
}
