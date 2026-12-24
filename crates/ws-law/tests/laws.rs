//! The promises of divergence.md section 13 that are not about pacing over five hours: speed scaling, abuse, determinism,
//! revert / restore / seal, locks, outside proposals, customs made from beliefs, imports.
mod common;
use common::*;
use ws_law::*;
use ws_types::*;

fn style(name: &'static str, habits: Vec<Habit>) -> Style { Style { name, habits, sleeps: false, indoors_at_night: false, idles: false, special: Special::None, mixed: false } }
fn by_name(name: &str) -> Style { styles().into_iter().find(|s| s.name == name).unwrap() }
fn settings(speed: u16, wild: u16, classic: bool) -> WorldSettings { WorldSettings { change_speed_pct: speed, change_wildness_pct: wild, classic_valley: classic, ..WorldSettings::default() } }
fn first_law(run: &Run) -> u64 { run.seen.first().map(|l| l.tick).unwrap_or(u64::MAX) }
fn law_by_tpl(run: &Run, tpl: &str) -> Option<LawId> { run.law.laws.iter().find(|l| run.law.cause_detail(l.id).is_some_and(|d| d.template == s(tpl))).map(|l| l.id) }
fn forming<'a>(f: &'a [Forming], tpl: &str) -> Option<&'a Forming> { f.iter().find(|x| x.template == s(tpl)) }

#[test]
fn speed_scales_everything_and_frozen_is_silent() {
    for (speed, whisper_by, lo, hi) in [(200u16, 450u64, 4_800u64, 7_800u64), (50, 1_100, 24_000, 24_400), (400, 400, 2_400, 3_900), (100, 900, 12_000, 12_200)] {
        let mut run = Run::new(by_name("lumberjack"), settings(speed, 100, true), 5);
        run.run_to(hi + 1_000);
        let w = run.whisper_tick.expect("a whisper");
        assert!(w <= whisper_by, "speed {speed}: first whisper at {w}, promised by {whisper_by}");
        assert!((lo..=hi).contains(&first_law(&run)), "speed {speed}: first law at {}, wanted {lo}..={hi}", first_law(&run));
        assert_eq!(run.law.cause_detail(run.seen[0].id).unwrap().template, s("trees_fear_axe"), "the lumberjack's first law is about trees");
        println!("speed {speed:3} %: first whisper {:.1} s, first law {}", w as f64 / 20.0, at_min(first_law(&run)));
    }
    let mut frozen = Run::new(by_name("speedrunner"), settings(0, 100, true), 5);
    frozen.run_to(72_000);
    assert!(frozen.law.history.is_empty() && frozen.law.laws.is_empty() && frozen.law.forming().is_empty() && frozen.law.pressures().is_empty(), "a frozen world writes nothing");
    // Changing speed mid-game is continuous: the clock never runs backwards, and the first law comes sooner.
    let mut run = Run::new(by_name("lumberjack"), settings(100, 100, true), 5);
    let mut last = 0;
    while run.w.tick < 12_000 {
        if run.w.tick == 5_000 { run.w.settings.change_speed_pct = 200; }
        run.tick();
        let now = run.law.pacing().dc_min; assert!(now >= last); last = now;
    }
    assert!((8_000..9_000).contains(&first_law(&run)), "switching to Fast at 4:10 lands the first law at {}", at_min(first_law(&run)));
}

#[test]
fn a_world_that_is_not_the_classic_valley_uses_the_governor_alone() {
    let mut lumber = Run::new(by_name("lumberjack"), settings(100, 100, false), 5);
    lumber.run_to(16_000);
    assert!((9_600..=15_600).contains(&first_law(&lumber)), "first law at {}", at_min(first_law(&lumber)));
    let mut idle = Run::new(by_name("statue"), settings(100, 100, false), 5);
    idle.run_to(16_000);
    assert!(idle.whisper_tick.unwrap() <= 900);
    assert!(first_law(&idle) <= 15_600, "the idle player's first law at {}", at_min(first_law(&idle)));
    assert_eq!(idle.law.laws[0].cause.kind, CauseKind::Neglect, "and it is a law about doing nothing");
    println!("no classic valley: lumberjack {}, statue {}", at_min(first_law(&lumber)), at_min(first_law(&idle)));
}

#[test]
fn ten_thousand_kills_in_one_tick_buy_nothing_extra() {
    let mut run = Run::new(style("glitch", vec![]), WorldSettings::default(), 5);
    run.run_to(400);
    let burst = |run: &mut Run, species: &str| {
        run.w.tick += 1; let tick = run.w.tick;
        let ev: Vec<Event> = (0..10_000).map(|i| Event { tick, pos: BlockPos::new(1, 100, 1), actor: EntityId::PLAYER, kind: EventKind::Killed { who: EntityId(9_000 + i), species: s(species) } }).collect();
        let mut ops = Vec::new(); run.law.step(&run.w, &ev, &mut ops);
        for op in ops { if let Op::ProposeLaw(l) = op { run.law.enact(*l, tick); } }
    };
    burst(&mut run, "wolf");
    let f = run.law.forming();
    let rec = forming(&f, "hunted_go_nocturnal").expect("the kills were noticed");
    assert!(rec.pts <= 500, "one tick of 10000 kills is worth {} points, cap 500 before the first law", rec.pts);
    run.run_to(9_599);
    assert!(run.seen.is_empty(), "nothing is enacted before 80 % of the first slot");
    run.run_to(12_100);
    assert_eq!(run.seen.len(), 1);
    // After the first law the cap is 300 a minute.
    burst(&mut run, "longear");
    let f = run.law.forming();
    assert!(forming(&f, "prey_grows_wary").unwrap().pts <= 300, "{} points", forming(&f, "prey_grows_wary").unwrap().pts);
    // The ledger still knows the real number.
    assert_eq!(run.law.tally_total(&TallyKey { verb: Verb::Kill, what: s("longear"), region: None }), 10_000);
}

#[test]
fn same_commands_same_world_with_or_without_a_save_in_between() {
    let go = |reload_at: Option<u64>| {
        let mut run = Run::new(by_name("casual"), WorldSettings::default(), 42);
        run.quiet = true;
        if let Some(t) = reload_at {
            run.run_to(t);
            let bytes = run.law.save();
            run.law = LawState::load(&bytes, &run.w.settings).expect("own save loads");
            run.law.attach_templates(templates());
        }
        run.run_to(60_000);
        (run.law.state_hash(), postcard::to_allocvec(&run.law.history).unwrap(), run.law.laws.len(), run.law.save().len())
    };
    let (a, b, c) = (go(None), go(None), go(Some(50_000)));
    assert!(a.2 >= 3, "the run enacted {} laws", a.2);
    assert_eq!(a.0, b.0, "two identical runs differ"); assert_eq!(a.1, b.1);
    assert_eq!(a.0, c.0, "a save and load at tick 50000 changed the outcome"); assert_eq!(a.1, c.1);
    println!("deterministic: {} laws, {} history bytes, state blob {} bytes", a.2, a.1.len(), a.3);
}

#[test]
fn revert_is_exact_then_blocked_then_dearer_and_seal_is_for_good() {
    let mut run = Run::new(by_name("wolf hunter"), WorldSettings::default(), 5);
    run.run_to(11_999);
    let before = run.world_hash();
    run.run_to(12_002);
    let id = run.seen[0].id;
    let enacted = run.world_hash();
    assert_ne!(before, enacted, "the law changed the world's rules");
    assert!(run.law.signature(&run.w) != Signature::default());
    assert!(run.law.set_status(id, LawStatus::Reverted, "you", run.w.tick));
    run.tick();
    assert_eq!(run.world_hash(), before, "undoing a law puts every property, dial and rule back exactly");
    let page = run.law.history.iter().find(|h| h.law == Some(id)).unwrap();
    assert!(page.kind == EntryKind::Revert && page.title == run.law.law(id).unwrap().name && page.text.contains("Day 1: you undid it. What it already changed stays changed"), "{}", page.text);
    // Restore brings back the enacted world.
    assert!(run.law.set_status(id, LawStatus::Active, "you", run.w.tick));
    run.tick();
    assert_eq!(run.world_hash(), enacted, "restore returns the enacted rules");
    assert!(run.law.set_status(id, LawStatus::Reverted, "you", run.w.tick));
    // No pressure for 30 minutes however many wolves die, then it costs twice as much.
    let t0 = run.w.tick;
    run.w.pops.insert(s("wolf"), 1_000);
    run.run_to(t0 + 35_000);
    let f = run.law.forming();
    let rec = forming(&f, "hunted_go_nocturnal").expect("the record is kept, blocked");
    assert!(rec.pts == 0 && rec.blocked, "blocked for 30 minutes, has {} points", rec.pts);
    run.run_to(t0 + 36_000 + 6_000);
    let f = run.law.forming();
    let rec = forming(&f, "hunted_go_nocturnal").unwrap();
    assert!(rec.pts > 0 && rec.pct <= rec.pts * 100 / 2000 + 1, "after the block it forms again at double the threshold: {} pts = {} %", rec.pts, rec.pct);
    // Sealed: two hours of hunting later it has not come back.
    assert!(run.law.seal(id, run.w.tick));
    assert!(!run.law.set_status(id, LawStatus::Active, "you", run.w.tick), "a sealed law cannot be restored");
    let t1 = run.w.tick;
    run.run_to(t1 + 144_000);
    assert!(run.law.laws.iter().filter(|l| l.key == s("hunted_go_nocturnal.wolf")).all(|l| l.status == LawStatus::Reverted), "a sealed law re-formed");
    assert!(forming(&run.law.forming(), "hunted_go_nocturnal").is_none());
}

#[test]
fn a_locked_law_holds_its_ground() {
    // Gifts first, then blows: the Major law about locked doors wants the ground the Minor law about gifts holds.
    let habits = vec![hw(Act::Give, 2.0, Spot::Village, 0, 20), hw(Act::HitVillager, 3.0, Spot::Village, 20, 80)];
    let mut run = Run::new(style("fickle", habits.clone()), WorldSettings::default(), 5);
    run.run_to(12_100);
    let gift = law_by_tpl(&run, "gift_circle").expect("the first law is about gifts");
    assert!(run.law.set_status(gift, LawStatus::Locked, "you", run.w.tick));
    assert!(!run.law.set_status(gift, LawStatus::Expired, "a magician", run.w.tick), "magic cannot fade a locked law");
    assert!(!run.law.set_status(gift, LawStatus::Reverted, "the Storyteller", run.w.tick), "only you can undo a locked law");
    run.run_to(80 * 1200);
    let strength = run.law.law(gift).unwrap().strength;
    assert_eq!(run.law.law(gift).unwrap().status, LawStatus::Locked);
    assert!(law_by_tpl(&run, "doors_close").is_none(), "the bigger law did not get past the lock");
    let p = run.law.pressures();
    assert!(p.iter().any(|x| x.hint.contains("Blocked by a locked law: Wrenfold Gives Back") && x.pct <= 99), "the book says why: {:?}", p.iter().map(|x| &x.hint).collect::<Vec<_>>());
    // The blows stop at 80 minutes; the held omen passes, and the locked law has not weakened in two hours.
    run.run_to(200 * 1200);
    assert!(run.law.history.iter().any(|h| h.title.starts_with("It passed:")), "the omen faded when the blows stopped");
    assert!(!run.law.engine_laws(&run.w.reg).iter().any(|l| l.tags.contains(&s("omen")) && l.key == s("doors_close")));
    assert_eq!(run.law.law(gift).unwrap().strength, strength, "locked laws never ebb");

    // Without the lock the Major law takes the ground, and the Minor one cannot be restored onto it.
    let mut run = Run::new(style("fickle", habits), WorldSettings::default(), 5);
    run.run_to(80 * 1200);
    let (gift, doors) = (law_by_tpl(&run, "gift_circle").unwrap(), law_by_tpl(&run, "doors_close").expect("doors close"));
    assert_eq!(run.law.law(gift).unwrap().status, LawStatus::Reverted);
    assert!(run.law.history.iter().any(|h| h.law == Some(gift) && h.kind == EntryKind::Revert && h.text.contains("gave way to Wrenfold Locks Its Doors")));
    assert!(!run.law.set_status(gift, LawStatus::Active, "you", run.w.tick), "its ground is taken");
    assert!(run.law.set_status(doors, LawStatus::Reverted, "you", run.w.tick) && run.law.set_status(gift, LawStatus::Active, "you", run.w.tick), "free the ground and it can come back");
    // Twelve locks at most.
    let mut run = Run::new(by_name("curator"), WorldSettings::default(), 5);
    run.quiet = true; run.run_to(360_000);
    assert_eq!(run.law.laws.iter().filter(|l| l.status == LawStatus::Locked).count(), 12);
}

#[test]
fn laws_from_outside_share_the_pacing() {
    let outside = |key: &str, kind: CauseKind| Law { key: s(key), name: format!("Outside {key}"), text: "Something changed because somebody else said so.".into(), dials: vec![DialMod { dial: Dial::RainRate, v: 130 }], cause: Cause { kind, actor: "the Storyteller".into(), line: "Fate had an idea.".into(), ..Cause::default() }, ..Law::default() };
    let mut run = Run::new(style("bystander", vec![hw(Act::Walk, 3.0, Spot::Roam, 0, 300)]), WorldSettings::default(), 5);
    run.run_to(100);
    // The player's own truth is never refused and does not use up the first law.
    let truth0 = run.law.enact(outside("strange_truth", CauseKind::Setting), 100).expect("a chosen truth always lands");
    assert_eq!(run.law.pacing().first_law_tick, None);
    // Proposing the same key again replaces the old law: two laws with one key never coexist.
    let truth = run.law.enact(outside("strange_truth", CauseKind::Setting), 101).expect("a newer version of a truth replaces the old");
    assert_eq!(run.law.laws.iter().filter(|l| l.key == s("strange_truth") && l.status == LawStatus::Active).count(), 1, "one law per key");
    assert_eq!(run.law.law(truth0).unwrap().status, LawStatus::Reverted);
    // A borrowed law takes no slot and wears off.
    let bend = run.law.enact(Law { expires: Some(2_000), ..outside("magician_bend", CauseKind::Magic) }, 102).expect("temporary laws need no slot");
    // The Director's law has to wait for a slot like everyone else's.
    assert!(run.law.enact(outside("fate_law", CauseKind::Director), 103).is_none(), "no slot before the Turning");
    assert!(run.law.pressures().iter().any(|p| p.title == "Outside fate_law"), "it shows on the Forming page while it waits");
    run.run_to(2_400);
    assert_eq!(run.law.law(bend).unwrap().status, LawStatus::Expired);
    assert!(run.law.history.iter().any(|h| h.law == Some(bend) && h.kind == EntryKind::Death && h.text.ends_with("Day 1: wore off. It was only ever borrowed.")));
    assert_eq!(run.law.law(truth).unwrap().status, LawStatus::Active);
    run.run_to(60_000);
    let fate = run.law.laws.iter().find(|l| l.key == s("fate_law")).expect("the queued law was enacted when its slot came");
    assert!(fate.born >= 12_000 && fate.status == LawStatus::Active, "born at {}", fate.born);
    assert!(run.law.pacing().slots_used >= 2, "and it used a slot");
    assert_eq!(run.law.dial(Dial::RainRate), 169, "two laws at 130 % multiply");
    println!("outside laws: truth at once, bend wore off, fate enacted at {}", at_min(fate.born));
}

#[test]
fn a_belief_no_template_covers_still_becomes_a_custom() {
    let habits = vec![h(Act::Claim("is_lucky:well", "the well is lucky"), 1.0, Spot::Village), h(Act::Rumour("stole:jun.dov", "Jun stole from Dov"), 0.5, Spot::Village), h(Act::Rumour("is_friend:you", "you are a friend"), 0.4, Spot::Village)];
    let mut run = Run::new(style("gossip", habits), WorldSettings::default(), 5);
    run.run_to(100 * 1200);
    for l in &run.law.laws { println!("  {:<34} {:<26} {}  <- {}", l.name, l.key.as_str(), l.text, l.cause.line); }
    let lucky = run.law.laws.iter().find(|l| l.key == s("custom.is_lucky.well")).expect("the custom exists, keyed the way ws-mind names it");
    assert_eq!(lucky.name, "The Well for Luck");
    assert!(lucky.text.starts_with("Wrenfold holds that the well is lucky.") && lucky.cause.kind == CauseKind::Belief && lucky.cause.line.contains("of 12 villagers believe \"the well is lucky\""), "{} / {}", lucky.text, lucky.cause.line);
    assert!(lucky.mods.is_empty() && lucky.dials == vec![DialMod { dial: Dial::VillagerJoy, v: 108 }], "a well is not a thing in this registry: the village's mood changes instead");
    let d = run.law.cause_detail(lucky.id).unwrap();
    assert!(d.lines.iter().any(|x| x.sub == 100) && d.aspect == s("creed"));
    assert!(run.law.laws.iter().any(|l| l.key == s("custom.stole.jun.dov") && l.name == "Jun Cast Out" && l.text.starts_with("Wrenfold holds that Jun stole from Dov.")), "two-term claims get their own law");
    assert!(run.law.laws.iter().any(|l| l.key == s("custom.is_friend.you") && l.name == "The Truce with You"), "beliefs about you are customs too");
    // ws-mind lets a custom go when the village stops believing it.
    let id = lucky.id;
    assert!(run.law.set_status(id, LawStatus::Expired, "Fewer than a quarter of Wrenfold still believe it.", run.w.tick));
    assert!(run.law.history.iter().any(|h| h.law == Some(id) && h.text.contains("Fewer than a quarter of Wrenfold still believe it. So it faded.")));
    // A belief about a real thing changes the thing.
    let mut run = Run::new(style("gossip", vec![h(Act::Claim("is_sacred:woolback", "woolbacks are holy"), 1.0, Spot::Village)]), WorldSettings::default(), 5);
    run.run_to(40 * 1200);
    let holy = run.law.laws.iter().find(|l| l.key == s("custom.is_sacred.woolback")).expect("woolbacks kept holy");
    assert!(holy.name == "Woolbacks Kept Holy" && holy.dials.is_empty() && holy.mods.iter().any(|m| m.prop == Prop::Sacred && m.sel.id == s("woolback")), "{holy:?}");
    assert!(run.w.reg.props(Thing::creature(s("woolback"))).get(Prop::Sacred) >= 30);
}

#[test]
fn belief_feeds_respect_their_selector() {
    // Only a creature can be made an ally by rumour, and beliefs about you feed only laws that ask for you.
    let tpl = |key: &str, sel: Sel| LawTemplate { law: Law { key: s(key), name: format!("Law {key}"), text: "A test law about {s}.".into(), dials: vec![DialMod { dial: Dial::VillagerJoy, v: 110 }], ..Law::default() }, tier: Tier::Minor, wild: 1, group: LawGroup::Faith, aspect: s(key),
        feeds: vec![Feed { src: FeedSrc::Belief(s("is_friend")), sel, pts_pct: 100 }], gates: vec![], omen: "something about the {s}".into(), omen_rules: vec![], murmur: String::new(), next: Sym::NONE };
    let tpls = vec![tpl("creatures_only", Sel::kind(Kinds::CREATURE)), tpl("about_you", Sel::key(s("you"))), tpl("anything", Sel::default())];
    let habits = vec![h(Act::Rumour("is_friend:wolf", "wolves are friends"), 1.0, Spot::Village), h(Act::Rumour("is_friend:well", "the well is a friend"), 1.0, Spot::Village), h(Act::Rumour("is_friend:you", "you are a friend"), 1.0, Spot::Village)];
    let mut run = Run::with(style("gossip", habits), WorldSettings::default(), 5, tpls, registry(), "ember_bolt");
    run.run_to(20 * 1200);
    let f = run.law.forming();
    let fed = |tpl: &str, what: &str| f.iter().any(|x| x.template == s(tpl) && x.bound.key == s(what)) || run.law.laws.iter().any(|l| l.key == Sym::new(&format!("{tpl}.{what}")));
    assert!(fed("creatures_only", "wolf") && !fed("creatures_only", "well") && !fed("creatures_only", "you"));
    assert!(fed("about_you", "you") && !fed("about_you", "wolf") && !fed("about_you", "well"));
    assert!(fed("anything", "wolf") && fed("anything", "well") && !fed("anything", "you"), "a feed without a selector takes any thing, but not you");
    assert!(!run.law.laws.iter().any(|l| l.key.as_str().starts_with("custom.")) && !f.iter().any(|x| x.template.as_str().starts_with("custom.")), "templates cover these beliefs, so no generic custom forms");
}

#[test]
fn undoing_a_law_fades_what_grew_from_it() {
    let mut run = Run::new(by_name("hermit"), WorldSettings::default(), 5);
    run.quiet = true;
    run.run_to(360_000);
    let (child, parent) = run.law.laws.iter().filter(|l| l.status == LawStatus::Active).find_map(|l| { let d = run.law.cause_detail(l.id)?; let p = d.parent?; (d.lines[0].sub == 101 && run.law.law(p)?.status == LawStatus::Active).then_some((l.id, p)) }).expect("a law that lives off another law");
    assert!(run.law.dependents(parent).contains(&child));
    assert!(run.law.revert_preview(parent, &run.w.reg).unwrap().dependents.contains(&child));
    assert!(run.law.set_status(parent, LawStatus::Reverted, "you", run.w.tick));
    run.run_to(360_000 + 1_100);
    assert_eq!(run.law.law(child).unwrap().status, LawStatus::Active, "it gets a minute");
    run.run_to(360_000 + 1_500);
    assert_eq!(run.law.law(child).unwrap().status, LawStatus::Expired);
    assert!(run.law.history.iter().any(|h| h.law == Some(child) && h.text.contains("could not stand on its own")));
}

#[test]
fn every_law_raises_the_distance_and_a_tame_world_stays_tame() {
    let mut run = Run::new(by_name("casual"), WorldSettings::default(), 5);
    run.quiet = true;
    let mut seen = 0; let mut last = 0;
    while run.w.tick < 120_000 {
        run.tick();
        if run.seen.len() > seen && run.law.active().count() > seen {
            seen = run.seen.len();
            let sig = run.law.signature(&run.w);
            let laws = distance_components(&sig, run.law.origin_signature())[0];
            if run.law.active().count() == seen { assert!(laws > last, "law {seen} did not raise the laws component ({last} -> {laws})"); }
            last = laws;
        }
    }
    assert!(seen >= 5);
    let mut tame = Run::new(by_name("speedrunner"), settings(100, 50, true), 5);
    tame.quiet = true; tame.run_to(360_000);
    let tpls = templates();
    assert!(tame.max_active <= 16, "{} active in a tame world", tame.max_active);
    for l in &tame.law.laws { let d = tame.law.cause_detail(l.id).unwrap(); assert!(d.tier != Tier::Epochal && tpls.iter().find(|t| t.law.key == d.template).is_none_or(|t| t.wild <= 1), "{} does not belong in a tame world", l.name); }
    println!("tame world: {} laws in 5 h, distance {:.1}", tame.seen.len(), tame.distance() as f64 / 100.0);
}

#[test]
fn ten_thousand_damaged_saves_never_panic_and_never_exceed_a_cap() {
    let mut run = Run::new(by_name("casual"), WorldSettings::default(), 9);
    run.quiet = true; run.run_to(40_000);
    let blob = run.law.save();
    let world = Mock::new(WorldSettings::default(), registry());
    let events = [Event { tick: 1, pos: BlockPos::new(0, 100, 0), actor: EntityId::PLAYER, kind: EventKind::Killed { who: EntityId(77), species: s("wolf") } }, Event { tick: 1, pos: BlockPos::new(0, 100, 0), actor: EntityId::PLAYER, kind: EventKind::BlockBroken { block: s("paleleaf_log") } }];
    let mut r = Rng::from_seed(2026);
    let (mut loaded, mut rejected) = (0, 0);
    for i in 0..10_000 {
        let mut b = blob.clone();
        match i % 4 { 0 => { let n = r.below(b.len() as u32) as usize; b.truncate(n); } 1 => { let at = r.below(b.len() as u32) as usize; b.insert(at, r.below(256) as u8); } _ => for _ in 0..1 + r.below(6) { let at = r.below(b.len() as u32) as usize; b[at] = r.below(256) as u8; } }
        let Ok(mut law) = LawState::load(&b, &world.settings) else { rejected += 1; continue };
        loaded += 1;
        law.attach_templates(templates());
        let mut ops = Vec::new();
        for _ in 0..8 { law.step(&world, &events, &mut ops); }
        for op in ops.drain(..) { if let Op::ProposeLaw(l) = op { law.enact(*l, 1); } }
        let _ = (law.pressures(), law.signature(&world), law.engine_laws(&world.reg), law.prop_mods(), law.pacing(), law.dial(Dial::TradePrice));
        assert!(law.laws.len() <= limits::ACTIVE_LAWS && law.history.len() <= limits::HISTORY_ENTRIES && law.forming().len() <= 96, "case {i}: a cap was exceeded");
        assert!(law.laws.iter().filter(|l| l.status == LawStatus::Locked).count() <= 12 && law.laws.iter().all(|l| l.rules.len() <= limits::RULES_PER_LAW && l.name.chars().count() <= limits::NAME_LEN && l.strength <= 100));
    }
    assert!(loaded > 500, "only {loaded} damaged saves still parsed; the test is not exercising the clean-up");
    println!("fuzz: {loaded} damaged saves loaded and ran, {rejected} refused, blob {} bytes", blob.len());
    // A law that makes no sense is left behind with a note.
    let mut bad = run.law.clone();
    bad.laws[0].name.clear();
    let back = LawState::load(&bad.save(), &world.settings).unwrap();
    assert_eq!(back.laws.len(), run.law.laws.len() - 1);
    assert!(back.history.iter().any(|h| h.title == "A law did not survive the journey"));
}

#[test]
fn the_book_explains_a_law_in_sentences() {
    let mut run = Run::new(by_name("wolf hunter"), WorldSettings::default(), 5);
    run.run_to(12_100);
    let law = run.law.law(run.seen[0].id).unwrap();
    let lines = explain(law, &run.w.reg);
    for l in &lines { println!("  {l}"); }
    assert_eq!(lines[0], "Wolves are far more nocturnal (+60).");
    assert_eq!(lines[1], "Wolves are much more aggressive (+25).");
    assert!(lines[2].starts_with("Wolves, on seeing you at night: follow the other"), "{}", lines[2]);
    let preview = run.law.revert_preview(law.id, &run.w.reg).unwrap();
    assert!(preview.note.contains("does not put back blocks") && preview.reverts == lines);
    assert!(run.law.preview(s("prey_grows_wary"), Thing::creature(s("longear")), &run.w.reg).is_some_and(|l| l.name == "The Longears Keep Watch"));
    assert!(run.law.template_keys().len() >= templates().len() + 30, "shipped templates plus the built-in customs");
}

/// Everybody walks, finds places and leaves the village alone for a while. None of that may outrank what somebody does all day.
#[test]
fn background_deeds_cannot_beat_an_active_signature() {
    use common::Act::*; use common::Spot::*;
    let shipped = ws_content::content(); let bg = |v: Verb| matches!(v, Verb::Walk | Verb::Swim | Verb::Discover | Verb::Idle | Verb::Eat | Verb::Neglect);
    for (name, act, rate, own) in [("feller", Fell("paleleaf_log"), 6.0, Verb::Fell), ("digger", Dig("stone"), 25.0, Verb::Dig), ("layer", Place("plank"), 20.0, Verb::Place), ("slayer", Kill("wolf"), 1.5, Verb::Kill), ("giver", Give, 2.0, Verb::Give), ("caster", Cast, 4.0, Verb::Cast)] {
        // twice as much walking and exploring as anybody needs
        let mut run = Run::with(style(name, vec![h(act, rate, Far), h(Walk, 8.0, Roam), h(Explore, 0.6, Roam), h(Eat, 1.0, Home)]), WorldSettings::default(), 9, shipped.laws.clone(), shipped.registry.clone(), "ember_bolt"); run.w.pops.insert(s("wolf"), 1_000); run.run_to(72_000);
        let mut laws: Vec<(u64, Verb)> = run.law.laws.iter().filter_map(|l| run.law.cause_detail(l.id).and_then(|d| d.lines.iter().filter(|c| c.sub == 255).max_by_key(|c| c.pts).or(d.lines.first()).map(|c| (l.born, c.verb)))).collect(); laws.sort_by_key(|l| l.0);
        println!("{name}: {laws:?} {:?}", run.law.laws.iter().map(|l| (l.key, l.born, l.cause.line.clone())).collect::<Vec<_>>()); assert_eq!(laws.first().map(|l| l.1), Some(own), "{name}: the first law is about something else"); assert!((3..=8).contains(&laws.len()), "{name}: {} laws in an hour", laws.len());
        assert!(laws.iter().filter(|l| bg(l.1)).count() * 3 <= laws.len(), "{name}: the background took over: {laws:?}");
    }
    // and for somebody who only walks, walking is the signature
    let mut run = Run::with(style("walker", vec![h(Walk, 10.0, Roam), h(Explore, 0.5, Roam)]), WorldSettings::default(), 9, shipped.laws.clone(), shipped.registry.clone(), "ember_bolt"); run.w.pops.insert(s("wolf"), 1_000); run.run_to(72_000);
    let first = run.law.laws.iter().min_by_key(|l| l.born).expect("a law"); let d = run.law.cause_detail(first.id).unwrap(); assert!(d.lines.iter().any(|c| matches!(c.verb, Verb::Walk | Verb::Discover)), "{:?}", first.cause.line);
}

/// Two events of one name: the second is refused while the first stands, and a passing taste gives way to the lasting law.
#[test]
fn nothing_comes_twice_under_one_name() {
    let mut run = Run::new(by_name("casual"), WorldSettings::default(), 5); run.run_to(14_000); let t = run.w.tick;
    let law = |key: &str, passing: bool| Law { key: s(key), name: "The driftfish came back".into(), text: "They came back.".into(), dials: vec![DialMod { dial: Dial::RainRate, v: 110 }], cause: Cause { kind: CauseKind::Director, line: "They were left alone.".into(), ..Default::default() }, expires: passing.then_some(t + 9_000), strength: 60, ..Law::default() };
    let first = run.law.enact(law("back_1", true), t).expect("a passing law is let in"); assert!(run.law.enact(law("back_2", true), t).is_none(), "the same thing twice");
    run.law.enact(law("back_3", false), t); run.run_to(t + 40_000);
    let on: Vec<&Law> = run.law.active().filter(|l| l.name == "The driftfish came back").collect(); assert!(on.len() == 1 && on[0].id != first, "{:?}", on.iter().map(|l| (l.key, l.expires)).collect::<Vec<_>>());
}
