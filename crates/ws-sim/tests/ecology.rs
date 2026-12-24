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
