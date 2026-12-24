//! OWNER: creatures agent. Test-only: the tick taken apart phase by phase with a timer round each, to find
//! what makes single ticks slow. Mirrors `World::step`; if that changes, change this.
//! `scripts/cargo-lock.sh test --release -p ws-sim --lib -- --ignored --nocapture trace_tick_spikes`
use crate::*;
use std::time::Instant;

const PHASES: [&str; 16] = ["stream", "events", "player", "grid", "creatures", "items", "rules", "fluids", "fire+natives", "growth", "light", "craft+forming", "thinkers", "ops+laws", "spawn+sweep", "time+hud"];

fn traced_step(w: &mut World, t: &mut [f64; 16]) {
    let mut i = 0; let mut last = Instant::now();
    let mut lap = |t: &mut [f64; 16]| { let n = Instant::now(); t[i] = (n - last).as_secs_f64() * 1000.0; last = n; i += 1; };
    w.tick += 1;
    stream::step(w); lap(t);
    std::mem::swap(&mut w.events, &mut w.events_prev); w.carry_prev = w.carry; w.events.clear();
    let from = w.think_mark.min(w.events_prev.len()); w.events.extend(w.events_prev[from..].iter().cloned());
    w.carry = w.events.len(); w.think_mark = 0; w.edits_this_tick = 0;
    if !w.player.populated { ops::populate(w); }
    lap(t);
    if w.is_loaded(BlockPos::from_vec(w.player.pos)) { player::step(w); } else { w.player.prev = w.player.pos; } lap(t);
    w.ents.rebuild_grid(w.player.pos); lap(t);
    creatures::step(w); lap(t);
    ops::items_step(w); lap(t);
    rules::step(w); lap(t);
    if w.settings.rules.water_flows { fluids::step(w); } lap(t);
    fire::step(w); natives::step(w); lap(t);
    if w.settings.rules.plants_grow { growth::step(w); } lap(t);
    light::step(w); lap(t);
    gifts::step(w); inventory::step(w); ops::forming_step(w); ops::stamp_step(w); lap(t);
    let mut o = std::mem::take(&mut w.ops);
    { let mut m = std::mem::take(&mut w.mind); m.step(&*w, &w.events, &mut o); w.mind = m; }
    { let mut m = std::mem::take(&mut w.magic); m.step(&*w, &w.events, &mut o); w.magic = m; }
    if w.settings.rules.laws_enabled { let mut l = std::mem::take(&mut w.law); l.step(&*w, &w.events, &mut o); w.law = l; }
    { let mut d = std::mem::take(&mut w.director); d.step(&*w, &w.law, &w.events, &mut o); w.director = d; }
    w.think_mark = w.events.len();
    if !w.ops.is_empty() { o.append(&mut w.ops); } w.ops = o;
    lap(t);
    ops::npc_casts(w); for sp in w.magic.take_learned() { ops::learn_spell(w, sp); } ops::apply_ops(w); ops::refresh_laws(w, false); lap(t);
    spawn::step(w); w.ents.sweep(); lap(t);
    if w.render.len() > 8192 { let cut = w.render.len() - 4096; w.render.drain(..cut); }
    time::step(w); snapshot::hud_refresh(w); lap(t);
}

fn trace(name: &str, creature_pct: u16, ticks: u64, walk: bool) {
    let s = WorldSettings { mode: GameMode::Peaceful, ai_enabled: false, creature_pct, ..Default::default() };
    let mut w = World::new(s, &PlayerProfile::default());
    while !w.ready() { w.pump_sync(); }
    let home = w.player.pos;
    let (mut sum, mut max, mut over) = ([0.0f64; 16], [0.0f64; 16], [0u32; 16]);
    let mut worst: Vec<(f64, u64, [f64; 16], String)> = Vec::new(); let mut slow_ticks = 0;
    for n in 0..ticks {
        if walk && n % 3000 == 2999 { let k = (n / 3000) % 4; let (dx, dz) = [(0.0, 0.0), (60.0, 0.0), (60.0, 60.0), (0.0, 60.0)][k as usize]; let (x, z) = (home.x + dx, home.z + dz); let y = w.generator.surface(x as i32, z as i32).y.max(w.settings.sea_level as i32) as f32 + 2.0; commands::run(&mut w, &[Command::Teleport { x, y, z }]); }
        let pump0 = Instant::now(); let cols0 = w.cols.len(); while !w.ready() { w.pump_sync(); } let pump = pump0.elapsed().as_secs_f64() * 1000.0;
        let (ch0, ev0, en0, pf0) = (w.changes.len(), w.events.len(), w.ents.len(), w.creatures.scratch.pf.expanded_total);
        let mut t = [0.0; 16]; traced_step(&mut w, &mut t);
        let total: f64 = t.iter().sum();
        for i in 0..16 { sum[i] += t[i]; if t[i] > max[i] { max[i] = t[i]; } if t[i] > 2.0 { over[i] += 1; } }
        if total > 8.0 { slow_ticks += 1; }
        if worst.len() < 12 || total > worst.last().map(|x| x.0).unwrap_or(0.0) {
            let note = format!("cols {}->{} staged {} (pump {:.1} ms outside the tick) edits {} changes {}->{} events {}->{} ents {}->{} path nodes {} regrow {} law_sig {}", cols0, w.cols.len(), w.cols.staged.len(), pump, w.edits_this_tick, ch0, w.changes.len(), ev0, w.events.len(), en0, w.ents.len(), w.creatures.scratch.pf.expanded_total - pf0, (w.tick / 10).is_multiple_of(60) && w.tick.is_multiple_of(10), w.law_sig);
            worst.push((total, w.tick, t, note)); worst.sort_by(|a, b| b.0.total_cmp(&a.0)); worst.truncate(12);
        }
    }
    println!("\n== {name}: {ticks} ticks, mean whole tick {:.3} ms, ticks over 8 ms: {slow_ticks}", sum.iter().sum::<f64>() / ticks as f64);
    println!("  {:<14} {:>9} {:>9} {:>8}", "phase", "mean ms", "max ms", ">2 ms");
    for i in 0..16 { println!("  {:<14} {:>9.4} {:>9.2} {:>8}", PHASES[i], sum[i] / ticks as f64, max[i], over[i]); }
    println!("  slowest ticks:");
    for (total, tick, t, note) in &worst { let mut top: Vec<(f64, &str)> = t.iter().copied().zip(PHASES).collect(); top.sort_by(|a, b| b.0.total_cmp(&a.0)); println!("   tick {tick:>6} {total:>7.2} ms: {} {:.2}, {} {:.2}, {} {:.2} | {note}", top[0].1, top[0].0, top[1].1, top[1].0, top[2].1, top[2].0); }
}

#[test] #[ignore] fn trace_tick_spikes() {
    trace("valley, standing still", 100, 30_000, false);
    trace("valley, walking a 60 m square", 100, 30_000, true);
    trace("valley at 300 % density", 300, 30_000, false);
}
