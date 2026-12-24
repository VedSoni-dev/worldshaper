//! Known vocabulary: you can only imagine what you have met. Words for materials, creatures and behaviours the
//! player has never seen are heard as their closest known cousin, and the page says so.
use super::state::{act_key, Data, GiftState};
use ws_create::{lexicon::{lexicon, tokens, Class, Lex, Lexicon}, make};
use ws_types::*;

/// Properties that say what a thing is like, strongest first (shape and bulk do not count).
fn signature(p: &Props) -> Vec<(Prop, u8)> { let mut v: Vec<(Prop, u8)> = p.iter().filter(|(q, x)| *x >= 30 && !matches!(q, Prop::Solid | Prop::Opaque | Prop::Mass | Prop::Loose | Prop::Porous | Prop::Size | Prop::Senses | Prop::Hunger)).collect(); v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); v.truncate(2); v }
/// A noun that names stuff or a living kind, not a shape ("sword", "house" and "hat" are always understood).
fn is_stuff(c: &Creation) -> bool { match c { Creation::Block(_) | Creation::Species(_) => true, Creation::Item(d) => matches!(d.role, ItemRole::Material | ItemRole::Food | ItemRole::Essence | ItemRole::Seed), _ => false } }

fn noun_cousin(e: &Lex, lx: &Lexicon, st: &GiftState, reg: &Registry) -> Option<&'static str> {
    let kind = lx.kind_of(e); if !matches!(kind, ThingKind::Block | ThingKind::Item | ThingKind::Creature) { return None; }
    let root = lx.root(e);
    // the world's own thing behind the word, when it has one
    let base = [e.base, root.base].into_iter().filter(|b| b.is_some()).map(|key| Thing { kind, key }).find(|t| reg.exists(*t));
    if let Some(t) = base { if st.met.contains(&t) { return None; } } else if st.met.contains(&Thing { kind, key: Sym::slug(e.word()) }) { return None; }
    let arch = make::archetype(e, lx, reg); if !is_stuff(&arch) { return None; }
    let want = make::props(&arch); let sig = signature(&want);
    // a word with no thing of its own is known once something met is much like it
    // stuff is stuff whether it lies in the ground or in the pack; a living kind is only like another living kind
    let akin = |t: &Thing| if kind == ThingKind::Creature { t.kind == kind } else { matches!(t.kind, ThingKind::Block | ThingKind::Item) };
    if base.is_none() && !sig.is_empty() && st.met.iter().any(|t| akin(t) && { let p = reg.props(*t); sig.iter().all(|(q, v)| p.get(*q) as u32 * 10 >= *v as u32 * 6) }) { return None; }
    let mut best: Option<(u32, &'static str)> = None;
    for t in st.met.iter().filter(|t| akin(t)) {
        let Some(c) = lexicon().for_thing(*t) else { continue }; let w = c.word(); if w.is_empty() || std::ptr::eq(c, e) || std::ptr::eq(c, root) { continue; }
        if t.kind == ThingKind::Item && !reg.item(t.key).is_some_and(|d| matches!(d.role, ItemRole::Material | ItemRole::Food | ItemRole::Essence | ItemRole::Seed)) { continue; }
        let d = want.distance(&reg.props(*t)); if best.is_none_or(|b| (d, w) < b) { best = Some((d, w)); }
    }
    best.map(|b| b.1)
}
fn verb_cousin(e: &Lex, lx: &Lexicon, st: &GiftState, d: &'static Data) -> Option<&'static str> {
    let b = d.behaviour(e.act?)?; if st.acts.contains(&b.key) { return None; }
    for c in &b.cousins {
        let known = match lx.exact(c).or_else(|| lx.find(c).map(|h| lx.get(h.ix))).and_then(|x| x.act) { Some(a) => d.behaviour(a).is_none_or(|o| st.acts.contains(&act_key(o.act))), None => true };
        if known { return Some(c.as_str()); }
    }
    None
}

/// The sentence as the world hears it, and a note for every word it had to guess. Unchanged when all is known.
pub fn hear(words: &str, st: &GiftState, reg: &Registry, d: &'static Data) -> (String, Vec<String>) {
    let lx = lexicon(); let toks = tokens(words, 96);
    let mut out: Vec<&str> = Vec::with_capacity(toks.len()); let mut notes = Vec::new(); let mut i = 0;
    while i < toks.len() {
        let mut hit: Option<(usize, &'static Lex)> = None;
        for n in (1..=lx.max_words.min(toks.len() - i)).rev() {
            let phrase = toks[i..i + n].join(" ");
            if let Some(e) = lx.exact(&phrase) { hit = Some((n, e)); break; }
            if n == 1 && let Some(h) = lx.find(&phrase) { hit = Some((1, lx.get(h.ix))); }
        }
        let Some((n, e)) = hit else { out.push(&toks[i]); i += 1; continue };
        let typed = toks[i..i + n].join(" ");
        // a foreign word or a borrowed name stands for the English behind it
        let e = if matches!(e.c, Class::Alias | Class::Echo) { lx.root(e) } else { e };
        let swap = match e.c { Class::Noun => noun_cousin(e, lx, st, reg).map(|c| (c, format!("You have never seen {typed}. The world guesses: {c}."))), Class::Verb => verb_cousin(e, lx, st, d).map(|c| (c, format!("You have never seen anything {}. The world guesses: {c}.", d.behaviour(e.act.unwrap_or(ws_create::acts::Act::Die)).map_or(typed.as_str(), |b| b.word.as_str())))), _ => None };
        match swap { Some((c, note)) if c != typed => { out.push(c); if !notes.contains(&note) && notes.len() < 6 { notes.push(note); } } _ => for t in &toks[i..i + n] { out.push(t); } }
        i += n;
    }
    if notes.is_empty() { (words.to_string(), notes) } else { (out.join(" "), notes) }
}
