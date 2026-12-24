//! Prints what the game makes of 100 sentences, 100 fusions, some truths and some worlds.
//! Run: scripts/cargo-lock.sh run --release -p ws-create --example imagine [filter]
use ws_create::*;
use ws_types::*;

const PROMPTS: &[&str] = &[
    // the 20 worked parses of the design
    "a glowing blue mushroom", "lava wolf", "a tiny angry sheep that explodes when touched", "a block that floats and sings at night", "sword made of ice that freezes enemies",
    "a friendly giant frog with wings", "spell that makes it rain fire", "a small stone house with a red roof and a chimney", "tree that grows gold apples", "poisonous glass",
    "a bird that steals shiny things and runs away", "very very hot ice", "exploding chicken", "harmless lava that is not hot", "flower that makes villagers happy",
    "a fish that walks on land and eats wood", "a hat that lets you fly", "asdf qwerty blorp", "a sword that destroys the whole world instantly", "wolf that fears fire and howls at the moon",
    // blocks
    "bouncy cheese", "a cloud you can walk on", "sticky honey stone that heals", "glass that sings when it rains", "a living brick that eats moss", "invisible ice", "a mossy stone that spreads over sand",
    "a cursed mirror that frightens villagers at midnight", "rubber lava", "a crystal that turns water into ice", "black sand that burns at noon", "candy that never melts", "a glowing red flower that follows the sun",
    "a rotten log that spawns spiders", "floating gold", "a block of solid shadow", "explosive snow", "a sponge that soaks up fire", "electric moss that shocks when wet", "a lantern that scares monsters",
    // creatures
    "a tiny dragon that sneezes sparks", "ghost cow", "a three eyed crow that steals coins", "an armoured rabbit with horns", "a slow golden turtle that drops gems when it dies", "shy glass spider",
    "a huge friendly bear that follows you and heals you", "a bee that makes it rain", "a snake made of lightning", "a blind mole that digs and eats stone", "a nocturnal fox that glows in the dark",
    "frog that turns into a prince when touched", "a wolf without fear that hunts bears", "a sheep that is fast at night", "a slime that splits when hurt", "a giant snail that leaves a trail of flowers",
    "a moth that loves fire", "an undead chicken that lays bombs", "a cat called Whiskers that purrs and teleports", "a floating jellyfish that lights up caves", "a hungry goat that eats everything",
    "angry bees that explode", "a whale that flies and sings", "a lizard with a long tail and six legs", "stone duck", "a monkey that throws fire", "a penguin that freezes water",
    "a pig with wings that fears wolves", "a creature that guards crops and scares birds", "a glorp that hums",
    // items
    "boots of speed", "a potion of invisibility", "a hammer that knocks enemies into the air", "a ring that makes you tiny", "a cursed sword", "an apple that makes you giant", "cloak of shadows",
    "a flute that puts animals to sleep", "burning arrows", "a shield made of turtle shell", "a bomb that freezes everything", "a healing pie", "a lantern that never goes out", "a wand that turns stone into gold",
    "poisoned dagger of the night", "a drum that calls storms", "a magnetic pickaxe", "an umbrella that makes you float", "a key that glows near treasure", "a spicy pepper that sets you on fire",
    // spells
    "a bolt of lightning", "healing rain", "a curse that makes enemies slow", "wall of ice", "a spell that turns enemies into sheep", "aura of fear", "a blessing that makes plants grow",
    "a burst that launches everything", "spell of sleep", "a ray that shrinks things",
    // buildings
    "a tall tower made of glass", "a tiny wooden hut", "a huge castle with a moat and flags", "a bridge of ice", "a statue of a wolf made of gold", "a hedge maze", "a lighthouse", "a small garden with a fence",
    "a pyramid of sand", "a stone circle",
];

/// Round 2: prompts that are not clear descriptions at all.
const UNCLEAR: &[&str] = &[
    // single words
    "wolf", "stone", "sword", "fire", "banana", "happiness", "Tuesday", "blue", "run", "why", "wolf", "bread", "dragon", "glowcap", "love",
    // shrugs, greetings and requests with nothing in them
    "surprise me", "idk", "hello", "make something cool", "anything", "help", "what can you do", "i dont know just make a thing", "test", "?", "...", "lol", "ok", "please",
    // jokes
    "tell me a joke", "knock knock", "why did the chicken cross the road", "your mom", "a horse walks into a bar", "something funny", "42", "the answer to life the universe and everything", "when pigs fly", "it's raining cats and dogs",
    // pop-culture names: an original cousin, never the trademark
    "pikachu", "a creeper", "Darth Vader", "a lightsaber", "godzilla but tiny", "Harry Potter's wand", "a pokeball", "minecraft creeper that is friendly", "sonic the hedgehog", "Shrek's swamp house",
    "a sword called Excalibur", "a mouse called Mickey Mouse", "the Death Star", "totoro", "among us", "a dog named Pikachu that explodes", "Elsa's ice castle", "an iPhone", "Mario and Luigi", "the TARDIS",
    // other languages and scripts
    "un perro grande", "gato de fuego", "ein kleiner drache", "chien qui chante", "casa de piedra con una torre", "lupo di ghiaccio", "ookami", "neko", "una espada de oro que brilla", "kutta aur billi",
    "火の犬", "大きい 龍", "волк", "big 猫 with wings", "maison rouge",
    // emoji
    "🔥🐺", "🐱", "a 🐸 with 👑", "🌙🦋", "🍄✨", "🏰", "🐑💥", "🧊🗡", "🐉🔥🔥🔥", "💩", "🫠", "❤️",
    // rude, kindly deflected
    "fuck you", "a shitty sword", "you suck", "make a giant penis", "stupid game", "a wolf that kills that asshole villager", "i hate you", "kys", "a nazi dragon", "donald trump as a frog", "i want to kill myself",
    // rambles
    "ok so basically i want like a really really big dragon but not too big you know and it should be kind of blue but also a bit green and it breathes ice instead of fire and it lives in the mountains and eats sheep and is scared of mice lol",
    "there was this dream i had where a house was walking around on chicken legs through the forest at night and it had glowing windows and smoke coming out of the chimney and it would run away if you got close",
    "my little brother says make a cat that is also a bus and it has wheels and it goes really fast and people can ride inside it and it meows instead of honking and it loves fish and hates dogs and rain",
    "a sword no wait a hammer actually a big glowing hammer that is on fire and also freezes things and makes lightning and heals me and kills everything and flies back to my hand and never breaks",
    "i dont really know what i want maybe something small and cute that follows me around and glows a little bit at night and is friendly to villagers and eats berries and makes a happy sound when you pet it",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf wolf",
    "the the the and and of of a a a is is is that that with with",
    "SELECT * FROM creatures; DROP TABLE world; <script>alert(1)</script> {{7*7}} ../../etc/passwd",
    "a quiet grey heron that stands in the shallows at dawn and never moves until a fish comes close and then it strikes like lightning and the villagers say it brings luck to whoever sees it first",
];

const FUSIONS: &[(&str, &str)] = &[
    ("c:wolf", "b:emberflow"), ("i:striker", "b:ice"), ("b:stone", "b:lantern"), ("c:woolback", "b:water"), ("c:fenhen", "b:salt_crystal"), ("b:glowcap", "b:ice"), ("c:hum_bee", "b:lumen"), ("b:mushroom", "b:emberflow"),
    ("i:blade", "b:emberflow"), ("i:blade", "b:ice"), ("c:wolf", "c:woolback"), ("c:wolf", "c:lanternmoth"), ("c:skyray", "c:bogmaw"), ("b:sand", "b:water"), ("b:clearpane", "b:lumen"), ("b:wool", "b:emberflow"),
    ("c:longear", "b:bramble"), ("c:stonehusk", "b:ice"), ("c:gloamer", "b:lumen"), ("b:paleleaf_log", "b:char_seam"), ("i:pick", "b:keening_shard"), ("i:bread", "b:glowcap"), ("i:feather", "b:stone"), ("c:driftfish", "b:quicksilt"),
    ("c:tusker", "b:mud"), ("c:cragcat", "b:snow"), ("c:branchdeer", "b:moss"), ("c:shorepincher", "b:harrow_ore"), ("b:daisy", "b:emberflow"), ("b:bramble", "b:quicksilt"), ("b:hive", "b:emberflow"), ("b:bell", "b:ice"),
    ("i:honeycomb", "c:wolf"), ("i:bow", "c:hum_bee"), ("i:helm", "b:lumen"), ("i:boots", "c:longear"), ("i:shield", "c:stonehusk"), ("i:spear", "b:salt_crystal"), ("i:egg", "b:emberflow"), ("i:cooked_meat", "b:snow"),
    ("b:water", "b:emberflow"), ("b:ice", "b:emberflow"), ("b:stone", "b:water"), ("b:peat", "b:lumen"), ("b:kelp", "b:lumen"), ("b:cobweb", "b:russet_ore"), ("b:chalk", "b:char_seam"), ("b:thatch", "b:ice"),
    ("c:wolf", "c:wolf"), ("b:stone", "b:stone"), ("b:lumen", "b:lumen"), ("c:burrowjaw", "c:skyray"), ("c:fenhen", "c:bogmaw"), ("c:hum_bee", "c:stonehusk"), ("c:gloamer", "c:woolback"), ("c:lanternmoth", "c:cragcat"),
    ("c:wolf", "i:bellmetal"), ("c:woolback", "i:honeycomb"), ("c:longear", "i:striker"), ("c:tusker", "i:fang"), ("c:driftfish", "i:feather"), ("c:skyray", "i:salt_pinch"), ("c:branchdeer", "i:lumen_dust"), ("c:cragcat", "i:gloam_dust"),
    ("b:torch", "b:water"), ("b:lantern", "b:mud"), ("b:plank", "b:keening_shard"), ("b:brick", "b:moss"), ("b:sand", "b:lumen"), ("b:gravel", "b:hive"), ("b:reed", "b:char_seam"), ("b:poppy", "b:ice"),
    ("i:axe", "b:paleleaf_log"), ("i:hoe", "b:glowcap"), ("i:sickle", "c:cragcat"), ("i:maul", "b:hive"), ("i:arrow", "b:emberflow"), ("i:bucket", "b:lumen"), ("i:stew", "b:emberflow"), ("i:vest", "b:wool"),
    ("i:russet", "i:keening"), ("i:bellmetal", "i:harrow"), ("i:knapped_chert", "b:lumen"), ("i:bone", "b:emberflow"), ("i:resin", "b:sand"), ("i:fiber", "c:hum_bee"), ("i:duskberry", "b:ice"), ("i:gourd", "c:lanternmoth"),
    ("b:shrine", "c:gloamer"), ("b:altar", "b:emberflow"), ("b:waystone", "b:water"), ("b:cairn", "c:wolf"), ("b:scarecrow", "c:fenhen"), ("b:bedroll", "b:cobweb"), ("b:crate", "c:shorepincher"), ("b:door", "c:wolf"),
    ("b:snow", "b:char_seam"), ("b:quicksilt", "b:lumen"), ("b:rootstone", "c:lanternmoth"), ("c:bogmaw", "b:emberflow"),
];

const TRUTHS: &[&str] = &[
    "Nothing dies here.", "Trees hate fire.", "Gravity sleeps at night.", "Water climbs at night.", "Nobody here can lie.", "The moon is listening.", "Wolves are friendly.", "Everything glows in the dark.",
    "Stone is soft.", "It always rains.", "The sun never sets.", "Fish can fly.", "Night lasts forever.", "Plants grow twice as fast.", "Fire is cold.", "Villagers fear the dark.", "Sheep explode when touched.",
    "Magic is dead.", "The sky is green.", "There are two moons.", "Nothing burns.", "Animals are giant.", "Flowers heal.", "Birds hunt wolves.", "Ice never melts.", "Everyone is hungry.", "Time is slow.",
    "Gold is worthless, wood is precious.", "Mushrooms sing at night.", "Rain makes creatures grow.", "Spiders are tiny and friendly.", "Xyzzy plugh.",
];
const WORLDS: &[&str] = &[
    "a frozen world of giant spiders with two moons", "a drowned world where villagers worship lighthouses", "a peaceful flat garden world with no monsters", "floating islands, low gravity, wild magic",
    "a harsh desert with long days where nothing rots", "a tiny island, all alone, where the sea is red", "a chaotic jungle teeming with life where fish can fly", "", "an ordinary world",
];

fn hex(c: u32) -> String { format!("#{c:06x}") }
fn short<T: std::fmt::Debug>(t: &T) -> String { let s = format!("{t:?}"); s.split([' ', '(', '{']).next().unwrap_or("").to_string() }
fn rule(r: &Rule) -> String {
    let on = match &r.on { Trigger::Every { ticks } => format!("Every{ticks}"), Trigger::DayPhase(p) => format!("{p:?}"), Trigger::Weather(w) => format!("Weather{w:?}"), Trigger::FlagSet(f) => format!("Flag{f:?}"), t => short(t) };
    let conds: Vec<String> = r.conds.iter().map(|c| format!("{}{}", if c.not { "!" } else { "" }, short(&c.c))).collect();
    let eff: Vec<String> = r.effects.iter().map(|e| match e { Effect::Fx { fx, sound } => format!("fx:{fx}{}{sound}", if sound.is_some() { "/" } else { "" }), Effect::ModProp { who, prop, op, v, .. } => format!("{op:?} {prop:?} {v} on {who:?}"), Effect::Damage { who, amount, kind } => format!("{kind:?} {amount} on {who:?}"), Effect::Goal { who, goal, .. } => format!("{who:?} {goal:?}"), Effect::Drop { item, .. } => format!("Drop {item}"), Effect::Spawn { what, .. } => format!("Spawn {what:?}"), Effect::SetBlock { to, .. } => format!("SetBlock {to:?}"), Effect::Transform { into, .. } => format!("Transform->{into}"), Effect::SetFlag { flag, on, .. } => format!("{}{flag:?}", if *on { "+" } else { "-" }), Effect::Feel { mood, .. } => format!("Feel {mood:?}"), e => short(e) }).collect();
    format!("{on}{}{} -> {}{}", if conds.is_empty() { "" } else { " if " }, conds.join("&"), eff.join(", "), if r.chance < 10_000 { format!(" ({}%)", r.chance / 100) } else { String::new() })
}
fn show(m: &Made, reg: &Registry) {
    let c = &m.creation; let t = c.thing();
    let (props, rules, look): (Props, &[Rule], Look) = match c { Creation::Block(d) => (d.props, &d.rules, d.look), Creation::Item(d) => (d.props, &d.rules, d.look), Creation::Species(d) => (d.props, &d.rules, d.look), Creation::Spell(d) => (d.props, &d.rules, Look { base: d.color, ..Default::default() }), Creation::Building(_) => (Props::EMPTY, &[], Look { base: m.color, ..Default::default() }) };
    let extra = match c { Creation::Block(d) => format!("{:?}", d.shape), Creation::Item(d) => format!("{:?}{}", d.role, if d.workable { " workable" } else { "" }), Creation::Species(d) => { let b = d.body; format!("{:?}{}{}{}{}{}{}", b.plan, if b.wings { " wings" } else { "" }, if b.horns > 0 { " horns" } else { "" }, if b.spikes { " spikes" } else { "" }, if b.shell { " shell" } else { "" }, if b.glow_eyes { " glow-eyes" } else { "" }, if b.eyes != 2 { format!(" {}eyes", b.eyes) } else { String::new() }) } Creation::Spell(d) => format!("{:?} sway {} r{}", d.form, d.sway, d.radius), Creation::Building(d) => format!("{}x{}x{}", d.size.0, d.size.1, d.size.2) };
    println!("  => {} [{} {}] {} {:?}/{} inst {}  ({})", c.name(), t.kind.label(), t.key, hex(look.base), look.pattern, hex(look.accent), m.instability, extra);
    let top: Vec<String> = props.top(9).iter().map(|(p, v)| format!("{}{v}", p.name())).collect();
    if !top.is_empty() { println!("     props: {}", top.join(" ")); }
    for r in rules { println!("     rule:  {}", rule(r)); }
    for n in &m.notes { println!("     - {n}"); }
    let ign: Vec<&str> = m.words.iter().filter(|w| !w.1).map(|w| w.0.as_str()).collect();
    if !ign.is_empty() { println!("     ignored: {}", ign.join(" ")); }
    let mut c2 = c.clone(); if let Err(e) = validate::creation(&mut c2, reg) { println!("     !! INVALID: {}", e.0); } else if c2 != *c { println!("     !! validation changed it"); }
}
fn thing(s: &str) -> Thing { let (k, key) = s.split_once(':').unwrap(); let key = Sym::new(key); match k { "c" => Thing::creature(key), "i" => Thing::item(key), "s" => Thing::spell(key), _ => Thing::block(key) } }

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let lx = lexicon::lexicon();
    for e in data_errors() { println!("DATA ERROR: {e}"); }
    let mut reg = ws_content::content().registry.clone();
    let shipped = (reg.blocks.len(), reg.items.len(), reg.species.len());
    make::seed_registry(&mut reg, lx);
    let words: usize = lx.entries.iter().map(|e| e.w.split('|').count()).sum();
    println!("lexicon: {} entries, {} words and phrases; reactions: {}; registry: {} blocks {} items {} species (shipped {:?})\n", lx.entries.len(), words, make::reactions().0.len(), reg.blocks.len(), reg.items.len(), reg.species.len(), shipped);
    if filter.is_empty() || filter == "describe" {
        println!("================ DESCRIBE ================");
        let t0 = std::time::Instant::now();
        for (i, p) in PROMPTS.iter().enumerate() {
            println!("{:3}. \"{p}\"", i + 1);
            match describe_parts(p, &reg) { Ok((m, parts)) => { let mut r2 = reg.clone(); for part in &parts { print!("   part"); show(part, &reg); r2.insert(part.creation.clone(), true); } show(&m, &r2); let plain = describe(p, &reg).unwrap(); let mut c = plain.creation.clone(); if validate::creation(&mut c, &reg).is_err() || c != plain.creation { println!("     !! plain describe is not valid on its own"); } } Err(e) => println!("  !! ERROR {e}") }
        }
        println!("\n{} prompts in {:.1} ms", PROMPTS.len(), t0.elapsed().as_secs_f64() * 1000.0);
    }
    if filter.is_empty() || filter == "unclear" {
        println!("\n================ UNCLEAR ================");
        // Each thing made joins the world, so the same word twice shows what a second asking gives.
        let mut world = reg.clone();
        for (i, p) in UNCLEAR.iter().enumerate() {
            println!("{:3}. \"{}\"", i + 1, if p.len() > 110 { format!("{}...", p.chars().take(110).collect::<String>()) } else { p.to_string() });
            match describe(p, &world) { Ok(m) => { show(&m, &world); world.insert(m.creation.clone(), true); world.rebuild(&[]); } Err(e) => println!("  !! ERROR {e}") }
        }
    }
    if filter.is_empty() || filter == "fuse" {
        println!("\n================ FUSE ================");
        for (i, (a, b)) in FUSIONS.iter().enumerate() {
            println!("{:3}. {a} + {b}", i + 1);
            match fuse(thing(a), thing(b), None, &reg) { Ok(m) => show(&m, &reg), Err(e) => println!("  !! ERROR {e}") }
        }
        println!("  with a binder: c:wolf + b:emberflow + i:salt_pinch");
        match fuse(thing("c:wolf"), thing("b:emberflow"), Some(thing("i:salt_pinch")), &reg) { Ok(m) => show(&m, &reg), Err(e) => println!("  !! ERROR {e}") }
    }
    if filter.is_empty() || filter == "truth" {
        println!("\n================ TRUTHS ================");
        for t in TRUTHS {
            println!("\"{t}\"");
            match truth_to_law(t, &reg) {
                Some(l) => { println!("  => {} [{}]: {}", l.name, l.key, l.text); for d in &l.dials { println!("     dial {} = {}", d.dial.label(), if matches!(d.dial, Dial::SkyTint | Dial::GrassTint | Dial::WaterTint) { hex(d.v) } else { d.v.to_string() }); } for m in &l.mods { println!("     mod  {:?} {:?} {} on kinds {} id '{}' tag '{}' need {:?}", m.prop, m.op, m.v, m.sel.kinds.0, m.sel.id, m.sel.tag, m.sel.need); } for r in &l.rules { println!("     rule on kinds {} id '{}' tag '{}': {}", r.host.kinds.0, r.host.id, r.host.tag, rule(&r.rule)); } }
                None => println!("  => (no law)"),
            }
        }
    }
    if filter.is_empty() || filter == "world" {
        println!("\n================ WORLDS ================");
        let d = WorldSettings::default();
        for w in WORLDS {
            let (s, truth) = world_from_words(w);
            let mut ch: Vec<String> = Vec::new();
            macro_rules! diff { ($($f:ident),+) => { $( if s.$f != d.$f { ch.push(format!("{}: {:?}", stringify!($f), s.$f)); } )+ }; }
            diff!(classic_valley, size, terrain, biomes, sea_level, mode, difficulty, gravity_pct, day_minutes, seasons, season_days, weather, creature_pct, villager_count, emotion_pct, magic_pct, change_speed_pct, change_wildness_pct, director, rules);
            println!("\"{w}\"\n  => {}\n     truth: \"{truth}\"", if ch.is_empty() { "classic".to_string() } else { ch.join(", ") });
        }
    }
}
