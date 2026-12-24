//! 24 kinds of player, 5 simulated hours each, against a mock world. Prints every timeline and checks the pacing promises
//! and that each law's cause can be traced back, deed by deed, to what the scripted player really did.
//! Run with `--nocapture` to read the timelines.
mod common;
use common::*;
use std::fmt::Write;
use ws_law::*;
use ws_types::*;

const HOUR: u64 = 72_000;

/// Which laws and which world the players are let loose on.
#[derive(Clone)]
struct Set { tpls: Vec<LawTemplate>, reg: Registry, spell: &'static str }

struct Row { reach: std::collections::BTreeMap<Sym, (u32, u8)>, enacted: Vec<Sym>, name: &'static str, mixed: bool, whisper: u64, first_law: u64, laws_1h: usize, laws_5h: usize, active: usize, locked: usize, d_1h: u32, d_5h: u32, comps: [u32; 6], mean_us: f64, max_us: f64, tiers: [usize; 3], grew: usize }

/// Every law this run enacted has a cause that is true: right deeds, right numbers, right order.
fn check_causes(run: &Run, tpls: &[LawTemplate], out: &mut String) {
    for seen in &run.seen {
        let law = run.law.law(seen.id).expect("enacted law is on record");
        let d = run.law.cause_detail(seen.id).expect("every law has a cause");
        let who = format!("{} / {}", run.style.name, law.name);
        assert!(!d.lines.is_empty() && d.lines.len() <= 4, "{who}: 1..=4 cause lines");
        assert_eq!(d.lines.iter().map(|l| l.share_pct as u32).sum::<u32>(), 100, "{who}: shares add up to 100");
        assert!(!law.cause.line.is_empty() && law.cause.counts.len() == d.lines.len(), "{who}: a sentence and one count per line");
        assert!(!law.cause.line.contains('{') && !law.name.contains('{') && !law.text.contains('{'), "{who}: no unfilled placeholder");
        assert_eq!(d.enact_tick, seen.tick);
        // Customs made straight from a belief have a built-in template; their only cause line is the belief itself.
        let custom = d.template.as_str().starts_with("custom.") || d.template.as_str().starts_with("weave.");
        let tpl = tpls.iter().find(|t| t.law.key == d.template);
        assert!(custom || tpl.is_some(), "{who}: template {} exists", d.template);
        for line in &d.lines {
            match line.sub {
                255 => {
                    // A law that grew out of earlier stages carries their deeds: count what any stage of the chain was fed by.
                    let mut chain = vec![tpl.expect("a deed line comes from a template")];
                    for _ in 0..4 { let more: Vec<&LawTemplate> = tpls.iter().filter(|t| chain.iter().any(|c| t.next == c.law.key) && !chain.iter().any(|c| c.law.key == t.law.key)).collect(); chain.extend(more); }
                    let truth = truth_count(run, &chain, line, d.first_tick, d.enact_tick);
                    assert_eq!(line.count, truth, "{who}: says {:?} x{} {:?}, the player really did {truth} between ticks {} and {}", line.verb, line.count, line.what, d.first_tick, d.enact_tick);
                    assert!(line.share_pct == 0 || law.cause.line.contains(&line.count.to_string()) || matches!(line.verb, Verb::Walk | Verb::Idle | Verb::Fuse | Verb::Describe | Verb::Hurt | Verb::Talk | Verb::Feed | Verb::Harvest | Verb::Cast | Verb::Miscast | Verb::Give | Verb::Trade | Verb::Steal | Verb::Claim | Verb::Die | Verb::Discover), "{who}: the sentence carries the number: {}", law.cause.line);
                }
                100 => assert!(line.count >= 1 && line.count <= 12, "{who}: believers {}", line.count),
                101 => { let p = run.law.law(d.parent.expect("a chained law names its parent")).expect("parent on record"); assert!(line.count as u64 <= d.enact_tick - p.born + 400, "{who}: lived with the parent law no longer than it existed"); }
                0..=7 => assert!(line.count >= 1 && line.count as u64 <= d.enact_tick, "{who}: neglect of {} ticks", line.count),
                x => panic!("{who}: unknown cause kind {x}"),
            }
        }
        // Chains end in something the player did.
        let (mut cur, mut depth) = (d.clone(), 0);
        while cur.lines[0].sub == 101 { cur = run.law.cause_detail(cur.parent.unwrap()).unwrap(); depth += 1; assert!(depth <= 4, "{who}: chain too deep"); }
        // Legibility: an omen the player could have seen, at least a minute before.
        let omen_tick = d.omen_tick.unwrap_or_else(|| panic!("{who}: no omen before the law"));
        assert!(omen_tick + 1200 <= seen.tick, "{who}: omen at {omen_tick} but law at {}", seen.tick);
        // One page per law: the omen's pencil entry became the law's page, and everything since is written on it.
        let pages: Vec<&HistoryEntry> = run.law.history.iter().filter(|h| h.law == Some(seen.id)).collect();
        assert!(pages.len() == 1 && pages[0].id == law.entry && d.omen == Some(law.entry), "{who}: {} book entries for one law", pages.len());
        let entry = pages[0];
        assert!(entry.title == law.name && entry.text.contains("Because") && entry.believed.is_some() && !law.cause.from.contains(&entry.id), "{who}: {entry:?}");
        assert_eq!(entry.kind, match law.status { LawStatus::Reverted => EntryKind::Revert, LawStatus::Expired => EntryKind::Death, _ => EntryKind::Law }, "{who}: the page shows the law's state");
        let _ = writeln!(out, "    cause ok  {:<44} {}", law.name, d.lines.iter().map(|l| format!("{:?} x{} ({} %)", l.verb, l.count, l.share_pct)).collect::<Vec<_>>().join(", "));
    }
}

fn check_caps(run: &Run) {
    let n = run.style.name;
    assert!(run.max_active <= 24, "{n}: {} active unlocked laws", run.max_active);
    assert!(run.max_looming <= 8, "{n}: {} omens at once", run.max_looming); // 6, plus one forced by the governor and one law growing up
    assert!(run.law.forming().len() <= 96 && run.law.laws.len() <= 256 && run.law.history.len() <= limits::HISTORY_ENTRIES);
    assert!(run.law.laws.iter().filter(|l| l.status == LawStatus::Locked).count() <= 12);
    for g in LawGroup::ALL { let k = run.law.laws.iter().filter(|l| l.status == LawStatus::Active && run.law.cause_detail(l.id).is_some_and(|d| d.group == *g)).count(); assert!(k <= 6, "{n}: {k} laws in {}", g.label()); }
    for h in &run.law.history { assert!(!h.title.is_empty() && !h.text.is_empty() && h.text.len() <= 1000 && !h.text.contains('{') && !h.title.contains('{') && !h.text.contains("  "), "{n}: bad entry {:?} / {:?}", h.title, h.text); assert!(!h.cause.line.is_empty(), "{n}: entry without a cause: {}", h.title); }
    for p in run.law.pressures() { assert!(!p.title.is_empty() && !p.hint.is_empty() && !p.hint.contains('{') && !p.title.contains('{') && p.pct <= 100, "{n}: bad forming row {p:?}"); }
    for l in &run.law.laws { assert!((30..=100).contains(&l.strength), "{n}: strength {}", l.strength); }
}

fn one(i: usize, style: Style, set: &Set) -> (String, Row) {
    let mut out = String::new();
    let mut run = Run::with(style, WorldSettings::default(), 1000 + i as u64, set.tpls.clone(), set.reg.clone(), set.spell);
    run.time_it = true;
    run.run_to(9_000);
    let forming: Vec<String> = run.law.pressures().into_iter().take(3).map(|p| format!("{:3} %  {}: {}", p.pct, p.title, p.hint)).collect();
    run.run_to(HOUR);
    let (laws_1h, d_1h) = (run.seen.len(), run.distance());
    run.run_to(5 * HOUR);
    let name = run.style.name;
    let _ = writeln!(out, "\n=== {:>2}. {name} ===", i + 1);
    let _ = writeln!(out, "  forming page at 7:30:");
    for f in &forming { let _ = writeln!(out, "    {f}"); }
    for (t, line) in run.timeline.iter().take(46) { let _ = writeln!(out, "  {}  {line}", at_min(*t)); }
    if run.timeline.len() > 46 { let _ = writeln!(out, "  ... {} more lines", run.timeline.len() - 46); }
    for (t, line) in run.timeline.iter().skip(46).filter(|l| l.1.starts_with("LAW") || l.1.starts_with("YOU")) { let _ = writeln!(out, "  {}  {line}", at_min(*t)); }
    check_causes(&run, &set.tpls, &mut out);
    check_caps(&run);
    let whisper = run.whisper_tick.unwrap_or_else(|| panic!("{name}: no whisper at all"));
    let first_law = run.seen.first().map(|l| l.tick).unwrap_or_else(|| panic!("{name}: no law at all"));
    assert!((300..=900).contains(&whisper), "{name}: first whisper at tick {whisper}, promised by 900 (45 s)");
    assert!((12_000..=12_200).contains(&first_law), "{name}: first law at tick {first_law}, promised at the first sunset (12000)");
    let first = run.law.history.iter().filter(|h| h.law.is_some()).min_by_key(|h| h.tick).unwrap(); // it may have been undone since
    assert!(first.text.starts_with("At the first sunset a bell rang once"), "{name}: first law {first_law}, entry tick {}: {} || {:?}", first.tick, first.text, run.law.history.iter().filter(|h| h.law.is_some()).map(|h| (h.tick, h.kind, h.title.as_str())).take(5).collect::<Vec<_>>());
    let sig = run.law.signature(&run.w);
    let comps = distance_components(&sig, run.law.origin_signature());
    let mut tiers = [0usize; 3];
    for l in run.law.active() { tiers[run.law.cause_detail(l.id).unwrap().tier as usize] += 1; }
    let ticks = run.w.tick as f64;
    let enacted = run.seen.iter().filter_map(|l| run.law.cause_detail(l.id)).map(|d| d.template).collect();
    let row = Row { reach: run.reach.clone(), enacted, name, mixed: run.style.mixed, whisper, first_law, laws_1h, laws_5h: run.seen.len(), active: run.law.active().count(), locked: run.law.laws.iter().filter(|l| l.status == LawStatus::Locked).count(), d_1h, d_5h: comps.iter().sum(), comps,
        mean_us: run.ns as f64 / ticks / 1000.0, max_us: run.max_ns as f64 / 1000.0, tiers, grew: run.law.history.iter().filter(|h| h.title.ends_with("grew up")).count() };
    (out, row)
}

fn sweep(set: &Set, label: &str) -> Vec<Row> {
    let all = styles();
    assert_eq!(all.len(), 24);
    let t0 = std::time::Instant::now();
    let results: Vec<(String, Row)> = std::thread::scope(|sc| { let hs: Vec<_> = all.into_iter().enumerate().map(|(i, st)| sc.spawn(move || one(i, st, set))).collect(); hs.into_iter().map(|h| h.join().expect("a style failed")).collect() });
    let secs = t0.elapsed().as_secs_f64();
    for (text, _) in &results { print!("{text}"); }
    println!("\n##### {label} #####");
    println!("{:<13} {:>7} {:>9} {:>4} {:>4} {:>6} {:>6} {:>8} {:>4} {:>6} {:>6}   {:<30} {:>8} {:>8}", "style", "whisper", "first law", "1h", "5h", "active", "locked", "Mi/Ma/Ep", "grew", "D 1h", "D 5h", "laws/props/eco/belief/dial/terr", "mean us", "max us");
    for (_, r) in &results {
        println!("{:<13} {:>6.1}s {:>9} {:>4} {:>4} {:>6} {:>6} {:>8} {:>4} {:>6.1} {:>6.1}   {:<30} {:>8.2} {:>8.0}", r.name, r.whisper as f64 / 20.0, at_min(r.first_law), r.laws_1h, r.laws_5h, r.active, r.locked, format!("{}/{}/{}", r.tiers[0], r.tiers[1], r.tiers[2]), r.grew, r.d_1h as f64 / 100.0, r.d_5h as f64 / 100.0,
            r.comps.iter().map(|c| format!("{:.0}", *c as f64 / 100.0)).collect::<Vec<_>>().join("/"), r.mean_us, r.max_us);
    }
    let rows: Vec<Row> = results.into_iter().map(|r| r.1).collect();
    let mean = rows.iter().map(|r| r.mean_us).sum::<f64>() / rows.len() as f64;
    let worst = rows.iter().map(|r| r.max_us).fold(0.0, f64::max);
    println!("\n24 styles x 360000 ticks in {secs:.1} s wall ({} threads). ws-law step: mean {mean:.2} us, worst single tick {worst:.0} us.", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
    println!("whisper {:.0}..{:.0} s, first law always {}, laws at 1 h {}..{}, at 5 h {}..{}", rows.iter().map(|r| r.whisper).min().unwrap() as f64 / 20.0, rows.iter().map(|r| r.whisper).max().unwrap() as f64 / 20.0, at_min(rows[0].first_law).trim(),
        rows.iter().map(|r| r.laws_1h).min().unwrap(), rows.iter().map(|r| r.laws_1h).max().unwrap(), rows.iter().map(|r| r.laws_5h).min().unwrap(), rows.iter().map(|r| r.laws_5h).max().unwrap());
    // The promises. Single-minded players get fewer laws (the world follows who you are); players who do many things get the full pace.
    for r in &rows {
        assert!(r.laws_1h >= 1 && r.laws_5h >= 2, "{}: {} laws after an hour, {} after five", r.name, r.laws_1h, r.laws_5h);
        assert!(r.active <= 24 + r.locked, "{}: {} active", r.name, r.active);
        if r.mixed {
            assert!((4..=7).contains(&r.laws_1h), "{}: {} laws at 1 h, want about 5", r.name, r.laws_1h);
            assert!((14..=26).contains(&r.laws_5h), "{}: {} laws at 5 h, want about 19", r.name, r.laws_5h);
            assert!(r.active >= 12, "{}: only {} laws in force at 5 h", r.name, r.active);
        }
    }
    // The worst tick here is mostly the scheduler (24 threads); `step_cost` measures it alone.
    assert!(mean < 100.0, "mean ws-law step {mean:.1} us is over the 0.1 ms budget");
    rows
}

/// Which templates the 24 players reached, and how far. A template nobody can feed is a content bug.
fn coverage(set: &Set, rows: &[Row], file: &str) -> (usize, usize, usize) {
    let src = std::fs::read_to_string(file).unwrap_or_default();
    let line_of = |k: Sym| src.lines().position(|l| l.contains(&format!("key: \"{k}\""))).map(|i| i + 1).unwrap_or(0);
    let (mut never_fed, mut never_omen, mut never_law) = (vec![], vec![], vec![]);
    println!("\n{:<26} {:>5} {:<8} {:>4} {:>7} {:>7} {:>7}  line", "template", "tier", "group", "wild", "fed by", "omen in", "law in");
    for t in &set.tpls {
        let k = t.law.key;
        let fed = rows.iter().filter(|r| r.reach.get(&k).is_some_and(|x| x.0 > 0 || x.1 > 0)).count();
        let omen = rows.iter().filter(|r| r.reach.get(&k).is_some_and(|x| x.1 >= 2)).count();
        let law = rows.iter().filter(|r| r.enacted.contains(&k)).count();
        println!("{:<26} {:>5} {:<8} {:>4} {:>7} {:>7} {:>7}  {}", k.as_str(), t.tier.label(), t.group.label(), t.wild, fed, omen, law, line_of(k));
        if t.wild > 2 { continue; } // not in a world of ordinary wildness
        if fed == 0 { never_fed.push(k); } else if omen == 0 { never_omen.push(k); } else if law == 0 { never_law.push(k); }
    }
    let list = |v: &[Sym]| v.iter().map(|k| format!("{k} ({file}:{})", line_of(*k))).collect::<Vec<_>>().join(", ");
    println!("\nnever fed by any of the 24 styles ({}): {}", never_fed.len(), list(&never_fed));
    println!("fed but never showed an omen ({}): {}", never_omen.len(), list(&never_omen));
    println!("showed an omen but never became law ({}): {}", never_law.len(), list(&never_law));
    (never_fed.len(), never_omen.len(), never_law.len())
}

/// The five-hour sweeps use every core; the clock test must not share the machine with them.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The small test templates on the mock registry: the stable regression run.
#[test]
fn twenty_four_styles_five_hours() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let set = Set { tpls: templates(), reg: registry(), spell: "ember_bolt" };
    let rows = sweep(&set, "test templates, mock registry");
    coverage(&set, &rows, concat!(env!("CARGO_MANIFEST_DIR"), "/tests/templates.ron"));
}

/// The shipped laws on the shipped registry: the same 24 players, the same promises.
#[test]
fn shipped_laws_five_hours() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let c = ws_content::content();
    assert!(c.laws.len() >= 40, "content/laws did not load: {:?}", c.errors.iter().filter(|e| e.contains("laws")).collect::<Vec<_>>());
    let set = Set { tpls: c.laws.clone(), reg: c.registry.clone(), spell: "warm_hands" };
    let rows = sweep(&set, "shipped laws, shipped registry");
    let (never_fed, _, _) = coverage(&set, &rows, concat!(env!("CARGO_MANIFEST_DIR"), "/../ws-content/content/laws/base.ron"));
    assert!(never_fed <= 12, "{never_fed} shipped templates are never fed by any of the 24 play styles");
}

/// One player, one thread, nothing else running in this process: what a tick of ws-law costs.
#[test]
fn step_cost() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let c = ws_content::content();
    for (label, set) in [("test templates", Set { tpls: templates(), reg: registry(), spell: "ember_bolt" }), ("shipped laws", Set { tpls: c.laws.clone(), reg: c.registry.clone(), spell: "warm_hands" })] {
        let style = styles().into_iter().find(|s| s.name == "speedrunner").unwrap();
        let mut run = Run::with(style, WorldSettings::default(), 7, set.tpls, set.reg, set.spell);
        run.quiet = true;
        let mut samples: Vec<u32> = Vec::with_capacity(360_000);
        while run.w.tick < 360_000 {
            run.tick_timed(&mut samples);
        }
        samples.sort_unstable();
        let mean = samples.iter().map(|x| *x as f64).sum::<f64>() / samples.len() as f64 / 1000.0;
        let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize] as f64 / 1000.0;
        println!("step cost, {label}: mean {mean:.2} us, median {:.2}, p99 {:.1}, p99.9 {:.0}, p99.99 {:.0}, max {:.0} us over {} ticks ({} laws)", at(0.5), at(0.99), at(0.999), at(0.9999), at(1.0), samples.len(), run.seen.len());
        assert!(mean < 100.0, "{label}: mean {mean:.1} us is over the 0.1 ms budget");
        assert!(at(0.9999) < 1000.0, "{label}: p99.99 {:.0} us is over the 1 ms budget", at(0.9999));
    }
}
