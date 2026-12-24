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
