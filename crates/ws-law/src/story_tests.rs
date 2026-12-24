//! The content of the mystery and the errands: every reference resolves, every text fits, everything can be ended.
use super::defs::*;
use crate::quests::defs::*;
use ws_types::*;

#[test]
fn content_is_whole() {
    let (s, q) = (story_lib(), quest_lib()); let reg = &ws_content::content().registry; let mut e: Vec<String> = s.errors.iter().chain(&q.errors).cloned().collect();
    let thing = |k: Sym| reg.item_ix.contains_key(&k) || reg.block_ix.contains_key(&k); let person = |k: Sym| k.is_none() || crate::echo::graph::villager(k).is_some();
    let tag = |t: Sym| reg.blocks.iter().any(|d| d.tags.contains(&t)) || reg.items.iter().any(|d| d.tags.contains(&t)) || reg.species.iter().any(|d| d.tags.contains(&t));
    let what = |w: &What, k: Sym, e: &mut Vec<String>| match w { What::Key(x) if !thing(*x) && !reg.species_ix.contains_key(x) => e.push(format!("{k}: unknown thing {x}")), What::Tag(t) if !tag(*t) => e.push(format!("{k}: nothing has tag {t}")), _ => {} };
    let who = |w: &crate::quests::defs::Who, k: Sym, e: &mut Vec<String>| if let crate::quests::defs::Who::V(x) = w && !person(*x) { e.push(format!("{k}: unknown person {x}")) };
    let clue = |c: Sym| s.clue(c).is_some() || s.truth(c).is_some();
    let goal = |g: &Goal, k: Sym, e: &mut Vec<String>| match g {
        Goal::Give { to, what: w, .. } => { who(to, k, e); what(w, k, e) } Goal::Kill { what: w, .. } | Goal::Tame { what: w } | Goal::Feed { what: w, .. } | Goal::Break { what: w, .. } | Goal::Place { what: w, .. } | Goal::Craft { what: w, .. } | Goal::Harvest { what: w, .. } | Goal::Plant { what: w, .. } => what(w, k, e),
        Goal::Say { to, words, .. } => { who(to, k, e); for x in words { if *x != x.to_lowercase() { e.push(format!("{k}: word '{x}' is not lower case")); } } } Goal::Clue(c) if !clue(*c) => e.push(format!("{k}: unknown clue {c}")), _ => {} };
    let end = |o: &Outcome, k: Sym, e: &mut Vec<String>| { for (g, _) in &o.gives { if !thing(*g) { e.push(format!("{k}: gives unknown {g}")); } } if o.clue.is_some() && !clue(o.clue) { e.push(format!("{k}: unknown clue {}", o.clue)); } };
    for d in q.errands.iter().chain(q.gens.iter().map(|g| &g.errand)) {
        if !person(d.from) || !person(d.with) { e.push(format!("{}: unknown giver", d.key)); }
        for w in &d.ways { for g in &w.goals { goal(g, d.key, &mut e); } end(&w.end, d.key, &mut e); } for g in &d.fail.on { goal(g, d.key, &mut e); } end(&d.fail.end, d.key, &mut e);
        for n in &d.when { match n { Need::Clue(c) | Need::NoClue(c) if !clue(*c) => e.push(format!("{}: needs unknown clue {c}", d.key)), Need::Done(k) | Need::Failed(k) | Need::Ended(k) if q.def(*k).is_none() => e.push(format!("{}: needs unknown errand {k}", d.key)), _ => {} } }
    }
    for f in &q.favours { let mut l = f.law.clone(); if validate::law(&mut l, reg).is_err() { e.push(format!("favour {}: does nothing", f.law.key)); } }
    for en in &s.endings { match &en.law { Some(l) => if validate::law(&mut l.clone(), reg).is_err() { e.push(format!("ending {}: law does nothing", en.key)); }, None => e.push(format!("ending {}: no law", en.key)) } for (.., b) in &en.blocks { if b.as_str() != "air" && !thing(*b) { e.push(format!("ending {}: unknown block {b}", en.key)); } } if en.after.len() < 4 { e.push(format!("ending {}: goes quiet too soon", en.key)); } }
    for c in &s.clues { for f in &c.find { match f {
        Find::Landmark(k) | Find::Opened(k) | Find::Box(k) => { let valley = ["stones", "boundary", "pen", "spring", "stepping", "cave", "yawn_chamber", "wolf_den", "gap", "grove", "knoll", "bridge", "oak"]; if reg.structure(*k).is_none() && !valley.contains(&k.as_str()) { e.push(format!("clue {}: unknown place {k}", c.key)); } }
        Find::Ask { who, .. } | Find::With { who, .. } | Find::Give { to: who, .. } if !person(*who) => e.push(format!("clue {}: unknown person {who}", c.key)), Find::Craft(k) if !thing(*k) => e.push(format!("clue {}: unknown thing {k}", c.key)), _ => {} } } }
    assert!(e.is_empty(), "{} errors\n{}", e.len(), e.join("\n"));
    assert!(s.clues.len() >= 40 && s.endings.len() == 3 && q.errands.len() >= 25 && q.gens.len() >= 15, "{} clues, {} endings, {} errands, {} templates", s.clues.len(), s.endings.len(), q.errands.len(), q.gens.len());
}
/// Outside the Classic valley the mystery must still be solvable: every truth has enough threads between cards found anywhere.
#[test]
fn every_truth_can_be_reached_in_any_world() {
    let s = story_lib(); let mut have: Vec<Sym> = s.clues.iter().filter(|c| !c.classic).map(|c| c.key).collect(); let mut grew = true;
    while grew { grew = false; for t in &s.truths { if !have.contains(&t.key) && t.needs.iter().filter(|(a, b)| have.contains(a) && have.contains(b)).count() >= t.min as usize { have.push(t.key); grew = true; } } }
    for t in &s.truths { assert!(have.contains(&t.key), "{} needs the Classic valley", t.key); }
}
