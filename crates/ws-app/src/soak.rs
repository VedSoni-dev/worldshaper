//! `worldshaper soak --minutes <n>`: the real game, offscreen, played by a mixed bot for a long time,
//! sampled every 10 s to a JSON-lines file. Looks for leaks, creeping tick time and stalls (performance.md 13).
use crate::alloc;
use crate::game::{GameOpts, Mode, StartMode};
use crate::offscreen::Offscreen;
use crate::persona::{Brain, MIXED};
use crate::platform::{self, now_s};
use crate::stats::percentile_in_place;
use crate::Args;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use ws_types::*;
use ws_ui::UiAction;

struct Sample { t: f64, footprint: f64, tick_p99: f32 }

pub fn run(args: &Args) -> i32 {
    let minutes: f64 = args.num("--minutes", 10.0);
    let out = args.path("--out").unwrap_or_else(|| PathBuf::from("soak.jsonl"));
    let home = args.path("--home").unwrap_or_else(|| std::env::temp_dir().join(format!("worldshaper-soak-{}", std::process::id())));
    unsafe { std::env::set_var("WORLDSHAPER_HOME", &home); }
    let _ = std::fs::create_dir_all(&home);
    if let Some(d) = out.parent() && !d.as_os_str().is_empty() { let _ = std::fs::create_dir_all(d); }
    let mut file = match std::fs::File::create(&out) { Ok(f) => std::io::BufWriter::new(f), Err(e) => { eprintln!("soak: cannot write {}: {e}", out.display()); return 2; } };

    let settings = WorldSettings::default();
    let opts = GameOpts { start: StartMode::New { name: "Soak".into(), settings: Box::new(settings.clone()), persist: true }, automation: true, workers: args.workers(), job_delay_ms: 0, lock_quality: true, ai: None };
    let mut off = match Offscreen::new(args.num("--width", 1280), args.num("--height", 720), opts) { Ok(o) => o, Err(e) => { eprintln!("soak: renderer failed: {e}"); return 1; } };
    off.fps = args.num("--fps", 30);
    if !off.wait_playing(180.0) { eprintln!("soak: the world did not become playable"); off.game.shutdown(); return 1; }

    let mut brain = Brain::new(&MIXED, settings.seed);
    let total = minutes * 60.0;
    let t0 = now_s();
    let (mut next_sample, mut next_far, mut idle_until, mut idle_check_at) = (10.0, 600.0f64.min(total * 0.45), -1.0, -1.0);
    let export_at = if total >= 7200.0 { 3600.0 } else { total * 0.5 };
    let (mut exported, mut imported, mut export_path) = (false, false, None::<PathBuf>);
    let (mut last_tick, mut tick_seen, mut ticks_buf) = (0u64, 0usize, Vec::<f32>::new());
    let mut samples: Vec<Sample> = Vec::new();
    let (mut idle_checks, mut idle_fails, mut far_jumps) = (0u32, 0u32, 0u32);
    let mut worlds_before = 0usize;

    while now_s() - t0 < total && !off.game.quit_requested() {
        let rep = off.frame();
        let t = now_s() - t0;
        let g = &mut off.game;
        if g.mode != Mode::Playing { eprintln!("soak: the world stopped at {t:.0} s"); break; }
        // ---- the bot: one decision per simulation tick ----
        let tick = g.snapshot().tick;
        if tick != last_tick {
            last_tick = tick;
            if t < idle_until { g.auto_move = Some(MoveInput { yaw: g.look.yaw, pitch: g.look.pitch, ..Default::default() }); }
            else if let (Some(reg), Some(generator)) = (g.registry().cloned(), g.generator().cloned()) {
                let cmds: Vec<Command> = brain.think(g.snapshot(), &reg, &generator).to_vec();
                for c in cmds { if let Command::Move(m) = c { g.auto_move = Some(m); } else { g.command(c); } }
            }
        }
        // ---- every 10 minutes: jump 2 km away, then stand still for 20 s and check that everything settles ----
        if t >= next_far {
            next_far += 600.0; far_jumps += 1;
            if let Some(generator) = g.generator().cloned() {
                let p = g.snapshot().player.pos;
                let (x, z) = (p.x as i32 + 2000, p.z as i32);
                g.command(Command::Dig(false));
                g.command(Command::Teleport { x: x as f32 + 0.5, y: generator.surface(x, z).y as f32 + 3.0, z: z as f32 + 0.5 });
            }
            idle_until = t + 20.0; idle_check_at = t + 19.0;
        }
        if idle_check_at > 0.0 && t >= idle_check_at {
            idle_check_at = -1.0; idle_checks += 1;
            let cols = g.sim_shared().map(|s| s.cols_loaded.load(Relaxed)).unwrap_or(0);
            let ok = g.pool.idle() && g.meshes.in_flight() == 0 && cols <= limits::MAX_COLUMNS;
            if !ok { idle_fails += 1; eprintln!("soak: idle checkpoint at {t:.0} s not settled (workers queued {}, meshes flying {}, columns {cols})", g.pool.queued_total(), g.meshes.in_flight()); }
        }
        // ---- half way: export the world and import it again ----
        if !exported && t >= export_at {
            exported = true;
            let p = home.join("soak-export.world");
            let _ = std::fs::remove_file(&p);
            g.export_override = Some(p.clone()); export_path = Some(p);
            g.ui_action(UiAction::ExportWorld(String::new()));
            worlds_before = std::panic::catch_unwind(ws_save::list).map(|w| w.len()).unwrap_or(0);
        }
        if exported && !imported && t >= export_at + 20.0 && let Some(p) = &export_path {
            imported = true;
            if p.exists() { g.open_file(p.clone()); } else { eprintln!("soak: export did not produce a file"); }
        }
        // ---- sample ----
        if t >= next_sample {
            next_sample += 10.0;
            let sh = g.sim_shared().cloned();
            if let Some(sh) = &sh { sh.tick_ms.read_since(tick_seen, &mut ticks_buf); tick_seen = sh.tick_ms.count(); }
            let tick_p99 = percentile_in_place(&mut ticks_buf, 0.99);
            let tick_p50 = percentile_in_place(&mut ticks_buf, 0.5);
            let (frame_p99, frame_p50) = (g.frame_ms.percentile(0.99), g.frame_ms.percentile(0.5));
            let snap = g.snapshot();
            let footprint = platform::footprint_bytes() as f64 / 1048576.0;
            let line = json!({
                "t_s": (t * 10.0).round() / 10.0, "footprint_mb": footprint, "rust_live_mb": alloc::live_bytes() as f64 / 1048576.0, "gpu_mb": rep.stats.gpu_mb,
                "frame_ms_p99": frame_p99, "frame_ms_p50": frame_p50, "tick_ms_p99": tick_p99, "tick_ms_p50": tick_p50,
                "tick": snap.tick, "entities": snap.ents.len(), "laws": snap.hud.laws.len(), "history": snap.hud.history.len(),
                "columns": sh.as_ref().map(|s| s.cols_loaded.load(Relaxed)), "columns_in_flight": sh.as_ref().map(|s| s.cols_in_flight.load(Relaxed)), "sections": g.meshes.sections(), "meshes": g.meshes.meshed, "mesh_pending": g.meshes.pending(), "mesh_in_flight": g.meshes.in_flight(),
                "job_q": [g.pool.queued(0), g.pool.queued(1), g.pool.queued(2), g.pool.queued(3)], "workers_busy": g.pool.busy(), "jobs_done": g.pool.jobs_done(), "allocations": alloc::total_allocs(), "event_backlog": sh.as_ref().map(|s| s.backlog.load(Relaxed)),
                "sim_stall_ms": sh.as_ref().map(|s| s.stall_ns.load(Relaxed) / 1_000_000), "longest_stall_ms": sh.as_ref().map(|s| s.longest_stall_ns.load(Relaxed) / 1_000_000), "sim_slips": sh.as_ref().map(|s| s.slips.load(Relaxed)),
                "last_save_tick": sh.as_ref().map(|s| s.last_save_tick.load(Relaxed)), "hot_allocs_frame": g.hot_allocs, "hot_allocs_tick": sh.as_ref().map(|s| s.hot_allocs.load(Relaxed)),
                "draws": rep.stats.draws, "quads": rep.stats.quads, "thermal": platform::thermal_state().label(),
            });
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
            samples.push(Sample { t, footprint, tick_p99 });
            if samples.len().is_multiple_of(6) { eprintln!("soak: {:.0} min  {:.0} MB  tick p99 {:.2} ms  frame p99 {:.2} ms  columns {}", t / 60.0, footprint, tick_p99, frame_p99, sh.as_ref().map(|s| s.cols_loaded.load(Relaxed)).unwrap_or(0)); }
        }
    }
    let worlds_after = std::panic::catch_unwind(ws_save::list).map(|w| w.len()).unwrap_or(0);
    let longest_stall_ms = off.game.sim_shared().map(|s| s.longest_stall_ns.load(Relaxed) / 1_000_000).unwrap_or(0);
    off.game.shutdown();
    let summary = verdict(&samples, minutes, longest_stall_ms, idle_checks, idle_fails, far_jumps, exported, export_path.as_ref().is_some_and(|p| p.exists()), worlds_after > worlds_before);
    let _ = writeln!(file, "{}", json!({ "summary": summary }));
    let _ = file.flush();
    println!("{}", serde_json::to_string_pretty(&summary).unwrap_or_default());
    if args.path("--home").is_none() { let _ = std::fs::remove_dir_all(&home); }
    if summary["pass"] == json!(true) { 0 } else { 1 }
}

/// Least-squares slope in MB per hour.
fn slope_mb_per_hour(s: &[&Sample]) -> f64 {
    let n = s.len() as f64;
    if n < 3.0 { return 0.0; }
    let (mx, my) = (s.iter().map(|x| x.t).sum::<f64>() / n, s.iter().map(|x| x.footprint).sum::<f64>() / n);
    let (num, den) = s.iter().fold((0.0, 0.0), |a, x| (a.0 + (x.t - mx) * (x.footprint - my), a.1 + (x.t - mx) * (x.t - mx)));
    if den <= 0.0 { 0.0 } else { num / den * 3600.0 }
}

#[allow(clippy::too_many_arguments)]
fn verdict(samples: &[Sample], minutes: f64, longest_stall_ms: u64, idle_checks: u32, idle_fails: u32, far_jumps: u32, exported: bool, export_ok: bool, import_ok: bool) -> Value {
    let end = samples.last().map(|s| s.t).unwrap_or(0.0);
    // Settling time: 15 minutes, or the first quarter of a short run.
    let settle = (15.0 * 60.0f64).min(end * 0.25);
    let after: Vec<&Sample> = samples.iter().filter(|s| s.t >= settle).collect();
    let slope = slope_mb_per_hour(&after);
    let peak = samples.iter().map(|s| s.footprint).fold(0.0, f64::max);
    let p99_of = |from: f64, to: f64| -> f32 { let mut v: Vec<f32> = samples.iter().filter(|s| s.t >= from && s.t < to).map(|s| s.tick_p99).collect(); percentile_in_place(&mut v, 0.5) };
    let (early, late) = if end >= 35.0 * 60.0 { (p99_of(900.0, 1500.0), p99_of(end - 600.0, end + 1.0)) } else { (p99_of(settle, settle + (end - settle) * 0.4), p99_of(end - (end - settle) * 0.4, end + 1.0)) };
    let long_enough = minutes >= 30.0;
    let checks = json!({
        "memory_slope_mb_per_hour": { "value": slope, "limit": 10.0, "pass": !long_enough || slope < 10.0, "judged": long_enough },
        "memory_peak_mb": { "value": peak, "limit": 1300.0, "pass": peak < 1300.0 },
        "tick_p99_drift": { "early_ms": early, "late_ms": late, "limit_ratio": 1.15, "pass": early <= 0.0 || late <= early * 1.15 + 0.05 },
        "longest_stall_ms": { "value": longest_stall_ms, "limit": 250, "pass": longest_stall_ms <= 250 },
        "idle_checkpoints": { "checked": idle_checks, "failed": idle_fails, "far_jumps": far_jumps, "pass": idle_fails == 0 },
        "export_import": { "exported": exported, "file_written": export_ok, "imported": import_ok, "pass": !exported || (export_ok && import_ok) },
    });
    let pass = checks.as_object().is_some_and(|o| o.values().all(|c| c["pass"] == json!(true))) && !samples.is_empty();
    let hw = platform::hardware();
    json!({ "pass": pass, "minutes": minutes, "samples": samples.len(), "checks": checks,
        "note": if long_enough { "" } else { "Run shorter than 30 minutes: the memory slope is reported but not judged." },
        "hardware": { "model": hw.model, "chip": hw.chip, "ram_gb": hw.ram_gb, "os": hw.os, "target_verified": hw.is_target() } })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn series(f: impl Fn(f64) -> f64) -> Vec<Sample> { (0..360).map(|i| { let t = i as f64 * 10.0; Sample { t, footprint: f(t), tick_p99: 2.0 } }).collect() }
    #[test]
    fn a_leak_fails_and_a_flat_line_passes() {
        let flat = series(|_| 700.0);
        assert_eq!(verdict(&flat, 60.0, 0, 6, 0, 6, true, true, true)["pass"], json!(true));
        let leak = series(|t| 700.0 + t / 3600.0 * 40.0);
        let v = verdict(&leak, 60.0, 0, 6, 0, 6, true, true, true);
        assert_eq!(v["pass"], json!(false));
        assert!((v["checks"]["memory_slope_mb_per_hour"]["value"].as_f64().unwrap() - 40.0).abs() < 0.5);
    }
    #[test]
    fn a_long_stall_or_a_failed_import_fails() {
        let flat = series(|_| 700.0);
        assert_eq!(verdict(&flat, 60.0, 400, 6, 0, 6, true, true, true)["pass"], json!(false));
        assert_eq!(verdict(&flat, 60.0, 0, 6, 0, 6, true, true, false)["pass"], json!(false));
        assert_eq!(verdict(&flat, 60.0, 0, 6, 1, 6, true, true, true)["pass"], json!(false));
    }
}
