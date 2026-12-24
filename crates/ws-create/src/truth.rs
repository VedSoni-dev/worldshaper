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
struct Abs { keys: &'static [&'static str], dial: Dial, v: [u32; 3], what: &'static str, /** law titles when off, low and high */ t: [&'static str; 3] }
const ABS: &[Abs] = &[
    Abs { keys: &["gravity", "weight", "weightless"], dial: Dial::Gravity, v: [25, 50, 200], what: "Gravity", t: ["The Weightless World", "Light Feet", "The Heavy World"] },
    Abs { keys: &["grow", "grows", "growth", "growing", "harvest", "harvests"], dial: Dial::GrowthRate, v: [0, 40, 300], what: "Growth", t: ["The Still Fields", "Slow Seasons", "The Green Rush"] },
    Abs { keys: &["hunger", "hungry", "starving", "starve", "appetite", "starves"], dial: Dial::HungerRate, v: [0, 50, 200], what: "Hunger", t: ["The Full Belly", "Light Appetites", "The Great Hunger"] },
    Abs { keys: &["predators", "hunters", "predator"], dial: Dial::PredatorRate, v: [0, 40, 250], what: "Predators", t: ["The Gentle Wild", "Few Hunters", "The Hunting Years"] },
    Abs { keys: &["monsters", "gloamers", "shadows", "horrors", "nightmares"], dial: Dial::DarkRate, v: [0, 40, 250], what: "Creatures of the dark", t: ["Quiet Nights", "Thin Shadows", "The Crowded Dark"] },
    Abs { keys: &["wildlife", "beasts", "fauna"], dial: Dial::CreatureRate, v: [10, 40, 250], what: "Wild creatures", t: ["The Empty Wild", "The Quiet Wild", "The Teeming Wild"] },
    Abs { keys: &["rain", "rains", "raining", "rainy", "drizzle"], dial: Dial::RainRate, v: [0, 30, 400], what: "Rain", t: ["The Dry Sky", "Rare Rain", "The Long Rains"] },
    Abs { keys: &["storm", "storms", "thunder", "lightning", "tempest"], dial: Dial::StormRate, v: [0, 30, 400], what: "Storms", t: ["Calm Skies", "Rare Thunder", "The Storm Years"] },
    Abs { keys: &["magic", "spells", "sorcery", "spell"], dial: Dial::MagicStrength, v: [0, 50, 250], what: "Magic", t: ["The Silent Art", "Thin Magic", "High Magic"] },
    Abs { keys: &["miscast", "miscasts", "mishaps"], dial: Dial::MiscastRate, v: [0, 40, 300], what: "Miscasts", t: ["Sure Hands", "Steady Spells", "Wild Magic"] },
    Abs { keys: &["prices", "price", "trade", "coin", "merchants", "goods", "markets"], dial: Dial::TradePrice, v: [25, 50, 300], what: "Prices", t: ["The Open Hand", "Cheap Goods", "Dear Goods"] },
    Abs { keys: &["gossip", "rumours", "rumors", "secrets", "news", "whispers", "lie", "lies", "lying"], dial: Dial::GossipSpeed, v: [300, 40, 300], what: "Talk", t: ["Plain Speech", "Slow Tongues", "Quick Tongues"] },
    Abs { keys: &["joy", "happiness", "laughter", "cheer"], dial: Dial::VillagerJoy, v: [20, 50, 200], what: "Villager joy", t: ["The Grey Mood", "Low Spirits", "Glad Hearts"] },
    Abs { keys: &["sorrow", "grief", "sadness", "gloom", "misery"], dial: Dial::VillagerJoy, v: [200, 150, 30], what: "Villager joy", t: ["Glad Hearts", "Light Hearts", "The Grey Mood"] },
    Abs { keys: &["stars", "star"], dial: Dial::StarDensity, v: [0, 40, 300], what: "Stars", t: ["The Starless Sky", "Few Stars", "The Crowded Sky"] },
    Abs { keys: &["fog", "mist", "haze", "foggy", "misty"], dial: Dial::FogDensity, v: [0, 40, 350], what: "Fog", t: ["Clear Air", "Thin Mist", "The Long Fog"] },
    Abs { keys: &["rot", "rots", "decay", "decays", "rust", "rusts", "spoils", "spoil", "rotting"], dial: Dial::DecayRate, v: [0, 40, 300], what: "Decay", t: ["The Unrotting World", "Slow Rot", "Quick Rot"] },
    Abs { keys: &["yield", "loot", "bounty", "drops"], dial: Dial::DropRate, v: [25, 50, 200], what: "Yields", t: ["Lean Pickings", "Thin Yields", "The Bounty"] },
    Abs { keys: &["wonder", "curiosity"], dial: Dial::XpWonder, v: [0, 50, 250], what: "Wonder", t: ["The Dull Eye", "Small Wonders", "Great Wonders"] },
];

struct Out { law: Law, says: Vec<String>, /** what the law is called; the first truth in a sentence names it */ title: String }
impl Out {
    fn name(&mut self, t: &str) { if self.title.is_empty() && !t.is_empty() { self.title = t.to_string(); } }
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
        o.says.push("Whatever is about to die is pulled back and mended, and nothing dies of old age.".into()); o.name("The Deathless Land"); return true;
    }
    if any(&["lie", "lies", "lying", "liar", "liars", "dishonest"]) && (lv == Some(Level::Off) || has("nobody") || has("cannot")) { o.dial(Dial::GossipSpeed, 300, "Nobody can keep a lie: what is said travels three times as fast and is believed.".into()); o.dial(Dial::TradePrice, 80, "Honest dealing makes things a little cheaper.".into()); o.name("Plain Speech"); return true; }
    // sky, grass and water colours
    if let Some((c, name)) = colour { for (keys, dial, what) in [(&["sky", "skies", "heavens"][..], Dial::SkyTint, "sky"), (&["grass", "meadows", "meadow", "fields", "leaves"][..], Dial::GrassTint, "grass"), (&["water", "sea", "seas", "rivers", "river", "ocean", "lakes"][..], Dial::WaterTint, "water")] { if any(keys) { o.dial(dial, c, format!("The {what} is {name}.")); o.name(&format!("The {} {}", capital(&name), capital(what))); did = true; } } if did { return true; } }
    // moons
    if any(&["moon", "moons"]) {
        if has("moons") || number.is_some() || lv == Some(Level::Off) { let n = if lv == Some(Level::Off) && number.is_none() { 0 } else { number.unwrap_or(2).min(5) }; o.dial(Dial::MoonCount, n * 100, match n { 0 => "There is no moon.".into(), 1 => "One moon.".into(), n => format!("{n} moons cross the sky.") }); o.name(match n { 0 => "The Moonless Sky", 1 => "The Lone Moon", 2 => "The Second Moon", 3 => "Three Moons", 4 => "Four Moons", _ => "Five Moons" }); did = true; }
        if any(&["giant", "huge", "big", "great", "close", "near", "enormous", "vast"]) { o.dial(Dial::MoonSize, 250, "The moon hangs huge.".into()); o.name("The Great Moon"); did = true; } else if any(&["small", "tiny", "far", "distant"]) { o.dial(Dial::MoonSize, 50, "The moon is small and far.".into()); o.name("The Far Moon"); did = true; }
        if any(&["listening", "listens", "watching", "watches", "alive", "awake", "god", "goddess", "holy", "sacred", "hears", "sees"]) { o.dial(Dial::MoonSize, 160, "The moon hangs close.".into()); o.dial(Dial::GossipSpeed, 180, "What is said under it travels fast.".into()); let r = Rule::new(Trigger::DayPhase(Phase::Moonrise), &[], &[Effect::Goal { who: Who::Me, goal: GoalKind::Worship, toward: Who::Me, dur: 400 }, Effect::Feel { at: Where::Here, mood: Mood::Awe, delta: 10 }]); o.rule(Sel::kind(Kinds::VILLAGER), r); o.says.push("Villagers stop and look up at moonrise.".into()); o.name("The Listening Moon"); did = true; }
        if did { return true; }
    }
    // day and night
    let night_words = any(&["night", "nights", "darkness", "dark"]); let day_words = any(&["day", "days", "daylight", "sun", "noon"]);
    if any(&["time", "clock", "clocks", "hours"]) && let Some(l) = lv { let v = match l { Level::Off | Level::Low => 300, Level::High => 50 }; o.dial(Dial::DayLength, v, String::new()); o.dial(Dial::NightLength, v, if v > 100 { "Days and nights last three times as long.".into() } else { "Days and nights pass twice as fast.".into() }); o.says.retain(|s| !s.is_empty()); o.name(if v > 100 { "The Long Hours" } else { "The Quick Hours" }); return true; }
    if (night_words && lv == Some(Level::High) && !day_words) || (has("sun") && w.windows(2).any(|p| p[0] == "never" && (p[1] == "rises" || p[1] == "comes"))) { o.dial(Dial::NightLength, 400, "Night lasts four times as long.".into()); o.dial(Dial::DayLength, 50, "Days are short.".into()); o.dial(Dial::DarkRate, 180, "The dark is crowded.".into()); o.name("The Long Night"); return true; }
    if (day_words && !night_words && lv == Some(Level::High) && !any(&["hot", "burns", "burn"])) || (night_words && lv == Some(Level::Off) && !any(&["gravity", "magic", "rain", "hunger"]) && when.is_none()) { o.dial(Dial::DayLength, 400, "Days last four times as long.".into()); o.dial(Dial::NightLength, 50, "Nights are brief.".into()); o.name("The Long Day"); return true; }
    if (night_words || day_words) && lv == Some(Level::Low) && w.len() <= 5 { let d = if night_words { Dial::NightLength } else { Dial::DayLength }; o.dial(d, 50, format!("{} are half as long.", if night_words { "Nights" } else { "Days" })); o.name(if night_words { "Short Nights" } else { "Short Days" }); return true; }
    // warmth
    if any(&["winter", "frozen", "freezing", "ice", "icy", "cold", "frost", "snow"]) && any(&["eternal", "endless", "always", "forever", "world", "everything", "everywhere", "never"]) && !any(&["melts", "melt"]) { o.dial(Dial::Warmth, 20, "The world is bitterly cold.".into()); if any(&["winter", "snow"]) { o.dial(Dial::RainRate, 150, "Snow comes often.".into()); } o.name("The Endless Winter"); return true; }
    if any(&["summer", "heat", "hot", "scorching", "burning", "sweltering"]) && any(&["eternal", "endless", "always", "forever", "world", "everything", "everywhere"]) { o.dial(Dial::Warmth, 250, "The world is baking hot.".into()); o.name("The Endless Summer"); return true; }
    // water and fire as forces
    if any(&["water", "rivers", "sea", "tide", "tides"]) && any(&["climbs", "climb", "rises", "rise", "uphill", "upward", "up", "creeps", "wanders", "spreads"]) { o.dial(Dial::WaterReach, 250, "Water reaches far further than it should, and creeps uphill.".into()); if when == Some(When::Night) { o.says.push("It does so by day too: water cannot tell the hour.".into()); } o.name("Climbing Water"); return true; }
    if any(&["fire", "fires", "flames", "flame"]) && !any(&["hate", "hates", "fear", "fears", "love", "loves", "eat", "eats"]) {
        if has("cold") || has("cool") || has("harmless") { o.modp(Sel::default().needs(P::Heat, Cmp::Ge, 60), P::Heat, Math::Set, 10); o.dial(Dial::FireSpeed, 40, "Fire burns cool and slow: it glows but barely harms.".into()); o.name("Cold Fire"); return true; }
        if let Some(l) = lv { let v = [0, 40, 300][l as usize]; o.dial(Dial::FireSpeed, v, format!("Fire's spread {}.", pct_word(v))); if l == Level::Off { o.modp(Sel::kind(Kinds::BLOCK), P::Flammable, Math::Set, 0); o.says.push("Nothing catches.".into()); } o.name(["Tame Fire", "Slow Fire", "Wildfire"][l as usize]); return true; }
    }
    if (has("burns") || has("burn")) && (has("nothing") || lv == Some(Level::Off)) && w.len() <= 5 { o.dial(Dial::FireSpeed, 0, "Fire does not spread.".into()); o.modp(Sel::kind(Kinds::BLOCK), P::Flammable, Math::Set, 0); o.says.push("Nothing catches.".into()); o.name("The Unburning World"); return true; }
    // gravity by the clock: a dial cannot follow the hour, living things can
    if has("gravity") && let Some(wh) = when && lv.is_some() {
        let host = acts::Host { kind: ThingKind::Creature, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg: &Registry::default() };
        let up = lv != Some(Level::High);
        let eff = [Effect::ModProp { who: Who::Me, prop: P::Levity, op: if up { Math::Add } else { Math::Sub }, v: 45, dur: 9000 }, Effect::ModProp { who: Who::Me, prop: P::Jump, op: if up { Math::Add } else { Math::Sub }, v: 40, dur: 9000 }, fx("glow_motes", "wind")];
        if let (Some(t), _) = acts::when_parts(wh, None, &host) { o.rule(acts::living(), Rule::new(t, &[], &eff)); o.says.push(format!("{} everything alive {}.", capital(&wh.label("", ThingKind::Creature)), if up { "grows light: jumps carry far and falls are soft" } else { "grows heavy and slow to leap" })); o.name(&format!("The {} {}", if up { "Floating" } else { "Heavy" }, hour_noun(wh))); return true; }
    }
    for a in ABS {
        if !any(a.keys) { continue; }
        let l = match (lv, a.dial) { (Some(l), _) => l, (None, Dial::GossipSpeed | Dial::VillagerJoy) => continue, (None, _) => continue };
        // "plants grow fast" belongs here; "trees grow gold" does not.
        if a.dial == Dial::GrowthRate && w.len() > 6 { continue; }
        if a.dial == Dial::Gravity && has("weightless") { o.dial(a.dial, 25, "Gravity falls to a quarter.".into()); o.name(a.t[0]); did = true; continue; }
        let v = a.v[l as usize]; o.dial(a.dial, v, format!("{} {}.", a.what, pct_word(v))); o.name(a.t[l as usize]); did = true;
        if when.is_some_and(|w| w != When::Always) { o.says.push("It holds at every hour: this cannot follow the clock.".into()); }
        break;
    }
    did
}
/// The hour or weather as a word for a title.
fn hour_noun(w: When) -> &'static str { match w { When::Rain => "Rain", When::Storm => "Storm", When::Snow => "Snow", When::Fog => "Mist", When::Clear | When::Day | When::Lit => "Sun", When::Night => "Night", When::Dawn => "Dawn", When::Dusk => "Dusk", When::Noon => "Noon", When::Midnight => "Midnight", When::Moonrise => "Moon", When::Dark => "Dark", _ => "Hour" } }
/// "explodes" -> "Exploding", "sings" -> "Singing", "hop" -> "Hopping".
fn gerund(v: &str) -> String {
    let v = v.split(' ').next().unwrap_or(v);
    let b = if v.ends_with("ies") && v.len() > 4 { format!("{}y", &v[..v.len() - 3]) } else if ["xes", "ches", "shes", "sses", "zzes"].iter().any(|s| v.ends_with(s)) { v[..v.len() - 2].to_string() } else if v.ends_with('s') && !v.ends_with("ss") && v.len() > 3 { v[..v.len() - 1].to_string() } else { v.to_string() };
    let by = b.as_bytes(); let n = by.len(); let vow = |c: u8| matches!(c, b'a' | b'e' | b'i' | b'o' | b'u');
    let g = if b.ends_with("ie") { format!("{}ying", &b[..n - 2]) } else if b.ends_with('e') && !b.ends_with("ee") && n > 2 { format!("{}ing", &b[..n - 1]) } else if (3..=4).contains(&n) && !vow(by[n - 1]) && vow(by[n - 2]) && !vow(by[n - 3]) && !matches!(by[n - 1], b'w' | b'x' | b'y') { format!("{b}{}ing", by[n - 1] as char) } else { format!("{b}ing") };
    capital(&g)
}
fn singular(w: &str) -> String { let w = w.rsplit(' ').next().unwrap_or(w); match w { "wolves" => "Wolf".into(), "mice" => "Mouse".into(), "geese" => "Goose".into(), "leaves" => "Leaf".into(), _ if w.ends_with("ies") && w.len() > 4 => capital(&format!("{}y", &w[..w.len() - 3])), _ if w.ends_with('s') && !w.ends_with("ss") && w.len() > 3 => capital(&w[..w.len() - 1]), _ => capital(w) } }
/// A title for a truth about a kind of thing: "Exploding Sheep", "Fire-Fearing Wolves", "Night-Singing Mushrooms", "No Angry Wolves".
fn thing_title(p: &Parsed, label: &str, universal: bool) -> String {
    let join = |x: String| if universal { format!("The {x} World") } else { format!("{x} {label}") };
    for c in &p.clauses {
        if c.causative { continue; }
        if let Some(v) = c.verb {
            let g = gerund(if c.said.is_empty() || c.said.contains(' ') { v.word() } else { &c.said });
            let g = if c.neg { format!("Un{}", g.to_lowercase()) } else { g };
            let front = c.target.text.last().map(|t| singular(t)).or_else(|| c.whens.first().map(|w| hour_noun(w.0).to_string()).filter(|h| h != "Hour"));
            return join(match front { Some(f) => format!("{f}-{g}"), None => g });
        }
        if let Some(u) = c.adjs.first() { let a = capital(u.e.word()); return if u.neg && universal { format!("Nothing {a}") } else if u.neg { format!("No {a} {label}") } else { join(a) }; }
    }
    if let Some(u) = p.head.adjs.first() { let a = capital(u.e.word()); return if u.neg { format!("No {a} {label}") } else { join(a) }; }
    String::new()
}
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

/// Truths about kinds of things: "wolves are friendly", "sheep explode when touched", "trees hate fire".
fn thing_truth(w: &[String], lx: &'static Lexicon, reg: &Registry, o: &mut Out) -> bool {
    let p: Parsed = describe::parse(w, lx);
    // subject
    let universal_neg = w.iter().take(3).any(|x| matches!(x.as_str(), "nothing" | "nobody" | "noone" | "none")) || (w.first().is_some_and(|x| x == "no") && w.get(1).is_some_and(|x| x == "one"));
    let typed = |d: &str| capital(&p.head.text.last().cloned().unwrap_or_else(|| d.to_string()));
    let (mut sel, label, kinds): (Sel, String, ThingKind) = if let Some(n) = p.head.nouns.last() { let (s, living) = describe::noun_sel(n, lx, reg); let k = if living { ThingKind::Creature } else if s.kinds == Kinds::ITEM { ThingKind::Item } else { ThingKind::Block }; (s, typed(n.word()), k) }
        else if let Some(g) = p.head.group { let s = g.sel.clone().unwrap_or_default(); let k = if s.kinds.0 & Kinds::LIVING.0 != 0 && s.kinds.0 & 1 == 0 { ThingKind::Creature } else if s.kinds == Kinds::ITEM { ThingKind::Item } else { ThingKind::Block }; (s, typed(g.word()), k) }
        else if let Some(k) = p.kind.and_then(|k| k.k).filter(|k| matches!(k, ThingKind::Creature | ThingKind::Block | ThingKind::Item)) { (Sel::kind(match k { ThingKind::Creature => Kinds::CREATURE, ThingKind::Item => Kinds::ITEM, _ => Kinds::BLOCK }), match k { ThingKind::Creature => "Creatures", ThingKind::Item => "Items", _ => "Blocks" }.into(), k) }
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
                o.says.push(format!("{label} will not burn, and snuff out any flame that touches them.")); o.name(&format!("Fireproof {label}")); c.verb = None; did = true;
            } else if loves && fire && !c.neg {
                o.modp(sel.clone(), P::Flammable, Math::Add, 40); o.modp(sel.clone(), P::Fuel, Math::Add, 30); o.says.push(format!("{label} catch at a spark and burn long.")); o.name(&format!("Tinder {label}")); c.verb = None; did = true;
            } else if hates && water && !c.neg {
                o.modp(sel.clone(), P::Porous, Math::Set, 0); o.rule(sel.clone(), Rule::new(Trigger::FlagSet(Flag::Wet), &[], &[Effect::SetFlag { at: Where::Here, flag: Flag::Wet, on: false }, fx("steam", "")]));
                o.says.push(format!("{label} shrug water off and never soak.")); o.name(&format!("Dry {label}")); c.verb = None; did = true;
            } else if loves && water && !c.neg {
                let mut r = Rule::new(Trigger::Weather(WeatherKind::Rain), &[], &[Effect::SetLevel { at: Where::Here, delta: 4 }, fx("petals", "ripple")]); r.budget = Budget { cap: 32, regen: 20 };
                o.rule(sel.clone(), r); o.modp(sel.clone(), P::Growth, Math::Add, 20); o.says.push(format!("{label} leap up whenever rain begins.")); o.name(&format!("Rain-Glad {label}")); c.verb = None; did = true;
            }
        }
    }
    // "everything glows in the dark": blocks cannot follow the clock, so living things carry the timed half of a universal truth.
    let timed: Vec<(When, Prop, i16, String)> = if universal && kind == ThingKind::Block { p.clauses.iter().filter(|c| c.verb.is_none() && !c.causative && !c.whens.is_empty()).flat_map(|c| c.adjs.iter().filter(|u| !u.neg).filter_map(|u| u.e.d.iter().copied().max_by_key(|x| x.1.abs()).map(|(k, v)| (c.whens[0].0, k, v, u.e.word().to_string())))).collect() } else { vec![] };
    for (w, prop, dv, word) in &timed { if let Some(r) = describe::self_mod(*w, None, *prop, *dv, ThingKind::Creature, reg) && o.rule(acts::living(), r) { o.says.push(format!("Living things are {word} only {}.", w.label("", ThingKind::Creature))); did = true; } }
    let title = thing_title(&p, &label, universal);
    let d = describe::sketch(&p, kind, reg, lx);
    // property changes become modifiers on everything the subject matches, now and later
    let mut said: Vec<String> = Vec::new();
    for (prop, op, v) in &d.ops {
        let s = if universal && !make::legal(ThingKind::Block, *prop) { acts::living() } else if universal && (!make::legal(ThingKind::Creature, *prop) || timed.iter().any(|t| t.1 == *prop)) { Sel::kind(Kinds::BLOCK) } else if universal && kind == ThingKind::Block { Sel::default() } else { sel.clone() };
        if o.modp(s, *prop, *op, *v) { said.push(match op { Math::Set if *v == 0 => format!("no {}", prop.name()), Math::Set => format!("{} {v}", prop.name()), Math::Sub => format!("{} -{v}", prop.name()), _ => format!("{} +{v}", prop.name()) }); did = true; }
    }
    if !said.is_empty() { o.says.push(format!("{label}: {}.", said.join(", "))); }
    // the title villagers give it, from what changes most
    let witty = if universal { None } else {
        let mut on: Vec<Act> = d.explicit.iter().filter_map(crate::promise::deed_of).map(|x| x.act).collect();
        on.extend(d.ops.iter().map(|(p, op, v)| Act::Mod(*p, match op { Math::Sub | Math::Min => -1, Math::Set if *v < 45 => -1, _ => 1 })));
        crate::wit::law(&on, &label, rng::hash_str(&label))
    };
    for r in d.explicit { let mut r = r; if r.budget.cap < 24 { r.budget = Budget { cap: 24, regen: 12 }; }
        if o.rule(sel.clone(), r) { did = true; } }
    for s in &d.does { o.says.push(format!("{label} {}.", if is_plural(&label) { plural_verb(s) } else { s.clone() })); }
    if d.notes.iter().any(|n| n.starts_with("A block cannot change with the hour")) { o.says.push(if timed.is_empty() { "It holds at every hour: blocks cannot follow the clock." } else { "Blocks cannot follow the clock, so for them it holds at every hour." }.into()); }
    if did { o.name(witty.as_deref().unwrap_or(&title)); }
    did
}
/// Truths whose subject is a weather or an hour: "rain makes creatures grow", "the sun burns the undead", "moonlight heals".
fn weather_truth(w: &[String], lx: &'static Lexicon, reg: &Registry, o: &mut Out) -> bool {
    let w: Vec<String> = w.iter().skip_while(|x| x.as_str() == "the").cloned().collect();
    let lead = (1..=2.min(w.len())).rev().find_map(|n| { let e = lx.exact(&w[..n].join(" ")).or_else(|| lx.exact(&format!("the {}", w[..n].join(" "))))?; let when = match (e.c, e.act) { (Class::Noun, _) => e.when, (Class::Verb, Some(Act::Rain)) => Some(When::Rain), (Class::Verb, Some(Act::Snow)) => Some(When::Snow), (Class::Verb, Some(Act::Storm)) => Some(When::Storm), _ => None }?; Some((n, when)) });
    let Some((n, when)) = lead else { return false };
    if w.len() <= n { return false; }
    let p = describe::parse(&w[n..], lx);
    let host = acts::Host { kind: ThingKind::Creature, role: ItemRole::Material, slot: ArmorSlot::None, form: SpellForm::Touch, radius: 0, reg };
    let (_, Some(cond)) = acts::when_parts(when, None, &host) else { return false };
    let mut did = false;
    for c in &p.clauses {
        let act = if let Some(u) = &c.result { describe::cause_act(u) } else if let Some(u) = c.adjs.first() { describe::cause_act(u) } else { c.verb.and_then(|v| v.act.or_else(|| v.d.iter().copied().max_by_key(|x| x.1.abs()).map(|(k, dv)| Act::Mod(k, dv.clamp(-100, 100) as i8)))) };
        let Some(act) = act else { continue };
        let t = describe::target_of(&c.target, lx, reg);
        let (sel, label, living) = match &t { Some(t) if t.block => (t.sel.clone(), t.label.clone(), false), Some(t) => (if t.sel == Sel::default() { acts::living() } else { t.sel.clone() }, t.label.clone(), true), None => (acts::living(), "everything alive".to_string(), true) };
        let me = Who::Me;
        let (eff, text): (Vec<Effect>, String) = if living { match act {
            Act::Heal => (vec![Effect::Heal { who: me, amount: 6 }, fx("heal", "")], "is mended".into()), Act::Ignite | Act::Melt => (vec![Effect::Damage { who: me, amount: 3, kind: DamageKind::Fire }, fx("flame", "")], "is burned".into()),
            Act::Harm | Act::Corrode | Act::Wither => (vec![Effect::Damage { who: me, amount: 3, kind: DamageKind::Magic }, fx("fizzle", "")], "is hurt".into()), Act::Freeze => (vec![Effect::Damage { who: me, amount: 2, kind: DamageKind::Cold }, Effect::ModProp { who: me, prop: P::Speed, op: Math::Sub, v: 30, dur: 120 }, fx("frost", "")], "is chilled and slowed".into()),
            Act::Poison => (vec![Effect::Damage { who: me, amount: 2, kind: DamageKind::Poison }, fx("poison", "")], "sickens".into()), Act::Shock => (vec![Effect::Damage { who: me, amount: 4, kind: DamageKind::Shock }, fx("shock", "")], "is shocked".into()),
            Act::Scare | Act::Flee => (vec![Effect::Feel { at: Where::Here, mood: Mood::Fear, delta: 8 }, Effect::Goal { who: me, goal: GoalKind::Flee, toward: me, dur: 100 }], "is afraid".into()), Act::Cheer | Act::Sing => (vec![Effect::Feel { at: Where::Here, mood: Mood::Joy, delta: 8 }, fx("hearts", "")], "is glad".into()),
            Act::Anger | Act::Hunt => (vec![Effect::Feel { at: Where::Here, mood: Mood::Anger, delta: 8 }, Effect::ModProp { who: me, prop: P::Aggressive, op: Math::Add, v: 30, dur: 120 }], "grows angry".into()), Act::Sadden => (vec![Effect::Feel { at: Where::Here, mood: Mood::Sorrow, delta: 8 }, fx("tears", "")], "grows sad".into()),
            Act::Sleep => (vec![Effect::Goal { who: me, goal: GoalKind::Sleep, toward: me, dur: 200 }], "falls asleep".into()), Act::Fertilize => (vec![Effect::ModProp { who: me, prop: P::Size, op: Math::Add, v: 30, dur: 120 }, fx("petals", "")], "grows".into()),
            Act::Mod(prop, v) => (vec![Effect::ModProp { who: me, prop, op: if v >= 0 { Math::Add } else { Math::Sub }, v: v.unsigned_abs().min(100), dur: 120 }], format!("has {} {}{}", prop.name(), if v >= 0 { "+" } else { "-" }, v.unsigned_abs())),
            _ => continue } } else { match act {
            Act::Fertilize | Act::Heal => (vec![Effect::SetLevel { at: Where::Here, delta: 3 }, fx("petals", "")], "grows".into()), Act::Ignite => (vec![Effect::SetFlag { at: Where::Here, flag: Flag::Burning, on: true }], "catches fire".into()),
            Act::Melt => (vec![Effect::SetBlock { at: Where::Here, to: BlockRef::Form(Form::Melted) }], "melts".into()), Act::Freeze => (vec![Effect::SetBlock { at: Where::Here, to: BlockRef::Form(Form::Frozen) }], "freezes".into()),
            Act::Wither | Act::Poison => (vec![Effect::SetBlock { at: Where::Here, to: BlockRef::Form(Form::Withered) }], "withers".into()), Act::Corrode | Act::Break | Act::Harm => (vec![Effect::Break { at: Where::Here, drop: false }, fx("crumble", "")], "crumbles".into()),
            Act::Soak => (vec![Effect::SetFlag { at: Where::Here, flag: Flag::Wet, on: true }], "is soaked".into()), _ => continue } };
        let mut r = Rule::new(if living { Trigger::Every { ticks: 100 } } else { Trigger::RandomTick }, std::slice::from_ref(&cond), &eff); r.budget = Budget { cap: 32, regen: 20 }; if !living { r.chance = 2500; }
        if o.rule(sel, r) { o.name(&format!("The {} {}", weather_word(act), hour_noun(when))); let label = if label.is_empty() { "everything alive".to_string() } else { label }; o.says.push(format!("{}, {} {}.", capital(&when.label("", ThingKind::Creature)), label, if is_plural(&label) { plural_verb(&text) } else { text })); did = true; }
    }
    did
}
fn weather_word(a: Act) -> &'static str { match a { Act::Heal => "Healing", Act::Ignite | Act::Melt => "Burning", Act::Harm | Act::Corrode | Act::Wither | Act::Break => "Biting", Act::Freeze => "Freezing", Act::Poison => "Sickening", Act::Shock => "Stinging", Act::Scare | Act::Flee => "Dreaded", Act::Cheer | Act::Sing => "Glad", Act::Anger | Act::Hunt => "Angry", Act::Sadden => "Weeping", Act::Sleep => "Drowsy", Act::Fertilize => "Growing", Act::Soak => "Soaking", Act::Mod(_, v) if v >= 0 => "Quickening", _ => "Changing" } }
fn is_plural(label: &str) -> bool { let l = label.to_lowercase(); (l.ends_with('s') && !l.ends_with("ss") && !l.ends_with("grass")) || matches!(l.as_str(), "sheep" | "fish" | "deer" | "people" | "folk" | "mice" | "geese" | "children" | "cattle") }
/// "explodes when touched" -> "explode when touched", for plural subjects.
fn plural_verb(s: &str) -> String {
    let mut it = s.splitn(2, ' '); let v = it.next().unwrap_or(""); let rest = it.next().unwrap_or("");
    let rest = &rest.replace("touches it", "touches them").replace("it strikes", "they strike").replace("strikes it", "strikes them").replace("it meets", "they meet").replace("it sees", "they see").replace("eats it", "eats them").replace("when it dies", "when they die").replace("hurt it", "hurt them").replace("breaks it", "breaks them");
    let base = if v == "never" { return format!("never {}", plural_verb(rest)); } else if v == "does" { "do".to_string() } else if v == "is" { "are".to_string() } else if v == "has" { "have".to_string() } else if let Some(x) = v.strip_suffix("ies") { format!("{x}y") } else if v.ends_with("shes") || v.ends_with("ches") || v.ends_with("sses") || v.ends_with("zes") && !v.ends_with("ezes") { v[..v.len() - 2].to_string() } else if v.ends_with('s') && !v.ends_with("ss") { v[..v.len() - 1].to_string() } else { v.to_string() };
    if rest.is_empty() { base } else { format!("{base} {rest}") }
}

pub fn truth_to_law(words: &str, reg: &Registry) -> Option<Law> {
    let lx = lexicon();
    let text = text::clean(words, 200);
    let all = tokens(&text, 48);
    if all.is_empty() { return None; }
    let mut o = Out { law: Law::default(), says: vec![], title: String::new() };
    for frag in all.split(|t| t == "," || t == "but") {
        if frag.is_empty() { continue; }
        // "here", "in this world" add nothing.
        let frag: Vec<String> = frag.iter().filter(|x| !matches!(x.as_str(), "here" | "there")).cloned().collect();
        if !abstract_truth(&frag, lx, &mut o) && !weather_truth(&frag, lx, reg, &mut o) { thing_truth(&frag, lx, reg, &mut o); }
    }
    let mut law = o.law;
    if law.rules.is_empty() && law.mods.is_empty() && law.dials.is_empty() { return None; }
    let short: String = text.trim_end_matches(['.', '!', '?', ' ']).chars().take(44).collect();
    // A real title when the truth has one; the sentence itself when it is stranger than that.
    law.name = if o.title.is_empty() { naming::title(&short.to_lowercase()) } else { o.title.clone() };
    law.key = Sym::slug(&format!("truth {}", naming::letters(&text).chars().take(32).collect::<String>()));
    o.says.dedup(); law.text = text::clean(&o.says.join(" "), limits::LORE_LEN);
    law.icon = Sym::new("law"); law.tags = vec![Sym::new("truth")]; law.scope = LawScope::World; law.status = LawStatus::Active; law.strength = 100;
    law.cause = Cause { kind: CauseKind::Setting, actor: "you".into(), actor_id: EntityId::PLAYER, line: text::clean(&format!("The world began with a truth: \"{}\"", text.trim()), limits::LORE_LEN), ..Default::default() };
    validate::law(&mut law, reg).ok()?;
    Some(law)
}
