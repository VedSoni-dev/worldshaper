//! The rule engine inside the real `World`: generated Classic terrain, shipped content, real sections.
use super::{tests::load_laws, Fire, Host};
use crate::world::World;
use glam::Vec3;
use std::time::Instant;
use ws_types::{limits as l, *};

fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn quiet_world() -> World {
    let s = WorldSettings { villager_count: 0, ai_enabled: false, weather: WeatherMode::Off, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default());
    for _ in 0..80 { settle(&mut w); w.advance(&[]); }
    let noon = w.time.day_len() / 4;
    crate::time::set_clock(&mut w, noon);
    w
}
/// One tick of the phases this agent owns, with the rule phase timed.
pub(super) fn my_phases(w: &mut World) -> f64 {
    w.tick += 1; w.edits_this_tick = 0;
    let t0 = Instant::now();
    crate::rules::step(w);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    crate::fluids::step(w); crate::fire::step(w); crate::natives::step(w); crate::growth::step(w);
    w.render.clear(); w.ops.clear(); w.events.clear(); w.events_prev.clear();
    ms
}

#[test]
fn real_world_rule_phase_at_full_load() {
    let ticks = 1000usize;
    let mut best = vec![f64::MAX; ticks];
    let (mut evals_max, mut fired, mut ticking, mut creatures, mut hash) = (0, 0u64, 0, 0, 0u64);
    for run in 0..2 {
        let mut w = quiet_world();
        let species: Vec<Sym> = w.reg.species.iter().map(|d| d.key).collect();
        let (px, pz) = (w.player.pos.x as i32, w.player.pos.z as i32);
        let mut rng = Rng::from_seed(4);
        for _ in 0..40_000 {
            if crate::spawn::creature_total(&w) >= l::CREATURES as u32 { break; }
            let (x, z) = (px + rng.range(-125, 125), pz + rng.range(-125, 125));
            let Some(y) = w.stand_y(x, z) else { continue };
            crate::spawn::spawn_creature(&mut w, species[rng.below(species.len() as u32) as usize], Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5));
        }
        w.ents.rebuild_grid(w.player.pos);
        creatures = crate::spawn::creature_total(&w);
        for e in &mut w.ents.list { e.hp = 60_000; e.hp_max = 60_000; } // they are here to be prodded, not to die
        let blocks = ["meadow_turf", "tall_grass", "paleleaf_log", "paleleaf_leaves"].map(Sym::new);
        let laws = load_laws(&blocks, &species[..species.len().min(12)]);
        w.rules.0.compile(w.reg.clone(), &laws);
        assert_eq!(w.rules.0.ix.law_rules, 2048);
        let ids: Vec<EntityId> = w.ents.list.iter().filter(|e| e.is_being()).map(|e| e.id).collect();
        for _ in 0..200 { my_phases(&mut w); } // every section scanned again after the recompile
        for t in 0..ticks {
            for _ in 0..60 {
                let (x, z) = (px + rng.range(-125, 125), pz + rng.range(-125, 125));
                let Some(y) = w.stand_y(x, z) else { continue };
                let p = BlockPos::new(x, y - 1, z);
                crate::rules::fire(&mut w, Fire::new(&Trigger::Touched { by: Sel::default() }, Host::Cell(p), p).by(ids[rng.below(ids.len() as u32) as usize]));
            }
            for _ in 0..20 { let id = ids[rng.below(ids.len() as u32) as usize]; crate::rules::fire(&mut w, Fire::new(&Trigger::Hurt, Host::Entity(id), BlockPos::default())); }
            if t == 300 { w.events_prev.push(Event { tick: w.tick, pos: BlockPos::default(), actor: EntityId::NONE, kind: EventKind::DayPhase(Phase::Dusk) }); w.carry_prev = 0; }
            best[t] = best[t].min(my_phases(&mut w));
            let s = *w.rules.stats();
            assert!(s.evals <= l::RULE_EVALS_PER_TICK, "{} evaluations in one tick", s.evals);
            evals_max = evals_max.max(s.evals); fired += s.fired as u64; ticking = s.ticking;
        }
        let h = w.state_hash();
        if run == 0 { hash = h; } else { assert_eq!(hash, h, "the load run is deterministic"); }
    }
    let mut sorted = best.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let (p50, p99, max) = (sorted[ticks / 2], sorted[ticks * 99 / 100], sorted[ticks - 1]);
    println!("real world load: {ticking} ticking sections of 648 in range, {creatures} creatures, 256 laws / 2048 rules: rule phase p50 {p50:.3} ms, p99 {p99:.3} ms, max {max:.3} ms; at most {evals_max} evaluations per tick, {} rules fired per tick on average", fired / (2 * ticks as u64));
    assert!(creatures >= 500 && fired > 2 * ticks as u64 * 5);
    assert!(p99 < 2.0, "rule phase p99 {p99:.3} ms");
}

#[test]
fn real_world_fire_water_and_growth() {
    let mut w = quiet_world();
    let reg = w.reg.clone();
    let id = |k: &str| { let b = reg.block_id(Sym::new(k)); assert!(!b.is_air(), "content has no {k}"); b };
    let (px, pz) = (w.player.pos.x as i32, w.player.pos.z as i32);
    // a dry spot of ground near the player
    let (mut x, mut z, mut y) = (px + 6, pz + 6, 0);
    'find: for dx in 6..40 { for dz in 6..40 { if let Some(sy) = w.stand_y(px + dx, pz + dz) && !reg.bprops(w.block(BlockPos::new(px + dx, sy - 1, pz + dz))).has(Prop::Fluid) { (x, z, y) = (px + dx, pz + dz, sy); break 'find; } } }
    assert!(y > 0, "no ground near the player");
    // a stack of logs burns down to what the content says burnt logs become, and the fire ends
    let log = id("paleleaf_log");
    for dy in 0..4 { w.set_cell(BlockPos::new(x, y + 10 + dy, z), Cell::new(log)); }
    assert!(crate::natives::ignite(&mut w, BlockPos::new(x, y + 10, z), EntityId::PLAYER));
    assert!(w.get_cell(BlockPos::new(x, y + 10, z)).has(Flag::Burning));
    for _ in 0..3000 { my_phases(&mut w); }
    assert_eq!(w.rules.stats().burning, 0, "the fire should have burnt out");
    let left = (0..4).filter(|dy| w.block(BlockPos::new(x, y + 10 + dy, z)) == log).count();
    assert!(left < 4 && w.block(BlockPos::new(x, y + 10, z)) != log, "the lit log should have burnt down");
    let ignitions = w.rules.stats().ignitions;
    // water poured on a stone slab in the air spreads, falls off the edge and drains when the source goes
    let (stone, water) = (id("stone"), id("water"));
    let slab = BlockPos::new(x, y + 20, z);
    for dx in -2..=2 { for dz in -2..=2 { w.set_cell(slab.offset(dx, 0, dz), Cell::new(stone)); } }
    w.set_cell(slab.up(), Cell::new(water));
    for _ in 0..200 { my_phases(&mut w); }
    let reach = (1 + reg.bprops(water).get(Prop::Fluid) as u32 / 14).min(8);
    assert_eq!(w.get_cell(slab.offset(2, 1, 0)), Cell::with(water, (2 * (15 / reach)) as u8, 0), "two cells from the source the flow is two steps deeper");
    assert_eq!(w.block(slab.offset(3, 0, 0)), water, "water falls over the edge");
    w.set_cell(slab.up(), Cell::AIR);
    for _ in 0..600 { my_phases(&mut w); }
    assert!((-3..=3).all(|dx| w.block(slab.offset(dx, 1, 0)) != water), "flow without a source drains");
    // a sapling grows into the tree the generator would have planted
    let sapling = id("paleleaf_sapling");
    let at = BlockPos::new(x + 8, w.stand_y(x + 8, z).unwrap(), z);
    w.set_cell(at.down(), Cell::new(id("loam")));
    w.set_cell(at, Cell::with(sapling, 14, 0));
    for dy in 1..12 { for dx in -4..=4 { for dz in -4..=4 { w.set_cell(at.offset(dx, dy, dz), Cell::AIR); } } }
    let before = w.get_cell(at);
    for _ in 0..40_000 { my_phases(&mut w); if w.get_cell(at) != before && w.block(at) != sapling { break; } }
    assert_eq!(w.block(at), log, "the sapling should have become a trunk");
    let leaves = id("paleleaf_leaves");
    let n = (0..14).flat_map(|dy| (-5..=5).flat_map(move |dx| (-5..=5).map(move |dz| (dx, dy, dz)))).filter(|&(dx, dy, dz)| w.block(at.offset(dx, dy, dz)) == leaves).count();
    assert!(n > 10 && w.block(at.up()) == log, "a tree with a crown, {n} leaves");
    println!("real world: {} of 4 logs burnt ({ignitions} ignitions) and the fire ended, water flowed and drained, a sapling grew a tree with {n} leaves", 4 - left);
}

/// Fire, flowing water and a column of sand in flight, a few cells from the player. The same in every world.
fn busy_site(w: &mut World) -> BlockPos {
    let reg = w.reg.clone();
    let id = |k: &str| { let b = reg.block_id(Sym::new(k)); assert!(!b.is_air(), "content has no {k}"); b };
    let (px, pz) = (w.player.pos.x as i32, w.player.pos.z as i32);
    let o = BlockPos::new(px + 6, w.stand_y(px + 6, pz + 6).unwrap() + 12, pz + 6);
    for dy in -2..30 { for dx in -2..14 { for dz in -2..14 { w.set_cell(o.offset(dx, dy, dz), Cell::AIR); } } }
    for dx in 0..12 { for dz in 0..12 { w.set_cell(o.offset(dx, 0, dz), Cell::new(id("stone"))); } }
    for dx in 0..6 { for dy in 1..4 { w.set_cell(o.offset(dx, dy, 1), Cell::new(id("paleleaf_log"))); } }
    w.set_cell(o.offset(9, 1, 9), Cell::new(id("water")));
    for dy in 8..20 { w.set_cell(o.offset(3, dy, 8), Cell::new(id("sand"))); w.set_cell(o.offset(8, dy, 3), Cell::new(id("sand"))); }
    assert!(crate::natives::ignite(w, o.offset(0, 1, 1), EntityId::PLAYER));
    o
}
fn voxel_hash(w: &World, o: BlockPos) -> u64 {
    let mut h = 0u64;
    for dy in -14..32 { for dx in -8..20 { for dz in -8..20 { let c = w.get_cell(o.offset(dx, dy, dz)); if !c.is_air() { h = rng::hash2(h, (c.0 as u64) << 24 ^ ((dx + 8) as u64) << 16 ^ ((dy + 14) as u64) << 8 ^ (dz + 8) as u64); } } } }
    h
}

/// Proof for "a loaded world goes on exactly as if it had never been saved": one world runs straight
/// through, its twin is saved and loaded four times while logs burn, water runs off a slab and sand is in
/// the air. Every saved blob, every voxel around the site and every entity must come out the same.
#[test]
fn real_world_load_equals_never_having_saved() {
    let run = |w: &mut World, n: u64| for _ in 0..n { settle(w); w.advance(&[]); };
    let (mut a, mut b) = (quiet_world(), quiet_world());
    let (oa, ob) = (busy_site(&mut a), busy_site(&mut b));
    assert_eq!(oa, ob);
    let mut seen = (false, false, false, false);
    for (k, gap) in [3u64, 9, 30, 120].into_iter().enumerate() {
        run(&mut a, gap); run(&mut b, gap);
        let q = b.rules.0.queues();
        seen.0 |= q.wheels[1].iter().any(|s| !s.is_empty());
        seen.1 |= q.wheels[0].iter().any(|s| !s.is_empty());
        seen.2 |= b.ents.list.iter().any(|e| e.alive && e.kind == EntKind::FallingBlock);
        seen.3 |= !q.events.is_empty();
        let parts = b.save();
        let sections = b.take_dirty();
        let mut c = World::load(parts).expect("load");
        c.restore_sections(sections);
        settle(&mut c);
        assert_eq!(a.tick, c.tick);
        assert_eq!(voxel_hash(&a, oa), voxel_hash(&c, oa), "voxels differ right after load {k}");
        b = c;
    }
    assert!(seen.0 && seen.1 && seen.2, "the saves should have caught fire, water and sand under way: {seen:?}");
    run(&mut a, 600); run(&mut b, 600);
    assert_eq!(voxel_hash(&a, oa), voxel_hash(&b, oa), "the voxels around the site");
    let (pa, pb) = (a.state_hash_parts(), b.state_hash_parts());
    for (x, y) in pa.iter().zip(&pb) { assert_eq!(x, y, "saved blob {} differs", x.0); }
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.rules.0.queues(), b.rules.0.queues());
    let sand = a.reg.block_id(Sym::new("sand"));
    let mut landed = 0;
    for dy in -14..32 { for dx in -8..20 { for dz in -8..20 { if a.block(oa.offset(dx, dy, dz)) == sand { landed += 1; } } } }
    println!("real world save: 4 saves with fire {}, water {}, sand in flight {}, triggers queued {}; all blobs and voxels equal after 762 ticks; {landed} of 24 sand blocks came down around the site, {} burning", seen.0, seen.1, seen.2, seen.3, a.rules.stats().burning);
    assert!(landed >= 20 && a.ents.list.iter().all(|e| !e.alive || e.kind != EntKind::FallingBlock), "the sand should all have come down: {landed}");
}

/// A loose block that starts to fall near the player becomes a body in flight and a block again where it lands.
#[test]
fn real_world_sand_falls_as_bodies() {
    let mut w = quiet_world();
    let sand = w.reg.block_id(Sym::new("sand"));
    let (px, pz) = (w.player.pos.x as i32, w.player.pos.z as i32);
    let (ground, stone) = (w.stand_y(px + 4, pz).unwrap() + 2, w.reg.block_id(Sym::new("stone")));
    // a level stone pad to land on, clear air above it
    let pad = |w: &mut World, x: i32, y: i32| for dx in -1..=1 { for dz in -1..=1 { w.set_cell(BlockPos::new(x + dx, y - 1, pz + dz), Cell::new(stone)); for dy in 0..40 { w.set_cell(BlockPos::new(x + dx, y + dy, pz + dz), Cell::AIR); } } };
    pad(&mut w, px + 4, ground);
    let top = BlockPos::new(px + 4, ground + 20, pz);
    w.set_cell(top, Cell::new(sand));
    let mut flight = 0;
    for _ in 0..80 {
        settle(&mut w); w.advance(&[]);
        let bodies: Vec<_> = w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::FallingBlock && e.block_pos().x == px + 4 && e.block_pos().z == pz).collect();
        if let Some(e) = bodies.first() { flight += 1; assert!(e.pos.y <= top.y as f32 + 0.01 && e.pos.y >= ground as f32 - 0.01 && e.stack.thing == Thing::block(Sym::new("sand"))); assert!(w.get_cell(top).is_air()); }
    }
    assert_eq!(w.block(BlockPos::new(px + 4, ground, pz)), sand, "the sand lies on the ground");
    // 20 m under gravity is about 2 s: it was seen in the air for most of that, and it did not teleport
    assert!((20..70).contains(&flight), "in flight for {flight} ticks");
    // far from the player the same block still falls, cell by cell, without a body
    let far_ground = w.stand_y(px + 80, pz).unwrap() + 2;
    pad(&mut w, px + 80, far_ground);
    let far = BlockPos::new(px + 80, far_ground + 15, pz);
    w.set_cell(far, Cell::new(sand));
    let mut bodies = 0;
    for _ in 0..80 { settle(&mut w); w.advance(&[]); bodies += w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::FallingBlock && e.block_pos().x == px + 80).count(); }
    assert_eq!(bodies, 0);
    assert!(w.get_cell(far).is_air() && w.block(BlockPos::new(px + 80, far_ground, pz)) == sand);
    println!("real world: sand was a body in flight for {flight} ticks over 20 m, and fell cell by cell 80 m away");
}
