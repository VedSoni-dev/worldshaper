//! The mystery: clue cards, red threads, truths, the Nine Leaves, the Hearing and its three endings (docs/PEAK.md 1).
//! `Story` also owns the errands (quests.rs). Everything is data (`content/clues`, `content/story`, `content/quests`); this
//! file only notices, remembers and speaks. ws-sim calls `step` once a tick and drains `out`. Notes: docs/build/story.md.
#[path = "story_defs.rs"] pub mod defs;
#[path = "story_hearing.rs"] mod hearing;
#[path = "story_pages.rs"] pub mod pages;
#[cfg(test)] #[path = "story_tests.rs"] mod tests;

use crate::quests::Errands;
use defs::*;
use pages::{page_of, Page, Where};
use serde::{Deserialize, Serialize};
use ws_types::*;

/// Ticks between two cards, so that a walk through one house is not a pile of paper.
const CARD_GAP: u64 = 160;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] pub struct Card { pub key: Sym, pub tick: u64 }
/// Something the chronicler is about to say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] pub struct Note { pub title: String, pub text: String }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage { #[default] Closed, Open, Law, Loved, Third, Question, Answered }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hearing { pub stage: Stage, pub at: BlockPos, pub next: u64, pub away: bool, pub red: u8, pub laid: u8, /** looks taken while pages are missing */ pub waited: u16, /** who spoke for you */ pub loved: Sym }

/// What the sim must do with this tick's words that no `Op` can carry. Drained every tick, never saved.
#[derive(Clone, Debug, Default)]
pub struct Out { /** (title, line under it, style) across the sky */ pub titles: Vec<(String, String, Sym)>, /** (villager, line): put it in the talk box too */ pub talk: Vec<(EntityId, String)>, /** (topic, text): something the village starts to say */ pub claims: Vec<(Sym, String)> }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Story {
    pub cards: Vec<Card>, pub links: Vec<(Sym, Sym)>, /** 0 before the first act */ pub act: u8,
    pub hearing: Hearing, /** key of the ending chosen */ pub ending: Sym, pub ended: u64,
    pub errands: Errands, /** where each found Leaf is */ pub pages: Vec<Page>, /** how many ended errands the village has already heard of (the sim's own note) */ pub heard: u32, /** the crate the player had open last tick (the sim's own note) */ pub last_crate: Option<BlockPos>,
    pending: Vec<Sym>, next_card: u64, notes: Vec<Note>, next_note: u64,
    talked: Vec<EntityId>, gave: Vec<(Sym, u16)>, killed: Vec<(Sym, u32)>, fed: Vec<(Sym, u32)>, hits: Vec<(Sym, u16)>,
    turns: Vec<(Sym, u32)>, misses: u8, held: bool, denied: u16, twice: u16, blocks: Vec<(BlockPos, Sym, bool)>, later: Vec<(u64, BlockPos, Sym)>, after_day: u64,
    /// Names of people the authored list does not know, told by the sim.
    names: Vec<(Sym, String)>, at: BlockPos,
    /// One-of-a-kind places of this world. Derived: the sim sets it after a start or a load.
    #[serde(skip)] places: Vec<(Sym, BlockPos)>, #[serde(skip)] placed: bool, #[serde(skip)] scratch: Vec<EntityInfo>, #[serde(skip)] pub out: Out,
    /// Changes whenever `quests()` or `clues()` would.
    #[serde(skip)] pub sig: u32,
}

pub(crate) fn flat2(a: BlockPos, b: BlockPos) -> i64 { let (x, z) = ((a.x - b.x) as i64, (a.z - b.z) as i64); x * x + z * z }
pub(crate) fn has_words(said: &str, any: &[String]) -> bool { let s = said.to_lowercase(); any.iter().any(|w| s.contains(w.as_str())) }
/// Whole sentences of a text, up to `max` characters.
pub(crate) fn opening(t: &str, max: usize) -> String {
    let mut out = String::new();
    for s in sentences(t) { if !out.is_empty() && out.chars().count() + s.chars().count() + 1 > max { break; }
    if !out.is_empty() { out.push(' '); } out.push_str(s); }
    text::clean(&out, max)
}
fn sentences(t: &str) -> Vec<&str> {
    let b = t.as_bytes(); let mut v = Vec::new(); let mut a = 0;
    for i in 0..b.len() { if b[i] == b' ' && i > a && (matches!(b[i - 1], b'.' | b'?' | b'!') || (b[i - 1] == b'\'' && i > 1 && matches!(b[i - 2], b'.' | b'?' | b'!'))) { v.push(t[a..i].trim()); a = i + 1; } }
    if a < t.len() { v.push(t[a..].trim()); } v
}
/// A full name the first time, the first name after that, the way people talk.
pub(crate) fn once(t: String, name: &str) -> String {
    let Some((first, _)) = name.split_once(' ') else { return t }; let Some(i) = t.find(name) else { return t }; let cut = i + name.len();
    if first.len() < 2 || !t[cut..].contains(name) { return t; } format!("{}{}", &t[..cut], t[cut..].replace(name, first))
}
/// "north-west of here, ten minutes on foot".
pub(crate) fn bearing(from: BlockPos, to: BlockPos) -> String {
    let (dx, dz) = ((to.x - from.x) as i64, (to.z - from.z) as i64); let (ax, az) = (dx.abs(), dz.abs());
    let ns = if dz < 0 { "north" } else { "south" }; let ew = if dx < 0 { "west" } else { "east" };
    let dir = if ax * 5 < az * 2 { ns.to_string() } else if az * 5 < ax * 2 { ew.to_string() } else { format!("{ns}-{ew}") };
    let m = ((dx * dx + dz * dz) as f64).sqrt() as i64;
    let far = match m { 0..=60 => return "close by".into(), 61..=200 => "a minute", 201..=420 => "a couple of minutes", 421..=900 => "a few minutes", 901..=1600 => "five minutes or more", _ => "ten minutes or more" };
    format!("{dir} of here, {far} on foot")
}
fn bump<T: Copy + std::ops::Add<Output = T>>(v: &mut Vec<(Sym, T)>, k: Sym, n: T) { match v.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 = x.1 + n, None => if v.len() < 512 { v.push((k, n)) } } }
/// What the endings call a place of the valley, in the valley as built: (x, feet y at sea level 96, z).
fn valley_place(k: &str) -> Option<(i32, i32, i32)> {
    Some(match k { "knoll" => (0, 109, 0), "stones" => (70, 129, -110), "oak" => (-9, 101, -71), "chair_venn" => (-18, 101, -93), "chair_tull" => (-18, 101, -79), "chair_karsh" => (-18, 101, -67), "chair_quill" => (-32, 101, -85), "chair_orrel" => (18, 101, -99), "chair_hesk" => (18, 101, -87), "chair_ilka" => (18, 101, -75), "chair_dell" => (-32, 101, -65), "chair_fennick" => (-15, 101, -106), _ => return None })
}

impl Story {
    pub fn new(_s: &WorldSettings) -> Self { Story::default() }
    /// Places of this world (`Generator::story_places`). Call after a start or a load.
    pub fn set_places(&mut self, p: Vec<(Sym, BlockPos)>) { self.places = p; self.placed = true; self.sig += 1; }
    pub fn placed(&self) -> bool { self.placed }
    pub fn has_places(&self) -> bool { !self.places.is_empty() }
    pub fn place(&self, k: Sym) -> Option<BlockPos> { self.places.iter().find(|p| p.0 == k).map(|p| p.1) }
    /// The name of someone the authored list does not know.
    pub fn set_name(&mut self, key: Sym, name: &str) { if key.is_some() && self.names.len() < 256 && !self.names.iter().any(|n| n.0 == key) { self.names.push((key, text::clean(name, limits::NAME_LEN))); } }
    pub fn knows_name(&self, key: Sym) -> bool { crate::echo::graph::villager(key).is_some() || self.names.iter().any(|n| n.0 == key) }
    pub(crate) fn name_of(&self, key: Sym) -> String { crate::echo::graph::villager(key).map(|v| v.name.clone()).or_else(|| self.names.iter().find(|n| n.0 == key).map(|n| n.1.clone())).unwrap_or_else(|| "a neighbour".into()) }
    pub(crate) fn here(&self) -> BlockPos { self.at }
    pub fn has(&self, k: Sym) -> bool { self.cards.iter().any(|c| c.key == k) }
    pub(crate) fn knows(&self, k: Sym) -> bool { self.has(k) || self.pending.contains(&k) }
    pub fn leaves(&self) -> usize { let l = story_lib(); self.cards.iter().filter(|c| l.clue(c.key).is_some_and(|d| d.leaf.is_some())).count() }
    pub(crate) fn given(&self, k: Sym) -> u16 { self.gave.iter().find(|g| g.0 == k).map(|g| g.1).unwrap_or(0) }
    /// Leaves that can be had in this world at all: a small island may lack a place.
    fn leaves_needed(&self) -> usize { story_lib().leaves().filter(|c| self.place(c.key).is_some() || c.find.len() > 1).count() }
    /// After loading: drop what the shipped content no longer knows.
    pub fn sanitize(&mut self) {
        let l = story_lib(); let card = |k: &Sym| l.clue_ix.contains_key(k) || l.truth(*k).is_some();
        self.cards.retain(|c| card(&c.key)); self.cards.sort_by_key(|c| c.tick); self.cards.truncate(1024); let mut seen = Vec::new(); self.cards.retain(|c| { let new = !seen.contains(&c.key); if new { seen.push(c.key); } new });
        self.pending.retain(card); self.pending.truncate(64); self.links.retain(|(a, b)| l.thread(*a, *b).is_some()); self.links.truncate(1024); self.act = self.act.min(3);
        self.notes.truncate(32); for n in &mut self.notes { n.title = text::clean(&n.title, 80); n.text = text::clean(&n.text, limits::LORE_LEN); }
        self.talked.truncate(256); self.names.truncate(256); for n in &mut self.names { n.1 = text::clean(&n.1, limits::NAME_LEN); }
        self.blocks.truncate(128); self.later.truncate(16); if self.ending.is_some() && l.ending(self.ending).is_none() { self.ending = Sym::NONE; self.hearing = Hearing::default(); }
        let ok = |p: &BlockPos| p.x.unsigned_abs() < WORLD_LIMIT as u32 && p.z.unsigned_abs() < WORLD_LIMIT as u32 && (-64..=512).contains(&p.y);
        self.blocks.retain(|b| ok(&b.0)); self.later.retain(|b| ok(&b.1)); if !ok(&self.at) { self.at = BlockPos::default(); }
        if !ok(&self.hearing.at) { self.hearing = Hearing::default(); }
        self.pages.truncate(9); self.pages.retain(|p| ok(&p.at) && l.clue(p.leaf).is_some_and(|c| c.leaf.is_some()));
        self.errands.sanitize();
    }
    pub fn state_hash(&self) -> u64 { postcard::to_allocvec(self).map(|b| b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))).unwrap_or(0) }

    /// Once per tick, after the Director.
    pub fn step(&mut self, w: &dyn WorldRead, law: &crate::LawState, events: &[Event], ops: &mut Vec<Op>) {
        let tick = w.tick();
        for ev in events { self.observe(w, law, ev, ops); }
        if tick % 10 == 4 { self.look(w, ops); }
        if tick % 20 == 11 { self.count(w, ops); }
        if tick % 200 == 151 && !self.pages.is_empty() { self.mind_pages(w, ops); }
        if !self.pending.is_empty() && tick >= self.next_card { let k = self.pending.remove(0); self.reveal(w, k, ops); self.next_card = tick + CARD_GAP; }
        if !self.notes.is_empty() && tick >= self.next_note { let n = self.notes.remove(0); self.next_note = tick + 60 + n.text.chars().count() as u64 * 6 / 5; ops.push(Op::Toast { title: n.title, text: n.text, icon: sym!("page") }); }
        if let Some(i) = self.later.iter().position(|l| l.0 <= tick) { let (_, at, sound) = self.later.remove(i); ops.push(Op::Fx { at, fx: Sym::NONE, color: 0, sound }); }
        if tick % 20 == 17 { self.hearing_step(w, law, ops); self.lay_blocks(w, ops); }
        let mut e = std::mem::take(&mut self.errands); e.step(w, law, self, events, ops); self.errands = e;
    }

    // ---------- noticing ----------
    fn classic_ok(c: &ClueDef, w: &dyn WorldRead) -> bool { !c.classic || w.settings().classic_valley }
    /// Leaves come from their own boxes at any time; from beasts and people only once the player knows there are leaves to find.
    fn ripe(&self, c: &ClueDef, f: &Find) -> bool { c.leaf.is_none() || self.act >= 2 || matches!(f, Find::Box(_)) }
    pub(crate) fn grant(&mut self, k: Sym) { if story_lib().clue_ix.contains_key(&k) && !self.knows(k) { self.pending.push(k); } }
    fn found(&mut self, w: &dyn WorldRead, i: u16, by: EntityId, ops: &mut Vec<Op>) {
        let c = &story_lib().clues[i as usize]; if self.knows(c.key) || (c.leaf.is_some() && self.page(c.key).is_some()) { return; }
        // a Leaf is a thing: the card comes with the page, when it is in the pack
        if c.leaf.is_some() { let at = self.at; self.issue(c.key, at, w.tick()); ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: Thing::item(page_of(c.key)), count: 1 }); } else { self.pending.push(c.key); }
        if !c.says.is_empty() && !by.is_none() && by != EntityId::PLAYER { ops.push(Op::Speech { who: by, text: c.says.clone(), mood: Mood::Content, reply: true }); self.out.talk.push((by, c.says.clone())); }
    }
    fn observe(&mut self, w: &dyn WorldRead, law: &crate::LawState, ev: &Event, ops: &mut Vec<Op>) {
        use EventKind::*;
        let me = ev.actor == EntityId::PLAYER; let lib = story_lib(); let reg = w.registry(); let classic = w.settings().classic_valley;
        let who_of = |id: EntityId| w.entity(id).filter(|e| e.kind == Kinds::VILLAGER).map(|e| e.species).unwrap_or(Sym::NONE);
        let mut person = Sym::NONE; let mut by = EntityId::NONE;
        match &ev.kind {
            Said { to, words } if me => { self.ask_back(w, *to, words, ops); person = who_of(*to); by = *to; if person.is_some() && !self.talked.contains(to) && self.talked.len() < 256 { self.talked.push(*to); } }
            Gave { to, count, .. } if me => { person = who_of(*to); by = *to; if person.is_some() { bump(&mut self.gave, person, (*count).min(1000)); if let Gave { thing, .. } = &ev.kind { self.give_page(w, thing.key, *to, person, ops); } } }
            Hurt { who, .. } if me => { let k = who_of(*who); if k.is_some() { bump(&mut self.hits, k, 1); } return; }
            Killed { who, .. } if self.pages.iter().any(|p| matches!(p.place, Where::With(id, _) if id == *who)) => self.drop_from_the_dead(*who, ev.pos, ops),
            Killed { species, .. } if me => bump(&mut self.killed, *species, 1),
            Fed { species, .. } if me => bump(&mut self.fed, *species, 1),
            // Forty years late and a little flat.
            BellRung if me && classic && flat2(ev.pos, BlockPos::new(0, 0, -90)) < 40 * 40 => { let p = BlockPos::new(ev.pos.x + 24, ev.pos.y, ev.pos.z - 7); if self.later.len() < 4 { self.later.push((ev.tick + 50, p, sym!("bell"))); } }
            LawBorn { law: id, .. } => self.after_law(w, law, *id),
            _ => {}
        }
        if self.hearing.stage == Stage::Question { self.answer(w, ev, who_of(match &ev.kind { Said { to, .. } | Gave { to, .. } => *to, _ => EntityId::NONE }), ops); }
        let tagged = |k: Sym, t: Sym| reg.species(k).is_some_and(|d| d.tags.contains(&t));
        let near = |x: i32, z: i32, r: u8| classic && flat2(ev.pos, BlockPos::new(x, 0, z)) <= r as i64 * r as i64;
        for &i in &lib.by_event {
            let c = &lib.clues[i as usize];
            let again = self.knows(c.key); if (again && c.leaf.is_none()) || !Self::classic_ok(c, w) { continue; }
            let hit = c.find.iter().any(|f| self.ripe(c, f) && match (f, &ev.kind) {
                (Find::Landmark(k), Landmark { key }) => me && k == key,
                (Find::Box(k), Recorded { kind }) if again => me && kind.as_str().strip_prefix("opened.") == Some(k.as_str()),
                _ if again => false,
                (Find::Opened(k), Recorded { kind }) => me && kind.as_str().strip_prefix("opened.") == Some(k.as_str()),
                (Find::Ask { who, words }, Said { words: said, .. }) => me && person.is_some() && (who.is_none() || *who == person) && has_words(said, words),
                (Find::Break { tag, x, z, r }, BlockBroken { block }) => me && near(*x, *z, *r) && (tag.is_none() || tag == block || reg.block_by_key(*block).is_some_and(|d| d.tags.contains(tag))),
                (Find::Place { block, x, z, r }, BlockPlaced { block: b }) => me && near(*x, *z, *r) && (block.is_none() || block == b),
                (Find::Kill { species, tag, n }, Killed { species: s, .. }) => me && (species.is_none() || species == s) && (tag.is_none() || tagged(*s, *tag)) && self.killed.iter().filter(|k| (species.is_none() || *species == k.0) && (tag.is_none() || tagged(k.0, *tag))).map(|k| k.1).sum::<u32>() >= *n as u32,
                (Find::Tame { species, tag }, Tamed { species: s, .. }) => me && (species.is_none() || species == s) && (tag.is_none() || tagged(*s, *tag)),
                (Find::Feed { species, tag, n }, Fed { species: s, .. }) => me && (species.is_none() || species == s) && (tag.is_none() || tagged(*s, *tag)) && self.fed.iter().filter(|k| (species.is_none() || *species == k.0) && (tag.is_none() || tagged(k.0, *tag))).map(|k| k.1).sum::<u32>() >= *n as u32,
                (Find::Bell, BellRung) | (Find::Slept, Slept) => me, (Find::Died, PlayerDied { .. }) => true, (Find::DiedOf(k), PlayerDied { kind }) => k == kind,
                (Find::LawBorn, LawBorn { key, .. }) => !key.as_str().starts_with("story."),
                (Find::Reverted, LawChanged { status: LawStatus::Reverted, .. }) | (Find::Locked, LawChanged { status: LawStatus::Locked, .. }) => me,
                (Find::Undid(k), LawChanged { law: id, status: LawStatus::Reverted }) => me && law.law(*id).is_some_and(|l| l.key == *k),
                (Find::WroteLaw, LawBorn { law: id, .. }) => law.law(*id).is_some_and(|l| l.cause.kind == CauseKind::Words && l.cause.actor_id == EntityId::PLAYER),
                (Find::Craft(k), Crafted { thing, .. }) => me && thing.key == *k, _ => false,
            });
            if !hit { continue; }
            if again { let bit = 1 << c.leaf.as_ref().map(|l| l.n).unwrap_or(0); if self.twice & bit != 0 { continue; } self.twice |= bit; let l = self.voice("leaf_again", w.seed()); self.say(&c.title, &l); } else { self.found(w, i, by, ops); }
        }
    }
    /// Where the player stands, and with whom.
    fn look(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; if p.hp_pct == 0 { return; }
        let at = BlockPos::from_vec(p.pos); let lib = story_lib(); let t = w.time_of_day();
        if flat2(at, self.at) >= 64 * 64 { self.at = at; self.sig += 1; }
        if !w.settings().classic_valley { return; }
        let dy = w.settings().sea_level as i32 - 96;
        if at.x.abs().max(at.z.abs()) > 400 { return; }
        for &i in &lib.spots {
            let c = &lib.clues[i as usize]; if self.knows(c.key) { continue; }
            let here = c.find.iter().any(|f| self.ripe(c, f) && matches!(f, Find::At { x, z, y, r, hours } if flat2(at, BlockPos::new(*x, 0, *z)) <= *r as i64 * *r as i64 && match y { Some(y) => (at.y - *y - dy).abs() <= 2, None => at.y >= 97 + dy } && in_hours(*hours, t)));
            if here { self.found(w, i, EntityId::NONE, ops); }
        }
        // who stands near, once for all cards and deniers
        self.scratch.clear(); let mut near = std::mem::take(&mut self.scratch); w.near(p.pos, 9.0, 16, &mut near);
        for e in near.iter().filter(|e| e.kind == Kinds::VILLAGER) {
            for &i in &lib.with {
                let c = &lib.clues[i as usize]; if self.knows(c.key) { continue; }
                if c.find.iter().any(|f| self.ripe(c, f) && matches!(f, Find::With { who, r, hours } if *who == e.species && e.pos.distance(p.pos) <= *r as f32 && in_hours(*hours, t))) { self.found(w, i, EntityId::NONE, ops); }
            }
            // A page the player holds, and somebody who says it was never so.
            if e.goal == GoalKind::Sleep || w.tick() < self.next_note { continue; }
            if let Some(l) = lib.leaves().find_map(|c| c.leaf.as_ref().filter(|l| l.denier == e.species && self.denied & (1 << l.n) == 0 && self.has(c.key) && self.page(c.key).is_some_and(|p| p.place == Where::Pack))) {
                self.denied |= 1 << l.n; self.next_note = w.tick() + 200;
                ops.push(Op::Speech { who: e.id, text: l.denial.clone(), mood: Mood::Content, reply: true }); self.out.talk.push((e.id, l.denial.clone()));
                ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Rumor, title: format!("{} never heard of it", self.name_of(l.denier)), text: format!("You had the page that says '{}' in your pack. {} said: '{}'", l.law, self.name_of(l.denier), l.denial), cause: self.cause("You carried a torn page past somebody who was there.", at), weight: 25, ..Default::default() })));
            }
        }
        self.scratch = near;
    }
    fn count(&mut self, w: &dyn WorldRead, ops: &mut Vec<Op>) {
        let lib = story_lib(); let minutes = (w.tick() / 1200) as u32;
        for &i in &lib.by_count {
            let c = &lib.clues[i as usize]; if self.knows(c.key) || !Self::classic_ok(c, w) { continue; }
            if c.find.iter().any(|f| self.ripe(c, f) && match f { Find::Talked(n) => self.talked.len() >= *n as usize, Find::Give { to, n } => self.given(*to) >= *n, Find::Clues(n) => self.cards.len() >= *n as usize, Find::Links(n) => self.links.len() >= *n as usize, Find::Leaves(n) => self.leaves() >= *n as usize, Find::Minutes(n) => minutes >= *n, _ => false }) { self.found(w, i, EntityId::NONE, ops); }
        }
        self.truths(); let leaves = self.leaves(); let n = self.cards.len();
        let want = if leaves >= self.leaves_needed().max(1) && self.has_places() { 3 } else if leaves > 0 || (minutes >= 60 && ((n >= 6 && self.links.len() >= 2) || n >= 14)) { 2 } else if n >= 2 && minutes >= 5 { 1 } else { 0 };
        if want > self.act { self.act += 1; self.sig += 1; self.next_card = self.next_card.max(w.tick() + 300); if let Some(a) = lib.act(self.act) { self.brief(&a.title, &a.text); self.out.titles.push((a.title.clone(), if a.quest == a.title { "Torn out, and still out there.".into() } else { a.quest.clone() }, sym!("act"))); ops.push(Op::Record(Box::new(HistoryEntry { tick: w.tick(), kind: EntryKind::Discovery, title: a.title.clone(), text: a.text.clone(), cause: self.cause("You kept looking at what was wrong.", self.at), weight: 80, ..Default::default() }))); } }
    }

    // ---------- telling ----------
    pub(crate) fn cause(&self, line: &str, at: BlockPos) -> Cause { Cause { kind: CauseKind::Deed, actor: "you".into(), actor_id: EntityId::PLAYER, line: line.into(), at, ..Default::default() } }
    /// The chronicler speaks: a text too long for one note becomes several, one after another.
    pub(crate) fn say(&mut self, title: &str, text: &str) {
        let mut cur = String::new();
        for s in sentences(text) { if !cur.is_empty() && cur.chars().count() + s.chars().count() + 1 > 215 { let t = std::mem::take(&mut cur); self.note(title, &t); }
        if !cur.is_empty() { cur.push(' '); } cur.push_str(s); }
        if !cur.is_empty() { self.note(title, &cur); }
        if self.notes.len() > 32 { self.notes.drain(..self.notes.len() - 32); }
    }
    fn note(&mut self, title: &str, t: &str) { self.notes.push(Note { title: text::clean(title, 80), text: text::clean(t, limits::LORE_LEN) }); }
    /// Only how it begins: the whole of it is in the book.
    fn brief(&mut self, title: &str, text: &str) { self.note(title, &opening(text, 235)); }
    pub(crate) fn voice(&mut self, pool: &str, seed: u64) -> String {
        let k = Sym::new(pool); let n = match self.turns.iter_mut().find(|t| t.0 == k) { Some(t) => { t.1 += 1; t.1 - 1 } None => { self.turns.push((k, 1)); 0 } };
        story_lib().line(pool, seed, n).to_string()
    }
    fn reveal(&mut self, w: &dyn WorldRead, k: Sym, ops: &mut Vec<Op>) {
        if self.has(k) { return; } let lib = story_lib(); let tick = w.tick();
        self.cards.push(Card { key: k, tick }); self.sig += 1;
        let at = w.entity(EntityId::PLAYER).map(|p| BlockPos::from_vec(p.pos)).unwrap_or(self.at);
        if let Some(t) = lib.truth(k) {
            self.brief(&t.title, &t.text); self.out.titles.push((t.title.clone(), "Worked out.".into(), sym!("truth")));
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Discovery, title: t.title.clone(), text: t.text.clone(), cause: self.cause("You tied the threads that say so.", at), weight: 75, ..Default::default() }))); return;
        }
        let Some(c) = lib.clue(k) else { return }; let text = if !w.settings().classic_valley && !c.wild.is_empty() { &c.wild } else { &c.text };
        ops.push(Op::Fx { at: at.up(), fx: Sym::NONE, color: 0, sound: sym!("page") });
        if let Some(l) = &c.leaf {
            self.brief(&c.title, text); self.out.titles.push((c.title.clone(), l.law.clone(), sym!("leaf")));
            ops.push(Op::Record(Box::new(HistoryEntry { tick, kind: EntryKind::Discovery, title: c.title.clone(), text: text.clone(), cause: self.cause("You found a page torn out of this book.", at), weight: 80, ..Default::default() })));
            if let Some(g) = l.gift { ops.push(Op::Emit(Box::new(Event { tick, pos: at, actor: EntityId::PLAYER, kind: EventKind::Recorded { kind: Sym::new(&format!("gift.raise.{}", g.label().to_lowercase())) } }))); self.say(g.label(), &format!("The page taught you something on its way into your pack. Look under {}.", g.label())); }
        } else { self.note(&c.title, &opening(text, 215)); }
        if k == sym!("noon_oak") {
            // The law nobody wrote. It does next to nothing, and undoing it does nothing at all.
            let l = Law { key: sym!("story.noon_oak"), name: "No Shadow at Noon".into(), text: "For as long as it takes to say a name, the Founder's Oak throws no shadow. Nobody is entered as the cause.".into(), icon: sym!("elder_sapling"), tags: vec![sym!("story"), sym!("aspect:story_oak")], mods: vec![PropMod { sel: Sel::tagged(Kinds::BLOCK, sym!("leaf")), prop: Prop::Opaque, op: Math::Sub, v: 4 }], scope: LawScope::Sphere { center: BlockPos::new(-9, 108 + w.settings().sea_level as i32 - 96, -71), r: 10 }, strength: 60, cause: Cause { kind: CauseKind::Origin, actor: "nobody".into(), line: "Nobody did anything. I looked twice.".into(), at, ..Default::default() }, ..Default::default() };
            ops.push(Op::ProposeLaw(Box::new(l)));
        }
    }

    // ---------- the player's own hand ----------
    /// Tie two cards. True when the thread holds.
    pub fn link(&mut self, a: Sym, b: Sym, seed: u64) -> bool {
        let lib = story_lib(); if a == b || !self.has(a) || !self.has(b) { return false; }
        if self.linked(a, b) { let l = self.voice("same_link", seed); self.say("Tied already", &l); return true; }
        let Some(t) = lib.thread(a, b) else {
            self.misses += 1; let mut l = self.voice("wrong_link", seed);
            // three misses running and the chronicler relents: one card of a pair that is really on the page
            if self.misses >= 3 { self.misses = 0; if let Some(t) = lib.threads.iter().find(|t| self.has(t.a) && self.has(t.b) && !self.linked(t.a, t.b)) { l = format!("{l} Try '{}'. It has a friend on this page.", self.title(t.a)); } else { l = format!("{l} Nothing else on this page wants tying yet. Go and find more."); } }
            self.say("It will not hold", &l); return false;
        };
        self.misses = 0; self.links.push((t.a, t.b)); self.sig += 1; self.note("The thread holds", &opening(&t.line, 235));
        self.truths(); true
    }
    /// What the tied threads add up to. The last truths wait until enough of the Leaves have been read to bear them.
    fn truths(&mut self) {
        let leaves = self.leaves(); let mut wait = false;
        for t in &story_lib().truths { if self.knows(t.key) || t.needs.iter().filter(|(a, b)| self.linked(*a, *b)).count() < t.min as usize { continue; }
        if leaves >= t.leaves as usize { self.pending.push(t.key); } else { wait = true; } }
        if wait && !self.held { self.held = true; self.say("Not yet", "There is something under those threads, and I can see its shape. I would sooner you read more of the Nine before I say it. That is not coyness. It is about somebody you know."); }
    }
    fn linked(&self, a: Sym, b: Sym) -> bool { self.links.iter().any(|l| *l == (a, b) || *l == (b, a)) }
    fn title(&self, k: Sym) -> &'static str { let l = story_lib(); l.clue(k).map(|c| c.title.as_str()).or_else(|| l.truth(k).map(|t| t.title.as_str())).unwrap_or("") }
    pub fn pin(&mut self, k: Sym) { self.errands.pin(k); self.sig += 1; }
    pub fn drop_errand(&mut self, k: Sym, tick: u64, seed: u64) { if self.errands.let_go(k, tick) { let l = self.voice("errand_dropped", seed); self.say("Let go", &l); self.sig += 1; } }

    // ---------- the book ----------
    /// The Loose Threads page: cards in the order found, then one line for each thread that holds.
    pub fn clues(&self, w: &WorldSettings) -> Vec<ClueView> {
        let lib = story_lib(); let mut v = Vec::with_capacity(self.cards.len() + self.links.len());
        for c in &self.cards {
            let links = self.links.iter().filter_map(|l| if l.0 == c.key { Some(l.1) } else if l.1 == c.key { Some(l.0) } else { None }).collect();
            if let Some(d) = lib.clue(c.key) { v.push(ClueView { key: d.key, title: d.title.clone(), text: if !w.classic_valley && !d.wild.is_empty() { d.wild.clone() } else { d.text.clone() }, sketch: if d.sketch.is_some() { d.sketch } else { d.key }, links }); }
            else if let Some(t) = lib.truth(c.key) { v.push(ClueView { key: t.key, title: t.title.clone(), text: t.text.clone(), sketch: t.sketch, links }); }
        }
        for (a, b) in &self.links { if let Some(t) = lib.thread(*a, *b) { let k = format!("line.{a}.{b}"); v.push(ClueView { key: Sym::new(&k.chars().take(48).collect::<String>()), title: String::new(), text: t.line.clone(), sketch: Sym::NONE, links: vec![*a, *b] }); } }
        v
    }
    /// The Errands ribbon: what is pinned, the act, what is open, and the last few that ended.
    pub fn quests(&self) -> Vec<QuestView> {
        let mut v = self.errands.views(self); if let Some(q) = self.act_view() { v.insert(0, q); }
        v.sort_by_key(|q| (q.done, !q.pinned)); v
    }
    fn act_view(&self) -> Option<QuestView> {
        let lib = story_lib(); if self.act == 0 { return None; }
        let key = [sym!("act_one"), sym!("act_two"), sym!("act_three")][self.act as usize - 1]; let a = lib.act(self.act)?;
        let nearest = |leaf: bool| self.places.iter().filter(|p| if leaf { p.0.as_str().starts_with("leaf_") } else { p.0.as_str().starts_with("clue_") } && !self.knows(p.0)).min_by_key(|p| (flat2(p.1, self.at), p.0));
        let mut q = QuestView { key, title: a.quest.clone(), text: String::new(), story: true, pinned: self.errands.pinned == key, ..Default::default() };
        match self.act {
            1 => {
                q.steps = a.steps.iter().filter(|(_, ks)| self.has_any(ks) || ks.iter().any(|k| lib.clue(*k).is_some())).map(|(s, ks)| (s.clone(), self.has_any(ks))).collect();
                q.text = opening(&a.text, 150);
                if self.links.is_empty() && self.cards.len() >= 3 { q.text += " Two of the cards on the Loose Threads page may belong together. Tie them."; }
                else if let Some(p) = nearest(false) { q.text += &format!(" If I had legs I would look at something that stands {}.", bearing(self.at, p.1)); }
            }
            2 => {
                let mut open: Vec<&ClueDef> = lib.leaves().filter(|c| !self.has(c.key)).collect(); open.sort_by_key(|c| c.leaf.as_ref().map(|l| l.n));
                let got = self.leaves(); let near = nearest(true);
                if let Some(c) = near.and_then(|p| lib.clue(p.0)).or(open.first().copied()) && let Some(l) = &c.leaf { q.text = l.riddle.clone(); if let Some(p) = near { q.text += &format!(" That one is the nearest: {}.", bearing(self.at, p.1)); } }
                if got > 0 { q.steps.push((format!("{got} of nine found."), true)); } for s in self.strays().into_iter().take(2) { q.steps.push((s, false)); }
                for c in open.iter().take(if got > 0 { 5 } else { 6 }) { if let Some(l) = &c.leaf { q.steps.push((sentences(&l.riddle).first().map(|s| s.to_string()).unwrap_or_default(), false)); } }
            }
            _ if self.ending.is_some() => { let e = lib.ending(self.ending)?; q.title = e.title.clone(); q.text = opening(&e.text.replace("{who}", &self.name_of(self.hearing.loved)), 300); q.steps = vec![(e.how.clone(), true)]; q.done = true; }
            _ => {
                q.text = opening(&a.text, 150);
                if self.hearing.stage == Stage::Question { q.steps = lib.endings.iter().map(|e| (e.how.clone(), false)).collect(); }
                else { q.steps = vec![("Take the nine leaves back to the book they were torn from.".into(), false), (format!("{} of nine in your pack.", self.in_pack()), self.in_pack() == 9)]; q.steps.extend(self.strays().into_iter().map(|s| (s, false))); if let Some(p) = self.place(sym!("the_struck_page")) { q.text += &format!(" The book lies open {}.", bearing(self.at, p)); q.at = Some(p); } }
            }
        }
        Some(q)
    }
    fn has_any(&self, ks: &[Sym]) -> bool { ks.iter().any(|k| self.has(*k)) }
}
