//! Errands: authored ones (content/quests/wrenfold.ron) and ones that grow out of what is true right now
//! (content/quests/gen.ron). Nothing is accepted or handed in: an errand opens when somebody says it, and ends when the facts
//! of the world say so. Every one has at least two ways out and a way to go wrong. Notes: docs/build/story.md.
#[path = "quests_defs.rs"] pub mod defs;

use crate::story::{flat2, has_words, opening, Story};
use defs::*;
use defs::Who;
use serde::{Deserialize, Serialize};
use ws_types::*;

const OPEN_MAX: usize = 5;
/// Ticks between two people asking for something, and between two errands the world makes up.
const ASK_GAP: u64 = 4800; const GEN_GAP: u64 = 14_400; const FIRST: u64 = 4800; const GEN_FIRST: u64 = 12_000;
const DAILY: u8 = 3;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Open {
    /// What the book calls it; a generated errand gets a number behind its template's key.
    pub id: Sym, pub def: Sym, pub start: u64, pub giver: EntityId, pub who: Sym, pub name: String,
    /// What a generated errand is about, and the words for it.
    pub bound: Thing, pub what: String, pub place: String, pub at: BlockPos,
    prog: Vec<Vec<u16>>, fail: Vec<u16>, seen: Vec<EntityId>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Closed { pub id: Sym, pub def: Sym, /** 255 = it went wrong, 254 = let go */ pub way: u8, pub who: Sym, pub tick: u64, pub title: String, pub text: String }
/// Something true of the world that somebody might ask about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Hook { src: Src, bound: Thing, who: EntityId, what: String, at: BlockPos, tick: u64 }

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Errands {
    pub open: Vec<Open>, pub closed: Vec<Closed>, pub pinned: Sym, flags: Vec<Sym>, regard: Vec<(Sym, i16)>, kind: Vec<(Sym, u16)>, harmed: Vec<Sym>,
    killed: Vec<(Sym, u32)>, deaths: u16, laws: u16, visited: Vec<Sym>, ended: Vec<Sym>,
    next_ask: u64, next_gen: u64, day: u64, today: u8, serial: u32, hooks: Vec<Hook>, cool: Vec<(Sym, u64)>, page: u32, hitter: (Sym, u64), believed: Vec<Sym>,
    #[serde(skip)] scratch: Vec<EntityInfo>,
}

fn upd<T: Copy>(v: &mut Vec<(Sym, T)>, k: Sym, zero: T, f: impl FnOnce(T) -> T) { match v.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 = f(x.1), None => if v.len() < 256 { v.push((k, f(zero))) } } }
fn is(what: &What, t: Sym, bound: Thing, reg: &Registry, kinds: &[ThingKind]) -> bool {
    match what { What::Any => true, What::Key(k) => *k == t, What::Bound => bound.key == t, What::Tag(g) => kinds.iter().any(|k| reg.tags(Thing { kind: *k, key: t }).contains(g)) }
}
const STUFF: &[ThingKind] = &[ThingKind::Item, ThingKind::Block]; const LIFE: &[ThingKind] = &[ThingKind::Creature];
fn need(g: &Goal) -> u16 { match g { Goal::Give { n, .. } | Goal::Kill { n, .. } | Goal::Feed { n, .. } | Goal::Say { n, .. } | Goal::Break { n, .. } | Goal::Place { n, .. } | Goal::Craft { n, .. } | Goal::Harvest { n, .. } | Goal::Plant { n, .. } | Goal::Trade { n, .. } => (*n).max(1), _ => 1 } }

impl Errands {
    pub fn sanitize(&mut self) {
        let l = quest_lib(); self.open.retain(|o| l.def(o.def).is_some_and(|d| d.ways.len() == o.prog.len() && d.ways.iter().zip(&o.prog).all(|(w, p)| w.goals.len() == p.len()) && d.fail.on.len() == o.fail.len())); self.open.truncate(OPEN_MAX * 2);
        for o in &mut self.open { o.name = text::clean(&o.name, limits::NAME_LEN); o.what = text::clean(&o.what, limits::NAME_LEN); o.place = text::clean(&o.place, limits::NAME_LEN); o.seen.truncate(32); }
        self.closed.truncate(1024); for c in &mut self.closed { c.title = text::clean(&c.title, 80); c.text = text::clean(&c.text, limits::LORE_LEN * 2); } self.hooks.truncate(16); self.flags.truncate(256); self.visited.truncate(1024); self.ended.truncate(1024);
    }
    pub fn done_for(&self, who: Sym) -> u16 { self.closed.iter().filter(|c| c.who == who && c.way < 254).count() as u16 }
    pub fn regard(&self, who: Sym) -> i16 { self.regard.iter().find(|r| r.0 == who).map(|r| r.1).unwrap_or(0) }
    pub fn pin(&mut self, k: Sym) { self.pinned = if self.pinned == k { Sym::NONE } else { k }; }
    pub fn let_go(&mut self, k: Sym, tick: u64) -> bool {
        let Some(i) = self.open.iter().position(|o| o.id == k) else { return false }; let o = self.open.remove(i);
        let title = quest_lib().def(o.def).map(|d| d.title.clone()).unwrap_or_default(); self.ended.push(o.def); self.closed.push(Closed { id: o.id, def: o.def, way: 254, who: o.who, tick, title, text: String::new() }); if self.pinned == k { self.pinned = Sym::NONE; } true
    }

    pub(crate) fn step(&mut self, w: &dyn WorldRead, law: &crate::LawState, st: &mut Story, events: &[Event], ops: &mut Vec<Op>) {
        let tick = w.tick();
        for (i, ev) in events.iter().enumerate() {
            self.observe(w, law, ev);
            // what a trade puts in their hands is not a present
            let traded = matches!(&ev.kind, EventKind::Gave { to, .. } if events[i + 1..].iter().take(2).any(|e| matches!(&e.kind, EventKind::Traded { with, .. } if with == to)));
            if !self.open.is_empty() { self.progress(w, st, Some((ev, traded)), ops); }
        }
        if tick % 20 == 3 && !self.open.is_empty() { self.progress(w, st, None, ops); }
        if tick % 200 == 63 { self.notice(w, law); }
        if tick % 40 == 23 && tick >= FIRST { self.offer(w, st, ops); }
    }

    // ---------- what has happened so far ----------
    fn observe(&mut self, w: &dyn WorldRead, law: &crate::LawState, ev: &Event) {
        use EventKind::*;
        let me = ev.actor == EntityId::PLAYER; let person = |id: EntityId| w.entity(id).filter(|e| e.kind == Kinds::VILLAGER).map(|e| e.species).unwrap_or(Sym::NONE);
        match &ev.kind {
            Gave { to, .. } | Traded { with: to, .. } if me => { let k = person(*to); if k.is_some() { upd(&mut self.kind, k, 0, |n| n.saturating_add(1)); } }
            Hurt { who, .. } if me && *who != EntityId::PLAYER => { let k = person(*who); if k.is_some() { if !self.harmed.contains(&k) { self.harmed.push(k); } self.hook(Src::Struck, Thing::default(), *who, String::new(), ev); } }
            Hurt { who, .. } if *who == EntityId::PLAYER && !ev.actor.is_none() => if let Some(e) = w.entity(ev.actor).filter(|e| e.kind == Kinds::CREATURE) { self.hitter = (e.species, ev.tick); },
            Stole { from, .. } if me => self.hook(Src::Robbed, Thing::default(), *from, String::new(), ev),
            Killed { species, .. } if me => { upd(&mut self.killed, *species, 0, |n| n + 1); let n = self.killed.iter().find(|k| k.0 == *species).map(|k| k.1).unwrap_or(0); if n == 15 || n == 60 { self.hook(Src::Wronged, Thing::creature(*species), EntityId::NONE, String::new(), ev); } }
            PlayerDied { .. } => { self.deaths = self.deaths.saturating_add(1); if self.hitter.0.is_some() && ev.tick.saturating_sub(self.hitter.1) < 60 { self.hook(Src::Nemesis, Thing::creature(self.hitter.0), EntityId::NONE, String::new(), ev); } else { self.hook(Src::Death, Thing::default(), EntityId::NONE, String::new(), ev); } }
            VillagerMood { who, mood } => match mood { Mood::Sorrow => self.hook(Src::Grieving, Thing::default(), *who, String::new(), ev), Mood::Fear => self.hook(Src::Afraid, Thing::default(), *who, String::new(), ev), _ => {} },
            Landmark { key } if me => if !self.visited.contains(key) && self.visited.len() < 1024 { self.visited.push(*key); },
            LawBorn { law: id, .. } => { self.laws += 1; if let Some(l) = law.law(*id).filter(|l| (l.cause.actor == "you" || l.cause.actor_id == EntityId::PLAYER) && !l.tags.iter().any(|t| matches!(t.as_str(), "story" | "echo" | "temp"))) { self.hook(Src::Law, l.cause.thing.unwrap_or_default(), EntityId::NONE, l.name.clone(), ev); } }
            ConvictionSpread { topic, text, holders, of } if *holders >= 4 && *holders as u16 * 2 >= *of as u16 && !self.believed.contains(topic) => { if self.believed.len() < 128 { self.believed.push(*topic); } let k = topic.as_str().split_once(':').map(|t| Sym::try_new(t.1).unwrap_or_default()).unwrap_or_default(); let reg = w.registry(); let t = [Thing::creature(k), Thing::block(k), Thing::item(k)].into_iter().find(|t| reg.exists(*t)).unwrap_or_default(); self.hook(Src::Belief, t, EntityId::NONE, text.trim_end_matches('.').to_string(), ev); }
            _ => {}
        }
    }
    fn hook(&mut self, src: Src, bound: Thing, who: EntityId, what: String, ev: &Event) {
        if self.hooks.iter().any(|h| h.src == src && h.who == who && h.bound == bound) { return; }
        if self.hooks.len() >= 16 { self.hooks.remove(0); }
        self.hooks.push(Hook { src, bound, who, what: text::clean(&what, limits::NAME_LEN), at: ev.pos, tick: ev.tick });
    }
    /// A slower look: hurt and frightened neighbours, and what the Director has written since.
    fn notice(&mut self, w: &dyn WorldRead, law: &crate::LawState) {
        let tick = w.tick(); self.hooks.retain(|h| tick.saturating_sub(h.tick) < 24_000);
        if let Some(p) = w.entity(EntityId::PLAYER) {
            let mut near = std::mem::take(&mut self.scratch); near.clear(); w.near(p.pos, 40.0, 40, &mut near);
            for e in near.iter().filter(|e| e.kind == Kinds::VILLAGER) { let ev = Event { tick, pos: BlockPos::from_vec(e.pos), actor: EntityId::NONE, kind: EventKind::Respawned }; if e.hp_pct < 70 { self.hook(Src::Wounded, Thing::default(), e.id, String::new(), &ev); } else if e.goal == GoalKind::Flee { self.hook(Src::Afraid, Thing::default(), e.id, String::new(), &ev); } }
            self.scratch = near;
        }
        for h in law.history.iter().filter(|h| h.id.0 > self.page && h.cause.kind == CauseKind::Director || (h.id.0 > self.page && matches!(h.kind, EntryKind::Omen | EntryKind::Disaster | EntryKind::Miracle | EntryKind::Birth | EntryKind::Feud))).take(16).cloned().collect::<Vec<_>>() {
            let src = match h.kind { EntryKind::Omen => Src::Omen, EntryKind::Disaster => Src::Disaster, EntryKind::Miracle => Src::Miracle, EntryKind::Birth => Src::NewKind, EntryKind::Feud => Src::Feud, _ => continue };
            if h.tick + 6000 < tick { continue; } // old news
            let bound = h.cause.thing.unwrap_or_default(); if src == Src::NewKind && bound.kind != ThingKind::Creature { continue; }
            let ev = Event { tick, pos: h.cause.at, actor: EntityId::NONE, kind: EventKind::Respawned }; self.hook(src, bound, EntityId::NONE, h.title.clone(), &ev);
        }
        self.page = law.history.last().map(|h| h.id.0).unwrap_or(0).max(self.page);
    }

    // ---------- asking ----------
    fn ok(&self, w: &dyn WorldRead, st: &Story, d: &ErrandDef, n: &Need) -> bool {
        let classic = w.settings().classic_valley;
        match n {
            Need::Classic => classic, Need::Wild => !classic, Need::Act(a) => st.act >= *a, Need::Minutes(m) => w.tick() / 1200 >= *m as u64, Need::Clue(k) => st.has(*k), Need::NoClue(k) => !st.knows(*k),
            Need::Done(k) => self.closed.iter().any(|c| c.def == *k && c.way < 254), Need::Failed(k) => self.closed.iter().any(|c| c.def == *k && c.way == 255), Need::Ended(k) => self.ended.contains(k), Need::Flag(k) => self.flags.contains(k), Need::NoFlag(k) => !self.flags.contains(k),
            Need::Hours(a, b) => crate::story::defs::in_hours(Some((*a, *b)), w.time_of_day()), Need::Kind(n) => self.kind.iter().any(|k| k.0 == d.from && k.1 >= *n), Need::Harmed => self.harmed.contains(&d.from), Need::Unharmed => !self.harmed.contains(&d.from),
            Need::Laws(n) => self.laws >= *n as u16, Need::Deaths(n) => self.deaths >= *n as u16, Need::Leaves(n) => st.leaves() >= *n as usize, Need::Killed(what, n) => self.killed.iter().filter(|k| is(what, k.0, Thing::default(), w.registry(), LIFE)).map(|k| k.1).sum::<u32>() >= *n as u32,
            Need::Visited(k) => self.visited.contains(k), Need::Weather(x) => w.weather() == *x, Need::Ending(k) => st.ending == *k, Need::NoEnding => st.ending.is_none(),
        }
    }
    fn fresh(&self, d: &ErrandDef, tick: u64) -> bool { !self.open.iter().any(|o| o.def == d.key) && if d.again == 0 { !self.ended.contains(&d.key) } else { !self.cool.iter().any(|c| c.0 == d.key && c.1 > tick) } }
    fn offer(&mut self, w: &dyn WorldRead, st: &mut Story, ops: &mut Vec<Op>) {
        let tick = w.tick(); let day = tick / w.settings().ticks_per_day().max(1); if day != self.day { self.day = day; self.today = 0; }
        if self.open.len() >= OPEN_MAX { return; }
        let Some(p) = w.entity(EntityId::PLAYER) else { return }; if p.hp_pct == 0 || p.hp_pct < 30 { return; } let at = BlockPos::from_vec(p.pos);
        let mut near = std::mem::take(&mut self.scratch); near.clear(); w.near(p.pos, 14.0, 24, &mut near);
        near.retain(|e| e.kind == Kinds::VILLAGER && !matches!(e.goal, GoalKind::Sleep | GoalKind::Flee | GoalKind::Attack));
        let lib = quest_lib(); let classic = w.settings().classic_valley; let asking = tick >= self.next_ask && self.today < DAILY;
        let mut best: Option<(u32, &ErrandDef, EntityInfo)> = None;
        for d in &lib.errands {
            if !self.fresh(d, tick) || !d.when.iter().all(|n| self.ok(w, st, d, n)) { continue; }
            let giver = match d.how {
                // a thing come upon is there whether or not anybody asked today
                How::Found => { let here = d.spot.is_some_and(|(x, z, r)| classic && flat2(at, BlockPos::new(x, 0, z)) <= r as i64 * r as i64) || (d.place.is_some() && self.visited.contains(&d.place) && w.tick() > FIRST); if !here || tick + ASK_GAP < self.next_ask + 1200 { continue; } EntityInfo { id: EntityId::NONE, species: Sym::NONE, ..p } }
                How::Caused => continue,
                How::Given => { if !asking || self.open.iter().any(|o| o.who == d.from) { continue; } let Some(e) = near.iter().find(|e| e.species == d.from && e.pos.distance(p.pos) <= 7.0) else { continue }; *e }
                How::Overheard => { if !asking || !near.iter().any(|e| e.species == d.with) { continue; } let Some(e) = near.iter().find(|e| e.species == d.from) else { continue }; *e }
            };
            // the errand that asks for the most particular circumstances goes first; the rest in an order of this world's own
            let score = d.when.len() as u32 * 100 + (rng::hash2(w.seed(), d.key.stable_hash()) % 100) as u32 + if d.how == How::Found { 400 } else { 0 };
            if best.is_none_or(|b| score > b.0) { best = Some((score, d, giver)); }
        }
        if let Some((_, d, g)) = best {
            let name = if g.species.is_some() { st.name_of(g.species) } else { String::new() }; let spot = d.spot.map(|s| BlockPos::new(s.0, at.y, s.1)).unwrap_or(at);
            self.begin(w, st, d, false, Open { giver: g.id, who: g.species, name, at: spot, ..Default::default() }, ops); self.next_ask = tick + ASK_GAP; if d.how != How::Found { self.today += 1; }
        } else if tick >= self.next_gen.max(GEN_FIRST) && self.open.iter().filter(|o| lib.gen_ix.contains_key(&o.def)).count() < 2 { self.generate(w, st, &near, at, ops); }
        self.scratch = near;
    }
    /// An errand out of what is true right now: a hook, a template for it, and somebody to say it.
    fn generate(&mut self, w: &dyn WorldRead, st: &mut Story, near: &[EntityInfo], at: BlockPos, ops: &mut Vec<Op>) {
        let tick = w.tick(); let lib = quest_lib(); let reg = w.registry();
        for hi in (0..self.hooks.len()).rev() {
            let h = self.hooks[hi].clone();
            let pick = lib.gens.iter().map(|g| &g.errand).zip(&lib.gens).filter(|(d, g)| g.src == h.src && self.fresh(d, tick) && d.when.iter().all(|n| self.ok(w, st, d, n)) && (h.bound.key.is_some() || !uses_bound(d))).max_by_key(|(d, _)| rng::hash2(rng::hash2(w.seed(), tick / 40), d.key.stable_hash()));
            let Some((d, _)) = pick else { continue };
            let giver = match d.how {
                How::Found | How::Caused => { if d.how == How::Found && flat2(at, h.at) > 40 * 40 { continue; } None }
                _ => { let g = if h.who.is_none() { near.iter().find(|e| !self.open.iter().any(|o| o.who == e.species)) } else { near.iter().find(|e| e.id == h.who) }; if g.is_none() { continue; } g }
            };
            self.hooks.remove(hi); self.next_gen = tick + GEN_GAP; self.serial += 1;
            let cap = |s: String| text::clean(&s, limits::NAME_LEN);
            let what = if h.bound.key.is_some() { reg.name(h.bound).to_lowercase() } else { h.what.clone() };
            let o = Open { giver: giver.map(|g| g.id).unwrap_or(EntityId::NONE), who: giver.map(|g| g.species).unwrap_or(Sym::NONE), name: giver.map(|g| st.name_of(g.species)).unwrap_or_default(), bound: h.bound, what: cap(if h.what.is_empty() { what } else { h.what }), place: text::clean(&crate::echo::place_name(w, h.at), limits::NAME_LEN), at: h.at, ..Default::default() };
            self.begin(w, st, d, true, o, ops); return;
        }
    }
    fn begin(&mut self, w: &dyn WorldRead, st: &mut Story, d: &'static ErrandDef, made: bool, mut o: Open, ops: &mut Vec<Op>) {
        o.def = d.key; o.id = if made { Sym::new(&format!("{}.{}", d.key, self.serial).chars().take(48).collect::<String>()) } else { d.key }; o.start = w.tick();
        o.prog = d.ways.iter().map(|w| vec![0; w.goals.len()]).collect(); o.fail = vec![0; d.fail.on.len()];
        let ask = words(&d.ask, &o, w.registry()); let title = words(&d.title, &o, w.registry());
        if !o.giver.is_none() {
            ops.push(Op::Speech { who: o.giver, text: ask.clone(), mood: Mood::Content, reply: d.how == How::Given }); if d.how == How::Given { st.out.talk.push((o.giver, ask.clone())); }
            ops.push(Op::Goal { who: o.giver, goal: GoalKind::Talk, target: EntityId::PLAYER, at: o.at, ticks: 120, speed_pct: 80 });
            st.say(&title, &if d.how == How::Overheard { format!("Overheard: {ask}") } else { format!("{} asks something of you. It is under Errands.", o.name) });
        } else { st.say(&title, &ask); }
        self.open.push(o); st.sig += 1;
    }

    // ---------- the facts, counted ----------
    fn progress(&mut self, w: &dyn WorldRead, st: &mut Story, ev: Option<(&Event, bool)>, ops: &mut Vec<Op>) {
        let lib = quest_lib(); let tick = w.tick(); let Some(p) = w.entity(EntityId::PLAYER).map(|p| BlockPos::from_vec(p.pos)) else { return };
        let mut i = 0;
        while i < self.open.len() {
            let Some(d) = lib.def(self.open[i].def) else { self.open.remove(i); continue };
            let mut o = std::mem::take(&mut self.open[i]); let mut won = None; let mut lost = false;
            for (wi, way) in d.ways.iter().enumerate() {
                for (gi, g) in way.goals.iter().enumerate() {
                    if o.prog[wi][gi] >= need(g) && !matches!(g, Goal::At { .. }) { continue; }
                    // in order: what comes later counts only when what comes before is so, and still so if it is a place to stand
                    if !way.goals[..gi].iter().enumerate().all(|(j, b)| if matches!(b, Goal::At { .. }) { self.stands(w, st, &o, b, p) } else { o.prog[wi][j] >= need(b) }) { continue; }
                    let n = match ev { None => { let s = self.stands(w, st, &o, g, p); if matches!(g, Goal::At { .. }) { o.prog[wi][gi] = s as u16; 0 } else { s as u16 } } Some((e, traded)) => hit(w, &mut o, g, e, traded) };
                    if n > 0 { let was = o.prog[wi][gi]; o.prog[wi][gi] = was.saturating_add(n).min(need(g)); st.sig += 1; }
                }
                if won.is_none() && way.goals.iter().enumerate().all(|(j, g)| o.prog[wi][j] >= need(g)) { won = Some(wi); }
            }
            for (gi, g) in d.fail.on.iter().enumerate() { let n = match ev { None => self.stands(w, st, &o, g, p) as u16, Some((e, t)) => hit(w, &mut o, g, e, t) }; o.fail[gi] = o.fail[gi].saturating_add(n); lost |= o.fail[gi] >= need(g); }
            let dead = matches!(ev, Some((Event { kind: EventKind::Killed { who, .. }, .. }, _)) if *who == o.giver && !o.giver.is_none());
            if ev.is_none() { lost |= d.fail.after > 0 && tick >= o.start + d.fail.after as u64; }
            if dead { self.close(w, st, d, &o, 255, &Outcome { title: format!("{} never heard the end of it", o.name), text: format!("{} had asked you for one thing. It was '{}'. Nobody is waiting for it now. I have left the line open in the book, because I do not know how to rule off a page like that.", o.name, d.title), kind: EntryKind::Death, ..Default::default() }, ops); self.open.remove(i); continue; }
            if let Some(wi) = won { self.close(w, st, d, &o, wi as u8, &d.ways[wi].end, ops); self.open.remove(i); continue; }
            if lost { self.close(w, st, d, &o, 255, &d.fail.end, ops); self.open.remove(i); continue; }
            self.open[i] = o; i += 1;
        }
    }
    /// Goals about how things stand, rather than about something being done.
    fn stands(&self, w: &dyn WorldRead, st: &Story, o: &Open, g: &Goal, p: BlockPos) -> bool {
        match g {
            Goal::At { x, z, r, hours } => { let c = if o.place.is_empty() { BlockPos::new(*x, 0, *z) } else { BlockPos::new(o.at.x + x, 0, o.at.z + z) }; flat2(p, c) <= *r as i64 * *r as i64 && crate::story::defs::in_hours(*hours, w.time_of_day()) }
            Goal::Reach(k) => self.visited.contains(k), Goal::Wait(t) => w.tick() >= o.start + *t as u64, Goal::Clue(k) => st.has(*k), _ => false,
        }
    }
    fn close(&mut self, w: &dyn WorldRead, st: &mut Story, d: &ErrandDef, o: &Open, way: u8, end: &Outcome, ops: &mut Vec<Op>) {
        let tick = w.tick(); let reg = w.registry(); let fill = |t: &str| words(t, o, reg); let (title, text) = (fill(&end.title), fill(&end.text));
        self.ended.push(d.key); upd(&mut self.cool, d.key, 0, |_| tick + if d.again > 0 { d.again as u64 } else { 0 }); if self.pinned == o.id { self.pinned = Sym::NONE; }
        let what = match d.ways.get(way as usize) { Some(w) => format!("You saw to '{}': {}.", fill(&d.title), low(&fill(&w.name))), None => format!("You left '{}' too long, or it went wrong.", fill(&d.title)) };
        let kind = if end.kind == EntryKind::Law { EntryKind::Deed } else { end.kind };
        ops.push(Op::Record(Box::new(HistoryEntry { tick, kind, title: title.clone(), text: text.clone(), cause: Cause { actor: "you".into(), ..st.cause(&what, o.at) }, weight: if way == 255 { 30 } else { 40 }, ..Default::default() })));
        st.say(&title, &opening(&text, 215));
        let giver = w.entity(o.giver);
        if !end.says.is_empty() { let s = fill(&end.says); let who = if !o.giver.is_none() { giver.map(|g| g.id) } else { d.ways.get(way as usize).and_then(|w| w.goals.iter().find_map(|g| if let Goal::Say { to: Who::V(k), .. } | Goal::Give { to: Who::V(k), .. } = g { Some(*k) } else { None })).and_then(|k| { let mut v = Vec::new(); if let Some(p) = w.entity(EntityId::PLAYER) { w.near(p.pos, 24.0, 24, &mut v); } v.iter().find(|e| e.species == k).map(|e| e.id) }) }; if let Some(id) = who { ops.push(Op::Speech { who: id, text: s.clone(), mood: end.mood.unwrap_or_default(), reply: true }); st.out.talk.push((id, s)); } }
        if let (Some(m), Some(g)) = (end.mood, giver) { ops.push(Op::SetMood { who: g.id, mood: m, strength: 60 }); }
        for (k, n) in &end.gives { let t = if reg.item_ix.contains_key(k) { Thing::item(*k) } else { Thing::block(*k) }; if reg.exists(t) { ops.push(Op::GiveItem { to: EntityId::PLAYER, thing: t, count: *n }); } }
        if end.clue.is_some() { st.grant(end.clue); }
        if end.flag.is_some() && !self.flags.contains(&end.flag) { self.flags.push(end.flag); }
        if end.unflag.is_some() { self.flags.retain(|f| *f != end.unflag); }
        if let Some((topic, t)) = &end.claim { st.out.claims.push((*topic, fill(t))); }
        if let Some(f) = quest_lib().favour(end.favour) { let mut l = f.law.clone(); l.expires = Some(tick + f.ticks as u64); l.born = tick; if l.strength == 0 { l.strength = 60; } l.cause = Cause { actor: if o.name.is_empty() { "Wrenfold".into() } else { o.name.clone() }, actor_id: o.giver, ..st.cause(&what, o.at) }; for t in [sym!("story"), sym!("temp")] { if !l.tags.contains(&t) { l.tags.push(t); } } ops.push(Op::ProposeLaw(Box::new(l))); }
        if end.regard != 0 { let k = if o.who.is_some() { o.who } else { Sym::NONE }; if k.is_some() { upd(&mut self.regard, k, 0, |r| (r + end.regard as i16).clamp(-300, 300)); } }
        if let Some(k) = end.weather { ops.push(Op::Weather { kind: k, ticks: 3600 }); }
        if let Some((k, n)) = end.brings { let k = if k == sym!("bound") { o.bound.key } else { k }; if let Some(p) = w.entity(EntityId::PLAYER) && reg.species_ix.contains_key(&k) { let a = BlockPos::from_vec(p.pos); let (x, z) = (a.x + 14, a.z - 9); ops.push(Op::Spawn { species: k, at: BlockPos::new(x, w.surface_y(x, z).unwrap_or(a.y), z), count: n.min(limits::SPAWN_COUNT), r: 4 }); } }
        self.closed.push(Closed { id: o.id, def: d.key, way, who: o.who, tick, title: text::clean(&fill(&d.title), 80), text: text::clean(&text, limits::LORE_LEN * 2) }); st.sig += 1;
    }

    // ---------- the ribbon ----------
    pub(crate) fn views(&self, st: &Story) -> Vec<QuestView> {
        let lib = quest_lib(); let mut v = Vec::new(); let reg = &ws_content::content().registry;
        for o in self.open.iter().rev() {
            let Some(d) = lib.def(o.def) else { continue };
            let steps = d.ways.iter().zip(&o.prog).map(|(w, p)| {
                let done = w.goals.iter().zip(p).all(|(g, n)| *n >= need(g)); let part = w.goals.iter().zip(p).find(|(g, n)| need(g) > 1 && **n > 0 && **n < need(g));
                let n = words(&w.name, o, reg); (if let Some((g, k)) = part { format!("{n} ({k} of {})", need(g)) } else { n }, done)
            }).collect();
            let spot = d.ways.iter().flat_map(|w| &w.goals).find_map(|g| match g { Goal::At { x, z, .. } | Goal::Break { at: Some((x, z, _)), .. } | Goal::Place { at: Some((x, z, _)), .. } if o.place.is_empty() => Some(BlockPos::new(*x, 100, *z)), _ => None });
            v.push(QuestView { key: o.id, title: words(&d.title, o, reg), text: if o.place.is_empty() { words(&d.ask, o, reg) } else { format!("{} ({} is {}.)", words(&d.ask, o, reg), o.place, crate::story::bearing(st.here(), o.at)) }, steps, from: o.name.clone(), story: d.ways.iter().any(|w| w.goals.iter().any(|g| matches!(g, Goal::Clue(_))) || w.end.clue.is_some()), at: spot.or((!o.place.is_empty()).then_some(o.at)), pinned: self.pinned == o.id, done: false });
        }
        for c in self.closed.iter().rev().filter(|c| c.way != 254).take(3) { let d = lib.def(c.def); v.push(QuestView { key: c.id, title: c.title.clone(), text: opening(&c.text, 300), steps: d.and_then(|d| d.ways.get(c.way as usize)).map(|w| vec![(w.name.clone(), true)]).unwrap_or_default(), from: String::new(), done: true, ..Default::default() }); }
        v
    }
}

fn low(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn uses_bound(d: &ErrandDef) -> bool { d.ways.iter().flat_map(|w| &w.goals).chain(&d.fail.on).any(|g| matches!(g, Goal::Give { what: What::Bound, .. } | Goal::Kill { what: What::Bound, .. } | Goal::Tame { what: What::Bound } | Goal::Feed { what: What::Bound, .. } | Goal::Break { what: What::Bound, .. } | Goal::Place { what: What::Bound, .. } | Goal::Plant { what: What::Bound, .. } | Goal::Craft { what: What::Bound, .. } | Goal::Harvest { what: What::Bound, .. })) }
/// `{who} {thing} {things} {what} {place}` in a generated errand.
fn words(t: &str, o: &Open, reg: &Registry) -> String {
    if !t.contains('{') { return t.to_string(); }
    let one = if o.bound.key.is_some() && reg.exists(o.bound) { reg.name(o.bound).to_lowercase() } else if o.bound.key.is_some() { o.bound.key.as_str().replace('_', " ") } else { "one".into() };
    let many = reg.species(o.bound.key).filter(|d| !d.plural.is_empty()).map(|d| d.plural.to_lowercase()).unwrap_or_else(|| if one.ends_with('s') { one.clone() } else { format!("{one}s") });
    let s = t.replace("{who}", if o.name.is_empty() { "somebody" } else { &o.name }).replace("{things}", &many).replace("{thing}", &one).replace("{what}", &o.what).replace("{place}", if o.place.is_empty() { "there" } else { &o.place });
    let mut c = s.chars(); crate::story::once(c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default(), &o.name)
}
/// How far one event carries one goal.
fn hit(w: &dyn WorldRead, o: &mut Open, g: &Goal, ev: &Event, traded: bool) -> u16 {
    use EventKind::*;
    if ev.actor != EntityId::PLAYER && !matches!(ev.kind, PlayerDied { .. }) { return 0; }
    let reg = w.registry(); let b = o.bound;
    let to = |who: &Who, id: EntityId| match who { Who::Giver => id == o.giver && !id.is_none(), Who::V(k) => w.entity(id).is_some_and(|e| e.species == *k), Who::Anyone => w.entity(id).is_some_and(|e| e.kind == Kinds::VILLAGER) };
    let spot = |at: &Option<(i32, i32, u8)>| match at { None => true, Some((x, z, r)) => { let c = if o.place.is_empty() { BlockPos::new(*x, 0, *z) } else { BlockPos::new(o.at.x + x, 0, o.at.z + z) }; flat2(ev.pos, c) <= *r as i64 * *r as i64 } };
    match (g, &ev.kind) {
        (Goal::Give { to: t, what, .. }, Gave { to: id, thing, count }) if !traded && to(t, *id) && is(what, thing.key, b, reg, STUFF) => *count,
        (Goal::Kill { what, .. }, Killed { species, .. }) if is(what, *species, b, reg, LIFE) => 1, (Goal::Tame { what }, Tamed { species, .. }) if is(what, *species, b, reg, LIFE) => 1, (Goal::Feed { what, .. }, Fed { species, .. }) if is(what, *species, b, reg, LIFE) => 1,
        (Goal::Say { to: t, words, n }, Said { to: id, words: said }) if to(t, *id) && (words.is_empty() || has_words(said, words)) => { if *n > 1 { if o.seen.contains(id) || o.seen.len() >= 32 { return 0; } o.seen.push(*id); } 1 }
        (Goal::Break { what, at, .. }, BlockBroken { block }) if spot(at) && is(what, *block, b, reg, STUFF) => 1, (Goal::Break { what: What::Tag(t), at, .. }, TreeFelled { logs, .. }) if spot(at) && t.as_str() == "trunk" => *logs,
        (Goal::Place { what, at, .. }, BlockPlaced { block }) if spot(at) && is(what, *block, b, reg, STUFF) => 1,
        (Goal::Craft { what, .. }, Crafted { thing, count }) if is(what, thing.key, b, reg, STUFF) => *count, (Goal::Harvest { what, .. }, Harvested { crop }) if is(what, *crop, b, reg, STUFF) => 1,
        (Goal::Plant { what, .. }, Planted { crop }) if is(what, *crop, b, reg, STUFF) => 1, (Goal::Plant { what, .. }, BlockPlaced { block }) if reg.tags(Thing::block(*block)).iter().any(|t| matches!(t.as_str(), "sapling" | "flower")) && is(what, *block, b, reg, STUFF) => 1,
        (Goal::Trade { with, .. }, Traded { with: id, .. }) if to(with, *id) => 1, (Goal::Hurt { who }, Hurt { who: id, .. }) if to(who, *id) => 1, (Goal::Steal { from }, Stole { from: id, .. }) if to(from, *id) => 1,
        (Goal::Sleep, Slept) | (Goal::Bell, BellRung) | (Goal::Cast, Cast { .. }) | (Goal::Create, Created { .. }) | (Goal::Die, PlayerDied { .. }) => 1,
        (Goal::Revert, LawChanged { status: LawStatus::Reverted, .. }) | (Goal::Lock, LawChanged { status: LawStatus::Locked, .. }) => 1, _ => 0,
    }
}
