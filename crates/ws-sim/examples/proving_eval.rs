//! The 500-prompt evaluation of the Proving Ground: how many of the promises players' words make are kept by the
//! built-in imagination, before and after mending, and what breaks most.
//!   scripts/cargo-lock.sh run --release -p ws-sim --example proving_eval -- [file=path] [only=substring] [v] ["words" ...]
//! Prompts: examples/proving_prompts.txt (180 hand-written, the rest templated from everyday words).
use std::{collections::BTreeMap, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};
use ws_create::promise::{Check, Src, Verdict};
use ws_sim::proving::{Ground, Outcome};
use ws_types::*;

fn what(c: &Check) -> String {
    match c { Check::Prop(p, _) => format!("prop {}", p.name()), Check::Colour(_) => "colour".into(), Check::Part(p, w, _) => format!("part {}{p:?}", if *w { "" } else { "no " }), Check::Stuff { .. } => "stuff".into(), Check::Deed(d) => format!("deed {}{:?}{}", if d.not { "never " } else { "" }, d.act, d.whens.first().map(|w| format!(" {w:?}")).unwrap_or_default()), Check::Works(f) => format!("works {f:?}"), Check::Safe(r) => format!("safe {r:?}"), Check::Look(f) => format!("look {f:?}") }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "v");
    let mut file = format!("{}/examples/proving_prompts.txt", std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| "crates/ws-sim".into())); let mut only = String::new(); let mut own: Vec<String> = Vec::new();
    for a in &args { if let Some(f) = a.strip_prefix("file=") { file = f.into(); } else if let Some(o) = a.strip_prefix("only=") { only = o.into(); } else if a != "v" && !a.starts_with("plans=") && !a.starts_with("threads=") { own.push(a.clone()); } }
    let prompts: Vec<String> = if !own.is_empty() { own } else { std::fs::read_to_string(&file).expect("prompts").lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && l.contains(&only)).collect() };
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]); let reg = Arc::new(reg);
    let next = AtomicUsize::new(0); let done: Mutex<Vec<(usize, Result<Outcome, String>)>> = Mutex::new(Vec::new());
    let t0 = std::time::Instant::now();
    let threads = args.iter().find_map(|a| a.strip_prefix("threads=")).and_then(|n| n.parse().ok()).unwrap_or(if prompts.len() < 20 { 1 } else { 3 });
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| { let mut g = Ground::new(reg.clone(), vec![]); loop { let i = next.fetch_add(1, Ordering::Relaxed); let Some(w) = prompts.get(i) else { break }; let o = g.gate_words(i as u32, w, None); done.lock().unwrap().push((i, o)); } }); });
    let mut done = done.into_inner().unwrap(); done.sort_by_key(|d| d.0);
    // plans=path: the proven buildings, for `ws-create --example raise -- <dir> plans=path` to draw
    if let Some(p) = args.iter().find_map(|a| a.strip_prefix("plans=")) { let v: Vec<(String, StructureDef)> = done.iter().filter_map(|(i, o)| if let Ok(o) = o && let Creation::Building(d) = &o.main.creation { Some((prompts[*i].clone(), d.clone())) } else { None }).collect(); std::fs::write(p, postcard::to_allocvec(&v).unwrap()).unwrap(); }
    let (mut asked, mut k0, mut k1, mut untested) = (0u32, 0u32, 0u32, 0u32); let (mut soft, mut soft1, mut soft2) = (0u32, 0u32, 0u32);
    let mut perfect = 0; let mut refused = 0; let mut ms: Vec<f32> = vec![]; let mut worst: BTreeMap<String, (u32, u32, Vec<String>)> = BTreeMap::new(); let mut unknown: BTreeMap<String, u32> = BTreeMap::new(); let mut none = 0;
    for (i, o) in &done {
        let words = &prompts[*i];
        let o = match o { Ok(o) => o, Err(e) => { println!("!! \"{words}\": {e}"); continue } };
        ms.push(o.ms);
        for u in &o.main.unknown { *unknown.entry(u.clone()).or_default() += 1; }
        if o.main.refused.is_some() { refused += 1; println!("REFUSED \"{words}\" -> {}: {}", o.main.creation.name(), o.main.refused.clone().unwrap()); }
        let mut all = true; let mut any = false;
        for r in &o.main.rows {
            if r.promise.src == Src::Words || r.promise.src == Src::Draft {
                any = true;
                if matches!(r.verdict, Verdict::Untested) { untested += 1; continue; }
                asked += 1; if r.first.kept() { k0 += 1; } if r.verdict.kept() { k1 += 1; } else { all = false; }
            } else { soft += 1; if !r.first.broken() { soft1 += 1; } if !r.verdict.broken() { soft2 += 1; } }
            if r.first.broken() || r.verdict.broken() { let e = worst.entry(what(&r.promise.check)).or_default(); e.0 += r.first.broken() as u32; if let Verdict::Broken(why) = &r.verdict { e.1 += 1; if e.2.len() < 4 { e.2.push(format!("\"{words}\" [{}] {}: {why}", o.main.creation.thing().kind.label(), r.promise.text)); } } }
        }
        if !any { none += 1; }
        if all { perfect += 1; }
        if verbose || prompts.len() < 20 {
            println!("\"{words}\" -> {} [{}] {:.1} ms, {} trials", o.main.creation.name(), o.main.creation.thing().kind.label(), o.ms, o.main.trials);
            for r in &o.main.rows { if r.promise.asked() || !r.first.kept() || !r.verdict.kept() { println!("    {:?} {:<40} {:?} -> {:?}", r.promise.src, r.promise.text, r.first, r.verdict); } }
            for n in &o.main.repairs { println!("    mended: {n}"); } if !o.main.unknown.is_empty() { println!("    unknown: {}", o.main.unknown.join(", ")); }
            for e in &o.extras { println!("    with it: {} {:?}", e.creation.name(), e.refused); } for l in &o.laws { println!("    law: {}", l.name); } for n in &o.notes { println!("    note: {n}"); } for n in &o.main.denied { println!("    said: {n}"); } if std::env::var("RULES").is_ok() { println!("    {:?}", ws_create::make::props(&o.main.creation)); for r in ws_create::make::rules(&o.main.creation) { println!("    rule: {r:?}"); } }
        }
    }
    let mut w: Vec<_> = worst.into_iter().collect(); w.sort_by_key(|x| std::cmp::Reverse((x.1.1, x.1.0)));
    println!("\nbroken after mending (before):"); for (k, (b, a, ex)) in w.iter().take(45) { println!("{a:4} ({b:3})  {k}"); for e in ex.iter().take(3) { println!("              {e}"); } }
    let mut u: Vec<_> = unknown.into_iter().collect(); u.sort_by_key(|x| std::cmp::Reverse(x.1)); println!("\nnot understood: {}", u.iter().map(|(k, n)| if *n > 1 { format!("{k} x{n}") } else { k.clone() }).collect::<Vec<_>>().join(", "));
    ms.sort_by(f32::total_cmp); let p = |q: f32| ms.get(((ms.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    let pct = |a: u32, b: u32| a as f32 * 100.0 / b.max(1) as f32;
    println!("\n{} prompts in {:.1} s: promises kept {:.1}% before mending, {:.1}% after ({k0} -> {k1} of {asked}; {untested} could not be tested)", done.len(), t0.elapsed().as_secs_f32(), pct(k0, asked), pct(k1, asked));
    println!("everything kept in {perfect} prompts; {none} with nothing to check; {refused} refused; implied, safety and looks {:.1}% -> {:.1}% of {soft}", pct(soft1, soft), pct(soft2, soft));
    println!("time: median {:.0} ms, p90 {:.0}, p99 {:.0}, worst {:.0}", p(0.5), p(0.9), p(0.99), p(1.0));
}
