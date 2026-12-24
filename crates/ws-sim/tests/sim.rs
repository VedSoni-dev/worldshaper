//! Determinism, save/load equivalence, a ten-minute headless run and the survival numbers.
use ws_sim::{script, World};
use ws_types::*;

fn new_world() -> World { World::new(WorldSettings::default(), &PlayerProfile::default()) }
fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn run(w: &mut World, ticks: u64) { let mut c = Vec::new(); for _ in 0..ticks { settle(w); script::scripted(w, &mut c); w.advance(&c); } }
/// A quiet world with the player standing still, for exact number checks.
fn still_world() -> World { let s = WorldSettings { villager_count: 0, creature_pct: 0, weather: WeatherMode::Off, ai_enabled: false, ..Default::default() }; let mut w = World::new(s, &PlayerProfile::default()); settle(&mut w); w.advance(&[]); w }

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
        if let Ok(mut w) = World::load(p) { for _ in 0..3 { settle(&mut w); w.advance(&[]); } }
    }
}

#[test]
fn ten_minutes_headless() {
    let mut w = new_world();
    let mut c = Vec::new(); let mut times = Vec::new(); let (mut vox, mut ren) = (Vec::new(), Vec::new()); let mut snap = Snapshot::default();
    for _ in 0..12_000 {
        settle(&mut w); script::scripted(&w, &mut c);
        let t = std::time::Instant::now(); w.advance(&c); w.snapshot(&mut snap); times.push(t.elapsed().as_micros() as u64);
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
    for _ in 0..30 { w.advance(&[]); }
    w.snapshot(&mut a); for _ in 0..5 { w.advance(&[]); } w.snapshot(&mut b);
    assert!(std::sync::Arc::ptr_eq(&a.hud, &b.hud), "an idle player must not rebuild the HUD");
    w.advance(&[Command::SelectSlot(4)]); w.snapshot(&mut b);
    assert!(!std::sync::Arc::ptr_eq(&a.hud, &b.hud)); assert_eq!(b.hud.selected, 4);
}

#[test]
fn idle_player_starves_on_schedule() {
    let mut w = still_world();
    w.player.food = 100_000;
    let start = w.tick;
    while w.player.food > 0 { w.advance(&[]); assert!(w.tick - start < 26_000); }
    let took = w.tick - start;
    assert!((24_990..=25_010).contains(&took), "took {took} ticks");
    // Fair difficulty never starves below 10 health
    for _ in 0..12_000 { w.advance(&[]); }
    assert_eq!(w.player.hp, 10_000);
}

#[test]
fn falling_ten_metres_hurts_52() {
    let mut w = still_world();
    let p = w.player.pos;
    w.advance(&[Command::Teleport { x: p.x, y: p.y + 10.0, z: p.z }]);
    let before = w.player.hp;
    for _ in 0..60 { w.advance(&[]); }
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
    w.advance(&[]);
    assert!(w.player.dead);
    assert_eq!(&w.inv.slots[..HOTBAR], &hotbar[..]);
    assert!(w.inv.slots[HOTBAR..ARMOR_AT].iter().all(|s| s.is_empty()));
    let held: u32 = w.chests.values().filter(|c| c.cairn).flat_map(|c| c.slots.iter()).map(|s| s.count as u32).sum();
    let dropped: u32 = w.ents.list.iter().map(|e| e.stack.count as u32).sum();
    assert_eq!(held + dropped, 7 * BAG as u32);
    w.advance(&[Command::Respawn]);
    assert!(!w.player.dead); assert_eq!(w.player.hp, w.player.hp_max); assert!((59_900..=60_000).contains(&w.player.food));
}

#[test]
fn walking_is_crisp() {
    let mut w = still_world();
    let yaw = w.player.yaw;
    let go = Command::Move(MoveInput { dir: [0.0, 1.0], yaw, ..Default::default() });
    for _ in 0..6 { w.advance(std::slice::from_ref(&go)); }
    let v = (w.player.vel.x.powi(2) + w.player.vel.z.powi(2)).sqrt();
    assert!(v > 4.0 && v < 4.4, "walk speed after 6 ticks: {v}");
    let stop = Command::Move(MoveInput { yaw, ..Default::default() });
    for _ in 0..5 { w.advance(std::slice::from_ref(&stop)); }
    let v = (w.player.vel.x.powi(2) + w.player.vel.z.powi(2)).sqrt();
    assert!(v < 0.2, "should stop within 5 ticks: {v}");
}

#[test]
fn digging_and_placing_change_the_world() {
    let mut w = still_world();
    let yaw = w.player.yaw;
    let down = Command::Move(MoveInput { yaw, pitch: -1.5, ..Default::default() });
    w.advance(&[down.clone(), Command::SelectSlot(0)]);
    let (at, _) = w.player.target.expect("looking at the ground");
    let key = w.def_at(at).key;
    let mut broke = false;
    for _ in 0..400 { w.advance(&[down.clone(), Command::Dig(true)]); if w.get_cell(at).is_air() { broke = true; break; } }
    assert!(broke, "could not dig {key}");
    assert!(w.last_events().iter().chain(w.events_this_tick()).any(|e| matches!(e.kind, EventKind::BlockBroken { block } if block == key)));
    // look ahead at the rim of the hole and build there
    let down = Command::Move(MoveInput { yaw, pitch: -0.5, ..Default::default() });
    w.advance(&[down.clone(), Command::Dig(false), Command::SelectSlot(1)]);
    if w.inv.get(1).is_some_and(|s| s.thing.kind == ThingKind::Block) {
        let before = w.inv.get(1).unwrap().count;
        for _ in 0..6 { w.advance(&[down.clone(), Command::Place]); }
        assert!(w.inv.get(1).map(|s| s.count).unwrap_or(0) < before, "placing uses up blocks");
    }
    assert!(!w.take_dirty().is_empty());
}

#[test]
fn edits_survive_leaving_and_coming_back() {
    let mut w = still_world();
    let home = w.player.pos;
    let at = BlockPos::from_vec(home).down();
    let plank = w.registry().block_id(Sym::new("plank"));
    assert!(w.set_cell(at, Cell::new(plank)).is_some());
    let mut gone = Vec::new();
    // two kilometres away: everything here unloads
    w.advance(&[Command::Teleport { x: home.x + 2000.0, y: 200.0, z: home.z }, Command::SetFly(true)]);
    assert!(!w.ready(), "the sim must wait for the new columns");
    settle(&mut w); w.advance(&[]); w.voxel_events(&mut gone);
    assert!(!w.is_loaded(at));
    assert!(w.cols.len() >= 169 && w.cols.len() <= 361, "{} columns", w.cols.len());
    assert!(gone.iter().any(|e| matches!(e, ws_sim::VoxelEvent::ColumnGone(c) if *c == at.column())));
    w.advance(&[Command::Teleport { x: home.x, y: home.y, z: home.z }]);
    settle(&mut w); w.advance(&[]);
    assert_eq!(w.block(at), plank, "the edit was lost while its column was unloaded");
    // and the save thread still gets it exactly once
    let dirty = w.take_dirty();
    assert_eq!(dirty.iter().filter(|d| d.0 == at.section()).count(), 1);
    assert!(w.take_dirty().iter().all(|d| d.0 != at.section()));
}

#[test]
fn skip_ticks_and_options() {
    let mut w = still_world();
    let t = w.tick;
    w.advance(&[Command::SkipTicks(30)]);
    assert_eq!(w.tick, t + 31);
    let mut s = w.settings().clone(); s.mode = GameMode::Creative; s.seed = 42; s.day_minutes = 5;
    let seed = w.settings().seed;
    w.advance(&[Command::SetOptions(Box::new(s))]);
    assert_eq!(w.settings().mode, GameMode::Creative);
    assert_eq!(w.settings().seed, seed, "the seed is fixed when the world is made");
    let food = w.player.food;
    for _ in 0..50 { w.advance(&[]); }
    assert_eq!(w.player.food, 100_000.max(food));
    assert_eq!(w.time.day_half + w.time.night_half, 5 * 60 * 20);
    // time of day events
    w.advance(&[Command::SetTime(2990)]);
    let mut dusk = false;
    for _ in 0..30 { w.advance(&[]); dusk |= w.events_this_tick().iter().any(|e| e.kind == EventKind::DayPhase(Phase::Dusk)); }
    assert!(dusk, "sunset is half way through the day");
}

#[test]
fn describing_forms_a_thing_after_the_delay() {
    let mut w = still_world();
    if ws_create::describe("a glowing blue mushroom", w.registry()).is_err() { return; }
    w.advance(&[Command::Describe { words: "a glowing blue mushroom".into() }]);
    assert_eq!(w.forming.len(), 1);
    for _ in 0..49 { w.advance(&[]); }
    assert_eq!(w.forming.len(), 1, "forming takes 51 ticks without AI");
    let mut made = None;
    for _ in 0..4 { w.advance(&[]); for e in w.events_this_tick() { if let EventKind::Created { thing, .. } = &e.kind { made = Some(*thing); } } }
    let thing = made.expect("nothing was created");
    assert!(w.registry().exists(thing) && w.forming.is_empty());
    assert_eq!(w.creations.len(), 1);
    // it survives a save
    let b = World::load(w.save()).expect("load");
    assert!(b.registry().exists(thing));
}

#[test]
fn building_is_noticed_as_a_base() {
    let mut w = still_world();
    let s = WorldSettings { mode: GameMode::Creative, ..w.settings().clone() };
    w.advance(&[Command::SetOptions(Box::new(s)), Command::CreativeGive { thing: Thing::block(Sym::new("plank")), count: 64 }, Command::SelectSlot(1)]);
    if w.inv.get(1).is_none() { return; }
    let yaw = w.player.yaw; let mut found = 0;
    for t in 0..620u32 {
        let mv = Command::Move(MoveInput { dir: [0.3, 0.0], yaw: yaw + t as f32 * 0.05, pitch: -0.7, ..Default::default() });
        w.advance(&[mv, Command::Place]);
        found += w.events_this_tick().iter().filter(|e| matches!(e.kind, EventKind::BaseFound { .. })).count();
    }
    assert_eq!(found, 1, "one base, announced once");
    assert_eq!(WorldRead::bases(&w).len(), 1);
    let (at, r, n) = WorldRead::bases(&w)[0];
    assert!(n >= 24 && r >= 8 && at.dist2(BlockPos::from_vec(w.player.pos)) < 32 * 32, "{at:?} {r} {n}");
}

#[test]
fn gear_changes_what_the_player_is() {
    let mut w = still_world();
    let reg = w.registry().clone();
    assert_eq!(w.player.eff.get(Prop::Speed), 54, "an empty hand leaves the base walker");
    // something that glows in the hand makes the player glow for everyone who asks
    if let Some(d) = reg.items.iter().find(|d| reg.props(Thing::item(d.key)).get(Prop::Glow) > 0) {
        w.inv.slots[0] = ItemStack::new(Thing::item(d.key), 1);
        w.advance(&[Command::SelectSlot(0)]); w.advance(&[]);
        let glow = reg.props(Thing::item(d.key)).get(Prop::Glow);
        assert_eq!(w.player.eff.get(Prop::Glow), glow);
        assert_eq!(WorldRead::entity(&w, EntityId::PLAYER).unwrap().props.get(Prop::Glow), glow);
        w.inv.slots[0] = ItemStack::default(); w.advance(&[]);
        assert_eq!(w.player.eff.get(Prop::Glow), 0);
    }
    // a bow looses the first ammunition in the pack
    let (bow, ammo) = (reg.items.iter().find(|d| d.role == ItemRole::Bow), reg.items.iter().find(|d| d.role == ItemRole::Ammo));
    if let (Some(bow), Some(ammo)) = (bow, ammo) {
        w.inv.slots[0] = ItemStack::new(Thing::item(bow.key), 1); w.inv.slots[12] = ItemStack::new(Thing::item(ammo.key), 5);
        let yaw = w.player.yaw;
        w.advance(&[Command::SelectSlot(0), Command::Move(MoveInput { yaw, pitch: 0.6, ..Default::default() })]);
        w.advance(&[Command::Use]);
        assert_eq!(w.inv.slots[12].count, 4, "one arrow gone");
        assert_eq!(w.ents.list.iter().filter(|e| e.kind == EntKind::Projectile).count(), 1);
    }
}
