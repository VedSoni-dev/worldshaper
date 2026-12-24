//! Soak run: hours of a scripted wanderer, with memory and tick-time logging, to catch leaks and drift.
//! Usage: scripts/cargo-lock.sh run --release -p ws-sim --example longrun -- [hours=5] [--log-minutes 10] [--no-save] [--single]
//!
//! By default two identical worlds run in lockstep on the same commands. The tick time that is reported is the
//! faster of the two, which filters out the moments when the machine was busy with something else, and the pair
//! is compared every tick, so a loss of determinism is caught at the tick where it happens. `--single` runs one.
//! `--slow-out <file>` writes every tick over 3 ms (tick, microseconds, heaviest phase, its microseconds).
//! `--no-save` never calls `take_dirty`, as a headless run without a store would (edited sections stay parked).
use std::time::Instant;
use ws_sim::{script, World};
use ws_types::*;

/// Resident memory of this process in MB (asks `ps`, so no extra dependency).
fn rss_mb() -> f64 {
    std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok()).map(|kb| kb / 1024.0).unwrap_or(0.0)
}
fn new_world() -> World {
    let mut w = World::new(WorldSettings { powers: Powers::Given, ..Default::default() }, &PlayerProfile::default());
    w.gifts.wonder = 500; // a full jar of Wonder, so that the script's making is paid for
    w.set_profile(true);
    w
}
/// Cheap per-tick fingerprint of what must be equal in two identical worlds.
fn finger(w: &World) -> (u32, u32, u32, usize, usize, i32) { let p = w.player.pos; (p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), w.ents.len(), w.events_this_tick().len(), w.player.hp) }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hours: f64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(5.0);
    let log_min: u64 = args.iter().position(|a| a == "--log-minutes").and_then(|i| args.get(i + 1)).and_then(|a| a.parse().ok()).unwrap_or(10);
    let saving = !args.iter().any(|a| a == "--no-save");
    let twin = !args.iter().any(|a| a == "--single");
    let slow_out = args.iter().position(|a| a == "--slow-out").and_then(|i| args.get(i + 1)).cloned();
    let ticks = (hours * 3600.0 * TPS as f64) as u64; let window = log_min * 60 * TPS as u64;
    let mut w = new_world();
    let mut w2 = if twin { Some(new_world()) } else { None };
    let mut me = script::Wanderer::default();
    let (mut cmds, mut vox, mut ren, mut want) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut snap = Snapshot::default();
    let mut times: Vec<u32> = Vec::with_capacity(window as usize);
    let (mut columns, mut gen_ns, mut saved_sections, mut events) = (0usize, 0u128, 0usize, 0usize);
    let mut slow: Vec<(u32, u64, &'static str, u32)> = Vec::new(); // us, tick, heaviest phase, its us
    let mut diverged: Option<u64> = None;
    let mut rows: Vec<(u64, f64, f64, f64)> = Vec::new(); // tick, rss, p50, p99
    let t0 = Instant::now();
    println!("{hours} h of play = {ticks} ticks; a line every {log_min} min; {}; {}", if saving { "edited sections are taken as a save would every 30 s" } else { "nothing is ever saved" }, if twin { "two worlds in lockstep, the faster tick counts (memory is for both)" } else { "one world" });
    println!("{:>6} {:>8} {:>7} {:>7} {:>7} {:>8} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5} {:>6} {:>7} {:>6}  where", "min", "rss MB", "p50 ms", "p99 ms", "max ms", "max at", "cols", "stage", "parked", "ents", "items", "laws", "hist", "save KB", "deaths");
    for _ in 0..ticks {
        let g = Instant::now();
        while !w.ready() { w.wanted(&mut want); columns += want.len(); w.pump_sync(); }
        if let Some(b) = &mut w2 { while !b.ready() { b.pump_sync(); } }
        gen_ns += g.elapsed().as_nanos();
        script::wander(&w, &mut me, &mut cmds);
        let t = Instant::now();
        w.advance(&cmds);
        w.snapshot(&mut snap);
        let mut us = t.elapsed().as_micros() as u32;
        let mut top = w.phase_times().iter().copied().max_by_key(|p| p.1).unwrap_or(("", 0));
        vox.clear(); w.voxel_events(&mut vox); ren.clear(); w.render_events(&mut ren);
        if let Some(b) = &mut w2 {
            let t = Instant::now();
            b.advance(&cmds);
            b.snapshot(&mut snap);
            let us2 = t.elapsed().as_micros() as u32;
            if us2 < us { us = us2; top = b.phase_times().iter().copied().max_by_key(|p| p.1).unwrap_or(("", 0)); }
            vox.clear(); b.voxel_events(&mut vox); ren.clear(); b.render_events(&mut ren);
            if diverged.is_none() && finger(&w) != finger(b) { diverged = Some(w.tick); println!("!! the two worlds differ from tick {}", w.tick); }
            if saving && w.tick.is_multiple_of(600) { b.take_dirty(); }
        }
        times.push(us);
        if us > 3000 { slow.push((us, w.tick, top.0, top.1)); }
        events += w.events_this_tick().len();
        if saving && w.tick.is_multiple_of(600) { saved_sections += w.take_dirty().len(); }
        if w.tick.is_multiple_of(window) {
            let (worst, at) = times.iter().enumerate().max_by_key(|x| *x.1).map(|(i, v)| (*v, w.tick - window + 1 + i as u64)).unwrap_or((0, 0));
            times.sort_unstable();
            let pct = |p: f64| times[((times.len() - 1) as f64 * p) as usize] as f64 / 1000.0;
            let save_kb: usize = w.save().state.iter().map(|s| s.1.len()).sum::<usize>() / 1024;
            let items = w.ents.list.iter().filter(|e| e.kind == EntKind::Item).count();
            let rss = rss_mb(); let p = w.player.pos;
            w.snapshot(&mut snap);
            println!("{:>6} {:>8.1} {:>7.3} {:>7.3} {:>7.3} {:>8} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5} {:>6} {:>7} {:>6}  ({:.0}, {:.0}, {:.0}) {}", w.tick / 1200, rss, pct(0.5), pct(0.99), worst as f64 / 1000.0, at, w.cols.len(), w.cols.staged.len(), w.parked.len(), w.ents.len(), items, w.law.laws.len(), w.law.history.len(), save_kb, me.deaths, p.x, p.y, p.z, snap.hud.biome);
            rows.push((w.tick, rss, pct(0.5), pct(0.99)));
            times.clear();
        }
    }
    println!("done in {:.0} s of wall time; {columns} columns generated in {:.0} s outside the tick; {saved_sections} sections handed to the save; {events} events", t0.elapsed().as_secs_f64(), gen_ns as f64 / 1e9);
    println!("the wanderer walked about {:.1} km and died {} times", me.walked / 1000.0, me.deaths);
    if let Some(path) = slow_out { let text: String = slow.iter().map(|s| format!("{} {} {} {}\n", s.1, s.0, s.2, s.3)).collect(); if let Err(e) = std::fs::write(&path, text) { println!("could not write {path}: {e}"); } }
    slow.sort_by_key(|s| std::cmp::Reverse(s.0));
    println!("ticks over 3 ms: {}{}", slow.len(), if slow.is_empty() { String::new() } else { format!("; the worst: {}", slow.iter().take(6).map(|s| format!("{:.1} ms at tick {} ({} {:.1} ms)", s.0 as f64 / 1000.0, s.1, s.2, s.3 as f64 / 1000.0)).collect::<Vec<_>>().join(", ")) });
    if rows.len() >= 4 {
        // drift: compare the second quarter with the last quarter (the first is warm-up)
        let q = rows.len() / 4; let mean = |r: &[(u64, f64, f64, f64)], f: fn(&(u64, f64, f64, f64)) -> f64| r.iter().map(f).sum::<f64>() / r.len().max(1) as f64;
        let (a, b) = (&rows[q..2 * q], &rows[rows.len() - q..]);
        let hrs = (b[b.len() - 1].0 - a[0].0) as f64 / 72_000.0;
        println!("memory: {:.1} MB -> {:.1} MB ({:+.1} MB per hour)", mean(a, |r| r.1), mean(b, |r| r.1), (mean(b, |r| r.1) - mean(a, |r| r.1)) / hrs.max(0.01));
        println!("tick p99: {:.3} ms -> {:.3} ms; median {:.3} ms -> {:.3} ms", mean(a, |r| r.3), mean(b, |r| r.3), mean(a, |r| r.2), mean(b, |r| r.2));
    }
    let mut blobs: Vec<(String, usize)> = w.save().state.into_iter().map(|s| (s.0, s.1.len())).collect(); blobs.sort_by_key(|a| std::cmp::Reverse(a.1));
    println!("saved state by part (bytes): {}", blobs.iter().map(|b| format!("{} {}", b.0, b.1)).collect::<Vec<_>>().join(", "));
    let h = w.state_hash();
    match &w2 { Some(b) => { let h2 = b.state_hash(); println!("state hash: {h:016x} and {h2:016x}: {}", if h == h2 && diverged.is_none() { "the two worlds stayed identical" } else { "THE TWO WORLDS DIFFER" }); } None => println!("state hash: {h:016x}") }
}
