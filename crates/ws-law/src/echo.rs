//! Echoes: decisions that come back (docs/ECHOES.md, notes in docs/build/echoes.md).
//! A weighty deed plants a Seed. A seed lives in carriers that really exist (a person, a creature, a thing, a place,
//! a tale); it grows when the world's own events touch those carriers, shows a few quiet signs, and blooms when the
//! situation fits. Steps and bloom shapes are data; everything they name is drawn from the live graph.
//! The book says nothing until a bloom has been answered; then the whole thread is written back to its first day.
#[path = "echo_defs.rs"] pub mod defs;
#[path = "echo_graph.rs"] pub mod graph;
#[path = "echo_run.rs"] mod run;
#[cfg(test)] #[path = "echo_tests.rs"] mod tests;

use defs::*;
use serde::{Deserialize, Serialize};
use ws_types::*;

pub const BEAT: u64 = 100;
/// Nothing blooms before the first evening.
pub const FIRST: u64 = 12_000;
/// About one big bloom per two to three hours of play; small ones between.
pub const BIG_GAP: u64 = 150_000;
pub const SMALL_GAP: u64 = 21_600;
const ENTITY: u64 = 0xEC;
const MAX_SEEDS: usize = 40;

/// What the engine may ask about minds and the pack. ws-sim fills it from ws-mind, the inventory and `ws_create::worth`;
/// every field has a harmless default, so the engine also runs on events alone.
pub struct MindView<'a> {
    /// How a villager feels about the player, -100..=100.
    /** where one lies, if it lies anywhere near */ pub lying: &'a dyn Fn(Thing) -> Option<BlockPos>, pub affinity: &'a dyn Fn(EntityId) -> i8, pub grudge: &'a dyn Fn(EntityId) -> u8,
    /// Names of people the authored villager list does not know.
    pub about: &'a dyn Fn(EntityId) -> Option<About>,
    /// The thing in the player's hand, how many of a thing the pack holds, and what a thing is worth (`ws_create::worth::of_thing(..).total`).
    pub held: Thing, pub pack: &'a dyn Fn(Thing) -> u16, pub worth: &'a dyn Fn(Thing) -> u32,
    /// The dead, and what the village has made of each death (`MindState::graves`, `roles`). Asked once a beat.
    pub graves: &'a dyn Fn() -> Vec<Gone>,
    /// Animals that remember the player for one of these (`ws_sim::creature_echo`). Asked once a beat.
    pub beasts: &'a dyn Fn() -> Vec<Beast>,
}
/// Who somebody is, for people the authored list does not know (`MindState::about`).
#[derive(Clone, Debug, Default, PartialEq)] pub struct About { pub name: String, pub job: Sym, pub age: u8, pub secret: String, /** (who, affinity, what they are to this one, owed to them) */ pub ties: Vec<(Sym, i8, Sym, i16)> }
/// A death as ws-mind knows it, so that an echo never blames, bereaves or employs anyone the village does not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gone { pub who: EntityId, pub at: BlockPos, pub seen: bool, pub blamed: EntityId, pub heir: EntityId, pub successor: EntityId }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Bond { #[default] Spared, Orphan, Waits }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Beast { pub id: EntityId, pub species: Sym, pub at: BlockPos, pub bond: Bond }
impl MindView<'static> { pub fn none() -> Self { MindView { lying: &|_| None, graves: &|| Vec::new(), beasts: &|| Vec::new(), affinity: &|_| 0, grudge: &|_| 0, about: &|_| None, held: Thing { kind: ThingKind::Item, key: Sym::NONE }, pack: &|_| 1, worth: &|_| 0 } } }

/// A carrier, or anything else a line can point at.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Ref { pub id: EntityId, pub key: Sym, pub at: BlockPos, pub alive: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum SeedState { #[default] Growing, Blooming, Done, Dead }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Line { pub tick: u64, pub text: String }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Seed {
    pub id: u32, pub tick: u64, pub deed: Deed, pub good: bool, pub secret: bool, pub weight: u8, pub at: BlockPos, pub subject: Ref,
    pub witnesses: ArrayVec<EntityId, 4>, pub carriers: ArrayVec<(Slot, Ref), 12>,
    pub ripe: u8, pub signs: u8, pub last_sign: u64, pub last_meet: u64, pub aged: u8, pub away_since: u64, pub was_away: bool,
    pub done: ArrayVec<(Sym, u8), 24>, pub state: SeedState, pub count: u32, pub from: u32,
    /// The deed in a sentence, then every sign, the bloom and how it ended. Private until the end.
    pub line: String, pub thread: Vec<Line>, pub bloom: Sym, pub out: Sym, pub written: bool, /** where it began, as people call the town */ pub village: String,
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Run { pub seed: u32, pub bloom: Sym, pub start: u64, pub at: BlockPos, pub n: [u32; 6], pub bits: u8 }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Holder { #[default] Player, Villager(EntityId), Ground, Water, Gone }
/// A made thing the world has noticed. Kept per kind of thing: ws-sim has no identity per stack yet.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct ItemRow { pub thing: Thing, pub made: u64, pub worth: u32, pub strong: bool, pub uses: u16, pub seen: u16, pub notoriety: u8, pub name: String, pub holder: Holder, pub at: BlockPos, pub last_use: u64, pub prey: Sym, /** forces it has already been felt by, a bit each */ pub felt: u8, /** times it has been asked for back, and when it was handed over */ pub asks: u8, pub lent: u64 }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Person { pub key: Sym, pub id: EntityId, pub name: String, pub at: BlockPos, pub alive: bool, pub gifts: u16, pub said: u16, pub hurt_day: u64, pub promise: u64, pub affinity: i8, pub job: Sym, pub age: u8, pub secret: String, pub ties: Vec<(Sym, i8, Sym, i16)> }
/// Something worth a neighbour's breath: lines ready to be said, and by when they are stale.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Remark { pub about: Sym, pub lines: Vec<String>, pub from: u64, pub until: u64 }
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pet { pub id: EntityId, pub species: Sym, pub at: BlockPos, pub alive: bool, pub seen: u64, pub fed: u16, pub left: bool, pub made: bool }
/// Something the world did this beat that a seed might grow on.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Trig { pub when: When, pub who: EntityId, pub key: Sym, pub at: BlockPos }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct EchoState {
    pub seeds: Vec<Seed>, pub run: Option<Run>, pub items: ArrayVec<ItemRow, 12>, pub people: Vec<Person>, pub pets: ArrayVec<Pet, 12>,
    /// Shapes already used in this life: a second seed of the same kind blooms another way.
    pub used: Vec<Sym>, pub next: u32, pub last_big: u64, pub last_small: u64, pub good_n: u16, pub bad_n: u16,
    pub player: BlockPos, pub phase: u8, pub weather: WeatherKind, pub title: String,
    /// Echoes of made things are off in Creative unless this is set.
    pub creative: bool,
    trigs: ArrayVec<Trig, 24>, claimed: ArrayVec<Sym, 12>, fires: ArrayVec<(BlockPos, u16, u64), 4>, mended: ArrayVec<(u32, u16), 6>,
    low: ArrayVec<(EntityId, Sym, u64, BlockPos), 4>, defended: ArrayVec<(EntityId, EntityId, u64), 4>, parents: ArrayVec<(Sym, u64), 8>, home: BlockPos,
    /// Lines and errands of somebody who has only just been sent for: (seed, what, until).
    late: Vec<(u32, Do, u64)>,
    /// Laws lately asked for, so that no two blooms sound alike.
    airs: ArrayVec<(Sym, u64), 16>,
    /// Every line already used in this life. No line is used twice.
    told: Vec<u32>,
    pub remarks: Vec<Remark>, next_remark: u64,
    /// What people call the town the player is in or was last in (set by ws-sim).
    pub village: String, stood_by: u64,
    /// Lines just spoken, for the talk box. Drained by ws-sim.
    #[serde(skip)] pub said: Vec<(EntityId, String)>,
    #[serde(skip)] scratch: Vec<EntityInfo>,
}

pub(crate) fn flat2(a: BlockPos, b: BlockPos) -> i64 { let (x, z) = ((a.x - b.x) as i64, (a.z - b.z) as i64); x * x + z * z }
/// Places of the valley people have a word for: (x, z, reach, what they call it).
const SPOTS: &[(i32, i32, i32, &str)] = &[(-20, -57, 9, "the forge"), (20, -57, 9, "the bakery"), (0, -105, 9, "the shrine"), (0, -78, 5, "the well"), (7, -72, 6, "Wessa's stall"), (0, -36, 12, "the bridge"), (-9, -71, 6, "Founder's Oak"), (0, -82, 52, "Wrenfold"), (-24, -24, 16, "the Low Field"), (-44, -28, 10, "the barn"), (0, 0, 24, "the knoll"),
    (70, -110, 24, "The Count"), (-82, -86, 22, "the old grove"), (-62, -116, 22, "the magician's crag"), (-60, -48, 16, "the stepping stones"), (18, 90, 26, "The Yawn"), (10, -200, 40, "the Gap"), (-176, -88, 26, "Wren Spring"), (120, 36, 46, "Glasswater"), (-130, 30, 62, "Wolf Wood")];
pub(crate) fn place_name(w: &dyn WorldRead, at: BlockPos) -> String { if w.settings().classic_valley && let Some(s) = SPOTS.iter().find(|s| flat2(at, BlockPos::new(s.0, 0, s.1)) <= s.2 as i64 * s.2 as i64) { return s.3.into(); } crate::director::grammar::place_name(crate::director::defs::library(), w, RegionId::of(at)) }
fn has(tags: &[Sym], t: &str) -> bool { tags.iter().any(|x| x.as_str() == t) }

/// Words that own up to something: "it was me", "I killed"...
pub fn owns_up(words: &str) -> bool { run::says(words, &["it was me", "i did it", "i killed", "i confess", "my doing"]) }

impl EchoState {
    pub fn new(_s: &WorldSettings) -> Self { EchoState { next: 1, ..Default::default() } }
    /// After loading: drop what the shipped content no longer knows.
    pub fn sanitize(&mut self) { let lib = library(); if let Some(r) = &self.run && !lib.blooms.iter().any(|b| b.id == r.bloom) { self.run = None; } self.seeds.truncate(MAX_SEEDS * 2); self.people.truncate(96); self.late.truncate(16); self.told.truncate(8192); self.remarks.truncate(24); }
    pub fn state_hash(&self) -> u64 { postcard::to_allocvec(self).map(|b| b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))).unwrap_or(0) }
    /// Every echo of this life, oldest first: the deed, its carriers, what was shown and how it ended.
    pub fn stories(&self) -> &[Seed] { &self.seeds }
    /// The made things the echoes follow: where each is, how well known, and which forces have found it.
    pub fn things(&self) -> &[ItemRow] { &self.items }
    /// What neighbours mean to say to the player's face, not said yet.
    pub fn unsaid(&self) -> impl Iterator<Item = &str> { self.remarks.iter().flat_map(|r| r.lines.iter().map(|l| l.as_str())) }
    /// The bloom the player is standing in, if any: (shape, seed).
    /// The bloom as an entry of the Errands ribbon: what is at the door, and what could be done about it.
    pub fn quest(&self, w: &dyn WorldRead) -> Option<QuestView> {
        let (b, seed) = self.blooming()?; let run = self.run.as_ref()?; let who = |s: Slot| self.draw(w, seed, s).filter(|r| r.key.is_some() || !r.id.is_none()).map(|r| { let k = w.registry().species(r.key); match k { Some(d) if graph::villager(r.key).is_none() => format!("the {}", d.name.to_lowercase()), _ => self.name_of(&r) } }).unwrap_or_else(|| "them".into());
        let steps = b.outs.iter().take(5).filter_map(|o| Some(match o.by.as_ref()? {
            By::Say(s) => format!("Talk to {}.", who(*s)), By::Sorry(s) => format!("Tell {} the truth, or that you are sorry.", who(*s)), By::Gift(s, n) => format!("Bring {} something, {n} in all.", who(*s)), By::GiftTag(s, t, n) => format!("Bring {} {n} of: {}.", who(*s), t.as_str().replace('_', " ")),
            By::Hurt(s) | By::Kill(s) => format!("Raise your hand to {}.", who(*s)), By::Feed(s) => format!("Feed {}.", who(*s)), By::Trade(s) => format!("Strike a bargain with {}.", who(*s)), By::Build(t, n) => if t.is_none() { format!("Build there: {n} blocks.") } else { format!("Set down {n} of: {}.", t.as_str().replace('_', " ")) }, By::Plant(n) => format!("Plant {n} there."),
            By::Leave(_) => "Walk away from it.".into(), By::Stay(s, _) => match s { Slot::Grave | Slot::Place => "Stay there a while.".into(), Slot::Home => "Stay at home a while.".into(), _ => format!("Stay by {} a while.", who(*s)) }, By::Take => "Take it back.".into(), By::Use => "Use it.".into(), By::Drop => "Put it down and leave it.".into(), By::Dig(n) => format!("Dig there: {n} blocks."), By::Claim(s) => format!("Say in public what is so about {}.", who(*s)),
        })).map(|s| (s, false)).collect();
        Some(QuestView { key: sym!("echo"), title: self.fill(w, seed, &b.title), text: self.fill(w, seed, &b.text[(rng::hash2(w.seed(), seed.id as u64) % b.text.len() as u64) as usize]), steps, at: Some(run.at), pinned: true, ..Default::default() })
    }
    /// Changes when `quest` would.
    pub fn sig(&self) -> u64 { self.run.as_ref().map(|r| rng::hash2(r.seed as u64, r.bloom.stable_hash())).unwrap_or(0) }
    pub fn blooming(&self) -> Option<(&'static Bloom, &Seed)> { let r = self.run.as_ref()?; Some((library().blooms.iter().find(|b| b.id == r.bloom)?, self.seeds.iter().find(|s| s.id == r.seed)?)) }

    /// Once per tick, after the Director. Reads the world, asks for changes through ops.
    pub fn step(&mut self, w: &dyn WorldRead, _law: &crate::LawState, mind: &MindView, events: &[Event], ops: &mut Vec<Op>) {
        for ev in events { self.observe(w, mind, ev, ops); }
        match w.tick() % BEAT { 30 => self.sense(w, mind), 50 => self.grow(w, ops), 70 => self.bloom_beat(w, mind, ops), 90 => self.speak(w, ops), _ => {} }
    }

    // ---------- people, pets, things: the registers seeds point into ----------
    fn person(&mut self, id: EntityId, key: Sym, at: BlockPos) -> Option<&mut Person> {
        if id.is_none() || id == EntityId::PLAYER { return None; }
        let i = match self.people.iter().position(|p| p.id == id || (p.id.is_none() && key.is_some() && p.key == key)) { Some(i) => i, None => { if self.people.len() >= 96 { let seeds = &self.seeds; let i = self.people.iter().position(|p| graph::villager(p.key).is_none() && !seeds.iter().any(|s| s.subject.key == p.key || s.carriers.iter().any(|c| c.1.key == p.key)))?; self.people.remove(i); } self.people.push(Person { key, id, at, alive: true, ..Default::default() }); self.people.len() - 1 } };
        let p = &mut self.people[i]; p.id = id; if key.is_some() && p.key.is_none() { p.key = key; } Some(p)
    }
    fn is_person(&self, w: &dyn WorldRead, id: EntityId, species: Sym) -> bool { self.people.iter().any(|p| p.id == id) || graph::villager(species).is_some() || species.as_str() == "villager" || !w.registry().species_ix.contains_key(&species) }
    /// Villagers within sight of a spot, nearest first, never the one it happened to.
    fn witnesses(&mut self, w: &dyn WorldRead, at: BlockPos, not: EntityId) -> ArrayVec<EntityId, 4> {
        let mut out = ArrayVec::new(); self.scratch.clear(); w.near(at.center(), 16.0, 24, &mut self.scratch);
        for e in &self.scratch { if e.kind == Kinds::VILLAGER && e.id != not && e.goal != GoalKind::Sleep && !out.is_full() { out.push(e.id); } }
        for i in 0..self.scratch.len() { let e = self.scratch[i]; if e.kind == Kinds::VILLAGER { self.person(e.id, e.species, BlockPos::from_vec(e.pos)); } }
        out
    }
    fn trig(&mut self, when: When, who: EntityId, key: Sym, at: BlockPos) { if !self.trigs.is_full() { self.trigs.push(Trig { when, who, key, at }); } }

    /// Plant a seed. The same deed done to the same one is one seed, heavier.
    fn plant(&mut self, w: &dyn WorldRead, deed: Deed, good: bool, weight: u8, subject: Ref, at: BlockPos, witnesses: ArrayVec<EntityId, 4>, carriers: &[(Slot, Ref)], from: u32) -> Option<u32> {
        if let Some(s) = self.seeds.iter_mut().find(|s| s.deed == deed && s.subject.key == subject.key && s.subject.id == subject.id && matches!(s.state, SeedState::Growing | SeedState::Blooming)) { s.weight = s.weight.saturating_add(weight / 4).min(100); s.count += 1; s.ripe = s.ripe.saturating_add(5).min(100); return None; }
        // Enough of one kind is enough: what matters about the tenth is that there were nine before it.
        if !matches!(deed, Deed::KilledPerson | Deed::SlewGiant | Deed::GavePower) { let same = |s: &Seed| s.deed == deed && s.state == SeedState::Growing; if self.seeds.iter().filter(|s| same(s)).count() >= 3 && let Some(s) = self.seeds.iter_mut().find(|s| same(s)) { s.weight = s.weight.saturating_add(3).min(100); s.count += 1; return None; } }
        if self.seeds.len() >= MAX_SEEDS { let i = self.seeds.iter().position(|s| matches!(s.state, SeedState::Done | SeedState::Dead) && s.written).or_else(|| self.seeds.iter().enumerate().filter(|(_, s)| s.state == SeedState::Growing).min_by_key(|(_, s)| (s.weight, s.ripe)).map(|(i, _)| i))?; self.seeds.remove(i); }
        let id = self.next.max(1); self.next = id + 1; let tick = w.tick();
        let mut s = Seed { id, tick, deed, good, secret: witnesses.is_empty(), weight, at, subject, witnesses, count: 1, from, village: self.village.clone(), ripe: (weight / 5).min(25), ..Default::default() };
        s.carriers.push((Slot::Subject, subject));
        for id in &s.witnesses { if let Some(p) = self.people.iter().find(|p| p.id == *id) && !s.carriers.is_full() { s.carriers.push((Slot::Witness, Ref { id: p.id, key: p.key, at: p.at, alive: true })); } }
        for c in carriers { if !s.carriers.is_full() { s.carriers.push(*c); } }
        s.line = self.fill(w, &s, run::deed_line(deed, s.secret, good));
        s.thread.push(Line { tick, text: s.line.clone() });
        self.seeds.push(s); Some(id)
    }

    // ---------- every tick: what the player did ----------
    fn observe(&mut self, w: &dyn WorldRead, mind: &MindView, ev: &Event, ops: &mut Vec<Op>) {
        use EventKind::*;
        let me = ev.actor == EntityId::PLAYER; let reg = w.registry(); let (at, tick) = (ev.pos, ev.tick); let day = w.settings().ticks_per_day().max(1);
        self.answer(w, mind, ev);
        match &ev.kind {
            Killed { who, species } => {
                let person = self.is_person(w, *who, *species);
                if let Some(p) = self.people.iter_mut().find(|p| p.id == *who) { p.alive = false; }
                if let Some(p) = self.pets.iter_mut().find(|p| p.id == *who) { p.alive = false; }
                self.trig(if me { When::Kill } else { When::Death }, *who, *species, at);
                if !me && person && self.stood_by != 0 && tick <= self.stood_by + 2 {
                    // the player was there and let it happen
                    let key = self.people.iter().find(|p| p.id == *who).map(|p| p.key).unwrap_or(*species); let wit = self.witnesses(w, at, *who);
                    if let Some(id) = self.plant(w, Deed::KilledPerson, false, 90, Ref { id: *who, key, at, alive: false }, at, wit, &[(Slot::Grave, Ref { at, alive: true, ..Default::default() })], 0) { self.reword(w, id, "On {day} {subject} lay bleeding at {place}. You were there. Nobody else could come, and you did not."); }
                }
                if !me { return; }
                self.used_thing(w, mind, at, *species, true);
                if person {
                    let key = self.people.iter().find(|p| p.id == *who).map(|p| p.key).unwrap_or(*species);
                    let wit = self.witnesses(w, at, *who);
                    self.plant(w, Deed::KilledPerson, false, 100, Ref { id: *who, key, at, alive: false }, at, wit, &[(Slot::Grave, Ref { at, alive: true, ..Default::default() })], 0);
                } else if let Some(d) = reg.species(*species) {
                    if has(&d.tags, "giant") { let wit = self.witnesses(w, at, *who); self.plant(w, Deed::SlewGiant, true, 70, Ref { id: *who, key: *species, at, alive: false }, at, wit, &[(Slot::Place, Ref { at, alive: true, ..Default::default() })], 0); return; }
                    // It was at someone's throat: that someone was saved.
                    if let Some(i) = self.defended.iter().position(|d| d.0 == *who) { let (_, v, _) = self.defended.remove(i); if let Some(p) = self.people.iter().find(|p| p.id == v && p.alive) { let r = Ref { id: v, key: p.key, at: p.at, alive: true }; let wit = self.witnesses(w, at, v); self.plant(w, Deed::SavedPerson, true, 80, r, at, wit, &[(Slot::Pack, Ref { key: *species, at, alive: true, ..Default::default() })], 0); } return; }
                    // One of its own was standing by: a parent, a mate, a packmate. Once per kind and day.
                    if self.parents.iter().any(|p| p.0 == *species && tick.saturating_sub(p.1) < day) { return; }
                    self.scratch.clear(); w.near(at.center(), 12.0, 12, &mut self.scratch);
                    if let Some(y) = self.scratch.iter().find(|e| e.kind == Kinds::CREATURE && e.species == *species && e.id != *who).copied() {
                        if self.parents.is_full() { self.parents.remove(0); } self.parents.push((*species, tick));
                        let wit = self.witnesses(w, at, *who);
                        self.plant(w, Deed::KilledParent, false, 55, Ref { id: *who, key: *species, at, alive: false }, at, wit, &[(Slot::Young, Ref { id: y.id, key: *species, at: BlockPos::from_vec(y.pos), alive: true }), (Slot::Pack, Ref { key: *species, at, alive: true, ..Default::default() })], 0);
                    }
                }
            }
            Hurt { who, species, .. } if me && *who != EntityId::PLAYER => {
                self.trig(When::Hurt, *who, *species, at);
                if self.is_person(w, *who, *species) {
                    let key = self.people.iter().find(|p| p.id == *who).map(|p| p.key).unwrap_or(*species);
                    let fresh = self.person(*who, key, at).map(|p| { let f = tick.saturating_sub(p.hurt_day) >= day || p.hurt_day == 0; p.hurt_day = tick.max(1); f }).unwrap_or(false);
                    if fresh { let wit = self.witnesses(w, at, *who); self.plant(w, Deed::HurtPerson, false, 45, Ref { id: *who, key, at, alive: true }, at, wit, &[], 0); }
                } else if let Some(e) = w.entity(*who) {
                    // Was it on someone? Remember whom it had, for the moment it dies.
                    if e.goal == GoalKind::Attack && self.people.iter().any(|p| p.id == e.target) && !self.defended.iter().any(|d| d.0 == *who) { if self.defended.is_full() { self.defended.remove(0); } self.defended.push((*who, e.target, tick)); }
                    // Hurt to the edge and then left alone: that is mercy, if it lasts.
                    if e.hp_pct <= 40 && !self.low.iter().any(|l| l.0 == *who) { if self.low.is_full() { self.low.remove(0); } self.low.push((*who, *species, tick, at)); }
                }
            }
            Stole { from, thing } if me => {
                self.trig(When::Theft, *from, thing.key, at);
                if let Some(p) = self.people.iter().find(|p| p.id == *from) { let r = Ref { id: *from, key: p.key, at: p.at, alive: true }; let wit = self.witnesses(w, at, *from); self.plant(w, Deed::Robbed, false, 55, r, at, wit, &[], 0); }
            }
            Gave { to, thing, .. } if me => {
                self.trig(When::Gift, *to, thing.key, at);
                let Some(p) = self.person(*to, Sym::NONE, at) else { return }; p.gifts = p.gifts.saturating_add(1);
                let (gifts, key, promise) = (p.gifts, p.key, p.promise); let r = Ref { id: *to, key, at, alive: true };
                if promise != 0 { if let Some(p) = self.people.iter_mut().find(|p| p.id == *to) { p.promise = 0; } let wit = self.witnesses(w, at, *to); self.plant(w, Deed::PromiseKept, true, 55, r, at, wit, &[], 0); }
                else if gifts == 5 { let wit = self.witnesses(w, at, *to); self.plant(w, Deed::Gifted, true, 45, r, at, wit, &[], 0); }
                if let Some(i) = self.items.iter().position(|i| i.thing == *thing && i.strong) { self.items[i].holder = Holder::Villager(*to); self.items[i].at = at; self.items[i].asks = 0; self.items[i].lent = tick; let wit = self.witnesses(w, at, *to); self.plant(w, Deed::GavePower, true, 70, Ref { key: thing.key, at, alive: true, ..Default::default() }, at, wit, &[(Slot::Item, Ref { key: thing.key, at, alive: true, ..Default::default() }), (Slot::Holder, r)], 0); }
            }
            Traded { with, thing } if me => self.trig(When::Trade, *with, thing.key, at),
            Said { to, words } if me && !to.is_none() => {
                self.trig(When::Talk, *to, Sym::NONE, at);
                let Some(p) = self.person(*to, Sym::NONE, at) else { return }; p.said = p.said.saturating_add(1);
                let (said, key) = (p.said, p.key);
                if run::says(words, &["i promise", "i swear", "you have my word"]) && p.promise == 0 { p.promise = tick + 2 * day; }
                if run::says(words, &["back", "return it", "return my"]) { self.hand_back(w, *to, ops); }
                // Five things said to a child is a lesson, whatever was meant.
                if said == 5 && self.is_child(key) { let wit = self.witnesses(w, at, *to); self.plant(w, Deed::Taught, true, 55, Ref { id: *to, key, at, alive: true }, at, wit, &[(Slot::Child, Ref { id: *to, key, at, alive: true })], 0); }
            }
            ClaimMade { topic, .. } if me => {
                if !self.claimed.contains(topic) { if self.claimed.is_full() { self.claimed.remove(0); } self.claimed.push(*topic); }
                // An accusation against someone living. Whether it is true is not the engine's to know; the village's answer is the echo.
                let Some((pred, subj)) = topic.as_str().split_once(':') else { return };
                if !["stole", "killed", "lied", "is_cursed", "is_dangerous", "is_enemy", "is_poison", "is_forbidden"].contains(&pred) { return; }
                let Some(p) = self.people.iter().find(|p| p.key.as_str() == subj && p.alive) else { return };
                let r = Ref { id: p.id, key: p.key, at: p.at, alive: true }; let wit = self.witnesses(w, at, p.id);
                self.plant(w, Deed::Slandered, false, 60, r, at, wit, &[(Slot::Tale, Ref { key: *topic, at, alive: true, ..Default::default() })], 0);
            }
            ConvictionSpread { topic, holders, of, .. } => {
                if self.claimed.contains(topic) && *holders as u32 * 2 >= (*of).max(1) as u32 && *holders >= 4 { let t = Ref { key: *topic, at, alive: true, ..Default::default() }; let here = self.player; let wit = self.witnesses(w, here, EntityId::NONE); self.plant(w, Deed::BeliefBegan, true, 60, t, here, wit, &[(Slot::Tale, t)], 0); }
                for s in &mut self.seeds { for c in &mut s.carriers { if c.0 == Slot::Tale && c.1.key == *topic { c.1.alive = *holders > 0; } } }
            }
            Tamed { who, species } if me => { self.trig(When::Tame, *who, *species, at); if !self.pets.iter().any(|p| p.id == *who) { if self.pets.is_full() { self.pets.remove(0); } self.pets.push(Pet { id: *who, species: *species, at, alive: true, seen: tick, ..Default::default() }); } }
            Fed { who, species, .. } if me => { self.trig(When::Feed, *who, *species, at); if let Some(p) = self.pets.iter_mut().find(|p| p.id == *who) { p.fed = p.fed.saturating_add(1); p.seen = tick; } }
            Born { who, species } => self.trig(When::Birth, *who, *species, at),
            Created { thing, .. } if me => {
                if w.settings().mode == GameMode::Creative && !self.creative { return; }
                let worth = (mind.worth)(*thing); let p = reg.props(*thing);
                // Strong by what it is: far more worth than a forged blade, or one property at the top of its scale.
                let blade = (mind.worth)(Thing::item(sym!("blade"))).max(1);
                let strong = worth >= blade * 4 || [Prop::Sharp, Prop::Strength, Prop::Magic, Prop::Explosive, Prop::Heat, Prop::Dread, Prop::Charged, Prop::Toxic].iter().any(|x| p.get(*x) >= 85);
                if self.items.iter().any(|i| i.thing == *thing) { return; }
                if self.items.is_full() { let i = self.items.iter().position(|i| !i.strong).unwrap_or(0); self.items.remove(i); }
                self.items.push(ItemRow { thing: *thing, made: tick, worth, strong, at, ..Default::default() });
                if thing.kind == ThingKind::Creature && !self.pets.is_full() { self.pets.push(Pet { id: EntityId::NONE, species: thing.key, at, alive: true, seen: tick, made: true, ..Default::default() }); }
                if strong { let r = Ref { key: thing.key, at, alive: true, ..Default::default() }; self.plant(w, Deed::MadePower, true, 60, r, at, ArrayVec::new(), &[(Slot::Item, r)], 0); }
            }
            Ignited { .. } if me => {
                self.trig(When::Fire, EntityId::NONE, Sym::NONE, at);
                let i = match self.fires.iter().position(|f| flat2(f.0, at) <= 48 * 48 && tick.saturating_sub(f.2) < 2400) { Some(i) => i, None => { if self.fires.is_full() { self.fires.remove(0); } self.fires.push((at, 0, tick)); self.fires.len() - 1 } };
                self.fires[i].1 += 1;
                // Fire among homes: where people live, or where the player does.
                let homes = self.people.iter().filter(|p| p.alive && flat2(p.at, at) <= 48 * 48).count() >= 2 || w.bases().iter().any(|b| flat2(b.0, at) <= 32 * 32);
                if self.fires[i].1 == 4 && homes { let wit = self.witnesses(w, at, EntityId::NONE); self.plant(w, Deed::Burned, false, 90, Ref { at, alive: true, ..Default::default() }, at, wit, &[(Slot::Place, Ref { at, alive: true, ..Default::default() })], 0); }
            }
            Planted { .. } | BlockPlaced { .. } if me => {
                self.trig(if matches!(ev.kind, Planted { .. }) { When::Plant } else { When::Build }, EntityId::NONE, Sym::NONE, at);
                // Work done on ground the player ruined: after twenty, the place has been restored.
                let Some(id) = self.seeds.iter().find(|s| s.deed == Deed::Burned && flat2(s.at, at) <= 48 * 48).map(|s| s.id) else { return };
                let i = match self.mended.iter().position(|m| m.0 == id) { Some(i) => i, None => { if self.mended.is_full() { self.mended.remove(0); } self.mended.push((id, 0)); self.mended.len() - 1 } };
                self.mended[i].1 += 1;
                if self.mended[i].1 == 20 { let spot = self.seeds.iter().find(|s| s.id == id).map(|s| s.at).unwrap_or(at); let wit = self.witnesses(w, at, EntityId::NONE); self.plant(w, Deed::Restored, true, 70, Ref { at: spot, alive: true, ..Default::default() }, spot, wit, &[(Slot::Place, Ref { at: spot, alive: true, ..Default::default() })], id); }
            }
            Recorded { kind } if me && *kind == sym!("left_to_die") => self.stood_by = tick.max(1),
            Slept => self.trig(When::Sleep, EntityId::NONE, Sym::NONE, at), PlayerDied { .. } => self.trig(When::Died, EntityId::NONE, Sym::NONE, at),
            LawBorn { key, .. } => self.trig(When::Law, EntityId::NONE, *key, at), Cast { spell, .. } if me => self.trig(When::Cast, EntityId::NONE, *spell, at),
            _ => {}
        }
    }
    /// Give a seed another first line than its kind of deed usually has.
    fn reword(&mut self, w: &dyn WorldRead, id: u32, text: &str) { let Some(i) = self.seeds.iter().position(|s| s.id == id) else { return }; let line = self.fill(w, &self.seeds[i], text); let s = &mut self.seeds[i]; s.line = line.clone(); if let Some(l) = s.thread.first_mut() { l.text = line; } }
    /// ws-sim: the player kept somebody from dying (village.rs).
    pub fn rescued(&mut self, w: &dyn WorldRead, who: EntityId, by: Sym) {
        let Some(e) = w.entity(who) else { return }; let at = BlockPos::from_vec(e.pos); let Some(p) = self.person(who, e.species, at) else { return }; let r = Ref { id: who, key: p.key, at, alive: true };
        let pack = [(Slot::Pack, Ref { key: by, at, alive: true, ..Default::default() })]; let wit = self.witnesses(w, at, who);
        if let Some(id) = self.plant(w, Deed::SavedPerson, true, 85, r, at, wit, if by.is_some() { &pack } else { &[] }, 0) { self.reword(w, id, "On {day} {subject} was bleeding to death at {place}. You knelt down and stayed until it stopped."); }
        self.remark(w, "saved_life", "", r);
    }

    // ---------- what the neighbours say about it ----------
    /// Something the player did that people will mention: up to two lines of a pool, not to be said by the one it is about.
    pub fn remark(&mut self, w: &dyn WorldRead, pool: &str, what: &str, about: Ref) { let s = Seed { subject: about, at: about.at, tick: w.tick(), village: self.village.clone(), line: what.into(), count: 1, ..Default::default() }; self.gossip(w, pool, &s); }
    fn gossip(&mut self, w: &dyn WorldRead, pool: &str, seed: &Seed) {
        let Some(p) = library().pools.iter().find(|p| p.pool.as_str() == pool) else { return }; let tick = w.tick(); let day = w.settings().ticks_per_day().max(1);
        let mut lines = Vec::new(); let n = p.lines.len(); let start = (rng::hash2(w.seed(), rng::hash2(seed.id as u64, tick)) % n.max(1) as u64) as usize;
        for k in 0..n { let t = &p.lines[(start + k) % n]; if lines.len() < 2 && self.fresh(t) { let line = self.fill(w, seed, t); self.tell(t); lines.push(line); } }
        if lines.is_empty() { return; }
        if self.remarks.len() >= 16 { self.remarks.remove(0); }
        self.remarks.push(Remark { about: seed.subject.key, lines, from: tick + 500, until: tick + 4 * day });
    }
    /// Beat: somebody stands by the player and has something to say about them.
    fn speak(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let tick = w.tick(); self.remarks.retain(|r| r.until > tick && !r.lines.is_empty()); if tick < self.next_remark || self.remarks.is_empty() || self.phase == 2 { return; }
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; self.scratch.clear(); w.near(p.pos, 7.0, 12, &mut self.scratch);
        let who = self.scratch.iter().filter(|e| e.kind == Kinds::VILLAGER && !self.people.iter().any(|p| p.id == e.id && self.is_child(p.key)) && e.hp_pct > 30 && !matches!(e.goal, GoalKind::Sleep | GoalKind::Flee | GoalKind::Attack)).find_map(|e| self.remarks.iter().position(|r| r.from <= tick && (r.about.is_none() || r.about != e.species)).map(|i| (e.id, i)));
        let Some((id, i)) = who else { return }; let r = &mut self.remarks[i]; let text = r.lines.remove(0); r.from = tick + w.settings().ticks_per_day() / 2;
        self.next_remark = tick + 1500; ops.push(Op::Speech { who: id, text: text.clone(), mood: Mood::Content, reply: false }); self.said.push((id, text));
    }
    fn fresh(&self, template: &str) -> bool { !self.told.contains(&((rng::hash_str(template) >> 32) as u32)) }
    fn tell(&mut self, template: &str) { if self.told.len() >= 8192 { self.told.remove(0); } self.told.push((rng::hash_str(template) >> 32) as u32); }
    /// A line of a step for this seed that has never been used in this life: one written for the deed before one that fits any.
    fn choose<'a>(&self, seed: &Seed, st: &'a Step, says: bool) -> Option<&'a str> where 'static: 'a {
        let lib = library(); let mut best: Option<(u8, u64, &'a str)> = None; let mut offer = |rank: u8, t: &'a str| if !t.is_empty() && self.fresh(t) { let h = rng::hash2(seed.id as u64, rng::hash_str(t)); if best.is_none_or(|b| (rank, h) > (b.0, b.1)) { best = Some((rank, h, t)); } };
        for l in lib.lines.iter().filter(|l| l.step == st.id && (l.deeds.is_empty() || l.deeds.contains(&seed.deed))) { let rank = 1 + !l.deeds.is_empty() as u8; for t in if says { &l.says } else { &l.notes } { offer(rank, t); } }
        if says { if let Some(Sign::Say(_, v)) = &st.sign { for t in v { offer(1, t); } } } else { for t in st.note.split(" | ") { offer(1, t); } }
        best.map(|b| b.2)
    }
    /// Something strong was lent, and is asked for. The longer they have had it the harder it is to let go of.
    fn hand_back(&mut self, w: &dyn WorldRead, to: EntityId, ops: &mut Vec<Op>) {
        let Some(i) = self.items.iter().position(|i| i.strong && i.holder == Holder::Villager(to)) else { return }; let tick = w.tick();
        let it = &mut self.items[i]; it.asks = it.asks.saturating_add(1); let days = tick.saturating_sub(it.lent) / w.settings().ticks_per_day().max(1); let give = it.asks as u64 > (days / 2).min(2); let thing = it.thing; if give { it.holder = Holder::Player; it.asks = 0; }
        if give { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing, count: 1 }); }
        let Some(pool) = library().pools.iter().find(|p| p.pool.as_str() == if give { "thing_returned" } else { "thing_kept" }) else { return }; let n = pool.lines.len(); if n == 0 { return; }
        let start = (rng::hash2(w.seed(), tick) % n as u64) as usize; let t = (0..n).map(|k| &pool.lines[(start + k) % n]).find(|t| self.fresh(t)).unwrap_or(&pool.lines[start]);
        let who = self.people.iter().find(|p| p.id == to).map(|p| Ref { id: to, key: p.key, at: p.at, alive: true }).unwrap_or_default(); let r = Ref { key: thing.key, at: who.at, alive: true, ..Default::default() };
        let mut s = Seed { subject: r, at: who.at, tick, village: self.village.clone(), count: 1, ..Default::default() }; s.carriers.push((Slot::Item, r)); s.carriers.push((Slot::Holder, who));
        let line = self.fill(w, &s, t); self.tell(t); ops.push(Op::Speech { who: to, text: line.clone(), mood: Mood::Content, reply: true }); self.said.push((to, line));
    }
    /// A blow struck with a made thing in hand: notoriety comes from use before witnesses, not from what the thing is.
    fn used_thing(&mut self, w: &dyn WorldRead, mind: &MindView, at: BlockPos, prey: Sym, killed: bool) {
        let Some(i) = self.items.iter().position(|i| i.thing == mind.held && i.strong) else { return };
        let seen = !self.witnesses(w, at, EntityId::NONE).is_empty(); let tick = w.tick();
        let it = &mut self.items[i]; it.uses = it.uses.saturating_add(1); it.last_use = tick; if killed { it.prey = prey; }
        if seen { it.seen = it.seen.saturating_add(1); it.notoriety = it.notoriety.saturating_add(if killed { 6 } else { 2 }).min(100); } else { it.notoriety = it.notoriety.saturating_add(1).min(100); }
        let key = it.thing.key; let uses = it.uses; let first = it.uses == 3 || it.uses.is_multiple_of(40); // a habit goes on being a deed
        self.trig(When::Use, EntityId::NONE, key, at);
        if first { let wit = self.witnesses(w, at, EntityId::NONE); let r = Ref { key, at, alive: true, ..Default::default() }; let id = self.plant(w, Deed::UsedPower, true, 65, r, at, wit, &[(Slot::Item, r), (Slot::Pack, Ref { key: prey, at, alive: true, ..Default::default() })], 0);
            if uses > 3 && let Some(id) = id { self.reword(w, id, match uses { 40 => "By {day} you had used {item} forty times. The first three had felt like something.", 80 => "By {day} it was eighty times that you had used {item}. You had not been counting. I had.", _ => "By {day} you had used {item} so often that nobody would have called it using. It was just what your arm did." }); } }
    }

    // ---------- beat: where everyone is, what time it is, what has been left behind ----------
    fn sense(&mut self, w: &dyn WorldRead, mind: &MindView) {
        let tick = w.tick(); let day = w.settings().ticks_per_day().max(1);
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; self.player = BlockPos::from_vec(p.pos);
        self.scratch.clear(); w.near(p.pos, 64.0, 96, &mut self.scratch);
        for i in 0..self.scratch.len() {
            let e = self.scratch[i]; let at = BlockPos::from_vec(e.pos);
            if e.kind == Kinds::VILLAGER { let aff = (mind.affinity)(e.id); let new = graph::villager(e.species).is_none() && !self.people.iter().any(|p| p.id == e.id && !p.name.is_empty() && (p.job.is_some() || p.age > 0)); let about = if new { (mind.about)(e.id) } else { None }; if let Some(p) = self.person(e.id, e.species, at) { p.at = at; p.alive = true; p.affinity = aff; if let Some(a) = about { p.name = a.name; p.job = a.job; p.age = a.age.max(1); p.secret = a.secret; p.ties = a.ties; p.ties.truncate(12); } } }
            else if e.kind == Kinds::CREATURE && let Some(p) = self.pets.iter_mut().find(|p| p.id == e.id || (p.made && p.id.is_none() && p.species == e.species)) { p.id = e.id; p.at = at; if at.dist2(self.player) <= 32 * 32 { p.seen = tick; p.left = false; } }
        }
        // What the village itself decided about a death: who is blamed, who has the keys, who does the work now.
        for g in (mind.graves)() {
            let Some(i) = self.seeds.iter().position(|s| s.deed == Deed::KilledPerson && s.subject.id == g.who && matches!(s.state, SeedState::Growing | SeedState::Blooming)) else { continue };
            let secret = !g.seen;
            if secret && !self.seeds[i].secret { // somebody was near, but nobody will say they saw
                let mut s = std::mem::take(&mut self.seeds[i]); s.secret = true; s.witnesses.clear(); s.carriers.retain(|c| c.0 != Slot::Witness);
                s.line = self.fill(w, &s, run::deed_line(s.deed, true, s.good)); if let Some(l) = s.thread.first_mut() { l.text = s.line.clone(); } self.seeds[i] = s;
            }
            for (slot, id) in [(Slot::Blamed, if secret { g.blamed } else { EntityId::NONE }), (Slot::Heir, g.heir), (Slot::Successor, g.successor)] {
                if id.is_none() { continue; } let Some(p) = self.people.iter().find(|p| p.id == id && p.alive) else { continue }; let r = Ref { id, key: p.key, at: p.at, alive: true };
                let c = &mut self.seeds[i].carriers; match c.iter_mut().find(|c| c.0 == slot) { Some(c) => c.1 = r, None => if !c.is_full() { c.push((slot, r)); } }
            }
            if (g.at.x != 0 || g.at.z != 0) && let Some(c) = self.seeds[i].carriers.iter_mut().find(|c| c.0 == Slot::Grave) { c.1.at = g.at; }
        }
        // Animals that carry it themselves: the one that was let go, the one that was orphaned.
        for b in (mind.beasts)() {
            let (deed, slot) = match b.bond { Bond::Spared => (Deed::Spared, Slot::Beast), Bond::Orphan => (Deed::KilledParent, Slot::Young), Bond::Waits => (Deed::AbandonedPet, Slot::Beast) };
            if let Some(s) = self.seeds.iter_mut().find(|s| s.deed == deed && s.subject.key == b.species && s.state == SeedState::Growing) && let Some(c) = s.carriers.iter_mut().find(|c| c.0 == slot) && (c.1.id.is_none() || c.1.id == b.id || !c.1.alive || (slot == Slot::Young && w.entity(c.1.id).is_none())) { c.1 = Ref { id: b.id, key: b.species, at: b.at, alive: true }; }
        }
        // Carriers move and die with what they are.
        for s in &mut self.seeds { for c in &mut s.carriers { if c.1.id.is_none() { if let Some(p) = self.people.iter().find(|p| p.key == c.1.key && c.0 == Slot::Stranger && c.1.key.is_some()) { c.1.id = p.id; } continue; }
        if let Some(p) = self.people.iter().find(|p| p.id == c.1.id) { c.1.at = p.at; c.1.alive = p.alive; } else if let Some(e) = self.scratch.iter().find(|e| e.id == c.1.id) { c.1.at = BlockPos::from_vec(e.pos); } } }
        // Time and weather, as the world's own occasions.
        let t = w.time_of_day(); let phase = if t >= 0.55 { 2 } else if t >= 0.45 { 1 } else { 0 };
        if phase != self.phase { self.phase = phase; self.trig([When::Dawn, When::Dusk, When::Night][phase as usize], EntityId::NONE, Sym::NONE, self.player); }
        let wx = w.weather(); if wx != self.weather { self.weather = wx; match wx { WeatherKind::Rain => self.trig(When::Rain, EntityId::NONE, Sym::NONE, self.player), WeatherKind::Storm => self.trig(When::Storm, EntityId::NONE, Sym::NONE, self.player), _ => {} } }
        // A promise has two days.
        for i in 0..self.people.len() { if self.people[i].promise != 0 && tick >= self.people[i].promise && self.people[i].alive { self.people[i].promise = 0; let p = &self.people[i]; let r = Ref { id: p.id, key: p.key, at: p.at, alive: true }; self.plant(w, Deed::PromiseBroken, false, 55, r, r.at, ArrayVec::new(), &[], 0); } }
        // Mercy that lasted: hurt badly, left alone, still alive ten minutes on.
        let mut i = 0;
        while i < self.low.len() { let (id, species, t0, at) = self.low[i]; if tick.saturating_sub(t0) < 1200 { i += 1; continue; } self.low.remove(i); if w.entity(id).is_some() && flat2(at, self.player) > 24 * 24 { let r = Ref { id, key: species, at, alive: true }; self.plant(w, Deed::Spared, true, 55, r, at, ArrayVec::new(), &[(Slot::Beast, r), (Slot::Pack, Ref { key: species, at, alive: true, ..Default::default() })], 0); } }
        self.defended.retain(|d| tick.saturating_sub(d.2) < 2400);
        // An animal tamed, or a creature made, and then not come back to for three days.
        for i in 0..self.pets.len() { let p = &self.pets[i]; if p.alive && !p.left && tick.saturating_sub(p.seen) >= 3 * day { let r = Ref { id: p.id, key: p.species, at: p.at, alive: true }; let made = p.made; self.pets[i].left = true; self.plant(w, if made { Deed::AbandonedMake } else { Deed::AbandonedPet }, false, 55, r, r.at, ArrayVec::new(), &[(Slot::Beast, r)], 0); } }
        // A strong thing that has left the pack went somewhere: to the ground, to the water, or to nobody knows.
        for i in 0..self.items.len() {
            let it = &self.items[i]; if !it.strong || it.thing.kind == ThingKind::Creature { continue; }
            let n = (mind.pack)(it.thing);
            if n == 0 && it.holder == Holder::Player && it.made + 200 < tick {
                let at = (mind.lying)(it.thing).unwrap_or(self.player); let wet = (-2..=1).any(|dy| (-3..=3).any(|d| { let reg = w.registry(); reg.bprops(w.cell(at.offset(d, dy, 0)).block()).has(Prop::Fluid) || reg.bprops(w.cell(at.offset(0, dy, d)).block()).has(Prop::Fluid) }));
                self.items[i].holder = if wet { Holder::Water } else { Holder::Ground }; self.items[i].at = at; let key = self.items[i].thing.key;
                self.trig(When::Drop, EntityId::NONE, key, at);
                let r = Ref { key, at, alive: true, ..Default::default() }; let wit = self.witnesses(w, at, EntityId::NONE);
                self.plant(w, Deed::CastAway, true, 65, r, at, wit, &[(Slot::Item, r), (Slot::Place, Ref { at, alive: true, ..Default::default() })], 0);
            } else if n > 0 && it.holder != Holder::Player { self.items[i].holder = Holder::Player; }
        }
        if let Some(b) = w.bases().iter().min_by_key(|b| (flat2(b.0, self.player), b.0)) { self.home = b.0; }
    }
}
