//! OWNER: creatures agent. Long headless runs of the whole simulation on real terrain with the full roster.
//! They print population curves and are slow, so they are `#[ignore]`d:
//! `scripts/cargo-lock.sh test --release -p ws-sim --test ecology -- --ignored --nocapture [name]`
use std::collections::BTreeMap;
use ws_sim::{entity::State, World};
use ws_types::{glam::Vec3, *};

fn settle(w: &mut World) { while !w.ready() { w.pump_sync(); } }
fn step(w: &mut World, cmds: &[Command]) { settle(w); w.advance(cmds); }

/// Loaded animals per species plus the ones folded away in the cells around the player.
fn census(w: &World) -> BTreeMap<Sym, (u32, u32)> {
    let mut m: BTreeMap<Sym, (u32, u32)> = BTreeMap::new();
    for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature && e.brain.state != State::Dead { m.entry(e.species).or_default().0 += 1; } }
    let pc = ((w.player.pos.x.floor() as i32) >> 6, (w.player.pos.z.floor() as i32) >> 6);
    for (c, p) in &w.creatures.pops { if (c.0 - pc.0).abs() <= 3 && (c.1 - pc.1).abs() <= 3 { for r in &p.rows { m.entry(r.species).or_default().1 += r.n as u32; } } }
    m
}

/// First place of a biome on a coarse grid around the origin.
fn find_biome(w: &World, key: &str) -> Option<(i32, i32)> {
    let want = *w.reg.biome_ix.get(&Sym::new(key))? as u8;
    for ring in 1..60i32 { let r = ring * 96; for i in 0..(ring * 8) {
        let a = i as f32 / (ring * 8) as f32 * std::f32::consts::TAU; let (x, z) = ((a.cos() * r as f32) as i32, (a.sin() * r as f32) as i32);
        let s = w.generator.surface(x, z);
        if s.biome == want && !s.water && [(40, 0), (-40, 0), (0, 40), (0, -40)].iter().all(|(dx, dz)| { let t = w.generator.surface(x + dx, z + dz); t.biome == want && !t.water }) { return Some((x, z)); }
    } }
    None
}

struct Report { worst_tick_ms: f64, name: String, days: Vec<BTreeMap<Sym, (u32, u32)>>, extinct: Vec<Sym>, peak: u32, worst_species: (Sym, u32), mean_tick_ms: f64 }

/// Ten days with the player ambling round a 60 m square, so cells load, unload and reload.
fn run_site(name: &str, at: Option<(i32, i32)>, days: u64, mode: GameMode) -> Report { run_site_at(name, at, days, mode, 100) }
fn run_site_at(name: &str, at: Option<(i32, i32)>, days: u64, mode: GameMode, creature_pct: u16) -> Report {
    let s = WorldSettings { mode, ai_enabled: false, creature_pct, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default());
    settle(&mut w); step(&mut w, &[]);
    let home = match at { Some((x, z)) => { let y = w.generator.surface(x, z).y; let p = Vec3::new(x as f32 + 0.5, y as f32 + 2.0, z as f32 + 0.5); step(&mut w, &[Command::Teleport { x: p.x, y: p.y, z: p.z }]); p } None => w.player.pos };
    let per_day = w.settings.ticks_per_day(); let mut out = Report { worst_tick_ms: 0.0, name: name.into(), days: Vec::new(), extinct: Vec::new(), peak: 0, worst_species: (Sym::NONE, 0), mean_tick_ms: 0.0 };
    let t0 = std::time::Instant::now(); let mut seen: BTreeMap<Sym, u32> = BTreeMap::new();
    for t in 0..days * per_day {
        // a slow round: four corners, a few minutes each
        if t % 3000 == 2999 && at.is_some() {
            let k = (t / 3000) % 4; let (dx, dz) = [(0, 0), (60, 0), (60, 60), (0, 60)][k as usize];
            let (x, z) = (home.x as i32 + dx, home.z as i32 + dz); let y = w.generator.surface(x, z).y.max(w.settings.sea_level as i32);
            step(&mut w, &[Command::Teleport { x: x as f32 + 0.5, y: y as f32 + 2.0, z: z as f32 + 0.5 }]);
        } else { settle(&mut w); let a = std::time::Instant::now(); w.advance(&[]); out.worst_tick_ms = out.worst_tick_ms.max(a.elapsed().as_secs_f64() * 1000.0); }
        if t % 400 == 0 {
            let c = census(&w); let total: u32 = c.values().map(|v| v.0).sum(); out.peak = out.peak.max(total);
            for (k, v) in &c { if v.0 > out.worst_species.1 { out.worst_species = (*k, v.0); } let e = seen.entry(*k).or_default(); *e = (*e).max(v.0 + v.1); }
        }
        if t % per_day == per_day - 1 { out.days.push(census(&w)); }
    }
    out.mean_tick_ms = t0.elapsed().as_secs_f64() * 1000.0 / (days * per_day) as f64;
    let last = out.days.last().cloned().unwrap_or_default();
    for (k, peak) in &seen { if *peak >= 3 && last.get(k).is_none_or(|v| v.0 + v.1 == 0) { out.extinct.push(*k); } }
    println!("\n== {name}: {days} days, whole tick mean {:.3} ms (worst {:.2}), peak loaded {}, largest species {} x{}, births {} hunts {} spawned {} folded {}", out.mean_tick_ms, out.worst_tick_ms, out.peak, out.worst_species.0, out.worst_species.1, w.creatures.births, w.creatures.kills_by_creatures, w.creatures.spawned, w.creatures.folded);
    let mut keys: Vec<Sym> = seen.keys().copied().collect(); keys.sort();
    for k in keys { let row: Vec<String> = out.days.iter().map(|d| d.get(&k).map(|v| format!("{}+{}", v.0, v.1)).unwrap_or_else(|| "0".into())).collect(); println!("  {:<16} {}", k.as_str(), row.join("  ")); }
    if !out.extinct.is_empty() { println!("  GONE: {:?}", out.extinct); }
    out
}

fn check(r: &Report) {
    assert!(r.worst_species.1 as usize <= limits::PER_SPECIES, "{}: {} exploded to {}", r.name, r.worst_species.0, r.worst_species.1);
    assert!(r.peak as usize <= limits::CREATURES, "{}: {} creatures", r.name, r.peak);
    assert!(r.peak >= 4, "{}: the land stayed empty", r.name);
    // a few short-lived or rare kinds may be between visits; a silent land is a failure
    let alive = r.days.last().map(|d| d.values().filter(|v| v.0 + v.1 > 0).count()).unwrap_or(0);
    assert!(alive >= 3, "{}: only {alive} kinds left after the run", r.name);
    assert!(r.extinct.len() * 2 <= alive.max(1) + r.extinct.len(), "{}: too many kinds died out: {:?}", r.name, r.extinct);
}

#[test] #[ignore] fn ten_days_in_the_classic_valley() { check(&run_site("home valley (spawn)", None, 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_in_the_wood() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "paleleaf_wood").expect("no wood near the origin"); check(&run_site("paleleaf wood", Some(at), 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_on_the_steppe() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "dry_steppe").expect("no steppe"); check(&run_site("dry steppe", Some(at), 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_in_the_fen() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "fen").expect("no fen"); check(&run_site("fen", Some(at), 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_in_the_pines() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "pinehold").expect("no pinehold"); check(&run_site("pinehold", Some(at), 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_on_the_crag() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "highcrag").expect("no crag"); check(&run_site("highcrag", Some(at), 10, GameMode::Peaceful)); }
#[test] #[ignore] fn ten_days_on_the_shore() { let w = World::new(WorldSettings::default(), &PlayerProfile::default()); let at = find_biome(&w, "shore").expect("no shore"); check(&run_site("shore", Some(at), 10, GameMode::Peaceful)); }

/// The first night in Wrenfold, in Survival, standing in the square: what comes, how close, who gets hurt.
#[test] #[ignore] fn first_night_in_wrenfold() {
    let mut w = World::new(WorldSettings { ai_enabled: false, ..Default::default() }, &PlayerProfile::default());
    settle(&mut w);
    let per_day = w.settings.ticks_per_day(); let mut log: BTreeMap<String, u32> = BTreeMap::new(); let mut first_hit = None; let hp0 = w.player.hp;
    for t in 0..per_day {
        step(&mut w, &[]);
        for ev in &w.events { match &ev.kind {
            EventKind::Hurt { who, species, kind, amount } if ev.tick == w.tick => { let by = w.ents.get(ev.actor).map(|e| e.species.as_str()).unwrap_or(if ev.actor == EntityId::PLAYER { "player" } else { "-" }); let whom = if *who == EntityId::PLAYER { "PLAYER".to_string() } else { species.as_str().to_string() }; *log.entry(format!("hurt {whom} by {by} ({kind:?})")).or_default() += *amount as u32; if *who == EntityId::PLAYER && first_hit.is_none() { first_hit = Some((t, by.to_string())); } }
            EventKind::Killed { species, .. } if ev.tick == w.tick => *log.entry(format!("killed {species}")).or_default() += 1,
            _ => {}
        } }
        if t % 1000 == 0 {
            let p = w.player.pos; let mut near: BTreeMap<&str, (u32, f32)> = BTreeMap::new();
            for e in &w.ents.list { if e.alive && e.kind == EntKind::Creature { let d = e.pos.distance(p); if d < 64.0 && (e.props.get(Prop::Aggressive) >= 50 || e.target == EntityId::PLAYER) { let x = near.entry(e.species.as_str()).or_insert((0, 999.0)); x.0 += 1; x.1 = x.1.min(d); } } }
            println!("t {t:>5} night {} hp {:>3} villagers {:>2} creatures {:>3} dangerous within 64 m: {near:?}", w.time.is_night() as u8, w.player.hp / 1000, w.ents.list.iter().filter(|e| e.kind == EntKind::Villager).count(), w.ents.list.iter().filter(|e| e.kind == EntKind::Creature).count());
        }
        if w.player.dead { println!("player died at tick {t}"); break; }
    }
    println!("first night log: {log:#?}\nfirst hit on the player: {first_hit:?}, hp {} -> {}", hp0 / 1000, w.player.hp / 1000);
    // standing still in the lit village, the first day and dusk must be safe
    assert!(first_hit.as_ref().is_none_or(|h| h.0 > per_day / 2), "attacked in daylight on day one: {first_hit:?}");
}

/// Density turned up until about 600 creatures are loaded on real terrain: the whole tick (not only the
/// creature phase) must stay far inside the budget.
#[test] #[ignore] fn six_hundred_on_real_terrain() {
    let r = run_site_at("home valley at 300 % density", None, 2, GameMode::Peaceful, 300);
    assert!(r.peak >= 450, "only {} creatures loaded", r.peak);
    assert!(r.mean_tick_ms < 2.5, "whole tick mean {:.3} ms", r.mean_tick_ms);
}

/// The promise of the first hour: a pack lives in Wolf Wood from the first tick, hunts there, keeps out of the
/// village, shows itself at dusk, and is changed by being hunted. And there is life in view when the game opens.
#[test] #[ignore] fn wolf_wood_from_tick_zero() {
    let mut w = World::new(WorldSettings { mode: GameMode::Peaceful, ai_enabled: false, ..Default::default() }, &PlayerProfile::default());
    for _ in 0..60 { step(&mut w, &[]); }
    let pack = w.creatures.packs.first().cloned().expect("no den landmark became a pack");
    let wolves = |w: &World| -> Vec<(EntityId, Vec3)> { w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.brain.pack == 1 && e.brain.state != State::Dead).map(|e| (e.id, e.pos)).collect() };
    let near = |w: &World, key: &str, r: f32| w.ents.list.iter().filter(|e| e.alive && e.kind == EntKind::Creature && e.species == Sym::new(key) && e.pos.distance(w.player.pos) < r).count();
    let n0 = wolves(&w).len();
    println!("tick {}: pack of {} {} at {:?} (territory r {}), {} loaded; in view of spawn: woolback {} (40 m), fenhen {} (80 m), branchdeer {} (90 m)", w.tick, pack.want, pack.species, pack.den, pack.r, n0, near(&w, "woolback", 40.0), near(&w, "fenhen", 80.0), near(&w, "branchdeer", 90.0));
    assert!((4..=7).contains(&n0), "pack has {n0} wolves at the start");
    assert!(near(&w, "woolback", 40.0) >= 3, "no woolbacks grazing near the start");
    assert!(near(&w, "fenhen", 80.0) >= 1, "no fenhens by the water");
    assert!(near(&w, "branchdeer", 90.0) >= 1, "no branchdeer at the treeline");
    let per_day = w.settings.ticks_per_day(); let c = Vec3::new(pack.center.x as f32, 0.0, pack.center.z as f32);
    let (mut min_village, mut dusk_edge, mut min_pack, mut max_pack) = (f32::MAX, 0usize, usize::MAX, 0usize);
    for t in 0..3 * per_day {
        step(&mut w, &[]);
        if t % 100 == 0 {
            let ws = wolves(&w); min_pack = min_pack.min(ws.len()); max_pack = max_pack.max(ws.len());
            let v = Vec3::from(w.creatures.village);
            for (_, p) in &ws { if w.creatures.village_r > 0.0 { min_village = min_village.min((Vec3::new(p.x, 0.0, p.z) - Vec3::new(v.x, 0.0, v.z)).length() - w.creatures.village_r); } }
            if w.time.phase == Phase::Dusk && t % 400 == 0 && t < per_day { println!("dusk t {t}: village {:?} r {:.0}; wolves {:?}", w.creatures.village, w.creatures.village_r, w.ents.list.iter().filter(|e| e.brain.pack == 1).map(|e| (e.brain.state, e.pos.x as i32, e.pos.z as i32, e.brain.dest[0] as i32, e.brain.dest[2] as i32, e.tier, e.brain.food / 100)).collect::<Vec<_>>()); }
            if w.time.phase == Phase::Dusk { let toward = (Vec3::new(v.x, 0.0, v.z) - c).normalize_or_zero(); dusk_edge = dusk_edge.max(ws.iter().filter(|(_, p)| { let d = Vec3::new(p.x, 0.0, p.z) - c; d.length() > pack.r as f32 * 0.55 && d.normalize_or_zero().dot(toward) > 0.5 }).count()); }
        }
        if t % per_day == per_day - 1 { let prey = w.ents.list.iter().filter(|e| e.kind == EntKind::Creature && e.props.get(Prop::Edible) >= 30 && (Vec3::new(e.pos.x, 0.0, e.pos.z) - c).length() < pack.r as f32).count(); println!("day {}: pack {} loaded (+{} away), prey in the wood {}, kills by animals so far {}", t / per_day + 1, wolves(&w).len(), w.creatures.packs[0].virt, prey, w.creatures.kills_by_creatures); }
    }
    println!("three days: pack between {min_pack} and {max_pack}; closest a wolf came to the village edge {min_village:.0} m; most wolves at the village-side edge at dusk {dusk_edge}; village r {:.0}", w.creatures.village_r);
    assert!(min_pack >= 3 && max_pack <= 8, "pack not stable: {min_pack}..{max_pack}");
    assert!(w.creatures.kills_by_creatures >= 2, "nothing was hunted");
    assert!(min_village > 5.0, "a wolf came into the village ({min_village:.0} m)");
    assert!(dusk_edge >= 2, "the pack did not show at the wood's edge at dusk");
    // overhunting: kill three; the rest change
    let before: Vec<(u8, u8)> = wolves(&w).iter().filter_map(|(id, _)| w.ents.get(*id)).map(|e| (e.props.get(Prop::Fearful), e.props.get(Prop::Aggressive))).collect();
    let victims: Vec<EntityId> = wolves(&w).iter().take(3).map(|x| x.0).collect();
    for v in &victims { for _ in 0..12 { if w.ents.get(*v).is_none_or(|e| e.brain.state == State::Dead) { break; } w.hurt(*v, 400, DamageKind::Pierce, EntityId::PLAYER); for _ in 0..11 { step(&mut w, &[]); } } }
    for _ in 0..40 { step(&mut w, &[]); }
    let left: Vec<_> = wolves(&w).iter().filter_map(|(id, _)| w.ents.get(*id)).map(|e| (e.props.get(Prop::Fearful), e.props.get(Prop::Aggressive), e.props.get(Prop::Nocturnal), e.tint)).collect();
    println!("before the hunt (Fearful, Aggressive): {before:?}\nsurvivors (Fearful, Aggressive, Nocturnal, tint): {left:x?}; losses {}", w.creatures.packs[0].losses);
    assert_eq!(w.creatures.packs[0].losses, 3);
    assert!(!left.is_empty() && left.iter().all(|s| s.0 > s.1 && s.2 >= 80 && s.3 != 0), "survivors did not change: {left:?}");
    for _ in 0..per_day { step(&mut w, &[]); }
    let after = wolves(&w).len() + w.creatures.packs[0].virt as usize;
    println!("a day later the pack is {after}");
    assert!(after < pack.want as usize, "a hunted pack must come back slowly");
}
