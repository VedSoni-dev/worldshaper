//! The mystery, the errands and the echoes in the real world: noticed, answered, saved, ended.
use ws_law::story::{defs::story_lib, pages::{page_of, Where}, Card, Stage};
use ws_sim::World;
use ws_types::*;

fn world() -> World { let mut w = World::new(WorldSettings { powers: Powers::Given, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); run(&mut w, 5); w }
fn step(w: &mut World, c: &[Command]) { while !w.ready() { w.pump_sync(); } w.advance(c); }
fn run(w: &mut World, n: u32) { for _ in 0..n { step(w, &[]); } }
fn go(w: &mut World, x: f32, y: f32, z: f32) { step(w, &[Command::Teleport { x, y, z }]); run(w, 30); }
fn folk(w: &World, key: &str) -> EntityId { let k = Sym::new(key); EntityId(*w.villager_keys.iter().find(|v| *v.1 == k).expect(key).0) }
fn beside(w: &mut World, id: EntityId) { let p = w.ents.get(id).expect("alive").pos; step(w, &[Command::Teleport { x: p.x + 0.8, y: p.y + 0.1, z: p.z }]); }
fn hold(w: &mut World, slot: usize, t: Thing, n: u16) { w.inv.slots[slot] = ItemStack::new(t, n); w.inv.touch(); }
fn page(leaf: Sym) -> Thing { Thing::item(page_of(leaf)) }
fn spot(w: &World, leaf: Sym) -> Where { w.story.page(leaf).expect("issued").place }
fn hud(w: &World) -> std::sync::Arc<HudView> { let mut s = Snapshot::default(); w.snapshot(&mut s); s.hud }

#[test]
fn a_card_is_found_tied_and_shown() {
    let mut w = world();
    go(&mut w, -17.5, 101.1, -92.5); run(&mut w, 200); // a spare chair by the west wall
    assert!(w.story.has(sym!("empty_chair")), "cards {:?}", w.story.cards);
    // the grace is sung to the same gap
    w.story.cards.push(Card { key: sym!("grace"), tick: 1 });
    step(&mut w, &[Command::LinkClues { a: sym!("grace"), b: sym!("empty_chair") }]); run(&mut w, 2);
    let h = hud(&w); let c = h.clues.iter().find(|c| c.key == sym!("empty_chair")).expect("on the page"); assert_eq!(c.links, vec![sym!("grace")]);
    assert!(h.clues.iter().any(|c| c.sketch.is_none() && c.links.len() == 2 && c.text.contains("chair")), "the line beside the thread");
    // a wrong thread ties nothing; three wrong ones earn a hint
    for _ in 0..3 { step(&mut w, &[Command::LinkClues { a: sym!("grace"), b: sym!("nonsense") }]); } assert_eq!(w.story.links.len(), 1);
}
#[test]
fn an_errand_opens_by_itself_and_ends_by_facts() {
    let mut w = world(); w.time.clock = 6000;
    let pip = folk(&w, "pip"); let mut got = false;
    for _ in 0..900 { if w.ents.get(pip).is_none() { break; } beside(&mut w, pip); run(&mut w, 19); if w.story.errands.open.iter().any(|o| o.who == sym!("pip")) { got = true; break; }
    if w.tick > 60_000 { break; } }
    assert!(got, "Pip never asked anything of somebody who stood next to her for an hour");
    let q = hud(&w).quests.iter().find(|q| q.from == "Pip Venn").cloned().expect("in the ribbon"); assert!(q.steps.len() >= 2 && !q.text.is_empty());
    step(&mut w, &[Command::PinQuest(q.key)]); run(&mut w, 2); assert!(hud(&w).quests[0].pinned, "a pinned errand comes first");
    let (story, echo) = (w.story.state_hash(), w.echo.state_hash()); let l = World::load(w.save()).expect("loads"); assert_eq!((l.story.state_hash(), l.echo.state_hash()), (story, echo));
    step(&mut w, &[Command::DropQuest(q.key)]); run(&mut w, 2); assert!(!hud(&w).quests.iter().any(|x| x.key == q.key && !x.done));
}
/// Nine leaves in the pack, the book open on its desk: the question, and each of its three answers.
fn hearing() -> (World, BlockPos) {
    let mut w = world(); for (i, c) in story_lib().leaves().enumerate() { w.story.cards.push(Card { key: c.key, tick: 1 }); w.story.issue(c.key, BlockPos::default(), 1); hold(&mut w, 9 + i, page(c.key), 1); }
    run(&mut w, 1200); assert_eq!(w.story.act, 3);
    let p = w.generator.story_place(sym!("the_struck_page")).expect("the great book"); go(&mut w, p.x as f32 + 2.5, p.y as f32 + 1.0, p.z as f32 + 4.5);
    w.player.flying = true; let mut n = 0; while w.story.hearing.stage != Stage::Question { run(&mut w, 20); n += 1; assert!(n < 1200, "the Hearing never came to its question: {:?}", w.story.hearing); }
    run(&mut w, 200); (w, p)
}
fn ended(w: &World, key: &str, law: &str) {
    assert_eq!(w.story.ending, Sym::new(key)); assert!(w.law.active().any(|l| l.key == Sym::new(law) && l.cause.kind == CauseKind::Setting), "{law} is not in the book");
    let e = story_lib().ending(Sym::new(key)).expect("ending"); assert!(w.law.history.iter().any(|h| h.title == e.title && h.weight == 100)); assert!(w.law.history.iter().filter(|h| h.title.ends_with("witness")).count() == 3);
}
#[test]
fn the_three_endings() {
    let (mut w, p) = hearing();
    let trays = (-30..=30).flat_map(|x| (-30..=30).map(move |z| (x, z))).filter(|(x, z)| (0..10).any(|y| w.def_at(p.offset(*x, y, *z)).key == sym!("candle") && w.def_at(p.offset(*x, y - 1, *z)).key == sym!("tally_tray"))).count(); assert_eq!(trays, 9, "a candle for each leaf");
    let saved = w.save();
    // share: the book in another's hands, at home
    let sela = folk(&w, "sela"); go(&mut w, 0.0, 102.0, -70.0); hold(&mut w, 8, Thing::item(sym!("history_book")), 1); beside(&mut w, sela); step(&mut w, &[Command::Give { to: sela, slot: 8, count: 1 }]); run(&mut w, 100); ended(&w, "share", "story.end_shared"); run(&mut w, 100);
    // keep: two blocks set on the page; one alone is only a warning
    let mut w = World::load(saved.clone()).expect("loads"); run(&mut w, 5); let at = BlockPos::from_vec(w.player.pos);
    w.emit(at, EntityId::PLAYER, EventKind::BlockPlaced { block: sym!("plank") }); run(&mut w, 3); assert!(w.story.ending.is_none(), "a dropped torch does not end an age");
    w.emit(at, EntityId::PLAYER, EventKind::BlockPlaced { block: sym!("plank") }); run(&mut w, 60); ended(&w, "keep", "story.end_kept");
    // strike: the red banner torn, and the chairs of Wrenfold carried out
    let mut w = World::load(saved).expect("loads"); run(&mut w, 5); for _ in 0..2 { w.emit(at, EntityId::PLAYER, EventKind::BlockBroken { block: sym!("wool_red") }); run(&mut w, 3); } run(&mut w, 60); ended(&w, "strike", "story.end_struck");
    let chair = |w: &World| (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))).filter(|(x, z)| w.def_at(BlockPos::new(-18 + x, 101, -93 + z)).key == sym!("chair")).count();
    go(&mut w, -13.5, 101.1, -96.0); run(&mut w, 200); let fresh = { let mut f = world(); go(&mut f, -13.5, 101.1, -96.0); chair(&f) }; assert!(chair(&w) < fresh, "{} chairs, {fresh} before", chair(&w));
    let k = (0..40).filter(|y| w.def_at(BlockPos::new(3, 100 + y, 3)).key == sym!("standing_stone")).count(); assert_eq!(k, 3, "the uncut stone on the knoll");
}
/// Somebody dies unseen; in time it is at the player's door, and can be answered kindly.
#[test]
fn a_death_comes_back() {
    let mut w = world(); let dov = folk(&w, "dov"); let at = BlockPos::from_vec(w.ents.get(dov).unwrap().pos);
    go(&mut w, at.x as f32, at.y as f32 + 0.1, at.z as f32 + 1.0); let p = w.pos_of(dov).unwrap(); step(&mut w, &[Command::Teleport { x: p.x + 1.0, y: p.y, z: p.z }]);
    w.hurt(dov, 1000, DamageKind::Blunt, EntityId::PLAYER); run(&mut w, 5);
    let s = w.echo.stories().iter().find(|s| s.deed == ws_law::echo::defs::Deed::KilledPerson).expect("a seed"); assert!(!s.line.is_empty() && s.line.contains("Dov Karsh"), "{}", s.line);
    assert!(!w.law.history.iter().any(|h| h.text.contains(&s.line)), "the book gives nothing away yet");
}
/// Every Leaf can be taken out of its box by somebody standing beside it (digging a way in is allowed, magic is not).
#[test]
fn every_leaf_can_be_had() {
    let mut w = world(); let mut e = Vec::new();
    for c in story_lib().leaves() {
        let Some(at) = w.generator.story_block(c.key, sym!("strongbox")) else { e.push(format!("{}: no box", c.key)); continue };
        go(&mut w, at.x as f32 + 1.5, at.y as f32, at.z as f32 + 0.5); assert_eq!(w.def_at(at).key, sym!("strongbox"), "{}", c.key);
        // the free cell beside it, if there is one
        let free = [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)].iter().flat_map(|(x, z)| [0, 1, -1].map(|y| at.offset(*x, y, *z))).find(|p| !w.solid(*p) && !w.solid(p.up()));
        let Some(f) = free else { e.push(format!("{}: walled in by {:?}", c.key, [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, z)| w.def_at(at.offset(x, 0, z)).key))); continue };
        w.player.hp = w.player.hp_max; w.player.dead = false; let mut got = false;
        for _ in 0..12 { step(&mut w, &[Command::Teleport { x: f.x as f32 + 0.5, y: f.y as f32, z: f.z as f32 + 0.5 }]); let d = at.center() - w.player.eye_pos(); let look = Command::Move(MoveInput { yaw: d.x.atan2(-d.z), pitch: (d.y / d.length()).asin(), ..Default::default() }); step(&mut w, &[look]); step(&mut w, &[Command::Use]); if w.player.crate_open.is_some() { got = true; break; }
            // something in the way that a pick would get through
            if let Some((q, _)) = w.player.target && q != at && w.bprops(q).get(Prop::Hard) < 60 { w.set_block(q, BlockId::AIR); } run(&mut w, 5); }
        if !got { e.push(format!("{}: cannot open from {f:?}, looking at {:?}", c.key, w.player.target.map(|t| w.def_at(t.0).key))); continue; }
        // the page itself lies in the box; taking it is finding it
        let t = page(c.key); let Some(slot) = w.chests.get(&at).and_then(|b| b.slots.iter().position(|s| s.thing == t && !s.is_empty())) else { e.push(format!("{}: opened, but no page", c.key)); continue };
        run(&mut w, 100); if w.story.has(c.key) { e.push(format!("{}: found without being taken", c.key)); }
        w.inv.slots[8] = ItemStack::default(); step(&mut w, &[Command::CrateMove { crate_at: at, from_crate: true, slot: slot as u8, count: 1 }]); run(&mut w, 700);
        if w.inv.count(t) != 1 || !w.story.has(c.key) { e.push(format!("{}: {} in the pack, known {}", c.key, w.inv.count(t), w.story.has(c.key))); }
        w.inv.slots.iter_mut().filter(|s| s.thing == t).for_each(|s| *s = ItemStack::default()); // the pack must not fill up
    }
    assert!(e.is_empty(), "{}", e.join("\n"));
}
/// A Leaf is a thing: held, dropped, hidden, given away, asked for, thrown where nobody can get it; and there is only ever one.
#[test]
fn a_page_can_be_held_lost_hidden_and_given() {
    let mut w = world(); let leaf = sym!("leaf_heat"); let t = page(leaf); assert!(w.reg.exists(t));
    w.story.cards.push(Card { key: leaf, tick: 1 }); assert!(w.story.issue(leaf, BlockPos::default(), 1) && !w.story.issue(leaf, BlockPos::default(), 2), "one of each");
    go(&mut w, 3.0, 102.0, -70.0); hold(&mut w, 8, t, 1); run(&mut w, 40); assert_eq!(spot(&w, leaf), Where::Pack);
    step(&mut w, &[Command::DropSlot { slot: 8, all: true }]); run(&mut w, 12); w.player.pos.x += 9.0; run(&mut w, 110); assert_eq!(spot(&w, leaf), Where::Ground);
    // it does not rot away where it lies, and it is there after a save
    let mut w = World::load(w.save()).expect("loads"); run(&mut w, 110); assert_eq!(spot(&w, leaf), Where::Ground);
    let id = w.ents.list.iter().find(|e| e.alive && e.stack.thing == t).expect("lying there").id; w.ents.get_mut(id).unwrap().alive = false; hold(&mut w, 8, t, 1); run(&mut w, 40); assert_eq!(spot(&w, leaf), Where::Pack);
    // given away: they say something, keep it, and give it back when they are asked
    let sela = folk(&w, "sela"); beside(&mut w, sela); step(&mut w, &[Command::Give { to: sela, slot: 8, count: 1 }]); run(&mut w, 30); assert!(matches!(spot(&w, leaf), Where::With(id, _) if id == sela), "{:?}", spot(&w, leaf)); assert_eq!(w.inv.count(t), 0);
    beside(&mut w, sela); step(&mut w, &[Command::Say { to: sela, words: "May I have the page back?".into() }]); run(&mut w, 40); assert_eq!(w.inv.count(t), 1); assert_eq!(spot(&w, leaf), Where::Pack);
    // gone altogether: a day later it has come ashore somewhere it can be found
    w.inv.slots.iter_mut().filter(|s| s.thing == t).for_each(|s| *s = ItemStack::default()); w.inv.touch(); run(&mut w, 110); assert_eq!(spot(&w, leaf), Where::Lost);
    let far = w.settings.ticks_per_day(); go(&mut w, 120.0, 108.0, 41.0); w.player.flying = true; w.player.vel = glam::Vec3::ZERO; for _ in 0..(far / 100 + 6) { run(&mut w, 100); if spot(&w, leaf) == Where::Ground { break; } }
    assert_eq!(spot(&w, leaf), Where::Ground, "nothing is lost for good");
}
