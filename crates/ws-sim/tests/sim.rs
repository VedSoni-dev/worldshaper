//! Determinism, save/load equivalence, a ten-minute headless run and the survival numbers.
use ws_sim::{script, World};
use ws_types::*;

fn new_world() -> World { World::new(WorldSettings::default(), &PlayerProfile::default()) }
fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn run(w: &mut World, ticks: u64) { let mut c = Vec::new(); for _ in 0..ticks { settle(w); script::scripted(w, &mut c); w.tick(&c); } }
/// A quiet world with the player standing still, for exact number checks.
fn still_world() -> World { let mut s = WorldSettings::default(); s.villager_count = 0; s.creature_pct = 0; s.weather = WeatherMode::Off; s.ai_enabled = false; let mut w = World::new(s, &PlayerProfile::default()); settle(&mut w); w.tick(&[]); w }

#[test]
fn two_runs_give_the_same_hash() {
    let (mut a, mut b) = (new_world(), new_world());
    run(&mut a, 900); run(&mut b, 900);
    assert_eq!(a.tick, 900);
    assert_eq!(a.state_hash_parts(), b.state_hash_parts());
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn save_and_load_continue_identically() {
    let mut a = new_world();
    run(&mut a, 700);
    let parts = a.save();
    let sections = a.take_dirty();
    let mut b = World::load(parts).expect("load");
    b.restore_sections(sections);
    settle(&mut b);
    assert_eq!(a.tick, b.tick);
    run(&mut a, 400); run(&mut b, 400);
    assert_eq!(a.state_hash_parts(), b.state_hash_parts());
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn hostile_save_data_never_panics() {
    let mut a = new_world(); run(&mut a, 60);
    let good = a.save();
    for seed in 0..40u64 {
        let mut p = good.clone(); let mut r = Rng::from_seed(seed);
        for (_, b) in &mut p.state { if b.is_empty() { continue; } for _ in 0..(1 + r.below(24)) { let i = r.below(b.len() as u32) as usize; b[i] = r.next_u32() as u8; } if r.below(4) == 0 { b.truncate(r.below(b.len() as u32) as usize); } }
        if let Ok(mut w) = World::load(p) { for _ in 0..3 { settle(&mut w); w.tick(&[]); } }
    }
}

#[test]
fn ten_minutes_headless() {
    let mut w = new_world();
    let mut c = Vec::new(); let mut times = Vec::new(); let (mut vox, mut ren) = (Vec::new(), Vec::new()); let mut snap = Snapshot::default();
    for _ in 0..12_000 {
        settle(&mut w); script::scripted(&w, &mut c);
        let t = std::time::Instant::now(); w.tick(&c); w.snapshot(&mut snap); times.push(t.elapsed().as_micros() as u64);
        vox.clear(); w.voxel_events(&mut vox); ren.clear(); w.render_events(&mut ren);
    }
    assert_eq!(w.tick, 12_000);
    assert!(w.cols.len() >= 169 && w.cols.len() <= limits::MAX_COLUMNS, "{} columns", w.cols.len());
    assert!(w.ents.len() <= limits::ENTITIES);
    times.sort_unstable();
    let p99 = times[times.len() * 99 / 100] as f64 / 1000.0;
    println!("tick median {:.3} ms, p99 {:.3} ms, max {:.3} ms", times[times.len() / 2] as f64 / 1000.0, p99, *times.last().unwrap() as f64 / 1000.0);
    if !cfg!(debug_assertions) { assert!(p99 < 8.0, "tick p99 {p99} ms"); }
}

#[test]
fn hud_is_rebuilt_only_on_change() {
    let mut w = still_world();
    let (mut a, mut b) = (Snapshot::default(), Snapshot::default());
    for _ in 0..30 { w.tick(&[]); }
    w.snapshot(&mut a); for _ in 0..5 { w.tick(&[]); } w.snapshot(&mut b);
    assert!(std::sync::Arc::ptr_eq(&a.hud, &b.hud), "an idle player must not rebuild the HUD");
    w.tick(&[Command::SelectSlot(4)]); w.snapshot(&mut b);
    assert!(!std::sync::Arc::ptr_eq(&a.hud, &b.hud)); assert_eq!(b.hud.selected, 4);
}

#[test]
fn idle_player_starves_on_schedule() {
    let mut w = still_world();
    w.player.food = 100_000;
    let start = w.tick;
    while w.player.food > 0 { w.tick(&[]); assert!(w.tick - start < 26_000); }
    let took = w.tick - start;
    assert!((24_990..=25_010).contains(&took), "took {took} ticks");
    // Fair difficulty never starves below 10 health
    for _ in 0..12_000 { w.tick(&[]); }
    assert_eq!(w.player.hp, 10_000);
}

#[test]
fn falling_ten_metres_hurts_52() {
    let mut w = still_world();
    let p = w.player.pos;
    w.tick(&[Command::Teleport { x: p.x, y: p.y + 10.0, z: p.z }]);
    let before = w.player.hp;
    for _ in 0..60 { w.tick(&[]); }
    let lost = (before - w.player.hp) / 1000;
    assert!((48..=56).contains(&lost), "lost {lost}");
}

#[test]
fn death_leaves_a_cairn_with_the_bag() {
    let mut w = still_world();
    let reg = w.registry().clone();
    let plank = Thing::block(Sym::new("plank"));
    if !reg.exists(plank) { return; }
    for i in HOTBAR..ARMOR_AT { w.inv.slots[i] = ItemStack::new(plank, 7); }
    let hotbar: Vec<ItemStack> = w.inv.slots[..HOTBAR].to_vec();
    w.ops.push(Op::Hurt { who: EntityId::PLAYER, amount: 500, kind: DamageKind::Hunger, by: EntityId::NONE });
    w.tick(&[]);
    assert!(w.player.dead);
    assert_eq!(&w.inv.slots[..HOTBAR], &hotbar[..]);
    assert!(w.inv.slots[HOTBAR..ARMOR_AT].iter().all(|s| s.is_empty()));
    let held: u32 = w.chests.values().filter(|c| c.cairn).flat_map(|c| c.slots.iter()).map(|s| s.count as u32).sum();
    let dropped: u32 = w.ents.list.iter().map(|e| e.stack.count as u32).sum();
    assert_eq!(held + dropped, 7 * BAG as u32);
    w.tick(&[Command::Respawn]);
    assert!(!w.player.dead); assert_eq!(w.player.hp, w.player.hp_max); assert_eq!(w.player.food, 60_000);
}

#[test]
fn walking_is_crisp() {
    let mut w = still_world();
    let yaw = w.player.yaw;
    let go = Command::Move(MoveInput { dir: [0.0, 1.0], yaw, ..Default::default() });
    for _ in 0..6 { w.tick(std::slice::from_ref(&go)); }
    let v = (w.player.vel.x.powi(2) + w.player.vel.z.powi(2)).sqrt();
    assert!(v > 4.0 && v < 4.4, "walk speed after 6 ticks: {v}");
    let stop = Command::Move(MoveInput { yaw, ..Default::default() });
    for _ in 0..5 { w.tick(std::slice::from_ref(&stop)); }
    let v = (w.player.vel.x.powi(2) + w.player.vel.z.powi(2)).sqrt();
    assert!(v < 0.2, "should stop within 5 ticks: {v}");
}

#[test]
fn digging_and_placing_change_the_world() {
    let mut w = still_world();
    let yaw = w.player.yaw;
    let down = Command::Move(MoveInput { yaw, pitch: -1.5, ..Default::default() });
    w.tick(&[down.clone(), Command::SelectSlot(0)]);
    let (at, _) = w.player.target.expect("looking at the ground");
    let key = w.def_at(at).key;
    let mut broke = false;
    for _ in 0..400 { w.tick(&[down.clone(), Command::Dig(true)]); if w.get_cell(at).is_air() { broke = true; break; } }
    assert!(broke, "could not dig {key}");
    assert!(w.last_events().iter().chain(w.events_this_tick()).any(|e| matches!(e.kind, EventKind::BlockBroken { block } if block == key)));
    w.tick(&[down.clone(), Command::Dig(false), Command::SelectSlot(1)]);
    if w.inv.get(1).is_some_and(|s| s.thing.kind == ThingKind::Block) {
        let before = w.inv.get(1).unwrap().count;
        for _ in 0..6 { w.tick(&[down.clone(), Command::Place]); }
        assert!(w.inv.get(1).map(|s| s.count).unwrap_or(0) < before, "placing uses up blocks");
    }
    assert!(!w.take_dirty().is_empty());
}
