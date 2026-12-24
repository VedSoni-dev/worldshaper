//! Checks from docs/design/fusion.md that apply to the keyless path, run against the shipped content.
use std::sync::OnceLock;
use ws_create::*;
use ws_types::*;

fn reg() -> &'static Registry {
    static R: OnceLock<Registry> = OnceLock::new();
    R.get_or_init(|| { let mut r = ws_content::content().registry.clone(); make::seed_registry(&mut r, lexicon::lexicon()); r })
}
fn name(words: &str) -> String { describe(words, reg()).unwrap().creation.name().to_string() }
fn rules(c: &Creation) -> &[Rule] { make::rules(c) }
fn valid(c: &Creation, r: &Registry) { let mut c2 = c.clone(); validate::creation(&mut c2, r).expect("valid"); assert_eq!(&c2, c, "validation must not need to change {}", c.name()); assert!(rules(c).len() <= limits::RULES_PER_DEF); }
fn has(c: &Creation, f: impl Fn(&Rule) -> bool) -> bool { rules(c).iter().any(f) }
fn t(s: &str) -> Thing { let (k, key) = s.split_once(':').unwrap(); let key = Sym::new(key); match k { "c" => Thing::creature(key), "i" => Thing::item(key), _ => Thing::block(key) } }

#[test]
fn word_data_is_clean_and_big_enough() {
    assert_eq!(data_errors(), Vec::<String>::new());
    let lx = lexicon::lexicon();
    assert!(lx.entries.len() >= 700, "{} lexicon entries", lx.entries.len());
    assert!(make::reactions().0.len() >= 40);
}

#[test]
fn worked_names_of_the_design() {
    for (words, want) in [("a glowing blue mushroom", "Glowshroom"), ("lava wolf", "Lavawolf"), ("a block that floats and sings at night", "Driftsong"), ("sword made of ice that freezes enemies", "Icesword"), ("a friendly giant frog with wings", "Wingfrog"),
        ("spell that makes it rain fire", "Firerain"), ("a small stone house with a red roof and a chimney", "Stone House"), ("poisonous glass", "Baneglass"), ("a bird that steals shiny things and runs away", "Filchbird"), ("very very hot ice", "Scaldice"),
        ("harmless lava that is not hot", "Mildlava"), ("flower that makes villagers happy", "Gladflower"), ("a hat that lets you fly", "Skyhat"), ("a sword that destroys the whole world instantly", "Doomsword"), ("wolf that fears fire and howls at the moon", "Shywolf")] {
        assert_eq!(name(words), want, "{words}");
    }
    assert_eq!(fuse(t("c:wolf"), t("b:emberflow"), None, reg()).unwrap().creation.name(), "Lavawolf");
    assert_eq!(fuse(t("i:striker"), t("b:ice"), None, reg()).unwrap().creation.name(), "Icetorch");
}

#[test]
fn words_really_do_what_they_say() {
    let r = reg();
    let m = describe("a tiny angry sheep that explodes when touched", r).unwrap();
    assert!(matches!(m.creation, Creation::Species(_)));
    assert!(has(&m.creation, |x| matches!(x.on, Trigger::Touched { .. }) && x.effects.iter().any(|e| matches!(e, Effect::Explode { .. }))));
    assert!(make::props(&m.creation).get(Prop::Size) <= 10 && make::props(&m.creation).get(Prop::Aggressive) >= 50);
    let m = describe("exploding chicken", r).unwrap();
    assert!(has(&m.creation, |x| matches!(x.on, Trigger::Died { .. }) && x.effects.iter().any(|e| matches!(e, Effect::Explode { .. }))));
    let m = describe("a hat that lets you fly", r).unwrap();
    assert!(matches!(&m.creation, Creation::Item(i) if i.slot == ArmorSlot::Head));
    assert!(has(&m.creation, |x| x.effects.iter().any(|e| matches!(e, Effect::ModProp { who: Who::Owner, prop: Prop::Flying, op: Math::Add, .. }))));
    let m = describe("harmless lava that is not hot", r).unwrap();
    assert_eq!(make::props(&m.creation).get(Prop::Heat), 0);
    assert!(make::props(&m.creation).get(Prop::Fluid) > 0, "still a liquid");
    assert!(!has(&m.creation, |x| x.effects.iter().any(|e| matches!(e, Effect::Damage { kind: DamageKind::Fire, .. } | Effect::SetFlag { flag: Flag::Burning, on: true, .. }))));
    let m = describe("sword made of ice that freezes enemies", r).unwrap();
    assert!(has(&m.creation, |x| matches!(x.on, Trigger::Strikes { .. }) && x.effects.iter().any(|e| matches!(e, Effect::Damage { kind: DamageKind::Cold, .. }))));
    let m = describe("a block that floats and sings at night", r).unwrap();
    assert!(make::props(&m.creation).get(Prop::Levity) >= 50);
    assert!(has(&m.creation, |x| x.conds.iter().any(|c| c.c == Cond::Phase(Phase::Night)) && x.effects.iter().any(|e| matches!(e, Effect::Fx { .. }))));
    let m = describe("a glowing blue mushroom", r).unwrap();
    assert!(make::props(&m.creation).get(Prop::Glow) >= 60);
    let blue = color::to_lab(make::look(&m.creation).base); assert!(blue.b < -0.03, "blue, got {:06x}", make::look(&m.creation).base);
    let m = describe("a sheep that is fast at night", r).unwrap();
    assert!(has(&m.creation, |x| x.on == Trigger::DayPhase(Phase::Night) && x.effects.iter().any(|e| matches!(e, Effect::ModProp { who: Who::Me, prop: Prop::Speed, op: Math::Add, .. }))));
    let m = describe("a wolf without fear that hunts bears", r).unwrap();
    assert_eq!(make::props(&m.creation).get(Prop::Fearful), 0);
    let m = describe("spell that makes it rain fire", r).unwrap();
    assert!(matches!(&m.creation, Creation::Spell(s) if s.form == SpellForm::Rain && s.rules.iter().any(|x| x.on == Trigger::Used && x.effects.iter().any(|e| matches!(e, Effect::SetFlag { flag: Flag::Burning, on: true, .. })))));
    let m = describe("a small stone house with a red roof and a chimney", r).unwrap();
    assert!(matches!(&m.creation, Creation::Building(b) if b.size.0 >= 5 && b.palette.contains(&Sym::new("stone")) && !b.layers.is_empty()));
}

#[test]
fn nonsense_is_a_curio_and_says_so() {
    let m = describe("asdf qwerty blorp", reg()).unwrap();
    assert!(matches!(m.creation, Creation::Block(_)));
    assert_eq!(m.creation.name(), "Qwerty");
    assert!(m.words.iter().all(|w| !w.1), "nothing understood");
    assert!(m.notes.iter().any(|n| n.contains("could not make sense")));
    let m = describe("a wolf that fnords", reg()).unwrap();
    assert!(m.words.iter().any(|w| w.0 == "fnords" && !w.1) && m.notes.iter().any(|n| n.contains("fnords")));
    assert!(describe("", reg()).is_err() && describe("   \n\t ", reg()).is_err());
}

#[test]
fn living_things_that_changed_have_a_weakness() {
    for words in ["lava wolf", "a giant frog", "ghost cow", "a tiny dragon that sneezes sparks", "a stone bear with horns"] {
        let m = describe(words, reg()).unwrap();
        assert!(has(&m.creation, |x| x.effects.iter().any(|e| matches!(e, Effect::Damage { who: Who::Me, .. }))), "{words} has no weakness rule");
        assert!(m.notes.iter().any(|n| n.starts_with("Weakness")), "{words}");
    }
}

#[test]
fn parts_are_made_and_plain_describe_stands_alone() {
    let r = reg();
    let (m, parts) = describe_parts("tree that grows gold apples", r).unwrap();
    assert_eq!(parts.len(), 1); assert_eq!(m.creation.name(), "Goldapple Tree");
    let part = parts[0].creation.thing();
    assert!(has(&m.creation, |x| x.effects.iter().any(|e| matches!(e, Effect::Drop { item, .. } if *item == part.key))));
    let mut r2 = r.clone(); r2.insert(parts[0].creation.clone(), true); valid(&m.creation, &r2); valid(&parts[0].creation, r);
    valid(&describe("tree that grows gold apples", r).unwrap().creation, r);
}

fn sample() -> Vec<Thing> {
    let r = reg(); let mut v = Vec::new();
    for (i, d) in r.blocks.iter().enumerate().skip(1) { if d.key.is_some() && i % 9 == 0 { v.push(Thing::block(d.key)); } }
    for (i, d) in r.items.iter().enumerate() { if i % 9 == 0 { v.push(Thing::item(d.key)); } }
    for (i, d) in r.species.iter().enumerate() { if i % 5 == 0 { v.push(Thing::creature(d.key)); } }
    for (i, d) in r.spells.iter().enumerate() { if i % 4 == 0 { v.push(Thing::spell(d.key)); } }
    for (i, d) in r.structures.iter().enumerate() { if i % 6 == 0 { v.push(Thing { kind: ThingKind::Building, key: d.key }); } }
    v
}

#[test]
fn fusion_is_commutative_deterministic_and_valid() {
    let r = reg(); let s = sample(); let mut n = 0; let mut made = 0; let mut names = std::collections::BTreeSet::new(); let mut worst = 0u32;
    for (i, a) in s.iter().enumerate() {
        for b in s.iter().skip(i) {
            let (x, y) = (fuse(*a, *b, None, r), fuse(*b, *a, None, r)); n += 1;
            match (x, y) {
                (Ok(x), Ok(y)) => {
                    assert_eq!(postcard::to_stdvec(&x.creation).unwrap(), postcard::to_stdvec(&y.creation).unwrap(), "{a:?} + {b:?}");
                    assert_eq!((x.instability, x.color, &x.notes), (y.instability, y.color, &y.notes));
                    valid(&x.creation, r); made += 1; names.insert(x.creation.name().to_string());
                    let p = make::props(&x.creation); worst = worst.max(make::power(&p));
                    let heavy: u32 = [Prop::Heat, Prop::Cold, Prop::Toxic, Prop::Sharp, Prop::Aggressive, Prop::Spread, Prop::Charged, Prop::Magic, Prop::Explosive].iter().map(|k| p.get(*k) as u32 * 3).sum::<u32>() / 100;
                    assert!(heavy <= make::POWER_CAP, "{} too strong", x.creation.name());
                    assert!(x.instability <= 100 && !x.notes.is_empty());
                }
                (Err(x), Err(y)) => assert_eq!(x, y),
                _ => panic!("{a:?} + {b:?} fuses one way only"),
            }
        }
    }
    println!("fused {n} pairs, {made} made, {} distinct names, highest power {worst}", names.len());
    assert!(made * 10 >= n * 9, "almost any two things fuse");
    assert!(names.len() * 10 >= made * 8, "names should rarely repeat: {} of {made}", names.len());
    assert!(fuse(t("c:wolf"), t("b:no_such_thing"), None, r).is_err());
}

#[test]
fn a_binder_steadies_and_volatile_things_revert() {
    let r = reg();
    let stable = r.blocks.iter().find(|d| d.tags.contains(&Sym::new("stable"))).map(|d| Thing::block(d.key));
    let mut seen_volatile = false;
    for (a, b) in [("b:shrine", "c:gloamer"), ("b:ice", "b:emberflow"), ("c:wolf", "b:emberflow")] {
        let plain = fuse(t(a), t(b), None, r).unwrap();
        if let Some(s) = stable { let bound = fuse(t(a), t(b), Some(s), r).unwrap(); assert!(bound.instability < plain.instability || plain.instability == 0, "{a}+{b}: {} vs {}", bound.instability, plain.instability); }
        if plain.instability >= 50 && plain.creation.thing().key.as_str() != "dross" { seen_volatile = true; assert!(plain.notes.iter().any(|n| n.contains("three days")), "{:?}", plain.notes); }
    }
    assert!(seen_volatile, "one of the sample pairs should be volatile");
}

#[test]
fn any_text_makes_something_valid() {
    let r = reg(); let lx = lexicon::lexicon();
    let pool: Vec<&str> = lx.entries.iter().flat_map(|e| e.w.split('|')).collect();
    let junk = ["", " ", ",", "!!!", "💥", "ñandú", "\u{202E}evil", "a", "the the the", "very very very very", "not not not", "that that", "with with of of", "1234567", "-", "'", "when", "and and and", "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz", "of"];
    let mut rng = Rng::from_seed(7); let mut kinds = [0u32; 5]; let n = 20_000;
    let t0 = std::time::Instant::now(); let mut made = 0;
    for i in 0..n {
        let len = rng.range(1, 9); let mut s = String::new();
        for _ in 0..len { let w = if rng.below(12) == 0 { junk[rng.below(junk.len() as u32) as usize] } else { pool[rng.below(pool.len() as u32) as usize] }; s.push_str(w); s.push(if rng.below(15) == 0 { ',' } else { ' ' }); }
        if i % 500 == 0 { s = s.repeat(40); }
        match describe(&s, r) { Ok(m) => { valid(&m.creation, r); kinds[m.creation.thing().kind as usize] += 1; made += 1; assert!(!m.creation.name().is_empty() && !m.notes.is_empty(), "{s}"); } Err(e) => assert!(!s.chars().any(|c| c.is_alphanumeric()), "{s:?} failed: {e}") }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("described {n} random sentences ({made} made) in {ms:.0} ms = {:.1} us each; kinds block/item/creature/spell/building = {kinds:?}", ms * 1000.0 / n as f64);
    assert!(kinds.iter().all(|k| *k > 100), "every kind should turn up: {kinds:?}");
    for bad in ["\0\0\0", "🙂🙂🙂", &"x".repeat(10_000), &"wolf ".repeat(5_000), "a\u{0301}\u{0301}\u{0301}", "ＷＯＬＦ"] { if let Ok(m) = describe(bad, r) { valid(&m.creation, r); } }
}

#[test]
fn describe_is_the_same_every_time() {
    let r = reg();
    for words in ["lava wolf", "a tiny angry sheep that explodes when touched", "asdf qwerty blorp", "a hedge maze", "wall of ice"] {
        let (a, b) = (describe(words, r).unwrap(), describe(words, r).unwrap());
        assert_eq!(postcard::to_stdvec(&a.creation).unwrap(), postcard::to_stdvec(&b.creation).unwrap());
        assert_eq!(a.notes, b.notes);
    }
    // Describing the same thing again in a world that already has it gives the same key, not "II".
    let first = describe("lava wolf", r).unwrap(); let mut r2 = r.clone(); r2.insert(first.creation.clone(), true); r2.rebuild(&[]);
    assert_eq!(describe("lava wolf", &r2).unwrap().creation.thing(), first.creation.thing());
    assert_ne!(describe("a lava wolf that sings", &r2).unwrap().creation.thing(), first.creation.thing());
}

#[test]
fn truths_become_laws_with_real_effects() {
    let r = reg();
    let l = truth_to_law("Nothing dies here.", r).unwrap();
    assert!(l.rules.iter().any(|x| x.rule.on == Trigger::Hurt && x.rule.effects.iter().any(|e| matches!(e, Effect::Heal { who: Who::Me, .. }))));
    assert!(l.mods.iter().any(|m| m.prop == Prop::Aging && m.op == Math::Set && m.v == 0));
    let l = truth_to_law("trees hate fire", r).unwrap();
    assert!(l.mods.iter().any(|m| m.prop == Prop::Flammable && m.v == 0 && m.sel.tag == Sym::new("trunk")));
    assert!(l.rules.iter().any(|x| x.rule.effects.iter().any(|e| matches!(e, Effect::SetFlag { flag: Flag::Burning, on: false, .. }))));
    let l = truth_to_law("Gravity sleeps at night", r).unwrap();
    assert!(l.rules.iter().any(|x| x.rule.on == Trigger::DayPhase(Phase::Night) && x.rule.effects.iter().any(|e| matches!(e, Effect::ModProp { prop: Prop::Levity, op: Math::Add, .. }))));
    assert_eq!(truth_to_law("there are two moons", r).unwrap().dials, vec![DialMod { dial: Dial::MoonCount, v: 200 }]);
    assert!(truth_to_law("the sky is green", r).unwrap().dials.iter().any(|d| d.dial == Dial::SkyTint && d.v != 0));
    assert!(truth_to_law("wolves are friendly", r).unwrap().mods.iter().any(|m| m.prop == Prop::Aggressive && m.op == Math::Set && m.v == 0 && m.sel.id == Sym::new("wolf")));
    assert!(truth_to_law("sheep explode when touched", r).unwrap().rules.iter().any(|x| x.rule.effects.iter().any(|e| matches!(e, Effect::Explode { .. }))));
    for none in ["xyzzy plugh", "", "the", "!!!"] { assert!(truth_to_law(none, r).is_none(), "{none}"); }
    for words in ["Nothing dies here.", "trees hate fire", "Gravity sleeps at night", "fish can fly", "rain makes creatures grow", "everything glows in the dark", "villagers fear the dark", "gold is worthless, wood is precious"] {
        let l = truth_to_law(words, r).unwrap(); let mut l2 = l.clone(); validate::law(&mut l2, r).unwrap(); assert_eq!(l, l2, "{words}");
        assert!(!l.name.is_empty() && !l.text.is_empty() && l.key.is_some() && l.cause.kind == CauseKind::Setting);
    }
}

#[test]
fn worlds_from_words() {
    let (s, truth) = world_from_words("a frozen world of giant spiders with two moons");
    assert_eq!(s.biomes, BiomeMix::Frozen); assert!(!s.classic_valley); assert!(truth.contains("two moons") && truth.contains("giant spiders"), "{truth}");
    assert!(truth_to_law(&truth, reg()).is_some());
    let (s, _) = world_from_words("floating islands, low gravity, wild magic");
    assert_eq!((s.terrain, s.gravity_pct, s.magic_pct), (TerrainStyle::Floating, 50, 250));
    let (s, truth) = world_from_words(""); assert_eq!(s, WorldSettings::default()); assert!(truth.is_empty());
    let (a, _) = world_from_words("a drowned jungle"); let (b, _) = world_from_words("a drowned jungle"); assert_eq!(a, b); assert_ne!(a.seed, CLASSIC_SEED);
    let mut c = world_from_words(&"chaos ".repeat(500)).0; let before = c.clone(); c.sanitize(); assert_eq!(c, before);
}
