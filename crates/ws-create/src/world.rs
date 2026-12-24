//! "a frozen world of giant spiders with two moons" -> world options, plus a truth for the first law.
use crate::truth;
use ws_types::*;

type Set = fn(&mut WorldSettings);
/// Phrases (any of them) and what they turn. Longer phrases are listed first where they overlap.
const TABLE: &[(&[&str], Set)] = &[
    (&["floating islands", "floating island", "floating isles", "sky islands", "sky island", "skylands", "islands in the sky", "floating"], |s| s.terrain = TerrainStyle::Floating),
    (&["archipelago", "islands", "island", "isles"], |s| s.terrain = TerrainStyle::Archipelago),
    (&["mountains", "mountain", "mountainous", "jagged", "peaks", "alpine", "crags", "cliffs"], |s| s.terrain = TerrainStyle::Jagged),
    (&["rolling", "hills", "hilly", "downs", "gentle hills"], |s| s.terrain = TerrainStyle::Rolling),
    (&["flat", "plains", "plain", "prairie", "steppe"], |s| s.terrain = TerrainStyle::Flat),
    (&["canyons", "canyon", "gorges", "ravines", "chasms"], |s| s.terrain = TerrainStyle::Canyon),
    (&["hollow", "underground", "caverns", "cavern", "cave world", "subterranean", "underworld"], |s| s.terrain = TerrainStyle::Hollow),
    (&["frozen", "ice age", "icy", "snowy", "snow", "arctic", "glacier", "glacial", "tundra", "wintry", "winter", "frost"], |s| s.biomes = BiomeMix::Frozen),
    (&["desert", "arid", "dry", "dunes", "sandy", "parched", "wasteland", "scorched", "dusty"], |s| s.biomes = BiomeMix::Arid),
    (&["jungle", "lush", "verdant", "rainforest", "overgrown", "forest", "forests", "woodland", "green", "garden world"], |s| s.biomes = BiomeMix::Lush),
    (&["strange", "weird", "alien", "dream", "dreamlike", "surreal", "bizarre", "eldritch", "uncanny", "otherworldly"], |s| s.biomes = BiomeMix::Strange),
    (&["drowned", "flooded", "sunken", "water world", "ocean world", "endless ocean", "mostly water", "all ocean", "underwater"], |s| s.sea_level = 140),
    (&["high seas", "rising sea", "rising seas", "ocean", "oceans", "sea of"], |s| s.sea_level = s.sea_level.max(116)),
    (&["no sea", "no ocean", "no oceans", "waterless", "dry seabed", "no water", "without seas"], |s| s.sea_level = 40),
    (&["shallow sea", "shallow seas", "low sea", "low tide"], |s| s.sea_level = 84),
    (&["tiny world", "tiny island", "small world", "small island", "little world", "pocket world", "one island"], |s| s.size = WorldSize::Small),
    (&["continent", "vast", "huge world", "enormous world", "sprawling"], |s| s.size = WorldSize::Large),
    (&["endless", "infinite", "boundless", "without end"], |s| s.size = WorldSize::Infinite),
    (&["weightless", "zero gravity", "no gravity"], |s| s.gravity_pct = 25),
    (&["low gravity", "light gravity", "moon gravity", "weak gravity", "floaty", "half gravity"], |s| s.gravity_pct = 50),
    (&["heavy gravity", "high gravity", "strong gravity", "crushing gravity", "double gravity"], |s| s.gravity_pct = 180),
    (&["long days", "slow days", "long day"], |s| s.day_minutes = 40),
    (&["short days", "fast days", "quick days", "short day"], |s| s.day_minutes = 8),
    (&["no seasons", "without seasons", "seasonless", "eternal summer", "endless summer", "eternal spring", "eternal autumn", "eternal winter", "endless winter"], |s| s.seasons = false),
    (&["long seasons"], |s| s.season_days = 14),
    (&["short seasons", "quick seasons"], |s| s.season_days = 2),
    (&["stormy", "storms", "tempest", "tempests", "thunderstorms", "storm-wracked", "storm"], |s| s.weather = WeatherMode::Stormy),
    (&["calm weather", "mild weather", "gentle weather", "calm skies", "calm"], |s| s.weather = WeatherMode::Calm),
    (&["always clear", "cloudless", "no weather", "never rains", "clear skies"], |s| s.weather = WeatherMode::Off),
    (&["no animals", "no creatures", "no wildlife", "lifeless", "without animals"], |s| s.creature_pct = 0),
    (&["few animals", "few creatures", "barren", "sparse", "empty", "desolate", "quiet"], |s| s.creature_pct = 35),
    (&["teeming", "swarming", "full of animals", "full of creatures", "full of life", "many animals", "many creatures", "crowded with beasts", "overrun", "infested"], |s| s.creature_pct = 220),
    (&["no villagers", "no people", "uninhabited", "abandoned", "deserted", "nobody lives", "ghost town", "all alone"], |s| s.villager_count = 0),
    (&["lonely", "few villagers", "few people", "hermit", "hermits", "a handful of"], |s| s.villager_count = 4),
    (&["bustling", "crowded", "busy", "city", "cities", "town", "many villagers", "many people", "populous", "kingdom"], |s| s.villager_count = 40),
    (&["dramatic", "passionate", "emotional", "hot-blooded", "moody", "melodramatic", "feuding", "quarrelsome"], |s| s.emotion_pct = 220),
    (&["stoic", "unfeeling", "cold-hearted", "placid", "reserved", "stony"], |s| s.emotion_pct = 40),
    (&["no magic", "without magic", "mundane", "magicless", "magic is dead"], |s| s.magic_pct = 0),
    (&["low magic", "little magic", "faint magic", "fading magic"], |s| s.magic_pct = 50),
    (&["wild magic", "raw magic", "unstable magic"], |s| { s.magic_pct = 250; s.change_wildness_pct = s.change_wildness_pct.max(200); }),
    (&["high magic", "magical", "enchanted", "arcane", "wizards", "wizard", "sorcery", "mystic", "mystical", "witches", "full of magic"], |s| s.magic_pct = 200),
    (&["ever-changing", "ever changing", "fast-changing", "restless", "unstable", "mutable", "shifting", "changes fast", "quick to change"], |s| s.change_speed_pct = 250),
    (&["unchanging", "never changes", "frozen in time", "changeless"], |s| s.change_speed_pct = 0),
    (&["steady", "stable", "slow to change", "timeless", "patient", "ancient"], |s| s.change_speed_pct = 40),
    (&["chaos", "chaotic", "mad", "madness", "insane", "unhinged", "anything goes", "absurd", "nonsense"], |s| { s.change_wildness_pct = 250; s.director = DirectorKind::Chaotic; }),
    (&["orderly", "sensible", "subtle", "tame", "grounded", "realistic"], |s| s.change_wildness_pct = 50),
    (&["trickster", "mischief", "mischievous", "pranks", "playful"], |s| s.director = DirectorKind::Trickster),
    (&["tragic", "tragedy", "doomed", "grim", "sorrowful", "bleak", "cursed"], |s| s.director = DirectorKind::Tragedian),
    (&["guarded", "protected", "watched over", "sheltered"], |s| s.director = DirectorKind::Warden),
    (&["wilderness", "untamed", "natural", "primal", "feral"], |s| s.director = DirectorKind::Naturalist),
    (&["silent fate", "no fate", "no director", "left alone", "undisturbed"], |s| s.director = DirectorKind::Silent),
    (&["cozy", "cosy", "gentle", "kind", "soft", "relaxing", "easy", "friendly"], |s| { s.difficulty = Difficulty::Gentle; if s.director == DirectorKind::Balanced { s.director = DirectorKind::Gentle; } }),
    (&["brutal", "deadly", "merciless", "nightmare", "hardcore", "lethal"], |s| s.difficulty = Difficulty::Brutal),
    (&["harsh", "dangerous", "hostile", "cruel", "unforgiving", "hard", "savage", "perilous"], |s| s.difficulty = Difficulty::Hard),
    (&["peaceful", "peace", "harmless", "no danger", "safe", "nothing attacks"], |s| s.mode = GameMode::Peaceful),
    (&["creative", "sandbox", "build freely", "free building"], |s| s.mode = GameMode::Creative),
    (&["survival"], |s| s.mode = GameMode::Survival),
    (&["fire does not spread", "no fire spread", "fire never spreads"], |s| s.rules.fire_spreads = false),
    (&["keep inventory", "keep my things", "never lose items"], |s| s.rules.keep_inventory = true),
    (&["no hunger", "never hungry", "without hunger"], |s| s.rules.hunger = false),
    (&["no fall damage", "falling is safe"], |s| s.rules.fall_damage = false),
    (&["no disasters", "without disasters"], |s| s.rules.disasters = false),
    (&["villagers cannot die", "immortal villagers", "villagers never die"], |s| s.rules.villagers_can_die = false),
    (&["time stands still", "time stopped", "eternal noon", "time does not pass"], |s| s.rules.time_passes = false),
    (&["no magicians", "without magicians"], |s| s.rules.magicians = false),
    (&["still water", "water does not flow"], |s| s.rules.water_flows = false),
];
const GEO: usize = 18; // rows 0..GEO change the land itself

fn find(hay: &str, needle: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) { let a = from + i; let b = a + needle.len(); let ok = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric()); if ok(hay[..a].chars().next_back()) && ok(hay[b..].chars().next()) { return Some(a); } from = b; }
    None
}

pub fn world_from_words(words: &str) -> (WorldSettings, String) {
    let mut s = WorldSettings::default();
    let text = text::clean(words, limits::DESCRIBE_LEN).to_lowercase();
    if !text.chars().any(|c| c.is_alphanumeric()) { return (s, String::new()); }
    let mut used = vec![false; text.len()]; let mut geo = false;
    // Longest phrases first, so "tiny island" is a size before "island" is a shape.
    let mut all: Vec<(usize, &str)> = TABLE.iter().enumerate().flat_map(|(i, (phrases, _))| phrases.iter().map(move |p| (i, *p))).collect();
    all.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let mut done = vec![false; TABLE.len()];
    for (i, ph) in all { if !done[i] && let Some(a) = find(&text, ph) && !used[a..a + ph.len()].iter().any(|u| *u) { (TABLE[i].1)(&mut s); for u in &mut used[a..a + ph.len()] { *u = true; } geo |= i < GEO; done[i] = true; } }
    if geo { s.classic_valley = false; s.seed = rng::hash_str(&text); }
    // Whatever was not an option may be a truth.
    let mut frags: Vec<(String, bool)> = Vec::new(); let mut cur = String::new(); let mut touched = false;
    let seps = [" with ", " where ", " in which ", " of ", " and ", " full of ", " whose ", " but "];
    let b = text.as_bytes(); let mut i = 0;
    while i < b.len() {
        if matches!(b[i], b',' | b'.' | b';' | b'!' | b'?' | b':') { frags.push((std::mem::take(&mut cur), touched)); touched = false; i += 1; continue; }
        if let Some(sep) = seps.iter().find(|sp| text[i..].starts_with(**sp)) { frags.push((std::mem::take(&mut cur), touched)); touched = false; i += sep.len(); continue; }
        if text.is_char_boundary(i) { let ch = text[i..].chars().next().unwrap_or(' '); if used[i] { touched = true; } else { cur.push(ch); } i += ch.len_utf8(); } else { i += 1; }
    }
    frags.push((cur, touched));
    let reg = &ws_content::content().registry;
    let mut truths: Vec<String> = Vec::new();
    for (f, touched) in frags {
        let f = f.trim(); if f.is_empty() { continue; }
        let bare: String = f.split(' ').filter(|w| !matches!(*w, "a" | "an" | "the" | "world" | "land" | "place" | "realm" | "planet")).collect::<Vec<_>>().join(" ");
        let bare = bare.split_whitespace().collect::<Vec<_>>().join(" "); let _ = touched;
        if bare.is_empty() { continue; }
        if truth::truth_to_law(&bare, reg).is_some() { truths.push(bare); }
    }
    let mut truth = truths.join(", "); if truth.len() > 200 { truth = truths.into_iter().next().unwrap_or_default(); }
    s.strange_truth = truth.clone();
    s.sanitize();
    (s, truth)
}
