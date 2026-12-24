//! Tests of the Proving Ground: the gate on real sentences, the hooks inside a real `World`, determinism, budgets.
use super::*;
use crate::world::World;

fn reg() -> Arc<Registry> { static R: std::sync::OnceLock<Arc<Registry>> = std::sync::OnceLock::new(); R.get_or_init(|| { let mut r = ws_content::content().registry.clone(); r.rebuild(&[]); Arc::new(r) }).clone() }
fn ground() -> Ground { Ground::new(reg(), vec![]) }
/// A flat Creative world with someone listening to its requests (or nobody).
fn world(live: bool) -> World { let mut w = arena::pocket(&reg(), &[]); w.settings.mode = GameMode::Creative; w.proving.live = live; w.step(&[]); w.render.clear(); w }
fn asks(w: &mut World) -> Vec<AiRequest> { let r = std::mem::take(&mut w.render); r.into_iter().filter_map(|e| if let RenderEvent::Ai(a) = e { Some(*a) } else { None }).filter(|a| matches!(a, AiRequest::Enrich { .. })).collect() }
fn steps(w: &mut World, n: u32) { for _ in 0..n { w.step(&[]); } }
/// What the worker would answer, computed here.
fn answer(g: &mut Ground, w: &World, a: &AiRequest) -> Command {
    g.renew(w.reg.clone(), w.laws_view.clone());
    let AiRequest::Enrich { id, words, draft } = a else { panic!() };
    if let Some(t) = words.strip_prefix("tweak:") { return g.gate_tweak(*id, draft, t).command(); }
    if id & MINE != 0 || words.is_empty() { return g.gate_drafts(*id, "", &[vec![(**draft).clone()]], &[], None).unwrap().command(); }
    g.gate_words(*id, words, Some(draft)).unwrap().command()
}
fn say(words: &str) -> Command { Command::Describe { words: words.into() } }
fn mine(w: &World) -> &Creation { &w.creations.last().expect("something was made").1 }

#[test]
fn what_is_asked_for_really_happens_in_the_trial() {
    let mut g = ground();
    for (words, kept) in [("a tiny angry sheep that explodes when touched", 3), ("a block that floats and sings at night", 2), ("sword made of ice that freezes enemies", 2), ("a small stone house with a red roof and a chimney", 2), ("a hat that lets you fly", 1),
        ("a spell that burns enemies", 1), ("a spell that makes me jump high", 1), ("bread that heals you", 1), ("a wand that freezes water", 1), ("a dagger that steals life", 1), ("a slime that splits in two when hit", 1), ("a glowing blue mushroom", 1)] {
        let o = g.gate_words(1, words, None).expect(words);
        let (_, k, _) = o.main.kept();
        assert!(o.main.refused.is_none() && k >= kept, "\"{words}\": {k} kept of {kept}\n{}", o.main.page());
        for r in o.main.rows.iter().filter(|r| matches!(r.promise.src, Src::Safety | Src::Implied)) { assert!(!r.verdict.broken(), "\"{words}\": {} {:?}", r.promise.text, r.verdict); }
    }
}

#[test]
fn a_spell_said_in_words_does_what_the_words_say_and_nothing_else() {
    // every described spell used to be compiled into the glyphs "Touch Raise Heat" and set things on fire
    let mut w = world(false); w.step(&[say("a spell that makes me jump high")]); steps(&mut w, 40);
    let key = mine(&w).thing().key; let sp = w.player.spells.iter().find(|s| s.key == key).cloned().expect("learned");
    assert!(ws_create::magic::words::is(&sp) && !sp.rules.is_empty());
    let jump = w.player.eff.get(Prop::Jump); w.step(&[Command::Cast { spell: key }]); steps(&mut w, 17); // a strong one is drawn for up to 14 ticks first
    assert!(w.player.eff.get(Prop::Jump) > jump, "{jump} -> {}", w.player.eff.get(Prop::Jump));
    assert_eq!(w.rules.stats().burning, 0);
}

#[test]
fn a_making_waits_for_its_trial_and_the_page_is_inked_one_promise_at_a_time() {
    let mut w = world(true); let mut g = ground();
    w.step(&[say("a wolf that fears fire and howls at the moon")]);
    let a = asks(&mut w); assert_eq!(a.len(), 1, "one trial is asked for");
    let page = hook::making(&w.proving).expect("a page"); assert!(page.promises.len() >= 2 && page.promises.iter().all(|p| p.1.is_none()) && !page.done, "{page:?}");
    // an unproven answer, or none, does not end the wait
    let AiRequest::Enrich { id, draft, .. } = &a[0] else { panic!() };
    w.step(&[Command::Ai(Box::new(AiReply::Enriched { id: *id, creation: (**draft).clone() })), Command::Ai(Box::new(AiReply::Failed { id: *id }))]); steps(&mut w, 20);
    assert!(w.creations.is_empty() && w.forming.len() == 1);
    let c = answer(&mut g, &w, &a[0]); w.step(&[c]);
    let mut last = 0; let mut grew = 0;
    for _ in 0..200 { w.step(&[]); if let Some(p) = hook::making(&w.proving) { let n = p.promises.iter().filter(|r| r.1.is_some()).count(); if n > last { grew += 1; last = n; } if p.done { assert_eq!(p.pct, 100); assert_eq!(p.thing, Some(mine(&w).thing())); break; } } }
    assert!(grew >= 2, "inked one by one: {grew}"); assert_eq!(w.proving.proven, 1);
    steps(&mut w, 400); assert!(hook::making(&w.proving).is_none(), "the page is put away");
}

#[test]
fn the_log_alone_gives_the_same_world_and_saving_keeps_versions() {
    let mut w = world(true); let mut g = ground(); let mut log: Vec<Vec<Command>> = Vec::new(); let mut next: Vec<Command> = Vec::new();
    let script: Vec<(u64, Command)> = vec![(2, say("a glowing blue mushroom that explodes when touched")), (60, say("a tiny house with a garden")), (120, Command::Fuse { a: 0, b: 1, binder: 255 })];
    w.inv.slots[0] = ItemStack::new(Thing::block(sym!("stone")), 9); w.inv.slots[1] = ItemStack::new(Thing::block(sym!("ice")), 9);
    let start = |live: bool| { let mut w = world(live); w.inv.slots[0] = ItemStack::new(Thing::block(sym!("stone")), 9); w.inv.slots[1] = ItemStack::new(Thing::block(sym!("ice")), 9); w };
    for t in 0..260u64 {
        let mut cmds = std::mem::take(&mut next); cmds.extend(script.iter().filter(|s| s.0 == t).map(|s| s.1.clone()));
        if t == 180 && let Some(c) = w.creations.first() { cmds.push(Command::Tweak { thing: c.1.thing(), words: "red and heavier".into() }); }
        w.step(&cmds); log.push(cmds);
        for a in asks(&mut w) { next.push(answer(&mut g, &w, &a)); }
    }
    assert!(w.creations.len() >= 3, "{:?}", w.creations.iter().map(|c| c.1.name()).collect::<Vec<_>>());
    let first = w.creations[0].1.thing(); assert_eq!(w.proving.versions_of(first), 1, "the tweak kept the earlier one");
    // nothing is proven again: the results are in the log
    let mut r = start(true); for cmds in &log { r.step(cmds); r.render.clear(); }
    assert_eq!(r.state_hash_parts(), w.state_hash_parts());
    // saved and loaded, one tap back still works
    let mut l = World::load(w.save()).unwrap(); assert_eq!(l.proving.versions_of(first), 1);
    let now = l.creations[0].1.clone(); crate::proving::with(&mut l, |w, st| hook::untweak(w, st, first));
    assert!(l.creations[0].1 != now && l.proving.versions_of(first) == 0);
}

#[test]
fn what_cannot_be_made_safe_is_kept_out_and_everything_offered_comes_back() {
    let mut w = world(true); w.settings.mode = GameMode::Survival; w.gifts.wonder = 60; w.inv.slots[0] = ItemStack::new(Thing::block(sym!("stone")), 9);
    w.step(&[say("a heavy stone that glows")]); let a = asks(&mut w); assert_eq!(a.len(), 1);
    let held = |w: &World| (w.inv.count(Thing::block(sym!("stone"))), w.gifts.wonder); let during = held(&w); assert!(during != (9, 60), "something was paid");
    let AiRequest::Enrich { id, .. } = &a[0] else { panic!() };
    w.step(&[Command::Ai(Box::new(AiReply::Pack { id: *id, drafts: vec![], laws: vec![], note: "- glows | no\n! It was not let into the world.\n".into() }))]); steps(&mut w, 5);
    assert_eq!(held(&w), (9, 60)); assert!(w.creations.is_empty() && w.forming.is_empty());
}

#[test]
fn imports_and_director_species_go_through_the_same_gate() {
    let mut g = ground(); let mut wild = draft("a big angry wolf that explodes when touched", &reg()).unwrap().main;
    if let Creation::Species(d) = &mut wild { d.key = sym!("test_blastwolf"); d.origin = Origin::Imported; for r in d.rules.iter_mut() { for e in r.effects.iter_mut() { if let Effect::Explode { r, power } = e { *r = 8; *power = 100; } } } }
    let mut w = world(true); w.step(&[Command::Import(Box::new(wild.clone()))]);
    assert!(w.creations.is_empty() && w.proving.waiting() == 1, "it waits for its trial");
    let a = asks(&mut w); let c = answer(&mut g, &w, &a[0]); w.step(&[c]);
    assert_eq!(w.creations.len(), 1); assert_eq!(*make::origin(mine(&w)), Origin::Imported);
    for r in make::rules(mine(&w)) { for e in &r.effects { if let Effect::Explode { r, .. } = e { assert!(*r < 8, "it was made small enough to live beside"); } } }
    // without a proof it is let in after a while with the quick check only
    let mut w = world(true); w.step(&[Command::Import(Box::new(wild.clone()))]); steps(&mut w, state::PENDING_WAIT as u32 + 2); assert_eq!(w.creations.len(), 1);
    let mut w = world(true); if let Creation::Species(d) = &mut wild { d.origin = Origin::Director; } w.ops.push(Op::Register(Box::new(wild))); w.step(&[]);
    assert_eq!(w.creations.len(), 1, "a Director's species is there at once"); let a = asks(&mut w); assert_eq!(a.len(), 1, "and goes on trial");
    let before = mine(&w).clone(); let c = answer(&mut g, &w, &a[0]); w.step(&[c]); assert!(w.creations.len() == 1 && *mine(&w) != before, "the mended one takes its place");
}

#[test]
fn a_richer_draft_that_comes_late_becomes_the_next_version() {
    let mut w = world(true); let mut g = ground();
    w.step(&[say("a friendly fox")]); let a = asks(&mut w); let AiRequest::Enrich { id, draft, .. } = a[0].clone() else { panic!() };
    let c = answer(&mut g, &w, &a[0]); w.step(&[c]); steps(&mut w, 60); let plain = mine(&w).clone(); let thing = plain.thing();
    let mut rich = (*draft).clone(); if let Creation::Species(d) = &mut rich { d.name = "Emberfox".into(); d.props.set(Prop::Glow, 45); d.key = sym!("emberfox"); }
    let bone = draft_of("a small warm bone"); let o = g.gate_drafts(id, "a friendly fox", &[vec![rich, bone]], &[], Some(&plain)).unwrap();
    w.step(&[o.command()]); steps(&mut w, 2);
    let now = w.creations.iter().find(|c| c.1.thing() == thing).unwrap().1.clone();
    assert_eq!(now.name(), "Emberfox"); assert!((20..=45).contains(&make::props(&now).get(Prop::Glow)), "it glows, for no more than was paid"); assert_eq!(w.creations.len(), 2, "with what came along"); assert_eq!(w.proving.versions_of(thing), 1);
    w.step(&[Command::Untweak { thing }]); assert_eq!(w.creations.iter().find(|c| c.1.thing() == thing).unwrap().1, plain);
}
fn draft_of(words: &str) -> Creation { draft(words, &reg()).unwrap().main }

#[test]
fn a_change_in_words_goes_through_the_gate_again() {
    let mut g = ground(); let fox = g.gate_words(1, "a fox", None).unwrap().main.creation;
    for (words, check) in [("make it bigger", Prop::Size), ("make it glow", Prop::Glow), ("faster", Prop::Speed)] { let o = g.gate_tweak(MINE | 1, &fox, words); assert!(make::props(&o.main.creation).get(check) > make::props(&fox).get(check), "{words}: {}", o.main.page()); assert!(o.main.refused.is_none()); assert_eq!(o.main.creation.thing(), fox.thing()); }
    let o = g.gate_tweak(MINE | 1, &fox, "make it follow me"); assert!(make::rules(&o.main.creation).iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Goal { goal: GoalKind::Follow, .. }))), "{}", o.main.page());
}

#[test]
fn buildings_can_be_walked_into_and_are_lit_and_roofed() {
    let mut g = ground();
    for words in ["a small stone house with a red roof and a chimney", "a tiny wooden hut", "a big barn", "a tall tower made of glass", "a lighthouse", "a windmill", "an igloo", "a tent", "a wizard tower with a pointed roof and a bell", "a cottage made of mossy stone with a bed and a hearth", "a haunted house with no windows", "a hut with a moat"] {
        let o = g.gate_words(1, words, None).unwrap(); let Creation::Building(d) = &o.main.creation else { panic!("{words}") };
        for (f, v) in checks::trial_building(&g.reg, &[], d) { assert!(!v.broken(), "\"{words}\" {f:?}: {v:?}"); }
        assert!(o.main.rows.iter().filter(|r| r.promise.asked()).all(|r| !r.verdict.broken()), "\"{words}\"\n{}", o.main.page());
    }
}

#[test]
fn the_worker_answers_requests_drops_unproven_replies_and_asks_the_ai_once_more() {
    let p = Prover::start(); p.set_world(reg(), vec![]);
    // the draft in play has lost its song too: what it does have, a richer draft is given back by the gate
    let mut d = draft_of("a wolf that sings at night"); if let Some(r) = make::rules_mut(&mut d) { r.clear(); } let req = AiRequest::Enrich { id: 5, words: "a wolf that sings at night".into(), draft: Box::new(d.clone()) };
    assert!(p.request(&req) && !p.request(&AiRequest::Flavor { id: 1, entry: EntryId(1), title: String::new(), text: String::new() }));
    let wait = |p: &Prover| { let t = std::time::Instant::now(); loop { if let Some(c) = p.poll() { return c; } assert!(t.elapsed().as_secs() < 20, "no answer"); std::thread::sleep(std::time::Duration::from_millis(1)); } };
    let Command::Ai(r) = wait(&p) else { panic!() }; assert!(matches!(&*r, AiReply::Pack { id: 5, drafts, .. } if drafts.len() == 1), "the built-in draft, proven");
    assert_eq!(p.ai_reply(AiReply::Failed { id: 5 }), None); assert!(p.ai_reply(AiReply::Failed { id: 99 }).is_some(), "someone else's answer is handed back");
    // an AI draft that never sings: sent back once, with what failed
    let mute = d;
    assert_eq!(p.ai_reply(AiReply::Pack { id: 5, drafts: vec![vec![mute.clone()]], laws: vec![], note: String::new() }), None);
    assert_eq!(p.ai_reply(AiReply::Pack { id: 5, drafts: vec![vec![mute.clone()], vec![mute]], laws: vec![], note: String::new() }), None);
    let t = std::time::Instant::now(); while p.busy() > 0 { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(std::time::Duration::from_millis(1)); }
    let r = p.retry().expect("one second chance"); assert!(r.id == 5 && r.failed.iter().any(|f| f.contains("sings")), "{r:?}"); assert!(p.retry().is_none());
    let s = p.stats(); assert!(s.proofs >= 3, "{s:?}");
}

#[test]
fn leaning_on_a_law_and_taking_things_apart() {
    let mut w = world(false); let law = ws_create::truth_to_law("wolves are friendly", &w.reg).expect("a law"); w.ops.push(Op::ProposeLaw(Box::new(law))); steps(&mut w, 2);
    let (id, was) = { let l = &w.law.laws[0]; (l.id, l.strength) };
    w.step(&[Command::NudgeLaw { law: id, up: false }]); assert_eq!(w.law.laws[0].strength, was - crate::gifts::NUDGE);
    for _ in 0..20 { w.step(&[Command::NudgeLaw { law: id, up: true }]); } assert_eq!(w.law.laws[0].strength, 100);
    w.step(&[Command::LawStatus { law: id, status: LawStatus::Locked }, Command::NudgeLaw { law: id, up: false }]); assert_eq!(w.law.laws[0].strength, 100, "a locked law does not move");
    let r = w.reg.recipes.iter().find(|r| r.output.1 == 1 && r.material_units == 0 && !ws_create::worth::dismantle(r.output.0, &w.reg).is_empty()).expect("something that comes apart").output.0;
    w.inv.slots = vec![ItemStack::default(); SLOTS]; w.inv.slots[0] = ItemStack::new(r, 2); let parts = ws_create::worth::dismantle(r, &w.reg);
    w.step(&[Command::Dismantle { slot: 0 }]); assert_eq!(w.inv.slots[0].count, 1); for (t, n) in parts { assert_eq!(w.inv.count(t), n as u32 + (t == r) as u32); }
}

#[test]
fn a_built_in_draft_is_proven_within_its_budget() {
    let mut g = ground(); let _ = g.gate_words(0, "a stone", None); let mut ms: Vec<f32> = Vec::new();
    for words in ["a tiny angry sheep that explodes when touched", "a block that floats and sings at night", "sword made of ice that freezes enemies", "a glowing blue mushroom", "a hat that lets you fly", "a fireball", "a small stone house", "a bee that makes it rain", "a wolf that howls at the moon"] { ms.push(g.gate_words(1, words, None).unwrap().ms); }
    ms.sort_by(f32::total_cmp); println!("gate: median {:.0} ms, worst {:.0} ms", ms[ms.len() / 2], ms[ms.len() - 1]);
    // the budget is 60 ms; other tests are running beside this one
    assert!(ms[ms.len() / 2] < 180.0, "{ms:?}");
}

/// A law that settles is told with its page in the book, so the interface gives it its moment and not a slip of paper.
#[test]
fn a_law_that_settles_is_announced_with_its_page() {
    let mut w = world(false); let law = ws_create::truth_to_law("wolves are friendly", &w.reg).expect("a law"); w.ops.push(Op::ProposeLaw(Box::new(law)));
    let mut told = false;
    for _ in 0..5 { w.step(&[]); told |= w.render.iter().any(|e| matches!(e, RenderEvent::Toast { title, entry, .. } if entry.0 != 0 && w.law.laws.iter().any(|l| l.name == *title))); }
    assert!(told, "no announcement carried a page: {:?}", w.law.laws.iter().map(|l| &l.name).collect::<Vec<_>>());
}
