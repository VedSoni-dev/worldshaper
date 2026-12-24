//! A village looks after its own (src/village.rs): beasts put people down, not in the ground; only the player's story kills.
use glam::Vec3;
use ws_sim::World;
use ws_types::*;

fn world() -> World { let mut w = World::new(WorldSettings { powers: Powers::Given, ai_enabled: false, ..Default::default() }, &PlayerProfile::default()); run(&mut w, 40); w }
fn step(w: &mut World, c: &[Command]) { while !w.ready() { w.pump_sync(); } w.advance(c); }
fn run(w: &mut World, n: u32) { for _ in 0..n { w.player.hp = w.player.hp_max; w.player.food = 90_000; step(w, &[]); } }
fn folk(w: &World, key: &str) -> EntityId { let k = Sym::new(key); EntityId(*w.villager_keys.iter().find(|v| *v.1 == k).expect(key).0) }
fn alive(w: &World) -> usize { w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager).count() }
fn at(w: &mut World, id: EntityId, d: f32) { let p = w.ents.get(id).expect("alive").pos; step(w, &[Command::Teleport { x: p.x + d, y: p.y + 0.2, z: p.z }]); }
fn wolf(w: &mut World, p: Vec3) -> EntityId { ws_sim::spawn::spawn_creature(w, sym!("wolf"), p).expect("a wolf") }
fn maul(w: &mut World, who: EntityId) -> EntityId { let p = w.ents.get(who).unwrap().pos; let b = wolf(w, p + Vec3::new(2.0, 0.3, 0.0)); w.hurt(who, 500, DamageKind::Pierce, b); b }

#[test]
fn a_beast_puts_them_down_and_a_neighbour_comes() {
    let mut w = world(); let sela = folk(&w, "sela"); at(&mut w, sela, 12.0); let n = alive(&w); let b = maul(&mut w, sela);
    assert_eq!(alive(&w), n); assert_eq!(w.village.down.len(), 1); assert_eq!(w.ents.get(sela).unwrap().hp, 1);
    // nothing wild finishes what it began
    for _ in 0..5 { w.hurt(sela, 500, DamageKind::Pierce, b); run(&mut w, 1); } assert!(w.ents.get(sela).is_some(), "finished off on the ground");
    let mut t = 0; while !w.village.down.is_empty() { run(&mut w, 100); t += 100; assert!(t < 9000, "nobody came: {:?}", w.village.down); }
    assert_eq!((w.village.saved_by_them, w.village.lost), (1, 0)); assert!(w.ents.get(sela).unwrap().hp > 1); assert!(w.law.history.iter().all(|h| !h.text.contains("Sela Tull died")));
}
#[test]
fn the_player_can_kneel_or_bring_something() {
    let mut w = world(); let dov = folk(&w, "dov"); at(&mut w, dov, 1.0); maul(&mut w, dov); let mut t = 0; while !w.village.down.is_empty() { at(&mut w, dov, 1.0); run(&mut w, 20); t += 20; assert!(t < 800, "kneeling did nothing"); } assert_eq!(w.village.saved_by_you, 1);
    let ilka = folk(&w, "ilka"); at(&mut w, ilka, 1.0); maul(&mut w, ilka); w.inv.slots[8] = ItemStack::new(Thing::item(sym!("bread")), 2); w.inv.touch(); at(&mut w, ilka, 1.0); step(&mut w, &[Command::Give { to: ilka, slot: 8, count: 1 }]); run(&mut w, 3); assert_eq!(w.village.saved_by_you, 2);
    let s = w.echo.stories().iter().filter(|s| s.deed == ws_law::echo::defs::Deed::SavedPerson).count(); assert!(s >= 1, "a life saved is a deed");
}
#[test]
fn the_player_can_still_kill_and_a_save_keeps_the_wounded() {
    let mut w = world(); let jun = folk(&w, "jun"); at(&mut w, jun, 2.0); maul(&mut w, jun); run(&mut w, 3); // events are never saved, so let them land
    let mut l = World::load(w.save()).expect("loads"); assert_eq!(l.village.down, w.village.down); run(&mut l, 20); run(&mut w, 20); let (a, b) = (l.state_hash_parts(), w.state_hash_parts()); let diff: Vec<&str> = a.iter().zip(&b).filter(|(x, y)| x != y && !matches!(x.0.as_str(), "voxels" | "columns" | "sim" | "rules")).map(|(x, _)| x.0.as_str()).collect(); assert!(diff.is_empty(), "not the same after a save: {diff:?}");
    w.hurt(jun, 500, DamageKind::Pierce, EntityId::PLAYER); run(&mut w, 2); assert!(w.ents.get(jun).is_none_or(|e| !e.alive || e.hp == 0), "somebody lying down is not safe from you"); assert!(w.village.down.is_empty());
}
/// Three wolves among the houses for a whole day: the village shouts, stands together, and is all there at the end.
#[test]
fn wolves_do_not_empty_wrenfold() {
    let mut w = world(); let sela = folk(&w, "sela"); let c = w.ents.get(sela).unwrap().pos; step(&mut w, &[Command::Teleport { x: c.x + 30.0, y: c.y + 12.0, z: c.z }]); w.player.flying = true; let n = alive(&w); let mut alarms = 0;
    for i in 0..3 { let b = wolf(&mut w, c + Vec3::new(5.0 + i as f32 * 2.0, 0.5, 4.0)); let near = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager).min_by(|a, b| a.pos.distance(c).total_cmp(&b.pos.distance(c))).unwrap().id; ws_sim::creatures::set_goal(&mut w, b, GoalKind::Attack, near, BlockPos::from_vec(c), 2000, 130); }
    for _ in 0..24_000 / 20 { run(&mut w, 20); alarms += w.village.alarm.is_some() as u32; }
    println!("alarm for {alarms} looks, {} down, {} saved by their own", w.village.fallen, w.village.saved_by_them); assert!(alarms > 0, "nobody shouted"); assert_eq!(w.village.lost, 0); assert!(alive(&w) >= n, "{} of {n} left", alive(&w));
}
/// Settlers of the wild have families, and what is done to one of them has somewhere to go.
#[test]
fn settlers_have_ties() {
    let mut w = world(); let s = w.generator.settlements_near(0, 0, 6000).iter().filter(|s| !s.abandoned && s.homes.len() >= 3 && (s.center.x.abs() > 450 || s.center.z.abs() > 450)).min_by_key(|s| s.center.dist2(BlockPos::default())).map(|s| s.center).expect("a settlement");
    step(&mut w, &[Command::Teleport { x: s.x as f32 + 3.0, y: s.y as f32 + 2.0, z: s.z as f32 }]); run(&mut w, 1200);
    let near: Vec<EntityId> = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Villager && e.pos.distance(s.center()) < 90.0).map(|e| e.id).collect(); assert!(near.len() >= 3, "{} settlers", near.len());
    let kin = near.iter().filter(|id| w.mind.about(**id).is_some_and(|a| a.ties.iter().any(|t| ["spouse", "brother", "sister", "sibling", "mother", "father", "son", "daughter", "child", "parent"].contains(&t.2.as_str())))).count();
    let any = near.iter().filter(|id| w.mind.about(**id).is_some_and(|a| !a.ties.is_empty())).count(); println!("{} settlers, {any} with ties, {kin} with kin", near.len()); assert!(any * 2 >= near.len()); assert!(kin >= 2, "{:?}", near.iter().map(|id| w.mind.about(*id).map(|a| a.ties)).collect::<Vec<_>>());
    let v = *near.iter().find(|id| w.mind.about(**id).is_some_and(|a| a.ties.len() >= 2)).unwrap(); at(&mut w, v, 2.0); run(&mut w, 100); w.hurt(v, 1000, DamageKind::Blunt, EntityId::PLAYER); run(&mut w, 400);
    let s = w.echo.stories().iter().find(|s| s.deed == ws_law::echo::defs::Deed::KilledPerson).expect("a seed"); assert!(!s.village.is_empty() && s.village != "Wrenfold", "{}", s.village); assert!(!s.line.contains('{'), "{}", s.line);
}
#[test] fn zz_probe() { for (m, n) in [(false, 3), (false, 40), (true, 3), (true, 40), (true, 200)] { let mut w = world(); let jun = folk(&w, "jun"); at(&mut w, jun, 2.0); if m { maul(&mut w, jun); } run(&mut w, n); let mut l = World::load(w.save()).unwrap(); let d = |l: &World, w: &World| { let (a, b) = (l.state_hash_parts(), w.state_hash_parts()); a.iter().zip(&b).filter(|(x, y)| x != y).map(|(x, _)| x.0.clone()).collect::<Vec<_>>() }; let z = d(&l, &w); let mut o = vec![z]; for _ in 0..4 { run(&mut l, 5); run(&mut w, 5); o.push(d(&l, &w)); } println!("PROBE {m} {n} {o:?}"); } }
