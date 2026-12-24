//! Mods on demand with a real model, measured: how many answers are usable, what survives the Proving Ground, how long
//! it takes, and whether it beats the built-in draft. Answers are cached in `cache=`, so a second run sends nothing new
//! unless the prompts changed. Never run it against an account without being asked to: it sends real requests.
//!   scripts/cargo-lock.sh run --release -p ws-app --example mods -- local|claude cache=<dir> file=<prompts> [max=N prompts] [send=N requests at most] [model=..] [v]
use std::{sync::Arc, time::{Duration, Instant}};
use ws_ai::{Ai, AiStatus, PackLimits, PackRequest};
use ws_create::{make, promise::{deed_of, Verdict}};
use ws_sim::proving::{Ground, Outcome};
use ws_types::*;

fn show(c: &Creation) -> String {
    let deeds: Vec<String> = make::rules(c).iter().filter_map(deed_of).map(|d| format!("{}{}", d.act.verb(), d.whens.first().map(|w| format!(" {}", w.label("", c.thing().kind))).unwrap_or_default())).collect();
    let lore = match c { Creation::Block(d) => &d.lore, Creation::Item(d) => &d.lore, Creation::Species(d) => &d.lore, Creation::Spell(d) => &d.lore, Creation::Building(d) => &d.lore };
    format!("{} [{}] \"{}\" | {}", c.name(), c.thing().kind.label(), lore, deeds.join("; "))
}
fn kept(o: &Outcome) -> (u32, u32) { let v: Vec<_> = o.main.rows.iter().filter(|r| r.promise.asked() && !matches!(r.verdict, Verdict::Untested)).collect(); (v.iter().filter(|r| r.verdict.kept()).count() as u32, v.len() as u32) }
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let get = |k: &str| args.iter().find_map(|a| a.strip_prefix(k)).map(str::to_string);
    let provider = match args.first().map(String::as_str) { Some("local") => AiProvider::Local, Some("claude") => AiProvider::Claude, _ => panic!("local or claude") };
    let v = args.iter().any(|a| a == "v"); let max: usize = get("max=").and_then(|m| m.parse().ok()).unwrap_or(8);
    let prompts: Vec<String> = std::fs::read_to_string(get("file=").expect("file=")).unwrap().lines().filter(|l| !l.is_empty()).take(max).map(String::from).collect();
    let mut reg = ws_content::content().registry.clone(); reg.rebuild(&[]); let reg = Arc::new(reg); let mut g = Ground::new(reg.clone(), vec![]);
    let ai = Ai::start_with_target(provider, &get("model=").unwrap_or_default(), "", get("cache=").expect("cache=").into()); ai.set_daily_cap(get("send=").and_then(|m| m.parse().ok()).unwrap_or(max as u32));
    let t = Instant::now(); while !matches!(ai.status(), AiStatus::Ready | AiStatus::Capped) { assert!(t.elapsed() < Duration::from_secs(240), "{:?} {:?}", ai.status(), ai.available()); std::thread::sleep(Duration::from_millis(50)); }
    println!("ready in {:.1} s: {:?} {}", t.elapsed().as_secs_f32(), ai.provider_in_use(), ai.model_in_use());
    // what a player some hours in has met
    let vocabulary: Vec<Thing> = ["wolf", "woolback", "fenhen", "driftfish", "hum_bee"].iter().map(|k| Thing::creature(Sym::new(k))).chain(["char", "fang", "bellmetal", "feather", "bread", "essence"].iter().map(|k| Thing::item(Sym::new(k)))).chain(["water", "stone", "moss", "daisy", "ice", "lumen", "torch", "bell", "paleleaf_log", "sapling", "plank", "hearth"].iter().map(|k| Thing::block(Sym::new(k)))).filter(|t| reg.exists(*t)).collect();
    let (mut valid, mut wins, mut ak, mut an, mut bk, mut bn) = (0, 0, 0, 0, 0, 0); let mut secs: Vec<f32> = vec![];
    for (i, words) in prompts.iter().enumerate() {
        let b = g.gate_words(1, words, None).expect("built in"); let (k, n) = kept(&b); bk += k; bn += n;
        let d = ws_sim::proving::draft(words, &reg).unwrap(); let mut draft = vec![d.main.clone()]; draft.extend(d.parts.clone());
        let t = Instant::now(); ai.request_pack(PackRequest { id: i as u32 + 1, words: words.clone(), promises: vec![], vocabulary: vocabulary.clone(), draft, limits: PackLimits { drafts: 1, ..Default::default() }, registry: reg.clone() });
        let r = loop { if let Some(r) = ai.poll() { break r; } std::thread::sleep(Duration::from_millis(5)); }; let s = t.elapsed().as_secs_f32();
        println!("\n{}. \"{words}\"\n   built in  {:>4} {k}/{n}  {}", i + 1, b.score(), show(&b.main.creation));
        let AiReply::Pack { drafts, laws, note, .. } = r else { println!("   model     no usable answer in {s:.1} s ({:?})", ai.last_error()); continue };
        valid += 1; secs.push(s);
        let Some(o) = g.gate_drafts(1, words, &drafts, &laws, Some(&d.main)) else { println!("   model     wrong kind of thing"); continue }; let (k, n) = kept(&o); ak += k; an += n; let win = o.main.refused.is_none() && o.score() >= b.score(); wins += win as u32;
        println!("   model     {:>4} {k}/{n}  {} ({s:.1} s){}", o.score(), show(&o.main.creation), if win { "  <- in play" } else { "" });
        for e in &o.extras { println!("     with it {}{}", show(&e.creation), if e.refused.is_some() { "  KEPT OUT" } else { "" }); } for l in &o.laws { println!("     law {}: {}", l.name, l.text); }
        if v { println!("     note {note}"); } for r in o.main.rows.iter().filter(|r| r.verdict.broken()) { println!("     - {}: {:?}", r.promise.text, r.verdict); } for r in &o.main.repairs { println!("     mended: {r}"); }
    }
    secs.sort_by(f32::total_cmp); println!("\n{valid} of {} usable; promises kept: built in {bk}/{bn}, model {ak}/{an}; the model's draft won {wins} times; median {:.1} s, worst {:.1} s; {:?}", prompts.len(), secs.get(secs.len() / 2).copied().unwrap_or(0.0), secs.last().copied().unwrap_or(0.0), ai.stats());
}
