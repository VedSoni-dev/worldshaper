//! Determinism, save/load equivalence, a ten-minute headless run and the survival numbers.
use ws_sim::{script, World};
use ws_types::*;

/// Survival with every power given, so that the scripted player's describing, fusing and casting really happen.
fn new_world() -> World { let mut w = World::new(WorldSettings { powers: Powers::Given, ..Default::default() }, &PlayerProfile::default()); ws_sim::gifts::refund(&mut w, 500); w }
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
    let given = WorldSettings { powers: Powers::Given, ..w.settings().clone() };
    w.advance(&[Command::SetOptions(Box::new(given))]);
    ws_sim::gifts::refund(&mut w, 500); // a full jar: nothing comes from nothing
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
    let yaw = w.player.yaw; let (mut found, mut placed) = (0, 0);
    // walk a small circle, hopping, laying planks ahead until there are 40; then stand for the next survey
    for t in 0..3000u32 {
        let building = placed < 40;
        let mv = Command::Move(MoveInput { dir: [0.0, if building { 1.0 } else { 0.0 }], yaw: yaw + t as f32 * 0.03, pitch: -0.9, jump: building, ..Default::default() });
        if building { w.advance(&[mv, Command::Place]); } else { w.advance(&[mv]); }
        placed += w.events_this_tick().iter().filter(|e| matches!(e.kind, EventKind::BlockPlaced { .. })).count();
        found += w.events_this_tick().iter().filter(|e| matches!(e.kind, EventKind::BaseFound { .. })).count();
        if !building && found > 0 && t % 200 == 199 { break; }
    }
    assert!(placed >= 40, "only {placed} blocks went down");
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

#[test]
fn shapes_collide_and_are_aimed_at_as_drawn() {
    use ws_sim::physics;
    use ws_types::glam::Vec3;
    let mut w = still_world();
    let reg = w.registry().clone();
    let by_shape = |s: Shape| reg.blocks.iter().position(|b| b.shape == s && reg.bprops(BlockId(0)).get(Prop::Solid) == 0 && b.key.is_some()).map(|i| BlockId(i as u16));
    let solid_shape = |s: Shape| reg.blocks.iter().enumerate().position(|(i, b)| b.shape == s && reg.bprops(BlockId(i as u16)).get(Prop::Solid) >= 50).map(|i| BlockId(i as u16));
    let plank = reg.block_id(Sym::new("plank"));
    // a floor in the sky, away from the terrain
    let o = BlockPos::new(0, 200, 0);
    for z in -6..=6 { for x in -6..=12 { w.set_cell(o.offset(x, -1, z), Cell::new(plank)); } }
    let stand = |w: &mut World, x: f32, z: f32| { w.advance(&[Command::Teleport { x, y: 200.0, z }, Command::Move(MoveInput::default())]); for _ in 0..3 { w.advance(&[]); } };
    let walk = |w: &mut World, yaw: f32, ticks: u32, jump: bool| { let m = Command::Move(MoveInput { dir: [0.0, 1.0], yaw, jump, ..Default::default() }); for _ in 0..ticks { w.advance(std::slice::from_ref(&m)); } w.advance(&[Command::Move(MoveInput { yaw, ..Default::default() })]); };
    let east = std::f32::consts::FRAC_PI_2;
    stand(&mut w, 0.5, 0.5);
    assert!((w.player.pos.y - 200.0).abs() < 0.01 && w.player.on_ground, "the floor holds: {:?}", w.player.pos);

    if let Some(slab) = solid_shape(Shape::Slab) {
        w.set_cell(o.offset(2, 0, 0), Cell::new(slab));
        walk(&mut w, east, 9, false);
        assert!((w.player.pos.y - 200.5).abs() < 0.01 && w.player.pos.x > 2.0, "walks up onto a slab without jumping: {:?}", w.player.pos);
        // an upper slab leaves room underneath
        w.set_cell(o.offset(2, 0, 0), Cell::with(slab, 1, 0));
        assert!(physics::box_free(&w, Vec3::new(2.5, 200.0, 0.5), 0.3, 0.45) && !physics::box_free(&w, Vec3::new(2.5, 200.0, 0.5), 0.3, 0.6));
        w.set_cell(o.offset(2, 0, 0), Cell::AIR);
    }
    if let Some(stairs) = solid_shape(Shape::Stairs) {
        // three steps rising east, walked without a single jump
        for i in 0..3 { w.set_cell(o.offset(2 + i, i, 2), Cell::with(stairs, 0, 0)); if i > 0 { w.set_cell(o.offset(2 + i, i - 1, 2), Cell::new(plank)); } }
        // a landing with a wall behind it to stop at
        w.set_cell(o.offset(5, 2, 2), Cell::new(plank)); for y in 3..=4 { w.set_cell(o.offset(6, y, 2), Cell::new(plank)); }
        stand(&mut w, 0.5, 2.5);
        walk(&mut w, east, 30, false);
        assert!((w.player.pos.y - 203.0).abs() < 0.01 && w.player.pos.x > 4.5, "stairs: {:?}", w.player.pos);
        // and back down without leaving the ground for more than a step
        walk(&mut w, -east, 30, false);
        assert!((w.player.pos.y - 200.0).abs() < 0.01, "down the stairs: {:?}", w.player.pos);
    }
    if let Some(fence) = solid_shape(Shape::Fence) {
        for x in -1..=1 { w.set_cell(o.offset(x, 0, -3), Cell::new(fence)); }
        stand(&mut w, 0.5, -1.5);
        walk(&mut w, 0.0, 30, true);
        assert!(w.player.pos.z > -2.4, "a fence cannot be jumped: {:?}", w.player.pos);
        // but the gap beside a lone post can be squeezed past: the post is only a quarter wide
        assert!(physics::box_free(&w, Vec3::new(2.5, 200.0, -2.5), 0.3, 1.8));
    }
    if let Some(door) = solid_shape(Shape::Door) {
        let at = o.offset(-3, 0, 0);
        w.set_cell(at, Cell::with(door, 0, 0));
        // closed: the leaf is on the +X side of its cell; open: swung onto the +Z side
        assert!(!physics::box_free(&w, Vec3::new(-2.1, 200.0, 0.5), 0.05, 1.0) && physics::box_free(&w, Vec3::new(-2.6, 200.0, 0.5), 0.05, 1.0));
        w.set_cell(at, Cell::with(door, 4, 0));
        assert!(physics::box_free(&w, Vec3::new(-2.1, 200.0, 0.4), 0.05, 1.0) && !physics::box_free(&w, Vec3::new(-2.5, 200.0, 0.95), 0.05, 1.0));
    }
    if let Some(torch) = by_shape(Shape::Torch) {
        let at = o.offset(0, 0, 5);
        w.set_cell(at, Cell::new(torch));
        let hit = physics::raycast(&w, Vec3::new(-2.0, 200.4, 5.5), Vec3::X, 6.0, false).expect("the torch is in the way");
        assert_eq!(hit.pos, at); assert!((hit.t - (2.0 + 5.0 / 16.0)).abs() < 0.02, "hit at {}", hit.t);
        let past = physics::raycast(&w, Vec3::new(-2.0, 200.4, 5.05), Vec3::X, 6.0, false);
        assert!(past.is_none_or(|h| h.pos != at), "a ray past the torch must not pick it");
        assert!(physics::box_free(&w, Vec3::new(0.5, 200.0, 5.5), 0.3, 1.8), "torches are walked through");
    }
    if let Some(carpet) = solid_shape(Shape::Carpet) {
        w.set_cell(o.offset(5, 0, -1), Cell::new(carpet));
        stand(&mut w, 5.5, -0.5);
        assert!((w.player.pos.y - 200.0625).abs() < 0.01 || (w.player.pos.y - 200.0).abs() < 0.01);
    }
}


#[test]
fn powers_are_earned_in_survival_and_whole_in_creative() {
    let s = WorldSettings { villager_count: 0, creature_pct: 0, ai_enabled: false, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default()); settle(&mut w); w.advance(&[]);
    assert_eq!(w.settings().powers, Powers::Earned);
    let mut ren = Vec::new(); w.render_events(&mut ren); ren.clear();
    // a beginner cannot imagine, fly, call rain or write laws; each try says so
    w.advance(&[Command::Describe { words: "a glowing blue mushroom".into() }, Command::SetFly(true), Command::SetWeather(WeatherKind::Rain), Command::WriteLaw { words: "nothing dies here".into() }]);
    assert!(w.forming.is_empty() && !w.player.flying && w.time.weather != WeatherKind::Rain && w.ops.is_empty());
    w.render_events(&mut ren);
    assert!(ren.iter().any(|e| matches!(e, RenderEvent::Toast { .. })), "a refusal explains itself");
    // Creative: all of it, at once and free
    let c = WorldSettings { mode: GameMode::Creative, ..w.settings().clone() };
    w.advance(&[Command::SetOptions(Box::new(c))]);
    w.advance(&[Command::SetFly(true), Command::SetWeather(WeatherKind::Rain)]);
    assert!(w.player.flying && w.time.weather == WeatherKind::Rain);
    if ws_create::describe("a glowing blue mushroom", w.registry()).is_ok() {
        w.advance(&[Command::Describe { words: "a glowing blue mushroom".into() }]);
        for _ in 0..4 { w.advance(&[]); }
        assert!(w.forming.is_empty() && w.creations.len() == 1, "Creative makes things at once");
    }
    let mut snap = Snapshot::default(); w.snapshot(&mut snap);
    assert_eq!(snap.hud.spells.len(), w.registry().spells.len(), "Creative holds every spell");
    if ws_create::truth_to_law("nothing dies here", w.registry()).is_some() {
        // ws-law may hold it for a slot (the first law of a Classic world waits for the first sunset): the sim's
        // part is that the sentence was understood and handed over without complaint
        w.advance(&[Command::WriteLaw { words: "nothing dies here".into() }]);
        assert!(!w.player.hint.contains("does not know"), "{}", w.player.hint);
    }
}

#[test]
fn a_sickle_takes_plants_whole_and_signs_keep_their_words() {
    let mut w = still_world();
    let reg = w.registry().clone();
    let plant = reg.blocks.iter().enumerate().find(|(i, b)| *i > 0 && b.tags.contains(&Sym::new("plant")) && !b.tags.contains(&Sym::new("crop")) && !b.drops.is_empty() && b.drops.iter().all(|d| d.item != Thing::block(b.key))).map(|(i, b)| (BlockId(i as u16), b.key));
    let sickle = reg.items.iter().find(|d| d.tool == ToolClass::Cut);
    if let (Some((plant, key)), Some(sickle)) = (plant, sickle) {
        let yaw = w.player.yaw;
        let look = Command::Move(MoveInput { yaw, pitch: -0.6, ..Default::default() });
        for with_sickle in [false, true] {
            w.advance(std::slice::from_ref(&look));
            let (hit, face) = w.player.target.expect("ground ahead");
            let at = hit.step(face);
            w.set_cell(at, Cell::new(plant));
            w.inv.slots[0] = if with_sickle { ItemStack { material: Sym::new("knapped_chert"), ..ItemStack::new(Thing::item(sickle.key), 1) } } else { ItemStack::default() };
            for _ in 0..80 { w.advance(&[look.clone(), Command::SelectSlot(0), Command::Dig(true)]); if w.get_cell(at).is_air() { break; } }
            assert!(w.get_cell(at).is_air(), "the plant was cut");
            w.advance(&[look.clone(), Command::Dig(false)]);
            let whole = w.ents.list.iter().any(|e| e.stack.thing == Thing::block(key)) || w.inv.count(Thing::block(key)) > 0;
            assert_eq!(whole, with_sickle, "{key}: by hand its drop list, with a sickle the plant itself");
        }
    }
    if let Some(sign) = reg.blocks.iter().position(|b| b.role == BlockRole::Sign) {
        let at = BlockPos::from_vec(w.player.pos).offset(1, 0, 1);
        w.set_cell(at, Cell::new(BlockId(sign as u16)));
        assert!(w.set_sign(at, "  Wrenfold,\u{202E} half a day  "));
        assert_eq!(w.signs.get(&at).map(|s| s.as_str()), Some("Wrenfold, half a day"));
        let b = World::load(w.save()).expect("load");
        assert_eq!(b.signs.get(&at).map(|s| s.as_str()), Some("Wrenfold, half a day"));
        assert!(!w.set_sign(at.up(), "nothing here"));
    }
}

#[test]
fn villagers_are_known_by_their_own_key_and_crates_pay_once() {
    let mut w = new_world(); settle(&mut w); w.advance(&[]);
    let ids: Vec<EntityId> = w.ents.list.iter().filter(|e| e.kind == EntKind::Villager).map(|e| e.id).collect();
    if !ids.is_empty() {
        let keys: std::collections::BTreeSet<Sym> = ids.iter().map(|id| WorldRead::entity(&w, *id).unwrap().species).collect();
        assert_eq!(keys.len(), ids.len(), "each villager answers to its own key");
        assert!(WorldRead::entity(&w, ids[0]).unwrap().kind == Kinds::VILLAGER);
    }
    // a crate the player sets down is empty and stays empty, wherever it stands
    let reg = w.registry().clone();
    if let Some(c) = reg.blocks.iter().position(|b| b.role == BlockRole::Crate) {
        let crate_key = reg.blocks[c].key;
        w.inv.slots[1] = ItemStack::new(Thing::block(crate_key), 2);
        let yaw = w.player.yaw; let look = Command::Move(MoveInput { yaw, pitch: -0.6, ..Default::default() });
        w.advance(&[look.clone(), Command::SelectSlot(1)]); w.advance(&[look.clone(), Command::Place]);
        let at = *w.chests.keys().next().expect("a placed crate has its (empty) contents at once");
        assert!(w.chests[&at].slots.iter().all(|s| s.is_empty()));
        // something goes in and comes back out
        w.inv.slots[2] = ItemStack::new(Thing::block(Sym::new("plank")), 5);
        w.advance(&[look.clone(), Command::CrateMove { crate_at: at, from_crate: false, slot: 2, count: 3 }]);
        assert_eq!(w.chests[&at].slots.iter().map(|s| s.count as u32).sum::<u32>(), 3);
        w.advance(&[look.clone(), Command::CrateMove { crate_at: at, from_crate: true, slot: 0, count: 0 }]);
        assert!(w.chests[&at].slots.iter().all(|s| s.is_empty()));
    }
}
