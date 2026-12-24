//! Tests of docs/design/properties.md section 10 (numbered as there) and of each native behaviour.
use super::{engine::*, index::*, testworld::*};
use std::time::Instant;
use ws_types::{glam::Vec3, limits as l, *};

fn bp(x: i32, y: i32, z: i32) -> BlockPos { BlockPos::new(x, y, z) }
fn sym(s: &str) -> Sym { Sym::new(s) }
fn key(s: &str) -> CounterKey { CounterKey { scope: Scope::World, id: sym(s) } }
fn with_rules(mut d: BlockDef, rules: Vec<Rule>) -> BlockDef { d.rules = rules; d }
fn with_forms(mut d: BlockDef, forms: &[(Form, &str)]) -> BlockDef { d.forms = forms.iter().map(|(f, k)| (*f, sym(k))).collect(); d }
fn species(mut d: SpeciesDef, rules: Vec<Rule>) -> SpeciesDef { d.rules = rules; d }
fn law(id: u32, name: &str, rules: Vec<LawRule>, mods: Vec<PropMod>) -> Law { Law { id: LawId(id), key: sym(name), name: name.into(), text: name.into(), rules, mods, strength: 100, ..Default::default() } }
fn stone() -> BlockDef { bdef("stone", &[(Prop::Solid, 100), (Prop::Hard, 60), (Prop::Opaque, 100)]) }
/// One column with a stone floor whose top is y = 9, so things stand at y = 10.
fn floor_world(reg: Registry, cols: i32) -> TestWorld {
    let mut w = TestWorld::new(reg);
    w.columns(0, 0, cols - 1, cols - 1);
    let s = w.id("stone");
    w.fill(bp(0, 0, 0), bp(32 * cols - 1, 9, 32 * cols - 1), Cell::new(s));
    w
}
fn count_of(w: &TestWorld, name: &str) -> u32 { w.count(w.id(name)) }
macro_rules! fire_ev { ($w:expr, $ev:expr) => {{ let ev = $ev; $w.fired.push(ev); }}; }
fn counter(w: &TestWorld, name: &str) -> i32 { w.engine.counter(key(name), BlockPos::default(), Subject::None) }

// ---------------------------------------------------------------- section 10, in order

#[test]
fn t01_fire_is_capped_per_section_and_cheap() {
    let reg = registry(vec![stone(), bdef("tinder", &[(Prop::Solid, 100), (Prop::Flammable, 100), (Prop::Fuel, 100)])], vec![], vec![]);
    let mut w = TestWorld::new(reg);
    w.columns(0, 0, 2, 2);
    let t = w.id("tinder");
    w.fill(bp(32, 64, 32), bp(63, 95, 63), Cell::new(t));
    w.load_all();
    w.record = true;
    let mut e = std::mem::take(&mut w.engine);
    assert!(e.ignite(&mut w, bp(48, 80, 48), EntityId::NONE));
    w.engine = e;
    let by_hand = w.recorded.len();
    let mut worst = 0.0f64;
    for _ in 0..6000 { let t0 = Instant::now(); w.step(); worst = worst.max(t0.elapsed().as_secs_f64() * 1000.0); }
    let lit: Vec<u64> = w.recorded[by_hand..].iter().filter(|(_, c)| c.new.has(Flag::Burning) && !c.old.has(Flag::Burning)).map(|(t, _)| *t).collect();
    assert!(lit.len() > 300, "fire should keep spreading, lit {}", lit.len());
    let mut most = 0;
    for (i, t) in lit.iter().enumerate() { let n = lit[i..].iter().take_while(|x| **x < t + 1200).count(); most = most.max(n); }
    assert!(most <= 240, "{most} ignitions in one section within 1200 ticks");
    assert!(worst < 8.0, "slowest tick {worst:.3} ms");
    assert!(count_of(&w, "tinder") < 32 * 32 * 32);
    println!("fire: {} ignitions in 6000 ticks, at most {most} per 1200, slowest tick {worst:.3} ms, {} burning at the end", lit.len(), w.engine.stats.burning);
}

fn spread_world(runtime: bool, cols: i32) -> TestWorld {
    let mut reg = registry(vec![bdef("soil", &[(Prop::Solid, 100), (Prop::Hard, 10), (Prop::Fertile, 100)])], vec![], vec![]);
    let creep = bdef("creep", &[(Prop::Solid, 100), (Prop::Hard, 10), (Prop::Spread, 100)]);
    assert!(reg.insert(Creation::Block(creep), runtime));
    reg.rebuild(&[]);
    let mut w = TestWorld::new(reg);
    w.columns(0, 0, cols - 1, cols - 1);
    let (soil, creep) = (w.id("soil"), w.id("creep"));
    assert_eq!(creep.0 >= FIRST_RUNTIME_BLOCK, runtime);
    w.fill(bp(0, 0, 0), bp(32 * cols - 1, 95, 32 * cols - 1), Cell::new(soil));
    // the stock block starts from one cell; the created one is seeded in every section, because a blob that
    // may fill only an eighth of a section cannot cross it to reach the next
    if runtime { for x in 0..cols { for z in 0..cols { for y in 0..3 { w.raw(bp(x * 32 + 16, y * 32 + 16, z * 32 + 16), Cell::new(creep)); } } } }
    else { w.raw(bp(16 * cols, 50, 16 * cols), Cell::new(creep)); }
    w.load_all();
    w
}
#[test]
fn t02_spread_stops_at_the_section_and_census_caps() {
    // a stock block: half a section at most
    let mut w = spread_world(false, 2);
    let creep = w.id("creep");
    let mut most = 0;
    for _ in 0..200 { w.run(1000); most = w.secs.keys().map(|s| w.section_count(*s, creep)).max().unwrap_or(0); assert!(most <= l::SECTION_COPIES); }
    assert!(most > 8000, "the spreader should have neared its cap, got {most}");
    println!("spread: stock block reached {most} of {} in its fullest section, {} cells in all", l::SECTION_COPIES, w.count(creep));
    // a block created in the world: 4096 per section, 150 000 in all
    let mut w = spread_world(true, 4);
    let creep = w.id("creep");
    for _ in 0..200 {
        w.run(1000);
        let most = w.secs.keys().map(|s| w.section_count(*s, creep)).max().unwrap_or(0);
        assert!(most <= l::SECTION_COPIES_RUNTIME, "{most} in one section");
        assert!(w.count(creep) <= l::RUNTIME_BLOCK_CELLS && w.engine.census[creep.0 as usize] == w.count(creep));
    }
    let most = w.secs.keys().map(|s| w.section_count(*s, creep)).max().unwrap_or(0);
    assert!(most > 3000 && w.count(creep) > 100_000, "created block should near both caps: {most} per section, {} total", w.count(creep));
    println!("spread: created block reached {most} of {} per section and {} of {} in all", l::SECTION_COPIES_RUNTIME, w.count(creep), l::RUNTIME_BLOCK_CELLS);
}

#[test]
fn t03_spawn_loop_is_starved_into_a_runaway() {
    let spawn = |other: &str| Rule::new(Trigger::Born, &[], &[Effect::Spawn { what: SpawnRef::Species(sym(other)), count: 1, r: 3, inherit: false }]);
    let reg = registry(vec![stone()], vec![species(sdef("aa", &[(Prop::Alive, 20)]), vec![spawn("bb")]), species(sdef("bb", &[(Prop::Alive, 20)]), vec![spawn("aa")])], vec![]);
    let mut w = floor_world(reg, 3);
    w.load_all();
    let mut n = 0u32;
    let mut most = (0, 0);
    for tick in 0..70_000u32 {
        if tick % 50 == 0 {
            // births and deaths keep coming, as they would in a breeding herd
            for (k, name) in ["aa", "bb"].iter().enumerate() {
                let def = k as u16;
                let mine: Vec<EntityId> = w.ents.iter().filter(|e| e.def == def).map(|e| e.id).collect();
                if mine.len() >= 20 { w.remove(mine[0]); }
                n += 1;
                let at = Vec3::new(16.0 + 32.0 * (n % 3) as f32, 10.0, 16.0 + 32.0 * ((n / 3) % 3) as f32);
                let mut e = std::mem::take(&mut w.engine);
                let room = e.spawn_room(&w, def, BlockPos::from_vec(at));
                w.engine = e;
                if room { w.spawn(sym(name), at, EntityId::NONE); }
            }
        }
        w.step();
        most = (most.0.max(w.species_count(0)), most.1.max(w.species_count(1)));
        assert!(most.0 <= l::PER_SPECIES as u32 && most.1 <= l::PER_SPECIES as u32);
    }
    let buckets: Vec<Bucket> = w.engine.ix.rules.iter().map(|r| *w.engine.bucket(r.uid).expect("bucket")).collect();
    assert_eq!(buckets.len(), 2);
    assert!(buckets.iter().all(|b| b.runaway && b.fatigue == 4), "{buckets:?}");
    assert_eq!(w.history.len(), 2, "one line per rule: {:?}", w.history);
    assert!(w.history[0].contains("pushes back against") && w.history[0] != w.history[1]);
    println!("spawn loop: peak population {most:?}, both rules runaway, history: {:?}", w.history);
}

fn busy_world(seed: u64) -> TestWorld {
    use Prop::*;
    let near_few = Cond::Near { what: Sel::key(sym("cap")), r: 3, cmp: Cmp::Lt, n: 4 };
    let blocks = vec![
        stone(),
        bdef("soil", &[(Solid, 100), (Hard, 10), (Opaque, 100), (Fertile, 60)]),
        with_forms(bdef("turf", &[(Solid, 100), (Hard, 10), (Opaque, 100), (Alive, 40), (Spread, 60), (Sunfed, 40), (Flammable, 30), (Fuel, 10), (Fertile, 30)]), &[(Form::Withered, "soil"), (Form::Burnt, "soil")]),
        with_forms(bdef("water", &[(Fluid, 100), (Wet, 100), (Freezable, 40)]), &[(Form::Frozen, "ice")]),
        with_forms(bdef("ice", &[(Solid, 100), (Hard, 20), (Cold, 50), (Meltable, 60)]), &[(Form::Melted, "water")]),
        bdef("sand", &[(Solid, 100), (Hard, 8), (Loose, 80), (Mass, 40)]),
        with_forms(bdef("log", &[(Solid, 100), (Hard, 30), (Flammable, 60), (Fuel, 60)]), &[(Form::Burnt, "ash")]),
        bdef("ash", &[(Solid, 100), (Hard, 4), (Loose, 40)]),
        bdef("ember", &[(Solid, 100), (Heat, 90), (Glow, 60)]),
        with_forms(bdef("crop", &[(Growth, 80), (Alive, 20), (Thirsty, 30), (Flammable, 40)]), &[(Form::Grown, "ripe"), (Form::Withered, "air")]),
        bdef("ripe", &[(Alive, 20), (Edible, 30)]),
        with_rules(bdef("cap", &[(Alive, 30), (Glow, 20)]), vec![Rule::new(Trigger::RandomTick, &[near_few], &[Effect::Spread { to: BlockRef::Me, into: Sel::default(), dirs: 0, count: 1 }]).chance_pct(25.0).cooldown(20).budget(6, 2)]),
        with_rules(bdef("bramble", &[(Solid, 20), (Sharp, 40), (Alive, 30)]), vec![Rule::new(Trigger::Touched { by: Sel::kind(Kinds::LIVING) }, &[], &[Effect::Damage { who: Who::Other, amount: 1, kind: DamageKind::Pierce }, Effect::Count { key: key("c_pricks"), delta: 1 }]).cooldown(10)]),
        bdef("pod", &[(Solid, 100), (Hard, 5), (Explosive, 48), (Flammable, 100)]),
    ];
    let creatures = vec![
        species(sdef("woolback", &[(Alive, 60), (Fearful, 70), (Social, 80)]), vec![
            Rule::new(Trigger::Hurt, &[], &[Effect::Emit { signal: sym("panic"), r: 8 }]),
            Rule::new(Trigger::Signal(sym("panic")), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Other, dur: 100 }, Effect::Count { key: key("c_panics"), delta: 1 }]),
            Rule::new(Trigger::Every { ticks: 40 }, &[Cond::Light { cmp: Cmp::Ge, v: 8 }], &[Effect::ModProp { who: Who::Me, prop: Speed, op: Math::Add, v: 10, dur: 30 }]).chance_pct(50.0),
        ]),
        species(sdef("molder", &[(Alive, 30), (Burrow, 40)]), vec![Rule::new(Trigger::Every { ticks: 40 }, &[], &[Effect::Break { at: Where::RandomNear { r: 1, sel: Sel::kind(Kinds::BLOCK).needs(Hard, Cmp::Le, 10) }, drop: false }, Effect::Count { key: key("c_tunnels"), delta: 1 }]).budget(3, 3)]),
    ];
    let mut w = TestWorld::new(registry(blocks, creatures, vec![]));
    w.seed = seed;
    w.columns(0, 0, 1, 1);
    let id = |w: &TestWorld, s: &str| Cell::new(w.id(s));
    w.fill(bp(0, 0, 0), bp(63, 7, 63), id(&w, "stone"));
    w.fill(bp(0, 8, 0), bp(63, 9, 63), id(&w, "soil"));
    w.fill(bp(4, 10, 4), bp(12, 10, 12), id(&w, "turf"));
    w.fill(bp(20, 10, 20), bp(40, 13, 40), id(&w, "log"));
    w.fill(bp(44, 10, 44), bp(50, 10, 50), id(&w, "crop"));
    w.fill(bp(52, 20, 10), bp(54, 30, 12), id(&w, "sand"));
    w.raw(bp(30, 14, 30), id(&w, "pod")); w.raw(bp(32, 14, 30), id(&w, "pod"));
    w.raw(bp(10, 10, 40), id(&w, "cap")); w.raw(bp(8, 10, 50), id(&w, "ice")); w.raw(bp(15, 10, 50), id(&w, "bramble"));
    let water = w.id("water");
    w.raw(bp(46, 10, 43), Cell::new(water));
    w.load_all();
    for i in 0..12 { w.add_ent(Kinds::CREATURE, if i % 3 == 0 { "molder" } else { "woolback" }, Vec3::new(14.5 + i as f32, 10.0, 49.5)); }
    w.rebuild(None, vec![law(7, "restless_wood", vec![LawRule { host: Sel::kind(Kinds::BLOCK).needs(Flammable, Cmp::Ge, 50), rule: Rule::new(Trigger::NeighborChanged, &[], &[Effect::Count { key: key("c_stirs"), delta: 1 }]).chance_pct(50.0) }], vec![PropMod { sel: Sel::key(sym("turf")), prop: Spread, op: Math::Add, v: 20 }])]);
    w
}
/// The same scripted commands for every run.
fn busy_run(seed: u64, ticks: u64) -> (u64, Stats) {
    let mut w = busy_world(seed);
    let water = w.id("water");
    for t in 0..ticks {
        match t {
            50 => { let mut e = std::mem::take(&mut w.engine); e.ignite(&mut w, bp(20, 13, 20), EntityId::NONE); w.engine = e; }
            400 => w.put(bp(8, 11, 50), Cell::new(water)),
            900 => { let mut e = std::mem::take(&mut w.engine); e.ignite(&mut w, bp(30, 14, 30), EntityId::NONE); w.engine = e; }
            _ => {}
        }
        if t % 97 == 0 { let ids: Vec<EntityId> = w.ents.iter().map(|e| e.id).collect(); if let Some(id) = ids.get((t / 97) as usize % ids.len().max(1)) { w.hurt(*id, 1, DamageKind::Blunt, EntityId::NONE); fire_ev!(w, Ev::cell(Trig::Touched, bp(15, 10, 50)).by(Subject::Ent(*id))); } }
        w.step();
    }
    (w.hash(), w.engine.stats)
}
#[test]
fn t04_same_seed_and_commands_give_the_same_world() {
    let (a, stats) = busy_run(11, 10_000);
    let (b, _) = busy_run(11, 10_000);
    let (c, _) = busy_run(12, 10_000);
    assert_eq!(a, b);
    assert_ne!(a, c, "another seed should not land on the same world");
    assert!(stats.ignitions > 20 && stats.spreads > 5 && stats.explosions >= 1, "the run should have been busy: {stats:?}");
    println!("determinism: 10 000 ticks twice, hash {a:016x}; {} ignitions, {} spreads, {} explosions", stats.ignitions, stats.spreads, stats.explosions);
}

fn live_signal_cycle(ix: &RuleIndex) -> bool {
    let edges: Vec<(Sym, Sym)> = ix.rules.iter().filter(|r| !r.dead).flat_map(|r| { let a = if let Trigger::Signal(a) = r.rule.on { Some(a) } else { None }; r.rule.effects.iter().filter_map(move |e| match (a, e) { (Some(a), Effect::Emit { signal, .. }) => Some((a, *signal)), _ => None }).collect::<Vec<_>>() }).collect();
    edges.iter().any(|&(a, b)| { let (mut seen, mut stack) = (vec![b], vec![b]); while let Some(x) = stack.pop() { if x == a { return true; } for &(p, q) in &edges { if p == x && !seen.contains(&q) { seen.push(q); stack.push(q); } } } false })
}
fn check_rule_limits(r: &Rule, what: &str) {
    assert!(r.conds.len() <= 4 && r.effects.len() <= 4 && !r.effects.is_empty() && r.chance <= 10_000, "{what}");
    assert!((1..=l::BUDGET_CAP).contains(&r.budget.cap) && r.budget.regen <= l::BUDGET_REGEN, "{what}: budget {:?}", r.budget);
    if let Trigger::Every { ticks } = r.on { assert!(ticks >= l::MIN_EVERY, "{what}"); }
    let costed = r.effects.iter().any(|e| e.cost() > 0);
    if costed && r.on == Trigger::RandomTick { assert!(r.chance <= 2500, "{what}"); }
    let radius = |w: &Where| match w { Where::RandomNear { r, .. } => *r <= l::EFFECT_RADIUS, Where::Ring { r, max, .. } => *r <= l::EFFECT_RADIUS && *max <= l::RING_MAX, Where::Offset(x, y, z) => [x, y, z].iter().all(|v| v.unsigned_abs() <= l::EFFECT_RADIUS), _ => true };
    for c in &r.conds { if let Cond::Near { r, n, .. } = &c.c { assert!(*r <= l::EFFECT_RADIUS && *n <= 16, "{what}"); } }
    for e in &r.effects {
        match e {
            Effect::SetBlock { at, .. } | Effect::SetFlag { at, .. } | Effect::SetLevel { at, .. } | Effect::Break { at, .. } | Effect::Feel { at, .. } => assert!(radius(at), "{what}"),
            Effect::Spread { count, .. } => assert!((1..=l::SPREAD_COUNT).contains(count) && r.cooldown >= l::CD_SPREAD, "{what}"),
            Effect::Explode { r: rad, .. } => assert!(*rad <= l::EFFECT_RADIUS && r.cooldown >= l::CD_EXPLODE, "{what}"),
            Effect::Spawn { count, r: rad, .. } => assert!((1..=l::SPAWN_COUNT).contains(count) && *rad <= l::EFFECT_RADIUS && r.cooldown >= l::CD_SPAWN, "{what}"),
            Effect::Drop { count, .. } => assert!((1..=l::DROP_COUNT).contains(count), "{what}"),
            Effect::Teach { .. } => assert!(r.cooldown >= l::CD_TEACH, "{what}"),
            Effect::Weather { .. } => assert!(r.cooldown >= l::CD_WEATHER, "{what}"),
            Effect::Emit { r: rad, .. } => assert!(*rad <= 16, "{what}"),
            Effect::ModProp { v, dur, .. } => assert!(*v <= 100 && (*dur > 0 || *v <= 25), "{what}"),
            _ => {}
        }
    }
}
#[test]
fn t05_fuzzed_definitions_never_break_the_engine() {
    let base = registry(vec![stone(), bdef("loam", &[(Prop::Solid, 100)]), bdef("ash", &[(Prop::Solid, 100)])], vec![sdef("wolf", &[(Prop::Alive, 40)])], vec![idef("stick", &[])]);
    let seeds = [
        r#"[(key: "fz", name: "Fuzz", tags: ["soil","grass"], props: {Solid: 100, Hard: 10, Spread: 30, Flammable: 60, Fuel: 20, Growth: 15}, forms: [(Withered, "loam"), (Burnt, "ash")], rules: [(on: Touched(by: (kinds: 14)), when: [(c: Light(cmp: Le, v: 6))], do: [Damage(who: Other, amount: 2, kind: Pierce)], chance: 2500, cooldown: 20), (on: RandomTick, when: [(c: Near(what: (id: "fz"), r: 4, cmp: Lt, n: 5))], do: [Spread(to: Me, into: (kinds: 1, need: [(Fertile, Ge, 20)]), dirs: 0, count: 1)], chance: 2000, cooldown: 20, budget: (cap: 6, regen: 2)), (on: Signal("alarm"), do: [Emit(signal: "alarm", r: 8), SetBlock(at: Here, to: Form(Withered))], chance: 3000), (on: Every(ticks: 40), do: [Explode(r: 3, power: 40), Spawn(what: Species("wolf"), count: 2, r: 3, inherit: false)]), (on: Hit(by: ()), do: [SetFlag(at: Ring(r: 4, sel: (kinds: 1), max: 16), flag: Burning, on: true), Drop(item: "stick", count: 3), Weather(kind: Storm, dur: 600)], chance: 500)])]"#,
        r#"[(key: "fy", name: "Other", props: {Fluid: 20, Heat: 90, Glow: 80, Conductive: 90, Brittle: 60}, rules: [(on: NeighborChanged, when: [(c: Adjacent(what: (kinds: 1, need: [(Wet, Ge, 50)]), dirs: 0))], do: [SetBlock(at: Here, to: Form(Frozen)), Fx(fx: "steam", sound: "")]), (on: Signal("beta"), do: [Emit(signal: "gamma", r: 4)]), (on: Signal("gamma"), do: [Emit(signal: "beta", r: 4), Count(key: (scope: World, id: "c_x"), delta: 3)]), (on: Counter(key: (scope: Region, id: "c_x"), cmp: Ge, v: 3), do: [Teach(whom: (kinds: 2), r: 8, rule: "named"), ModProp(who: Other, prop: Speed, op: Add, v: 90, dur: 0)])])]"#,
    ];
    let mut rng = Rng::from_seed(5);
    let (mut parsed, mut accepted, mut cycles) = (0u32, 0u32, 0u32);
    let numbers = ["0", "1", "7", "20", "255", "9999", "65535", "-1", "100000", "4294967295"];
    let words = ["Burning", "Here", "Me", "Other", "RandomTick", "Used", "Storm", "Ge", "\"fz\"", "\"alarm\"", "\"beta\"", "\"gamma\"", "()", "[]", "Signal(\"gamma\")", "Emit(signal: \"alarm\", r: 99)", "Ring(r: 200, sel: (), max: 200)", "Offset(100, -100, 100)", "Every(ticks: 1)"];
    for i in 0..100_000u32 {
        let mut s: Vec<u8> = seeds[(i % 2) as usize].as_bytes().to_vec();
        for _ in 0..1 + rng.below(4) {
            let at = rng.below(s.len() as u32) as usize;
            match rng.below(6) {
                0 => s[at] = rng.below(256) as u8,
                1 => { s.remove(at); }
                2 => { let j = at + rng.below(12) as usize; s.drain(at..j.min(s.len())); }
                // replace the number or word under the cursor
                3 | 4 => {
                    let digit = |b: u8| b.is_ascii_digit();
                    if let Some(a) = (at..s.len()).find(|k| digit(s[*k])) { let b = (a..s.len()).find(|k| !digit(s[*k])).unwrap_or(s.len()); s.splice(a..b, numbers[rng.below(numbers.len() as u32) as usize].bytes()); }
                }
                _ => {
                    let alpha = |b: u8| b.is_ascii_alphabetic();
                    if let Some(a) = (at..s.len()).find(|k| alpha(s[*k])) { let b = (a..s.len()).find(|k| !alpha(s[*k])).unwrap_or(s.len()); s.splice(a..b, words[rng.below(words.len() as u32) as usize].bytes()); }
                }
            }
        }
        let Ok(text) = String::from_utf8(s) else { continue };
        let Ok(defs) = ws_content::parse_list::<BlockDef>(&text) else { continue };
        parsed += 1;
        for d in defs.into_iter().take(4) {
            let mut c = Creation::Block(d);
            if validate::creation(&mut c, &base).is_err() { continue; }
            let Creation::Block(d) = &c else { unreachable!() };
            accepted += 1;
            assert!(d.props.0.iter().all(|v| *v <= 100) && d.props.0[63] == 0 && d.rules.len() <= l::RULES_PER_DEF);
            for r in &d.rules { check_rule_limits(r, &format!("{r:?}")); }
            // every accepted definition must compile and run without a signal loop
            if accepted % 16 == 0 {
                let mut reg = base.clone();
                reg.insert(c.clone(), true);
                reg.rebuild(&[]);
                let ix = RuleIndex::compile(std::sync::Arc::new(reg), &[], &People::default());
                assert!(!live_signal_cycle(&ix), "cycle survived: {:?}", ix.rejected);
                cycles += ix.rules.iter().filter(|r| r.dead).count() as u32;
                if accepted % 1024 == 0 {
                    let mut w = TestWorld::new((*ix.reg).clone());
                    w.columns(0, 0, 0, 0);
                    let b = ix.reg.block_id(d.key);
                    w.fill(bp(8, 8, 8), bp(12, 12, 12), Cell::new(b));
                    w.load_all();
                    for t in 0..60 { if t % 7 == 0 { fire_ev!(w, Ev::area(Trig::Signal(sym("alarm")), bp(10, 10, 10), 4)); fire_ev!(w, Ev::cell(Trig::Hit, bp(10, 10, 10))); } w.step(); assert!(w.engine.stats.evals <= l::RULE_EVALS_PER_TICK); }
                }
            }
        }
    }
    assert!(parsed > 5000 && accepted > 2000 && cycles > 0, "fuzz did not reach the engine: parsed {parsed}, accepted {accepted}, cycles {cycles}");
    println!("fuzz: 100 000 mutations, {parsed} parsed, {accepted} accepted, {cycles} looping signal rules dropped, no panic");
}

fn night_hunters() -> Law {
    let see_player = |cond: Cond, goal: GoalKind| LawRule { host: Sel::key(sym("wolf")), rule: Rule::new(Trigger::Sees { what: Sel::kind(Kinds::PLAYER) }, &[cond], &[Effect::Goal { who: Who::Me, goal, toward: Who::Other, dur: 200 }]) };
    law(22, "night_hunters", vec![see_player(Cond::Light { cmp: Cmp::Gt, v: 7 }, GoalKind::Flee), see_player(Cond::Light { cmp: Cmp::Le, v: 7 }, GoalKind::Attack)],
        vec![PropMod { sel: Sel::key(sym("wolf")), prop: Prop::Nocturnal, op: Math::Set, v: 90 }, PropMod { sel: Sel::key(sym("wolf")), prop: Prop::Stealth, op: Math::Add, v: 30 }])
}
#[test]
fn t06_reverting_a_law_restores_index_and_properties() {
    let reg = registry(vec![stone()], vec![sdef("wolf", &[(Prop::Alive, 40), (Prop::Nocturnal, 20), (Prop::Stealth, 10), (Prop::Senses, 60)]), sdef("deer", &[(Prop::Alive, 30)])], vec![]);
    let mut w = floor_world(reg, 1);
    w.load_all();
    let before = w.engine.ix.content_hash();
    w.rebuild(None, vec![night_hunters()]);
    let wolf = w.reg.species_ix[&sym("wolf")] as usize;
    assert_eq!((w.reg.eff_species[wolf].get(Prop::Nocturnal), w.reg.eff_species[wolf].get(Prop::Stealth)), (90, 40));
    assert_ne!(w.engine.ix.content_hash(), before);
    assert_eq!(w.engine.ix.rules_of(w.engine.ix.slot_ent(Kinds::CREATURE, wolf as u16), 18).len(), 2);
    // the law works while it is active: a wolf that sees the player in daylight flees
    let (wolf_id, player) = (w.add_ent(Kinds::CREATURE, "wolf", Vec3::new(5.5, 10.0, 5.5)), w.add_ent(Kinds::PLAYER, "", Vec3::new(8.5, 10.0, 5.5)));
    fire_ev!(w, Ev::on(Trig::Sees, Subject::Ent(wolf_id), bp(5, 10, 5)).by(Subject::Ent(player)));
    w.step();
    assert_eq!(w.e(wolf_id).unwrap().goal, (GoalKind::Flee, player, 200));
    let mut reverted = night_hunters();
    reverted.status = LawStatus::Reverted;
    w.rebuild(None, vec![reverted]);
    assert_eq!(w.engine.ix.content_hash(), before);
    assert_eq!((w.reg.eff_species[wolf].get(Prop::Nocturnal), w.reg.eff_species[wolf].get(Prop::Stealth)), (20, 10));
    assert!(w.engine.ix.rules_of(w.engine.ix.slot_ent(Kinds::CREATURE, wolf as u16), 18).is_empty());
}

#[test]
fn t07_a_law_reaches_blocks_invented_after_it() {
    let reg = registry(vec![stone(), bdef("log", &[(Prop::Solid, 100), (Prop::Flammable, 60)]), bdef("wet_log", &[(Prop::Solid, 100), (Prop::Flammable, 10)])], vec![], vec![]);
    let wary = law(23, "wary_woods", vec![LawRule { host: Sel::kind(Kinds::BLOCK).needs(Prop::Flammable, Cmp::Ge, 30), rule: Rule::new(Trigger::Hit { by: Sel::default() }, &[], &[Effect::Count { key: key("c_shudders"), delta: 1 }]) }], vec![]);
    let mut w = floor_world(reg, 1);
    w.load_all();
    w.rebuild(None, vec![wary.clone()]);
    let ix = w.engine.ix.clone();
    let law_rule = ix.rules.iter().position(|r| r.from_law).unwrap() as u32;
    assert_eq!(ix.rules_of(w.id("log").0 as u32, 6), &[law_rule]);
    assert!(ix.rules_of(w.id("wet_log").0 as u32, 6).is_empty() && ix.rules_of(w.id("stone").0 as u32, 6).is_empty());
    // the player invents a block; the law itself is not touched
    let mut reg = (*w.reg).clone();
    assert!(reg.insert(Creation::Block(bdef("tinderwood", &[(Prop::Solid, 100), (Prop::Flammable, 50)])), true));
    w.rebuild(Some(reg), vec![wary]);
    let ix = w.engine.ix.clone();
    let rows = ix.rules_of(w.id("tinderwood").0 as u32, 6);
    assert!(rows.len() == 1 && ix.rules[rows[0] as usize].from_law && ix.rules[rows[0] as usize].law == LawId(23));
    let at = bp(5, 10, 5);
    let b = w.id("tinderwood");
    w.put(at, Cell::new(b));
    fire_ev!(w, Ev::cell(Trig::Hit, at));
    w.run(2);
    assert_eq!(counter(&w, "c_shudders"), 1);
}

#[test]
fn t08_gloop_splits_three_times() {
    let split = Rule::new(Trigger::Hurt, &[Cond::Prop { who: Who::Me, prop: Prop::Size, cmp: Cmp::Ge, v: 30 }], &[Effect::ModProp { who: Who::Me, prop: Prop::Size, op: Math::Sub, v: 15, dur: 0 }, Effect::Spawn { what: SpawnRef::Same, count: 1, r: 2, inherit: true }]).cooldown(200).budget(4, 1);
    let reg = registry(vec![stone()], vec![species(sdef("gloop", &[(Prop::Size, 60), (Prop::Bouncy, 70), (Prop::Alive, 30)]), vec![split])], vec![]);
    let mut w = floor_world(reg, 1);
    w.load_all();
    let first = w.add_ent(Kinds::CREATURE, "gloop", Vec3::new(16.5, 10.0, 16.5));
    w.e_mut(first).unwrap().hp = 30;
    let mut least = 100;
    for round in 0..6 {
        w.hurt(first, 1, DamageKind::Blunt, EntityId::NONE);
        // long enough for the rule's small budget to recover between hits
        for _ in 0..16_000 { w.step(); least = least.min(w.ents.iter().map(|e| e.props.get(Prop::Size)).min().unwrap()); }
        let mut sizes: Vec<u8> = w.ents.iter().map(|e| e.props.get(Prop::Size)).collect();
        sizes.sort();
        match round { 0 => assert_eq!(sizes, [45, 45]), 1 => assert_eq!(sizes, [30, 30, 45]), _ => assert_eq!(sizes, [15, 15, 30, 45], "round {round}") }
    }
    assert_eq!(least, 15);
    let mut generations: Vec<u8> = w.ents.iter().filter(|e| e.id != first).map(|e| e.props.get(Prop::Size)).collect();
    generations.sort();
    assert_eq!(generations, [15, 30, 45], "exactly three generations");
}

/// 256 laws with 8 rules each: every kind of trigger, condition and effect that runs without a player.
pub(crate) fn load_laws(blocks: &[Sym], names: &[Sym]) -> Vec<Law> {
    use Prop::*;
    let mut laws = Vec::new();
    for i in 0..256u32 {
        let c = CounterKey { scope: if i % 3 == 0 { Scope::Region } else { Scope::World }, id: sym(&format!("c_law{}", i % 32)) };
        let block_host = match i % 4 { 0 => Sel::kind(Kinds::BLOCK).needs(Flammable, Cmp::Ge, 10 + (i % 50) as u8), 1 => Sel::kind(Kinds::BLOCK).needs(Alive, Cmp::Ge, 20), 2 => Sel::key(blocks[(i / 4) as usize % blocks.len()]), _ => Sel::kind(Kinds::BLOCK).needs(Solid, Cmp::Ge, 50).needs(Fertile, Cmp::Ge, 20) };
        let beast = match i % 3 { 0 => Sel::kind(Kinds::CREATURE).needs(Speed, Cmp::Ge, 30 + (i % 40) as u8), 1 => Sel::key(names[i as usize % names.len()]), _ => Sel::kind(Kinds::LIVING).needs(Aggressive, Cmp::Ge, (i % 60) as u8) };
        let near = Cond::Near { what: Sel::key(names[(i as usize + 1) % names.len()]), r: 6, cmp: Cmp::Ge, n: 1 };
        let rules = vec![
            LawRule { host: block_host.clone(), rule: Rule::new(Trigger::RandomTick, &[Cond::Light { cmp: Cmp::Ge, v: 4 }, Cond::Counter { key: c, cmp: Cmp::Lt, v: 1_000_000_000 }], &[Effect::SetLevel { at: Where::Here, delta: 1 }, Effect::Count { key: c, delta: 1 }]).chance_pct(20.0).cooldown(20) },
            LawRule { host: block_host.clone(), rule: Rule::new(Trigger::NeighborChanged, &[Cond::Adjacent { what: Sel::kind(Kinds::BLOCK).needs(Wet, Cmp::Ge, 50), dirs: 0 }], &[Effect::SetFlag { at: Where::Here, flag: Flag::Wet, on: true }]) },
            LawRule { host: block_host.clone(), rule: Rule::new(Trigger::Touched { by: Sel::kind(Kinds::LIVING) }, &[Cond::Phase(Phase::Day)], &[Effect::Damage { who: Who::Other, amount: 1, kind: DamageKind::Pierce }, Effect::Fx { fx: sym("leaves"), sound: Sym::NONE }]).chance_pct(30.0).cooldown(10) },
            LawRule { host: block_host, rule: Rule::new(Trigger::DayPhase(Phase::Dusk), &[Cond::Height { cmp: Cmp::Ge, y: 60 }], &[Effect::SetFlag { at: Where::Here, flag: Flag::Hexed, on: i % 2 == 0 }]).chance_pct(10.0) },
            LawRule { host: beast.clone(), rule: Rule::new(Trigger::Every { ticks: 20 + (i % 7) as u16 * 20 }, &[near.clone(), Cond::Health { who: Who::Me, cmp: Cmp::Ge, pct: 30 }], &[Effect::Goal { who: Who::Me, goal: GoalKind::Follow, toward: Who::Target, dur: 100 }, Effect::ModProp { who: Who::Me, prop: Speed, op: Math::Add, v: 5, dur: 40 }]) },
            LawRule { host: beast.clone(), rule: Rule::new(Trigger::RandomTick, &[Cond::Prop { who: Who::Me, prop: Hunger, cmp: Cmp::Ge, v: 20 }], &[Effect::Emit { signal: sym(&format!("call{}", i % 16)), r: 8 }, Effect::SetBlock { at: Where::Below, to: BlockRef::Form(Form::Withered) }]).chance_pct(50.0) },
            LawRule { host: beast.clone(), rule: Rule::new(Trigger::Signal(sym(&format!("call{}", (i + 3) % 16))), &[Cond::Is { who: Who::Other, sel: Sel::kind(Kinds::CREATURE) }], &[Effect::Push { who: Who::Me, dir: PushDir::Toward, force: 10 }, Effect::Count { key: c, delta: 1 }]) },
            LawRule { host: beast, rule: Rule::new(Trigger::Hurt, &[Cond::Flag { who: Who::Me, flag: Flag::Burning }], &[Effect::Heal { who: Who::Me, amount: 1 }]) },
        ];
        laws.push(law(i + 1, &format!("law{i}"), rules, vec![]));
    }
    laws
}
fn load_world() -> TestWorld {
    use Prop::*;
    let blocks = vec![stone(),
        bdef("soil", &[(Solid, 100), (Hard, 10), (Opaque, 100), (Fertile, 40)]),
        with_forms(bdef("turf", &[(Solid, 100), (Hard, 10), (Opaque, 100), (Alive, 40), (Spread, 30), (Sunfed, 40), (Flammable, 15), (Fertile, 30)]), &[(Form::Withered, "soil")]),
        bdef("moss", &[(Alive, 20), (Growth, 10), (Flammable, 40)]),
        bdef("reed", &[(Alive, 30), (Thirsty, 20), (Flammable, 50), (Growth, 30)]),
        bdef("log", &[(Solid, 100), (Hard, 30), (Flammable, 60), (Fuel, 60)]),
        bdef("wire", &[(Solid, 100), (Conductive, 80)]),
        with_forms(bdef("water", &[(Fluid, 100), (Wet, 100)]), &[])];
    let names = ["woolback", "fenhen", "longear", "branchdeer", "tusker", "wolf", "cragcat", "bogmaw", "gloamer", "burrowjaw", "lanternmoth", "stonehusk"];
    let creatures: Vec<SpeciesDef> = names.iter().enumerate().map(|(i, n)| species(sdef(n, &[(Alive, 30 + i as u8 * 3), (Speed, 30 + i as u8 * 4), (Senses, 40), (Social, (i as u8 * 9) % 100), (Aggressive, (i as u8 * 17) % 100), (Hunger, 40)]),
        vec![Rule::new(Trigger::Hurt, &[], &[Effect::Emit { signal: sym("herd"), r: 8 }]), Rule::new(Trigger::Signal(sym("herd")), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Other, dur: 100 }])])).collect();
    let mut w = TestWorld::new(registry(blocks, creatures, vec![]));
    w.columns(0, 0, 8, 8);
    let id = |w: &TestWorld, s: &str| Cell::new(w.id(s));
    w.fill(bp(0, 0, 0), bp(287, 60, 287), id(&w, "stone"));
    w.fill(bp(0, 61, 0), bp(287, 63, 287), id(&w, "soil"));
    w.fill(bp(0, 64, 0), bp(287, 64, 287), id(&w, "turf"));
    let mut rng = Rng::from_seed(9);
    // something that ticks in every one of the 648 sections, plus scattered life on the surface
    for sx in 0..9 { for sz in 0..9 { for sy in 0..8 { for k in 0..40 {
        let p = bp(sx * 32 + rng.below(32) as i32, sy * 32 + rng.below(32) as i32, sz * 32 + rng.below(32) as i32);
        if sy == 2 && p.y != 65 { continue; }
        let what = ["moss", "reed", "log", "wire"][k % 4];
        if sy != 2 || k % 4 < 2 { w.raw(p, id(&w, what)); }
    } } } }
    for i in 0..600 { let (x, z) = (rng.below(280) as f32 + 4.0, rng.below(280) as f32 + 4.0); let id = w.add_ent(Kinds::CREATURE, names[i % 12], Vec3::new(x, 65.0, z)); let e = w.e_mut(id).unwrap(); e.hp = 60_000; e.hp_max = 60_000; }
    w.add_ent(Kinds::PLAYER, "", Vec3::new(144.5, 65.0, 144.5));
    w.load_all();
    let laws = load_laws(&["turf", "moss", "reed", "log"].map(sym), &names.map(sym));
    w.rebuild(None, laws);
    w
}
#[test]
fn t09_rule_phase_stays_under_two_milliseconds_at_full_load() {
    let ticks = 1500usize;
    let mut best = vec![f64::MAX; ticks];
    let (mut evals_max, mut fired, mut hash) = (0, 0u64, 0);
    for run in 0..3 {
        let mut w = load_world();
        assert_eq!(w.engine.ix.law_rules, 2048);
        let ids: Vec<EntityId> = w.ents.iter().map(|e| e.id).collect();
        let mut rng = Rng::from_seed(3);
        w.run(40); // sections scanned, wheels warm
        for t in 0..ticks {
            // what the rest of the simulation would raise: touches, hits and hurt creatures
            for _ in 0..60 { let p = bp(rng.below(288) as i32, 64 + rng.below(2) as i32, rng.below(288) as i32); fire_ev!(w, Ev::cell(Trig::Touched, p).by(Subject::Ent(ids[rng.below(600) as usize]))); }
            for _ in 0..20 { let id = ids[rng.below(600) as usize]; fire_ev!(w, Ev::on(Trig::Hurt, Subject::Ent(id), BlockPos::default())); }
            if t == 300 { w.emit(BlockPos::default(), EntityId::NONE, EventKind::DayPhase(Phase::Dusk)); }
            if t % 50 == 0 { let p = bp(rng.below(288) as i32, 65, rng.below(288) as i32); let c = Cell::new(w.id("log")); w.put(p, c); }
            w.tick += 1;
            let mut e = std::mem::take(&mut w.engine);
            for ev in std::mem::take(&mut w.events) { e.observe(&ev); }
            for ev in std::mem::take(&mut w.fired) { e.push(ev); }
            let t0 = Instant::now();
            e.step_rules(&mut w);
            best[t] = best[t].min(t0.elapsed().as_secs_f64() * 1000.0);
            e.step_fluids(&mut w); e.step_fire(&mut w); e.step_natives(&mut w); e.step_growth(&mut w);
            w.engine = e;
            let s = w.engine.stats;
            assert!(s.evals <= l::RULE_EVALS_PER_TICK, "{} evaluations in one tick", s.evals);
            assert!(s.sections == 648 && s.ticking == 648, "{} of {} sections ticking", s.ticking, s.sections);
            evals_max = evals_max.max(s.evals); fired += s.fired as u64;
        }
        if run == 0 { hash = w.hash(); } else { assert_eq!(hash, w.hash(), "load run is deterministic"); }
        assert_eq!(w.creature_count(), 600);
    }
    let mut sorted = best.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let (p50, p99, max) = (sorted[ticks / 2], sorted[ticks * 99 / 100], sorted[ticks - 1]);
    println!("load: 648 ticking sections, 600 creatures, 256 laws / 2048 rules: rule phase p50 {p50:.3} ms, p99 {p99:.3} ms, max {max:.3} ms; at most {evals_max} evaluations per tick, {} rules fired per tick on average", fired / (3 * ticks as u64));
    assert!(fired > 3 * ticks as u64 * 5, "the load should fire rules");
    assert!(p99 < 2.0, "rule phase p99 {p99:.3} ms");
}

#[test]
fn t10_emit_chain_stops_at_depth_four_one_tick_per_level() {
    let step = |n: u32| Rule::new(Trigger::Signal(sym(&format!("s{n}"))), &[], &[Effect::Emit { signal: sym(&format!("s{}", n + 1)), r: 8 }, Effect::Count { key: key(&format!("c_depth{n}")), delta: 1 }]);
    let mut rules = vec![Rule::new(Trigger::Used, &[], &[Effect::Emit { signal: sym("s1"), r: 8 }])];
    rules.extend((1..=6).map(step));
    let reg = registry(vec![stone()], vec![species(sdef("echo", &[(Prop::Alive, 20)]), rules)], vec![]);
    let mut w = floor_world(reg, 1);
    w.load_all();
    let a = w.add_ent(Kinds::CREATURE, "echo", Vec3::new(10.5, 10.0, 10.5));
    w.add_ent(Kinds::CREATURE, "echo", Vec3::new(12.5, 10.0, 10.5));
    fire_ev!(w, Ev::on(Trig::Used, Subject::Ent(a), bp(10, 10, 10)));
    let depth = |w: &TestWorld| (1..=6).map(|n| counter(w, &format!("c_depth{n}"))).collect::<Vec<_>>();
    w.step(); assert_eq!(depth(&w), [0, 0, 0, 0, 0, 0]);
    w.step(); assert_eq!(depth(&w), [1, 0, 0, 0, 0, 0]);
    w.step(); assert_eq!(depth(&w), [1, 1, 0, 0, 0, 0]);
    w.step(); assert_eq!(depth(&w), [1, 1, 1, 0, 0, 0]);
    w.step(); assert_eq!(depth(&w), [1, 1, 1, 1, 0, 0]);
    w.run(20);
    assert_eq!(depth(&w), [1, 1, 1, 1, 0, 0], "the fifth level never runs");
}

// ---------------------------------------------------------------- natives

fn nature() -> Registry {
    use Prop::*;
    registry(vec![
        stone(),
        with_forms(bdef("water", &[(Fluid, 100), (Wet, 100), (Freezable, 40)]), &[(Form::Frozen, "ice")]),
        with_forms(bdef("ice", &[(Solid, 100), (Hard, 20), (Meltable, 60)]), &[(Form::Melted, "water")]),
        bdef("frost", &[(Solid, 100), (Cold, 80)]),
        bdef("ember", &[(Solid, 100), (Heat, 90)]),
        bdef("sand", &[(Solid, 100), (Hard, 8), (Loose, 80), (Mass, 50)]),
        bdef("gravel", &[(Solid, 100), (Hard, 8), (Loose, 40), (Mass, 50)]),
        bdef("cork", &[(Solid, 100), (Hard, 8), (Loose, 40), (Buoyant, 80)]),
        bdef("glass", &[(Solid, 100), (Hard, 10), (Brittle, 80)]),
        with_forms(bdef("log", &[(Solid, 100), (Hard, 30), (Flammable, 100), (Fuel, 20)]), &[(Form::Burnt, "ash")]),
        bdef("ash", &[(Solid, 100), (Hard, 4)]),
        bdef("wire", &[(Solid, 100), (Conductive, 50)]),
        bdef("cell", &[(Solid, 100), (Charged, 80)]),
        bdef("pod", &[(Solid, 100), (Hard, 5), (Explosive, 60), (Flammable, 100)]),
        bdef("soft", &[(Solid, 100), (Hard, 20)]),
        bdef("soil", &[(Solid, 100), (Hard, 10), (Opaque, 100), (Fertile, 100)]),
        with_forms(bdef("crop", &[(Growth, 100), (Alive, 20)]), &[(Form::Grown, "ripe")]),
        bdef("ripe", &[(Alive, 20), (Edible, 30)]),
        with_forms(bdef("sapling", &[(Growth, 100), (Alive, 20)]), &[]),
        bdef("trunk", &[(Solid, 100), (Hard, 30)]),
        bdef("leaf", &[(Solid, 60), (Hard, 3)]),
        with_forms(bdef("fern", &[(Alive, 20), (Sunfed, 60)]), &[(Form::Withered, "air")]),
        with_forms(bdef("reed", &[(Alive, 20), (Thirsty, 100)]), &[(Form::Withered, "husk")]),
        bdef("husk", &[]),
        bdef("fruit", &[(Decay, 100)]),
        with_forms(bdef("sponge", &[(Solid, 100), (Porous, 100)]), &[(Form::Soaked, "wet_sponge")]),
        bdef("wet_sponge", &[(Solid, 100), (Wet, 60)]),
        bdef("acid", &[(Solid, 100), (Corrosive, 50)]),
        bdef("grass", &[(Alive, 10), (Hard, 1)]),
    ], vec![sdef("deer", &[(Prop::Alive, 40)])], vec![])
}
fn cell(w: &TestWorld, name: &str) -> Cell { Cell::new(w.id(name)) }
fn source(w: &TestWorld) -> Cell { Cell::new(w.id("water")) }
fn is(w: &TestWorld, p: BlockPos, name: &str) -> bool { w.cell(p).block() == w.id(name) }

#[test]
fn water_spreads_seven_cells_settles_and_drains() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let at = bp(16, 10, 16);
    let s = source(&w);
    w.put(at, s);
    w.run(200);
    // Fluid 100 reaches 8 cells: a diamond of Manhattan radius 8, one step deeper per cell
    assert_eq!(count_of(&w, "water"), 1 + 2 * 8 * 9);
    assert_eq!(w.cell(bp(19, 10, 16)).level(), 3);
    assert_eq!(w.cell(bp(24, 10, 16)).level(), 8);
    assert!(w.cell(bp(25, 10, 16)).is_air());
    assert_eq!(w.engine.stats.water_active, 0, "settled water costs nothing");
    w.put(at, Cell::AIR);
    w.run(400);
    assert_eq!(count_of(&w, "water"), 0, "flow without a source drains away");
}
#[test]
fn water_falls_fills_and_makes_sources() {
    let mut w = floor_world(nature(), 1);
    // a pit 1 x 1 x 3 under the source's neighbour
    w.fill(bp(17, 7, 16), bp(17, 9, 16), Cell::AIR);
    w.load_all();
    let s = source(&w);
    w.put(bp(16, 10, 16), s);
    w.run(100);
    assert!(is(&w, bp(17, 7, 16), "water") && is(&w, bp(17, 9, 16), "water"));
    // two sources with a gap between them over solid ground: the gap becomes a source
    w.put(bp(5, 10, 5), s); w.put(bp(7, 10, 5), s);
    w.run(60);
    assert!(is(&w, bp(6, 10, 5), "water") && w.cell(bp(6, 10, 5)).level() == 0);
    // soft plants are washed away and drop their loot
    let g = cell(&w, "grass");
    w.put(bp(5, 10, 8), g);
    w.run(100);
    assert!(is(&w, bp(5, 10, 8), "water") && w.loot.contains(&w.id("grass")));
}
#[test]
fn loose_blocks_fall_slide_float_and_break_glass() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let (sand, gravel, cork, glass) = (cell(&w, "sand"), cell(&w, "gravel"), cell(&w, "cork"), cell(&w, "glass"));
    // a floating stack of gravel lands as a stack
    for y in 20..24 { w.put(bp(4, y, 4), gravel); }
    w.run(120);
    for y in 10..14 { assert!(is(&w, bp(4, y, 4), "gravel"), "gravel at y {y}"); }
    assert!(w.cell(bp(4, 14, 4)).is_air());
    // sand (Loose 80) does not stay on a one-wide pillar
    for y in 10..16 { w.put(bp(12, y, 12), sand); }
    w.run(200);
    assert_eq!(count_of(&w, "sand"), 6);
    assert!(w.cell(bp(12, 13, 12)).is_air(), "the pillar should have slumped");
    // glass under a long fall shatters, and the falling block hurts what it lands on
    let deer = w.add_ent(Kinds::CREATURE, "deer", Vec3::new(20.5, 10.0, 20.5));
    w.put(bp(24, 10, 24), glass);
    w.put(bp(24, 30, 24), gravel); w.put(bp(20, 30, 20), gravel);
    w.run(120);
    assert!(is(&w, bp(24, 10, 24), "gravel") && count_of(&w, "glass") == 0);
    assert_eq!(w.e(deer).unwrap().hp, 30);
    // cork floats up through a well, sand sinks through one (water to y 12, walls to y 13)
    let s = source(&w);
    for x in [4, 12] {
        w.fill(bp(x - 1, 10, 25), bp(x + 1, 13, 27), cell(&w, "stone"));
        w.put(bp(x, 13, 26), Cell::AIR);
        for y in 10..13 { w.put(bp(x, y, 26), s); }
    }
    w.put(bp(4, 10, 26), cork);
    w.put(bp(12, 18, 26), sand);
    w.run(200);
    assert!(is(&w, bp(4, 12, 26), "cork") && is(&w, bp(4, 10, 26), "water"), "cork should sit at the surface");
    assert!(is(&w, bp(12, 10, 26), "sand") && is(&w, bp(12, 13, 26), "water"), "sand should sit at the bottom, the water above it");
}
#[test]
fn heat_melts_and_ignites_cold_freezes_and_wet_protects() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let c = |w: &TestWorld, n: &str| cell(w, n);
    w.put(bp(4, 10, 4), c(&w, "ember")); w.put(bp(5, 10, 4), c(&w, "ice"));
    w.put(bp(10, 10, 4), c(&w, "frost")); let s = source(&w); w.put(bp(10, 11, 4), s);
    w.put(bp(16, 10, 4), c(&w, "ember")); w.put(bp(16, 11, 4), c(&w, "log"));
    // a log that is wet never catches
    w.put(bp(22, 10, 4), c(&w, "ember")); w.put(bp(22, 11, 4), c(&w, "log")); w.put(bp(22, 12, 4), c(&w, "wet_sponge"));
    w.put(bp(26, 10, 4), c(&w, "ember")); w.put(bp(26, 11, 4), c(&w, "log").set_flag(Flag::Wet, true));
    w.run(30_000);
    assert!(is(&w, bp(5, 10, 4), "water"), "ice beside an ember melts");
    assert!(is(&w, bp(10, 11, 4), "ice"), "still water on frost freezes");
    assert!(is(&w, bp(16, 11, 4), "ash"), "a log on an ember burns to ash");
    assert!(is(&w, bp(22, 11, 4), "log"), "a log under something wet is put out before it burns down");
    assert!(is(&w, bp(26, 11, 4), "ash"), "a damp log is dried by the ember first and burns after");
    assert!(w.engine.stats.burning == 0);
}
#[test]
fn fire_spreads_along_logs_burns_out_and_wet_stops_it() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let log = cell(&w, "log");
    for x in 4..24 { w.put(bp(x, 10, 4), log); w.put(bp(x, 10, 12), log); }
    w.put(bp(14, 11, 12), cell(&w, "wet_sponge")); // something wet resting on the second row's middle
    w.run(2);
    let mut e = std::mem::take(&mut w.engine);
    assert!(e.ignite(&mut w, bp(4, 10, 4), EntityId::NONE) && e.ignite(&mut w, bp(4, 10, 12), EntityId::NONE));
    assert!(!e.ignite(&mut w, bp(4, 9, 4), EntityId::NONE), "stone does not burn");
    w.engine = e;
    w.run(6000);
    assert_eq!(w.engine.stats.burning, 0, "every fire ends");
    assert!((4..24).all(|x| is(&w, bp(x, 10, 4), "ash")), "the dry row burns end to end");
    assert!(is(&w, bp(4, 10, 12), "ash") && is(&w, bp(14, 10, 12), "log") && is(&w, bp(23, 10, 12), "log"), "the wet middle stops the second fire");
    // fire can be switched off in the world options: what burns still burns down, nothing new catches
    for x in 4..24 { w.put(bp(x, 10, 20), log); }
    w.toggles.fire_spreads = false;
    let mut e = std::mem::take(&mut w.engine);
    e.ignite(&mut w, bp(4, 10, 20), EntityId::NONE);
    w.engine = e;
    w.run(2000);
    assert!(is(&w, bp(4, 10, 20), "ash") && is(&w, bp(5, 10, 20), "log"));
    // rain puts out what the sky can see
    w.toggles.fire_spreads = true;
    w.weather = WeatherKind::Rain;
    let mut e = std::mem::take(&mut w.engine);
    e.ignite(&mut w, bp(12, 10, 20), EntityId::NONE);
    w.engine = e;
    w.run(2000);
    assert!(count_of(&w, "log") >= 15 && w.engine.stats.burning == 0, "rain keeps the fire small: {} logs left", count_of(&w, "log"));
}
#[test]
fn charge_runs_ten_cells_down_a_wire_and_fades() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let wire = cell(&w, "wire");
    for x in 5..25 { w.put(bp(x, 10, 4), wire); }
    let cell_block = cell(&w, "cell");
    w.put(bp(4, 10, 4), cell_block);
    w.run(40);
    // Conductive 50 carries a charge 50 / 5 = 10 cells from its source
    for x in 5..15 { assert!(w.cell(bp(x, 10, 4)).has(Flag::Charged), "wire {x} should be charged"); }
    for x in 15..25 { assert!(!w.cell(bp(x, 10, 4)).has(Flag::Charged), "wire {x} is out of reach"); }
    w.run(200);
    assert!(w.cell(bp(14, 10, 4)).has(Flag::Charged), "a fed wire stays charged");
    w.put(bp(4, 10, 4), Cell::AIR);
    w.run(200);
    assert!((5..25).all(|x| w.cell(bp(x, 10, 4)).flags() == 0 && w.cell(bp(x, 10, 4)).level() == 0), "without its source the wire goes dead");
    // a one-off charge (lightning, a storm hammer) runs down the wire as a pulse and is gone
    let c = w.cell(bp(5, 10, 4));
    w.put(bp(5, 10, 4), c.set_flag(Flag::Charged, true).set_level(10));
    w.run(5);
    assert!(w.cell(bp(8, 10, 4)).has(Flag::Charged));
    w.run(100);
    assert!((5..25).all(|x| w.cell(bp(x, 10, 4)).flags() == 0));
    // an explosive that becomes charged goes off: a wired pod is a mine
    w.put(bp(9, 10, 4), cell(&w, "pod").set_flag(Flag::Charged, true));
    w.run(2);
    assert_eq!(w.engine.stats.explosions, 1);
}
#[test]
fn explosions_break_by_hardness_hurt_and_chain() {
    let mut w = floor_world(nature(), 1);
    let soft = w.id("soft");
    w.fill(bp(8, 10, 8), bp(24, 20, 24), Cell::new(soft));
    w.load_all();
    let pod = cell(&w, "pod");
    w.put(bp(16, 18, 16), pod);
    w.put(bp(19, 18, 16), pod); // inside the first blast: goes off one tick later
    let deer = w.add_ent(Kinds::CREATURE, "deer", Vec3::new(16.5, 21.0, 16.5));
    let mut e = std::mem::take(&mut w.engine);
    assert!(e.ignite(&mut w, bp(16, 18, 16), EntityId::NONE));
    w.engine = e;
    w.step();
    assert_eq!(w.engine.stats.explosions, 1);
    w.step();
    assert_eq!(w.engine.stats.explosions, 2, "the second pod is set off by the first");
    // r = 60 / 12 = 5, power 60: Hard 20 breaks where 60 x (5 - d) / 5 > 20, that is within 3.3 cells
    assert!(w.cell(bp(16, 18, 13)).is_air() && is(&w, bp(16, 18, 12), "soft"));
    assert!(is(&w, bp(16, 9, 16), "stone"), "hard stone below survives");
    assert!(w.e(deer).is_none_or(|d| d.hp < 40), "the deer above is hurt");
    assert!(w.events.iter().chain(&[]).count() < 4096);
    // an explosion asked for by an op is budgeted like the native one
    let mut e = std::mem::take(&mut w.engine);
    e.explode_at(bp(10, 12, 10), 3, 80, EntityId::NONE);
    w.engine = e;
    w.run(2);
    assert_eq!(w.engine.stats.explosions, 3);
    assert!(w.cell(bp(10, 12, 11)).is_air());
}
#[test]
fn crops_grow_saplings_become_trees_and_sections_catch_up() {
    let mut reg = nature();
    reg.trees.push(TreeDef { key: sym("oak"), name: "Oak".into(), trunk: sym("trunk"), leaf: sym("leaf"), sapling: sym("sapling"), h_min: 5, h_max: 7, crown: 2, ..Default::default() });
    reg.tree_ix.insert(sym("oak"), 0);
    let mut w = floor_world(reg, 1);
    let soil = w.id("soil");
    w.fill(bp(0, 9, 0), bp(31, 9, 31), Cell::new(soil));
    w.load_all();
    let (crop, sapling) = (cell(&w, "crop"), cell(&w, "sapling"));
    for x in 2..8 { w.put(bp(x, 10, 2), crop); }
    w.put(bp(16, 10, 16), sapling);
    w.put(bp(24, 10, 24), sapling); w.put(bp(24, 12, 24), cell(&w, "stone")); // no room to grow
    w.run(20);
    assert!((2..8).all(|x| is(&w, bp(x, 10, 2), "crop")));
    // 15 stages at one visit per 2048 ticks on average
    w.run(120_000);
    assert!((2..8).all(|x| is(&w, bp(x, 10, 2), "ripe")), "crops ripen");
    assert!((0..5).all(|y| is(&w, bp(16, 10 + y, 16), "trunk")) && count_of(&w, "leaf") > 8, "the sapling is a tree");
    assert!(is(&w, bp(24, 10, 24), "sapling") && w.cell(bp(24, 10, 24)).level() == 15, "a blocked sapling waits");
    // a section that was away for a day gets its growth at once
    let mut w = floor_world(nature(), 1);
    let soil = w.id("soil");
    w.fill(bp(0, 9, 0), bp(31, 9, 31), Cell::new(soil));
    let crop = cell(&w, "crop");
    w.fill(bp(0, 10, 0), bp(31, 10, 31), crop);
    let mut e = std::mem::take(&mut w.engine);
    for y in 0..8 { e.section_loaded(&w, SectionPos::new(0, y, 0), 24_000); }
    w.engine = e;
    w.run(12);
    // 24 000 ticks x 16 / 32768 = 11.7 visits at Growth 100: nearly every crop is ripe or close
    let total: u32 = (0..32).flat_map(|x| (0..32).map(move |z| (x, z))).map(|(x, z)| { let c = w.cell(bp(x, 10, z)); if c.block() == crop.block() { c.level() as u32 } else { 15 } }).sum();
    assert!(total > 1024 * 10 && total < 1024 * 15, "average stage {}", total as f32 / 1024.0);
}
#[test]
fn plants_wither_rot_soak_and_dissolve() {
    let mut w = floor_world(nature(), 1);
    w.load_all();
    let c = |w: &TestWorld, n: &str| cell(w, n);
    w.put(bp(4, 10, 4), c(&w, "fern"));
    w.put(bp(8, 10, 4), c(&w, "reed")); // dry
    w.put(bp(16, 10, 4), c(&w, "reed")); let s = source(&w); w.fill(bp(18, 10, 3), bp(20, 10, 5), c(&w, "stone")); w.put(bp(19, 10, 4), s);
    w.put(bp(4, 10, 12), c(&w, "fruit"));
    w.put(bp(10, 10, 12), c(&w, "sponge")); w.put(bp(10, 11, 12), c(&w, "wet_sponge"));
    w.put(bp(16, 10, 12), c(&w, "acid")); w.put(bp(16, 11, 12), c(&w, "soft")); w.put(bp(17, 10, 12), c(&w, "stone"));
    w.run(40_000);
    assert!(is(&w, bp(4, 10, 4), "fern"), "a fern in the sun lives");
    assert!(is(&w, bp(8, 10, 4), "husk"), "a reed with no water withers");
    assert!(is(&w, bp(16, 10, 4), "reed") && count_of(&w, "water") == 1, "a reed within 4 cells of water lives");
    assert!(w.cell(bp(4, 10, 12)).is_air(), "fruit rots away");
    assert!(is(&w, bp(10, 10, 12), "wet_sponge"), "a sponge beside something wet soaks");
    assert!(w.cell(bp(16, 11, 12)).is_air() && is(&w, bp(17, 10, 12), "stone") && is(&w, bp(16, 9, 12), "stone"), "acid eats what is softer than it is strong");
    // under a roof the fern dies
    w.dark_below = 64;
    w.run(20_000);
    assert!(w.cell(bp(4, 10, 4)).is_air(), "a fern in the dark withers");
    // growth can be switched off
    let crop = c(&w, "crop");
    w.put(bp(26, 10, 26), crop);
    w.toggles.plants_grow = false;
    w.run(20_000);
    assert_eq!(w.cell(bp(26, 10, 26)), crop);
}

// ---------------------------------------------------------------- rules

fn rule_world(blocks: Vec<BlockDef>, creatures: Vec<SpeciesDef>, items: Vec<ItemDef>) -> TestWorld {
    let mut all = vec![stone(), bdef("loam", &[(Prop::Solid, 100), (Prop::Hard, 10), (Prop::Fertile, 40)]), bdef("glasstone", &[(Prop::Solid, 100)])];
    all.extend(blocks);
    let mut w = floor_world(registry(all, creatures, items), 1);
    w.load_all();
    w
}
#[test]
fn block_rules_touch_neighbour_flags_and_levels() {
    use Prop::*;
    let bramble = with_rules(bdef("bramble", &[(Solid, 20), (Sharp, 40)]), vec![Rule::new(Trigger::Touched { by: Sel::kind(Kinds::LIVING) }, &[], &[Effect::Damage { who: Who::Other, amount: 2, kind: DamageKind::Pierce }, Effect::Fx { fx: sym("leaves"), sound: Sym::NONE }]).cooldown(10)]);
    let ember = with_forms(with_rules(bdef("emberflow", &[(Solid, 100), (Heat, 10)]), vec![Rule::new(Trigger::NeighborChanged, &[Cond::Adjacent { what: Sel::kind(Kinds::BLOCK).needs(Wet, Cmp::Ge, 50), dirs: 0 }], &[Effect::SetBlock { at: Where::Here, to: BlockRef::Form(Form::Frozen) }, Effect::Fx { fx: sym("steam"), sound: Sym::NONE }])]), &[(Form::Frozen, "glasstone")]);
    let lamp = with_rules(bdef("lamp", &[(Solid, 100), (Flammable, 50), (Fuel, 100)]), vec![
        Rule::new(Trigger::FlagSet(Flag::Burning), &[], &[Effect::Count { key: key("c_lit"), delta: 1 }]),
        Rule::new(Trigger::FlagCleared(Flag::Burning), &[], &[Effect::Count { key: key("c_out"), delta: 1 }]),
        Rule::new(Trigger::Placed, &[], &[Effect::Count { key: key("c_placed"), delta: 1 }]),
        Rule::new(Trigger::Broken { by: Sel::kind(Kinds::PLAYER) }, &[], &[Effect::Count { key: key("c_broken"), delta: 1 }, Effect::Drop { item: sym("loam"), count: 2 }]),
        Rule::new(Trigger::LevelMax, &[], &[Effect::Count { key: key("c_full"), delta: 1 }]),
    ]);
    let mut w = rule_world(vec![bramble, ember, lamp, bdef("pool", &[(Solid, 100), (Wet, 80)])], vec![sdef("deer", &[(Alive, 40)])], vec![]);
    let deer = w.add_ent(Kinds::CREATURE, "deer", Vec3::new(5.5, 10.0, 5.5));
    let player = w.add_ent(Kinds::PLAYER, "", Vec3::new(9.5, 10.0, 9.5));
    let at = bp(5, 10, 5);
    w.put(at, cell(&w, "bramble"));
    // a creature standing in the bramble touches it every 4 ticks; the rule has a 10 tick cooldown per visitor
    w.run(40);
    let pricks = (40 - w.e(deer).unwrap().hp) / 2;
    assert!((3..=4).contains(&pricks), "{pricks} pricks in 40 ticks");
    assert_eq!(w.fx.iter().filter(|f| f.1 == sym("leaves")).count(), pricks as usize);
    w.e_mut(deer).unwrap().pos = Vec3::new(7.5, 10.0, 5.5);
    w.run(40);
    assert_eq!((40 - w.e(deer).unwrap().hp) / 2, pricks, "out of the bramble nothing pricks");
    // a burning body burns out by itself
    w.e_mut(deer).unwrap().flags = Flag::Burning as u8;
    w.run(2000);
    assert_eq!(w.e(deer).unwrap().flags, 0);
    // emberflow meets water
    w.put(bp(12, 10, 12), cell(&w, "emberflow"));
    w.run(3);
    assert!(is(&w, bp(12, 10, 12), "emberflow"));
    w.put(bp(13, 10, 12), cell(&w, "pool"));
    w.run(3);
    assert!(is(&w, bp(12, 10, 12), "glasstone"));
    // flag, placed, level and broken triggers
    let lamp = bp(20, 10, 20);
    w.put(lamp, cell(&w, "lamp"));
    fire_ev!(w, Ev::cell(Trig::Placed, lamp).by(Subject::Ent(player))); // raised by whoever places a block by hand
    w.run(2);
    assert_eq!(counter(&w, "c_placed"), 1);
    let mut e = std::mem::take(&mut w.engine);
    e.ignite(&mut w, lamp, player);
    w.engine = e;
    w.run(2);
    assert_eq!((counter(&w, "c_lit"), counter(&w, "c_out")), (1, 0));
    assert_eq!(w.cell(lamp).level(), 15, "Fuel 100 burns for 15 steps");
    let lit = w.cell(lamp);
    w.put(lamp, lit.set_flag(Flag::Burning, false).set_level(3));
    w.run(2);
    assert_eq!(counter(&w, "c_out"), 1);
    let c = w.cell(lamp);
    w.put(lamp, c.set_level(15));
    w.run(2);
    assert_eq!(counter(&w, "c_full"), 1);
    w.put(lamp, Cell::AIR);
    fire_ev!(w, Ev::cell(Trig::Broken, lamp).by(Subject::Ent(player)).slot(w.id("lamp").0 as u32));
    fire_ev!(w, Ev::cell(Trig::Broken, lamp).by(Subject::Ent(deer)).slot(w.id("lamp").0 as u32));
    w.run(2);
    assert_eq!(counter(&w, "c_broken"), 1, "only the player matches the selector");
    assert_eq!(w.drops, [(Thing::block(sym("loam")), 2)]);
}
#[test]
fn creature_item_and_spell_rules() {
    use Prop::*;
    let woolback = species(sdef("woolback", &[(Alive, 40), (Fearful, 70), (Smart, 60)]), vec![
        Rule::new(Trigger::Hurt, &[], &[Effect::Emit { signal: sym("herd_panic"), r: 8 }]),
        Rule::new(Trigger::Signal(sym("herd_panic")), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Other, dur: 100 }]),
        Rule::new(Trigger::Died { by: Sel::default() }, &[], &[Effect::Drop { item: sym("wool"), count: 2 }]),
        Rule::new(Trigger::Born, &[], &[Effect::Count { key: key("c_born"), delta: 1 }]),
    ]);
    let wolf = species(sdef("wolf", &[(Alive, 40), (Aggressive, 60), (Smart, 50)]), vec![
        Rule::new(Trigger::Sees { what: Sel::kind(Kinds::CREATURE).needs(Fearful, Cmp::Ge, 20) }, &[Cond::Health { who: Who::Me, cmp: Cmp::Ge, pct: 30 }, Cond::Near { what: Sel::key(sym("wolf")), r: 8, cmp: Cmp::Ge, n: 1 }], &[Effect::Goal { who: Who::Me, goal: GoalKind::Attack, toward: Who::Other, dur: 200 }]),
        Rule::new(Trigger::Killed { what: Sel::key(sym("woolback")) }, &[], &[Effect::Heal { who: Who::Me, amount: 5 }, Effect::Count { key: key("c_kills"), delta: 1 }]),
        Rule::new(Trigger::DayPhase(Phase::Dawn), &[], &[Effect::Fx { fx: sym("fade"), sound: Sym::NONE }, Effect::Consume]),
    ]);
    let glowmote = species(sdef("glowmote", &[(Alive, 5)]), vec![]);
    let mut howl = Rule::new(Trigger::Hears { min_r: 10 }, &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Guard, toward: Who::Me, dur: 50 }]);
    howl.id = sym("howl_back");
    let teacher = species(sdef("elder", &[(Alive, 40), (Smart, 80)]), vec![howl, Rule::new(Trigger::Used, &[], &[Effect::Teach { whom: Sel::key(sym("wolf")), r: 8, rule: sym("howl_back") }])]);
    let striker = ItemDef { rules: vec![Rule::new(Trigger::Used, &[Cond::Prop { who: Who::Target, prop: Flammable, cmp: Cmp::Ge, v: 1 }], &[Effect::SetFlag { at: Where::Target, flag: Flag::Burning, on: true }, Effect::Fx { fx: sym("spark"), sound: Sym::NONE }]).cooldown(10)], ..idef("striker", &[]) };
    let flask = ItemDef { rules: vec![Rule::new(Trigger::Used, &[], &[Effect::SetFlag { at: Where::Target, flag: Flag::Wet, on: true }, Effect::SetFlag { at: Where::Target, flag: Flag::Burning, on: false }, Effect::Consume])], ..idef("flask", &[(Wet, 80)]) };
    let hammer = ItemDef { rules: vec![Rule::new(Trigger::Strikes { what: Sel::default() }, &[Cond::Weather(WeatherKind::Storm)], &[Effect::SetFlag { at: Where::Other, flag: Flag::Charged, on: true }, Effect::Push { who: Who::Other, dir: PushDir::Away, force: 60 }]).cooldown(40)], ..idef("storm_hammer", &[(Strength, 40), (Conductive, 80)]) };
    let mut w = rule_world(vec![bdef("log", &[(Solid, 100), (Flammable, 60), (Fuel, 100)])], vec![woolback, wolf, glowmote, teacher], vec![striker, flask, hammer, idef("wool", &[])]);
    let pos = |x: f32| Vec3::new(x, 10.0, 8.5);
    let (a, b, far) = (w.add_ent(Kinds::CREATURE, "woolback", pos(4.5)), w.add_ent(Kinds::CREATURE, "woolback", pos(8.5)), w.add_ent(Kinds::CREATURE, "woolback", pos(28.5)));
    let (wolf1, wolf2) = (w.add_ent(Kinds::CREATURE, "wolf", pos(12.5)), w.add_ent(Kinds::CREATURE, "wolf", pos(14.5)));
    // a lone wolf only watches; with another wolf within 8 it attacks
    w.e_mut(wolf2).unwrap().pos = pos(30.5);
    fire_ev!(w, Ev::on(Trig::Sees, Subject::Ent(wolf1), bp(12, 10, 8)).by(Subject::Ent(b)));
    w.step();
    assert_eq!(w.e(wolf1).unwrap().goal.0, GoalKind::Idle);
    w.e_mut(wolf2).unwrap().pos = pos(14.5);
    fire_ev!(w, Ev::on(Trig::Sees, Subject::Ent(wolf1), bp(12, 10, 8)).by(Subject::Ent(b)));
    fire_ev!(w, Ev::on(Trig::Sees, Subject::Ent(wolf2), bp(14, 10, 8)).by(Subject::Ent(wolf1))); // a wolf is not prey
    w.step();
    assert_eq!(w.e(wolf1).unwrap().goal, (GoalKind::Attack, b, 200));
    assert_eq!(w.e(wolf2).unwrap().goal.0, GoalKind::Idle);
    // hurt -> herd panic reaches the neighbour next tick, not the far one, not the hurt one
    w.hurt(a, 5, DamageKind::Pierce, wolf1);
    w.step(); w.step();
    assert_eq!(w.e(b).unwrap().goal, (GoalKind::Flee, a, 100));
    assert_eq!((w.e(a).unwrap().goal.0, w.e(far).unwrap().goal.0), (GoalKind::Idle, GoalKind::Idle));
    // death: drops on the dead one, a meal for the killer; both exactly once
    w.e_mut(wolf1).unwrap().hp = 20;
    w.hurt(a, 100, DamageKind::Pierce, wolf1);
    w.run(3);
    assert_eq!(w.drops, [(Thing::item(sym("wool")), 2)]);
    assert_eq!((counter(&w, "c_kills"), w.e(wolf1).unwrap().hp), (1, 25));
    // birth
    w.spawn(sym("woolback"), pos(20.5), EntityId::NONE);
    w.run(2);
    assert_eq!(counter(&w, "c_born"), 1);
    // items in hand: a striker lights what it is aimed at, a flask puts it out and is used up
    let player = w.add_ent(Kinds::PLAYER, "", pos(18.5));
    let log = bp(20, 10, 12);
    w.put(log, cell(&w, "log"));
    let held = |w: &TestWorld, k: &str| Subject::Held { holder: player, item: w.reg.item_ix[&sym(k)] };
    w.e_mut(player).unwrap().holding = Thing::item(sym("striker"));
    fire_ev!(w, Ev::on(Trig::Used, held(&w, "striker"), log).aim(Subject::Cell(bp(20, 9, 12))));
    w.run(2);
    assert!(w.fx.iter().all(|f| f.1 != sym("spark")), "stone is not flammable: the condition fails");
    w.run(10);
    fire_ev!(w, Ev::on(Trig::Used, held(&w, "striker"), log).aim(Subject::Cell(log)));
    w.run(2);
    assert!(w.cell(log).has(Flag::Burning));
    w.e_mut(player).unwrap().holding = Thing::item(sym("flask"));
    fire_ev!(w, Ev::on(Trig::Used, held(&w, "flask"), log).aim(Subject::Cell(log)));
    w.run(2);
    assert!(w.cell(log).has(Flag::Wet) && !w.cell(log).has(Flag::Burning));
    assert_eq!(w.e(player).unwrap().holding, Thing::default(), "the flask was consumed");
    // a weapon rule that needs a storm
    fire_ev!(w, Ev::on(Trig::Strikes, held(&w, "storm_hammer"), bp(18, 10, 8)).by(Subject::Ent(b)));
    w.run(2);
    assert_eq!(w.e(b).unwrap().flags, 0);
    w.weather = WeatherKind::Storm;
    fire_ev!(w, Ev::on(Trig::Strikes, held(&w, "storm_hammer"), bp(18, 10, 8)).by(Subject::Ent(b)));
    w.run(2);
    assert!(w.e(b).unwrap().flags & Flag::Charged as u8 != 0 && w.e(b).unwrap().vel.x < -10.0, "charged and pushed away from the player");
    // teaching: the elder's named rule runs on a wolf that learned it (Smart 50 = two slots)
    let elder = w.add_ent(Kinds::CREATURE, "elder", pos(13.5));
    fire_ev!(w, Ev::on(Trig::Used, Subject::Ent(elder), bp(13, 10, 8)));
    w.run(2);
    assert_eq!(w.engine.sv.learned.get(&wolf1.0), Some(&vec![sym("howl_back")]));
    fire_ev!(w, Ev::on(Trig::Hears(12), Subject::Ent(wolf1), bp(12, 10, 8)));
    fire_ev!(w, Ev::on(Trig::Hears(4), Subject::Ent(wolf2), bp(14, 10, 8)));
    w.run(2);
    assert_eq!((w.e(wolf1).unwrap().goal.0, w.e(wolf2).unwrap().goal.0), (GoalKind::Guard, GoalKind::Idle));
    // a day phase reaches every creature that listens: wolves fade at dawn
    w.emit(BlockPos::default(), EntityId::NONE, EventKind::DayPhase(Phase::Dawn));
    w.run(2);
    assert_eq!(w.species_count(w.reg.species_ix[&sym("wolf")]), 0);
    assert!(w.fx.iter().filter(|f| f.1 == sym("fade")).count() == 2);
}
#[test]
fn timed_changes_expire_and_teleport_lands_safely() {
    use Prop::*;
    let lift = Rule::new(Trigger::Used, &[], &[Effect::ModProp { who: Who::Target, prop: Levity, op: Math::Set, v: 80, dur: 200 }, Effect::ModProp { who: Who::Target, prop: Speed, op: Math::Add, v: 20, dur: 100 }]);
    let blink = Rule::new(Trigger::Hurt, &[], &[Effect::Teleport { who: Who::Me, r: 12 }, Effect::Transform { who: Who::Other, into: sym("toad") }]);
    let mut w = rule_world(vec![], vec![species(sdef("mage", &[(Alive, 40)]), vec![lift.clone()]), species(sdef("imp", &[(Alive, 40), (Speed, 50)]), vec![blink]), sdef("toad", &[(Alive, 5), (Speed, 10)])], vec![]);
    let (mage, imp) = (w.add_ent(Kinds::CREATURE, "mage", Vec3::new(8.5, 10.0, 8.5)), w.add_ent(Kinds::CREATURE, "imp", Vec3::new(10.5, 10.0, 8.5)));
    fire_ev!(w, Ev::on(Trig::Used, Subject::Ent(mage), bp(8, 10, 8)).aim(Subject::Ent(imp)));
    w.run(2);
    let p = |w: &TestWorld| { let e = w.e(imp).unwrap(); (e.props.get(Levity), e.props.get(Speed)) };
    assert_eq!(p(&w), (80, 70));
    w.run(100);
    assert_eq!(p(&w), (80, 50), "the shorter change ended");
    w.run(100);
    assert_eq!(p(&w), (0, 50), "both ended");
    // ad-hoc rules (a spell cast) run at once and scale with power
    let mut e = std::mem::take(&mut w.engine);
    e.run_now(&mut w, std::slice::from_ref(&lift), &Ev::on(Trig::Used, Subject::Ent(mage), bp(8, 10, 8)).aim(Subject::Ent(imp)), 50, 77);
    w.engine = e;
    assert_eq!(p(&w), (80, 60), "Add scales with power, Set does not");
    // hurt: the imp is somewhere else, standing on stone, and its attacker is a toad
    let before = w.e(imp).unwrap().pos;
    w.hurt(imp, 1, DamageKind::Blunt, mage);
    w.run(2);
    let after = w.e(imp).unwrap().pos;
    assert!(after != before && after.y == 10.0 && (after - before).length() < 18.0);
    assert_eq!(w.e(mage).unwrap().key, sym("toad"));
}
#[test]
fn budgets_cooldowns_first_writer_and_scope() {
    use Prop::*;
    // the bell turns the cell above into loam: cost 1 per use, bucket of 3 refilling 6 per minute
    let bell = with_rules(bdef("bell", &[(Solid, 100)]), vec![Rule::new(Trigger::Used, &[], &[Effect::SetBlock { at: Where::Above, to: BlockRef::Id(sym("loam")) }, Effect::Count { key: key("c_rings"), delta: 1 }]).budget(3, 6)]);
    let left = with_rules(bdef("left", &[(Solid, 100)]), vec![Rule::new(Trigger::Used, &[], &[Effect::SetBlock { at: Where::Offset(1, 0, 0), to: BlockRef::Id(sym("loam")) }, Effect::SetFlag { at: Where::Offset(1, 0, 0), flag: Flag::Hexed, on: true }])]);
    let right = with_rules(bdef("right", &[(Solid, 100)]), vec![Rule::new(Trigger::Used, &[], &[Effect::SetBlock { at: Where::Offset(-1, 0, 0), to: BlockRef::Id(sym("glasstone")) }])]);
    let mut w = rule_world(vec![bell, left, right, bdef("marker", &[(Solid, 100), (Flammable, 40)])], vec![], vec![]);
    let at = bp(8, 10, 8);
    w.put(at, cell(&w, "bell"));
    for _ in 0..10 { fire_ev!(w, Ev::cell(Trig::Used, at)); w.step(); w.put(at.up(), Cell::AIR); }
    w.step();
    assert_eq!(counter(&w, "c_rings"), 10, "free effects always run");
    let made = w.engine.stats.denied_rule;
    assert_eq!(made, 7, "three uses were paid for, seven refused");
    assert!(w.fx.iter().filter(|f| f.1 == sym("fizzle")).count() == 7);
    let uid = w.engine.ix.rules.iter().find(|r| r.owner == sym("bell")).unwrap().uid;
    assert_eq!(w.engine.bucket(uid).unwrap().fatigue, 1, "the bucket ran dry once");
    // one fatigue step halves the refill: 6 per minute becomes one token per 400 ticks
    w.run(420);
    fire_ev!(w, Ev::cell(Trig::Used, at)); fire_ev!(w, Ev::cell(Trig::Used, at));
    w.run(2);
    assert_eq!(w.engine.stats.denied_rule, 8);
    assert!(is(&w, at.up(), "loam"));
    // two rules write the same cell in one tick: the first in (section, cell, order) wins all of it
    w.put(bp(20, 10, 20), cell(&w, "left")); w.put(bp(22, 10, 20), cell(&w, "right"));
    fire_ev!(w, Ev::cell(Trig::Used, bp(22, 10, 20))); fire_ev!(w, Ev::cell(Trig::Used, bp(20, 10, 20)));
    w.run(2);
    assert!(is(&w, bp(21, 10, 20), "glasstone") && w.cell(bp(21, 10, 20)).flags() == 0, "the earlier firing owns the cell");
    // a law scoped to a sphere runs inside it only, and strength scales its chance
    let ring = law(3, "ringed", vec![LawRule { host: Sel::key(sym("marker")), rule: Rule::new(Trigger::Hit { by: Sel::default() }, &[], &[Effect::Count { key: key("c_marks"), delta: 1 }]) }], vec![PropMod { sel: Sel::key(sym("marker")), prop: Flammable, op: Math::Add, v: 40 }]);
    let mut scoped = Law { scope: LawScope::Sphere { center: bp(4, 10, 4), r: 3 }, ..ring.clone() };
    w.rebuild(None, vec![scoped.clone()]);
    assert_eq!(w.reg.bprops(w.id("marker")).get(Flammable), 40, "a scoped law does not change world-wide properties");
    w.put(bp(4, 10, 4), cell(&w, "marker")); w.put(bp(12, 10, 4), cell(&w, "marker"));
    fire_ev!(w, Ev::cell(Trig::Hit, bp(4, 10, 4))); fire_ev!(w, Ev::cell(Trig::Hit, bp(12, 10, 4)));
    w.run(2);
    assert_eq!(counter(&w, "c_marks"), 1);
    scoped.scope = LawScope::World; scoped.strength = 25;
    w.rebuild(None, vec![scoped]);
    assert_eq!(w.reg.bprops(w.id("marker")).get(Flammable), 50, "Add 40 at strength 25 is +10");
    for _ in 0..400 { fire_ev!(w, Ev::cell(Trig::Hit, bp(4, 10, 4))); w.step(); }
    let hits = counter(&w, "c_marks") - 1;
    assert!((60..140).contains(&hits), "a quarter of 400 hits, got {hits}");
}
#[test]
fn counters_weather_sweeps_and_every() {
    use Prop::*;
    let reed = with_rules(bdef("reedgrass", &[(Alive, 30)]), vec![Rule::new(Trigger::DayPhase(Phase::Dusk), &[], &[Effect::Spawn { what: SpawnRef::Species(sym("glowmote")), count: 1, r: 3, inherit: false }]).budget(8, 1)]);
    let skyglass = with_rules(bdef("skyglass", &[(Solid, 100), (Conductive, 90), (Brittle, 60)]), vec![
        Rule::new(Trigger::Weather(WeatherKind::Storm), &[Cond::Height { cmp: Cmp::Ge, y: 20 }], &[Effect::SetFlag { at: Where::Here, flag: Flag::Charged, on: true }]),
        Rule::new(Trigger::Counter { key: key("c_storms"), cmp: Cmp::Ge, v: 2 }, &[], &[Effect::Weather { kind: WeatherKind::Clear, dur: 600 }, Effect::Record { kind: sym("skyfall") }, Effect::Say { line: sym("the_glass_sings") }]),
    ]);
    let clock = with_rules(bdef("clock", &[(Solid, 100)]), vec![Rule::new(Trigger::Every { ticks: 40 }, &[], &[Effect::Count { key: CounterKey { scope: Scope::Me, id: sym("c_ticks") }, delta: 1 }, Effect::Count { key: key("c_storms"), delta: 1 }])]);
    let moth = species(sdef("glowmote", &[(Alive, 5), (Glow, 60)]), vec![Rule::new(Trigger::Every { ticks: 20 }, &[], &[Effect::Feel { at: Where::Ring { r: 8, sel: Sel::kind(Kinds::VILLAGER), max: 4 }, mood: Mood::Joy, delta: 3 }, Effect::Remember { who: Who::Me, fact: sym("is_safe"), about: Who::Me }])]);
    let mut w = rule_world(vec![reed, skyglass, clock], vec![moth, sdef("villager", &[(Alive, 40)])], vec![]);
    for x in 0..6 { w.put(bp(4 + 2 * x, 10, 4), cell(&w, "reedgrass")); }
    w.put(bp(10, 30, 10), cell(&w, "skyglass")); w.put(bp(12, 12, 10), cell(&w, "skyglass"));
    w.emit(BlockPos::default(), EntityId::NONE, EventKind::DayPhase(Phase::Dusk));
    w.run(6);
    // one rule bucket of 8 for all reeds: a single glowmote per dusk
    assert_eq!(w.species_count(w.reg.species_ix[&sym("glowmote")]), 1);
    w.emit(BlockPos::default(), EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Storm));
    w.run(4);
    assert!(w.cell(bp(10, 30, 10)).has(Flag::Charged) && !w.cell(bp(12, 12, 10)).has(Flag::Charged), "only the high rod is struck");
    // a block with an Every rule counts for itself and for the world; the second count crosses a threshold
    w.run(400); // the section's rule lane refills after the spawn and the charge
    let c = bp(20, 10, 20);
    w.put(c, cell(&w, "clock"));
    w.run(85);
    assert_eq!(w.engine.counter(CounterKey { scope: Scope::Me, id: sym("c_ticks") }, c, Subject::Cell(c)), 2);
    w.run(8);
    assert_eq!(w.weather_set, [(WeatherKind::Clear, 600)], "the counter trigger fired once, for one skyglass (cost 50 of a section's 48)");
    assert!(w.said.contains(&sym("the_glass_sings")) && w.events.iter().chain(&[]).count() < 4096);
    // an entity's Every rule: joy for villagers nearby
    let v = w.add_ent(Kinds::VILLAGER, "villager", Vec3::new(5.5, 10.0, 5.5));
    w.run(40);
    assert!(w.feels.iter().any(|f| f.0 == v && f.1 == Mood::Joy && f.2 == 3) && !w.memories.is_empty());
}
#[test]
fn caps_hold_and_state_survives_a_save() {
    use Prop::*;
    let quiet = || Rule::new(Trigger::Hit { by: Sel::default() }, &[Cond::Height { cmp: Cmp::Ge, y: 200 }], &[Effect::Count { key: key("c_never"), delta: 1 }]);
    let noisy = with_rules(bdef("noisy", &[(Solid, 100)]), vec![
        Rule::new(Trigger::Hit { by: Sel::default() }, &[], &[Effect::Count { key: key("c_hits"), delta: 1 }]), quiet(), quiet(),
        Rule::new(Trigger::NeighborChanged, &[], &[Effect::Count { key: key("c_changes"), delta: 1 }]),
    ]);
    let mut w = rule_world(vec![noisy], vec![], vec![]);
    w.fill(bp(0, 10, 0), bp(31, 10, 31), cell(&w, "noisy"));
    let mut e = std::mem::take(&mut w.engine);
    e.compile(w.reg.clone(), &[]);
    e.section_unloading(&w, SectionPos::new(0, 0, 0)); e.section_loaded(&w, SectionPos::new(0, 0, 0), 0);
    w.engine = e;
    // 12 000 triggers in one tick, three rules each: 8192 are kept, triggers get three quarters of the 8000
    // evaluations of a tick and never part of a trigger's rules, the rest wait their turn
    for i in 0..12_000 { fire_ev!(w, Ev::cell(Trig::Hit, bp(i % 32, 10, (i / 32) % 32))); }
    w.step();
    let s = w.engine.stats;
    assert!(s.evals <= l::RULE_EVALS_PER_TICK / 4 * 3 && s.evals > l::RULE_EVALS_PER_TICK / 4 * 3 - 70 && s.evals == 3 * s.events, "{s:?}");
    assert_eq!(s.dropped_events, 12_000 - 2 * l::EVENTS_PER_TICK as u64);
    assert_eq!(counter(&w, "c_hits"), s.events as i32);
    w.run(4);
    assert_eq!(counter(&w, "c_hits"), 2 * l::EVENTS_PER_TICK as i32, "queued triggers are not lost");
    // neighbour changes are the first to be dropped when the queue is full
    for i in 0..5000 { fire_ev!(w, Ev::cell(Trig::Hit, bp(i % 32, 10, (i / 32) % 32))); }
    for i in 0..200 { fire_ev!(w, Ev::cell(Trig::NeighborChanged, bp(i % 32, 10, 0))); }
    let before = w.engine.stats.dropped_events;
    w.step();
    assert_eq!(w.engine.stats.dropped_events - before, 200);
    w.run(3);
    // saved state round-trips and the copy behaves the same from there on
    let bytes = postcard::to_allocvec(&w.engine.sv).unwrap();
    let back: Saved = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back, w.engine.sv);
    assert!(bytes.len() < 4096, "saved rule state is small: {} bytes", bytes.len());
    let mut e = Engine::new();
    e.sv = back;
    e.compile(w.reg.clone(), &[]);
    assert_eq!(e.counter(key("c_hits"), BlockPos::default(), Subject::None), counter(&w, "c_hits"));
    // hostile saved state is clamped
    let mut e = Engine::new();
    e.sv.buckets.insert(1, Bucket { acc: u32::MAX, fatigue: 200, runaway: true, ..Default::default() });
    e.sv.global = u32::MAX;
    e.sanitize();
    assert!(e.sv.buckets[&1].fatigue == 4 && e.sv.global <= 400 && e.sv.runaways == 1);
}
#[test]
fn shipped_content_compiles_and_runs() {
    let c = ws_content::content();
    let reg = c.registry.clone();
    let laws: Vec<Law> = c.laws.iter().enumerate().map(|(i, t)| Law { id: LawId(i as u32 + 1), ..t.law.clone() }).collect();
    let mut w = TestWorld::new(reg);
    w.columns(0, 0, 1, 1);
    // a slab of every shipped block, so that every native and rule gets random ticks
    let n = w.reg.blocks.len() as i32;
    for b in 1..n { let (x, z) = ((b % 12) * 5 + 2, (b / 12) * 5 + 2); if w.reg.blocks[b as usize].key.is_some() && z < 62 { w.fill(bp(x, 40, z), bp(x + 2, 42, z + 2), Cell::new(BlockId(b as u16))); } }
    w.fill(bp(0, 0, 0), bp(63, 39, 63), Cell::new(w.reg.block_id(sym("stone"))));
    w.load_all();
    w.rebuild(None, laws);
    let names: Vec<Sym> = w.reg.species.iter().map(|s| s.key).collect();
    for (i, k) in names.iter().enumerate().take(40) { w.add_ent(Kinds::CREATURE, k.as_str(), Vec3::new(3.5 + (i % 8) as f32 * 7.0, 43.0, 3.5 + (i / 8) as f32 * 7.0)); }
    let ids: Vec<EntityId> = w.ents.iter().map(|e| e.id).collect();
    let mut worst = 0;
    for t in 0..3000u64 {
        if t % 10 == 0 && !ids.is_empty() { let id = ids[(t / 10) as usize % ids.len()]; w.hurt(id, 1, DamageKind::Blunt, EntityId::NONE); fire_ev!(w, Ev::cell(Trig::Touched, bp((t % 60) as i32, 42, ((t / 7) % 60) as i32)).by(Subject::Ent(id))); }
        if t == 500 { w.emit(BlockPos::default(), EntityId::NONE, EventKind::DayPhase(Phase::Dusk)); w.emit(BlockPos::default(), EntityId::NONE, EventKind::WeatherStarted(WeatherKind::Storm)); }
        w.step();
        worst = worst.max(w.engine.stats.evals);
    }
    assert!(worst <= l::RULE_EVALS_PER_TICK);
    println!("content: {} blocks, {} species, {} rules ({} from {} law templates), {} rejected; busiest tick {worst} evaluations", w.reg.blocks.len(), w.reg.species.len(), w.engine.ix.rules.len(), w.engine.ix.law_rules, c.laws.len(), w.engine.ix.rejected.len());
}

// ---------------------------------------------------------------- round two

#[test]
fn a_saved_engine_continues_exactly() {
    // one run straight through, one saved and loaded in the middle of fire, flowing water and falling sand
    let straight = busy_run(21, 3000);
    let mut w = busy_world(21);
    let water = w.id("water");
    let cmds = |w: &mut TestWorld, t: u64| {
        match t {
            50 => { let mut e = std::mem::take(&mut w.engine); e.ignite(w, bp(20, 13, 20), EntityId::NONE); w.engine = e; }
            400 => w.put(bp(8, 11, 50), Cell::new(water)),
            900 => { let mut e = std::mem::take(&mut w.engine); e.ignite(w, bp(30, 14, 30), EntityId::NONE); w.engine = e; }
            _ => {}
        }
        if t % 97 == 0 { let ids: Vec<EntityId> = w.ents.iter().map(|e| e.id).collect(); if let Some(id) = ids.get((t / 97) as usize % ids.len().max(1)) { w.hurt(*id, 1, DamageKind::Blunt, EntityId::NONE); fire_ev!(w, Ev::cell(Trig::Touched, bp(15, 10, 50)).by(Subject::Ent(*id))); } }
    };
    let mut reloads = 0;
    for t in 0..3000 {
        // at awkward moments: fire just lit, water just poured, the pods about to go, and every 500 ticks
        if matches!(t, 51 | 60 | 401 | 405 | 901 | 903) || t % 500 == 250 {
            let q = w.engine.queues();
            if t == 405 { assert!(q.wheels[0].iter().any(|s| !s.is_empty()), "water should be on its wheel when saved"); }
            if t == 60 { assert!(q.wheels[1].iter().any(|s| !s.is_empty()), "fire should be on its wheel when saved"); }
            w.reload_engine();
            reloads += 1;
        }
        cmds(&mut w, t);
        w.step();
    }
    assert_eq!((w.hash(), reloads), (straight.0, 12), "a loaded engine must go on as if it had never been saved");
    // hostile queue data is clamped, never trusted
    let mut q = Queues { rt_cursor: u32::MAX, wheels: vec![vec![vec![(bp(1, 1, 1), 9); 3]; 64], vec![vec![]; 7]], ..Default::default() };
    q.events = vec![Ev::cell(Trig::Hit, bp(0, 0, 0)).slot(u32::MAX - 1).oslot(77_777).thing(12_345); 20_000];
    q.booms = vec![Boom { pos: bp(0, 300, 0), r: 200, power: 255, depth: 9, by: EntityId(7), paid: false, tries: 0 }; 1000];
    let e = Engine::from_saved(Saved::default(), q);
    let mut w = floor_world(nature(), 1);
    w.engine = e;
    w.engine.compile(w.reg.clone(), &[]);
    w.load_all();
    w.run(100);
}

#[test]
fn laws_that_hold_in_one_place_change_the_physics_there() {
    use Prop::*;
    let mut w = floor_world(nature(), 2);
    w.load_all();
    let here = LawScope::Sphere { center: bp(16, 10, 16), r: 10 };
    let local = |id: u32, name: &str, mods: Vec<PropMod>| Law { scope: here, ..law(id, name, vec![], mods) };
    let m = |key: &str, prop: Prop, op: Math, v: u8| PropMod { sel: Sel::key(sym(key)), prop, op, v };
    w.rebuild(None, vec![
        local(1, "wood_will_not_burn", vec![m("log", Flammable, Math::Set, 0), m("log", Fuel, Math::Set, 0)]),
        local(2, "stone_runs_like_sand", vec![m("soft", Loose, Math::Set, 80)]),
        local(3, "glass_is_hot", vec![m("glass", Heat, Math::Set, 90)]),
        local(4, "wire_is_dead", vec![m("wire", Conductive, Math::Set, 0)]),
        local(5, "water_is_thick", vec![m("water", Fluid, Math::Set, 5)]),
        local(6, "ferns_need_no_sun", vec![m("fern", Sunfed, Math::Set, 0)]),
    ]);
    assert_eq!(w.reg.bprops(w.id("log")).get(Flammable), 100, "a local law leaves the registry alone");
    let c = |w: &TestWorld, n: &str| cell(w, n);
    // inside the sphere / outside it (x + 40)
    for dx in [0, 40] {
        for x in 10..16 { w.put(bp(x + dx, 10, 10), c(&w, "log")); }
        w.put(bp(12 + dx, 14, 14), c(&w, "soft"));
        w.put(bp(20 + dx, 10, 14), c(&w, "glass")); w.put(bp(21 + dx, 10, 14), c(&w, "ice"));
        w.put(bp(10 + dx, 10, 20), c(&w, "cell")); for x in 11..15 { w.put(bp(x + dx, 10, 20), c(&w, "wire")); }
        w.put(bp(20 + dx, 10, 22), Cell::new(w.id("water")));
        w.put(bp(12 + dx, 10, 23), c(&w, "fern"));
    }
    w.dark_below = 64;
    let mut e = std::mem::take(&mut w.engine);
    assert!(!e.ignite(&mut w, bp(10, 10, 10), EntityId::NONE), "wood inside the sphere cannot be lit");
    assert!(e.ignite(&mut w, bp(50, 10, 10), EntityId::NONE));
    w.engine = e;
    w.run(100);
    assert!(is(&w, bp(12, 10, 14), "soft") && is(&w, bp(52, 14, 14), "soft"), "stone falls where the law makes it loose, and only there");
    assert!(w.cell(bp(11, 10, 20)).flags() == 0 && w.cell(bp(51, 10, 20)).has(Flag::Charged), "the wire is dead inside the sphere");
    assert!(w.cell(bp(22, 10, 22)).is_air() && is(&w, bp(22, 10, 22).offset(40, 0, 0), "water"), "thick water reaches one cell, ordinary water further");
    w.run(30_000);
    assert!((10..16).all(|x| is(&w, bp(x, 10, 10), "log")) && is(&w, bp(55, 10, 10), "ash"), "fire spreads only outside");
    assert!(is(&w, bp(21, 10, 14), "water") && is(&w, bp(61, 10, 14), "ice"), "glass melts ice only where it is hot");
    assert!(is(&w, bp(12, 10, 23), "fern") && w.cell(bp(52, 10, 23)).is_air(), "in the dark only the fern inside lives");
    // the laws end: the physics goes back
    w.rebuild(None, vec![]);
    w.put(bp(12, 14, 15), c(&w, "soft"));
    w.run(100);
    assert!(is(&w, bp(12, 14, 15), "soft"));
}

#[test]
fn machines_rehop_per_cell_cooldowns_touch_and_broken() {
    use Prop::*;
    let blocks = vec![
        bdef("wire", &[(Solid, 100), (Conductive, 50)]), bdef("cell", &[(Solid, 100), (Charged, 80)]),
        // a seed drill: every drill has its own cooldown
        with_rules(bdef("drill", &[(Solid, 100)]), vec![Rule::new(Trigger::Used, &[], &[Effect::Count { key: key("c_drilled"), delta: 1 }]).cooldown(100)]),
        with_rules(bdef("kick_plate", &[(Solid, 100)]), vec![Rule::new(Trigger::Touched { by: Sel::default() }, &[], &[Effect::Push { who: Who::Other, dir: PushDir::Up, force: 100 }, Effect::Count { key: key("c_kicks"), delta: 1 }]).cooldown(8)]),
        with_rules(bdef("tally_tray", &[(Solid, 100)]), vec![Rule::new(Trigger::Touched { by: Sel::kind(Kinds::ITEM).needs(Value, Cmp::Ge, 10) }, &[], &[Effect::Count { key: key("c_tallied"), delta: 1 }]).cooldown(200)]),
        // marrowstone: what is taken leaves a root, which grows back
        with_forms(with_rules(bdef("marrowstone", &[(Solid, 100), (Hard, 30)]), vec![Rule::new(Trigger::Broken { by: Sel::default() }, &[], &[Effect::SetBlock { at: Where::Here, to: BlockRef::Form(Form::Withered) }])]), &[(Form::Withered, "marrow_root")]),
        with_rules(bdef("marrow_root", &[(Solid, 100), (Hard, 30)]), vec![Rule::new(Trigger::Broken { by: Sel::default() }, &[], &[Effect::Count { key: key("c_ended"), delta: 1 }])]),
        with_rules(bdef("stubborn", &[(Solid, 100)]), vec![Rule::new(Trigger::Broken { by: Sel::default() }, &[], &[Effect::SetBlock { at: Where::Here, to: BlockRef::Me }])]),
    ];
    let bear = species(sdef("bear", &[(Alive, 60)]), vec![
        Rule::new(Trigger::Ate { what: Sel::key(sym("honeycomb")) }, &[], &[Effect::Count { key: key("c_honey"), delta: 1 }]),
        Rule::new(Trigger::Ate { what: Sel::key(sym("trout")) }, &[], &[Effect::Count { key: key("c_fish"), delta: 1 }]),
        Rule::new(Trigger::Hurt, &[], &[Effect::Push { who: Who::Me, dir: PushDir::Toward, force: 50 }]),
        Rule::new(Trigger::Hears { min_r: 6 }, &[], &[Effect::Push { who: Who::Me, dir: PushDir::Away, force: 50 }]),
    ]);
    let mut w = rule_world(blocks, vec![bear, sdef("trout", &[(Alive, 5)])], vec![idef("honeycomb", &[(Edible, 30)]), idef("coin", &[(Value, 40)]), idef("pebble", &[])]);
    let c = |w: &TestWorld, n: &str| cell(w, n);
    // re-hop: a wire joined to a live wire later is charged, and goes dead with it
    w.put(bp(4, 10, 4), c(&w, "cell"));
    for x in 5..8 { w.put(bp(x, 10, 4), c(&w, "wire")); }
    w.run(30);
    for x in 8..12 { w.put(bp(x, 10, 4), c(&w, "wire")); }
    w.put(bp(6, 10, 5), c(&w, "wire")); w.put(bp(6, 10, 6), c(&w, "wire"));
    w.run(30);
    assert!((5..12).all(|x| w.cell(bp(x, 10, 4)).has(Flag::Charged)) && w.cell(bp(6, 10, 6)).has(Flag::Charged), "the joined wires should be live");
    assert_eq!(w.cell(bp(11, 10, 4)).level(), 10 - 6, "range runs down from the source: 50 / 5 = 10 at the first wire");
    w.put(bp(7, 10, 4), Cell::AIR); // a switch: cut the wire
    w.run(60);
    assert!((8..12).all(|x| w.cell(bp(x, 10, 4)).flags() == 0) && w.cell(bp(6, 10, 4)).has(Flag::Charged), "beyond the cut the wire is dead");
    w.put(bp(7, 10, 4), c(&w, "wire"));
    w.run(30);
    assert!(w.cell(bp(11, 10, 4)).has(Flag::Charged), "closing the switch brings it back");
    // a pulse still dies out: nothing re-hops without a feed
    w.put(bp(20, 10, 4), c(&w, "wire").set_flag(Flag::Charged, true).set_level(10));
    for x in 21..26 { w.put(bp(x, 10, 4), c(&w, "wire")); }
    w.run(80);
    assert!((20..26).all(|x| w.cell(bp(x, 10, 4)).flags() == 0));
    // cooldowns of cell rules are per cell
    w.put(bp(4, 10, 12), c(&w, "drill")); w.put(bp(6, 10, 12), c(&w, "drill"));
    for _ in 0..3 { fire_ev!(w, Ev::cell(Trig::Used, bp(4, 10, 12))); fire_ev!(w, Ev::cell(Trig::Used, bp(6, 10, 12))); w.step(); }
    w.step();
    assert_eq!(counter(&w, "c_drilled"), 2, "each drill fires once in its own cooldown");
    // launchers move creatures and things that lie on them; a tray tells coins from pebbles
    w.put(bp(12, 9, 12), c(&w, "kick_plate")); w.put(bp(16, 9, 12), c(&w, "tally_tray"));
    let on = |x: i32| Vec3::new(x as f32 + 0.5, 10.0, 12.5);
    let (b, coin) = (w.add_ent(Kinds::CREATURE, "bear", on(12)), w.add_ent(Kinds::ITEM, "coin", on(12)));
    w.add_ent(Kinds::ITEM, "pebble", on(16));
    w.run(12);
    assert!(w.e(b).unwrap().vel.y >= 100.0 && w.e(coin).unwrap().vel.y >= 100.0 && counter(&w, "c_kicks") >= 2, "the plate kicks the bear and the coin");
    assert_eq!(counter(&w, "c_tallied"), 0, "a pebble is worth nothing");
    w.e_mut(coin).unwrap().pos = on(16);
    w.run(12);
    assert_eq!(counter(&w, "c_tallied"), 1);
    // SetBlock Here in a Broken rule lands after the break: the block that was broken decides what is left
    for (x, name) in [(20, "marrowstone"), (22, "stubborn")] {
        let p = bp(x, 10, 12);
        w.put(p, c(&w, name));
        // as the player code does it: raise Broken for what stands there, then take the block away
        fire_ev!(w, Ev::cell(Trig::Broken, p).slot(w.id(name).0 as u32));
        w.put(p, Cell::AIR);
    }
    w.run(3);
    assert!(is(&w, bp(20, 10, 12), "marrow_root") && is(&w, bp(22, 10, 12), "stubborn"));
    fire_ev!(w, Ev::cell(Trig::Broken, bp(20, 10, 12)).slot(w.id("marrow_root").0 as u32));
    w.put(bp(20, 10, 12), Cell::AIR);
    w.run(3);
    assert!(w.cell(bp(20, 10, 12)).is_air() && counter(&w, "c_ended") == 1, "breaking the root is the end of the matter");
    // Ate names the food even when a feeder hands it over
    let player = w.add_ent(Kinds::PLAYER, "", on(26));
    let honey = w.engine.ix.slot_item(w.reg.item_ix[&sym("honeycomb")]);
    w.e_mut(b).unwrap().pos = on(24);
    fire_ev!(w, Ev::on(Trig::Ate, Subject::Ent(b), bp(24, 10, 12)).by(Subject::Ent(player)).thing(honey));
    let fish = w.add_ent(Kinds::CREATURE, "trout", on(25));
    fire_ev!(w, Ev::on(Trig::Ate, Subject::Ent(b), bp(24, 10, 12)).by(Subject::Ent(fish)));
    w.run(2);
    assert_eq!((counter(&w, "c_honey"), counter(&w, "c_fish")), (1, 1));
    // Push(Me, Toward) goes toward the other one, Away from it
    w.e_mut(b).unwrap().vel = Vec3::ZERO;
    w.hurt(b, 1, DamageKind::Blunt, player);
    w.run(2);
    assert!(w.e(b).unwrap().vel.x > 30.0, "hurt, the bear lunges toward who hurt it: {:?}", w.e(b).unwrap().vel);
    w.e_mut(b).unwrap().vel = Vec3::ZERO;
    fire_ev!(w, Ev::on(Trig::Hears(3), Subject::Ent(b), bp(24, 10, 12)).by(Subject::Ent(player)));
    w.run(2);
    assert_eq!(w.e(b).unwrap().vel, Vec3::ZERO, "a sound 3 m away is nearer than the rule's 6");
    fire_ev!(w, Ev::on(Trig::Hears(9), Subject::Ent(b), bp(24, 10, 12)).by(Subject::Ent(player)));
    w.run(2);
    assert!(w.e(b).unwrap().vel.x < -30.0);
    // the loop check that validation calls
    let ping = |a: &str, b: &str| Rule::new(Trigger::Signal(sym(a)), &[], &[Effect::Emit { signal: sym(b), r: 4 }]);
    let rules = [ping("a", "b"), ping("b", "c"), ping("c", "a"), ping("c", "d"), ping("x", "x"), Rule::new(Trigger::Used, &[], &[Effect::Emit { signal: sym("a"), r: 4 }])];
    assert_eq!(signal_loops(rules.iter()), [0, 1, 2, 4]);
}

#[test]
fn water_runs_to_the_nearest_drop() {
    let mut w = floor_world(nature(), 2);
    // a ditch 3 cells east of where the water is poured, running north-south
    w.fill(bp(23, 8, 0), bp(23, 9, 63), Cell::AIR);
    w.load_all();
    let s = source(&w);
    w.put(bp(20, 10, 20), s);
    w.run(300);
    assert!(is(&w, bp(22, 10, 20), "water") && is(&w, bp(23, 8, 20), "water"), "water reaches the ditch and falls in");
    assert!(w.cell(bp(19, 10, 20)).is_air() && w.cell(bp(20, 10, 19)).is_air() && w.cell(bp(20, 10, 21)).is_air(), "it does not sheet out the other ways");
    assert!(w.cell(bp(24, 10, 20)).is_air(), "and it does not jump the ditch");
    // in the ditch it runs along the bottom both ways, as far as water reaches
    assert!(is(&w, bp(23, 8, 26), "water") && is(&w, bp(23, 8, 14), "water") && w.cell(bp(23, 9, 26)).is_air());
    assert_eq!(w.engine.stats.water_active, 0, "and then it is still");
    // a slope of steps: the water takes every step down in turn
    for k in 0..6 { w.fill(bp(40 + k, 10, 40), bp(40 + k, 20 - k, 42), cell(&w, "stone")); }
    w.put(bp(40, 21, 41), s);
    w.run(400);
    assert!((1..6).all(|k| is(&w, bp(40 + k, 21 - k, 41), "water")), "water steps down the stair");
    assert!(w.cell(bp(40, 21, 40)).is_air() || is(&w, bp(40, 21, 40), "water"));
    // a dammed pool does not drain: sources close over a dug hole
    w.fill(bp(4, 10, 40), bp(10, 11, 46), cell(&w, "stone"));
    w.fill(bp(5, 10, 41), bp(9, 11, 45), s);
    w.run(20);
    w.put(bp(7, 11, 43), Cell::AIR); w.put(bp(7, 10, 43), Cell::AIR);
    w.run(200);
    assert!(w.cell(bp(7, 11, 43)) == s && w.cell(bp(7, 10, 43)) == s, "the pool closes over the hole");
}


#[test]
fn seeing_blocks_watching_blocks_and_people_as_hosts() {
    use Prop::*;
    let watcher = with_rules(bdef("sunflower", &[(Alive, 20)]), vec![Rule::new(Trigger::Sees { what: Sel::kind(Kinds::PLAYER) }, &[], &[Effect::Count { key: key("c_watched"), delta: 1 }]).cooldown(40)]);
    let crop = bdef("crop", &[(Alive, 20)]);
    let raider = species(sdef("raider", &[(Alive, 30)]), vec![Rule::new(Trigger::Sees { what: Sel::tagged(Kinds::BLOCK, sym("crop")) }, &[], &[Effect::Break { at: Where::Other, drop: false }, Effect::Goal { who: Who::Me, goal: GoalKind::Seek, toward: Who::Other, dur: 100 }]).cooldown(100)]);
    let mut blocks = vec![watcher, crop];
    blocks[1].tags = vec![sym("crop")];
    let mut w = rule_world(blocks, vec![raider, sdef("villager", &[(Alive, 50), (Smart, 80)])], vec![]);
    // laws on people: by kind, by key, by tag, by property; the player has none of the villager's wits
    let on_dusk = |host: Sel, name: &str| LawRule { host, rule: Rule::new(Trigger::DayPhase(Phase::Dusk), &[], &[Effect::Count { key: key(name), delta: 1 }]) };
    let sees = LawRule { host: Sel::kind(Kinds::VILLAGER), rule: Rule::new(Trigger::Sees { what: Sel::key(sym("raider")) }, &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Flee, toward: Who::Other, dur: 100 }]) };
    w.engine.people.player = Props::of(&[(Alive, 100)]);
    w.rebuild(None, vec![law(1, "people", vec![on_dusk(Sel::kind(Kinds::VILLAGER), "c_kind"), on_dusk(Sel::key(sym("villager")), "c_key"), on_dusk(Sel::tagged(Kinds::ANY, sym("villager")), "c_tag"),
        on_dusk(Sel::kind(Kinds::LIVING).needs(Smart, Cmp::Ge, 50), "c_smart"), on_dusk(Sel::kind(Kinds::PLAYER), "c_player"), on_dusk(Sel::kind(Kinds::PLAYER).needs(Smart, Cmp::Ge, 50), "c_never"), sees], vec![])]);
    let at = |x: i32| Vec3::new(x as f32 + 0.5, 10.0, 8.5);
    let (v, r, _p) = (w.add_ent(Kinds::VILLAGER, "villager", at(4)), w.add_ent(Kinds::CREATURE, "raider", at(8)), w.add_ent(Kinds::PLAYER, "", at(24)));
    w.emit(BlockPos::default(), EntityId::NONE, EventKind::DayPhase(Phase::Dusk));
    w.run(3);
    assert_eq!(["c_kind", "c_key", "c_tag", "c_smart", "c_player", "c_never"].map(|k| counter(&w, k)), [1, 1, 1, 1, 1, 0]);
    // a villager sees the raider without anyone reporting it
    w.run(20);
    assert_eq!(w.e(v).unwrap().goal, (GoalKind::Flee, r, 100));
    // the raider finds a crop field by looking, and eats into it
    w.fill(bp(6, 10, 4), bp(12, 10, 7), cell(&w, "crop"));
    let field = count_of(&w, "crop");
    w.run(600);
    assert!(count_of(&w, "crop") < field && w.e(r).unwrap().goal.0 == GoalKind::Seek, "the raider should have seen and broken crops: {} of {field} left", count_of(&w, "crop"));
    // a flower that watches notices the player near it, and nobody else
    w.put(bp(26, 10, 8), cell(&w, "sunflower")); w.put(bp(8, 11, 8), cell(&w, "sunflower"));
    w.run(400);
    assert!((2..=10).contains(&counter(&w, "c_watched")), "seen {} times in 400 ticks with a 40 tick cooldown", counter(&w, "c_watched"));
}
