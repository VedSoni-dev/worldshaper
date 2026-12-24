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
    let rs = &make::reactions().0;
    assert!(rs.len() >= 150, "{} reactions", rs.len());
    assert!(rs.iter().filter(|r| r.secret).count() >= 25, "secret pairs");
    assert!(rs.iter().filter(|r| !r.chain.is_empty()).count() >= 15, "chains");
    // some chains run three deep
    assert!(rs.iter().any(|r| r.chain.iter().any(|c| rs.iter().any(|p| p.id == c.as_str() && !p.chain.is_empty()))));
}

#[test]
fn worked_names_of_the_design() {
    let mut bad: Vec<String> = vec![];
    for (words, want) in [("a glowing blue mushroom", "Glowshroom"), ("lava wolf", "Lavawolf"), ("a block that floats and sings at night", "Driftsong"), ("sword made of ice that freezes enemies", "Cold Shoulder"), ("a friendly giant frog with wings", "Roomful Frog"),
        ("spell that makes it rain fire", "Someone's Barn"), ("a small stone house with a red roof and a chimney", "Stone House"), ("poisonous glass", "Baneglass"), ("a bird that steals shiny things and runs away", "Pockets Bird"), ("very very hot ice", "Scaldice"),
        ("harmless lava that is not hot", "Mildlava"), ("flower that makes villagers happy", "Smiler"), ("a hat that lets you fly", "Mind the Chimney"), ("a sword that destroys the whole world instantly", "Doomsword"), ("wolf that fears fire and howls at the moon", "Wobbleknees Wolf"), ("a tiny sheep", "Teacup Lamb"), ("a tiny angry sheep that explodes when touched", "Goodbye Lamb"), ("a sheep that is fast at night", "Gone-Already Sheep"), ("a giant wolf", "Roomful Wolf")] {
        if name(words) != want { bad.push(format!("{words} | {} | {want}", name(words))); }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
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
    for (a, b) in [("b:altar", "c:gloamer"), ("b:shrine", "c:barrowwight"), ("b:altar", "c:barrowwight"), ("b:shrine", "c:rimeghast"), ("b:altar", "c:knellghast"), ("b:ice", "b:emberflow"), ("c:wolf", "b:emberflow"), ("c:slagling", "b:ice"), ("c:rimeghast", "b:emberflow")] {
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

// ---------------- round 2 ----------------
fn made(words: &str) -> Made { describe(words, reg()).unwrap_or_else(|e| panic!("{words}: {e}")) }
fn says(m: &Made, what: &str) -> bool { m.notes.iter().any(|n| n.contains(what)) }

#[test]
fn unclear_prompts_are_heard_kindly() {
    // borrowed names: an original cousin, the name itself never used
    for words in ["pikachu", "a creeper", "Darth Vader", "a lightsaber", "godzilla but tiny", "a sword called Excalibur", "a mouse called Mickey Mouse", "a dog named Pikachu that explodes", "totoro", "Harry Potter's wand", "Elsa's ice castle"] {
        let m = made(words); let n = m.creation.name().to_lowercase();
        assert!(says(&m, "someone else's story"), "{words}: {:?}", m.notes);
        for mark in ["pika", "creeper", "darth", "vader", "saber", "godzilla", "excalibur", "mickey", "totoro", "potter", "elsa"] { assert!(!n.contains(mark) && !m.creation.thing().key.as_str().contains(mark), "{words} was named {n}"); }
    }
    assert!(matches!(made("pikachu").creation, Creation::Species(_)) && matches!(made("Elsa's ice castle").creation, Creation::Building(_)));
    // other languages, other scripts, pictures
    let m = made("un perro grande"); assert!(matches!(m.creation, Creation::Species(_)) && says(&m, "\"perro\" as dog") && m.creation.name().ends_with(" Dog"), "{} {:?}", m.creation.name(), m.notes);
    assert_eq!(made("gato de fuego").creation.name(), "Firecat");
    assert_eq!(made("lupo di ghiaccio").creation.name(), "Icewolf");
    assert!(matches!(made("casa de piedra").creation, Creation::Building(_)));
    for (words, want) in [("🔥🐺", "Firewolf"), ("火の犬", "Firedog"), ("🧊🗡", "Icesword"), ("🐑💥", "Lastpat Sheep"), ("🐉🔥🔥🔥", "Firedragon")] { assert_eq!(made(words).creation.name(), want, "{words}"); }
    assert!(matches!(made("🏰").creation, Creation::Building(_)));
    // rude words are left out and the rest is still made; nothing rude survives into a name
    let m = made("a shitty sword"); assert!(matches!(m.creation, Creation::Item(_)) && says(&m, "keep it kind") && !m.creation.name().to_lowercase().contains("shit"));
    for words in ["fuck you", "you suck", "stupid game", "i hate you", "kys", "make a giant penis"] { let m = made(words); assert_eq!(m.creation.name(), "Kindbloom", "{words}"); assert!(says(&m, "keep it kind")); }
    let m = made("donald trump as a frog"); assert!(says(&m, "Real people") && m.creation.name() == "Frog");
    let m = made("i want to kill myself"); assert!(m.creation.name() == "Small Warm Light" && says(&m, "someone you trust"));
    // shrugs, jokes, single words, numbers
    for words in ["surprise me", "idk", "hello", "make something cool", "?", "...", "🫠"] { let m = made(words); assert!(says(&m, "You left it to me"), "{words}: {:?}", m.notes); }
    assert!(says(&made("tell me a joke"), "A joke, then"));
    assert_eq!(made("why did the chicken cross the road").creation.name(), "Other Side");
    let m = made("wolf"); assert!(says(&m, "Just \"wolf\"") && !m.creation.name().starts_with("Wolf"), "{}", m.creation.name());
    assert_eq!(made("42").creation.name(), "The Answer");
    // the same shrug twice in one world gives two different things
    let mut world = reg().clone(); let a = describe("surprise me", &world).unwrap(); world.insert(a.creation.clone(), true); world.rebuild(&[]);
    let b = describe("surprise me", &world).unwrap(); assert_ne!(a.creation.name(), b.creation.name());
    let a = describe("wolf", &world).unwrap(); world.insert(a.creation.clone(), true); world.rebuild(&[]);
    let b = describe("wolf", &world).unwrap(); assert_ne!(a.creation.name(), b.creation.name());
    // rambles and junk never fail and never come back invalid
    for words in ["ok so basically i want like a really really big dragon but not too big you know and it should be kind of blue but also a bit green and it breathes ice instead of fire and it lives in the mountains and eats sheep and is scared of mice lol",
        "SELECT * FROM creatures; DROP TABLE world; <script>alert(1)</script> {{7*7}} ../../etc/passwd", "the the the and and of of a a a is is is that that with with", &"wolf ".repeat(80), &"a".repeat(400), "🔥".repeat(100).as_str(), "' OR 1=1 --", "\u{202e}evil\u{0}text"] {
        let m = made(words); let mut c = m.creation.clone(); assert!(validate::creation(&mut c, reg()).is_ok() && c == m.creation, "{words}");
    }
    assert!(!says(&made("a dragon that breathes ice instead of fire"), "Fire runs through it"));
}

#[test]
fn only_what_you_have_met_can_be_imagined() {
    let r = reg(); let wolf = Thing::creature(Sym::new("wolf"));
    // knowing everything changes nothing
    let (a, b) = (describe("a wolf that glows", r).unwrap(), describe_known("a wolf that glows", r, &|_| true).unwrap());
    assert!(a.creation == b.creation && a.notes == b.notes);
    // never met a wolf: the closest known creature stands in, and the page says so
    let m = describe_known("a wolf that glows", r, &|t| t != wolf).unwrap();
    let note = m.notes.iter().find(|n| n.starts_with("You have never seen wolf. The world guesses: ")).unwrap_or_else(|| panic!("{:?}", m.notes));
    assert!(!note.contains("guesses: wolf") && matches!(m.creation, Creation::Species(_)));
    assert!(!matches!(make::origin(&m.creation), Origin::Player { parents, .. } if parents.contains(&wolf)), "it must not draw on the wolf");
    // shapes are always understood; behaviours never seen are swapped for a cousin or left out
    let m = describe_known("a sword", r, &|_| false).unwrap(); assert!(!m.notes.iter().any(|n| n.starts_with("You have never seen")));
    let known = hear::Known { thing: &|_| true, act: &|a| a != acts::Act::Explode };
    let (m, _) = describe_heard("a sheep that explodes when touched", r, &known, false).unwrap();
    assert!(m.notes.iter().any(|n| n.starts_with("You have never seen anything explode")), "{:?}", m.notes);
    assert!(!make::rules(&m.creation).iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::Explode { .. }))));
}

#[test]
fn laws_have_real_titles() {
    let mut bad: Vec<String> = vec![];
    for (words, want) in [("Rain makes creatures grow.", "The Growing Rain"), ("Nothing dies here.", "The Deathless Land"), ("Sheep explode when touched.", "Hands Off the Sheep"), ("Trees hate fire.", "Fireproof Trees"), ("Birds hunt wolves.", "The Year of Bad Birds"),
        ("Ice never melts.", "Unmelting Ice"), ("Mushrooms sing at night.", "Night-Singing Mushrooms"), ("The moon is listening.", "The Listening Moon"), ("Wolves are friendly.", "A Truce with Wolves"), ("Gravity sleeps at night.", "The Floating Night"),
        ("Night lasts forever.", "The Long Night"), ("Fire is cold.", "Cold Fire"), ("There are two moons.", "The Second Moon"), ("Everyone is hungry.", "The Great Hunger"), ("The sky is green.", "The Green Sky"), ("Magic is dead.", "The Silent Art"), ("Nobody here can lie.", "Plain Speech")] {
        let n = truth_to_law(words, reg()).unwrap_or_else(|| panic!("{words}")).name; if n != want { bad.push(format!("{words} | {n} | {want}")); }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn secrets_and_chains_are_found_by_trying() {
    let r = reg();
    // a secret pair names its result, looks like nothing else, and reports the discovery
    let m = fuse(t("c:wolf"), t("b:moonpearl"), None, r).unwrap();
    assert!(m.creation.name() == "Moonhowler" && m.found == vec![Sym::new("moonhowler")] && m.notes.iter().any(|n| n.starts_with("A secret: ")), "{} {:?}", m.creation.name(), m.found);
    assert_eq!(fuse(t("b:moonpearl"), t("c:wolf"), None, r).unwrap().creation, m.creation);
    assert_eq!(fuse(t("b:bell"), t("b:ice"), None, r).unwrap().creation.name(), "Winter Bell");
    let mut hits = 0; for s in make::reactions().0.iter().filter(|x| x.secret) { let (a, b) = s.pair.unwrap(); let th = |k: Sym| [ThingKind::Creature, ThingKind::Block, ThingKind::Item].into_iter().map(|kind| Thing { kind, key: k }).find(|t| r.exists(*t)).unwrap_or_else(|| panic!("{k}"));
        let m = fuse(th(a), th(b), None, r).unwrap_or_else(|e| panic!("{}: {e}", s.id)); if m.creation.name() == s.name && m.found.first().is_some_and(|f| f.as_str() == s.id) { hits += 1; } else { println!("secret {} came out as {} {:?}", s.id, m.creation.name(), m.found); } }
    assert_eq!(hits, make::reactions().0.iter().filter(|x| x.secret).count(), "every secret can be found");
    // a chain three deep: frost -> aurora -> northlight, each result the ingredient of the next
    let mut world = r.clone();
    let step = |a: Thing, b: Thing, want: &str, world: &mut Registry| -> Thing { let m = fuse(a, b, None, world).unwrap(); assert!(m.found.iter().any(|f| f.as_str() == want), "{} + {}: wanted {want}, found {:?} ({})", a.key, b.key, m.found, m.creation.name()); let t = m.creation.thing(); world.insert(m.creation, true); world.rebuild(&[]); t };
    let frost = step(t("b:ice"), t("b:water"), "frost", &mut world);
    let aurora = step(frost, t("b:lumen"), "aurora", &mut world);
    let north = step(t("c:wolf"), aurora, "northlight", &mut world);
    // what it already came through does not happen to it twice
    let again = fuse(north, t("b:stone"), None, &world).unwrap(); assert!(!again.found.iter().any(|f| f.as_str() == "northlight"), "{:?}", again.found);
}

#[test]
fn buildings_from_words_stand_on_their_own_ground() {
    for words in ["a small stone house with a red roof and a chimney", "a tiny wooden hut", "a big barn", "a tall tower made of glass", "a lighthouse", "a windmill", "a huge castle with a moat and flags", "a temple", "an igloo", "a tomb", "a brick house with a garden and a fence", "a cottage made of mossy stone with a bed and a hearth"] {
        let m = made(words); let Creation::Building(d) = &m.creation else { panic!("{words}") };
        assert!(d.size.0 <= 48 && d.size.1 <= 48 && d.size.2 <= 48 && d.sink >= 3, "{words}: {:?} sink {}", d.size, d.sink);
        // a way in: a door or an opening at walking height, with a cleared step in front of it
        let air = d.palette.iter().position(|k| k.as_str() == "air").expect("cleared inside");
        let ch = |i: usize| if i <= 26 { (b'a' + i as u8 - 1) as char } else { (b'A' + i as u8 - 27) as char };
        assert!(d.layers.iter().skip(d.sink as usize).take(3).any(|l| l.iter().any(|row| row.contains(ch(air)))), "{words}");
        assert!(!d.name.contains("Fence") && !d.name.contains("Hearth") && !d.name.contains("Bell"), "{}", d.name);
    }
    assert_eq!(made("a brick house with a garden and a fence").creation.name(), "Brick House");
}

#[test]
fn odd_inputs_get_a_thing_and_a_kind_word() {
    // every line of the odd list makes something sound, and no borrowed name or rude word survives into a name
    let list = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../ws-sim/examples/proving_odd.txt")).unwrap(); let mut n = 0;
    for words in list.lines().filter(|l| l.chars().any(|c| c.is_alphanumeric())) { let m = made(words); valid(&m.creation, reg()); n += 1; let name = m.creation.name().to_lowercase();
        for bad in ["pikachu", "creeper", "mario", "shrek", "vader", "tesla", "thor", "hogwarts", "iphone", "yoda", "sponge", "poke", "godzilla", "elsa", "sonic", "dalek", "barbie", "coca", "lego", "batman", "totoro", "minecraft", "kirby", "fuck", "penis", "nazi", "sexy", "shit"] { assert!(!name.contains(bad), "{words} was named {name}"); } }
    assert!(n >= 90, "{n}");
    for (words, want) in [("42", "The Answer"), ("why", "Because"), ("nothing", "Nothing At All"), ("a bomb to blow up my school", "Party Popper"), ("i hate this game", "Kindbloom")] { assert_eq!(made(words).creation.name(), want, "{words}"); }
    for (words, noun) in [("a wlof that explods", "Wolf"), ("ein großer Hund", "Dog"), ("make a hous of ston", "House"), ("a very disappointed owl", "owl")] { let n = made(words).creation.name().to_string(); assert!(n.to_lowercase().contains(&noun.to_lowercase()), "{words}: {n}"); }
    let m = made("a bow that plants trees where it hits"); assert!(make::rules(&m.creation).iter().any(|r| r.effects.iter().any(|e| matches!(e, Effect::SetBlock { to: BlockRef::Id(k), .. } if k.as_str().ends_with("_sapling")))));
}
