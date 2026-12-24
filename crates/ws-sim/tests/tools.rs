//! Plain tools do what they say, and what they do is heard: the hoe tills, the rod lands fish that count as a deed.
use ws_sim::World;
use ws_types::*;

fn world() -> World { let mut w = World::new(WorldSettings { ai_enabled: false, villager_count: 0, creature_pct: 0, ..Default::default() }, &PlayerProfile::default()); run(&mut w, 40); w }
fn step(w: &mut World, c: &[Command]) { while !w.ready() { w.pump_sync(); } w.advance(c); }
fn run(w: &mut World, n: u32) { for _ in 0..n { step(w, &[]); } }
fn hold(w: &mut World, key: &str) { w.inv.slots[0] = ItemStack::new(Thing::item(Sym::new(key)), 1); w.inv.touch(); w.player.selected = 0; }
fn look(w: &mut World, at: glam::Vec3) { let d = at - w.player.eye_pos(); step(w, &[Command::Move(MoveInput { yaw: d.x.atan2(-d.z), pitch: (d.y / d.length()).asin(), ..Default::default() })]); }

#[test]
fn a_plain_hoe_tills_and_the_field_takes_seed() {
    let mut w = world(); let feet = BlockPos::from_vec(w.player.pos); let (turf, stone) = (w.reg.block_id(sym!("meadow_turf")), w.reg.block_id(sym!("stone")));
    for (dx, b) in [(1, turf), (2, turf), (3, stone)] { let q = feet.offset(dx, -1, 0); w.set_block(q, b); for y in 1..4 { w.set_block(q.offset(0, y, 0), BlockId::AIR); } }
    hold(&mut w, "hoe"); let mut done = Vec::new();
    for dx in 1..=3 { let q = feet.offset(dx, -1, 0); look(&mut w, q.center() + glam::Vec3::new(0.0, 0.45, 0.0)); step(&mut w, &[Command::Use]); run(&mut w, 8); done.push(w.def_at(q).key); }
    assert_eq!(done, vec![sym!("tilled_soil"), sym!("tilled_soil"), sym!("stone")]);
    hold(&mut w, "hullgrain_seed"); let q = feet.offset(2, -1, 0); look(&mut w, q.center() + glam::Vec3::new(0.0, 0.45, 0.0)); step(&mut w, &[Command::Use]); run(&mut w, 4); assert_eq!(w.def_at(q.up()).key, sym!("hullgrain_crop"));
}
#[test]
fn a_fish_on_the_rod_is_a_deed() {
    let mut w = world(); let feet = BlockPos::from_vec(w.player.pos); let water = w.reg.block_id(sym!("water")); for dx in 1..=3 { for dz in -1..=2 { w.set_block(feet.offset(dx, -1, dz), water); } }
    hold(&mut w, "fishing_rod"); let mut caught = 0;
    for _ in 0..200 { step(&mut w, &[Command::Use]); for _ in 0..61 { caught += w.events_this_tick().iter().filter(|e| e.actor == EntityId::PLAYER && matches!(&e.kind, EventKind::Recorded { kind } if *kind == sym!("fish_caught"))).count(); step(&mut w, &[]); } }
    assert!(caught >= 5, "{caught} fish in ten minutes"); let n = w.law.tally_total(&TallyKey { verb: Verb::Kill, what: sym!("driftfish"), region: None }); assert_eq!(n as usize, caught, "each is in the ledger once");
}
#[test]
fn a_tree_taken_log_by_log_by_hand_drops_its_crown() { fell(None, 5); }
#[test]
fn a_tree_felled_with_an_axe_drops_its_crown() { fell(Some("axe"), 1); }
/// A small paleleaf with a 5x5 crown; `cuts` logs are dug from the bottom, with `tool` in hand. No leaf may be left hanging.
fn fell(tool: Option<&str>, cuts: i32) {
    let mut w = world(); let feet = BlockPos::from_vec(w.player.pos); let (log, leaf, stone) = (w.reg.block_id(sym!("paleleaf_log")), w.reg.block_id(sym!("paleleaf_leaves")), w.reg.block_id(sym!("stone")));
    let base = feet.offset(0, 0, -3);
    for dz in -6..=1 { for dx in -3..=3 { w.set_block(feet.offset(dx, -1, dz), stone); for y in 0..9 { w.set_block(feet.offset(dx, y, dz), BlockId::AIR); } } }
    let mut crown = Vec::new();
    for y in 3..=5 { for dz in -2..=2 { for dx in -2..=2 { let p = base.offset(dx, y, dz); if dx == 0 && dz == 0 && y < 5 { continue; } w.set_block(p, leaf); crown.push(p); } } }
    for y in 0..5 { w.set_block(base.offset(0, y, 0), log); }
    match tool { Some(t) => hold(&mut w, t), None => { w.inv.slots[0] = ItemStack::default(); w.inv.touch(); w.player.selected = 0; } }
    // a player who has no axe yet: one log at a time, bottom up, standing in front of each
    for y in 0..cuts {
        let at = base.offset(0, y, 0); let stand = BlockPos::new(at.x, feet.y, at.z + 3);
        step(&mut w, &[Command::Teleport { x: stand.x as f32 + 0.5, y: stand.y as f32, z: stand.z as f32 + 0.5 }]); run(&mut w, 2);
        look(&mut w, at.center()); step(&mut w, &[Command::Dig(true)]);
        for _ in 0..600 { if w.def_at(at).key != sym!("paleleaf_log") { break; } step(&mut w, &[Command::Dig(true)]); }
        step(&mut w, &[Command::Dig(false)]); assert_ne!(w.def_at(at).key, sym!("paleleaf_log"), "log {y} never broke");
    }
    run(&mut w, 60);
    assert!((0..5).all(|y| w.def_at(base.offset(0, y, 0)).key != sym!("paleleaf_log")), "logs still standing");
    let left = crown.iter().filter(|p| w.def_at(**p).key == sym!("paleleaf_leaves")).count();
    assert!(left == 0, "{left} of {} leaves still hang in the air", crown.len());
}
