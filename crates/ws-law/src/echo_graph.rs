//! The live graph an echo is composed from: who is who, who loved whom, who owed what, and the words for it.
//! Ties, debts, jobs, ages and secrets come from the authored villagers; who is alive and where comes from the world.
use super::defs::Slot;
use super::{EchoState, Ref, Seed};
use ws_types::*;

/// Every `{word}` a text may use.
pub const WORDS: &[&str] = &["subject", "kin", "tie", "child", "rival", "friend", "witness", "blamed", "heir", "successor", "holder", "smith", "stranger", "beast", "young", "pack", "item", "made", "place", "home", "valued", "role", "secret", "debt", "day", "days", "count", "village", "you", "what"];
const TIES: &[&str] = &["wife", "husband", "sister", "brother", "grandchild", "grandmother", "grandfather", "mother", "father", "son", "daughter"];

pub fn villager(key: Sym) -> Option<&'static AuthoredVillager> { ws_content::content().villagers.iter().find(|v| v.key == key) }
fn tie_word(note: &str) -> Option<&'static str> { TIES.iter().copied().find(|t| note.split(' ').any(|w| w == *t)) }
/// "sister" seen from the other side.
fn mirror(tie: &str) -> &'static str { match tie { "wife" => "husband", "husband" => "wife", "grandchild" => "grandmother", "grandmother" | "grandfather" => "grandchild", "mother" | "father" => "child", "son" | "daughter" => "parent", "sister" => "sister", "brother" => "brother", _ => "kin" } }

/// Everyone tied to `key`, both directions: (other, affinity, what the other is to `key`, debt owed to the other).
pub fn ties(key: Sym, mut f: impl FnMut(Sym, i8, &'static str, i32)) {
    let all = &ws_content::content().villagers;
    let debt = |note: &str| note.split_once("debt ").and_then(|(_, n)| n.split(' ').next()).and_then(|n| n.parse::<i32>().ok()).unwrap_or(0);
    if let Some(v) = all.iter().find(|v| v.key == key) { for (who, aff, note) in &v.relations { f(*who, *aff, tie_word(note).unwrap_or(""), debt(note)); } }
    for v in all.iter().filter(|v| v.key != key) { for (who, aff, note) in &v.relations { if *who == key && !villager(key).is_some_and(|me| me.relations.iter().any(|r| r.0 == v.key)) { f(v.key, *aff, tie_word(note).map(mirror).unwrap_or(""), -debt(note)); } } }
}

impl EchoState {
    /// Settlers and strangers: what ws-mind told us when we first saw them.
    fn met(&self, key: Sym) -> Option<&super::Person> { if key.is_none() { None } else { self.people.iter().find(|p| p.key == key) } }
    pub(super) fn job_of(&self, key: Sym) -> Sym { villager(key).map(|v| v.job).or_else(|| self.met(key).map(|p| p.job)).unwrap_or(Sym::NONE) }
    pub(super) fn is_child(&self, key: Sym) -> bool { villager(key).map(|v| v.age).or_else(|| self.met(key).map(|p| p.age)).is_some_and(|a| a > 0 && a < 14) }
    /// Everyone tied to `key`, wherever they live.
    pub(super) fn bonds(&self, key: Sym, mut f: impl FnMut(Sym, i8, &'static str, i32)) {
        if villager(key).is_some() { return ties(key, f); }
        if let Some(p) = self.met(key) { for (k, aff, tie, debt) in &p.ties { f(*k, *aff, tie_word(tie.as_str()).unwrap_or(""), *debt as i32); } }
    }
    pub(super) fn person_ref(&self, key: Sym) -> Option<Ref> { self.people.iter().find(|p| p.key == key && p.alive).map(|p| Ref { id: p.id, key: p.key, at: p.at, alive: true }) }
    pub(super) fn name_of(&self, r: &Ref) -> String {
        if r.id == EntityId::PLAYER { return "you".into(); }
        if let Some(v) = villager(r.key) { return v.name.clone(); }
        if let Some(p) = self.people.iter().find(|p| p.id == r.id && !p.name.is_empty()) { return p.name.clone(); }
        if r.key.is_none() { "someone".into() } else { text::title_case(&r.key.as_str().replace('_', " ")) }
    }
    /// Draw a carrier for a seed from the graph. None when the world has nobody (or nothing) that fits: then the step or shape does not apply.
    pub(super) fn draw(&self, w: &dyn WorldRead, seed: &Seed, slot: Slot) -> Option<Ref> {
        if let Some((_, r)) = seed.carriers.iter().find(|c| c.0 == slot && c.1.alive) { return Some(*r); }
        let subj = seed.subject.key; let taken = |k: Sym| seed.carriers.iter().any(|c| c.1.key == k && c.0 != Slot::Witness);
        let best: std::cell::Cell<Option<(i32, Sym)>> = std::cell::Cell::new(None);
        let pick = |score: i32, k: Sym| { if self.person_ref(k).is_some() && k != subj && best.get().is_none_or(|b| score > b.0 || (score == b.0 && k < b.1)) { best.set(Some((score, k))); } };
        match slot {
            Slot::Kin => self.bonds(subj, |k, aff, tie, _| if !tie.is_empty() { pick(aff as i32, k) }),
            Slot::Child => { self.bonds(subj, |k, aff, _, _| if self.is_child(k) { pick(aff as i32 + 100, k) }); if best.get().is_none() { for p in &self.people { if self.is_child(p.key) { pick(p.said as i32, p.key); } } } }
            Slot::Friend => self.bonds(subj, |k, aff, tie, _| if tie.is_empty() && aff >= 30 && !taken(k) { pick(aff as i32, k) }),
            Slot::Rival => self.bonds(subj, |k, aff, _, _| if aff <= -10 { pick(-(aff as i32), k) }),
            // Nobody saw: the one the dead quarrelled with is the one the village looks at. Failing that, the newest face.
            Slot::Blamed => { if !seed.secret { return None; } self.bonds(subj, |k, aff, _, _| if aff <= -10 { pick(-(aff as i32), k) }); if best.get().is_none() { for p in self.people.iter().filter(|p| villager(p.key).is_none() && p.alive) { pick(p.id.0 as i32, p.key); } } }
            Slot::Heir => { self.bonds(subj, |k, aff, tie, _| if !tie.is_empty() { pick(aff as i32 + 50, k) } else if aff >= 30 { pick(aff as i32, k) }); }
            Slot::Successor => { let job = self.job_of(subj); self.bonds(subj, |k, aff, _, _| pick(aff as i32 / 2 + if job.is_some() && self.job_of(k) == job { 100 } else { 0 }, k)); if let Some(v) = villager(subj) { for (who, _, note) in &v.relations { if note.contains("apprentice") { pick(200, *who); } } } }
            Slot::Holder => { self.bonds(subj, |k, _, _, d| if d != 0 { pick(d.abs(), k) }); if best.get().is_none() { for p in self.people.iter().filter(|p| p.alive && p.key != subj) { pick(-(super::flat2(p.at, seed.at).min(1 << 30) as i32), p.key); } } }
            Slot::Smith => { for p in self.people.iter().filter(|p| p.alive) { if self.job_of(p.key).as_str() == "smith" { pick(1, p.key); } } }
            Slot::Witness => { for id in &seed.witnesses { if let Some(p) = self.people.iter().find(|p| p.id == *id && p.alive) { return Some(Ref { id: p.id, key: p.key, at: p.at, alive: true }); } } return None; }
            Slot::Valued => return self.valued(w),
            Slot::Home => return w.bases().iter().min_by_key(|b| (super::flat2(b.0, self.player), b.0)).map(|b| Ref { at: b.0, alive: true, ..Default::default() }),
            Slot::Player => return Some(Ref { id: EntityId::PLAYER, at: self.player, alive: true, ..Default::default() }),
            Slot::Place | Slot::Grave => return Some(Ref { at: seed.at, alive: true, ..Default::default() }),
            _ => return None,
        }
        best.get().and_then(|b| self.person_ref(b.1))
    }
    /// What the player values now: the animal they tamed and fed, else the neighbour they give to most, else their home.
    pub(super) fn valued(&self, w: &dyn WorldRead) -> Option<Ref> {
        if let Some(p) = self.pets.iter().filter(|p| p.alive).max_by_key(|p| (p.fed, p.id)) { return Some(Ref { id: p.id, key: p.species, at: p.at, alive: true }); }
        if let Some(p) = self.people.iter().filter(|p| p.alive && p.gifts >= 3).max_by_key(|p| (p.gifts, p.id)) { return Some(Ref { id: p.id, key: p.key, at: p.at, alive: true }); }
        w.bases().iter().min_by_key(|b| (super::flat2(b.0, self.player), b.0)).map(|b| Ref { at: b.0, alive: true, ..Default::default() })
    }
    fn carrier(&self, w: &dyn WorldRead, seed: &Seed, slot: Slot) -> Option<Ref> { seed.carriers.iter().find(|c| c.0 == slot).map(|c| c.1).or_else(|| self.draw(w, seed, slot)) }
    /// One `{word}` of a text, from this seed's part of the graph.
    fn word(&self, w: &dyn WorldRead, seed: &Seed, name: &str, out: &mut String) {
        let reg = w.registry(); let subj = seed.subject.key;
        let person = |s: Slot, out: &mut String, or: &str| match self.carrier(w, seed, s) { Some(r) => out.push_str(&self.name_of(&r)), None => out.push_str(or) };
        let kind = |k: Sym, plural: bool, out: &mut String| match reg.species(k) { Some(d) if plural && !d.plural.is_empty() => out.push_str(&d.plural.to_lowercase()), Some(d) => { out.push_str(&d.name.to_lowercase()); if plural { out.push('s'); } } None => out.push_str(if plural { "wild things" } else { "wild thing" }) };
        match name {
            "subject" => { if seed.subject.id == EntityId::NONE && seed.subject.key.is_none() { out.push_str("the place"); } else if villager(subj).is_some() || self.people.iter().any(|p| p.id == seed.subject.id) { out.push_str(&self.name_of(&seed.subject)); } else if reg.species_ix.contains_key(&subj) { out.push_str("the "); kind(subj, false, out); } else { out.push_str(&self.thing_name(reg, subj)); } }
            "kin" => person(Slot::Kin, out, "their people"), "child" => person(Slot::Child, out, "a child"), "rival" => person(Slot::Rival, out, "an old rival"), "friend" => person(Slot::Friend, out, "a friend of theirs"),
            "witness" => person(Slot::Witness, out, "nobody"), "blamed" => person(Slot::Blamed, out, "a stranger"), "heir" => person(Slot::Heir, out, "whoever is left"), "successor" => person(Slot::Successor, out, "somebody new"),
            "holder" => person(Slot::Holder, out, "somebody"), "smith" => person(Slot::Smith, out, "the smith"), "stranger" => person(Slot::Stranger, out, "a stranger"),
            "tie" => { let kin = self.carrier(w, seed, Slot::Kin).map(|r| r.key); let mut t = ""; self.bonds(subj, |k, _, tie, _| if Some(k) == kin && !tie.is_empty() { t = tie }); out.push_str(if t.is_empty() { "kin" } else { t }); }
            "beast" | "young" => { let r = self.carrier(w, seed, if name == "beast" { Slot::Beast } else { Slot::Young }); out.push_str("the "); kind(r.map(|r| r.key).unwrap_or(subj), false, out); }
            "pack" => kind(self.carrier(w, seed, Slot::Pack).map(|r| r.key).unwrap_or(subj), true, out),
            "item" => { let k = self.carrier(w, seed, Slot::Item).map(|r| r.key).unwrap_or(subj); match self.items.iter().find(|i| i.thing.key == k && !i.name.is_empty()) { Some(i) => out.push_str(&i.name), None => { out.push_str("the "); out.push_str(&self.thing_name(reg, k)); } } }
            "made" => { let k = self.carrier(w, seed, Slot::Item).map(|r| r.key).unwrap_or(subj); out.push_str(&self.made_of(reg, k)); }
            "place" => out.push_str(&super::place_name(w, seed.at)), "home" => out.push_str(if w.bases().is_empty() { "your camp" } else { "your door" }),
            "valued" => match self.valued(w) { Some(r) if reg.species_ix.contains_key(&r.key) && villager(r.key).is_none() => { out.push_str("your "); kind(r.key, false, out); } Some(r) if !r.id.is_none() => out.push_str(&self.name_of(&r)), _ => out.push_str("your home") },
            "role" => { let j = self.job_of(subj); out.push_str(if j.is_none() || j.as_str() == "villager" { "neighbour" } else { j.as_str() }) },
            "secret" => out.push_str(villager(subj).map(|v| v.secret.as_str()).or_else(|| self.met(subj).map(|p| p.secret.as_str())).map(|s| s.trim_end_matches('.')).filter(|s| !s.is_empty()).unwrap_or("something nobody was ever told")),
            "debt" => { let mut d: Option<(i32, Sym)> = None; self.bonds(subj, |k, _, _, owed| if owed != 0 && d.is_none_or(|x| owed.abs() > x.0.abs()) { d = Some((owed, k)); }); let mine = self.carrier(w, seed, Slot::Holder).map(|r| r.key); match d { Some((n, k)) if Some(k) == mine => out.push_str(&n.abs().to_string()), Some((n, k)) => { let who = self.person_ref(k).map(|r| self.name_of(&r)).or_else(|| villager(k).map(|v| v.name.clone())).unwrap_or_else(|| "someone".into()); if n > 0 { out.push_str(&format!("{} to {who}", n)); } else { out.push_str(&format!("{} from {who}", -n)); } } None => out.push_str("nothing to anyone") } }
            "day" => out.push_str(&format!("day {}", seed.tick / w.settings().ticks_per_day().max(1) + 1)),
            "days" => { let d = w.tick().saturating_sub(seed.tick) / w.settings().ticks_per_day().max(1); out.push_str(&match d { 0 => "earlier today".to_string(), 1 => "a day ago".to_string(), n => format!("{n} days ago") }); }
            "count" => out.push_str(&seed.count.to_string()), "village" => out.push_str(if seed.village.is_empty() { "Wrenfold" } else { &seed.village }), "what" => out.push_str(&seed.line), "you" => out.push_str(if self.title.is_empty() { "you" } else { &self.title }),
            _ => {}
        }
    }
    fn thing_name(&self, reg: &Registry, k: Sym) -> String { for t in [Thing::item(k), Thing::block(k), Thing::creature(k), Thing::spell(k)] { if reg.exists(t) { return reg.name(t).to_lowercase(); } } if k.is_none() { "thing".into() } else { k.as_str().replace('_', " ") } }
    /// What a made thing came from: its parents, else the words it was described with.
    fn made_of(&self, reg: &Registry, k: Sym) -> String {
        let origin = reg.item(k).map(|d| &d.origin).or_else(|| reg.block_by_key(k).map(|d| &d.origin)).or_else(|| reg.species(k).map(|d| &d.origin));
        match origin { Some(Origin::Player { parents, words }) => { let names: Vec<String> = parents.iter().take(2).map(|p| reg.name(*p).to_lowercase()).collect(); if !names.is_empty() { names.join(" and ") } else if !words.is_empty() { format!("the words '{}'", text::clean(words, 40)) } else { "nothing anyone can name".into() } } _ => "what the valley gave".into() }
    }
    /// Fill a text. The first letter is capitalised; unknown words vanish.
    pub(super) fn fill(&self, w: &dyn WorldRead, seed: &Seed, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 32); let mut rest = text;
        while let Some(a) = rest.find('{') { out.push_str(&rest[..a]); let Some(b) = rest[a..].find('}') else { break }; self.word(w, seed, &rest[a + 1..a + b], &mut out); rest = &rest[a + b + 1..]; }
        out.push_str(rest);
        let mut c = out.chars(); let out = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        let mut out = text::clean(&out, limits::LORE_LEN * 2);
        for v in &ws_content::content().villagers { out = crate::story::once(out, &v.name); } for p in &self.people { if !p.name.is_empty() { out = crate::story::once(out, &p.name); } }
        out
    }
}
