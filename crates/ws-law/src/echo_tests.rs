//! Content checks for the echo library. The lives themselves run in the real World (ws-sim example `echo_lives`).
use super::defs::*;

#[test]
fn content_holds_the_craft_rules() {
    let lib = library();
    assert!(lib.errors.is_empty(), "{:#?}", lib.errors);
    assert!(lib.steps.len() >= 45, "steps {}", lib.steps.len());
    assert!(lib.blooms.len() >= 70, "blooms {}", lib.blooms.len());
    for b in &lib.blooms { assert!(b.outs.len() >= 3 && b.outs.iter().any(|o| o.kind == OutKind::Kind), "{}", b.id); }
}

/// Everything a bloom or a sign names exists: blocks, items, tags, creature tags, effects it hands over.
#[test]
fn everything_named_exists() {
    let lib = library(); let reg = &ws_content::content().registry; let mut e: Vec<String> = Vec::new();
    let thing = |k: ws_types::Sym| reg.item_ix.contains_key(&k) || reg.block_ix.contains_key(&k); let tag = |t: ws_types::Sym| thing(t) || reg.blocks.iter().any(|d| d.tags.contains(&t)) || reg.items.iter().any(|d| d.tags.contains(&t));
    for s in &lib.steps { match &s.sign { Some(Sign::Leave(_, b)) if !reg.block_ix.contains_key(b) => e.push(format!("step {}: no block {b}", s.id)), Some(Sign::Give(i)) if !thing(*i) => e.push(format!("step {}: no thing {i}", s.id)), _ => {} } }
    for b in &lib.blooms {
        for d in b.open.iter().chain(b.outs.iter().flat_map(|o| &o.then)).chain(&b.silence.then) { match d { Do::Give(i, _) if !thing(*i) => e.push(format!("{}: no thing {i}", b.id)), Do::Block(_, k) if !reg.block_ix.contains_key(k) => e.push(format!("{}: no block {k}", b.id)), Do::SpawnKind(t, _) if !reg.species.iter().any(|s| s.tags.contains(t)) => e.push(format!("{}: no creature is {t}", b.id)), _ => {} } }
        for o in &b.outs { match &o.by { Some(By::GiftTag(_, t, _)) if !tag(*t) => e.push(format!("{}: nothing is {t}", b.id)), Some(By::Build(t, _)) if !(t.is_none() || reg.block_ix.contains_key(t) || reg.blocks.iter().any(|d| d.tags.contains(t))) => e.push(format!("{}: no block is {t}", b.id)), _ => {} } if o.text.chars().count() > 300 { e.push(format!("{} {}: text over 300 characters", b.id, o.id)); } }
    }
    for l in &lib.laws { let mut l = l.clone(); crate::director::compose::bind_law(&mut l, ws_types::Sym::new("wolf"), ws_types::Sym::new("blade")); if ws_types::validate::law(&mut l, reg).is_err() { e.push(format!("law {}: does nothing", l.key)); } }
    assert!(e.is_empty(), "{} errors\n{}", e.len(), e.join("\n"));
    // kind and unkind deeds have as many ways to come back
    for d in Deed::ALL { let n = lib.blooms.iter().filter(|b| b.deeds.contains(d)).count(); assert!(n >= 2, "{} blooms in {n} ways", d.name()); let s = lib.steps.iter().filter(|s| s.deeds.contains(d) && s.sign.is_some()).count(); assert!(s >= 2, "{} shows {s} signs", d.name()); }
}
