//! Structures have somebody in them (casts.rs): the data is whole, places are peopled once, sleepers sleep, guards guard, the dead stay dead.
use ws_sim::{casts, World};
use ws_types::*;
use glam::Vec3;

fn world(mode: GameMode) -> World { let s = WorldSettings { mode, villager_count: 0, creature_pct: 100, director: DirectorKind::Silent, ai_enabled: false, weather: WeatherMode::Off, ..Default::default() }; World::new(s, &PlayerProfile::default()) }
fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn run(w: &mut World, n: u32, c: &[Command]) { for _ in 0..n { settle(w); w.player.hp = w.player.hp_max; w.advance(c); } }
fn go(w: &mut World, p: Vec3) { settle(w); w.advance(&[Command::Teleport { x: p.x, y: p.y, z: p.z }]); run(w, 5, &[]); }

#[test] fn the_cast_list_is_whole() {
    let b = casts::book(); let mut e = b.errors.clone(); let reg = &ws_content::content().registry;
    let tags: std::collections::BTreeSet<Sym> = reg.structures.iter().flat_map(|s| s.tags.iter().copied()).collect();
    for c in &b.casts {
        if !matches!(c.key.as_str(), "settlement" | "abandoned") && reg.structure(c.key).is_none() && !tags.contains(&c.key) { e.push(format!("{}: no such structure or tag", c.key)); }
        for (s, lo, hi, pct, _) in &c.who { if !reg.species_ix.contains_key(s) { e.push(format!("{}: no species {s}", c.key)); } if *hi < *lo || *hi == 0 || *pct == 0 || *hi > 6 { e.push(format!("{}: bad count for {s}", c.key)); } }
    }
    let with = reg.structures.iter().filter(|s| casts::record(reg, s.key).is_some()).count(); println!("{} records; {with} of {} structures can have somebody in them", b.casts.len(), reg.structures.len());
    assert!(e.is_empty(), "{}", e.join("\n")); assert!(with >= 60);
}

#[test] fn finds_are_peopled_once_and_keep_their_posts() {
    let mut w = world(GameMode::Creative); settle(&mut w); w.advance(&[]);
    // the nearest place of each of a dozen kinds, far out
    let want = ["kings_barrow", "counting_vault", "feast_hall", "great_door", "stone_labyrinth", "sunken_library", "border_gatehouse", "lever_vault", "roadside_inn", "last_gallery", "clay_legion_pit", "painted_tomb"];
    let mut spots: Vec<ws_gen::structures::Place> = Vec::new();
    'o: for r in 1..14i32 { for i in -r..=r { for j in -r..=r { if i.abs().max(j.abs()) != r { continue; } for p in w.generator.places_near(i * 700, j * 700, 495) { if want.contains(&p.key.as_str()) && !spots.iter().any(|s| s.key == p.key) { spots.push(p); if spots.len() == want.len() { break 'o; } } } } } }
    let mut peopled = 0; let mut posted = 0; let mut kept = 0;
    for p in &spots {
        go(&mut w, p.anchor.center() + Vec3::new(34.0, 30.0, 0.0)); run(&mut w, 1, &[Command::SetFly(true)]);
        for _ in 0..12 { run(&mut w, 40, &[]); w.player.pos = p.anchor.center() + Vec3::new(34.0, 30.0, 0.0); w.player.vel = Vec3::ZERO; if w.moves.casts.done.contains(&p.anchor) { break; } }
        assert!(w.moves.casts.done.contains(&p.anchor), "{} never looked at: dead {} at {:?} place {:?} todo {:?} out {} asked {:?}", p.key, w.player.dead, w.player.pos, p, w.moves.casts.todo, w.moves.casts.out.len(), w.moves.casts.asked);
        let Some(c) = w.moves.casts.out.get(&p.anchor).cloned() else { println!("{:<18} empty", p.key.as_str()); continue }; peopled += 1;
        for _ in 0..8 { run(&mut w, 40, &[]); w.player.pos = p.anchor.center() + Vec3::new(34.0, 30.0, 0.0); }
        let c2 = w.moves.casts.out.get(&p.anchor).unwrap().clone(); let mut line = String::new();
        for m in &c2.who { let e = w.entity(EntityId(m.id)); line += &format!("{} {:?}{} ", m.species, m.post, if e.is_none() { " (gone)" } else { "" }); if matches!(m.post, casts::Post::Asleep | casts::Post::Posted) { posted += 1; if let Some(e) = e && e.pos.distance(Vec3::from(m.at)) < 2.5 { kept += 1; } } }
        println!("{:<18} {line}", p.key.as_str());
        assert!(!c2.awake, "{} woke by itself", p.key); assert!(c2.who.len() >= c.who.len() && c2.who.len() <= casts::MAX_WHO);
    }
    println!("{peopled} of {} peopled; {kept} of {posted} at their posts", spots.len());
    assert!(spots.len() >= 9 && peopled * 10 >= spots.len() * 7); assert!(kept * 10 >= posted * 8, "{kept}/{posted}");
    // coming back does not make them again
    let p = spots.iter().find(|p| w.moves.casts.out.contains_key(&p.anchor)).unwrap(); let ids = |w: &World| w.moves.casts.out[&p.anchor].who.iter().map(|m| m.id).collect::<Vec<_>>(); let before = ids(&w);
    go(&mut w, p.anchor.center() + Vec3::new(600.0, 40.0, 0.0)); run(&mut w, 120, &[]); assert!(!w.moves.casts.out[&p.anchor].stored.is_empty(), "far bodies were not put away");
    go(&mut w, p.anchor.center() + Vec3::new(30.0, 30.0, 0.0)); run(&mut w, 120, &[]); assert_eq!(before, ids(&w)); assert!(w.moves.casts.out[&p.anchor].stored.is_empty());
}

#[test] fn walking_in_wakes_them_and_the_dead_stay_dead() {
    let mut w = world(GameMode::Survival); settle(&mut w); w.advance(&[]);
    let mut at = None; 'o: for r in 1..20i32 { for i in -r..=r { for j in -r..=r { if i.abs().max(j.abs()) != r { continue; } if let Some(p) = w.generator.places_near(i * 700, j * 700, 495).into_iter().find(|p| p.key.as_str() == "border_gatehouse") { at = Some(p); break 'o; } } } } let p = at.expect("no gatehouse");
    go(&mut w, p.anchor.center() + Vec3::new(30.0, 6.0, 0.0)); for _ in 0..20 { run(&mut w, 20, &[]); if w.moves.casts.done.contains(&p.anchor) { break; } }
    let Some(c) = w.moves.casts.out.get(&p.anchor).cloned() else { println!("nobody home on this seed"); return };
    let m = c.who.iter().find(|m| m.species.as_str() == "doorwarden").expect("no doorwarden").clone(); run(&mut w, 60, &[]);
    // a loud step inside, in front of it
    let e = w.entity(EntityId(m.id)).unwrap().pos; let eye = e + Vec3::Y * 1.8;
    let spot = (0..16).map(|i| { let a = i as f32 * 0.3927; e + Vec3::new(a.cos() * 2.6, 0.1, a.sin() * 2.6) }).find(|q| ws_sim::physics::box_free(&w, *q, 0.3, 1.8) && { let v = *q + Vec3::Y * 1.2 - eye; ws_sim::physics::raycast(&w, eye, v.normalize(), v.length(), false).is_none() }).expect("no room beside it");
    w.player.pos = spot; w.player.prev = w.player.pos;
    let mut hunting = false; for _ in 0..200 { run(&mut w, 1, &[Command::Move(MoveInput { dir: [0.3, 0.0], ..Default::default() })]); if w.ents.get(EntityId(m.id)).is_some_and(|e| e.target == EntityId::PLAYER) { hunting = true; break; } }
    run(&mut w, 12, &[]);
    assert!(w.moves.casts.out[&p.anchor].awake && hunting, "tick {} dead {} hp {} it let us walk in: awake {} me {:?} it {:?} place {p:?}", w.tick, w.player.dead, w.player.hp, w.moves.casts.out[&p.anchor].awake, w.player.pos, w.entity(EntityId(m.id)).map(|e| (e.pos, e.hp_pct)));
    for _ in 0..80 { w.hurt(EntityId(m.id), 60, DamageKind::Blunt, EntityId::PLAYER); run(&mut w, 11, &[]); if w.entity(EntityId(m.id)).is_none() { break; } }
    assert!(w.moves.casts.out.get(&p.anchor).is_none_or(|c| c.who.iter().any(|x| x.species == m.species && x.dead)), "death was not noticed");
    go(&mut w, p.anchor.center() + Vec3::new(700.0, 40.0, 0.0)); run(&mut w, 80, &[]); go(&mut w, p.anchor.center() + Vec3::new(30.0, 6.0, 0.0)); run(&mut w, 120, &[]);
    let n = w.ents.list.iter().filter(|e| e.species == m.species && p.lo.x - 8 < e.block_pos().x && e.block_pos().x < p.hi.x + 8).count(); assert_eq!(n, 0, "it came back from the dead");
}
