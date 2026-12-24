//! `worldshaper headless --persona <name> --minutes <n> --json <out>`: a persona plays for n game minutes
//! with no window and no pacing, and a JSON report says what the world did in response. `--persona all` ends with a matrix:
//! how far apart the worlds are and which laws they share. `--dice n` is another day in the same life: same person, same
//! valley, other small choices.
use crate::persona::{persona, Act, Brain, Persona, PERSONAS};
use std::collections::{BTreeMap, BTreeSet};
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
    let dice: u64 = args.num("--dice", 0); let mut reports = Vec::new(); let mut worlds: Vec<Kept> = Vec::new();
    // Worlds do not touch each other: `--jobs n` plays n of them side by side. The reports come out in the same order either way.
    let jobs = args.num("--jobs", 1usize).clamp(1, 8); let verbose = args.flag("--verbose"); let next = std::sync::atomic::AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<(usize, Value, Option<Kept>)>> = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| for _ in 0..jobs.min(list.len()) {
        sc.spawn(|| loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(p) = list.get(i).copied() else { return };
            let (r, k) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(p, settings.clone(), ticks, pool.clone(), verbose, dice))) {
                Ok((v, k)) => (v, Some(k)),
                Err(e) => (json!({ "persona": p.name, "ok": false, "error": crate::simthread::panic_text(&e) }), None),
            };
            eprintln!("headless: {} done: {} laws, first surprise {}, first law {}", p.name, r["laws"].as_array().map(|a| a.len()).unwrap_or(0), r["first_surprise_s"], r["first_law_s"]);
            if let Ok(mut d) = done.lock() { d.push((i, r, k)); }
        });
    });
    let mut done = done.into_inner().unwrap_or_default(); done.sort_by_key(|d| d.0); for (_, r, k) in done { reports.push(r); worlds.extend(k); }
    let ok = reports.iter().all(|r| r["ok"] == json!(true));
    let out = if reports.len() == 1 { reports.pop().unwrap() } else { let m = matrix(&worlds); json!({ "matrix": m, "runs": reports }) };
    let text = serde_json::to_string_pretty(&out).unwrap_or_default();
    match args.path("--json") { Some(p) => { if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Err(e) = std::fs::write(&p, &text) { eprintln!("headless: cannot write {}: {e}", p.display()); return 1; } } None => println!("{text}") }
    if ok { 0 } else { 1 }
}

/// What a finished run leaves for the comparison.
struct Kept { name: &'static str, sig: ws_law::Signature, sig0: ws_law::Signature, /** lasting laws in the order they came: (family key, about what this person mostly does) */ laws: Vec<(String, bool)> }

/// The verbs an activity is made of.
fn verbs(a: Act) -> &'static [Verb] {
    use Verb as V;
    match a { Act::Wander | Act::Explore => &[V::Walk, V::Discover, V::Swim], Act::Mine => &[V::Dig, V::Harvest], Act::Chop => &[V::Fell], Act::Build | Act::Tower => &[V::Place, V::Build], Act::Hunt | Act::Guard | Act::Fish => &[V::Kill], Act::Talk => &[V::Talk, V::Claim, V::Worship], Act::Trade => &[V::Trade],
        Act::Gift => &[V::Give], Act::Steal => &[V::Steal], Act::Tame => &[V::Feed, V::Tame], Act::Farm => &[V::Plant, V::Harvest], Act::Garden => &[V::Plant, V::Place], Act::Burn => &[V::Burn], Act::Fuse => &[V::Fuse], Act::Describe => &[V::Describe], Act::Cast => &[V::Cast, V::Miscast], Act::Craft => &[V::Craft], Act::Sleep => &[V::Sleep, V::Idle], Act::Idle => &[V::Idle, V::Sleep, V::Neglect], Act::Bell => &[] }
}
/// What this person mostly does: every activity at least half as frequent as the first.
fn own_verbs(p: &Persona) -> Vec<Verb> { let top = p.acts.iter().map(|a| a.1).max().unwrap_or(1); p.acts.iter().filter(|a| a.1 * 2 >= top).flat_map(|a| verbs(a.0)).copied().collect() }
/// "renown_loved_12" and "renown_loved_8" are the same law to a player.
fn family(key: &str) -> String { let k = key.trim_end_matches(|c: char| c.is_ascii_digit()); k.strip_suffix('_').filter(|_| k.len() < key.len()).unwrap_or(key).to_string() }

fn matrix(w: &[Kept]) -> Value {
    let keys: Vec<BTreeSet<&str>> = w.iter().map(|k| k.laws.iter().map(|l| l.0.as_str()).collect()).collect();
    let mut pairs: Vec<(f64, f32, usize, usize)> = Vec::new();
    for i in 0..w.len() { for j in i + 1..w.len() { let all = keys[i].union(&keys[j]).count(); let both = keys[i].intersection(&keys[j]).count(); pairs.push((if all == 0 { 0.0 } else { both as f64 * 100.0 / all as f64 }, ws_law::distance(&w[i].sig, &w[j].sig), i, j)); } }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let mut spread: BTreeMap<&str, u32> = BTreeMap::new(); for k in &keys { for l in k { *spread.entry(l).or_default() += 1; } }
    let mut spread: Vec<(&str, u32)> = spread.into_iter().collect(); spread.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut firsts: BTreeMap<&str, Vec<&str>> = BTreeMap::new(); for k in w { firsts.entry(k.laws.first().map(|l| l.0.as_str()).unwrap_or("(none)")).or_default().push(k.name); }
    let mean = |f: &dyn Fn(&(f64, f32, usize, usize)) -> f64| if pairs.is_empty() { 0.0 } else { pairs.iter().map(f).sum::<f64>() / pairs.len() as f64 };
    let (common, apart) = (mean(&|p| p.0), mean(&|p| p.1 as f64)); let lost: Vec<&str> = w.iter().filter(|k| !k.laws.iter().take(2).any(|l| l.1)).map(|k| k.name).collect();
    let own = |k: &Kept| { let n = k.laws.iter().filter(|l| l.1).count(); (n, k.laws.len()) };
    eprintln!("\n---- {} worlds: laws in common {common:.1} % on average, distance between them {apart:.0} on average", w.len());
    for p in pairs.iter().take(8) { eprintln!("  {:>3.0} % in common, {:>2.0} apart: {} / {}", p.0, p.1, w[p.2].name, w[p.3].name); }
    eprintln!("  {} different first laws; most shared first: {:?}", firsts.len(), firsts.iter().max_by_key(|f| f.1.len()));
    eprintln!("  laws in most worlds: {}", spread.iter().take(8).map(|s| format!("{} {}", s.0, s.1)).collect::<Vec<_>>().join(", "));
    eprintln!("  no law of their own in the first two: {lost:?}");
    for k in w { let (n, all) = own(k); eprintln!("  {:<11} from the start {:>2.0}, own {n}/{all}: {}", k.name, ws_law::distance(&k.sig0, &k.sig), k.laws.iter().map(|l| if l.1 { format!("*{}", l.0) } else { l.0.clone() }).collect::<Vec<_>>().join(" ")); }
    json!({ "laws_in_common_pct": common, "distance_mean": apart, "first_laws": firsts, "spread": spread, "no_own_law_in_first_two": lost,
        "pairs": pairs.iter().map(|p| json!({ "a": w[p.2].name, "b": w[p.3].name, "common_pct": p.0, "distance": p.1 })).collect::<Vec<_>>() })
}

fn play(p: &'static Persona, mut settings: WorldSettings, ticks: u64, pool: Arc<Pool>, verbose: bool, dice: u64) -> (Value, Kept) {
    // Somebody who means to use magic has started a world where people have their gifts already, as the new-world page offers.
    if p.acts.iter().any(|a| matches!(a.0, Act::Fuse | Act::Describe | Act::Cast)) { settings.powers = Powers::Given; }
    let t0 = now_s();
    let profile = PlayerProfile { name: p.name.to_string(), kit: p.kit, ..Default::default() };
    let mut w = SyncWorld::new(settings.clone(), &profile, pool);
    let load_s = now_s() - t0;
    for (kind, key, n) in p.extras { let k = Sym::new(key); let t = if *kind == "block" { Thing::block(k) } else { Thing::item(k) }; if w.registry.exists(t) { let reg = w.registry.clone(); w.world.inv.add(&reg, ItemStack::new(t, *n)); } else { eprintln!("headless: {}: there is no {key}", p.name); } }
    let sig0 = w.world.signature();
    let mut brain = Brain::new(p, rng::hash2(settings.seed, dice)); brain.packed();
    let start_tick = w.snap.tick;
    let mut first_law: Option<u64> = None; let mut first_history: Option<u64> = None;
    let mut laws_seen = w.snap.hud.laws.len(); let hist0 = w.snap.hud.history.len();
    let (mut max_hp_loss, mut dist, mut last) = (0u16, 0.0f64, w.snap.player.pos);
    let (mut max_ents, mut hash_at_half) = (0usize, 0u64); let mut deaths: BTreeMap<String, u32> = BTreeMap::new(); let mut hits: Vec<(u64, String)> = Vec::new(); let mut last_words: Vec<Value> = Vec::new();
    let t1 = now_s();
    for i in 0..ticks {
        let cmds: Vec<Command> = { let world = &w.world; brain.think_with(&w.snap, &w.registry, &w.generator, &|q| world.get_cell(q).block()).to_vec() };
        w.tick(&cmds);
        for e in w.world.events_this_tick() {
            let by = |id: EntityId| w.world.ents.get(id).map(|x| x.species.as_str().to_string()).unwrap_or_else(|| if id.is_none() { "the world".into() } else { "something gone".into() });
            if let EventKind::Hurt { who, amount, kind, .. } = &e.kind && *who == EntityId::PLAYER { if hits.first().is_some_and(|h: &(u64, String)| h.0 + 600 < w.snap.tick) { hits.clear(); } if hits.len() < 64 { hits.push((w.snap.tick, format!("{} {kind:?} {amount}", by(e.actor)))); } }
            if let EventKind::PlayerDied { kind } = &e.kind {
                *deaths.entry(format!("{kind:?} by {} while {}", by(e.actor), brain.doing())).or_default() += 1;
                if last_words.len() < 24 { last_words.push(json!({ "t_s": (w.snap.tick - start_tick) as f64 / TPS as f64, "time": w.snap.sky.time, "by": by(e.actor), "kind": format!("{kind:?}"), "first_hit_s_before": hits.first().map(|h| (w.snap.tick.saturating_sub(h.0)) as f64 / TPS as f64), "hits": hits.iter().rev().take(6).map(|h| h.1.clone()).collect::<Vec<_>>() })); }
                hits.clear();
            }
        }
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
    let mine = own_verbs(p);
    let about = |l: &Law| match w.world.law.cause_detail(l.id) { Some(d) if !d.lines.is_empty() => d.lines.iter().max_by_key(|c| c.pts).is_some_and(|c| if c.sub == 100 { mine.contains(&Verb::Claim) } else if c.sub <= 7 || c.sub == 101 { mine.contains(&Verb::Neglect) || d.lines.iter().any(|c| c.sub == 255 && c.share_pct >= 25 && mine.contains(&c.verb)) } else { mine.contains(&c.verb) }), _ => l.tags.iter().any(|t| t.as_str().strip_prefix("deed:").is_some_and(|v| mine.iter().any(|m| format!("{m:?}").eq_ignore_ascii_case(v)))) };
    let laws: Vec<(String, bool)> = { let mut v: Vec<&Law> = w.world.law.laws.iter().filter(|l| l.expires.is_none() && l.born > start_tick && !matches!(l.cause.kind, CauseKind::Origin | CauseKind::Setting)).collect(); v.sort_by_key(|l| (l.born, l.id)); v.iter().map(|l| (family(l.key.as_str()), about(l))).collect() };
    let mut deeds: Vec<(String, u32)> = Vec::new(); for (k, _, n) in w.world.law.top_deeds(None, None, 400) { let v = format!("{:?}", k.verb); match deeds.iter_mut().find(|d| d.0 == v) { Some(d) => d.1 += n, None => deeds.push((v, n)) } } deeds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let kept = Kept { name: p.name, sig: sig1.clone(), sig0: sig0.clone(), laws: laws.clone() };
    (json!({
        "dice": dice, "deeds": deeds.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>(), "death_causes": deaths, "last_words": last_words, "attention_s": w.world.law.attention().iter().map(|(v, n)| (format!("{v:?}"), json!(n))).collect::<serde_json::Map<_, _>>(), "pacing": format!("{:?}", w.world.law.pacing()), "distance_parts": format!("{:?}", ws_law::distance_components(&sig0, &sig1)), "forming_all": w.world.law.forming().iter().filter(|f| f.pct >= 40).map(|f| format!("{} {} {:?}{}", f.template, f.pct, f.stage, if f.blocked { " blocked" } else { "" })).collect::<Vec<_>>(), "lasting": laws,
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
    }), kept)
}
