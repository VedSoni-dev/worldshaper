//! Headless run of the simulation with a scripted player. Prints what happens and how long ticks take.
//! Usage: scripts/cargo-lock.sh run --release -p ws-sim --example headless -- [minutes=10] [--quiet] [--all]
use std::time::Instant;
use ws_sim::{script, World};
use ws_types::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let minutes: u64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(10);
    let quiet = args.iter().any(|a| a == "--quiet"); let all = args.iter().any(|a| a == "--all");
    let ticks = minutes * 60 * TPS as u64;
    let t0 = Instant::now();
    let mut w = World::new(WorldSettings { powers: Powers::Given, ..Default::default() }, &PlayerProfile::default());
    ws_sim::gifts::refund(&mut w, 500); // a full jar of Wonder, so that the script's making is paid for
    let mut cmds = Vec::new(); let mut vox = Vec::new(); let mut ren = Vec::new(); let mut want = Vec::new(); let mut snap = Snapshot::default();
    let mut times: Vec<u32> = Vec::with_capacity(ticks as usize);
    let (mut gen_ns, mut columns, mut sections, mut effects) = (0u128, 0usize, 0usize, 0usize);
    println!("world made in {:.1} ms; running {ticks} ticks ({minutes} min of play)", t0.elapsed().as_secs_f64() * 1e3);
    for _ in 0..ticks {
        let g = Instant::now();
        while !w.ready() { w.wanted(&mut want); columns += want.len(); w.pump_sync(); }
        gen_ns += g.elapsed().as_nanos();
        script::scripted(&w, &mut cmds);
        let t = Instant::now();
        w.advance(&cmds);
        w.snapshot(&mut snap);
        times.push(t.elapsed().as_micros() as u32);
        vox.clear(); w.voxel_events(&mut vox); sections += vox.len();
        ren.clear(); w.render_events(&mut ren); effects += ren.len();
        if !quiet { for e in w.events_this_tick() {
            if !all && matches!(e.kind, EventKind::Moved { .. } | EventKind::IdleFor { .. } | EventKind::Hurt { .. }) { continue; }
            println!("{:>6} ({:>5},{:>3},{:>5}) {:?}", e.tick, e.pos.x, e.pos.y, e.pos.z, e.kind);
        } }
        if w.tick.is_multiple_of(1200) { let p = w.player.pos; println!("-- minute {:>2}: at ({:.0}, {:.0}, {:.0}) hp {} food {} | {} columns, {} entities, {} laws, light backlog {}", w.tick / 1200, p.x, p.y, p.z, snap.hud.hp, snap.hud.food, w.cols.len(), w.ents.len(), w.law.laws.len(), w.lightq.backlog()); }
    }
    let first = times[0] as f64 / 1000.0;
    times.sort_unstable();
    let pct = |p: f64| times[((times.len() - 1) as f64 * p) as usize] as f64 / 1000.0;
    println!("ticks: {}  median {:.3} ms  p95 {:.3} ms  p99 {:.3} ms  max {:.3} ms  (first tick {first:.3} ms)", times.len(), pct(0.5), pct(0.95), pct(0.99), pct(1.0));
    println!("columns generated: {columns} in {:.0} ms ({:.2} ms each, outside the tick)", gen_ns as f64 / 1e6, gen_ns as f64 / 1e6 / columns.max(1) as f64);
    println!("section events: {sections}, render events: {effects}, history entries: {}, creations: {}", w.law.history.len(), w.creations.len());
    println!("state hash: {:016x}", w.state_hash());
}
