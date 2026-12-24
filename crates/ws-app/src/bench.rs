//! `worldshaper bench` and `bench-compare` (performance.md 12).
//! Render scenarios run the real game offscreen at 1920x1080 with the governor locked at its best level.
use crate::camera::PITCH_LIMIT;
use crate::game::{self, GameOpts, InputEvent, StartMode};
use crate::offscreen::Offscreen;
use crate::persona::{persona, Brain};
use crate::platform::{self, now_s, Thermal};
use crate::pool::{default_layout, Pool};
use crate::stats::{percentile_in_place, summarize};
use crate::syncworld::SyncWorld;
use crate::Args;
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use ws_types::*;

pub const SCENARIOS: &[&str] = &["boot", "load_classic", "valley_idle", "fly_stream", "dig_build", "crowd", "flood_fire", "cave_dense", "sim_only"];
const SCHEMA: u32 = 1;

#[derive(Default, Clone)]
struct Run {
    frame: Vec<f32>, tick: Vec<f32>, cpu: Vec<f32>, gpu: Vec<f32>, load_ms: Option<f32>, boot_ms: Option<f32>, mem_peak_mb: f32, frames: u64, ticks: u64,
    hot_frame: u64, hot_tick: u64, stall_ms: f32, draws: u32, quads: u32, sections: u32, ents: u32, cols_per_s: f32, remesh_p95: Option<f32>, remesh_n: usize, hash: Option<u64>, thermal: (Thermal, Thermal), slips: u64, note: Option<String>,
}

struct Cfg { secs: f64, ticks: u64, runs: usize, warmup: bool, fps: u32, workers: Option<(usize, usize)>, w: u32, h: u32 }

pub fn run(args: &Args) -> i32 {
    let which = args.value("--scenario").unwrap_or("all");
    let names: Vec<&str> = if which == "all" { SCENARIOS.to_vec() } else { which.split(',').collect() };
    if let Some(bad) = names.iter().find(|n| !SCENARIOS.contains(n)) { eprintln!("bench: unknown scenario {bad:?}. Known: {}", SCENARIOS.join(", ")); return 2; }
    let quick = args.flag("--quick");
    let runs = args.num("--runs", if quick { 1 } else { 5 }).max(1);
    let cfg = Cfg { secs: args.num("--seconds", if quick { 5.0 } else { 0.0 }), ticks: args.num("--ticks", if quick { 1200 } else { 6000 }), runs, warmup: runs > 1, fps: args.num("--fps", 60), workers: args.workers(), w: args.num("--width", 1920), h: args.num("--height", 1080) };
    // Benchmarks never read or write the player's library.
    let home = std::env::temp_dir().join(format!("worldshaper-bench-{}", std::process::id()));
    unsafe { std::env::set_var("WORLDSHAPER_HOME", &home); }
    let hw = platform::hardware();
    let mut doc = header(&hw, &cfg);
    let mut scenarios = Map::new();
    for name in &names {
        eprintln!("bench: {name} ({} run{}{})", cfg.runs, if cfg.runs == 1 { "" } else { "s" }, if cfg.warmup { " + warm-up" } else { "" });
        scenarios.insert(name.to_string(), scenario(name, &cfg, cfg.runs));
    }
    doc["scenarios"] = Value::Object(scenarios);
    let gates = absolute_gates(&doc, hw.is_target());
    doc["gates"] = json!(gates.iter().map(|g| json!({ "scenario": g.0, "gate": g.1, "pass": g.2, "value": g.3, "limit": g.4 })).collect::<Vec<_>>());
    let mut failed = gates.iter().any(|g| !g.2);

    if let Some(base_path) = args.path("--compare") {
        match read_json(&base_path) {
            Ok(base) => {
                let mut findings = compare(&base, &doc);
                // Ambiguous results get one rerun with 10 runs, then a final call.
                let rerun: Vec<String> = findings.iter().filter(|f| f.verdict == Verdict::Rerun).map(|f| f.scenario.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
                for name in &rerun { eprintln!("bench: rerunning {name} with 10 runs"); doc["scenarios"][name] = scenario(name, &cfg, 10); }
                if !rerun.is_empty() { findings = compare(&base, &doc); for f in &mut findings { if f.verdict == Verdict::Rerun { f.verdict = if f.delta > 0.10 * f.base { Verdict::Regress } else { Verdict::Warn }; } } }
                print_findings(&findings);
                doc["compare"] = json!({ "base": base_path.to_string_lossy(), "findings": findings.iter().map(Finding::json).collect::<Vec<_>>() });
                failed |= findings.iter().any(|f| f.verdict == Verdict::Regress);
            }
            Err(e) => { eprintln!("bench: cannot read baseline: {e}"); failed = true; }
        }
    }
    let out = args.path("--out").unwrap_or_else(|| std::path::PathBuf::from(format!("bench/{}.json", doc["git"].as_str().unwrap_or("unknown"))));
    if let Some(d) = out.parent() { let _ = std::fs::create_dir_all(d); }
    let text = serde_json::to_string_pretty(&doc).unwrap_or_default();
    if let Err(e) = std::fs::write(&out, &text) { eprintln!("bench: cannot write {}: {e}", out.display()); return 1; }
    for g in &gates { eprintln!("  {} {:<13} {:<28} {:.3} (limit {:.3})", if g.2 { "ok  " } else { "FAIL" }, g.0, g.1, g.3, g.4); }
    eprintln!("bench: wrote {}", out.display());
    let _ = std::fs::remove_dir_all(&home);
    if failed { 1 } else { 0 }
}

pub fn compare_cmd(args: &Args) -> i32 {
    let files = args.free();
    if files.len() != 2 { eprintln!("bench-compare <base.json> <new.json>"); return 2; }
    let (base, new) = match (read_json(std::path::Path::new(files[0])), read_json(std::path::Path::new(files[1]))) { (Ok(a), Ok(b)) => (a, b), (a, b) => { eprintln!("bench-compare: {}", a.err().or(b.err()).unwrap_or_default()); return 2; } };
    let findings = compare(&base, &new);
    print_findings(&findings);
    if findings.iter().any(|f| f.verdict == Verdict::Regress) { 1 } else { 0 }
}

fn read_json(p: &std::path::Path) -> Result<Value, String> { serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| format!("{}: {e}", p.display())) }

fn header(hw: &platform::Hardware, cfg: &Cfg) -> Value {
    let git = std::process::Command::new("git").args(["rev-parse", "--short", "HEAD"]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "unknown".into());
    let (hot, cold) = cfg.workers.unwrap_or_else(default_layout);
    json!({ "schema": SCHEMA, "git": git,
        "hardware": { "model": hw.model, "chip": hw.chip, "cores": format!("{}P+{}E", hw.p_cores, hw.e_cores), "ram_gb": hw.ram_gb, "os": hw.os, "display": format!("{}x{}@offscreen", cfg.w, cfg.h), "power": if platform::on_battery() { "battery" } else { "ac" }, "target_verified": hw.is_target(), "workers": format!("{hot},{cold}") },
        "method": { "render": "offscreen, governor locked at best quality", "fps_pacing": cfg.fps, "frame_ms": "main-thread time of one whole frame (input, UI, scheduling, encode, submit)", "discarded_s": 3, "warmup_run": cfg.warmup } })
}

fn scenario(name: &str, cfg: &Cfg, runs: usize) -> Value {
    let mut all = Vec::new();
    let total = runs + cfg.warmup as usize;
    for i in 0..total {
        wait_cool();
        let r = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_once(name, cfg, i))) {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => Run { note: Some(e), ..Default::default() },
            Err(p) => Run { note: Some(format!("crashed: {}", crate::simthread::panic_text(&p))), ..Default::default() },
        };
        if let Some(n) = &r.note { eprintln!("  run {i}: {n}"); }
        if i == 0 && cfg.warmup { continue; }
        all.push(r);
    }
    summarize_runs(&all)
}

/// Wait (up to two minutes) for the Mac to cool down before a run.
fn wait_cool() { let until = now_s() + 120.0; while platform::thermal_state() != Thermal::Nominal && now_s() < until { std::thread::sleep(std::time::Duration::from_secs(2)); } }

fn med_mad(v: &[f32]) -> (f32, f32) { let s = summarize(v); (s.median, s.mad) }

fn summarize_runs(runs: &[Run]) -> Value {
    let per = |f: &dyn Fn(&Run) -> Option<f32>| -> Vec<f32> { runs.iter().filter_map(f).collect() };
    let dist = |samples: &dyn Fn(&Run) -> &Vec<f32>| -> Value {
        let have: Vec<&Run> = runs.iter().filter(|r| !samples(r).is_empty()).collect();
        if have.is_empty() { return Value::Null; }
        let stat = |q: f32| -> Vec<f32> { have.iter().map(|r| { let mut v = samples(r).clone(); percentile_in_place(&mut v, q) }).collect() };
        let (median, mad) = med_mad(&stat(0.5)); let (p95, _) = med_mad(&stat(0.95)); let (p99, p99_mad) = med_mad(&stat(0.99));
        let max = have.iter().map(|r| samples(r).iter().copied().fold(0.0, f32::max)).fold(0.0, f32::max);
        json!({ "median": median, "mad": mad, "p95": p95, "p99": p99, "p99_mad": p99_mad, "max": max })
    };
    let scalar = |v: Vec<f32>| -> Value { if v.is_empty() { Value::Null } else { let (m, d) = med_mad(&v); json!({ "median": m, "mad": d }) } };
    let hashes: Vec<String> = runs.iter().filter_map(|r| r.hash).map(|h| format!("{h:016x}")).collect();
    let frames: u64 = runs.iter().map(|r| r.frames).sum(); let ticks: u64 = runs.iter().map(|r| r.ticks).sum();
    let worst = |f: &dyn Fn(&Run) -> Thermal| runs.iter().map(f).max().unwrap_or(Thermal::Nominal);
    json!({
        "runs": runs.len(), "thermal_start": worst(&|r| r.thermal.0).label(), "thermal_end": worst(&|r| r.thermal.1).label(), "tainted": worst(&|r| r.thermal.0) != Thermal::Nominal || platform::on_battery(),
        "frame_ms": dist(&|r| &r.frame), "tick_ms": dist(&|r| &r.tick), "render_cpu_ms": dist(&|r| &r.cpu), "render_gpu_ms": dist(&|r| &r.gpu),
        "boot_ms": scalar(per(&|r| r.boot_ms)), "load_ms": scalar(per(&|r| r.load_ms)), "mem_peak_mb": scalar(per(&|r| (r.mem_peak_mb > 0.0).then_some(r.mem_peak_mb))),
        "hot_allocs_per_frame": if frames > 0 { json!(runs.iter().map(|r| r.hot_frame).sum::<u64>() as f64 / frames as f64) } else { Value::Null },
        "hot_allocs_per_tick": if ticks > 0 { json!(runs.iter().map(|r| r.hot_tick).sum::<u64>() as f64 / ticks as f64) } else { Value::Null },
        "hot_allocs_total": runs.iter().map(|r| r.hot_frame + r.hot_tick).max().unwrap_or(0),
        "sim_stall_ms": runs.iter().map(|r| r.stall_ms).fold(0.0, f32::max), "sim_slips": runs.iter().map(|r| r.slips).max().unwrap_or(0),
        "draw_calls": runs.iter().map(|r| r.draws).max().unwrap_or(0), "quads": runs.iter().map(|r| r.quads).max().unwrap_or(0), "sections_drawn": runs.iter().map(|r| r.sections).max().unwrap_or(0), "entities": runs.iter().map(|r| r.ents).max().unwrap_or(0),
        "columns_per_s": scalar(per(&|r| (r.cols_per_s > 0.0).then_some(r.cols_per_s))), "remesh_latency_p95_ms": scalar(per(&|r| r.remesh_p95)), "remesh_samples": runs.iter().map(|r| r.remesh_n).sum::<usize>(),
        "state_hash": hashes.first().cloned(), "state_hash_stable": hashes.windows(2).all(|w| w[0] == w[1]),
        "notes": runs.iter().filter_map(|r| r.note.clone()).collect::<Vec<_>>(),
    })
}

fn duration(name: &str, cfg: &Cfg) -> f64 { if cfg.secs > 0.0 { cfg.secs } else { match name { "fly_stream" => 60.0, _ => 30.0 } } }

fn run_once(name: &str, cfg: &Cfg, index: usize) -> Result<Run, String> {
    if name == "sim_only" { return sim_only(cfg); }
    let mut r = Run { thermal: (platform::thermal_state(), Thermal::Nominal), ..Default::default() };
    let t_start = now_s();
    let start = if name == "boot" { StartMode::Home } else { StartMode::New { name: game::CLASSIC_NAME.into(), settings: Box::default(), persist: false } };
    let mut off = Offscreen::new(cfg.w, cfg.h, GameOpts { start, automation: true, workers: cfg.workers, job_delay_ms: 0, lock_quality: true, ai: None })?;
    off.fps = cfg.fps;
    off.frames(2);
    off.game.renderer.capture(16, 9); // the first frame has really been drawn
    // The first run of the process includes everything since launch; later runs only what a relaunch would redo here.
    r.boot_ms = Some(((now_s() - if index == 0 { 0.0 } else { t_start }) * 1000.0) as f32);
    if name == "boot" { r.mem_peak_mb = platform::footprint_bytes() as f32 / 1048576.0; off.game.shutdown(); r.thermal.1 = platform::thermal_state(); return Ok(r); }

    let t_load = now_s();
    if !off.wait_playing(120.0) { off.game.shutdown(); return Err("the world did not become playable within 120 s".into()); }
    r.load_ms = Some(((now_s() - t_load) * 1000.0) as f32);
    if name == "load_classic" { r.mem_peak_mb = platform::footprint_bytes() as f32 / 1048576.0; off.game.shutdown(); r.thermal.1 = platform::thermal_state(); return Ok(r); }

    setup(name, &mut off);
    off.wait_idle(30.0);
    off.run(3.0, |g, _| drive(name, g, 0.0));
    // ---- measured window ----
    let secs = duration(name, cfg);
    let sh = off.game.sim_shared().cloned().ok_or("no world")?;
    let (tick0, stall0, slips0, hot_tick0, ticks0, cols0) = (sh.tick_ms.count(), sh.stall_ns.load(Relaxed), sh.slips.load(Relaxed), sh.hot_allocs.load(Relaxed), sh.ticks_run.load(Relaxed), sh.cols_provided.load(Relaxed));
    let (hot0, frames0) = (off.game.hot_allocs, off.game.frames);
    off.game.meshes.latency_ms.clear();
    let t0 = now_s();
    let mut next_mem = 0.0;
    off.run(secs, |g, rep| {
        let t = now_s() - t0;
        drive(name, g, t);
        r.frame.push(rep.frame_ms); r.cpu.push(rep.stats.cpu_ms); r.gpu.push(rep.stats.gpu_ms);
        r.draws = r.draws.max(rep.stats.draws); r.quads = r.quads.max(rep.stats.quads); r.sections = r.sections.max(rep.stats.sections); r.ents = r.ents.max(rep.stats.ents);
        if t >= next_mem { next_mem = t + 0.5; r.mem_peak_mb = r.mem_peak_mb.max(platform::footprint_bytes() as f32 / 1048576.0); }
    });
    let took = (now_s() - t0).max(1e-6);
    sh.tick_ms.read_since(tick0, &mut r.tick);
    r.frames = off.game.frames - frames0; r.ticks = sh.ticks_run.load(Relaxed) - ticks0;
    r.hot_frame = off.game.hot_allocs - hot0; r.hot_tick = sh.hot_allocs.load(Relaxed) - hot_tick0;
    r.stall_ms = (sh.stall_ns.load(Relaxed) - stall0) as f32 / 1e6; r.slips = sh.slips.load(Relaxed) - slips0;
    r.cols_per_s = (sh.cols_provided.load(Relaxed) - cols0) as f32 / took as f32;
    r.remesh_n = off.game.meshes.latency_ms.len();
    if !off.game.meshes.latency_ms.is_empty() { r.remesh_p95 = Some(off.game.meshes.latency_ms.percentile(0.95)); }
    r.hash = None;
    off.game.shutdown();
    r.thermal.1 = platform::thermal_state();
    Ok(r)
}

fn creative(off: &mut Offscreen) {
    let mut s = (*off.game.snapshot().hud.settings).clone();
    s.mode = GameMode::Creative;
    off.game.command(Command::SetOptions(Box::new(s)));
    off.frames(6);
}

/// One-off preparation after the world is playable.
fn setup(name: &str, off: &mut Offscreen) {
    let pos = off.game.snapshot().player.pos;
    match name {
        "fly_stream" => {
            creative(off);
            off.game.command(Command::Teleport { x: pos.x, y: pos.y + 40.0, z: pos.z });
            off.game.command(Command::SetFly(true));
            off.frames(10);
            off.action(Action::Forward, true); off.action(Action::Sprint, true);
        }
        "dig_build" => { creative(off); off.game.command(Command::CreativeGive { thing: Thing::block(Sym::new("stone")), count: 64 }); off.game.command(Command::SelectSlot(0)); off.frames(6); }
        "crowd" => {
            let mut s = (*off.game.snapshot().hud.settings).clone();
            s.creature_pct = 300; s.villager_count = 64;
            off.game.command(Command::SetOptions(Box::new(s)));
            off.game.command(Command::SkipTicks(0));
            off.run(8.0, |_, _| {});
        }
        "flood_fire" => {
            creative(off);
            let Some(generator) = off.game.generator().cloned() else { return };
            // Highest ground within 96 m becomes the spring; the fire starts where the trees are thickest.
            let (mut top, mut forest) = ((pos.x as i32, pos.z as i32, i32::MIN), (pos.x as i32, pos.z as i32, 0u8));
            for dz in (-96..=96).step_by(8) { for dx in (-96..=96).step_by(8) {
                let (x, z) = (pos.x as i32 + dx, pos.z as i32 + dz);
                let s = generator.surface(x, z);
                if !s.water && s.y > top.2 { top = (x, z, s.y); }
                if s.canopy > forest.2 { forest = (x, z, s.canopy); }
            } }
            off.game.look.pitch = -PITCH_LIMIT;
            place_grid(off, top.0, top.1, &generator, "water", 8);
            place_grid(off, forest.0, forest.1, &generator, "emberflow", 6);
            off.game.command(Command::Teleport { x: pos.x, y: pos.y + 12.0, z: pos.z });
            off.game.command(Command::SetFly(true));
            off.frames(10);
        }
        "cave_dense" => {
            creative(off);
            off.game.command(Command::SetFly(true));
            off.game.command(Command::Teleport { x: pos.x, y: 44.0, z: pos.z });
            off.frames(20);
            off.action(Action::Forward, true);
        }
        _ => {}
    }
}

/// Place an n x n grid of one block from above, 2 m apart.
fn place_grid(off: &mut Offscreen, cx: i32, cz: i32, generator: &ws_gen::Generator, block: &str, n: i32) {
    off.game.command(Command::CreativeGive { thing: Thing::block(Sym::new(block)), count: 64 });
    off.game.command(Command::SelectSlot(0));
    off.game.command(Command::SetFly(true));
    for i in 0..n * n {
        let (x, z) = (cx + (i % n - n / 2) * 2, cz + (i / n - n / 2) * 2);
        let y = generator.surface(x, z).y;
        off.game.command(Command::Teleport { x: x as f32 + 0.5, y: y as f32 + 3.0, z: z as f32 + 0.5 });
        off.frames(4);
        off.game.command(Command::Place);
        off.frames(2);
    }
}

/// Per-frame scripted input during warm-up and measurement.
fn drive(name: &str, g: &mut game::Game, t: f64) {
    match name {
        "fly_stream" => { g.look.yaw = ((t / 15.0).floor() as f32) * std::f32::consts::FRAC_PI_2; g.look.pitch = -0.1; }
        "dig_build" => {
            // 20 edits a second within 8 m: place a block, then dig one, sweeping a circle on the ground.
            let step = (t * 20.0) as u64;
            g.look.yaw = (step as f32 * 0.37) % std::f32::consts::TAU; g.look.pitch = -0.75 - ((step % 5) as f32) * 0.12;
            thread_local! { static LAST: std::cell::Cell<u64> = const { std::cell::Cell::new(u64::MAX) }; }
            if LAST.with(|l| l.replace(step)) != step { if step.is_multiple_of(2) { g.command(Command::Place); } else { g.command(Command::Dig(true)); } }
        }
        "cave_dense" => { g.look.yaw = (t as f32 * 0.25) % std::f32::consts::TAU; g.look.pitch = (t as f32 * 0.4).sin() * 0.4; g.input(InputEvent::Motion { dx: 0.0, dy: 0.0 }); }
        _ => {}
    }
}

/// Headless: a busy persona, a crowded world and a flood, then the state hash.
fn sim_only(cfg: &Cfg) -> Result<Run, String> {
    let mut r = Run { thermal: (platform::thermal_state(), Thermal::Nominal), ..Default::default() };
    let (hot, cold) = cfg.workers.unwrap_or_else(default_layout);
    let pool = Arc::new(Pool::new(hot, cold));
    let settings = WorldSettings { creature_pct: 300, villager_count: 64, mode: GameMode::Creative, ai_enabled: false, ..Default::default() };
    let t0 = now_s();
    let mut w = SyncWorld::new(settings.clone(), &PlayerProfile::default(), pool);
    r.load_ms = Some(((now_s() - t0) * 1000.0) as f32);
    let mut brain = Brain::new(persona("trickster").ok_or("no persona")?, settings.seed);
    let water = Thing::block(Sym::new("water"));
    for i in 0..cfg.ticks {
        let mut cmds: Vec<Command> = brain.think(&w.snap, &w.registry, &w.generator).to_vec();
        // A steady trickle of water sources keeps the fluid system loaded.
        if i == 10 { cmds.push(Command::CreativeGive { thing: water, count: 64 }); }
        if i > 200 && i % 90 == 0 && i < 200 + 64 * 90 { if let Some(s) = w.snap.hud.slots.iter().take(9).position(|s| s.thing == water && !s.is_empty()) { cmds.push(Command::SelectSlot(s as u8)); cmds.push(Command::Place); } }
        w.tick(&cmds);
        if i % 200 == 0 { r.mem_peak_mb = r.mem_peak_mb.max(platform::footprint_bytes() as f32 / 1048576.0); }
    }
    // Skip start-up ticks, as the frame scenarios skip their first seconds.
    let skip = (w.tick_ms.len() / 20).min(60);
    r.tick = w.tick_ms[skip..].to_vec(); r.ticks = r.tick.len() as u64;
    r.ents = w.snap.ents.len() as u32;
    r.hash = Some(w.world.state_hash());
    r.thermal.1 = platform::thermal_state();
    Ok(r)
}

// ---------------------------------------------------------------- gates and comparison
type Gate = (String, &'static str, bool, f64, f64);

/// Absolute gates (12.2). Off the target machine the tick gate is the proxy of half the budget.
fn absolute_gates(doc: &Value, target: bool) -> Vec<Gate> {
    let mut out: Vec<Gate> = Vec::new();
    let Some(sc) = doc["scenarios"].as_object() else { return out };
    let tick_limit = if target { 8.0 } else { 4.0 };
    for (name, s) in sc {
        if let Some(p99) = s["tick_ms"]["p99"].as_f64() { out.push((name.clone(), if target { "tick p99 < 8 ms" } else { "tick p99 < 4 ms (proxy)" }, p99 < tick_limit, p99, tick_limit)); }
        if let Some(m) = s["mem_peak_mb"]["median"].as_f64() { out.push((name.clone(), "memory peak < 1300 MB", m < 1300.0, m, 1300.0)); }
        if s["state_hash"].is_string() { let ok = s["state_hash_stable"].as_bool().unwrap_or(false); out.push((name.clone(), "state hash equal across runs", ok, ok as u8 as f64, 1.0)); }
        if name == "valley_idle" {
            for k in ["hot_allocs_per_frame", "hot_allocs_per_tick"] { if let Some(v) = s[k].as_f64() { out.push((name.clone(), if k.ends_with("frame") { "0 hot allocations per frame" } else { "0 hot allocations per tick" }, v == 0.0, v, 0.0)); } }
        } else if let Some(v) = s["hot_allocs_total"].as_f64() && s["frame_ms"].is_object() { out.push((name.clone(), "<= 64 hot allocations", v <= 64.0, v, 64.0)); }
        if name == "boot" && let Some(v) = s["boot_ms"]["median"].as_f64() { out.push((name.clone(), "launch to first frame < 3000 ms", v < 3000.0, v, 3000.0)); }
        if name == "load_classic" && let Some(v) = s["load_ms"]["median"].as_f64() { out.push((name.clone(), "world load < 5000 ms", v < 5000.0, v, 5000.0)); }
        if name == "fly_stream" && let Some(v) = s["sim_stall_ms"].as_f64() { out.push((name.clone(), "no sim stall while flying", v == 0.0, v, 0.0)); }
        if name == "dig_build" && let Some(v) = s["remesh_latency_p95_ms"]["median"].as_f64() { out.push((name.clone(), "remesh latency p95 <= 35 ms", v <= 35.0, v, 35.0)); }
        if name == "cave_dense" && let Some(v) = s["draw_calls"].as_f64() { out.push((name.clone(), "draw calls <= 1200", v <= 1200.0, v, 1200.0)); }
        if let Some(p99) = s["frame_ms"]["p99"].as_f64() && target { out.push((name.clone(), "frame p99 < 20 ms", p99 < 20.0, p99, 20.0)); }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { Pass, Warn, Rerun, Regress, Incomparable }
#[derive(Clone, Debug)]
pub struct Finding { pub scenario: String, pub metric: &'static str, pub base: f64, pub new: f64, pub delta: f64, pub noise: f64, pub verdict: Verdict }
impl Finding {
    fn json(&self) -> Value { json!({ "scenario": self.scenario, "metric": self.metric, "base": self.base, "new": self.new, "delta_pct": if self.base != 0.0 { self.delta / self.base * 100.0 } else { 0.0 }, "noise": self.noise, "verdict": format!("{:?}", self.verdict).to_lowercase() }) }
}

/// (path to value, path to MAD, noise floor)
const METRICS: &[(&str, [&str; 2], [&str; 2], f64)] = &[
    ("frame median", ["frame_ms", "median"], ["frame_ms", "mad"], 0.15), ("frame p99", ["frame_ms", "p99"], ["frame_ms", "p99_mad"], 0.15),
    ("tick median", ["tick_ms", "median"], ["tick_ms", "mad"], 0.05), ("tick p99", ["tick_ms", "p99"], ["tick_ms", "p99_mad"], 0.05),
    ("memory peak", ["mem_peak_mb", "median"], ["mem_peak_mb", "mad"], 8.0), ("load", ["load_ms", "median"], ["load_ms", "mad"], 50.0), ("boot", ["boot_ms", "median"], ["boot_ms", "mad"], 50.0),
];

/// performance.md 12.1: regress when the new value is more than 5% worse and clearly outside the noise.
pub fn compare(base: &Value, new: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    let hw = |d: &Value, k: &str| d["hardware"][k].as_str().unwrap_or("").to_string();
    let major = |d: &Value| hw(d, "os").split('.').next().unwrap_or("").to_string();
    let same = base["schema"] == new["schema"] && hw(base, "model") == hw(new, "model") && base["hardware"]["ram_gb"] == new["hardware"]["ram_gb"] && major(base) == major(new) && hw(base, "display") == hw(new, "display") && hw(base, "workers") == hw(new, "workers");
    if !same { out.push(Finding { scenario: "*".into(), metric: "hardware, OS, display or workers differ", base: 0.0, new: 0.0, delta: 0.0, noise: 0.0, verdict: Verdict::Incomparable }); return out; }
    let (Some(b), Some(n)) = (base["scenarios"].as_object(), new["scenarios"].as_object()) else { return out };
    for (name, ns) in n {
        let Some(bs) = b.get(name) else { continue };
        for (metric, val, mad, floor) in METRICS {
            let (Some(bv), Some(nv)) = (bs[val[0]][val[1]].as_f64(), ns[val[0]][val[1]].as_f64()) else { continue };
            let noise = 1.4826 * bs[mad[0]][mad[1]].as_f64().unwrap_or(0.0).max(ns[mad[0]][mad[1]].as_f64().unwrap_or(0.0));
            let delta = nv - bv;
            let verdict = if delta <= 0.05 * bv { Verdict::Pass } else if delta > 3.0 * noise.max(*floor) { Verdict::Regress } else { Verdict::Rerun };
            out.push(Finding { scenario: name.clone(), metric, base: bv, new: nv, delta, noise, verdict });
        }
        if let (Some(a), Some(c)) = (bs["state_hash"].as_str(), ns["state_hash"].as_str()) && a != c { out.push(Finding { scenario: name.clone(), metric: "state hash changed (expected after any sim change)", base: 0.0, new: 0.0, delta: 0.0, noise: 0.0, verdict: Verdict::Warn }); }
    }
    out
}

fn print_findings(f: &[Finding]) {
    for x in f {
        if x.verdict == Verdict::Pass && x.delta.abs() < 0.01 * x.base.abs() { continue; }
        let pct = if x.base != 0.0 { x.delta / x.base * 100.0 } else { 0.0 };
        eprintln!("  {:<12} {:<13} {:<14} {:>9.3} -> {:>9.3} ({:+.1}%, noise {:.3})", format!("{:?}", x.verdict).to_lowercase(), x.scenario, x.metric, x.base, x.new, pct, x.noise);
    }
    let worst = if f.iter().any(|x| x.verdict == Verdict::Regress) { "REGRESSION: blocks the wave" } else if f.iter().any(|x| x.verdict == Verdict::Incomparable) { "incomparable: record a new baseline" } else if f.iter().any(|x| x.verdict == Verdict::Rerun) { "ambiguous: rerun with more runs" } else { "no regression" };
    eprintln!("bench-compare: {worst}");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(model: &str, frame: f64, mad: f64) -> Value {
        json!({ "schema": 1, "hardware": { "model": model, "ram_gb": 16, "os": "27.0", "display": "1920x1080@offscreen", "workers": "2,6" },
            "scenarios": { "valley_idle": { "frame_ms": { "median": frame, "mad": mad, "p99": frame * 1.3, "p99_mad": mad }, "tick_ms": { "median": 2.0, "mad": 0.01, "p99": 3.0, "p99_mad": 0.01 } } } })
    }
    fn verdict(base: &Value, new: &Value) -> Verdict { compare(base, new).into_iter().find(|f| f.metric == "frame median").unwrap().verdict }
    #[test]
    fn four_percent_slower_passes() { assert_eq!(verdict(&doc("Mac17,2", 10.0, 0.01), &doc("Mac17,2", 10.4, 0.01)), Verdict::Pass); }
    #[test]
    fn six_percent_slower_with_tiny_noise_blocks() { assert_eq!(verdict(&doc("Mac17,2", 10.0, 0.01), &doc("Mac17,2", 10.6, 0.01)), Verdict::Regress); }
    #[test]
    fn six_percent_slower_inside_noise_asks_for_a_rerun() { assert_eq!(verdict(&doc("Mac17,2", 10.0, 0.5), &doc("Mac17,2", 10.6, 0.5)), Verdict::Rerun); }
    #[test]
    fn different_machines_are_incomparable() {
        let f = compare(&doc("Mac17,2", 10.0, 0.01), &doc("Mac14,3", 10.0, 0.01));
        assert_eq!(f.len(), 1); assert_eq!(f[0].verdict, Verdict::Incomparable);
    }
    #[test]
    fn faster_is_never_a_regression() { assert!(compare(&doc("Mac17,2", 10.0, 0.01), &doc("Mac17,2", 7.0, 0.01)).iter().all(|f| f.verdict == Verdict::Pass)); }
    #[test]
    fn gates_use_the_proxy_off_target() {
        let d = doc("Mac17,2", 10.0, 0.01);
        let g = absolute_gates(&d, false);
        assert!(g.iter().any(|x| x.1.contains("proxy") && x.2));
        let mut slow = d.clone(); slow["scenarios"]["valley_idle"]["tick_ms"]["p99"] = json!(5.0);
        assert!(absolute_gates(&slow, false).iter().any(|x| x.1.contains("proxy") && !x.2));
        assert!(absolute_gates(&slow, true).iter().any(|x| x.1.starts_with("tick") && x.2));
    }
}
