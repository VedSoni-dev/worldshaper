//! `worldshaper headless --persona <name> --minutes <n> --json <out>`: a persona plays for n game minutes
//! with no window and no pacing, and a JSON report says what the world did in response.
use crate::persona::{persona, Brain, PERSONAS};
use crate::platform::{self, now_s};
use crate::pool::{default_layout, Pool};
use crate::stats::summarize;
use crate::syncworld::SyncWorld;
use crate::Args;
use serde_json::{json, Value};
use std::sync::Arc;
use ws_types::*;

pub fn run(args: &Args) -> i32 {
    let name = args.value("--persona").unwrap_or("");
    let minutes: f64 = args.num("--minutes", 10.0);
    let list: Vec<&'static crate::persona::Persona> = if name == "all" { PERSONAS.iter().collect() } else { match persona(name) { Some(p) => vec![p], None => { eprintln!("headless: unknown persona {name:?}. Known: {}", PERSONAS.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")); return 2; } } };
    let (hot, cold) = args.workers().unwrap_or_else(default_layout);
    let pool = Arc::new(Pool::new(hot, cold));
    pool.set_delay_ms(args.num("--job-delay-ms", 0));
    let mut settings = WorldSettings::default();
    if let Some(seed) = args.value("--seed").and_then(|s| s.parse::<u64>().ok()) { settings.seed = seed; settings.classic_valley = false; }
    if let Some(t) = args.value("--truth") { settings.strange_truth = t.to_string(); }
    if let Some(v) = args.value("--speed").and_then(|s| s.parse().ok()) { settings.change_speed_pct = v; }
    match args.value("--mode") { Some("creative") => settings.mode = GameMode::Creative, Some("peaceful") => settings.mode = GameMode::Peaceful, _ => {} }
    settings.ai_enabled = false;
    let ticks = (minutes * 60.0 * TPS as f64).round().max(1.0) as u64;
    let mut reports = Vec::new();
    for p in list {
        let r = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(p, settings.clone(), ticks, pool.clone(), args.flag("--verbose")))) {
            Ok(v) => v,
            Err(e) => json!({ "persona": p.name, "ok": false, "error": crate::simthread::panic_text(&e) }),
        };
        eprintln!("headless: {} done: {} laws, first surprise {}, first law {}", p.name, r["laws"].as_array().map(|a| a.len()).unwrap_or(0), r["first_surprise_s"], r["first_law_s"]);
        reports.push(r);
    }
    let ok = reports.iter().all(|r| r["ok"] == json!(true));
    let out = if reports.len() == 1 { reports.pop().unwrap() } else { json!({ "runs": reports }) };
    let text = serde_json::to_string_pretty(&out).unwrap_or_default();
    match args.path("--json") { Some(p) => { if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Err(e) = std::fs::write(&p, &text) { eprintln!("headless: cannot write {}: {e}", p.display()); return 1; } } None => println!("{text}") }
    if ok { 0 } else { 1 }
}

fn play(p: &'static crate::persona::Persona, settings: WorldSettings, ticks: u64, pool: Arc<Pool>, verbose: bool) -> Value {
    let t0 = now_s();
    let profile = PlayerProfile { name: p.name.to_string(), kit: p.kit, ..Default::default() };
    let mut w = SyncWorld::new(settings.clone(), &profile, pool);
    let load_s = now_s() - t0;
    let sig0 = w.world.signature();
    let mut brain = Brain::new(p, settings.seed);
    let start_tick = w.snap.tick;
    let mut first_law: Option<u64> = None; let mut first_history: Option<u64> = None;
    let mut laws_seen = w.snap.hud.laws.len(); let hist0 = w.snap.hud.history.len();
    let (mut max_hp_loss, mut dist, mut last) = (0u16, 0.0f64, w.snap.player.pos);
    let (mut max_ents, mut hash_at_half) = (0usize, 0u64);
    let t1 = now_s();
    for i in 0..ticks {
        let cmds: Vec<Command> = brain.think(&w.snap, &w.registry, &w.generator).to_vec();
        w.tick(&cmds);
        let s = &w.snap;
        if s.hud.laws.len() > laws_seen { laws_seen = s.hud.laws.len(); first_law.get_or_insert(s.tick - start_tick); }
        if s.hud.history.len() > hist0 { first_history.get_or_insert(s.tick - start_tick); }
        max_hp_loss = max_hp_loss.max(s.hud.hp_max.saturating_sub(s.hud.hp));
        let step = (s.player.pos - last).length() as f64; if step < 8.0 { dist += step; } last = s.player.pos;
        max_ents = max_ents.max(s.ents.len());
        if i == ticks / 2 { hash_at_half = w.world.state_hash(); }
        if verbose && i % 1200 == 0 { eprintln!("  {} t={} act={:?} pos=({:.0},{:.0},{:.0}) hp={} laws={} toasts={}", p.name, s.tick, brain.act(), s.player.pos.x, s.player.pos.y, s.player.pos.z, s.hud.hp, s.hud.laws.len(), w.toasts.len()); }
    }
    let wall = now_s() - t1;
    let sig1 = w.world.signature();
    let s = &w.snap; let hud = &s.hud;
    let tick_stats = summarize(&w.tick_ms);
    let secs = |t: u64| t as f64 / TPS as f64;
    let count = |k: EntKind| s.ents.iter().filter(|e| e.kind == k).count();
    let hw = platform::hardware();
    json!({
        "persona": p.name, "about": p.about, "ok": true,
        "seed": settings.seed, "ticks": ticks, "game_minutes": ticks as f64 / 1200.0, "load_s": load_s, "wall_s": wall, "ticks_per_s": ticks as f64 / wall.max(1e-9), "speedup": ticks as f64 / wall.max(1e-9) / TPS as f64,
        "hardware": { "model": hw.model, "chip": hw.chip, "cores": format!("{}P+{}E", hw.p_cores, hw.e_cores), "ram_gb": hw.ram_gb, "os": hw.os, "target_verified": hw.is_target() },
        "tick_ms": { "median": tick_stats.median, "p95": tick_stats.p95, "p99": tick_stats.p99, "max": tick_stats.max, "mean": tick_stats.mean },
        "gen_ms_total": w.gen_ms, "columns_generated": w.columns, "columns_unloaded": w.columns_gone, "section_events": w.section_events,
        "state_hash": format!("{:016x}", w.world.state_hash()), "state_hash_half": format!("{hash_at_half:016x}"),
        "first_surprise_s": w.toasts.first().map(|t| secs(t.tick - start_tick)), "first_history_s": first_history.map(secs), "first_law_s": first_law.map(secs),
        "divergence": ws_law::distance(&sig0, &sig1),
        "laws": hud.laws.iter().map(|l| json!({ "name": l.name, "text": l.text, "key": l.key.as_str(), "status": l.status.label(), "born_s": secs(l.born.saturating_sub(start_tick)), "cause": l.cause.kind.label(), "because": l.cause.line, "strength": l.strength })).collect::<Vec<_>>(),
        "forming": hud.pressures.iter().take(8).map(|x| json!({ "title": x.title, "hint": x.hint, "pct": x.pct, "cause": x.kind.label() })).collect::<Vec<_>>(),
        "history_entries": hud.history.len(),
        "history_tail": hud.history.iter().rev().take(24).map(|h| json!({ "t_s": secs(h.tick.saturating_sub(start_tick)), "kind": h.kind.label(), "title": h.title, "text": h.text, "because": h.cause.line, "believed": h.believed })).collect::<Vec<_>>(),
        "toasts": w.toasts.iter().take(60).map(|t| json!({ "t_s": secs(t.tick - start_tick), "title": t.title, "text": t.text })).collect::<Vec<_>>(),
        "toast_count": w.toasts.len(),
        "seen": { "speech_bubbles": w.bubbles, "effects": w.fx, "sounds": w.sounds, "forming": w.forming, "ai_requests_refused": w.ai_requests, "deaths": w.deaths },
        "player": { "hp": hud.hp, "hp_max": hud.hp_max, "food": hud.food, "food_max": hud.food_max, "dead": s.player.dead, "worst_hp_loss": max_hp_loss, "walked_m": dist, "pos": [s.player.pos.x, s.player.pos.y, s.player.pos.z], "biome": hud.biome,
            "stacks": hud.slots.iter().filter(|x| !x.is_empty()).count(), "items": hud.slots.iter().filter(|x| !x.is_empty()).map(|x| format!("{} x{}", x.thing.key, x.count)).collect::<Vec<_>>(), "creations": hud.creations.len(), "spells": hud.spells.len(), "recipes": hud.known_recipes.len() },
        "entities": { "now": s.ents.len(), "peak": max_ents, "creatures": count(EntKind::Creature), "villagers": count(EntKind::Villager), "items": count(EntKind::Item) },
        "sky": { "day": s.sky.day, "time": s.sky.time, "weather": format!("{:?}", s.sky.weather), "season": s.sky.season },
        "commands": brain.counts.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "activity_ticks": brain.act_ticks.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
    })
}
