//! Spells are Form + Verb + Subject compiled to rules. Strain, miscasts, law-bending. Design: docs/design/magic.md, notes: docs/build/magic.md.
//!
//! How the sim uses it:
//! - `cast` for a `Command::Cast`: run `plan.rules` (trigger `Used`, `Who::Me` = caster) once per `plan.hits` entry as the target, then apply `plan.ops` in order.
//! - `step` once per tick, then `take_npc_casts` and run each plan's rules the same way (their ops are already in `step`'s ops).
//! - `sway` for the HUD, `strain` for the shimmer, `scars` and `rite_marks` for what the player can see coming.
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ws_types::*;
#[path = "magic_glyphs.rs"] pub mod glyphs;
#[path = "magic_miscast.rs"] pub mod miscast;
#[path = "magic_npc.rs"] mod npc;
#[path = "magic_words.rs"] pub mod words;
#[path = "magic_learn.rs"] pub mod learn;
#[path = "magic_deals.rs"] pub mod deals;
#[cfg(test)] #[path = "magic_tests.rs"] mod tests;
pub use glyphs::{Glyphs, Host};
pub use miscast::{MiscastKind, MiscastRow};
pub use learn::{Lesson, Lore, Source, SpellHint};
pub use deals::{Deal, DealState};

/// Every number worth tuning that is not in the glyph tables or the miscast file.
pub mod tune {
    /// Ticks for a region to lose one point of strain.
    pub const STRAIN_DECAY: u64 = 100;
    /// Ticks per point of sway at 100% magic. Doubled while the air is strained (50+).
    pub const SWAY_REGEN: u64 = 40;
    /// Fading bends one 128 m region can hold, and the world.
    pub const BENDS_PER_REGION: usize = 6; pub const BENDS_WORLD: usize = 48;
    /// Permanent magic laws the world can hold; past it the weakest unlocked one fades.
    pub const MAGIC_LAWS: usize = 24;
    pub const WITNESSES: usize = 8; pub const WITNESS_R: f32 = 24.0;
    pub const RITE_CASTS: u8 = 3;
    pub const COOLDOWN: u64 = 10; pub const MAX_DEFICIT: u16 = 10;
    /// Distinct practised spells needed for ranks 1 to 5.
    pub const RANKS: [usize; 5] = [3, 8, 16, 30, 50];
    pub const UNPRACTISED: i32 = 10; pub const TABOO: i32 = 15; pub const SHOW_OFF: i32 = 10; pub const EXPERIMENT: i32 = 15; pub const INNATE_MISS: u32 = 5;
    /// A villager is a magician with this much Magic on them (a focus gives it), a creature with this much casts by nature.
    pub const MAGICIAN_MAGIC: u8 = 30; pub const INNATE_MAGIC: u8 = 50;
    pub const THINK_EVERY: u64 = 200; pub const IDLE_BEFORE_EXPERIMENT: u64 = 2400; pub const SHOW_OFF_EVERY: u64 = 3600;
    /// A magician answers the same village need at most this often, and leaves strained air alone (a hedge magician is slower to notice).
    pub const NEED_EVERY: u64 = 2400; pub const WARY_STRAIN: u8 = 35; pub const HEDGE_WARY_STRAIN: u8 = 60;
    /// Three casts make a rite only within this many metres of the first.
    pub const RITE_R: i64 = 16; pub const RIFTS: usize = 2;
    pub const LOG_LINES: usize = 400; pub const NPC_QUEUE: usize = 32;
    /// Clean casts the player must watch before a spell is theirs. Books and lessons give it at once.
    pub const SIGHTINGS: u8 = 2; pub const BOOK: usize = 192;
    /// A magician out of sight gets one turn per this many ticks and uses one in three.
    pub const FAR_EVERY: u64 = 1200; pub const FAR_AFTER: u64 = 300;
    /// Villagers look for someone to ask every this many ticks; a request waits this long; a grudge this strong wants a curse.
    pub const ASK_EVERY: u64 = 400; pub const DEAL_WAIT: u64 = 3600; pub const OPEN_DEALS: usize = 4; pub const GRUDGE: u8 = 60;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum CasterKind { #[default] Player, /** rank 1, curious, experiments */ Hedge, /** rank 3 */ Adept, /** rank 5, joins rites */ Loremaster, /** a creature with Magic in it */ Innate }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Caster {
    pub kind: CasterKind, pub name: String, pub sway: u16, /** 0..=5 */ pub rank: u8, /** 0..=15, lowers risk */ pub focus: u8,
    /// Known glyphs, one bit per SpellForm, SpellVerb and Prop.
    pub forms: u8, pub verbs: u16, pub subjects: u64,
    /// Hashes of spells cast cleanly at least once, sorted.
    pub practised: Vec<u64>, pub book: Vec<SpellDef>,
    pub ready: u64, regen: u16, /** villagers who watched it go right, minus the times it went wrong */ pub renown: u16, pub casts: u32, pub miscasts: u32,
    idle_since: u64, seen: u64, shown: u64, threat: u64, needed: u64, /** where they were last seen; where they act while out of sight */ pub home: BlockPos,
}
impl Caster {
    pub fn sway_max(&self) -> u16 { 20 + 10 * self.rank.min(5) as u16 }
    pub fn knows(&self, g: &Glyphs) -> bool { self.forms & 1 << g.form as u8 != 0 && self.verbs & 1 << g.verb as u16 != 0 && self.subjects & 1 << g.subject as u64 != 0 }
    /// True when at least one glyph was new.
    pub(crate) fn learn_glyphs(&mut self, g: &Glyphs) -> bool { let was = (self.forms, self.verbs, self.subjects); self.forms |= 1 << g.form as u8; self.verbs |= 1 << g.verb as u16; self.subjects |= 1 << g.subject as u64; was != (self.forms, self.verbs, self.subjects) }
    pub(crate) fn knows_spell(&self, hash: u64) -> bool { self.book.iter().any(|s| Glyphs::of(s).hash() == hash) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BendOrigin { Cast, Miscast(MiscastKind), Ritual, Rift }
/// A spell held in the world as a law: every lasting form, every rite, every lasting miscast.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bend {
    /// Key of its law. Unique per bend.
    pub key: Sym, pub law: Option<LawId>, slot: u32, pub owner: EntityId, pub owner_name: String, pub owner_rank: u8,
    /// The spell as it actually took hold (after any flip or wrong noun).
    pub spell: SpellDef, pub hash: u64, pub center: BlockPos, /** metres; 0 = the whole world */ pub radius: u16, pub power: u8, pub born: u64, proposed: u64,
    /// u64::MAX = for good.
    pub expires: u64, pub origin: BendOrigin, pub host: Host, every: u16,
    /// Where the mark of a miscast sits. Looking at it should show `name`; Reveal reads the cause.
    pub scar: Option<BlockPos>, pub locked: bool, /** ticks left while magic is switched off */ pub suspended: Option<u64>, pub name: String, pub text: String, pub cause: Cause,
}
impl Bend {
    pub fn permanent(&self) -> bool { self.expires == u64::MAX }
    pub fn covers(&self, p: BlockPos) -> bool { self.radius == 0 || self.center.dist2(p) <= self.radius as i64 * self.radius as i64 }
    pub fn color(&self) -> u32 { glyphs::color(Glyphs::of(&self.spell).subject) }
    /// The law this bend is. Built only from ordinary rules and property mods.
    pub fn law(&self, tick: u64) -> Law {
        use SpellVerb::*;
        let g = Glyphs::of(&self.spell); let half = (self.power / 2).max(1);
        let arithmetic = matches!(g.verb, Raise | Lower | Give | Steal | Bind | Swap);
        let (mut rules, mut mods) = (Vec::new(), Vec::new());
        if self.radius == 0 && arithmetic { // world-wide: change the kind itself
            let sel = match self.host { Host::Key(kinds, id) => Sel { kinds, id, ..Default::default() }, _ => Sel::kind(Kinds::CREATURE) };
            mods.push(PropMod { sel: sel.clone(), prop: g.subject, op: if g.up() { Math::Add } else { Math::Sub }, v: half });
            if g.verb == Swap { mods.push(PropMod { sel, prop: glyphs::kin(g.subject), op: Math::Add, v: half }); }
        } else { rules = glyphs::bend_rules(&g, self.power, self.host, self.every, if self.every > 100 { self.every / 2 } else { self.every + 20 }); }
        let origin = match self.origin { BendOrigin::Cast => sym!("cast"), BendOrigin::Miscast(_) => sym!("miscast"), BendOrigin::Ritual => sym!("ritual"), BendOrigin::Rift => sym!("rift") };
        let mut tags = vec![sym!("magic"), sym!("bend"), origin];
        if !self.permanent() { tags.push(sym!("minor")); }
        if self.scar.is_some() { tags.push(sym!("scar")); }
        Law { id: LawId(0), key: self.key, name: self.name.clone(), text: self.text.clone(), icon: sym!("rune"), tags, rules, mods, dials: vec![],
            scope: if self.radius == 0 { LawScope::World } else { LawScope::Sphere { center: self.center, r: self.radius } }, status: LawStatus::Active, cause: self.cause.clone(), born: tick,
            expires: (!self.permanent()).then_some(self.expires), strength: 100, replaces: vec![], entry: EntryId(0) }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rift { pub at: BlockPos, pub owner: EntityId, pub owner_name: String, pub left: u16, pub period: u16, pub next: u64 }
/// Three clean casts of one lasting spell in one region within a day make it permanent.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Rite { pub hash: u64, pub spell: String, pub at: BlockPos, /** (who, tick) */ pub casts: Vec<(String, u64)> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StrainCell { /** 0..=100 */ pub strain: u8, pub rites: [Rite; 2] }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats { pub casts: u32, pub clean: u32, pub miscasts: u32, pub lasting: u32, pub rites: u32, pub unbound: u32, /** casts by magicians out of sight */ pub far: u32, pub deals: u32, pub botched: u32, /** spells the player has come by */ pub learned: u32 }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct MagicState {
    casters: BTreeMap<u32, Caster>, cells: BTreeMap<(i32, i32), StrainCell>, bends: Vec<Bend>, rifts: Vec<Rift>, names: BTreeMap<u32, String>,
    lore: BTreeMap<Sym, Lore>, shelves: Vec<BlockPos>, deals: Vec<Deal>, grudges: Vec<(u32, u32, u8)>,
    serial: u32, magic_on: bool, /** percent of villagers who hold magic forbidden or dangerous / sacred or wise */ taboo: u8, favour: u8, pub stats: Stats,
    #[serde(skip)] log: Vec<String>, #[serde(skip)] asides: Vec<String>, #[serde(skip)] scratch: Vec<EntityInfo>, #[serde(skip)] npc_casts: Vec<NpcCast>, #[serde(skip)] learned: Vec<SpellDef>,
    #[cfg(test)] #[serde(skip)] rig: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome { Clean, /** nothing happened and nothing was paid; `line` says why */ Refused, Miscast { kind: MiscastKind, severity: u8 } }
/// One thing a cast lands on. `who` NONE = the block at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit { pub who: EntityId, pub at: BlockPos }
/// What the sim should do for one cast: run `rules` (trigger Used) with this power, plus any miscast ops.
/// Run every rule once per entry of `hits` as `Who::Target` / `Where::Target`; `Who::Me` is the caster. `hits` is already capped and filtered.
/// `ops` carries everything else: lasting laws, weather, the health paid for missing sway, particles, and the Cast / Miscast events (do not emit them again).
#[derive(Clone, Debug)]
pub struct CastPlan { pub rules: Vec<Rule>, /** rules that run once per cast, whoever it lands on (worded spells) */ pub once: Vec<Rule>, /** sway spent */ pub sway: u16, pub clean: bool, pub ops: Vec<Op>, pub hits: Vec<Hit>, /** effective power 0..=100 after settings, belief and null ground */ pub power: u8, /** the risk it was cast at, percent */ pub miss: u8, pub outcome: Outcome, /** what happened, in one or two plain sentences */ pub line: String }
/// A cast a magician made during `step`.
#[derive(Clone, Debug)]
pub struct NpcCast { pub caster: EntityId, /** what was cast; an experiment is in no registry */ pub spell: SpellDef, pub at: BlockPos, pub plan: CastPlan }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode { Normal, ShowOff, Experiment, Innate }

pub(crate) fn cell_of(p: BlockPos) -> (i32, i32) { let r = RegionId::of(p); (r.x, r.z) }
/// Magic strength in percent: the world option times any law's dial. 0 = no magic.
pub fn magic_pct(w: &dyn WorldRead) -> u32 { (w.settings().magic_pct as u32 * w.dial(Dial::MagicStrength) / 100).min(300) }
/// How wild mistakes get, percent.
pub fn wild_pct(w: &dyn WorldRead) -> u32 { (w.settings().change_wildness_pct as u32 * w.dial(Dial::MiscastRate) / 100).min(400) }
pub(crate) fn whose(who: &str) -> String { if who == "You" { "Your".into() } else if who.ends_with('s') { format!("{who}'") } else { format!("{who}'s") } }
pub(crate) fn them(who: &str) -> String { if who == "You" { "you".into() } else { who.to_string() } }
/// Ticks as "30 s" or "2 min".
pub(crate) fn span(ticks: u64) -> String { let s = ticks / TPS as u64; if s < 120 { format!("{s} s") } else { format!("{} min", s / 60) } }
/// "3 eggs", "1 egg", "2 essence" (mass nouns and phrases are left alone).
pub(crate) fn count_words(n: u16, name: &str) -> String { let s = name.to_lowercase(); if n == 1 || s.ends_with('s') || s.contains(' ') || ["essence", "hullgrain", "bread", "flatbread", "honeycomb"].contains(&s.as_str()) { format!("{n} {s}") } else { format!("{n} {s}s") } }
fn article(name: &str) -> String { let n = name.to_lowercase(); if n.starts_with(['a', 'e', 'i', 'o', 'u']) { format!("an {n}") } else { format!("a {n}") } }
/// "Every wolf within 48 m", or for the player "You, while within 48 m of there".
pub(crate) fn within(kind_words: &str, r: u16) -> String { if kind_words == "you" { format!("You, while within {r} m of there") } else { format!("{} within {r} m", cap_first(kind_words)) } }
pub(crate) fn cap_first(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str()) }
fn is(e: &EntityInfo, k: Kinds) -> bool { e.kind.0 & k.0 != 0 }

impl MagicState {
    pub fn new(s: &WorldSettings) -> Self { MagicState { magic_on: s.magic_pct > 0, ..Default::default() } }

    /// One cast, start to finish: checks, cost, the miscast roll, what it does. `at` is the aimed block (the caster's own for Self), `target` the aimed entity or NONE.
    pub fn cast(&mut self, w: &dyn WorldRead, caster: EntityId, spell: &SpellDef, at: BlockPos, target: EntityId) -> CastPlan { self.resolve(w, caster, spell, at, target, Mode::Normal) }
    /// NPC magicians, strain decay, rituals, bends.
    pub fn step(&mut self, w: &dyn WorldRead, events: &[Event], ops: &mut Vec<Op>) {
        let tick = w.tick();
        for e in events { match &e.kind {
            EventKind::ConvictionSpread { topic, holders, of, .. } => self.hear(*topic, *holders, *of),
            EventKind::Hurt { who, .. } => {
                if let Some(c) = self.casters.get_mut(&who.0) { c.threat = tick; }
                if !e.actor.is_none() && e.actor != *who && *who != EntityId::PLAYER { self.bump(*who, e.actor, 25); } }
            EventKind::Stole { from, .. } => self.bump(*from, e.actor, 40), EventKind::Gave { to, .. } => self.bump(*to, e.actor, -20),
            EventKind::Slept => if let Some(c) = self.casters.get_mut(&EntityId::PLAYER.0) { c.sway = c.sway_max(); },
            _ => {}
        } }
        let on = magic_pct(w) > 0;
        if on != self.magic_on { self.switch(w, on, ops); }
        if tick % 20 == 7 { self.reconcile(w, ops); if on { self.tick_rifts(w, ops); } }
        if !on { return; }
        if tick % tune::SWAY_REGEN == 3 { self.regen(w); }
        if tick % tune::STRAIN_DECAY == 11 { for c in self.cells.values_mut() { c.strain = c.strain.saturating_sub(1); } let day = w.settings().ticks_per_day(); self.cells.retain(|_, c| { for r in &mut c.rites { if r.casts.first().is_some_and(|x| tick > x.1 + day) { *r = Rite::default(); } } c.strain > 0 || c.rites.iter().any(|r| !r.casts.is_empty()) }); }
        if tick % 100 == 53 { self.discover(w); self.show_scars(w, ops); }
        if tick % 40 == 17 { self.browse(w, ops); }
        if tick % tune::ASK_EVERY == 171 { self.ask_around(w, ops); }
        if tick % 1200 == 601 { for g in &mut self.grudges { g.2 = g.2.saturating_sub(1); } self.grudges.retain(|g| g.2 > 0); }
        self.think_all(w, ops);
    }
    /// 0..=100 for the 128 m region around `at`. 25 shimmer, 50 off-pitch sound and motes, 75 small things lift.
    pub fn strain(&self, at: BlockPos) -> u8 { self.cells.get(&cell_of(at)).map_or(0, |c| c.strain) }

    // ----- additive API -----
    /// (sway, most it can be) for the HUD.
    pub fn sway(&self, id: EntityId) -> (u16, u16) { self.casters.get(&id.0).map_or((20, 20), |c| (c.sway, c.sway_max())) }
    pub fn caster(&self, id: EntityId) -> Option<&Caster> { self.casters.get(&id.0) }
    pub fn casters(&self) -> impl Iterator<Item = (EntityId, &Caster)> { self.casters.iter().map(|(k, v)| (EntityId(*k), v)) }
    pub fn bends(&self) -> &[Bend] { &self.bends }
    /// (where, law name, colour) of every miscast mark.
    pub fn scars(&self) -> impl Iterator<Item = (BlockPos, &str, u32)> { self.bends.iter().filter_map(|b| b.scar.map(|at| (at, b.name.as_str(), b.color()))) }
    /// The rite furthest along in this region: (spell name, casts so far out of three).
    pub fn rite_marks(&self, at: BlockPos) -> Option<(&str, u8)> { self.cells.get(&cell_of(at)).and_then(|c| c.rites.iter().filter(|r| !r.casts.is_empty()).max_by_key(|r| r.casts.len()).map(|r| (r.spell.as_str(), r.casts.len() as u8))) }
    /// Everything that happened, newest last, stamped with day and hour. Not saved.
    pub fn log(&self) -> &[String] { &self.log }
    /// Casts magicians made in the last `step`. Their ops are already applied; run the rules.
    pub fn take_npc_casts(&mut self) -> Vec<NpcCast> { std::mem::take(&mut self.npc_casts) }
    /// Tell magic a villager's name (ws-mind knows it). Used in law names and the log.
    pub fn set_name(&mut self, id: EntityId, name: &str) { let name = text::clean(name, 24); if let Some(c) = self.casters.get_mut(&id.0) { c.name = name.clone(); }
        if self.names.len() < 512 { self.names.insert(id.0, name); }
    }
    /// A held focus lowers risk: 0..=15.
    pub fn set_focus(&mut self, w: &dyn WorldRead, id: EntityId, focus: u8) { self.enroll(w, id); if let Some(c) = self.casters.get_mut(&id.0) { c.focus = focus.min(15); } }
    /// Make this villager a magician whatever they carry (an authored job, a commission).
    pub fn add_magician(&mut self, w: &dyn WorldRead, id: EntityId, kind: CasterKind, name: &str) { if let Some(e) = w.entity(id) { self.casters.remove(&id.0); self.enroll_npc(w, &e, kind); self.set_name(id, name); } }
    /// A scroll, a lesson, a described spell: it goes in the book and its three glyphs are known from now on.
    pub fn learn(&mut self, w: &dyn WorldRead, id: EntityId, spell: &SpellDef) -> bool {
        self.enroll(w, id); if words::is(spell) { return id == EntityId::PLAYER; } let mut s = spell.clone(); glyphs::compile(&mut s); let g = Glyphs::of(&s);
        let Some(c) = self.casters.get_mut(&id.0) else { return false }; c.learn_glyphs(&g);
        if c.knows_spell(g.hash()) || c.book.len() >= tune::BOOK { return false; }
        if id == EntityId::PLAYER { let l = self.lore.entry(s.key).or_default(); l.known = true; l.tick = w.tick(); if l.source == Source::Start && !s.tags.contains(&sym!("start")) { l.source = Source::Made; } }
        c.book.push(s); true
    }
    /// Full rank, full sway, a steady hand: the visitor of the Proving Ground, where the spell is on trial and not the caster.
    pub fn master(&mut self, w: &dyn WorldRead, id: EntityId) { self.enroll(w, id); if let Some(c) = self.casters.get_mut(&id.0) { c.rank = 5; c.sway = c.sway_max(); c.focus = 15; c.ready = 0; }
        // three casts in one place are a rite, and a rite bends a law: that is the caster's doing, not the spell's
        for c in self.cells.values_mut() { c.rites = Default::default(); c.strain = 0; } }
    /// Study a thing: learn the subject glyph of its strongest property (60 or more) not yet known.
    pub fn study(&mut self, w: &dyn WorldRead, id: EntityId, thing: Thing) -> Option<Prop> {
        self.enroll(w, id); let props = w.registry().props(thing); let c = self.casters.get_mut(&id.0)?;
        let (p, _) = props.top(8).into_iter().find(|(p, v)| *v >= 60 && c.subjects & 1 << *p as u64 == 0)?; c.subjects |= 1 << p as u64; Some(p)
    }
    /// The saved blob (SPEC 14): postcard. The log and queued casts are not part of it.
    pub fn save(&self) -> Vec<u8> { postcard::to_stdvec(self).unwrap_or_default() }
    /// None when the blob is damaged; the caller then starts from `new`.
    pub fn load(bytes: &[u8]) -> Option<MagicState> { let mut m: MagicState = postcard::from_bytes(bytes).ok()?; m.sanitize(); Some(m) }
    /// Clamp everything after loading a save.
    /// Drop what a file cannot justify: bends whose spell does not pass `ok`. They are never rewritten.
    pub fn keep_bends(&mut self, mut ok: impl FnMut(&SpellDef) -> bool) { self.bends.retain(|b| ok(&b.spell)); }
    pub fn bends_text(&self) -> String { format!("{:?}", self.bends) }
    /// The saved state in named pieces with a hash each (torture tests).
    pub fn parts(&self) -> Vec<(&'static str, u64)> {
        fn h<T: serde::Serialize>(v: &T) -> u64 { postcard::to_allocvec(v).unwrap_or_default().iter().fold(7, |h, x| rng::hash2(h, *x as u64)) }
        vec![("casters", h(&self.casters)), ("cells", h(&self.cells)), ("bends", h(&self.bends)), ("rifts", h(&self.rifts)), ("names", h(&self.names)), ("lore", h(&self.lore)), ("shelves", h(&self.shelves)), ("deals", h(&self.deals)), ("grudges", h(&self.grudges)), ("misc", h(&(self.serial, self.magic_on, self.taboo, self.favour, &self.stats)))]
    }
    pub fn sanitize(&mut self) {
        while self.casters.len() > 256 { self.casters.pop_last(); }
        for c in self.casters.values_mut() { c.rank = c.rank.min(5); c.sway = c.sway.min(c.sway_max()); c.focus = c.focus.min(15); c.practised.truncate(64); c.practised.sort_unstable(); c.practised.dedup(); c.book.truncate(tune::BOOK); c.name = text::clean(&c.name, 24); for s in &mut c.book { glyphs::compile(s); s.name = text::clean(&s.name, 32); } }
        while self.cells.len() > 4096 { self.cells.pop_last(); }
        for c in self.cells.values_mut() { c.strain = c.strain.min(100); for r in &mut c.rites { r.casts.truncate(3); r.spell = text::clean(&r.spell, 32); } }
        self.bends.truncate(tune::BENDS_WORLD + tune::MAGIC_LAWS); self.rifts.truncate(tune::RIFTS);
        for b in &mut self.bends { b.power = b.power.min(100); b.radius = b.radius.min(64); b.name = text::clean(&b.name, limits::NAME_LEN); b.text = text::clean(&b.text, limits::LORE_LEN); }
        // the spell of a bend is what took hold, flips and wrong nouns included: compiling it again would make it another spell (see `keep_bends`)
        while self.names.len() > 512 { self.names.pop_last(); }
        while self.lore.len() > 1024 { self.lore.pop_last(); }
        self.shelves.truncate(512); self.grudges.truncate(64); self.deals.truncate(24);
        for d in &mut self.deals { d.price = d.price.min(16); d.client_name = text::clean(&d.client_name, 24); d.magician_name = text::clean(&d.magician_name, 24); d.target_name = text::clean(&d.target_name, 32); d.words = text::clean(&d.words, 160); }
    }

    // ----- names and words -----
    pub(crate) fn name_of(&self, w: &dyn WorldRead, id: EntityId) -> String {
        if id == EntityId::PLAYER { return "You".into(); }
        if let Some(c) = self.casters.get(&id.0) && !c.name.is_empty() { return c.name.clone(); }
        if let Some(n) = self.names.get(&id.0) { return n.clone(); }
        w.entity(id).map_or_else(|| "Someone".to_string(), |e| Self::entity_name(w, &e))
    }
    pub(crate) fn entity_name(w: &dyn WorldRead, e: &EntityInfo) -> String {
        if is(e, Kinds::VILLAGER) {
            if let Some(v) = ws_content::content().villagers.iter().find(|v| v.key == e.species && !v.name.is_empty()) { return v.name.clone(); }
            return if e.species.is_some() { text::title_case(&e.species.as_str().replace('_', " ")) } else { "A villager".into() };
        }
        format!("The {}", w.registry().name(Thing::creature(e.species)).to_lowercase())
    }
    fn target_words(&self, w: &dyn WorldRead, e: &EntityInfo) -> String { if e.id == EntityId::PLAYER { "you".into() } else if is(e, Kinds::VILLAGER) { self.name_of(w, e.id) } else { article(w.registry().name(Thing::creature(e.species))) } }
    pub(crate) fn note(&mut self, w: &dyn WorldRead, line: String) {
        let day = w.settings().ticks_per_day().max(1); let (d, t) = (w.tick() / day + 1, w.tick() % day); let mins = t * 1440 / day;
        if self.log.len() >= tune::LOG_LINES { self.log.drain(..tune::LOG_LINES / 4); }
        self.log.push(format!("[day {d} {:02}:{:02}] {line}", (6 + mins / 60) % 24, mins % 60));
    }

    // ----- casters -----
    pub(crate) fn enroll(&mut self, w: &dyn WorldRead, id: EntityId) {
        if self.casters.contains_key(&id.0) { return; }
        if id == EntityId::PLAYER {
            let mut c = Caster { kind: CasterKind::Player, sway: 20, ..Default::default() };
            c.forms = 1 << SpellForm::Touch as u8 | 1 << SpellForm::Self_ as u8; c.verbs = 1 << SpellVerb::Raise as u16 | 1 << SpellVerb::Lower as u16; c.subjects = 1 << Prop::Heat as u64;
            for s in &w.registry().spells { if s.tags.contains(&sym!("start")) && c.book.len() < 8 { let mut s = s.clone(); glyphs::compile(&mut s); c.book.push(s); } }
            self.casters.insert(id.0, c);
        } else if let Some(e) = w.entity(id) { let kind = if is(&e, Kinds::VILLAGER) { npc::archetype(e.props.get(Prop::Magic)) } else { CasterKind::Innate }; self.enroll_npc(w, &e, kind); }
        else { self.casters.insert(id.0, Caster { kind: CasterKind::Hedge, rank: 1, sway: 30, ..Default::default() }); }
    }
    fn regen(&mut self, w: &dyn WorldRead) {
        let magic = magic_pct(w) as u16;
        for (id, c) in &mut self.casters {
            if c.sway >= c.sway_max() { continue; }
            let strained = w.entity(EntityId(*id)).is_some_and(|e| self.cells.get(&cell_of(BlockPos::from_vec(e.pos))).is_some_and(|x| x.strain >= 50));
            c.regen += magic * if strained { 2 } else { 1 };
            while c.regen >= 100 && c.sway < c.sway_max() { c.regen -= 100; c.sway += 1; }
            c.regen = c.regen.min(99);
        }
    }
    fn hear(&mut self, topic: Sym, holders: u8, of: u8) {
        let t = topic.as_str(); if !t.contains("magic") && !t.contains("spell") { return; }
        let pct = (holders as u32 * 100 / of.max(1) as u32).min(100) as u8;
        if ["forbidden", "dangerous", "cursed", "enemy", "poison"].iter().any(|x| t.contains(x)) { self.taboo = pct; }
        if ["sacred", "wise", "lucky", "god", "safe", "friend"].iter().any(|x| t.contains(x)) { self.favour = pct; }
    }
    /// Villages that revere what a spell touches make it stronger there. 0..=50.
    pub fn belief_bonus(&self, w: &dyn WorldRead, s: Prop, at: BlockPos) -> u8 {
        let mut b = self.favour as u32 / 5; let words = glyphs::concepts(s);
        for l in w.laws() {
            if l.cause.kind != CauseKind::Belief || !matches!(l.status, LawStatus::Active | LawStatus::Locked) || !l.scope.contains(at) { continue; }
            let key = l.key.as_str();
            if ["forbidden", "cursed", "dangerous"].iter().any(|x| key.contains(x)) { continue; }
            if l.mods.iter().any(|m| m.prop == s) || words.iter().any(|x| key.contains(x) || l.tags.iter().any(|t| t.as_str() == *x)) { b += (l.strength as u32 / 4).max(5); }
        }
        b.min(50) as u8
    }
    /// A belief here forbids this subject, or half the village holds magic itself to be dangerous.
    pub fn taboo(&self, w: &dyn WorldRead, s: Prop, at: BlockPos) -> bool {
        if self.taboo >= 50 { return true; }
        let words = glyphs::concepts(s);
        w.laws().iter().any(|l| l.cause.kind == CauseKind::Belief && matches!(l.status, LawStatus::Active | LawStatus::Locked) && l.scope.contains(at) && { let key = l.key.as_str(); ["forbidden", "cursed"].iter().any(|x| key.contains(x)) && words.iter().any(|x| key.contains(x)) })
    }
    /// 100 when the aimed block, the ground under the target or the target's own kind carries the `null` tag: magic does nothing there.
    fn null_pct(w: &dyn WorldRead, at: BlockPos, target: Option<&EntityInfo>) -> u32 {
        let (reg, null) = (w.registry(), sym!("null")); let has = |p: BlockPos| reg.block(w.cell(p).block()).tags.contains(&null);
        if has(at) || has(at.down()) { return 100; }
        if let Some(e) = target { let p = BlockPos::from_vec(e.pos); if has(p.down()) || reg.species(e.species).is_some_and(|s| s.tags.contains(&null)) { return 100; } }
        0
    }

    // ----- the cast -----
    fn refuse(&mut self, w: &dyn WorldRead, who: &str, spell: &str, loud: bool, why: String) -> CastPlan {
        let line = format!("{who} tried {spell}: {why}"); if loud { self.note(w, line.clone()); }
        CastPlan { rules: vec![], once: vec![], sway: 0, clean: false, ops: vec![], hits: vec![], power: 0, miss: 0, outcome: Outcome::Refused, line }
    }
    pub(crate) fn resolve(&mut self, w: &dyn WorldRead, caster: EntityId, spell: &SpellDef, at: BlockPos, target: EntityId, mode: Mode) -> CastPlan {
        if words::is(spell) { return self.resolve_words(w, caster, spell, at, target); }
        use SpellForm as F; use SpellVerb as V;
        let (tick, set, reg) = (w.tick(), w.settings(), w.registry());
        let g = Glyphs::of(spell); let finfo = glyphs::form_info(g.form);
        let me = w.entity(caster); let cpos = me.map_or(at.center(), |e| e.pos); let pos = BlockPos::from_vec(cpos);
        let at = if g.form == F::Self_ { pos } else { at };
        self.enroll(w, caster);
        let who = self.name_of(w, caster); let sname = if spell.name.is_empty() { glyphs::sentence(&g) } else { text::clean(&spell.name, 32) };
        let npc = caster != EntityId::PLAYER; let free = !npc && set.mode == GameMode::Creative;
        let (magic, wild) = (magic_pct(w), wild_pct(w));
        let Some(c) = self.casters.get(&caster.0) else { return self.refuse(w, &who, &sname, false, "nobody is casting.".into()) };
        let (rank, sway, focus, renown, ready, practised) = (c.rank, c.sway, c.focus, c.renown, c.ready, c.practised.binary_search(&g.hash()).is_ok());
        // a sentence can only be said with glyphs you have, unless the whole spell was handed to you
        let missing = if c.knows_spell(g.hash()) { None } else if c.forms & 1 << g.form as u8 == 0 { Some(g.form.label()) } else if c.verbs & 1 << g.verb as u16 == 0 { Some(g.verb.label()) } else if c.subjects & 1 << g.subject as u64 == 0 { Some(g.subject.name()) } else { None };
        if magic == 0 { return self.refuse(w, &who, &sname, !npc, "there is no magic in this world.".into()); }
        if tick < ready { return self.refuse(w, &who, &sname, false, "not yet.".into()); }
        if !free && mode != Mode::Innate && g.rank() > rank { return self.refuse(w, &who, &sname, !npc, format!("it needs rank {}, and this is rank {rank}.", g.rank())); }
        if !npc && !free && let Some(glyph) = missing { return self.refuse(w, &who, &sname, true, format!("you do not know the glyph {glyph} yet.")); }
        let tinfo = if target.is_none() || g.form == F::Self_ { None } else { w.entity(target) };
        let cell = w.cell(at); let bdef = reg.block(cell.block());
        // what a Kind or a Bind takes hold of
        let subject = if g.form == F::Self_ { me } else { tinfo };
        let host = match (&subject, cell.is_air()) { (Some(e), _) if is(e, Kinds::CREATURE) => Host::Key(Kinds::CREATURE, e.species), (Some(e), _) => Host::Kinds(if e.id == EntityId::PLAYER { Kinds::PLAYER } else { Kinds::VILLAGER }), (None, false) if g.form != F::Self_ => Host::Key(Kinds::BLOCK, bdef.key), _ => Host::Any };
        // "every wolf", "every villager", "you": who a spell that takes hold of a kind takes hold of
        let kwords = match host { Host::Key(k, id) if k == Kinds::BLOCK => format!("every {}", reg.name(Thing::block(id)).to_lowercase()), Host::Key(_, id) => format!("every {}", reg.name(Thing::creature(id)).to_lowercase()), Host::Kinds(k) if k == Kinds::PLAYER => "you".to_string(), Host::Kinds(_) => "every villager".to_string(), Host::Any => "everything living".to_string() };
        let twords = match (&tinfo, g.form) { (_, F::Self_) => if npc { "themself".to_string() } else { "yourself".to_string() }, (Some(e), _) if e.id == caster => if npc { "themself".to_string() } else { "yourself".to_string() }, (Some(e), _) => self.target_words(w, e), (None, _) if cell.is_air() => "thin air".to_string(), (None, _) => format!("the {}", bdef.name.to_lowercase()) };
        if g.form == F::Kind && host == Host::Any { return self.refuse(w, &who, &sname, !npc, "a Kind spell needs something to point at.".into()); }
        let region = cell_of(at);
        if g.persistent() && (self.bends.iter().filter(|b| !b.permanent() && b.radius != 0 && cell_of(b.center) == region).count() >= tune::BENDS_PER_REGION || self.bends.iter().filter(|b| !b.permanent()).count() >= tune::BENDS_WORLD) {
            return self.refuse(w, &who, &sname, !npc, "the air here is full.".into()); }
        let cost = g.cost(); let deficit = if free { 0 } else { cost.saturating_sub(sway) };
        if deficit > tune::MAX_DEFICIT { return self.refuse(w, &who, &sname, !npc, format!("it costs {cost} sway and there is only {sway}.")); }

        // risk
        let strain = self.strain(at); let taboo = self.taboo(w, g.subject, at);
        let stable = reg.block(w.cell(pos.down()).block()).tags.contains(&sym!("stable"));
        let focus = focus.max(me.map_or(0, |e| e.props.get(Prop::Magic) / 7)).min(15) as i32;
        let base = 4 * g.count() as i32 + strain as i32 / 2 + 2 * deficit as i32 + if practised { 0 } else { tune::UNPRACTISED } + if taboo { tune::TABOO } else { 0 } + if g.mods.deep { 10 } else { 0 } - if g.mods.slow { 10 } else { 0 }
            + match mode { Mode::ShowOff => tune::SHOW_OFF, Mode::Experiment => tune::EXPERIMENT, _ => 0 } - 6 * rank as i32 - focus - if stable { 10 } else { 0 };
        let mut miss = (base.clamp(1, 90) as u32 * wild / 100).min(100);
        if mode == Mode::Innate { miss = (tune::INNATE_MISS * wild / 100).min(100); }
        if npc && !set.rules.magicians { miss = 0; }
        // a giant's spell is a move it telegraphed, not a gamble: no rifts and hiccups trailing out of every arena
        if mode == Mode::Innate && me.as_ref().is_some_and(|e| reg.species(e.species).is_some_and(|d| d.tags.contains(&sym!("giant")))) { miss = 0; }
        let mut rng = Rng::new(w.seed(), tick, caster.0 as u64, 0x4D01);
        #[allow(unused_mut)] let (mut roll, mut d100) = (rng.below(100), rng.below(100) + 1);
        #[cfg(test)] if let Some((a, b)) = self.rig { roll = a; d100 = b; }
        let miscast = roll < miss;

        // power
        let credence = (renown as u32 / 2).min(25); let belief = self.belief_bonus(w, g.subject, at) as u32;
        let null = Self::null_pct(w, at, tinfo.as_ref());
        let power = (g.power as u32 * magic * (100 + credence + belief) * (100 - null) / 1_000_000).min(100) as u8;

        let mut plan = CastPlan { rules: vec![], once: vec![], sway: if free { 0 } else { cost.min(sway) }, clean: !miscast, ops: vec![], hits: vec![], power, miss: miss as u8, outcome: Outcome::Clean, line: String::new() };
        let (mut g2, mut p) = (g, power); let mut tail = String::new();
        let (mut back, mut drift, mut swell, mut more_strain) = (false, 0u16, 1u16, 0u16);
        let (mut sev, mut row): (u8, Option<&'static MiscastRow>) = (0, None);
        if miscast {
            sev = miscast::severity(d100, strain, g.power, deficit, magic, wild); #[allow(unused_mut)] let mut pick = rng.below(1000);
            #[cfg(test)] if self.rig.is_some() { pick = 0; }
            let (_, r) = miscast::variant(sev, pick); row = Some(r);
            plan.outcome = Outcome::Miscast { kind: r.kind, severity: sev }; more_strain = 5;
            match r.kind {
                MiscastKind::Fizzle => p = 0, MiscastKind::Sputter => p = ((p as u32 * r.b.clamp(1, 100) as u32) / 100).max(1) as u8, MiscastKind::Drift => drift = r.a.max(2), MiscastKind::Swell => { swell = r.a.clamp(2, 3); more_strain += r.b.min(30); }
                MiscastKind::Backwash => back = true, MiscastKind::Flip => g2.verb = glyphs::verb_info(g.verb).inverse, MiscastKind::WrongNoun => g2.subject = glyphs::kin(g.subject), _ => {}
            }
        }
        let lasting = row.is_some_and(|r| r.lasting);
        if null >= 100 { p = 0; tail = "Nothing happens. This ground does not take magic.".into(); }
        // someone's ward against magic stands here
        if p > 0 && let Some(b) = self.bends.iter().find(|b| b.suspended.is_none() && b.owner != caster && b.radius != 0 && b.covers(at) && Glyphs::of(&b.spell).verb == V::Unbind && (p as u32 + 10 * rank as u32) < b.power as u32 + 10 * b.owner_rank as u32) {
            tail = format!("It is swallowed by {}.", b.name); p = 0; }
        let mut effective = spell.clone(); effective.verb = g2.verb; effective.subject = Some(g2.subject); effective.name = sname.clone();
        let witnesses = if g.mods.quiet { 0 } else { self.witness(w, caster, cpos, &effective, !miscast, lasting, taboo, row.is_some_and(|r| matches!(r.kind, MiscastKind::Flip | MiscastKind::WrongNoun)), &mut plan.ops) };
        let mut new_words = String::new(); let mut did: Option<String> = None;

        if p == 0 { /* nothing lands */ }
        else if lasting && let Some(r) = row {
            let m = miscast::Mishap { caster, who: &who, rank, spell: &effective, g: g2, power: p, at, host, kind_words: &kwords, target_words: &twords, miss: miss as u8, sev, strain, witnesses };
            match self.lasting(w, r, &m, &mut plan.ops) { Some((name, text)) => tail = format!("It is now a law, \"{name}\". {text}"), None => tail = "The world would not hold it, and it is gone.".into() }
        } else if g2.verb == V::Unbind && !finfo.persistent {
            tail = self.unbind(w, &who, rank, p, at, &mut plan.ops);
            plan.hits.push(Hit { who: tinfo.map_or(EntityId::NONE, |e| e.id), at }); plan.rules = glyphs::rules(&g2, p, glyphs::Aim::Any);
        } else if g2.persistent() {
            let center = if back { pos } else if drift > 0 { let d = drift as i32; let (x, z) = (at.x + rng.range(-d, d), at.z + rng.range(-d, d)); BlockPos::new(x, w.surface_y(x, z).unwrap_or(at.y), z) } else { at };
            let radius = if finfo.persistent { g2.radius() * swell } else { 2 * swell };
            let dur = g2.dur() as u64 * if finfo.persistent { 1 } else { 3 };
            let bhost = if g2.form == F::Kind || !finfo.persistent { host } else { Host::Any };
            let effect = glyphs::effect_words(&g2, p);
            let rite = if !miscast && finfo.persistent { self.rite(w, center, g.hash(), &who, &sname) } else { None };
            let place = if g2.form == F::Kind { within(&kwords, radius) } else { format!("Within {radius} m of where it was cast") };
            let mut b = Bend { key: self.next_key(), law: None, slot: 0, owner: caster, owner_name: who.clone(), owner_rank: rank, spell: effective.clone(), hash: g.hash(), center, radius, power: p, born: tick, proposed: tick, expires: tick + dur, origin: BendOrigin::Cast, host: bhost, every: 40,
                scar: None, locked: false, suspended: None, name: text::clean(&format!("{} {sname}", whose(&who)), limits::NAME_LEN), text: format!("{place}: {effect}. It fades in {}.", span(dur)),
                cause: Cause { kind: CauseKind::Magic, actor: who.clone(), actor_id: caster, line: format!("{who} cast {sname} on purpose. The risk was {miss}%."), at: center, from: vec![], counts: vec![("risk %".into(), miss), ("power".into(), p as u32)], thing: Some(Thing::spell(spell.key)) } };
            if let Some(casts) = rite {
                b.origin = BendOrigin::Ritual; b.expires = u64::MAX; b.power = (p / 2).max(2); b.name = text::clean(&format!("The {sname} Rite"), limits::NAME_LEN);
                let list = casts.iter().map(|(n, t)| format!("{n} at {}", self.clock(w, *t))).collect::<Vec<_>>().join(", ");
                b.text = format!("{place}: {}, for good.", glyphs::effect_words(&g2, b.power));
                b.cause.line = format!("{sname} was cast cleanly three times in one place within a day: {list}."); b.cause.counts = vec![("casts".into(), casts.len() as u32), ("power".into(), b.power as u32)];
                for old in &mut self.bends { if old.hash == g.hash() && !old.permanent() && cell_of(old.center) == region && old.suspended.is_none() { old.expires = tick; } }
                self.stats.rites += 1;
            }
            let (name, text, rite_done) = (b.name.clone(), b.text.clone(), b.origin == BendOrigin::Ritual);
            if self.install(w, b, &mut plan.ops) {
                if let Some(k) = glyphs::weather(&g2) { plan.ops.push(Op::Weather { kind: k, ticks: dur.min(12_000) as u32 }); }
                tail = if rite_done { format!("That is the third time today. It is now a law, \"{name}\". {text}") } else { let marks = self.rite_marks(at).filter(|_| finfo.persistent && !miscast).map_or(String::new(), |(_, n)| format!(" ({n} of {} toward a rite.)", tune::RITE_CASTS)); format!("{text}{marks}") };
            } else { tail = "It would not hold.".into(); }
        } else {
            // instant: who and what it lands on
            let single = !matches!(g2.form, F::Burst);
            if back { plan.hits.push(Hit { who: caster, at: pos }); plan.rules = glyphs::rules(&g2, p, glyphs::Aim::Caster { cur: me.map(|e| e.props.get(g2.subject)) }); }
            else if single && swell == 1 {
                let mut t = tinfo; let mut tat = at;
                if drift > 0 { // the nearest other thing takes it
                    let from = t.map_or(at.center(), |e| e.pos); let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(from, drift as f32, 8, &mut v);
                    let other = v.iter().find(|e| e.id != caster && Some(e.id) != t.map(|x| x.id) && is(e, Kinds::LIVING)).copied(); self.scratch = v;
                    match other { Some(e) => { new_words = self.target_words(w, &e); tat = BlockPos::from_vec(e.pos); t = Some(e); }
                        None => { tat = at.offset(rng.range(-2, 2), 0, rng.range(-2, 2)); t = None; let c2 = w.cell(tat); new_words = if c2.is_air() { "nothing at all".into() } else { format!("the {}", reg.block(c2.block()).name.to_lowercase()) }; } }
                }
                match (g2.form, t) {
                    (F::Self_, _) if drift == 0 => { plan.hits.push(Hit { who: caster, at: pos }); plan.rules = glyphs::rules(&g2, p, glyphs::Aim::Caster { cur: me.map(|e| e.props.get(g2.subject)) }); }
                    (_, Some(e)) => { plan.hits.push(Hit { who: e.id, at: BlockPos::from_vec(e.pos) }); plan.rules = glyphs::rules(&g2, p, glyphs::Aim::Living { cur: Some(e.props.get(g2.subject)) });
                        if g2.picky() && e.props.get(g2.subject) < glyphs::NOTICE && tail.is_empty() { plan.rules.clear(); plan.hits.clear(); tail = format!("There is not enough {} there to answer.", g2.subject.name()); } }
                    (_, None) => { let c2 = w.cell(tat); let bp = *reg.bprops(c2.block()); plan.rules = if c2.is_air() || !Self::changes(&g2, p, c2, &bp) { vec![] } else { glyphs::rules(&g2, p, glyphs::Aim::Block(bp)) };
                        if plan.rules.is_empty() { if tail.is_empty() && !miscast { tail = if c2.is_air() { "It lands on nothing.".into() } else { format!("Nothing about the {} changes.", reg.block(c2.block()).name.to_lowercase()) }; } } else { plan.hits.push(Hit { who: EntityId::NONE, at: tat }); did = Some(glyphs::block_words(&plan.rules[0].effects[0])); } }
                }
            } else {
                let (center, include) = if g2.form == F::Burst || g2.form == F::Self_ { (cpos, g2.form == F::Self_) } else { (tinfo.map_or(at.center(), |e| e.pos), false) };
                let r = if g2.form == F::Burst { g2.radius() * swell } else { 3 }; let cap = if g2.form == F::Burst { g2.cap() * swell as usize } else { 12 };
                plan.hits = self.gather(w, &g2, p, caster, center, r as f32, cap, include); plan.rules = glyphs::rules(&g2, p, glyphs::Aim::Any);
                if plan.hits.is_empty() { plan.rules.clear(); if tail.is_empty() && !miscast { tail = "Nothing nearby answers.".into(); } }
            }
            if g2.verb == V::Reveal && let Some(t) = self.reveal(w, at) { tail = t; }
        }

        // aftermath
        let add = cost.div_ceil(2) + more_strain; let s = self.cells.entry(region).or_default(); s.strain = (s.strain as u16 + add).min(100) as u8;
        if deficit > 0 { plan.ops.push(Op::Hurt { who: caster, amount: deficit, kind: DamageKind::Magic, by: caster }); }
        let mut ranked = None;
        if let Some(c) = self.casters.get_mut(&caster.0) {
            if !free { c.sway = c.sway.saturating_sub(cost); }
            c.ready = tick + tune::COOLDOWN; c.casts += 1; c.idle_since = tick; c.learn_glyphs(&g);
            // a spell that turned into something else on the way out shows you the glyph it turned into
            if row.is_some_and(|r| matches!(r.kind, MiscastKind::Flip | MiscastKind::WrongNoun)) && c.learn_glyphs(&g2) && !npc { tail.push_str(&format!(" You know the glyph {} now.", if g2.verb != g.verb { g2.verb.label() } else { g2.subject.name() })); }
            if miscast { c.miscasts += 1; } else {
                if let Err(i) = c.practised.binary_search(&g.hash()) && c.practised.len() < 64 { c.practised.insert(i, g.hash()); }
                if !c.knows_spell(g.hash()) && c.book.len() < tune::BOOK && (npc || !w.registry().spells.iter().any(|s| Glyphs::of(s).hash() == g.hash())) { let mut s = spell.clone(); glyphs::compile(&mut s); s.name = sname.clone(); c.book.push(s); }
                let r = tune::RANKS.iter().filter(|n| c.practised.len() >= **n).count() as u8; if r > c.rank { c.rank = r; ranked = Some(r); }
            }
        }
        self.stats.casts += 1; if miscast { self.stats.miscasts += 1; } else { self.stats.clean += 1; }
        if !npc {
            let landed = !plan.hits.is_empty() || plan.ops.iter().any(|o| matches!(o, Op::ProposeLaw(_)));
            if !miscast && let Some(found) = self.found_by_trying(w, &g, &mut plan.ops) { tail.push_str(&found); }
            self.player_deal(w, spell, target, at, &plan.hits, !miscast && landed, row.is_some_and(|r| r.kind >= MiscastKind::Drift), &mut plan.ops);
        }
        let color = glyphs::color(g2.subject);
        plan.ops.push(Op::Fx { at, fx: if p == 0 { sym!("fizzle") } else { glyphs::fx(g2.subject) }, color, sound: if g.mods.quiet { Sym::NONE } else if miscast { sym!("miscast") } else { sym!("cast") } });
        plan.ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: caster, kind: EventKind::Cast { spell: spell.key, clean: !miscast } })));
        if miscast { plan.ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: caster, kind: EventKind::Miscast { spell: spell.key, severity: sev.min(100) } }))); }

        // the line everyone reads
        let on = if g.form == F::Self_ { String::new() } else if g.form == F::Burst { if !npc { " around you".to_string() } else if me.is_some_and(|e| is(&e, Kinds::CREATURE)) { " around itself".to_string() } else { " around them".to_string() } } else if finfo.persistent && g.form != F::Kind { String::new() } else { format!(" on {twords}") };
        let paid = if deficit > 0 { format!(" It cost {deficit} health as well as the last of the sway.") } else { String::new() };
        let mut line = if let Some(r) = row {
            let effect = glyphs::effect_words(&g2, p); let pick = Rng::new(w.seed(), tick, caster.0 as u64, 0x4D05).below(r.lines.len().max(1) as u32) as usize;
            let text = miscast::fill(r.lines.get(pick).map_or("{Whose} {spell} goes wrong.", |s| s.as_str()), &[("{Whose}", &whose(&who)), ("{Who}", &who), ("{them}", &them(&who)), ("{spell}", &sname), ("{target}", &twords), ("{new}", match if r.kind == MiscastKind::WrongNoun { g2.subject.name() } else { &new_words } { "" => "nothing in particular", x => x }), ("{old}", g.subject.name()), ("{effect}", &effect)]);
            format!("{who} cast {sname}{on}. Risk {miss}%, rolled {roll}: a miscast, severity {sev}. {text}")
        } else if tail.is_empty() { format!("{who} cast {sname}{on}: {}. Risk was {miss}%.", did.take().unwrap_or_else(|| self.landed(&g2, p, plan.hits.len()))) } else { format!("{who} cast {sname}{on}. Risk was {miss}%.") };
        if !tail.is_empty() { line.push(' '); line.push_str(&tail); }
        line.push_str(&paid);
        if let Some(r) = ranked { line.push_str(&format!(" {who} {} rank {r} now.", if npc { "is" } else { "are" })); }
        self.note(w, line.clone()); self.log.append(&mut self.asides);
        if npc && let Some(r) = row && !r.says.is_empty() && mode != Mode::Innate {
            let say = r.says[Rng::new(w.seed(), tick, caster.0 as u64, 0x4D06).below(r.says.len() as u32) as usize].clone();
            self.note(w, format!("{who}: \"{say}\"")); plan.ops.push(Op::Speech { who: caster, text: say, mood: if lasting { Mood::Fear } else { Mood::Content }, reply: false });
        }
        if !npc && let Some(r) = ranked { plan.ops.push(Op::Toast { title: format!("Rank {r}"), text: format!("{} sway. {}", 20 + 10 * r as u16, npc::rank_unlocks(r)), icon: sym!("rune") }); }
        plan.line = line; plan
    }
    fn landed(&self, g: &Glyphs, p: u8, hits: usize) -> String { let e = glyphs::effect_words(g, p); let d = span(g.dur() as u64); if hits > 1 { format!("{e} on {hits} things for {d}") } else if matches!(g.verb, SpellVerb::Reveal | SpellVerb::Call | SpellVerb::Send) { e } else { format!("{e} for {d}") } }
    fn clock(&self, w: &dyn WorldRead, tick: u64) -> String { let day = w.settings().ticks_per_day().max(1); let mins = (tick % day) * 1440 / day; format!("{:02}:{:02}", (6 + mins / 60) % 24, mins % 60) }

    /// Living things and workable blocks in a sphere, nearest first.
    fn gather(&mut self, w: &dyn WorldRead, g: &Glyphs, p: u8, caster: EntityId, center: Vec3, r: f32, cap: usize, include_caster: bool) -> Vec<Hit> {
        let mut hits = Vec::new(); let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(center, r, cap + 1, &mut v);
        for e in v.iter().filter(|e| (e.id != caster || include_caster) && is(e, Kinds::LIVING) && !(g.picky() && e.props.get(g.subject) < glyphs::NOTICE)).take(cap) { hits.push(Hit { who: e.id, at: BlockPos::from_vec(e.pos) }); }
        self.scratch = v;
        let (reg, c, ri) = (w.registry(), BlockPos::from_vec(center), r.ceil() as i32); let mut blocks: ArrayVec<(i64, BlockPos), 32> = ArrayVec::new();
        if hits.len() < cap && glyphs::works_on_block(g, p, &Props([100; 64])) | glyphs::works_on_block(g, p, &Props::EMPTY) {
            for dy in -ri..=ri { for dz in -ri..=ri { for dx in -ri..=ri {
                let q = c.offset(dx, dy, dz); let d = c.dist2(q); if d > (ri * ri) as i64 || blocks.is_full() { continue; }
                let cell = w.cell(q); if !cell.is_air() && glyphs::works_on_block(g, p, reg.bprops(cell.block())) && Self::changes(g, p, cell, reg.bprops(cell.block())) { blocks.push((d, q)); }
            } } }
            blocks.sort_unstable();
            for (_, q) in blocks { if hits.len() >= cap { break; } hits.push(Hit { who: EntityId::NONE, at: q }); }
        }
        hits
    }
    /// Skip blocks a flag spell would not change (already wet, not burning).
    fn changes(g: &Glyphs, p: u8, cell: Cell, props: &Props) -> bool {
        use Prop::*;
        if !matches!(g.verb, SpellVerb::Raise | SpellVerb::Lower | SpellVerb::Give | SpellVerb::Steal | SpellVerb::Swap | SpellVerb::Bind) { return true; }
        let up = g.up() && g.verb != SpellVerb::Swap;
        match (g.subject, up) { (Wet, true) => !cell.has(Flag::Wet) || (p >= 50 && props.has(Porous)), (Wet, false) => cell.has(Flag::Wet), (Heat, false) | (Cold, true) => cell.has(Flag::Burning) || (p >= 50 && props.has(Freezable)), (Flammable | Fuel | Explosive, false) => cell.has(Flag::Burning), (Charged | Conductive, up) => cell.has(Flag::Charged) != up, (Magic | Sacred | Dread | Charm, up) => cell.has(Flag::Hexed) != up, _ => true }
    }

    /// Villagers nearby see it. Clean casts build the caster's name, miscasts spend it; other magicians may pick the spell up; the player learns glyphs by watching.
    fn witness(&mut self, w: &dyn WorldRead, caster: EntityId, pos: Vec3, spell: &SpellDef, clean: bool, lasting: bool, taboo: bool, turned: bool, ops: &mut Vec<Op>) -> u8 {
        let mut v = std::mem::take(&mut self.scratch); v.clear(); w.near(pos, tune::WITNESS_R, 24, &mut v);
        let (mut n, g, tick) = (0u8, Glyphs::of(spell), w.tick());
        for e in &v {
            if e.id == caster { continue; }
            if e.id == EntityId::PLAYER { self.sighting(w, caster, spell, clean, turned, ops); continue; }
            if !is(e, Kinds::VILLAGER) || n as usize >= tune::WITNESSES { continue; }
            n += 1; if lasting { self.bump(e.id, caster, 15); }
            ops.push(Op::SetMood { who: e.id, mood: if taboo { Mood::Anger } else if lasting { Mood::Fear } else if clean { Mood::Awe } else { Mood::Curiosity }, strength: if lasting || taboo { 60 } else { 25 } });
            if clean && let Some(c) = self.casters.get_mut(&e.id.0) && c.kind != CasterKind::Innate && c.rank >= g.rank() && !c.knows_spell(g.hash()) && c.book.len() < npc::book_size(c.kind) + 4 && Rng::new(w.seed(), tick, e.id.0 as u64, 0x4D07).below(100) < 35 {
                let mut s = spell.clone(); glyphs::compile(&mut s); c.book.push(s); c.learn_glyphs(&g); let name = c.name.clone();
                let say = "So that is how it is done."; ops.push(Op::Speech { who: e.id, text: say.into(), mood: Mood::Curiosity, reply: false });
                self.asides.push(format!("    {name} was watching, and has learned {}. {name}: \"{say}\"", spell.name));
            }
        }
        self.scratch = v;
        if let Some(c) = self.casters.get_mut(&caster.0) { c.renown = if clean { (c.renown + n as u16).min(50) } else { c.renown.saturating_sub(2 * n as u16) }; }
        n
    }

    // ----- bends: spells held as laws -----
    pub(crate) fn next_key(&mut self) -> Sym { self.serial = self.serial.wrapping_add(1); Sym::new(&format!("bend_{}", self.serial)) }
    /// The solid block a miscast marks: the aimed one, or the ground under it.
    pub(crate) fn scar_at(&self, w: &dyn WorldRead, at: BlockPos) -> BlockPos { if !w.cell(at).is_air() { at } else { w.surface_y(at.x, at.z).map_or(at, |y| BlockPos::new(at.x, y - 1, at.z)) } }
    /// Propose the bend's law and remember it. Permanent ones push the weakest unlocked one out when the world is full.
    pub(crate) fn install(&mut self, w: &dyn WorldRead, b: Bend, ops: &mut Vec<Op>) -> bool {
        let tick = w.tick();
        if b.permanent() && self.bends.iter().filter(|x| x.permanent()).count() >= tune::MAGIC_LAWS {
            let Some(i) = (0..self.bends.len()).filter(|i| self.bends[*i].permanent() && !self.bends[*i].locked).min_by_key(|i| (self.bends[*i].power, self.bends[*i].born)) else { return false };
            let old = self.bends.remove(i); if let Some(id) = old.law { ops.push(Op::SetLaw { law: id, status: LawStatus::Expired, why: "Faded: the world can only hold so many spells.".into() }); }
            self.note(w, format!("\"{}\" fades to make room.", old.name));
        }
        let mut law = b.law(tick);
        if validate::law(&mut law, w.registry()).is_err() { return false; }
        ops.push(Op::ProposeLaw(Box::new(law))); self.bends.push(b); true
    }
    /// Match bends to their laws: learn ids, notice reverts and locks, end the ones that ran out.
    fn reconcile(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let (tick, laws) = (w.tick(), w.laws()); let mut i = 0;
        while i < self.bends.len() {
            let b = &mut self.bends[i];
            if b.suspended.is_some() { i += 1; continue; }
            let found = match laws.get(b.slot as usize) { Some(l) if l.key == b.key => Some(b.slot as usize), _ => laws.iter().rposition(|l| l.key == b.key) };
            let mut gone = None;
            match found.map(|j| (j, &laws[j])) {
                Some((j, l)) => { b.slot = j as u32; b.law = Some(l.id); b.locked = l.status == LawStatus::Locked; if b.locked { b.expires = u64::MAX; }
                    match l.status { LawStatus::Reverted => gone = Some("was undone"), LawStatus::Expired => gone = Some("has faded"), _ => {} } }
                None if b.law.is_some() => gone = Some("is gone"), None if tick > b.proposed + 40 => gone = Some("never took hold: the world refused it"), None => {}
            }
            if gone.is_none() && tick >= b.expires { if let Some(id) = b.law { ops.push(Op::SetLaw { law: id, status: LawStatus::Expired, why: "The spell ran out.".into() }); } gone = Some("has faded"); }
            match gone { Some(why) => { let b = self.bends.remove(i); if b.scar.is_some() || b.permanent() || b.origin == BendOrigin::Cast { self.note(w, format!("\"{}\" {why}.", b.name)); } } None => i += 1 }
        }
    }
    /// Magic switched off or back on: fading bends wait with their time left, and return.
    fn switch(&mut self, w: &dyn WorldRead, on: bool, ops: &mut Vec<Op>) {
        let tick = w.tick(); self.magic_on = on;
        if !on {
            for b in &mut self.bends { if !b.permanent() && !b.locked && b.suspended.is_none() { b.suspended = Some(b.expires.saturating_sub(tick)); if let Some(id) = b.law.take() { ops.push(Op::SetLaw { law: id, status: LawStatus::Expired, why: "Magic left the world.".into() }); } } }
            self.note(w, "Magic has left the world. Every fading spell waits where it is.".into());
        } else {
            for i in 0..self.bends.len() { if let Some(left) = self.bends[i].suspended.take() { let key = self.next_key(); let b = &mut self.bends[i]; b.key = key; b.law = None; b.slot = 0; b.proposed = tick; b.expires = tick + left; let mut law = b.law(tick); if validate::law(&mut law, w.registry()).is_ok() { ops.push(Op::ProposeLaw(Box::new(law))); } } }
            self.note(w, "Magic is back. The waiting spells pick up where they stopped.".into());
        }
    }
    /// No roll: attack = power + 10 x rank against defence = the bend's power + 10 x its owner's rank + 20 if it is permanent.
    fn unbind(&mut self, w: &dyn WorldRead, who: &str, rank: u8, p: u8, at: BlockPos, ops: &mut Vec<Op>) -> String {
        let tick = w.tick();
        let Some(i) = (0..self.bends.len()).filter(|i| self.bends[*i].suspended.is_none() && self.bends[*i].covers(at)).min_by_key(|i| { let b = &self.bends[*i]; (b.radius == 0, b.radius, b.born) }) else { return "There was nothing here to untie.".into() };
        let b = &mut self.bends[i]; let name = b.name.clone();
        if b.locked { return format!("\"{name}\" is locked, and does not notice."); }
        let (attack, defence) = (p as u64 + 10 * rank as u64, b.power as u64 + 10 * b.owner_rank as u64 + if b.permanent() { 20 } else { 0 });
        if attack >= defence {
            match b.law { Some(id) => { ops.push(Op::SetLaw { law: id, status: LawStatus::Reverted, why: format!("Unbound by {}.", them(who)) }); self.bends.remove(i); } None => { self.bends.remove(i); } }
            self.stats.unbound += 1;
            return format!("\"{name}\" comes undone ({attack} against {defence}).");
        }
        if let Some(c) = self.cells.get_mut(&cell_of(at)) { c.strain = (c.strain + 5).min(100); }
        if b.permanent() { return format!("\"{name}\" holds ({attack} against {defence}). Its mark dims for a moment."); }
        let left = b.expires.saturating_sub(tick) * (defence - attack) / defence.max(1); b.expires = tick + left;
        format!("\"{name}\" holds ({attack} against {defence}), but it will fade sooner: {} left.", span(left))
    }
    /// What Reveal reads off the place: the bends here and who caused them.
    fn reveal(&self, w: &dyn WorldRead, at: BlockPos) -> Option<String> {
        let mut out = String::new();
        for b in self.bends.iter().filter(|b| b.suspended.is_none() && b.radius != 0 && b.covers(at)).take(3) { if !out.is_empty() { out.push(' '); } out.push_str(&format!("It shows \"{}\": {}", b.name, b.cause.line)); }
        if out.is_empty() { let s = self.strain(at); if s >= 25 { out = format!("It shows the air itself, strained to {s}."); } }
        let _ = w; (!out.is_empty()).then_some(out)
    }
    /// Count a clean lasting cast toward a rite. Some = this cast completes it.
    fn rite(&mut self, w: &dyn WorldRead, at: BlockPos, hash: u64, who: &str, spell: &str) -> Option<Vec<(String, u64)>> {
        let (tick, day) = (w.tick(), w.settings().ticks_per_day()); let cell = self.cells.entry(cell_of(at)).or_default();
        for r in &mut cell.rites { if r.casts.first().is_some_and(|c| tick > c.1 + day) { *r = Rite::default(); } }
        let i = cell.rites.iter().position(|r| r.hash == hash && !r.casts.is_empty() && r.at.dist2(at) <= tune::RITE_R * tune::RITE_R).or_else(|| cell.rites.iter().position(|r| r.casts.is_empty())).unwrap_or_else(|| if cell.rites[0].casts.first().map(|c| c.1) <= cell.rites[1].casts.first().map(|c| c.1) { 0 } else { 1 });
        let r = &mut cell.rites[i]; if r.hash != hash || r.casts.is_empty() || r.at.dist2(at) > tune::RITE_R * tune::RITE_R { *r = Rite { hash, spell: spell.to_string(), at, casts: vec![] }; }
        r.casts.push((who.to_string(), tick));
        if r.casts.len() >= tune::RITE_CASTS as usize { let casts = std::mem::take(&mut r.casts); *r = Rite::default(); Some(casts) } else { None }
    }
    /// A mote at every mark near the player, so scars can be found without the book.
    fn show_scars(&self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; let pp = BlockPos::from_vec(p.pos);
        for b in &self.bends { if let Some(at) = b.scar && at.dist2(pp) < 48 * 48 { ops.push(Op::Fx { at: at.up(), fx: sym!("glow_motes"), color: b.color(), sound: Sym::NONE }); } }
        for r in &self.rifts { if r.at.dist2(pp) < 64 * 64 { ops.push(Op::Fx { at: r.at, fx: sym!("ripple"), color: 0x6FC7B5, sound: Sym::NONE }); } }
    }
}

/// Fill in name, rules, sway, cooldown and colour from form, verb, subject, power.
pub fn compile(d: &mut SpellDef) { glyphs::compile(d) }
/// The spells a new player's book holds (tag `start`).
pub fn starter_spells(reg: &Registry) -> Vec<SpellDef> { reg.spells.iter().filter(|s| s.tags.contains(&sym!("start"))).map(|s| { let mut s = s.clone(); compile(&mut s); s }).collect() }
