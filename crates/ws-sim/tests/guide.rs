//! Help for beginners, end to end in the sim: notes for a newcomer, deeds retiring them, ideas, rescues, the pit stair.
use ws_sim::guide::Deed;
use ws_sim::World;
use ws_types::*;

fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn world(s: WorldSettings) -> World { let mut w = World::new(s, &PlayerProfile::default()); settle(&mut w); w.advance(&[]); w }
fn quiet() -> WorldSettings { WorldSettings { villager_count: 0, creature_pct: 0, weather: WeatherMode::Off, ai_enabled: false, ..Default::default() } }
/// (key, text) of every guide note sent since the last call, and the keys retired.
fn notes(w: &mut World) -> (Vec<(String, String)>, Vec<String>) {
    let mut ev = Vec::new(); w.render_events(&mut ev);
    let (mut said, mut done) = (Vec::new(), Vec::new());
    for e in ev { if let RenderEvent::Toast { title, text, icon, .. } = e { match icon.as_str() { "guide" => said.push((title, text)), "guide_done" => done.push(title), _ => {} } } }
    (said, done)
}
fn run(w: &mut World, ticks: u64, cmds: &[Command]) { for _ in 0..ticks { settle(w); w.advance(cmds); } }

#[test]
fn a_newcomer_who_stands_still_is_told_how_to_move_and_then_left_in_peace() {
    let mut w = world(quiet());
    run(&mut w, 200, &[]);
    let (said, _) = notes(&mut w);
    assert_eq!(said.first().map(|s| s.0.as_str()), Some("p_look"), "{said:?}");
    let parts: Vec<&str> = said[0].1.split('\u{1F}').collect();
    assert_eq!(parts.len(), 4, "text, short, icon, pri: {:?}", said[0].1);
    assert!(parts[0].contains("{Look}") && parts[0].contains("{Move}") && !parts[1].is_empty());
    // ten idle minutes: a handful of notes, never a stream
    run(&mut w, 6000, &[]);
    let (said, _) = notes(&mut w);
    eprintln!("{:#?}", said.iter().map(|s| s.0.clone()).collect::<Vec<_>>());
    assert!(said.len() <= 9, "{} notes in five idle minutes: {said:?}", said.len());
    assert!(said.iter().filter(|s| s.0 == "p_look").count() <= 2 && said.iter().filter(|s| s.0.starts_with("rescue")).count() <= 3, "{said:?}");
}

#[test]
fn doing_the_thing_retires_its_note_and_is_never_asked_again() {
    let mut w = world(quiet());
    let yaw = w.player.yaw;
    run(&mut w, 120, &[]);
    assert!(notes(&mut w).0.iter().any(|s| s.0 == "p_look"));
    run(&mut w, 80, &[Command::Move(MoveInput { dir: [0.0, 1.0], yaw, ..Default::default() })]);
    assert!(w.guide.did(Deed::Moved));
    let (_, done) = notes(&mut w);
    assert!(done.iter().any(|k| k == "p_look"), "{done:?}");
    run(&mut w, 1500, &[]);
    assert!(notes(&mut w).0.iter().all(|s| s.0 != "p_look"));
}

#[test]
fn looking_at_a_tree_says_exactly_that_and_felling_it_earns_one_kind_word() {
    let mut w = world(quiet());
    // find a trunk near the knoll and stand in front of it
    let at = BlockPos::from_vec(w.player.pos); let reg = w.registry().clone(); let mut trunk = None;
    'find: for r in 1..96i32 { for dz in -r..=r { for dx in -r..=r { if dx.abs().max(dz.abs()) != r { continue; } let (x, z) = (at.x + dx, at.z + dz); let Some(top) = w.stand_y(x, z) else { continue };
        // the lowest trunk block of the column, with open ground two blocks south of it
        let mut base = None; for y in (top - 34..=top).rev() { if reg.tags(Thing::block(w.def_at(BlockPos::new(x, y, z)).key)).iter().any(|t| t.as_str() == "trunk") { base = Some(y); } }
        let open = |w: &World, y: i32, z: i32| !w.solid(BlockPos::new(x, y, z)) && !w.solid(BlockPos::new(x, y + 1, z));
        if let Some(y) = base && w.solid(BlockPos::new(x, y - 1, z + 2)) && open(&w, y, z + 2) && open(&w, y, z + 1) { trunk = Some(BlockPos::new(x, y, z)); break 'find; } } } }
    let Some(t) = trunk else { panic!("no tree within 96 blocks of the start") };
    // stand two blocks south of it, looking north at the trunk
    let feet = t.y;
    run(&mut w, 2, &[Command::Teleport { x: t.x as f32 + 0.5, y: feet as f32, z: t.z as f32 + 2.5 }]);
    let look = Command::Move(MoveInput { yaw: 0.0, pitch: ((t.y as f32 + 0.5) - (feet as f32 + 1.6)).atan2(2.0), ..Default::default() });
    run(&mut w, 80, &[look.clone()]);
    assert!(w.player.target.is_some_and(|x| reg.tags(Thing::block(w.def_at(x.0).key)).iter().any(|t| t.as_str() == "trunk")), "not looking at the trunk: {:?}", w.player.target.map(|x| w.def_at(x.0).key));
    let (said, _) = notes(&mut w);
    assert!(said.iter().any(|s| s.0 == "dig_wood" && s.1.starts_with("That's wood. Hold {Dig}")), "{said:?}");
    for _ in 0..600 { settle(&mut w); w.advance(&[look.clone(), Command::Dig(true)]); if w.guide.did(Deed::Wood) { break; } }
    assert!(w.guide.did(Deed::Wood), "the trunk never gave");
    run(&mut w, 3, &[look.clone(), Command::Dig(false)]);
    let (said, done) = notes(&mut w);
    assert!(done.iter().any(|k| k == "dig_wood") && done.iter().any(|k| k == "p_wood"), "{done:?}");
    assert!(said.iter().any(|s| s.0 == "pr_wood"), "{said:?}");
}

#[test]
fn asking_gives_three_different_ideas_and_asking_again_turns_the_list() {
    let mut w = world(WorldSettings::default());
    run(&mut w, 60, &[]);
    let mut snap = Snapshot::default(); w.snapshot(&mut snap);
    assert!(snap.hud.ideas.is_empty());
    run(&mut w, 1, &[Command::AskHelp]);
    w.snapshot(&mut snap);
    let first = snap.hud.ideas.clone();
    assert_eq!(first.len(), 3, "{first:?}");
    for i in &first { let (icon, text) = i.split_once('|').expect("icon|text"); assert!(!text.is_empty() && text.len() < 220 && !text.contains("{goal") && !text.contains("{tree"), "{i}"); let _ = icon; }
    assert!(first[0] != first[1] && first[1] != first[2] && first[0] != first[2]);
    // a newcomer with planks, torches and bread: something to make, somebody to meet
    assert!(first.iter().any(|i| i.contains("tree") || i.contains("axe") || i.contains("chert")), "{first:?}");
    run(&mut w, 1, &[Command::AskHelp]);
    w.snapshot(&mut snap);
    assert_eq!(snap.hud.ideas.len(), 3);
    assert_ne!(snap.hud.ideas, first, "asking again gave the same three");
    assert!(w.guide.did(Deed::Asked));
}

#[test]
fn a_hungry_player_is_told_to_eat_first() {
    let mut w = world(quiet());
    w.player.food = 20_000;
    run(&mut w, 1, &[Command::AskHelp]);
    let mut snap = Snapshot::default(); w.snapshot(&mut snap);
    assert!(snap.hud.ideas[0].starts_with("item:bread|Eat."), "{:?}", snap.hud.ideas);
    run(&mut w, 300, &[]);
    assert!(notes(&mut w).0.iter().any(|s| s.0 == "hungry" || s.0 == "p_food"));
}

#[test]
fn a_lost_minute_brings_someone_running() {
    let mut w = world(WorldSettings { weather: WeatherMode::Off, ai_enabled: false, ..Default::default() });
    let yaw = w.player.yaw;
    // walk a little so the first step of the path is done, then stand about
    run(&mut w, 60, &[Command::Move(MoveInput { dir: [0.0, 1.0], yaw, ..Default::default() })]);
    let mut called = None; let mut bubbles = 0;
    for t in 0..2600u64 {
        settle(&mut w); w.advance(&[]);
        let mut ev = Vec::new(); w.render_events(&mut ev);
        for e in ev { match e { RenderEvent::Toast { title, icon, .. } if icon.as_str() == "guide" && (title.starts_with("rescue") || title == "p_pip") => { called.get_or_insert((t, title)); } RenderEvent::Bubble { .. } => bubbles += 1, _ => {} } }
        if called.is_some() && w.guide.helper.is_none() && t > 1400 { break; }
    }
    let (t, key) = called.expect("nobody came in two minutes");
    assert!((500..=1500).contains(&t), "{key} at tick {t}");
    assert!(bubbles >= 1, "nobody shouted");
}

#[test]
fn a_pit_grows_steps() {
    let mut w = world(quiet());
    let at = BlockPos::from_vec(w.player.pos);
    for dy in 1..=4 { w.set_block(at.offset(0, -dy, 0), BlockId::AIR); }
    run(&mut w, 40, &[]);
    let deep = w.player.pos.y;
    assert!(deep < at.y as f32 - 3.0, "did not fall in: {deep}");
    let yaw = w.player.yaw; let mut said = false;
    for t in 0..500 { settle(&mut w); w.advance(&[Command::Move(MoveInput { yaw, jump: t % 12 < 3, ..Default::default() })]); let n = notes(&mut w).0; if !n.is_empty() || t % 10 == 0 && t < 200 { eprintln!("t{t} y{} jumps{} pit{:?} stairs{} last_note{} tick{}", w.player.pos.y, w.guide.pit_jumps, w.guide.per.iter().find(|p| p.0.as_str() == "pit").map(|p| p.1), w.guide.stairs, w.guide.last_note, w.tick); } if n.iter().any(|s| s.0 == "pit") { said = true; break; } }
    assert!(said, "nobody noticed the pit");
    // land first: the note may come in the middle of a jump
    run(&mut w, 20, &[Command::Move(MoveInput { yaw, ..Default::default() })]);
    // one neighbour of the hole floor is now a step with air above it
    let floor = BlockPos::from_vec(w.player.pos + glam::Vec3::new(0.0, 0.2, 0.0));
    assert!(Face::SIDES.iter().any(|f| { let s = floor.step(*f); w.solid(s) && !w.solid(s.up()) && !w.solid(s.up().up()) }), "no step beside the hole floor");
}

#[test]
fn the_guide_is_saved_with_the_world() {
    let mut a = world(quiet());
    let yaw = a.player.yaw;
    run(&mut a, 200, &[Command::Move(MoveInput { dir: [0.0, 1.0], yaw, ..Default::default() })]);
    run(&mut a, 1, &[Command::AskHelp]);
    let parts = a.save(); let sections = a.take_dirty();
    let mut b = World::load(parts).expect("load"); b.restore_sections(sections); settle(&mut b);
    assert_eq!(a.guide, b.guide);
    run(&mut a, 300, &[]); run(&mut b, 300, &[]);
    assert_eq!(a.guide, b.guide);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn whoever_is_talked_to_stays_until_the_talk_is_over() {
    let mut w = world(WorldSettings { villager_count: 12, ..quiet() });
    let snap = |w: &World| { let mut s = Snapshot::default(); w.snapshot(&mut s); s };
    run(&mut w, 40, &[]);
    let id = snap(&w).ents.iter().find(|e| e.kind == EntKind::Villager).map(|e| e.id).expect("somebody lives here");
    let at = snap(&w).ents.iter().find(|e| e.id == id).unwrap().pos;
    run(&mut w, 2, &[Command::Teleport { x: at.x + 1.5, y: at.y, z: at.z }]);
    run(&mut w, 1, &[Command::Say { to: id, words: "hello".into() }]);
    run(&mut w, 200, &[]);
    let s = snap(&w); let e = s.ents.iter().find(|e| e.id == id).unwrap();
    assert!(s.hud.talk.is_some(), "the talk ended by itself"); assert!(e.pos.distance(s.player.pos) < 5.0, "walked off: {}", e.pos.distance(s.player.pos));
}
