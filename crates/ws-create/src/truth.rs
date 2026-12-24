//! Strange truths: a sentence becomes a law with real effects. "Nothing dies here." "Trees hate fire." "Gravity sleeps at night."
use crate::{acts::{self, Act, When}, describe::{self, Parsed}, lexicon::{lexicon, tokens, Class, Lexicon}, make, naming};
use ws_types::*;
use Prop as P;

#[derive(Clone, Copy, PartialEq, Eq, Debug)] enum Level { Off, Low, High }
const OFF: &[&str] = &["no", "none", "never", "gone", "dead", "sleeps", "sleeping", "asleep", "stops", "stopped", "ended", "forbidden", "without", "nothing", "nobody", "vanished", "banned", "zero", "forgotten", "not", "cannot", "absent", "lost", "missing", "died", "rests", "silent", "still", "free"];
const LOW: &[&str] = &["weak", "slow", "slower", "slowly", "low", "little", "less", "rare", "rarely", "gentle", "half", "faint", "small", "short", "shorter", "light", "cheap", "few", "quiet", "thin", "mild", "soft", "feeble", "tired", "lazy", "seldom", "scarce", "poor", "dim", "shy"];
const HIGH: &[&str] = &["strong", "fast", "faster", "high", "heavy", "more", "many", "double", "doubled", "twice", "wild", "everywhere", "always", "endless", "eternal", "forever", "long", "longer", "huge", "giant", "big", "loud", "thick", "great", "mighty", "fierce", "expensive", "plenty", "abundant", "constant", "rich", "quick", "quickly", "hungry", "angry", "bright", "dear", "costly", "triple", "crushing", "deep", "often"];
fn level(w: &[String]) -> Option<Level> {
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    let never_ends = w.windows(2).any(|p| (p[0] == "never" || p[0] == "not" || p[0] == "no") && matches!(p[1].as_str(), "ends" | "end" | "stops" | "stop" | "sets" | "fades" | "sleeps" | "rests" | "dies" | "ceases"));
    if never_ends { Some(Level::High) } else if has(OFF) { Some(Level::Off) } else if has(LOW) { Some(Level::Low) } else if has(HIGH) { Some(Level::High) } else { None }
}
struct Abs { keys: &'static [&'static str], dial: Dial, v: [u32; 3], what: &'static str }
const ABS: &[Abs] = &[
    Abs { keys: &["gravity", "weight", "weightless"], dial: Dial::Gravity, v: [25, 50, 200], what: "Gravity" },
    Abs { keys: &["grow", "grows", "growth", "growing", "harvest", "harvests"], dial: Dial::GrowthRate, v: [0, 40, 300], what: "Growth" },
    Abs { keys: &["hunger", "hungry", "starving", "starve", "appetite", "starves"], dial: Dial::HungerRate, v: [0, 50, 200], what: "Hunger" },
    Abs { keys: &["predators", "hunters", "predator"], dial: Dial::PredatorRate, v: [0, 40, 250], what: "Predators" },
    Abs { keys: &["monsters", "gloamers", "shadows", "horrors", "nightmares"], dial: Dial::DarkRate, v: [0, 40, 250], what: "Creatures of the dark" },
    Abs { keys: &["wildlife", "beasts", "fauna"], dial: Dial::CreatureRate, v: [10, 40, 250], what: "Wild creatures" },
    Abs { keys: &["rain", "rains", "raining", "rainy", "drizzle"], dial: Dial::RainRate, v: [0, 30, 400], what: "Rain" },
    Abs { keys: &["storm", "storms", "thunder", "lightning", "tempest"], dial: Dial::StormRate, v: [0, 30, 400], what: "Storms" },
    Abs { keys: &["magic", "spells", "sorcery", "spell"], dial: Dial::MagicStrength, v: [0, 50, 250], what: "Magic" },
    Abs { keys: &["miscast", "miscasts", "mishaps"], dial: Dial::MiscastRate, v: [0, 40, 300], what: "Miscasts" },
    Abs { keys: &["prices", "price", "trade", "coin", "merchants", "goods", "markets"], dial: Dial::TradePrice, v: [25, 50, 300], what: "Prices" },
    Abs { keys: &["gossip", "rumours", "rumors", "secrets", "news", "whispers", "lie", "lies", "lying"], dial: Dial::GossipSpeed, v: [300, 40, 300], what: "Talk" },
    Abs { keys: &["joy", "happiness", "laughter", "cheer"], dial: Dial::VillagerJoy, v: [20, 50, 200], what: "Villager joy" },
    Abs { keys: &["sorrow", "grief", "sadness", "gloom", "misery"], dial: Dial::VillagerJoy, v: [200, 150, 30], what: "Villager joy" },
    Abs { keys: &["stars", "star"], dial: Dial::StarDensity, v: [0, 40, 300], what: "Stars" },
    Abs { keys: &["fog", "mist", "haze", "foggy", "misty"], dial: Dial::FogDensity, v: [0, 40, 350], what: "Fog" },
    Abs { keys: &["rot", "rots", "decay", "decays", "rust", "rusts", "spoils", "spoil", "rotting"], dial: Dial::DecayRate, v: [0, 40, 300], what: "Decay" },
    Abs { keys: &["yield", "loot", "bounty", "drops"], dial: Dial::DropRate, v: [25, 50, 200], what: "Yields" },
    Abs { keys: &["wonder", "curiosity"], dial: Dial::XpWonder, v: [0, 50, 250], what: "Wonder" },
];

struct Out { law: Law, says: Vec<String> }
impl Out {
    fn dial(&mut self, dial: Dial, v: u32, say: String) { if self.law.dials.len() < limits::DIALS_PER_LAW { self.law.dials.retain(|d| d.dial != dial); self.law.dials.push(DialMod { dial, v }); self.says.push(say); } }
    fn modp(&mut self, sel: Sel, prop: Prop, op: Math, v: u8) -> bool { if self.law.mods.len() < limits::MODS_PER_LAW && !self.law.mods.iter().any(|m| m.sel == sel && m.prop == prop) { self.law.mods.push(PropMod { sel, prop, op, v }); true } else { false } }
    fn rule(&mut self, host: Sel, rule: Rule) -> bool { if self.law.rules.len() < limits::RULES_PER_LAW { self.law.rules.push(LawRule { host, rule }); true } else { false } }
}
fn pct_word(v: u32) -> String { match v { 0 => "is gone".into(), 1..=60 => format!("falls to {v}%"), 61..=140 => format!("is {v}%"), _ => format!("rises to {v}%") } }
fn fx(a: &str, b: &str) -> Effect { Effect::Fx { fx: Sym::new(a), sound: Sym::new(b) } }

/// Truths about the world itself rather than about things in it.
fn abstract_truth(w: &[String], lx: &Lexicon, o: &mut Out) -> bool {
    let has = |k: &str| w.iter().any(|x| x == k); let any = |ks: &[&str]| ks.iter().any(|k| has(k));
    let lv = level(w);
    let when = w.iter().enumerate().find_map(|(i, _)| (1..=3.min(w.len() - i)).rev().find_map(|n| lx.exact(&w[i..i + n].join(" ")).filter(|e| e.c == Class::When).and_then(|e| e.when)));
    let colour = w.iter().find_map(|x| lx.exact(x).filter(|e| e.c == Class::Colour).map(|e| (e.col, x.clone())));
    let number = w.iter().find_map(|x| lx.exact(x).filter(|e| e.c == Class::Num).map(|e| e.x as u32).or_else(|| x.parse().ok()));
    let mut did = false;
    // death
    if (any(&["dies", "die", "death", "dying", "mortal"]) && (lv == Some(Level::Off) || has("nothing") || has("nobody") || has("noone"))) || any(&["immortal", "deathless", "undying"]) || (has("lives") && has("forever")) {
        let all = acts::living();
        let mut r = Rule::new(Trigger::Hurt, &[Cond::Health { who: Who::Me, cmp: Cmp::Le, pct: 25 }], &[Effect::Heal { who: Who::Me, amount: 60 }, fx("heal", "levelup")]).cooldown(100); r.budget = Budget { cap: 32, regen: 30 };
        o.rule(all.clone(), r); o.modp(Sel::kind(Kinds::CREATURE), P::Aging, Math::Set, 0);
        o.says.push("Whatever is about to die is pulled back and mended, and nothing dies of old age.".into()); return true;
    }
    // sky, grass and water colours
    if let Some((c, name)) = colour { for (keys, dial, what) in [(&["sky", "skies", "heavens"][..], Dial::SkyTint, "sky"), (&["grass", "meadows", "meadow", "fields", "leaves"][..], Dial::GrassTint, "grass"), (&["water", "sea", "seas", "rivers", "river", "ocean", "lakes"][..], Dial::WaterTint, "water")] { if any(keys) { o.dial(dial, c, format!("The {what} is {name}.")); did = true; } } if did { return true; } }
    // moons
    if any(&["moon", "moons"]) {
        if has("moons") || number.is_some() || lv == Some(Level::Off) { let n = if lv == Some(Level::Off) && number.is_none() { 0 } else { number.unwrap_or(2).min(5) }; o.dial(Dial::MoonCount, n * 100, match n { 0 => "There is no moon.".into(), 1 => "One moon.".into(), n => format!("{n} moons cross the sky.") }); did = true; }
        if any(&["giant", "huge", "big", "great", "close", "near", "enormous", "vast"]) { o.dial(Dial::MoonSize, 250, "The moon hangs huge.".into()); did = true; } else if any(&["small", "tiny", "far", "distant"]) { o.dial(Dial::MoonSize, 50, "The moon is small and far.".into()); did = true; }
        if any(&["listening", "listens", "watching", "watches", "alive", "awake", "god", "goddess", "holy", "sacred", "hears", "sees"]) { o.dial(Dial::MoonSize, 160, "The moon hangs close.".into()); o.dial(Dial::GossipSpeed, 180, "What is said under it travels fast.".into()); let r = Rule::new(Trigger::DayPhase(Phase::Moonrise), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Worship, toward: Who::Me, dur: 400 }, Effect::Feel { at: Where::Here, mood: Mood::Awe, delta: 10 }]); o.rule(Sel::kind(Kinds::VILLAGER), r); o.says.push("Villagers stop and look up at moonrise.".into()); did = true; }
        if did { return true; }
    }
    // day and night
    let night_words = any(&["night", "nights", "darkness", "dark"]); let day_words = any(&["day", "days", "daylight", "sun", "noon"]);
    if any(&["time", "clock", "clocks", "hours"]) && let Some(l) = lv { let v = match l { Level::Off | Level::Low => 300, Level::High => 50 }; o.dial(Dial::DayLength, v, String::new()); o.dial(Dial::NightLength, v, if v > 100 { "Days and nights last three times as long.".into() } else { "Days and nights pass twice as fast.".into() }); o.says.retain(|s| !s.is_empty()); return true; }
    if (night_words && lv == Some(Level::High) && !day_words) || (has("sun") && w.windows(2).any(|p| p[0] == "never" && (p[1] == "rises" || p[1] == "comes"))) { o.dial(Dial::NightLength, 400, "Night lasts four times as long.".into()); o.dial(Dial::DayLength, 50, "Days are short.".into()); o.dial(Dial::DarkRate, 180, "The dark is crowded.".into()); return true; }
    if (day_words && !night_words && lv == Some(Level::High) && !any(&["hot", "burns", "burn"])) || (night_words && lv == Some(Level::Off) && !any(&["gravity", "magic", "rain", "hunger"]) && when.is_none()) { o.dial(Dial::DayLength, 400, "Days last four times as long.".into()); o.dial(Dial::NightLength, 50, "Nights are brief.".into()); return true; }
    if (night_words || day_words) && lv == Some(Level::Low) && w.len() <= 5 { let d = if night_words { Dial::NightLength } else { Dial::DayLength }; o.dial(d, 50, format!("{} are half as long.", if night_words { "Nights" } else { "Days" })); return true; }
    // warmth
    if any(&["winter", "frozen", "freezing", "ice", "icy", "cold", "frost", "snow"]) && any(&["eternal", "endless", "always", "forever", "world", "everything", "everywhere", "never"]) && !any(&["melts", "melt"]) { o.dial(Dial::Warmth, 20, "The world is bitterly cold.".into()); if any(&["winter", "snow"]) { o.dial(Dial::RainRate, 150, "Snow comes often.".into()); } return true; }
    if any(&["summer", "heat", "hot", "scorching", "burning", "sweltering"]) && any(&["eternal", "endless", "always", "forever", "world", "everything", "everywhere"]) { o.dial(Dial::Warmth, 250, "The world is baking hot.".into()); return true; }
    // water and fire as forces
    if any(&["water", "rivers", "sea", "tide", "tides"]) && any(&["climbs", "climb", "rises", "rise", "uphill", "upward", "up", "creeps", "wanders", "spreads"]) { o.dial(Dial::WaterReach, 250, "Water reaches far further than it should, and creeps uphill.".into()); if when == Some(When::Night) { o.says.push("It does so by day too: water cannot tell the hour.".into()); } return true; }
    if any(&["fire", "fires", "flames", "flame"]) && !any(&["hate", "hates", "fear", "fears", "love", "loves", "eat", "eats"]) {
        if has("cold") || has("cool") || has("harmless") { o.modp(Sel::default().needs(P::Heat, Cmp::Ge, 60), P::Heat, Math::Set, 10); o.dial(Dial::FireSpeed, 40, "Fire burns cool and slow: it glows but barely harms.".into()); return true; }
        if let Some(l) = lv { let v = [0, 40, 300][l as usize]; o.dial(Dial::FireSpeed, v, format!("Fire's spread {}.", pct_word(v))); if l == Level::Off { o.modp(Sel::kind(Kinds::BLOCK), P::Flammable, Math::Set, 0); o.says.push("Nothing catches.".into()); } return true; }
    }
    if (has("burns") || has("burn")) && (has("nothing") || lv == Some(Level::Off)) && w.len() <= 5 { o.dial(Dial::FireSpeed, 0, "Fire does not spread.".into()); o.modp(Sel::kind(Kinds::BLOCK), P::Flammable, Math::Set, 0); o.says.push("Nothing catches.".into()); return true; }
    // gravity by the clock: a dial cannot follow the hour, living things can
    if has("gravity") && let Some(wh) = when && lv.is_some() {
        let host = acts::Host { kind: ThingKind::Creature, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg: &Registry::default() };
        let up = lv != Some(Level::High);
        let eff = [Effect::ModProp { who: Who::Me, prop: P::Levity, op: if up { Math::Add } else { Math::Sub }, v: 45, dur: 9000 }, Effect::ModProp { who: Who::Me, prop: P::Jump, op: if up { Math::Add } else { Math::Sub }, v: 40, dur: 9000 }, fx("glow_motes", "wind")];
        if let (Some(t), _) = acts::when_parts(wh, None, &host) { o.rule(acts::living(), Rule::new(t, &[], &eff)); o.says.push(format!("{} everything alive {}.", capital(&wh.label("", ThingKind::Creature)), if up { "grows light: jumps carry far and falls are soft" } else { "grows heavy and slow to leap" })); return true; }
    }
    for a in ABS {
        if !any(a.keys) { continue; }
        let l = match (lv, a.dial) { (Some(l), _) => l, (None, Dial::GossipSpeed | Dial::VillagerJoy) => continue, (None, _) => continue };
        // "plants grow fast" belongs here; "trees grow gold" does not.
        if a.dial == Dial::GrowthRate && w.len() > 6 { continue; }
        if a.dial == Dial::Gravity && has("weightless") { o.dial(a.dial, 25, "Gravity falls to a quarter.".into()); did = true; continue; }
        let v = a.v[l as usize]; o.dial(a.dial, v, format!("{} {}.", a.what, pct_word(v))); did = true;
        if when.is_some() { o.says.push("It holds at every hour: this cannot follow the clock.".into()); }
        break;
    }
    did
}
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

/// Truths about kinds of things: "wolves are friendly", "sheep explode when touched", "trees hate fire".
fn thing_truth(w: &[String], lx: &'static Lexicon, reg: &Registry, o: &mut Out) -> bool {
    let p: Parsed = describe::parse(w, lx);
    // subject
    let universal_neg = w.iter().take(3).any(|x| matches!(x.as_str(), "nothing" | "nobody" | "noone" | "none")) || (w.first().is_some_and(|x| x == "no") && w.get(1).is_some_and(|x| x == "one"));
    let (mut sel, label, kinds): (Sel, String, ThingKind) = if let Some(n) = p.head.nouns.last() { let (s, living) = describe::noun_sel(n, lx, reg); let k = if living { ThingKind::Creature } else if s.kinds == Kinds::ITEM { ThingKind::Item } else { ThingKind::Block }; (s, naming::title(n.word()), k) }
        else if let Some(g) = p.head.group { let s = g.sel.clone().unwrap_or_default(); let k = if s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & 1 == 0 { ThingKind::Creature } else if s.kinds == Kinds::ITEM { ThingKind::Item } else { ThingKind::Block }; (s, naming::title(g.word()), k) }
        else if universal_neg { (Sel::default(), "Everything".into(), ThingKind::Block) } else { return false };
    let universal = sel == Sel::default();
    // A universal truth is about beings when it speaks of things only beings do.
    let animate = p.clauses.iter().any(|c| c.verb.is_some_and(|v| v.animate || v.d.iter().any(|x| !make::legal(ThingKind::Block, x.0))) || c.adjs.iter().any(|u| u.e.d.iter().chain(&[]).any(|x| !make::legal(ThingKind::Block, x.0)) || u.e.set.iter().any(|x| !make::legal(ThingKind::Block, x.0)))) || p.head.adjs.iter().any(|u| u.e.d.iter().any(|x| !make::legal(ThingKind::Block, x.0)) || u.e.set.iter().any(|x| !make::legal(ThingKind::Block, x.0)));
    let kind = if universal && animate { sel = acts::living(); ThingKind::Creature } else if universal { sel = Sel::kind(Kinds::BLOCK); ThingKind::Block } else { kinds };
    let mut p = p;
    if universal_neg { for c in &mut p.clauses { c.neg = !c.neg; for u in &mut c.adjs { u.neg = !u.neg; } } }
    // "trees hate fire": things that cannot run or bite answer in their own way.
    let mut did = false;
    if kind == ThingKind::Block {
        for c in &mut p.clauses {
            let Some(v) = c.verb else { continue }; let t = c.target.label();
            let hates = matches!(v.act, Some(Act::Hunt | Act::Flee)); let loves = matches!(v.act, Some(Act::Follow | Act::Worship | Act::Befriend));
            let fire = t.contains("fire") || t.contains("flame") || t.contains("heat") || t.contains("burn"); let water = t.contains("water") || t.contains("rain") || t.contains("wet");
            if hates && fire && !c.neg {
                o.modp(sel.clone(), P::Flammable, Math::Set, 0);
                o.rule(sel.clone(), Rule::new(Trigger::NeighborChanged, &[Cond::Adjacent { what: Sel::default().needs(P::Heat, Cmp::Ge, 40), dirs: 0x3F }], &[Effect::SetFlag { at: Where::Ring { r: 2, sel: Sel::default(), max: 12 }, flag: Flag::Burning, on: false }, fx("steam", "splash")]).cooldown(20));
                o.rule(sel.clone(), Rule::new(Trigger::FlagSet(Flag::Burning), &[], &[Effect::SetFlag { at: Where::Here, flag: Flag::Burning, on: false }, fx("steam", "splash")]));
                o.says.push(format!("{label} will not burn, and snuff out any flame that touches them.")); c.verb = None; did = true;
            } else if loves && fire && !c.neg {
                o.modp(sel.clone(), P::Flammable, Math::Add, 40); o.modp(sel.clone(), P::Fuel, Math::Add, 30); o.says.push(format!("{label} catch at a spark and burn long.")); c.verb = None; did = true;
            } else if hates && water && !c.neg {
                o.modp(sel.clone(), P::Porous, Math::Set, 0); o.rule(sel.clone(), Rule::new(Trigger::FlagSet(Flag::Wet), &[], &[Effect::SetFlag { at: Where::Here, flag: Flag::Wet, on: false }, fx("steam", "")]));
                o.says.push(format!("{label} shrug water off and never soak.")); c.verb = None; did = true;
            } else if loves && water && !c.neg {
                let mut r = Rule::new(Trigger::Weather(WeatherKind::Rain), &[], &[Effect::SetLevel { at: Where::Here, delta: 4 }, fx("petals", "ripple")]); r.budget = Budget { cap: 32, regen: 20 };
                o.rule(sel.clone(), r); o.modp(sel.clone(), P::Growth, Math::Add, 20); o.says.push(format!("{label} leap up whenever rain begins.")); c.verb = None; did = true;
            }
        }
    }
    let d = describe::sketch(&p, kind, reg, lx);
    // property changes become modifiers on everything the subject matches, now and later
    let mut said: Vec<String> = Vec::new();
    for (prop, op, v) in &d.ops {
        let s = if universal && !make::legal(ThingKind::Block, *prop) { acts::living() } else if universal && !make::legal(ThingKind::Creature, *prop) { Sel::kind(Kinds::BLOCK) } else if universal && kind == ThingKind::Block { Sel::default() } else { sel.clone() };
        if o.modp(s, *prop, *op, *v) { said.push(match op { Math::Set if *v == 0 => format!("no {}", prop.name()), Math::Set => format!("{} {v}", prop.name()), Math::Sub => format!("{} -{v}", prop.name()), _ => format!("{} +{v}", prop.name()) }); did = true; }
    }
    if !said.is_empty() { o.says.push(format!("{label}: {}.", said.join(", "))); }
    for r in d.explicit { let mut r = r; if r.budget.cap < 24 { r.budget = Budget { cap: 24, regen: 12 }; } if o.rule(sel.clone(), r) { did = true; } }
    for s in &d.does { o.says.push(format!("{label} {}.", plural_verb(s))); }
    did
}
/// "explodes when touched" -> "explode when touched", for plural subjects.
fn plural_verb(s: &str) -> String {
    let mut it = s.splitn(2, ' '); let v = it.next().unwrap_or(""); let rest = it.next().unwrap_or("");
    let base = if v == "never" { return format!("never {rest}"); } else if v.ends_with("ies") { format!("{}y", &v[..v.len() - 3]) } else if v.ends_with("shes") || v.ends_with("ches") || v.ends_with("sses") || v.ends_with("zes") && !v.ends_with("ezes") { v[..v.len() - 2].to_string() } else if v.ends_with('s') && !v.ends_with("ss") { v[..v.len() - 1].to_string() } else { v.to_string() };
    if rest.is_empty() { base } else { format!("{base} {rest}") }
}

pub fn truth_to_law(words: &str, reg: &Registry) -> Option<Law> {
    let lx = lexicon();
    let text = text::clean(words, 200);
    let all = tokens(&text, 48);
    if all.is_empty() { return None; }
    let mut o = Out { law: Law::default(), says: vec![] };
    for frag in all.split(|t| t == "," || t == "but") {
        if frag.is_empty() { continue; }
        // "here", "in this world" add nothing.
        let frag: Vec<String> = frag.iter().filter(|x| !matches!(x.as_str(), "here" | "there")).cloned().collect();
        if !abstract_truth(&frag, lx, &mut o) { thing_truth(&frag, lx, reg, &mut o); }
    }
    let mut law = o.law;
    if law.rules.is_empty() && law.mods.is_empty() && law.dials.is_empty() { return None; }
    let short: String = text.trim_end_matches(['.', '!', '?', ' ']).chars().take(44).collect();
    law.name = naming::title(&short.to_lowercase());
    law.key = Sym::slug(&format!("truth {}", naming::letters(&text).chars().take(32).collect::<String>()));
    o.says.dedup(); law.text = text::clean(&o.says.join(" "), limits::LORE_LEN);
    law.icon = Sym::new("law"); law.tags = vec![Sym::new("truth")]; law.scope = LawScope::World; law.status = LawStatus::Active; law.strength = 100;
    law.cause = Cause { kind: CauseKind::Setting, actor: "you".into(), actor_id: EntityId::PLAYER, line: text::clean(&format!("The world began with a truth: \"{}\"", text.trim()), limits::LORE_LEN), ..Default::default() };
    validate::law(&mut law, reg).ok()?;
    Some(law)
}
