//! Hidden storyteller. Design: docs/design/director.md. Notes: docs/build/director.md.
//! Every event is a template bound to things the player already did, announced by omens, recorded with its cause.
//! Integer maths only, RNG = `Rng::new(seed, tick, 0xD1, salt)`. Work is staggered over a 100-tick beat.
#[macro_use] #[path = "director_defs.rs"] pub mod defs;
#[path = "director_deeds.rs"] pub mod deeds;
#[path = "director_grammar.rs"] pub mod grammar;
#[path = "director_rails.rs"] pub mod rails;
#[path = "director_compose.rs"] pub mod compose;
#[path = "director_bind.rs"] mod bind;
#[path = "director_run.rs"] mod run;
#[cfg(test)] #[path = "director_tests.rs"] mod tests;

use defs::*;
use serde::{Deserialize, Serialize};
use ws_types::*;

pub const BEAT: u64 = 100;
const ENTITY: u64 = 0xD1;
const NOVELTY_WINDOW: u64 = 72_000;
const TABOO_REPEAT: u64 = 24_000;
const TABOO_REVERT: u64 = 72_000;
const TABOO_TOLD: u64 = 480_000;
const DP_CAP: u32 = 20_000;
/// Quarrels the village can carry at once.
const MAX_FEUDS: usize = 2;
const VETO_REST: u64 = 12_000;
/// One event in this many may be a tale.
const LEGEND_SHARE: u32 = 8;
pub(crate) const MAX_STRANGERS: u8 = 8;
/// A count worth exaggerating.
pub(crate) const BIG: u32 = 10;

plain!(DPhase { Calm, Build, Peak, Release } default Calm);
plain!(Stage { Seeded, Omen, Active, Aftermath } default Seeded);
plain!(Outcome { Recorded, Averted, Faded } default Recorded);
plain!(FeudStage { Slight, Cold, Open, Reckoning, Settled } default Slight);

/// What a template was bound to. Plain values, so a binding is cheap to copy and to compare.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bindings {
    pub place: RegionId, pub has_place: bool, pub at: BlockPos, pub species: Sym, pub other: Sym, /** victim */ pub a: EntityId, /** actor */ pub b: EntityId, pub belief: Sym,
    /// Id of a past or pending event.
    pub past: u32, pub law: Option<LawId>, pub law_key: Sym, pub thing: Thing, pub ch: Option<Channel>, pub mark: Sym,
    /// The counted deeds behind it, when they began, and the earlier entries it grew out of.
    pub count: u32, pub when: u64, pub from: Option<EntryId>, pub from2: Option<EntryId>,
}
impl Bindings {
    /// No cause, no event.
    pub fn has_cause(&self) -> bool { self.count > 0 || self.from.is_some() || self.law.is_some() }
    /// What an event is about, leaving out the people it happens to involve.
    pub fn subject(&self, template: Sym, with_place: bool) -> u64 {
        let mut h = template.stable_hash();
        for v in [if self.has_place && with_place { rng::hash_pos(1, self.place.x, 0, self.place.z) } else { 0 }, self.species.stable_hash(), self.belief.stable_hash(), self.past as u64, self.thing.key.stable_hash(), self.mark.stable_hash()] { h = rng::hash2(h, v); }
        h
    }
    /// What may not repeat soon. Tales are keyed by their subject alone: the same ghost story is the same whoever tells it.
    pub fn taboo_key(&self, t: &EventTemplate) -> u64 { if t.kind == EvKind::Legend && self.past == 0 { self.subject(t.id, true) } else { self.key(t.id) } }
    pub fn key(&self, template: Sym) -> u64 {
        let mut h = template.stable_hash();
        // A tale about one event is the same tale whoever tells it.
        if self.past != 0 { return rng::hash2(h, self.past as u64); }
        for v in [if self.has_place { rng::hash_pos(1, self.place.x, 0, self.place.z) } else { 0 }, self.species.stable_hash(), self.other.stable_hash(), self.a.0 as u64, self.b.0 as u64, self.belief.stable_hash(), self.past as u64, self.law_key.stable_hash(), self.thing.key.stable_hash(), self.mark.stable_hash()] { h = rng::hash2(h, v); }
        h
    }
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct EventInstance {
    pub id: u32, pub template: Sym, pub stage: Stage, pub stage_start: u64, /** Index of the current omen. */ pub omen: u8, pub bind: Bindings, pub cause: Cause,
    pub warned_ticks: u32, pub postponed: u8, pub scale: u8, pub seeded: u64, pub last_near: u64, pub hold: u64,
    pub avert: u32, pub avert_bits: u8, pub quiet_from: u64,
    /// The current omen's cue or line reached the world; omens in words delivered so far; a warning named the player's base.
    pub delivered: bool, pub words: u8, pub base_named: bool, pub ready: bool, pub faded: bool, pub prophesied: bool,
    /// Personality it was seeded under; it finishes under that one.
    pub persona: DirectorKind,
    pub step: u8, pub tries: u8, /** Where its founders or stamp went. */ pub site: BlockPos, pub law_key: Sym, pub law: Option<LawId>, pub made: Sym, pub founders: u8, pub name: String, pub believed: Option<String>, pub title: String,
    pub entry: Option<EntryId>, pub main: Option<EntryId>, pub bind_key: u64, pub reverted: bool,
}
/// A finished event, kept so later events can grow out of it.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Past {
    pub id: u32, pub template: Sym, pub kind: EvKind, pub tier: EvTier, pub outcome: Outcome, pub tick: u64, pub entry: Option<EntryId>, pub bind: Bindings,
    pub law_key: Sym, pub law: Option<LawId>, pub made: Sym, pub title: String, pub tags: ArrayVec<Sym, 8>, pub reverted: bool, pub harmful: bool, /** Faded: a villager still owes the player the news. */ pub missed: bool, pub count: u32, /** `Bindings::key` as it was when seeded. */ pub bind_key: u64, /** An entry somebody else wrote (a divergence law, a birth): tales may be told about it. */ pub foreign: bool,
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Feud { pub id: u32, pub template: Sym, pub a: EntityId, pub b: EntityId, /** Species at war, when it is not between people. */ pub sa: Sym, pub sb: Sym, pub stage: FeudStage, pub cause: Cause, pub started: u64, pub last_step: u64, pub at: BlockPos, pub bits: u8, pub by_player: bool, pub entry: Option<EntryId>,
    /// Progress of the template's own levers: end it, worsen it, profit from it.
    pub worse_told: bool, pub mend: u32, pub mend_bits: u8, pub worsen: u32, pub worsen_bits: u8, pub profit: u32, pub profit_bits: u8, pub profited: bool, pub thing: Thing }
/// A chain of events that share a species, place, villager or law.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Thread { pub root: Option<EntryId>, pub events: ArrayVec<u32, 6>, pub heat: u8, pub last_tick: u64, pub species: Sym, pub place: RegionId, pub has_place: bool, pub a: EntityId, pub law_key: Sym }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct TStat { pub id: Sym, pub last: u64, pub total: u16, pub recent: ArrayVec<u64, 4>, /** A failed appetite roll: do not ask again before this tick. */ pub sleep: u64, /** Binding and count of the last firing: the same cause must have grown before it fires again. */ pub last_key: u64, pub last_count: u32 }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Made { pub key: Sym, pub parent: Sym, pub law_key: Sym, pub law: Option<LawId>, pub born: u64, pub reverted: bool, pub at: BlockPos, pub event: u32 }
/// What the Director sensed about the player this beat.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Probe { pub ok: bool, pub pos: BlockPos, pub hp: u8, pub hungry: bool, pub hostiles: u8, pub items: u8, pub night_out: bool, pub near_v: [EntityId; 3], pub near_n: u8 }
/// An entry sent to the book whose id is not known yet.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Await { pub event: u32, pub hash: u64, pub main: bool, pub tick: u64 }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Director {
    pub personality: DirectorKind, pub phase: DPhase, pub phase_start: u64, pub tension: u8, pub boredom: u8,
    /// Drama points in hundredths.
    pub dp: u32,
    pub threads: ArrayVec<Thread, 8>, pub instances: ArrayVec<EventInstance, 13>, pub stats: Vec<TStat>, /** Penalty points per kind, 25 per revert. */ pub veto: [u8; 5], pub species_made: u8, pub last_species: Option<u64>, pub next_event: u32,
    pub pending: u32, pub peak_event: u32, pub peak_done: bool, pub tier_last: [u64; 4], pub tier_any: [bool; 4],
    pub feuds: ArrayVec<Feud, 6>, pub past: Vec<Past>, pub taboo: ArrayVec<(u64, u64), 48>, pub made: ArrayVec<Made, 24>, pub legends: ArrayVec<(Sym, u32, u64), 6>,
    pub deeds: deeds::Deeds, pub probe: Probe, pub press: [u8; 12], pub press_at: [RegionId; 12],
    pub entry_cursor: Option<u32>, pub awaiting: ArrayVec<Await, 16>, pub last_entry_tick: u64, pub any_story: bool, pub any_turn: bool, pub g1: bool, pub g2: bool, pub prehistory: bool,
    pub title: String, pub renown: Sym, pub proposed_now: u8, pub last_hp: u8, pub averting: bool, /** a law of the player's own is showing its omen: the first Turn is on its way without help */ pub looms: bool, pub harm_last: Option<u64>, /** After a missed veto roll a whole kind rests until this tick. */ pub kind_sleep: [u64; 5],
    /// Lowest and highest villager id seen (names of the authored villagers, arrivals of strangers), strangers brought, names waiting for their bodies.
    pub retire: ArrayVec<Sym, 4>, pub first_villager: u32, pub last_villager: u32, pub strangers: u8, pub arrivals: ArrayVec<String, 4>,
    #[serde(skip)] scratch: Vec<EntityInfo>,
}

pub(crate) fn speed_pct(s: &WorldSettings) -> u64 { (s.change_speed_pct as u64).clamp(25, 400) }
/// 0..=100 from the "how wild" option; Classic (100 %) reads as 50.
pub(crate) fn wildness(s: &WorldSettings) -> u32 { (s.change_wildness_pct as u32 / 2).min(100) }
/// Warned ticks an event needs before it may go Active at full scale.
pub(crate) fn omen_need(t: &EventTemplate, p: &Persona) -> u32 { TIER_OMEN[t.tier.ix()] * p.omen_x.max(100) / 100 }
pub(crate) fn flat2(a: BlockPos, b: BlockPos) -> i64 { let (x, z) = ((a.x - b.x) as i64, (a.z - b.z) as i64); x * x + z * z }
fn entry_hash(title: &str, text: &str, tick: u64) -> u64 { rng::hash2(rng::hash2(rng::hash_str(title), rng::hash_str(text)), tick) }

#[derive(Clone, Copy, PartialEq)] enum Pick { Regular, Whisper, Turn }

impl Director {
    pub fn new(s: &WorldSettings) -> Self { let mut d = Director { personality: s.director, next_event: 1, ..Default::default() }; d.align(); d }

    /// Once per tick, after the law step. Reads the world, asks for changes through ops.
    pub fn step(&mut self, w: &dyn WorldRead, law: &crate::LawState, events: &[Event], ops: &mut Vec<Op>) {
        for ev in events { self.deeds.observe(w, ev); self.observe(w, ev); }
        match w.tick() % BEAT { 0 => self.beat_sense(w, law, ops), 20 => self.beat_pressure(w), 40 => self.beat_choose(w), 60 => self.beat_advance(w, ops), 80 => self.beat_feuds(w, ops), _ => {} }
    }
    pub fn tension(&self) -> u8 { self.tension }
    pub fn phase(&self) -> DPhase { self.phase }
    /// The player's earned title ("the Stump-Maker"), "" before the first.
    pub fn player_title(&self) -> &str { &self.title }
    pub fn feuds(&self) -> &[Feud] { &self.feuds }
    /// Events in the making: (template, stage, warned ticks, needed ticks).
    pub fn live(&self) -> impl Iterator<Item = (Sym, Stage, u32, u32)> + '_ { let lib = library(); self.instances.iter().map(move |i| (i.template, i.stage, i.warned_ticks, lib.template(i.template).map(|t| omen_need(t, &persona(i.persona))).unwrap_or(0))) }
    /// Fingerprint of the whole state, for replay checks.
    pub fn state_hash(&self) -> u64 { postcard::to_allocvec(self).map(|b| b.chunks(8).fold(0x5EED, |h, c| { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); rng::hash2(h, u64::from_le_bytes(x)) })).unwrap_or(0) }
    /// After loading: drop what the shipped content no longer knows.
    pub fn sanitize(&mut self) {
        let lib = library(); self.instances.retain(|i| lib.template(i.template).is_some()); self.feuds.retain(|f| f.stage != FeudStage::Settled); self.dp = self.dp.min(DP_CAP); self.tension = self.tension.min(100); self.boredom = self.boredom.min(100);
        if self.pending != 0 && !self.instances.iter().any(|i| i.id == self.pending) { self.pending = 0; } self.align();
    }
    fn align(&mut self) {
        let lib = library();
        if self.stats.len() == lib.templates.len() && self.stats.iter().zip(&lib.templates).all(|(s, t)| s.id == t.id) { return; }
        let old = std::mem::take(&mut self.stats);
        self.stats = lib.templates.iter().map(|t| old.iter().find(|s| s.id == t.id).cloned().unwrap_or(TStat { id: t.id, ..Default::default() })).collect();
    }
    pub(crate) fn next_id(&mut self) -> u32 { self.next_event = self.next_event.max(1); let id = self.next_event; self.next_event += 1; id }

    // ---------- every tick ----------
    fn observe(&mut self, w: &dyn WorldRead, ev: &Event) {
        use EventKind::*;
        match &ev.kind {
            LawBorn { law, key } => {
                let mut mine = false;
                for i in &mut self.instances { if i.law_key == *key && i.law.is_none() { i.law = Some(*law); mine = true; } }
                for p in self.past.iter_mut().rev().take(8) { if p.law_key == *key && p.law.is_none() { p.law = Some(*law); mine = true; } }
                for m in &mut self.made { if m.law_key == *key && m.law.is_none() { m.law = Some(*law); mine = true; } }
                if !mine { self.any_turn = true; }
            }
            LawChanged { law, status: LawStatus::Reverted } => self.on_reverted(*law, ev.tick, ev.actor == EntityId::PLAYER),
            _ => {}
        }
        if self.averting || !self.feuds.is_empty() { self.observe_counter(w, ev); }
    }
    /// A law of ours ended. When the player threw it back: learn it, never repeat it soon. (Laws that only gave way to another are not a veto.)
    fn on_reverted(&mut self, law: LawId, tick: u64, by_player: bool) {
        let lib = library();
        for m in &mut self.made { if m.law == Some(law) && !m.reverted { m.reverted = true; let _ = self.retire.try_push(m.key); } }
        let mut hit: Option<(EvKind, u64, u32)> = None;
        if let Some(p) = self.past.iter_mut().find(|p| p.law == Some(law) && !p.reverted) { p.reverted = true; hit = Some((p.kind, p.bind_key, p.id)); }
        else if let Some(i) = self.instances.iter_mut().find(|i| i.law == Some(law) && !i.reverted) && let Some(t) = lib.template(i.template) { i.reverted = true; hit = Some((t.kind, i.bind_key, i.id)); }
        let Some((kind, key, id)) = hit else { return };
        for f in &mut self.feuds { if f.id == id { f.stage = FeudStage::Settled; } }
        if !by_player { return; }
        self.veto[kind.ix()] = self.veto[kind.ix()].saturating_add(25).min(100);
        self.add_taboo(key, tick + TABOO_REVERT);
    }
    pub(crate) fn add_taboo(&mut self, key: u64, until: u64) {
        if let Some(t) = self.taboo.iter_mut().find(|t| t.0 == key) { t.1 = t.1.max(until); return; }
        if self.taboo.is_full() { let old = self.taboo.iter().enumerate().min_by_key(|(_, t)| t.1).map(|(i, _)| i).unwrap_or(0); self.taboo.swap_remove(old); }
        self.taboo.push((key, until));
    }
    pub(crate) fn is_taboo(&self, key: u64, tick: u64) -> bool { self.taboo.iter().any(|t| t.0 == key && t.1 > tick) }

    // ---------- beat 0: tension, boredom, drama points ----------
    fn beat_sense(&mut self, w: &dyn WorldRead, law: &crate::LawState, ops: &mut Vec<Op>) {
        let tick = w.tick(); let s = w.settings(); self.personality = s.director; self.align();
        if !self.prehistory {
            self.prehistory = true; self.write_prehistory(w, ops);
            // One wide look at the start: who lives here.
            if let Some(p) = w.entity(EntityId::PLAYER) { self.scratch.clear(); w.near(p.pos, 256.0, 256, &mut self.scratch); for e in self.scratch.iter().filter(|e| e.kind == Kinds::VILLAGER) { if self.first_villager == 0 || e.id.0 < self.first_villager { self.first_villager = e.id.0; } self.last_villager = self.last_villager.max(e.id.0); } }
        }
        if let Some(p) = w.entity(EntityId::PLAYER) {
            let pos = BlockPos::from_vec(p.pos); let mut pr = Probe { ok: true, pos, hp: p.hp_pct, hungry: p.hunger_pct < 30 && s.rules.hunger, ..Default::default() };
            self.scratch.clear(); w.near(p.pos, 32.0, 48, &mut self.scratch);
            for e in &self.scratch {
                if e.id == EntityId::PLAYER { continue; } let ep = BlockPos::from_vec(e.pos);
                if e.kind == Kinds::CREATURE { if ep.dist2(pos) <= 576 && ((e.goal == GoalKind::Attack && e.target == EntityId::PLAYER) || (e.props.get(Prop::Aggressive) >= 60 && s.mode != GameMode::Peaceful)) { pr.hostiles = (pr.hostiles + 1).min(4); } }
                else if e.kind == Kinds::ITEM { pr.items = pr.items.saturating_add(1); }
                else if e.kind == Kinds::VILLAGER {
                    if (pr.near_n as usize) < 3 && ep.dist2(pos) <= 576 { pr.near_v[pr.near_n as usize] = e.id; pr.near_n += 1; }
                    // A face newer than any seen before: the stranger whose name has been waiting.
                    let new = e.id.0 > self.last_villager && self.last_villager != 0; self.last_villager = self.last_villager.max(e.id.0); if self.first_villager == 0 { self.first_villager = e.id.0; }
                    if let Some(p) = self.deeds.person(e.id, e.species, ep, tick) && new && !self.arrivals.is_empty() { p.name = self.arrivals.remove(0); }
                }
            }
            pr.night_out = w.time_of_day() >= 0.5 && w.surface_y(pos.x, pos.z).is_none_or(|y| pos.y + 2 >= y);
            let hurt = (self.deeds.last_hurt > 0 && tick.saturating_sub(self.deeds.last_hurt) < 200) || p.hp_pct + 5 < self.last_hp; self.last_hp = p.hp_pct;
            let severity = self.instances.iter().filter(|i| i.stage == Stage::Active).filter_map(|i| library().template(i.template)).map(|t| match t.tier { EvTier::U => 2, EvTier::T if t.is_harmful() => 1, _ => 0 }).max().unwrap_or(0);
            let raw = (40 * (100 - pr.hp.min(100) as i32) / 100 + 25 * pr.hostiles as i32 / 4 + 15 * pr.night_out as i32 + 10 * pr.hungry as i32 + 20 * hurt as i32 + 15 * severity).min(100);
            self.tension = (self.tension as i32 + (raw - self.tension as i32) / 4).clamp(0, 100) as u8;
            self.probe = pr; self.deeds.upkeep(pos, tick);
        }
        self.scan_history(law); self.looms = law.core.records.iter().any(|r| r.stage.shows_omen());
        if self.tension < 20 && tick.saturating_sub(self.last_entry_tick) >= 600 { self.boredom = (self.boredom + 1).min(100); }
        let mut gain = speed_pct(s) as u32 * (100 + 2 * self.boredom as u32) / 100 + (self.deeds.new_mag / 50).min(3) * 100; self.deeds.new_mag = 0;
        if self.phase == DPhase::Release { gain /= 2; }
        self.dp = (self.dp + gain).min(DP_CAP);
        // The design forgave 5 points per 12 000 ticks; with events minutes apart that forgot a revert before the next one could stack.
        if tick > 0 && tick.is_multiple_of(36_000) { for v in &mut self.veto { *v = v.saturating_sub(5); } }
        self.taboo.retain(|t| t.1 > tick);
        self.averting = self.instances.iter().any(|i| i.stage == Stage::Omen);
    }
    /// New entries of the book: learn the ids of our own, notice anything the player caused.
    fn scan_history(&mut self, law: &crate::LawState) {
        let entries = &law.history; let cursor = self.entry_cursor; let mut top = cursor;
        let mut foreign: Option<(EntryId, u64, BlockPos, Option<Thing>, u32, bool)> = None; let mut title = String::new();
        for e in entries.iter().rev() {
            if cursor.is_some_and(|c| e.id.0 <= c) { break; }
            top = Some(top.map_or(e.id.0, |t| t.max(e.id.0)));
            if !matches!(e.cause.kind, CauseKind::Origin | CauseKind::Setting) { self.any_story = true; self.last_entry_tick = self.last_entry_tick.max(e.tick); if e.kind == EntryKind::Law { self.any_turn = true; } }
            let h = entry_hash(&e.title, &e.text, e.tick);
            if let Some(i) = self.awaiting.iter().position(|a| a.hash == h) {
                let a = self.awaiting.remove(i); let id = Some(e.id);
                if let Some(inst) = self.instances.iter_mut().find(|x| x.id == a.event) { if inst.entry.is_none() { inst.entry = id; }
                if a.main { inst.main = id; } }
                if let Some(p) = self.past.iter_mut().find(|x| x.id == a.event) && (a.main || p.entry.is_none()) { p.entry = id; }
                if let Some(f) = self.feuds.iter_mut().find(|x| x.id == a.event) { f.entry = id; }
                for t in &mut self.threads { if t.root.is_none() && t.events.first() == Some(&a.event) { t.root = id; } }
            } else if foreign.is_none() && e.tick > 0 && e.weight >= 30 && !matches!(e.cause.kind, CauseKind::Origin | CauseKind::Setting) && matches!(e.kind, EntryKind::Law | EntryKind::Birth | EntryKind::Death | EntryKind::Faith | EntryKind::Discovery | EntryKind::Magic) && !e.law.is_some_and(|id| law.laws.iter().any(|l| l.id == id && l.tags.contains(&sym!("director")))) {
                // Somebody else's entry that the player caused: worth a tale later.
                foreign = Some((e.id, e.tick, e.cause.at, e.cause.thing, e.cause.counts.first().map(|c| c.1).unwrap_or(0), e.kind == EntryKind::Law));
                title.clear(); title.extend(e.title.chars().take(limits::NAME_LEN));
            }
        }
        self.entry_cursor = top;
        if let Some((entry, tick, at, thing, count, is_law)) = foreign {
            let id = self.next_id(); let has_place = at != BlockPos::default();
            let mut tags: ArrayVec<Sym, 8> = ArrayVec::new(); tags.push(sym!("recorded")); tags.push(sym!("foreign")); if is_law { tags.push(sym!("law")); }
            if count >= BIG { tags.push(sym!("big")); }
            let mut bind = Bindings { at, place: RegionId::of(at), has_place, count: count.max(1), when: tick, ..Default::default() };
            if let Some(t) = thing { if t.kind == ThingKind::Creature { bind.species = t.key; } else { bind.thing = t; } }
            self.push_past(Past { id, kind: EvKind::Legend, tier: EvTier::W, tick, entry: Some(entry), bind, title, tags, count: count.max(1), foreign: true, ..Default::default() });
        }
    }
    /// Queue an entry for the book and remember to pick up its id.
    pub(crate) fn record(&mut self, ops: &mut Vec<Op>, event: u32, main: bool, mut e: HistoryEntry) {
        // Cleaned here the way the book cleans it, so the entry can be recognised when it comes back with an id.
        e.title = text::clean(&e.title, limits::NAME_LEN * 3); e.text = text::clean(&e.text, limits::LORE_LEN * 2);
        if self.awaiting.is_full() { self.awaiting.remove(0); }
        self.awaiting.push(Await { event, hash: entry_hash(&e.title, &e.text, e.tick), main, tick: e.tick });
        ops.push(Op::Record(Box::new(e)));
    }
    /// Authored roots, so the first whispers have something true to grow from.
    fn write_prehistory(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let lib = library(); let tick = w.tick();
        for p in &lib.prehistory {
            let id = self.next_id(); let at = BlockPos::new(p.at.0, w.surface_y(p.at.0, p.at.1).unwrap_or(DEFAULT_SEA_LEVEL), p.at.1);
            let mut cause = Cause { kind: CauseKind::Origin, actor: "the first settlers".into(), line: p.line.clone(), at, ..Default::default() };
            if p.count.1 > 0 { cause.counts.push(p.count.clone()); }
            let mut bind = Bindings { place: RegionId::of(at), has_place: true, at, species: p.species, count: p.count.1.max(1), ..Default::default() };
            if w.registry().species(p.species).is_none() { bind.species = Sym::NONE; }
            let mut tags: ArrayVec<Sym, 8> = p.tags.iter().copied().take(6).collect(); tags.push(sym!("prehistory")); tags.push(sym!("recorded"));
            for t in &p.tags { let m = self.deeds.mark(*t, p.species, at, p.count.1.max(1), tick); m.bias = p.ago; m.label = p.count.0.clone(); }
            if p.count.1 >= BIG { let _ = tags.try_push(sym!("big")); }
            self.push_past(Past { id, template: p.key, kind: EvKind::Legend, tier: EvTier::W, outcome: Outcome::Recorded, tick, bind, title: p.title.clone(), tags, count: p.count.1.max(1), ..Default::default() });
            self.record(ops, id, true, HistoryEntry { tick, kind: p.kind, title: p.title.clone(), text: p.text.clone(), cause, weight: 5, ..Default::default() });
        }
    }
    pub(crate) fn push_past(&mut self, p: Past) { if self.past.len() >= 48 { let i = self.past.iter().position(|x| !x.tags.contains(&sym!("prehistory"))).unwrap_or(0); self.past.remove(i); } self.past.push(p); }

    // ---------- beat 20: the twelve pressures ----------
    fn beat_pressure(&mut self, w: &dyn WorldRead) {
        let tick = w.tick(); let here = RegionId::of(self.probe.pos);
        let mut press = [0u8; 12]; let mut at = [here; 12];
        for row in &self.deeds.rows {
            if (row.region.x - here.x).abs() > 2 || (row.region.z - here.z).abs() > 2 { continue; }
            for ch in Channel::ALL { let p = deeds::Deeds::pressure(row, *ch, tick); let c = ch.ix(); if p > press[c] || (p == press[c] && p > 0 && row.region < at[c]) { press[c] = p; at[c] = row.region; } }
        }
        self.press = press; self.press_at = at;
        if press[Channel::Fell.ix()] >= 50 { let p = self.deeds.row(at[Channel::Fell.ix()]).map(|r| r.at[Channel::Fell.ix()]).unwrap_or_default(); if self.deeds.find_mark(sym!("fell_heavy")).is_none() { self.deeds.mark(sym!("fell_heavy"), Sym::NONE, p, 1, tick); } }
        // Threads cool; a chain that goes cold ends as a tale.
        if (tick / BEAT).is_multiple_of(4) {
            let mut closed: Option<u32> = None;
            self.threads.retain(|t| { t.heat = t.heat.saturating_sub(1); if t.heat == 0 { if t.events.len() >= 2 && closed.is_none() { closed = t.events.last().copied(); } false } else { true } });
            if let Some(id) = closed { self.queue_legend(sym!("le_tall_tale"), id, tick); }
        }
    }
    pub(crate) fn queue_legend(&mut self, template: Sym, past: u32, tick: u64) { if self.legends.iter().any(|l| l.0 == template && l.1 == past) { return; }
    if self.legends.is_full() { self.legends.remove(0); } self.legends.push((template, past, tick)); }

    // ---------- beat 40: phase machine and seeding ----------
    fn beat_choose(&mut self, w: &dyn WorldRead) {
        let tick = w.tick(); let lib = library(); let p = persona(self.personality); self.proposed_now = 0;
        let cycle = (p.cycle * 100 / speed_pct(w.settings())).max(1200); let el = tick.saturating_sub(self.phase_start);
        if self.pending != 0 && !self.instances.iter().any(|i| i.id == self.pending) { self.pending = 0; }
        let calm = if self.boredom >= 40 { 15 } else { 30 };
        let next = match self.phase {
            DPhase::Calm => (el >= cycle * calm / 100 && self.dp >= 1500).then_some(DPhase::Build),
            DPhase::Build => (self.instances.iter().any(|i| i.id == self.pending && i.ready) || el >= cycle * 40 / 100).then_some(DPhase::Peak),
            DPhase::Peak => (self.peak_done || el >= cycle * 15 / 100).then_some(DPhase::Release),
            DPhase::Release => (el >= (cycle * 15 / 100).max(1200)).then_some(DPhase::Calm),
        };
        if let Some(n) = next { self.phase = n; self.phase_start = tick; if n == DPhase::Peak { self.peak_event = 0; self.peak_done = false; } }
        if !self.any_turn && w.laws().iter().any(|l| !matches!(l.cause.kind, CauseKind::Origin | CauseKind::Setting) && !l.tags.contains(&sym!("temp"))) { self.any_turn = true; }
        // Tales owed to finished events come first; they cost nothing.
        if self.tale_room(&p) && let Some(i) = self.legends.iter().position(|l| tick >= l.2 + 3 * BEAT || self.past.iter().any(|p| p.id == l.1 && p.entry.is_some())) {
            let (template, past, _) = self.legends.remove(i);
            if let Some(ti) = lib.index(template) && !self.instances.is_full() && persona(self.personality).kind[EvKind::Legend.ix()] > 0 && let Some(b) = self.bind_past(w, &lib.templates[ti], past) && !self.is_taboo(b.taboo_key(&lib.templates[ti]), tick) { self.seed(w, ti, b, true); return; }
        }
        // G1: the world must have noticed the player by tick 900. G2: a Turn must be on its way by tick 9600.
        if !self.g1 && tick >= 900 { if self.any_story { self.g1 = true; } else if let Some((i, b)) = self.pick(w, Pick::Whisper) { self.g1 = true; self.seed(w, i, b, true); return; } }
        if !self.g2 && tick >= 9600 { if self.any_turn || self.looms || self.pending != 0 { self.g2 = true; } else if let Some((i, b)) = self.pick(w, Pick::Turn) { self.g2 = true; self.seed(w, i, b, true); return; } }
        if let Some((i, b)) = self.pick(w, Pick::Regular) { self.seed(w, i, b, false); }
    }
    /// Tales are seasoning: at most one event in seven is a legend, unless the storyteller tells nothing else.
    pub(crate) fn tale_room(&self, p: &Persona) -> bool {
        if p.kind[..4].iter().all(|k| *k == 0) { return true; }
        let lib = library(); let (mut tales, mut all) = (0u32, 0u32);
        for (t, s) in lib.templates.iter().zip(&self.stats) { all += s.total as u32; if t.kind == EvKind::Legend { tales += s.total as u32; } }
        (tales + 1) * LEGEND_SHARE <= all + 1
    }
    fn phase_allows(&self, t: &EventTemplate) -> bool {
        match self.phase {
            DPhase::Calm => t.tier == EvTier::W || (t.tier == EvTier::S && !t.is_harmful() && (t.tone == Tone::Warm || t.kind == EvKind::Miracle)),
            DPhase::Build => t.tier != EvTier::S || self.live_tier(EvTier::S) < 2,
            DPhase::Peak => false,
            DPhase::Release => !t.is_harmful() && (t.tier == EvTier::W || (t.kind == EvKind::Miracle && t.tier <= EvTier::T)),
        }
    }
    fn live_tier(&self, tier: EvTier) -> usize { let lib = library(); self.instances.iter().filter(|i| lib.template(i.template).is_some_and(|t| t.tier == tier)).count() }
    fn fired_recently(&self, i: usize, tick: u64) -> u32 { self.stats.get(i).map(|s| s.recent.iter().filter(|t| tick.saturating_sub(**t) < NOVELTY_WINDOW).count() as u32).unwrap_or(0) }
    /// A thread that is about the same kind, villager, law or earlier event (not merely the same place).
    fn thread_of(&self, b: &Bindings) -> Option<usize> {
        self.threads.iter().position(|t| (b.species.is_some() && (t.species == b.species || t.species == b.other)) || (!b.a.is_none() && (t.a == b.a || t.a == b.b)) || (b.law_key.is_some() && t.law_key == b.law_key) || (b.past != 0 && t.events.contains(&b.past)))
    }
    fn joins_thread(&self, b: &Bindings) -> Option<usize> {
        self.threads.iter().position(|t| (b.species.is_some() && (t.species == b.species || t.species == b.other)) || (b.has_place && t.has_place && t.place == b.place) || (!b.a.is_none() && (t.a == b.a || t.a == b.b)) || (b.law_key.is_some() && t.law_key == b.law_key) || (b.past != 0 && t.events.contains(&b.past)))
    }

    /// score = weight x kind% x tone% x relevance% x novelty% x thread% x veto%. Top six, one drawn by score.
    /// A storyteller's appetite for a template (kind% x tone% x veto%) also sets how often it may come at all:
    /// cooldown and world cap scale with it, and below 100 % every opportunity is a dice roll that sleeps on a miss.
    fn pick(&mut self, w: &dyn WorldRead, mode: Pick) -> Option<(usize, Bindings)> {
        let lib = library(); let tick = w.tick(); let s = w.settings(); let p = persona(self.personality); let speed = speed_pct(s); let wild = wildness(s);
        if self.instances.is_full() || !self.probe.ok || self.stats.len() != lib.templates.len() { return None; }
        let mut live = [0usize; 4]; for i in &self.instances { if let Some(t) = lib.template(i.template) { live[t.tier.ix()] += 1; } }
        let ctx = self.ctx(w, EvKind::Species, EvTier::T, false, 0, false, false);
        let tales = self.tale_room(&p);
        let mut top: ArrayVec<(u64, usize, Bindings), 6> = ArrayVec::new(); let mut asleep: ArrayVec<(usize, u64), 8> = ArrayVec::new();
        for (i, t) in lib.templates.iter().enumerate() {
            let tier = t.tier.ix(); let kw = p.kind[t.kind.ix()];
            if kw == 0 || live[tier] >= TIER_LIVE[tier] || (t.tier == EvTier::U && wild < 30) { continue; }
            match mode {
                Pick::Whisper => if t.tier != EvTier::W { continue },
                Pick::Turn => if t.tier != EvTier::T { continue },
                Pick::Regular => {
                    if !self.phase_allows(t) || tick < TIER_UNLOCK[tier] || self.dp < TIER_COST[tier] * 100 { continue; }
                    if self.tier_any[tier] && tick.saturating_sub(self.tier_last[tier]) < TIER_GAP[tier] * 100 / speed { continue; }
                }
            }
            if t.needs_peak() && self.pending != 0 { continue; }
            if t.kind == EvKind::Legend && mode == Pick::Regular && !tales { continue; }
            if mode == Pick::Regular && self.kind_sleep[t.kind.ix()] > tick { continue; }
            let veto = (100 - self.veto[t.kind.ix()] as u32).max(25);
            let appetite = (kw * p.tone_pct(t.tone) / 100 * veto / 100).clamp(5, 300);
            let st = &self.stats[i]; let cool = t.cooldown as u64 * 100 / appetite.max(10) as u64; let cap = (t.max_per_world as u32 * appetite.min(200)).div_ceil(100).max(1);
            if (t.max_per_world > 0 && st.total as u32 >= cap) || (st.total > 0 && tick.saturating_sub(st.last) < cool) || (mode == Pick::Regular && st.sleep > tick) { continue; }
            if self.instances.iter().any(|x| x.template == t.id) { continue; }
            // Novelty: a template that already came twice this hour sits out (three times for anything but tales).
            let recent = self.fired_recently(i, tick); if recent >= if t.kind == EvKind::Legend { 2 } else { 3 } { continue; }
            if t.is_harmful() {
                if (tick + omen_need(t, &p) as u64) < rails::GRACE_START || (t.tier == EvTier::S && self.tension >= p.peak.saturating_add(15)) { continue; }
                if t.tier <= EvTier::S && rails::grace(&ctx) { continue; }
            }
            if t.kind == EvKind::Disaster && (s.mode == GameMode::Peaceful || !s.rules.disasters) { continue; }
            if t.kind == EvKind::Species && (!rails::allow(&rails::Intent::Species, &ctx).ok() || !s.rules.laws_enabled) { continue; }
            if t.kind == EvKind::Feud && self.feuds.iter().filter(|f| f.stage != FeudStage::Settled).count() >= MAX_FEUDS { continue; }
            if !self.forbids_ok(w, t) || !self.needs_ok(w, t) { continue; }
            let Some(b) = self.bind(w, t) else { continue };
            if mode == Pick::Regular && t.kind != EvKind::Legend && self.before_you(&b) && t.effects.iter().any(|e| matches!(e, defs::EffectDef::ProposeLaw { .. })) { continue; }
            if !b.has_cause() || self.is_taboo(b.taboo_key(t), tick) { continue; }
            // No new cause, no repeat: the same binding must have half again as many deeds behind it.
            if st.total > 0 && st.last_key == b.subject(t.id, t.kind != EvKind::Feud) && t.kind != EvKind::Legend && b.count < st.last_count + st.last_count / 2 + 1 { continue; }
            // Harm takes turns with everything else: the breather after a harmful Turn or Upheaval shrinks with the storyteller's appetite for it.
            if mode == Pick::Regular && t.is_harmful() && t.tier >= EvTier::T && self.harm_last.is_some_and(|h| tick.saturating_sub(h) < TIER_GAP[tier] * 300 / appetite.clamp(50, 300) as u64 * 100 / speed) { continue; }
            if mode == Pick::Regular && appetite < 100 && Rng::new(w.seed(), tick, ENTITY, t.id.stable_hash()).below(100) >= appetite { let _ = asleep.try_push((i, tick + (cool / 4).max(2400))); continue; }
            let mut rel = 0i32; let mut n = 0;
            for need in &t.needs { if let Need::Pressure(ch, th) = need { rel += self.press[ch.ix()] as i32 - *th as i32; n += 1; } }
            let relevance = if n == 0 { 100 } else { (50 + rel / n).clamp(50, 150) as u64 };
            let thread = if self.joins_thread(&b).is_some() { 150 } else { 100 };
            let mut score = t.weight as u64 * 1000;
            for f in [kw as u64, p.tone_pct(t.tone) as u64, relevance, 100 / (1 + recent as u64), thread, veto as u64] { score = score * f / 100; }
            if score == 0 { continue; }
            // Ties keep the lower template index.
            let at = top.iter().position(|x| x.0 < score).unwrap_or(top.len());
            if at < 6 { if top.is_full() { top.pop(); } top.insert(at, (score, i, b)); }
        }
        for (i, until) in asleep { self.stats[i].sleep = until; }
        if top.is_empty() { return None; }
        let chosen = match mode {
            Pick::Whisper => 0,
            // Cheapest Turn: a harmless one if there is any.
            Pick::Turn => top.iter().position(|x| !lib.templates[x.1].is_harmful()).unwrap_or(0),
            Pick::Regular => { let max = top[0].0; let sh = (64 - max.leading_zeros()).saturating_sub(24); let mut ws = [0u32; 6]; for (k, x) in top.iter().enumerate() { ws[k] = ((x.0 >> sh) as u32).max(1); } Rng::new(w.seed(), tick, ENTITY, 0x9C).weighted(&ws[..top.len()]).unwrap_or(0) }
        };
        // What the player threw back comes less often: each chance for a vetoed kind is a roll, and a miss rests the whole kind.
        let kind = lib.templates[top[chosen].1].kind.ix(); let veto = (100 - self.veto[kind] as u32).max(25);
        if mode == Pick::Regular && veto < 100 && Rng::new(w.seed(), tick, ENTITY, 0x7E70).below(10_000) >= veto * veto { self.kind_sleep[kind] = tick + VETO_REST; return None; }
        Some((top[chosen].1, top[chosen].2))
    }
    fn seed(&mut self, w: &dyn WorldRead, i: usize, mut b: Bindings, free: bool) {
        let lib = library(); let t = &lib.templates[i]; let tick = w.tick(); let id = self.next_id();
        // Something with no place of its own happens where the player is.
        if !b.has_place && b.at == BlockPos::default() { b.at = self.probe.pos; b.place = RegionId::of(b.at); b.has_place = true; }
        let key = b.taboo_key(t); let cause = self.cause(w, t, &b, id);
        self.instances.push(EventInstance { id, template: t.id, stage: Stage::Seeded, stage_start: tick, bind: b, cause, scale: 100, seeded: tick, last_near: tick, quiet_from: tick, persona: self.personality, bind_key: key, ..Default::default() });
        if let Some(st) = self.stats.get_mut(i) { st.last = tick; st.total = st.total.saturating_add(1); if st.recent.is_full() { st.recent.remove(0); } st.recent.push(tick); st.last_key = b.subject(t.id, t.kind != EvKind::Feud); st.last_count = b.count; }
        self.tier_last[t.tier.ix()] = tick; self.tier_any[t.tier.ix()] = true;
        if !free { self.dp = self.dp.saturating_sub(TIER_COST[t.tier.ix()] * 100); }
        if t.needs_peak() { self.pending = id; }
        // A tale about one particular event is told once.
        self.add_taboo(key, tick + if b.past != 0 { TABOO_TOLD } else if t.kind == EvKind::Legend { TABOO_REVERT } else { TABOO_REPEAT });
    }
    /// The rail context of one event at this moment.
    pub(crate) fn ctx<'a>(&self, w: &'a dyn WorldRead, kind: EvKind, tier: EvTier, harmful: bool, warned: u32, base_named: bool, faded: bool) -> rails::Ctx<'a> {
        let s = w.settings(); let tick = w.tick();
        let live_temp = w.laws().iter().filter(|l| l.status == LawStatus::Active && l.expires.is_some_and(|e| e > tick) && l.tags.contains(&sym!("director"))).count() as u8 + self.proposed_now;
        rails::Ctx { tick, mode: s.mode, disasters: s.rules.disasters, laws: s.rules.laws_enabled, kind, tier, harmful, warned, base_named, faded, player: self.probe.pos, hp: self.probe.hp, last_death: self.deeds.last_death, bases: w.bases(), base_cap_pct: if s.mode == GameMode::Creative { 0 } else { persona(self.personality).base_dmg }, species_made: self.species_made, last_species: self.last_species, live_temp }
    }
}
