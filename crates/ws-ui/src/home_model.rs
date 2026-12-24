//! Pure data behind the menus: what the app hands in (`HomeData`), the table of world options with their
//! ranges, presets, the plain-English summary, the describe-in-words fallback, truths, kits and look palettes.
//! Nothing here draws. Everything is deterministic and tested.
use ws_types::*;

// ---------------------------------------------------------------- data handed in by ws-app

/// Everything the menus show that the UI does not own. Plain data: ws-app fills it from ws-save, ws-ai and
/// the Keychain, and may keep one instance alive and patch it.
#[derive(Clone, Debug, Default)]
pub struct HomeData {
    /// Newest first or any order; My Worlds sorts.
    pub worlds: Vec<WorldCard>,
    pub creations: Vec<CreationCard>,
    /// One row per provider that ws-ai knows about: (provider, usable now, plain status or the reason it is not).
    pub ai: Vec<(AiProvider, bool, String)>,
    /// What is answering right now (`Off` = the built-in imagination). Never `Auto`.
    pub ai_in_use: AiProvider,
    /// Last four characters of the stored key, "" when the key came from GAME_AI_KEY or there is none.
    pub key_tail: String,
    /// True when the key comes from the GAME_AI_KEY environment variable (cannot be removed here).
    pub key_from_env: bool,
    pub version: String,
    pub import: ImportView,
    /// Current key label per action ("W", "Left click"), prepared by ws-app. Missing actions show "Not set".
    pub bindings: Vec<(Action, String)>,
    /// The action waiting for a key press after `UiAction::Rebind`.
    pub listening: Option<Action>,
    /// ACP agents found on this computer (ws-ai `detect_agents()`), for the "Any ACP agent" choice.
    pub agents: Vec<AgentChoice>,
    /// The last "Try it" (ws-ai `test_provider()`), for the provider it was run on.
    pub ai_test: AiTest,
    /// Bundles the player tied up with `UiAction::SavePreset` (name, settings), kept by ws-app. Up to 8 are shown.
    pub presets: Vec<(String, WorldSettings)>,
    /// Nothing has ever been played on this Mac: Home shows the first-run moment (name, look, go) instead of the signpost.
    pub first_run: bool,
    /// True while the menu is drawn over a running game (Pause -> Settings). Hides nothing, only wording.
    pub in_game: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldCard {
    /// Folder id, the string every world `UiAction` carries.
    pub id: String,
    pub name: String,
    /// `Draw::Image` id of the thumbnail, 0 = none yet.
    pub thumb: u64,
    pub day: u32,
    pub laws: u32,
    pub play_secs: u32,
    pub mode: GameMode,
    pub bytes: u64,
    /// Unix seconds; only used to sort and to say "3 days ago" against `now`.
    pub last_played: u64,
    pub now: u64,
    /// Name of the world this was forked from, "" if none.
    pub forked_from: String,
    pub truth: String,
    /// The newest History titles, newest first (up to 5 are shown).
    pub history: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreationCard {
    pub thing: Thing,
    pub name: String,
    /// Name of the world it was made in.
    pub origin: String,
    /// The words or parents it came from, one plain line.
    pub made_from: String,
    pub props: Vec<(Prop, u8)>,
    /// Up to 3 behaviour sentences from ws-create.
    pub behaviours: Vec<String>,
    /// Limit notes such as "Spreads up to 40 blocks per region".
    pub limits: Vec<String>,
}

/// An agent on this computer that can speak ACP on stdio.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentChoice { pub name: String, /** what `AppSettings::ai_target` becomes when picked */ pub command: String, pub ready: bool, /** plain words: "Ready", "Sign in first", "Not installed" */ pub status: String }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TestState { #[default] Idle, Running, Passed, Failed }
/// What "Try it" found.
#[derive(Clone, Debug, PartialEq)]
pub struct AiTest { pub state: TestState, /** the provider it was run on; a result for another choice is not shown */ pub provider: AiProvider, pub millis: u32, /** a sample line it wrote, or the plain reason it failed */ pub line: String }
impl Default for AiTest { fn default() -> Self { AiTest { state: TestState::Idle, provider: AiProvider::Off, millis: 0, line: String::new() } } }

/// One plain line per provider: what choosing it means.
pub const fn ai_blurb(p: AiProvider) -> &'static str {
    match p {
        AiProvider::Auto => crate::os_str!("Whichever is ready: this Mac, then your key, else built-in.", "Uses the best one that is ready: this PC first, then your API key, else built-in."),
        AiProvider::Local => crate::os_str!("Free and private. Good for names and one-line stories; the game still builds the thing.", "Free and private. Good for names and one-line stories; the game still builds the thing."),
        AiProvider::Claude => "Best at whole small mods: a thing, what goes with it, a law. About 10 s each, on your account.",
        AiProvider::ChatGpt => "Writes whole small mods, on your account. Not tried by us yet.",
        AiProvider::Agent => "Any ACP agent here, with its own account. As good as the model behind it.",
        AiProvider::Server => "Any server that speaks the common chat API, here or online.",
        AiProvider::ApiKey => "Your own key, paid per use. Whole small mods and talk; the quickest of the strong ones.",
        AiProvider::Off => "No AI. Instant, and keeps what you ask for just as well; plainer words.",
    }
}
impl HomeData {
    /// (usable, status text) of one provider as reported by ws-app; unknown providers read as not checked yet.
    pub fn ai_row(&self, p: AiProvider) -> (bool, &str) {
        match self.ai.iter().find(|r| r.0 == p) {
            Some(r) => (r.1, r.2.as_str()),
            None => (matches!(p, AiProvider::Auto | AiProvider::Off), ""),
        }
    }
    /// The short line for the Home corner and the world option: what is imagining right now.
    pub fn ai_line(&self) -> &'static str {
        match self.ai_in_use {
            AiProvider::Local => crate::os_str!("Imagination: Qwen on this Mac", "Imagination: Qwen on this PC"),
            AiProvider::Claude => "Imagination: Claude",
            AiProvider::ChatGpt => "Imagination: ChatGPT",
            AiProvider::Agent => "Imagination: your agent",
            AiProvider::Server => "Imagination: your server",
            AiProvider::ApiKey => "Imagination: API key",
            AiProvider::Auto | AiProvider::Off => "Imagination: built-in",
        }
    }
    pub fn ai_live(&self) -> bool { !matches!(self.ai_in_use, AiProvider::Auto | AiProvider::Off) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState { #[default] Pending, Working, Ok, Failed }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportView {
    /// File name being read, "" = nothing picked yet.
    pub file: String,
    /// (step name, state, plain reason when failed).
    pub steps: Vec<(String, StepState, String)>,
    /// Id of the imported world once every step is Ok.
    pub world: String,
    pub warnings: Vec<String>,
}
impl ImportView {
    pub fn failed(&self) -> bool { self.steps.iter().any(|s| s.1 == StepState::Failed) }
    pub fn done(&self) -> bool { !self.world.is_empty() && !self.failed() }
}

/// Text from files is shown as plain text, capped. Never markup.
pub fn safe(s: &str, max: usize) -> String { ws_types::text::clean(s, max) }

// ---------------------------------------------------------------- world options table

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Opt {
    Seed, ClassicValley, Size, Terrain, Biomes, SingleBiome, SeaLevel,
    Mode, Difficulty, Gravity, DayMinutes, Seasons, SeasonDays, Weather,
    Creatures, Villagers, Emotion, Magic, Powers, ChangeSpeed, Wildness, Director, Ai,
    Rule(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptTab { World, Nature, People, Change, Rules }
impl OptTab {
    pub const ALL: [OptTab; 5] = [OptTab::World, OptTab::Nature, OptTab::People, OptTab::Change, OptTab::Rules];
    pub const LABELS: [&'static str; 5] = ["World", "Nature", "People", "Change", "Rules"];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit { Percent, Times, Minutes, Days, Blocks, Count }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ctl {
    Seed,
    Toggle,
    /// Few choices: segmented. Labels in enum order.
    Segmented(&'static [&'static str]),
    /// Many choices: dropdown, with one line of help each.
    Dropdown(&'static [&'static str], &'static [&'static str]),
    Slider { min: i32, max: i32, step: i32, unit: Unit, names: &'static [(f32, &'static str)] },
    Stepper { min: i32, max: i32 },
    /// Index into the biome list supplied by the caller.
    Biome,
}

#[derive(Clone, Copy, Debug)]
pub struct OptDef {
    pub id: Opt,
    pub label: &'static str,
    pub help: &'static str,
    pub tab: OptTab,
    /// Shown in the simple view.
    pub basic: bool,
    /// Set when the world is made; dimmed in the in-game sheet.
    pub fixed: bool,
    pub ctl: Ctl,
}

pub const MODES: &[&str] = &["Survival", "Creative", "Peaceful"];
pub const DIFFICULTIES: &[&str] = &["Gentle", "Fair", "Hard", "Brutal"];
pub const SIZES: &[&str] = &["Small island", "Region", "Continent", "Infinite"];
pub const TERRAINS: &[&str] = &["Classic", "Rolling", "Jagged", "Flat", "Archipelago", "Floating isles", "Canyons", "Hollow"];
pub const TERRAIN_HELP: &[&str] = &[
    "Valleys, woods and a far ridge", "Soft hills, easy walking", "Peaks and deep cuts", "Level ground to the horizon",
    "Scattered islands in open sea", "Land that hangs in the sky", "Mesas split by gorges", "Mostly caves under a thin roof",
];
pub const BIOME_MIXES: &[&str] = &["Balanced", "Lush", "Arid", "Frozen", "Strange", "One biome"];
pub const BIOME_HELP: &[&str] = &[
    "A bit of everything", "More woods, fens and green", "More steppe, salt and crag", "More snow and ice",
    "Rare places become common", "The whole world is one place",
];
pub const DIRECTORS: &[&str] = &["Storyteller", "Gentle", "Trickster", "Tragedian", "Warden", "Naturalist", "Chaotic", "Silent"];
pub const DIRECTOR_HELP: &[&str] = &[
    "Balanced: rises, falls and quiet spells", "Kind turns, growth, few losses", "Harmless reversals and odd luck",
    "Feuds, loss and hard choices", "Keeps things steady, resists change", "New species and living land",
    "Anything, any time", "No hidden hand at all",
];
pub const POWERS: &[&str] = &["Earned", "From the start", "None"];
pub const WEATHERS: &[&str] = &["Calm", "Natural", "Stormy", "Always clear"];
pub const SPEED_NAMES: &[(f32, &str)] = &[(0.0, "Still"), (50.0, "Slow"), (100.0, "Normal"), (200.0, "Fast"), (400.0, "Feverish")];
pub const WILD_NAMES: &[(f32, &str)] = &[(0.0, "Grounded"), (50.0, "Odd"), (100.0, "Strange"), (200.0, "Wild"), (300.0, "Unhinged")];
pub const DENSITY_NAMES: &[(f32, &str)] = &[(0.0, "None"), (50.0, "Sparse"), (100.0, "Normal"), (200.0, "Teeming"), (300.0, "Overrun")];
pub const FEEL_NAMES: &[(f32, &str)] = &[(0.0, "Numb"), (50.0, "Mild"), (100.0, "Normal"), (200.0, "Intense"), (300.0, "Operatic")];
pub const MAGIC_NAMES: &[(f32, &str)] = &[(0.0, "None"), (50.0, "Faint"), (100.0, "Normal"), (200.0, "Strong"), (300.0, "Everywhere")];

pub const RULE_COUNT: u8 = 14;
/// (label, help) in `RuleToggles` field order.
pub const RULES: [(&str, &str); 14] = [
    ("Fire spreads", "Flames catch what burns nearby"),
    ("Water flows", "Water runs downhill and fills holes"),
    ("Keep your pack when you fall", "Nothing is left at a cairn"),
    ("Hunger", "You need to eat"),
    ("Fall damage", "Long drops hurt"),
    ("Creatures change the land", "Burrowing, grazing, trampling"),
    ("Villagers can die", "Off: they are hurt but always recover"),
    ("Disasters", "Storms, blights and worse may come"),
    ("New laws", "Off: the world's rules never change"),
    ("Creations can spread", "What you make may multiply, within limits"),
    ("Magicians", "Some villagers bend laws, and slip"),
    ("Plants grow", "Crops, saplings and moss take their time"),
    ("Time passes", "Off: the sun stays where it is"),
    ("Show coordinates", "A small position readout in the corner"),
];

const fn slider(min: i32, max: i32, step: i32, unit: Unit, names: &'static [(f32, &'static str)]) -> Ctl { Ctl::Slider { min, max, step, unit, names } }
const fn def(id: Opt, label: &'static str, help: &'static str, tab: OptTab, basic: bool, fixed: bool, ctl: Ctl) -> OptDef { OptDef { id, label, help, tab, basic, fixed, ctl } }

/// Every world option except the rule toggles (see `RULES`), in display order.
pub const OPTIONS: &[OptDef] = &[
    def(Opt::Mode, "Mode", "Survival needs food and care. Creative gives everything. Peaceful: nothing hunts you.", OptTab::World, true, false, Ctl::Segmented(MODES)),
    def(Opt::Difficulty, "Difficulty", "How hard the world hits back", OptTab::World, true, false, Ctl::Segmented(DIFFICULTIES)),
    def(Opt::ClassicValley, "Classic valley", "The same valley everyone starts in", OptTab::World, false, true, Ctl::Toggle),
    def(Opt::Seed, "Seed", "Any words or number. The same seed grows the same land.", OptTab::World, false, true, Ctl::Seed),
    def(Opt::Size, "Size", "Where the land ends", OptTab::World, false, true, Ctl::Segmented(SIZES)),
    def(Opt::Terrain, "Terrain", "The shape of the land", OptTab::World, false, true, Ctl::Dropdown(TERRAINS, TERRAIN_HELP)),
    def(Opt::Biomes, "Biomes", "Which places are common", OptTab::World, false, true, Ctl::Dropdown(BIOME_MIXES, BIOME_HELP)),
    def(Opt::SingleBiome, "The one biome", "Used when Biomes is One biome", OptTab::World, false, true, Ctl::Biome),
    def(Opt::SeaLevel, "Sea level", "Height of the water. Classic is 96.", OptTab::World, false, true, slider(16, 176, 4, Unit::Blocks, &[])),
    def(Opt::Gravity, "Gravity", "How hard everything falls", OptTab::Nature, false, false, slider(10, 300, 5, Unit::Times, &[])),
    def(Opt::DayMinutes, "Day length", "Real minutes from sunrise to sunrise", OptTab::Nature, false, false, slider(2, 120, 1, Unit::Minutes, &[])),
    def(Opt::Seasons, "Seasons", "The year turns: growth, weather and light shift", OptTab::Nature, false, false, Ctl::Toggle),
    def(Opt::SeasonDays, "Season length", "Days in each season", OptTab::Nature, false, false, slider(1, 60, 1, Unit::Days, &[])),
    def(Opt::Weather, "Weather", "Rain, wind and storms", OptTab::Nature, false, false, Ctl::Segmented(WEATHERS)),
    def(Opt::Creatures, "Creatures", "How much wildlife", OptTab::Nature, false, false, slider(0, 300, 10, Unit::Percent, DENSITY_NAMES)),
    def(Opt::Villagers, "Villagers", "How many people live in Wrenfold at the start", OptTab::People, false, false, Ctl::Stepper { min: 0, max: 64 }),
    def(Opt::Emotion, "Emotion", "How strongly villagers feel and remember", OptTab::People, false, false, slider(0, 300, 10, Unit::Percent, FEEL_NAMES)),
    def(Opt::Magic, "Magic", "Strength of magic. None means no magicians.", OptTab::People, false, false, slider(0, 300, 10, Unit::Percent, MAGIC_NAMES)),
    def(Opt::Powers, "Powers", "Fusing, imagining, flight and the rest: earned one by one from what you do, yours from the start, or never", OptTab::People, false, false, Ctl::Segmented(POWERS)),
    def(Opt::ChangeSpeed, "How fast the world changes", "How soon your deeds become laws", OptTab::Change, true, false, slider(0, 500, 10, Unit::Percent, SPEED_NAMES)),
    def(Opt::Wildness, "How wild changes get", "From sensible consequences to dream logic", OptTab::Change, true, false, slider(0, 300, 10, Unit::Percent, WILD_NAMES)),
    def(Opt::Director, "Director", "The hidden hand that turns events into stories", OptTab::Change, true, false, Ctl::Dropdown(DIRECTORS, DIRECTOR_HELP)),
    def(Opt::Ai, "AI imagination", "Richer creations and talk. The game is whole without it.", OptTab::Change, true, false, Ctl::Toggle),
];

pub fn opt_def(o: Opt) -> Option<&'static OptDef> { OPTIONS.iter().find(|d| d.id == o) }

fn rule_ref(r: &mut RuleToggles, i: u8) -> Option<&mut bool> {
    Some(match i {
        0 => &mut r.fire_spreads, 1 => &mut r.water_flows, 2 => &mut r.keep_inventory, 3 => &mut r.hunger, 4 => &mut r.fall_damage,
        5 => &mut r.creatures_grief, 6 => &mut r.villagers_can_die, 7 => &mut r.disasters, 8 => &mut r.laws_enabled, 9 => &mut r.creations_spread,
        10 => &mut r.magicians, 11 => &mut r.plants_grow, 12 => &mut r.time_passes, 13 => &mut r.show_coordinates, _ => return None,
    })
}
fn rule_get(r: &RuleToggles, i: u8) -> bool {
    match i {
        0 => r.fire_spreads, 1 => r.water_flows, 2 => r.keep_inventory, 3 => r.hunger, 4 => r.fall_damage, 5 => r.creatures_grief, 6 => r.villagers_can_die,
        7 => r.disasters, 8 => r.laws_enabled, 9 => r.creations_spread, 10 => r.magicians, 11 => r.plants_grow, 12 => r.time_passes, 13 => r.show_coordinates, _ => false,
    }
}
fn ix<T: Copy + PartialEq>(all: &[T], v: T) -> i64 { all.iter().position(|x| *x == v).unwrap_or(0) as i64 }
fn at<T: Copy>(all: &[T], i: i64) -> T { all[(i.max(0) as usize).min(all.len() - 1)] }

/// Every option as one integer (choices by index, toggles 0/1). The seed is its bits.
pub fn get(s: &WorldSettings, o: Opt) -> i64 {
    match o {
        Opt::Seed => s.seed as i64, Opt::ClassicValley => s.classic_valley as i64, Opt::Size => ix(WorldSize::ALL, s.size), Opt::Terrain => ix(TerrainStyle::ALL, s.terrain),
        Opt::Biomes => ix(BiomeMix::ALL, s.biomes), Opt::SingleBiome => s.single_biome as i64, Opt::SeaLevel => s.sea_level as i64,
        Opt::Mode => ix(GameMode::ALL, s.mode), Opt::Difficulty => ix(Difficulty::ALL, s.difficulty), Opt::Gravity => s.gravity_pct as i64, Opt::DayMinutes => s.day_minutes as i64,
        Opt::Seasons => s.seasons as i64, Opt::SeasonDays => s.season_days as i64, Opt::Weather => ix(WeatherMode::ALL, s.weather), Opt::Creatures => s.creature_pct as i64,
        Opt::Villagers => s.villager_count as i64, Opt::Emotion => s.emotion_pct as i64, Opt::Magic => s.magic_pct as i64, Opt::Powers => ix(Powers::ALL, s.powers), Opt::ChangeSpeed => s.change_speed_pct as i64,
        Opt::Wildness => s.change_wildness_pct as i64, Opt::Director => ix(DirectorKind::ALL, s.director), Opt::Ai => s.ai_enabled as i64, Opt::Rule(i) => rule_get(&s.rules, i) as i64,
    }
}

/// Set one option; the value is clamped to its legal range.
pub fn set(s: &mut WorldSettings, o: Opt, v: i64) {
    let (lo, hi) = range(o);
    let c = if o == Opt::Seed { v } else { v.clamp(lo, hi) };
    match o {
        Opt::Seed => s.seed = c as u64, Opt::ClassicValley => s.classic_valley = c != 0, Opt::Size => s.size = at(WorldSize::ALL, c), Opt::Terrain => s.terrain = at(TerrainStyle::ALL, c),
        Opt::Biomes => s.biomes = at(BiomeMix::ALL, c), Opt::SingleBiome => s.single_biome = c as u8, Opt::SeaLevel => s.sea_level = c as u8,
        Opt::Mode => s.mode = at(GameMode::ALL, c), Opt::Difficulty => s.difficulty = at(Difficulty::ALL, c), Opt::Gravity => s.gravity_pct = c as u16, Opt::DayMinutes => s.day_minutes = c as u16,
        Opt::Seasons => s.seasons = c != 0, Opt::SeasonDays => s.season_days = c as u16, Opt::Weather => s.weather = at(WeatherMode::ALL, c), Opt::Creatures => s.creature_pct = c as u16,
        Opt::Villagers => s.villager_count = c as u16, Opt::Emotion => s.emotion_pct = c as u16, Opt::Magic => s.magic_pct = c as u16, Opt::Powers => s.powers = at(Powers::ALL, c), Opt::ChangeSpeed => s.change_speed_pct = c as u16,
        Opt::Wildness => s.change_wildness_pct = c as u16, Opt::Director => s.director = at(DirectorKind::ALL, c), Opt::Ai => s.ai_enabled = c != 0,
        Opt::Rule(i) => if let Some(b) = rule_ref(&mut s.rules, i) { *b = c != 0 },
    }
}

/// Inclusive legal range of an option's integer value.
pub fn range(o: Opt) -> (i64, i64) {
    match o {
        Opt::Seed => (i64::MIN, i64::MAX),
        Opt::SingleBiome => (0, 255),
        Opt::Rule(_) => (0, 1),
        _ => match opt_def(o).map(|d| d.ctl) {
            Some(Ctl::Slider { min, max, .. }) | Some(Ctl::Stepper { min, max }) => (min as i64, max as i64),
            Some(Ctl::Segmented(l)) | Some(Ctl::Dropdown(l, _)) => (0, l.len() as i64 - 1),
            _ => (0, 1),
        },
    }
}

/// Geography rows are locked while the world starts in the authored valley.
pub fn locked_by_classic(o: Opt) -> bool { matches!(o, Opt::Seed | Opt::Size | Opt::Terrain | Opt::Biomes | Opt::SingleBiome | Opt::SeaLevel) }

/// Force the authored valley's geography. Call after any edit while `classic_valley` is on.
pub fn enforce_classic(s: &mut WorldSettings) {
    if s.classic_valley {
        let d = WorldSettings::default();
        s.seed = d.seed; s.size = d.size; s.terrain = d.terrain; s.biomes = d.biomes; s.single_biome = d.single_biome; s.sea_level = d.sea_level;
    }
}

/// The band a value sits in: the nearest named stop.
pub fn name_for(names: &[(f32, &'static str)], v: i32) -> Option<&'static str> {
    names.iter().min_by_key(|(at, _)| (*at as i32 - v).abs()).map(|n| n.1)
}

/// Value as people read it: "1.00x", "20 min", "Fast · 200%".
pub fn value_text(o: Opt, v: i64, out: &mut String) {
    use std::fmt::Write;
    out.clear();
    let Some(d) = opt_def(o) else { out.push_str(if v != 0 { "On" } else { "Off" }); return };
    let _ = match d.ctl {
        Ctl::Seed => write!(out, "{}", v as u64),
        Ctl::Toggle => write!(out, "{}", if v != 0 { "On" } else { "Off" }),
        Ctl::Segmented(l) | Ctl::Dropdown(l, _) => write!(out, "{}", l[(v.max(0) as usize).min(l.len() - 1)]),
        Ctl::Stepper { .. } | Ctl::Biome => write!(out, "{v}"),
        Ctl::Slider { unit, names, .. } => match (unit, name_for(names, v as i32)) {
            (Unit::Percent, Some(n)) => write!(out, "{n} · {v}%"),
            (Unit::Percent, None) => write!(out, "{v}%"),
            (Unit::Times, _) => write!(out, "{}.{:02}x", v / 100, v % 100),
            (Unit::Minutes, _) => write!(out, "{v} min"),
            (Unit::Days, _) => write!(out, "{v} {}", if v == 1 { "day" } else { "days" }),
            (Unit::Blocks, _) => write!(out, "{v}"),
            (Unit::Count, _) => write!(out, "{v}"),
        },
    };
}

// ---------------------------------------------------------------- presets

pub struct Preset { pub name: &'static str, pub blurb: &'static str, pub edits: &'static [(Opt, i64)] }
/// Differences from the Classic defaults.
pub const PRESETS: &[Preset] = &[
    Preset { name: "Classic", blurb: "The world as everyone first meets it", edits: &[] },
    Preset { name: "Cozy", blurb: "Peaceful, calm skies, gentle changes", edits: &[(Opt::Mode, 2), (Opt::Difficulty, 0), (Opt::Weather, 0), (Opt::ChangeSpeed, 60), (Opt::Wildness, 50), (Opt::Director, 1), (Opt::Rule(2), 1), (Opt::Rule(7), 0)] },
    Preset { name: "Survivor", blurb: "Hard, crowded with beasts, a tragic hand", edits: &[(Opt::Difficulty, 2), (Opt::Creatures, 150), (Opt::ChangeSpeed, 120), (Opt::Director, 3)] },
    Preset { name: "Fever Dream", blurb: "Everything changes, fast and strange", edits: &[(Opt::ChangeSpeed, 300), (Opt::Wildness, 260), (Opt::Magic, 180), (Opt::Emotion, 160), (Opt::Director, 2)] },
    Preset { name: "Slow Burn", blurb: "Long days, rare changes that run deep", edits: &[(Opt::ChangeSpeed, 40), (Opt::Wildness, 140), (Opt::DayMinutes, 40)] },
    Preset { name: "Builder", blurb: "Creative, quiet, few interruptions", edits: &[(Opt::Mode, 1), (Opt::Creatures, 50), (Opt::ChangeSpeed, 50), (Opt::Weather, 0), (Opt::Rule(7), 0)] },
    Preset { name: "Pocket", blurb: "A small island world with six neighbours", edits: &[(Opt::ClassicValley, 0), (Opt::Size, 0), (Opt::Terrain, 4), (Opt::Villagers, 6)] },
    Preset { name: "Still Life", blurb: "Nothing changes unless you change it", edits: &[(Opt::ChangeSpeed, 0), (Opt::Director, 7), (Opt::Rule(8), 0), (Opt::Rule(7), 0)] },
];

/// Apply a preset. Keeps what a preset has no opinion on: seed (unless Classic valley), truth, AI.
pub fn apply_preset(s: &mut WorldSettings, i: usize) {
    let Some(p) = PRESETS.get(i) else { return };
    let keep = s.clone();
    *s = WorldSettings { seed: keep.seed, classic_valley: keep.classic_valley, size: keep.size, terrain: keep.terrain, biomes: keep.biomes, single_biome: keep.single_biome, sea_level: keep.sea_level, strange_truth: keep.strange_truth, ai_enabled: keep.ai_enabled, ..WorldSettings::default() };
    for &(o, v) in p.edits { set(s, o, v); }
    enforce_classic(s);
}

/// Apply a bundle the player saved: its rules, on this world's own land, seed and truth (like the built-in ones).
pub fn apply_saved(s: &mut WorldSettings, p: &WorldSettings) {
    let keep = s.clone();
    *s = WorldSettings { seed: keep.seed, classic_valley: keep.classic_valley, size: keep.size, terrain: keep.terrain, biomes: keep.biomes, single_biome: keep.single_biome, sea_level: keep.sea_level, strange_truth: keep.strange_truth, ai_enabled: keep.ai_enabled, ..p.clone() };
    enforce_classic(s); s.sanitize();
}
/// Which saved bundle these settings are, if any.
pub fn saved_of(s: &WorldSettings, saved: &[(String, WorldSettings)]) -> Option<usize> {
    saved.iter().take(8).position(|(_, p)| { let mut t = s.clone(); apply_saved(&mut t, p); t == *s })
}

/// Which preset these settings are, if any. Geography, seed, truth and AI do not count, except where the
/// preset itself sets them.
pub fn preset_of(s: &WorldSettings) -> Option<usize> {
    (0..PRESETS.len()).find(|&i| {
        let mut t = s.clone();
        apply_preset(&mut t, i);
        t == *s && PRESETS[i].edits.iter().all(|&(o, v)| get(s, o) == v)
    })
}

// ---------------------------------------------------------------- summary in plain English

/// One short paragraph that says what kind of world these settings make.
pub fn summary(s: &WorldSettings, biome_names: &[String], out: &mut String) {
    use std::fmt::Write;
    out.clear();
    let d = WorldSettings::default();
    if s.classic_valley {
        out.push_str("The Classic valley, the one everyone starts in.");
    } else {
        let size = match s.size { WorldSize::Small => "A small island", WorldSize::Medium => "A region", WorldSize::Large => "A continent", WorldSize::Infinite => "An endless land" };
        let land = match s.terrain {
            TerrainStyle::Classic => "valleys and woods", TerrainStyle::Rolling => "soft hills", TerrainStyle::Jagged => "jagged peaks", TerrainStyle::Flat => "level ground",
            TerrainStyle::Archipelago => "scattered islands", TerrainStyle::Floating => "floating isles", TerrainStyle::Canyon => "deep canyons", TerrainStyle::Hollow => "caves under a thin roof",
        };
        let _ = write!(out, "{size} of {land}");
        match s.biomes {
            BiomeMix::Balanced => {}
            BiomeMix::Lush => out.push_str(", green and wet"),
            BiomeMix::Arid => out.push_str(", dry and bare"),
            BiomeMix::Frozen => out.push_str(", mostly frozen"),
            BiomeMix::Strange => out.push_str(", full of rare places"),
            BiomeMix::Single => match biome_names.get(s.single_biome as usize) { Some(n) => { let _ = write!(out, ", all of it {}", n.to_lowercase()); } None => out.push_str(", all one place") },
        }
        if s.sea_level >= d.sea_level + 24 { out.push_str(", half drowned"); } else if s.sea_level + 24 <= d.sea_level { out.push_str(", with low seas"); }
        out.push('.');
    }
    let _ = write!(out, " {}, {}.", s.mode.label(), s.difficulty.label().to_lowercase());
    if s.mode == GameMode::Creative { out.push_str(" Everything is unlocked from the first moment."); }
    // nature
    let mut bits: Vec<String> = Vec::new();
    if !s.rules.time_passes { bits.push("The sun never moves".into()); }
    else if s.day_minutes != d.day_minutes { bits.push(format!("Days last {} minutes", s.day_minutes)); }
    if !s.seasons { bits.push("there are no seasons".into()); }
    match s.weather { WeatherMode::Natural => {} WeatherMode::Calm => bits.push("the weather is calm".into()), WeatherMode::Stormy => bits.push("storms are common".into()), WeatherMode::Off => bits.push("the sky is always clear".into()) }
    if s.gravity_pct != 100 { bits.push(format!("gravity is {}.{:02}x", s.gravity_pct / 100, s.gravity_pct % 100)); }
    if s.creature_pct == 0 { bits.push("no creatures roam".into()); } else if s.creature_pct != 100 { bits.push(format!("wildlife is {}", name_for(DENSITY_NAMES, s.creature_pct as i32).unwrap_or("normal").to_lowercase())); }
    sentence(out, &bits);
    // people
    bits.clear();
    match s.villager_count { 0 => bits.push("Nobody lives here".into()), 1 => bits.push("One villager lives here".into()), n if n != d.villager_count => bits.push(format!("{n} villagers live here")), _ => {} }
    if s.emotion_pct != 100 { bits.push(format!("feelings run {}", name_for(FEEL_NAMES, s.emotion_pct as i32).unwrap_or("normal").to_lowercase())); }
    if s.magic_pct == 0 || !s.rules.magicians { bits.push("there is no magic".into()); } else if s.magic_pct != 100 { bits.push(format!("magic is {}", name_for(MAGIC_NAMES, s.magic_pct as i32).unwrap_or("normal").to_lowercase())); }
    if s.mode != GameMode::Creative { match s.powers { Powers::Earned => {} Powers::Given => bits.push("you begin with every power".into()), Powers::None => bits.push("you never gain powers".into()) } }
    sentence(out, &bits);
    // change
    if s.change_speed_pct == 0 || !s.rules.laws_enabled {
        out.push_str(" Nothing changes unless you change it.");
    } else {
        let speed = match s.change_speed_pct { 0..=74 => "slowly", 75..=149 => "at a steady pace", 150..=299 => "fast", _ => "feverishly" };
        let wild = match s.change_wildness_pct { 0..=24 => "stays grounded", 25..=74 => "gets a little odd", 75..=149 => "gets strange", 150..=249 => "gets wild", _ => "comes unhinged" };
        let _ = write!(out, " The world changes {speed} and {wild}.");
        match s.director {
            DirectorKind::Silent => out.push_str(" No hidden hand steers it."),
            DirectorKind::Balanced => {}
            k => { let _ = write!(out, " The {} steers its story.", k.label()); }
        }
    }
    if !s.strange_truth.is_empty() {
        let _ = write!(out, " It begins with one strange truth: \u{201C}{}\u{201D}", s.strange_truth);
    }
    // rules that differ
    bits.clear();
    let dr = RuleToggles::default();
    for i in 0..RULE_COUNT {
        if matches!(i, 8 | 10 | 12 | 13) { continue; } // already said above, or not about the world
        if rule_get(&s.rules, i) != rule_get(&dr, i) {
            bits.push(match i { 2 => "you keep your pack when you fall".into(), _ => format!("no {}", RULES[i as usize].0.to_lowercase().replace("villagers can die", "villager deaths").replace("fire spreads", "spreading fire").replace("water flows", "flowing water").replace("creatures change the land", "creature damage").replace("creations can spread", "spreading creations").replace("plants grow", "plant growth")) });
        }
    }
    if !bits.is_empty() { let _ = write!(out, " Also: {}.", bits.join(", ")); }
}
fn sentence(out: &mut String, bits: &[String]) {
    if bits.is_empty() { return; }
    out.push(' ');
    for (i, b) in bits.iter().enumerate() {
        if i == 0 { let mut c = b.chars(); if let Some(f) = c.next() { out.extend(f.to_uppercase()); out.push_str(c.as_str()); } }
        else { out.push_str(if i + 1 == bits.len() { " and " } else { ", " }); out.push_str(b); }
    }
    out.push('.');
}

// ---------------------------------------------------------------- start: names, seeds, truths, describe

const NAME_A: &[&str] = &["Hollow", "Amber", "Quiet", "Low", "Far", "Salt", "Lantern", "Wren", "Mossy", "Pale", "Ember", "Still", "Bright", "Old", "Winter", "Gloam", "Reed", "Chalk", "Tall", "Keen", "Soft", "Rook", "Thistle", "Dusk"];
const NAME_B: &[&str] = &["Vale", "Hollow", "Reach", "Fold", "Water", "Fen", "Rise", "Hearth", "Shore", "Marrow", "Stead", "Crossing", "Moor", "Garden", "Wold", "Haven", "Barrow", "Meadow", "Deep", "Lea"];
/// Repeatable world name for a counter.
pub fn world_name(n: u64) -> String {
    let h = rng::mix(n ^ 0x57_4E41_4D45);
    let a = NAME_A[(h % NAME_A.len() as u64) as usize];
    let mut b = NAME_B[((h >> 20) % NAME_B.len() as u64) as usize];
    if a == b { b = "Vale"; }
    format!("{a} {b}")
}

/// A number is taken as it is; any other text hashes to a seed. Empty = None (caller keeps its seed).
pub fn seed_from_text(t: &str) -> Option<u64> {
    let t = t.trim();
    if t.is_empty() { return None; }
    Some(t.parse::<u64>().unwrap_or_else(|_| rng::hash_str(t)))
}
pub fn random_seed(counter: u64, salt: u64) -> u64 { rng::hash2(counter, salt ^ 0x5EED) >> 1 }

pub const TRUTHS: &[&str] = &[
    "Water climbs at night.", "Nobody here can lie.", "The moon is listening.", "Trees remember who cut them.", "Fire is afraid of song.",
    "Every stone was once alive.", "Whatever sleeps, floats.", "Names have weight here.", "The dead keep their promises.", "Rain falls upward on holy days.",
    "Wolves were the first people.", "Shadows arrive before their owners.", "Bread never goes stale, but it listens.", "Nothing stays lost for more than three days.",
    "The sea is slowly leaving.", "Birds carry rumours, and get them wrong.", "Gold rots. Wood does not.", "Anything buried grows.", "Night lasts as long as someone is afraid.",
    "Bells make things true.", "Glass is only slow water.", "Every door opens somewhere colder.", "The ground is thin in places.", "Kindness is contagious.",
    "The tallest thing is in charge.", "Whatever is counted, multiplies.", "Animals can smell a broken promise.", "Lightning is a kind of writing.",
];
/// Three different truths for a shuffle counter. Same counter, same deal.
pub fn deal_truths(counter: u32) -> [usize; 3] {
    let mut r = Rng::from_seed(0x7275_7468 ^ counter as u64);
    let n = TRUTHS.len() as u32;
    let a = r.below(n); let mut b = r.below(n - 1); if b >= a { b += 1; }
    let mut c = r.below(n - 2);
    for lo in [a.min(b), a.max(b)] { if c >= lo { c += 1; } }
    [a as usize, b as usize, c as usize]
}

/// One thing the describe box understood. Removable before creating.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip { pub text: String, pub edit: ChipEdit, pub on: bool }
#[derive(Clone, Debug, PartialEq)]
pub enum ChipEdit { Opt(Opt, i64), Truth(String) }

fn has(words: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| {
        if k.contains(' ') { return words.contains(k); }
        words.split(|c: char| !c.is_alphanumeric()).any(|w| w == *k || (w.len() > k.len() && w.starts_with(k) && matches!(&w[k.len()..], "s" | "es" | "y" | "ed" | "ing")))
    })
}

/// The built-in reading of "describe a world in words". Always answers at once; the AI may replace it later.
pub fn describe(words: &str) -> Vec<Chip> {
    let w = words.to_lowercase();
    let mut e: Vec<(Opt, i64)> = Vec::new();
    let mut put = |o: Opt, v: i64| { if !e.iter().any(|x| x.0 == o) { e.push((o, v)); } };
    // land
    if has(&w, &["drowned", "flooded", "sunken", "underwater"]) { put(Opt::SeaLevel, 140); put(Opt::Terrain, 4); }
    if has(&w, &["island", "archipelago", "atoll"]) { put(Opt::Terrain, 4); }
    if has(&w, &["ocean", "sea"]) && !has(&w, &["no sea", "dry sea"]) { put(Opt::Terrain, 4); put(Opt::SeaLevel, 112); }
    if has(&w, &["mountain", "peak", "jagged", "alpine", "cliff"]) { put(Opt::Terrain, 2); }
    if has(&w, &["flat", "plain", "prairie"]) { put(Opt::Terrain, 3); }
    if has(&w, &["floating", "sky", "cloud", "airborne"]) { put(Opt::Terrain, 5); }
    if has(&w, &["canyon", "gorge", "mesa"]) { put(Opt::Terrain, 6); }
    if has(&w, &["cave", "cavern", "hollow", "underground", "buried"]) { put(Opt::Terrain, 7); }
    if has(&w, &["hill", "rolling", "meadow", "pastoral"]) { put(Opt::Terrain, 1); }
    if has(&w, &["tiny", "small", "pocket", "little"]) { put(Opt::Size, 0); }
    if has(&w, &["endless", "infinite", "boundless"]) { put(Opt::Size, 3); }
    if has(&w, &["desert", "dry", "arid", "dune", "parched", "wasteland"]) { put(Opt::Biomes, 2); put(Opt::SeaLevel, 72); }
    if has(&w, &["frozen", "ice", "snow", "winter", "arctic", "cold"]) { put(Opt::Biomes, 3); }
    if has(&w, &["jungle", "lush", "forest", "green", "swamp", "overgrown", "garden"]) { put(Opt::Biomes, 1); }
    if has(&w, &["alien", "weird", "strange", "dream", "surreal", "uncanny"]) { put(Opt::Biomes, 4); put(Opt::Wildness, 220); }
    // play
    if has(&w, &["peaceful", "cozy", "cosy", "gentle", "safe", "relaxing", "calm"]) { put(Opt::Mode, 2); put(Opt::Difficulty, 0); put(Opt::Weather, 0); }
    if has(&w, &["brutal", "deadly", "merciless", "nightmare", "hostile"]) { put(Opt::Difficulty, 3); }
    if has(&w, &["harsh", "hard", "dangerous", "grim", "bleak"]) { put(Opt::Difficulty, 2); }
    if has(&w, &["creative", "sandbox", "build anything"]) { put(Opt::Mode, 1); }
    // nature
    if has(&w, &["storm", "thunder", "tempest", "hurricane", "lightning"]) { put(Opt::Weather, 2); }
    if has(&w, &["cloudless", "always sunny", "clear skies", "no rain"]) { put(Opt::Weather, 3); }
    if has(&w, &["low gravity", "weightless", "floaty", "moon gravity", "light as"]) { put(Opt::Gravity, 40); }
    if has(&w, &["heavy", "crushing", "high gravity"]) { put(Opt::Gravity, 200); }
    if has(&w, &["long days", "slow sun", "endless day", "eternal night", "long nights", "endless night"]) { put(Opt::DayMinutes, 60); }
    if has(&w, &["short days", "fast days", "quick days"]) { put(Opt::DayMinutes, 8); }
    if has(&w, &["no seasons", "seasonless", "eternal summer", "eternal winter", "endless winter", "endless summer"]) { put(Opt::Seasons, 0); }
    if has(&w, &["teeming", "beast", "monster", "wild animals", "herd", "swarm", "infested"]) { put(Opt::Creatures, 200); }
    if has(&w, &["lifeless", "barren", "no animals", "no creatures"]) { put(Opt::Creatures, 0); }
    // people
    if has(&w, &["empty", "alone", "lonely", "abandoned", "deserted", "no villagers", "no people", "uninhabited"]) { put(Opt::Villagers, 0); }
    if has(&w, &["crowded", "city", "bustling", "town", "many people", "populous"]) { put(Opt::Villagers, 40); }
    if has(&w, &["passionate", "emotional", "dramatic", "feud", "jealous", "romantic"]) { put(Opt::Emotion, 200); }
    if has(&w, &["stoic", "numb", "emotionless"]) { put(Opt::Emotion, 30); }
    if has(&w, &["no magic", "mundane", "magicless"]) { put(Opt::Magic, 0); }
    else if has(&w, &["magic", "wizard", "arcane", "sorcerer", "enchanted", "witch", "spell"]) { put(Opt::Magic, 200); }
    // change
    if has(&w, &["chaos", "chaotic", "madness", "unstable", "anarchy"]) { put(Opt::Director, 6); put(Opt::ChangeSpeed, 300); }
    if has(&w, &["unchanging", "still", "timeless", "frozen in time", "static"]) { put(Opt::ChangeSpeed, 0); put(Opt::Director, 7); }
    if has(&w, &["tragic", "tragedy", "doomed", "cursed", "sorrow"]) { put(Opt::Director, 3); }
    if has(&w, &["trickster", "mischief", "prank", "absurd", "silly"]) { put(Opt::Director, 2); }
    if has(&w, &["evolving", "ever changing", "restless", "mutating", "fast changing"]) { put(Opt::ChangeSpeed, 250); }
    let geography = e.iter().any(|x| locked_by_classic(x.0));
    let mut out: Vec<Chip> = Vec::new();
    let mut buf = String::new();
    if geography { out.push(Chip { text: "A new land, not the Classic valley".into(), edit: ChipEdit::Opt(Opt::ClassicValley, 0), on: true }); }
    for (o, v) in e {
        let Some(d) = opt_def(o) else { continue };
        value_text(o, v, &mut buf);
        out.push(Chip { text: format!("{}: {}", d.label, buf), edit: ChipEdit::Opt(o, v), on: true });
    }
    if let Some(t) = truth_in(words) { out.push(Chip { text: format!("Truth: {t}"), edit: ChipEdit::Truth(t), on: true }); }
    out
}

/// "…a world where villagers worship lighthouses" -> "Villagers worship lighthouses."
fn truth_in(words: &str) -> Option<String> {
    let clean = ws_types::text::clean(words, 400);
    let low = clean.to_lowercase();
    let cut = [" where ", " in which ", " whose "].iter().filter_map(|k| low.find(k).map(|i| i + k.len())).min()?;
    // `low` and `clean` can differ in byte length for a few scripts; fall back to no truth then.
    let rest = clean.get(cut..)?.trim().trim_end_matches(['.', '!', '?', ',', ';']);
    if rest.chars().count() < 6 { return None; }
    let mut c = rest.chars();
    let mut t: String = c.next()?.to_uppercase().collect();
    t.push_str(c.as_str());
    let mut t: String = t.chars().take(119).collect();
    t.push('.');
    Some(t)
}

/// Fold the chips that are still on into settings.
pub fn apply_chips(s: &mut WorldSettings, chips: &[Chip]) {
    for c in chips.iter().filter(|c| c.on) {
        match &c.edit { ChipEdit::Opt(o, v) => set(s, *o, *v), ChipEdit::Truth(t) => s.strange_truth = t.clone() }
    }
    enforce_classic(s);
    s.sanitize();
}

// ---------------------------------------------------------------- player: look and kits

pub const FACES: &[&str] = &["Open", "Soft", "Keen", "Stern", "Wry", "Sleepy", "Bright", "Weathered"];
pub const HAIR_STYLES: &[&str] = &["Bare", "Cropped", "Tousled", "Bob", "Long", "Braid", "Bun", "Curls", "Topknot", "Undercut", "Wild", "Fringe"];
pub const BEARDS: &[&str] = &["None", "Stubble", "Short", "Full", "Braided"];
pub const OUTFITS: &[&str] = &["Tunic", "Smock", "Coat", "Vest", "Robe", "Apron", "Jerkin", "Poncho", "Wrap", "Overalls"];
pub const HATS: &[&str] = &["None", "Straw", "Cap", "Hood", "Wide brim", "Kerchief", "Circlet", "Woolly"];
pub const CLOAKS: &[&str] = &["None", "Short cape", "Travel cloak", "Shawl", "Satchel", "Scarf"];
pub const HEIGHT: (u8, u8) = (85, 115);
pub const BUILD: (u8, u8) = (70, 130);

pub const SKIN: &[u32] = &[0xF3D9C4, 0xEAC4A4, 0xDDAE8A, 0xC98E68, 0xB57A52, 0x9E6640, 0x86532F, 0x6E4226, 0x57331C, 0x432714, 0xC9A58C, 0xA88672];
pub const HAIR: &[u32] = &[0x1E1A18, 0x3A2A22, 0x5A3D2B, 0x7B5536, 0xA3743F, 0xC9A05A, 0xE2CC92, 0xB5482E, 0x8B8A86, 0xDAD6CC, 0x4E6A73, 0x7A5A86];
pub const EYES: &[u32] = &[0x2C1F17, 0x5B3E26, 0x7A6A3A, 0x3E5C52, 0x4F7A5C, 0x4C6F93, 0x7F9DB0, 0x7E6A93];
/// Painterly, low saturation: the cloth range. 24 colours.
pub const CLOTH: &[u32] = &[
    0xE7DFCF, 0xC9C0AE, 0x8F8A80, 0x4A4640, 0x2B2A2A, 0x6B4E3A, 0x8E6B4A, 0xB58E5E,
    0xD9A441, 0xC97B3A, 0xB5533A, 0x8C3B3B, 0x9B5C6E, 0x7A5A86, 0x54568A, 0x54718A,
    0x5C8FA3, 0x4F8C86, 0x5E8A62, 0x7E9A5B, 0xA6A552, 0x33291F, 0x3E5C52, 0x2F4050,
];

/// A repeatable random look.
pub fn random_look(n: u64) -> Appearance {
    let mut r = Rng::from_seed(0x4C4F_4F4B ^ n);
    let mut pick = |p: &[u32]| p[r.below(p.len() as u32) as usize];
    let (skin, hair, eyes, top, bottom, accent, shoes) = (pick(SKIN), pick(HAIR), pick(EYES), pick(CLOTH), pick(&CLOTH[1..8]), pick(&CLOTH[8..]), pick(&[0x33291F, 0x4A4640, 0x6B4E3A, 0x2B2A2A]));
    Appearance {
        height_pct: r.range(HEIGHT.0 as i32, HEIGHT.1 as i32) as u8, build_pct: r.range(BUILD.0 as i32 / 5, BUILD.1 as i32 / 5) as u8 * 5,
        skin, hair, eyes, top, bottom, accent, shoes,
        face: r.below(FACES.len() as u32) as u8, hair_style: r.below(HAIR_STYLES.len() as u32) as u8, beard: if r.chance(0.3) { 1 + r.below(BEARDS.len() as u32 - 1) as u8 } else { 0 },
        outfit: r.below(OUTFITS.len() as u32) as u8, hat: if r.chance(0.35) { 1 + r.below(HATS.len() as u32 - 1) as u8 } else { 0 }, cloak: if r.chance(0.3) { 1 + r.below(CLOAKS.len() as u32 - 1) as u8 } else { 0 },
    }
}

/// Keep indices and sizes legal (profiles can come from an old settings file).
pub fn sanitize_look(a: &mut Appearance) {
    a.height_pct = a.height_pct.clamp(HEIGHT.0, HEIGHT.1); a.build_pct = a.build_pct.clamp(BUILD.0, BUILD.1);
    a.face %= FACES.len() as u8; a.hair_style %= HAIR_STYLES.len() as u8; a.beard %= BEARDS.len() as u8; a.outfit %= OUTFITS.len() as u8; a.hat %= HATS.len() as u8; a.cloak %= CLOAKS.len() as u8;
    for c in [&mut a.skin, &mut a.hair, &mut a.eyes, &mut a.top, &mut a.bottom, &mut a.accent, &mut a.shoes] { *c &= 0xFF_FFFF; }
}

pub struct Kit { pub name: &'static str, pub blurb: &'static str, /** (item or block key, count) */ pub items: &'static [(&'static str, u16)] }
/// `PlayerProfile::kit` indexes this. Creative ignores the kit. Keys are canonical SPEC keys.
pub const KITS: &[Kit] = &[
    Kit { name: "Basics", blurb: "Enough to get through the first night", items: &[("axe", 1), ("pick", 1), ("bread", 4), ("torch", 8), ("history_book", 1)] },
    Kit { name: "Nothing", blurb: "Bare hands. The valley provides.", items: &[("history_book", 1)] },
    Kit { name: "Builder", blurb: "Planks, glass and light to start a home", items: &[("axe", 1), ("plank", 64), ("clearpane", 16), ("torch", 16), ("door", 2), ("ladder", 8), ("bread", 4), ("history_book", 1)] },
    Kit { name: "Explorer", blurb: "Food, rope and a bed for the road", items: &[("spear", 1), ("bread", 8), ("torch", 16), ("bedroll", 1), ("water_bucket", 1), ("cord", 8), ("boots", 1), ("history_book", 1)] },
    Kit { name: "Farmer", blurb: "Seeds, a hoe and a bucket", items: &[("hoe", 1), ("sickle", 1), ("hullgrain_seed", 16), ("knobroot_seed", 8), ("gourd_seed", 4), ("bucket", 1), ("bread", 4), ("history_book", 1)] },
    Kit { name: "Tinkerer", blurb: "Odd ends for fusing on day one", items: &[("striker", 1), ("essence", 3), ("resin", 8), ("lumen_dust", 6), ("cord", 8), ("bread", 4), ("history_book", 1)] },
];
/// The stacks a kit starts with, for ws-app / ws-sim. Unknown kit = Basics.
pub fn kit_items(kit: u8) -> &'static [(&'static str, u16)] { KITS.get(kit as usize).unwrap_or(&KITS[0]).items }

// ---------------------------------------------------------------- small formatters

pub fn play_time(secs: u32, out: &mut String) {
    use std::fmt::Write;
    let _ = if secs < 3600 { write!(out, "{} min", (secs / 60).max(1)) } else { write!(out, "{} h", secs / 3600) };
}
pub fn file_size(bytes: u64, out: &mut String) {
    use std::fmt::Write;
    let _ = if bytes < 1_000_000 { write!(out, "{} KB", (bytes / 1000).max(1)) } else if bytes < 1_000_000_000 { write!(out, "{}.{} MB", bytes / 1_000_000, bytes % 1_000_000 / 100_000) } else { write!(out, "{}.{} GB", bytes / 1_000_000_000, bytes % 1_000_000_000 / 100_000_000) };
}
pub fn ago(now: u64, then: u64, out: &mut String) {
    use std::fmt::Write;
    let d = now.saturating_sub(then);
    let _ = match d { 0..=119 => write!(out, "just now"), 120..=7199 => write!(out, "{} min ago", d / 60), 7200..=172_799 => write!(out, "{} h ago", d / 3600), _ => write!(out, "{} days ago", d / 86_400) };
}
/// "Day 41 · 17 laws · 6 h"
pub fn world_line(w: &WorldCard, out: &mut String) {
    use std::fmt::Write;
    out.clear();
    let _ = write!(out, "Day {} · {} {} · ", w.day.max(1), w.laws, if w.laws == 1 { "law" } else { "laws" });
    play_time(w.play_secs, out);
}

/// Case-insensitive "contains every word".
pub fn matches(hay: &str, query: &str) -> bool {
    let h = hay.to_lowercase();
    query.split_whitespace().all(|q| h.contains(&q.to_lowercase()))
}

/// A believable library for screenshots, tests and running the menus before any save exists.
pub fn demo_data() -> HomeData {
    let now = 1_798_000_000u64;
    let w = |id: &str, name: &str, day: u32, laws: u32, hours: u32, mode: GameMode, mb: u64, ago_s: u64, fork: &str, truth: &str, hist: &[&str]| WorldCard {
        id: id.into(), name: name.into(), thumb: rng::hash_str(id) | 1, day, laws, play_secs: hours * 3600 + 900, mode, bytes: mb * 1_000_000 + 340_000, last_played: now - ago_s, now,
        forked_from: fork.into(), truth: truth.into(), history: hist.iter().map(|s| s.to_string()).collect(),
    };
    let c = |kind: ThingKind, key: &str, name: &str, origin: &str, from: &str, props: &[(Prop, u8)], does: &[&str], limits: &[&str]| CreationCard {
        thing: Thing { kind, key: Sym::new(key) }, name: name.into(), origin: origin.into(), made_from: from.into(), props: props.to_vec(),
        behaviours: does.iter().map(|s| s.to_string()).collect(), limits: limits.iter().map(|s| s.to_string()).collect(),
    };
    HomeData {
        worlds: vec![
            w("hollow-vale", "Hollow Vale", 41, 17, 6, GameMode::Survival, 48, 5400, "", "", &["Wolves hunt in the dark", "The paleleaf woods fear axes", "Maren told the village the moon is a god", "Glass wolves joined the valley", "First frost came early"]),
            w("lantern-fen", "Lantern Fen", 12, 5, 2, GameMode::Peaceful, 19, 90_000, "", "The moon is listening.", &["Villagers leave bread out at night", "The moon is listening"]),
            w("salt-reach", "Salt Reach", 96, 44, 21, GameMode::Survival, 211, 400_000, "Hollow Vale", "", &["The sea is leaving", "Shorepinchers walk inland", "Wrenfold split in two"]),
            w("quiet-garden", "Quiet Garden", 7, 1, 1, GameMode::Creative, 8, 1_300_000, "", "", &["Bees learned the paths"]),
            w("ember-barrow", "Ember Barrow", 230, 81, 55, GameMode::Survival, 512, 2_600_000, "", "Fire is afraid of song.", &["The choir keeps the hearths", "Stonehusks sleep through winter"]),
        ],
        creations: vec![
            c(ThingKind::Creature, "glass_wolf", "Glass Wolf", "Hollow Vale", "Fused from wolf and clearpane", &[(Prop::Brittle, 80), (Prop::Sharp, 70), (Prop::Aggressive, 65), (Prop::Speed, 60), (Prop::Glow, 30), (Prop::Social, 30)], &["Hunts at night in packs of three.", "Shatters when it falls more than four blocks."], &["At most 48 alive at once"]),
            c(ThingKind::Block, "ashbark", "Ashbark", "Hollow Vale", "Described: \u{201C}a tree that is already burnt\u{201D}", &[(Prop::Hard, 55), (Prop::Fuel, 90), (Prop::Fearful, 40)], &["Burns twice as long as char.", "Grows only where a fire has been."], &["Spreads up to 40 blocks per region"]),
            c(ThingKind::Item, "moon_bread", "Moon Bread", "Lantern Fen", "Fused from bread and lumen dust", &[(Prop::Edible, 85), (Prop::Glow, 45), (Prop::Sacred, 35)], &["Feeds you and lights your way for a minute."], &[]),
            c(ThingKind::Spell, "hush", "Hush", "Ember Barrow", "Learned from Oswin the magician", &[(Prop::Magic, 70), (Prop::Loud, 5)], &["Silences everything within eight blocks."], &["Costs 12 sway"]),
            c(ThingKind::Building, "reed_watch", "Reed Watch", "Salt Reach", "Saved from a 9 by 14 by 9 selection", &[], &["A lookout on stilts with a lantern room."], &[]),
            c(ThingKind::Block, "singing_stone", "Singing Stone", "Ember Barrow", "Fused from stone and bell", &[(Prop::Hard, 70), (Prop::Loud, 60), (Prop::Sacred, 20)], &["Hums when someone walks over it."], &[]),
            c(ThingKind::Creature, "lantern_hen", "Lantern Hen", "Lantern Fen", "Fused from fenhen and lantern", &[(Prop::Glow, 75), (Prop::Fearful, 60), (Prop::Edible, 40)], &["Follows whoever carries seed.", "Lays warm eggs."], &["At most 48 alive at once"]),
        ],
        ai: vec![
            (AiProvider::Auto, true, "Using Qwen on this Mac".into()), (AiProvider::Local, true, "qwen3:14b is running".into()), (AiProvider::Claude, true, "Signed in".into()),
            (AiProvider::ChatGpt, false, "Not signed in on this Mac".into()), (AiProvider::Agent, true, "Ready".into()), (AiProvider::Server, false, "No address yet".into()), (AiProvider::ApiKey, false, "No key saved".into()), (AiProvider::Off, true, String::new()),
        ],
        ai_in_use: AiProvider::Local, key_tail: String::new(), key_from_env: false, version: "0.1.0".into(), import: ImportView::default(),
        bindings: Action::ALL.iter().map(|a| (*a, crate::key_label(*a).to_string())).collect(), listening: None, in_game: false, presets: Vec::new(), first_run: false,
        agents: vec![
            AgentChoice { name: "Gemini CLI".into(), command: "gemini --acp".into(), ready: true, status: "Ready".into() },
            AgentChoice { name: "Goose".into(), command: "goose acp".into(), ready: false, status: "Sign in first".into() },
            AgentChoice { name: "Kiro".into(), command: "kiro acp".into(), ready: false, status: "Not installed".into() },
        ],
        ai_test: AiTest::default(),
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_the_shared_enums() {
        fn same<T: Copy>(all: &[T], f: impl Fn(T) -> &'static str, l: &[&str]) { assert_eq!(all.iter().map(|x| f(*x)).collect::<Vec<_>>(), l); }
        same(GameMode::ALL, GameMode::label, MODES); same(Difficulty::ALL, Difficulty::label, DIFFICULTIES); same(WorldSize::ALL, WorldSize::label, SIZES);
        same(TerrainStyle::ALL, TerrainStyle::label, TERRAINS); same(BiomeMix::ALL, BiomeMix::label, BIOME_MIXES); same(DirectorKind::ALL, DirectorKind::label, DIRECTORS); same(WeatherMode::ALL, WeatherMode::label, WEATHERS); same(Powers::ALL, Powers::label, POWERS);
        assert_eq!(TERRAINS.len(), TERRAIN_HELP.len()); assert_eq!(BIOME_MIXES.len(), BIOME_HELP.len()); assert_eq!(DIRECTORS.len(), DIRECTOR_HELP.len());
    }

    fn all_opts() -> Vec<Opt> { OPTIONS.iter().map(|d| d.id).chain((0..RULE_COUNT).map(Opt::Rule)).collect() }

    #[test]
    fn every_option_round_trips_min_max_default_and_survives_sanitize() {
        let d = WorldSettings::default();
        for o in all_opts() {
            let (lo, hi) = range(o);
            for v in [lo, hi, get(&d, o)] {
                if o == Opt::Seed { continue; }
                let mut s = d.clone(); s.classic_valley = false;
                set(&mut s, o, v);
                assert_eq!(get(&s, o), v, "{o:?}");
                let before = s.clone(); s.sanitize();
                assert_eq!(s, before, "{o:?} = {v} is outside what sanitize allows");
            }
            let mut s = d.clone(); set(&mut s, o, hi.saturating_add(1000));
            if o != Opt::Seed { assert_eq!(get(&s, o), hi, "{o:?} clamps"); }
        }
        let mut s = d.clone(); set(&mut s, Opt::Seed, -1); assert_eq!(s.seed, u64::MAX);
    }

    #[test]
    fn each_field_of_world_settings_has_exactly_one_control() {
        // Changing every option must change every field: compare against the default, field by field through serde.
        let d = WorldSettings::default(); let mut s = d.clone(); s.classic_valley = false;
        for o in all_opts() { if o == Opt::ClassicValley { continue; } let (lo, hi) = range(o); let cur = get(&d, o); set(&mut s, o, if cur == hi { lo } else if o == Opt::Seed { 7 } else { hi }); }
        s.strange_truth = "x".into();
        let (a, b) = (serde_json::to_value(&d).unwrap(), serde_json::to_value(&s).unwrap());
        fn walk(a: &serde_json::Value, b: &serde_json::Value, path: &str) { match (a, b) { (serde_json::Value::Object(x), serde_json::Value::Object(y)) => for (k, v) in x { walk(v, &y[k], k) }, _ => assert_ne!(a, b, "no control changes `{path}`") } }
        walk(&a, &b, "");
        let mut ids = all_opts(); let n = ids.len(); ids.dedup(); assert_eq!(n, ids.len());
        assert_eq!(n, 23 + 14);
    }

    #[test]
    fn presets_are_recognised_and_custom_is_not() {
        for i in 0..PRESETS.len() {
            let mut s = WorldSettings::default(); apply_preset(&mut s, i);
            let before = s.clone(); s.sanitize(); assert_eq!(s, before);
            assert_eq!(preset_of(&s), Some(i), "{}", PRESETS[i].name);
            s.seed = 99; s.strange_truth = "Bells make things true.".into();
            if !s.classic_valley { assert_eq!(preset_of(&s), Some(i)); }
        }
        let mut s = WorldSettings::default(); s.gravity_pct = 40; assert_eq!(preset_of(&s), None);
        let mut s = WorldSettings::default(); apply_preset(&mut s, 6); assert!(!s.classic_valley && s.size == WorldSize::Small);
    }

    #[test]
    fn classic_locks_geography() {
        let mut s = WorldSettings::default(); s.sea_level = 140; s.terrain = TerrainStyle::Flat; s.seed = 5;
        enforce_classic(&mut s); assert_eq!(s, WorldSettings::default());
        s.classic_valley = false; s.sea_level = 140; enforce_classic(&mut s); assert_eq!(s.sea_level, 140);
    }

    #[test]
    fn summary_reads_like_a_person_wrote_it() {
        let mut out = String::new();
        summary(&WorldSettings::default(), &[], &mut out);
        assert_eq!(out, "The Classic valley, the one everyone starts in. Survival, fair. The world changes at a steady pace and gets strange.");
        let mut s = WorldSettings::default(); apply_preset(&mut s, 1); summary(&s, &[], &mut out);
        assert!(out.contains("Peaceful, gentle.") && out.contains("The weather is calm.") && out.contains("The Gentle steers its story.") && out.contains("you keep your pack"), "{out}");
        let mut s = WorldSettings::default(); s.classic_valley = false; s.terrain = TerrainStyle::Archipelago; s.sea_level = 140; s.gravity_pct = 40; s.villager_count = 0; s.strange_truth = "Nobody here can lie.".into(); s.rules.hunger = false;
        summary(&s, &[], &mut out);
        assert_eq!(out, "An endless land of scattered islands, half drowned. Survival, fair. Gravity is 0.40x. Nobody lives here. The world changes at a steady pace and gets strange. It begins with one strange truth: \u{201C}Nobody here can lie.\u{201D} Also: no hunger.");
        // Every preset and extreme produces something sane and bounded.
        for o in all_opts() { let (lo, hi) = range(o); for v in [lo, hi] { let mut s = WorldSettings::default(); s.classic_valley = false; set(&mut s, o, v); summary(&s, &["Fen".into()], &mut out); assert!(out.len() < 600 && !out.contains("  "), "{out}"); } }
    }

    #[test]
    fn describe_understands_plain_words() {
        let chips = describe("a drowned world where villagers worship lighthouses");
        let mut s = WorldSettings::default(); apply_chips(&mut s, &chips);
        assert!(!s.classic_valley); assert_eq!(s.sea_level, 140); assert_eq!(s.terrain, TerrainStyle::Archipelago); assert_eq!(s.strange_truth, "Villagers worship lighthouses.");
        assert!(chips.iter().any(|c| c.text == "Sea level: 140"));
        // Removing a chip removes its effect.
        let mut chips = chips; for c in &mut chips { if matches!(c.edit, ChipEdit::Truth(_)) { c.on = false; } }
        let mut s = WorldSettings::default(); apply_chips(&mut s, &chips); assert!(s.strange_truth.is_empty());
        let mut s = WorldSettings::default(); apply_chips(&mut s, &describe("A cozy frozen pocket world with no magic and storms"));
        assert_eq!((s.mode, s.biomes, s.size, s.magic_pct), (GameMode::Peaceful, BiomeMix::Frozen, WorldSize::Small, 0));
        assert!(describe("").is_empty()); assert!(describe("zzzz qqqq").is_empty());
        // Words that only change how it plays keep the Classic valley.
        let mut s = WorldSettings::default(); apply_chips(&mut s, &describe("a brutal chaotic place")); assert!(s.classic_valley && s.difficulty == Difficulty::Brutal && s.director == DirectorKind::Chaotic);
        // Hostile input: long, control characters, odd scripts.
        let nasty = format!("{}\u{202E}\0 where İİİİ {}", "sea ".repeat(500), "x".repeat(5000));
        let c = describe(&nasty); let mut s = WorldSettings::default(); apply_chips(&mut s, &c); assert!(s.strange_truth.chars().count() <= 200);
    }

    #[test]
    fn truths_names_seeds_are_repeatable() {
        assert!(TRUTHS.len() >= 24); for t in TRUTHS { assert!(t.chars().count() <= 120); }
        for n in 0..500 { let d = deal_truths(n); assert!(d[0] != d[1] && d[1] != d[2] && d[0] != d[2] && d.iter().all(|&i| i < TRUTHS.len())); assert_eq!(d, deal_truths(n)); }
        assert_ne!(deal_truths(0), deal_truths(1));
        assert_eq!(world_name(3), world_name(3)); assert!(world_name(3).chars().count() <= 32);
        assert_eq!(seed_from_text(" 42 "), Some(42)); assert_eq!(seed_from_text("moon"), seed_from_text("moon")); assert_ne!(seed_from_text("moon"), seed_from_text("noon")); assert_eq!(seed_from_text("  "), None);
    }

    #[test]
    fn looks_and_kits_are_legal() {
        assert_eq!(CLOTH.len(), 24); assert_eq!(SKIN.len(), 12);
        for n in 0..200 { let a = random_look(n); let mut b = a.clone(); sanitize_look(&mut b); assert_eq!(a, b); assert_eq!(a, random_look(n)); }
        let mut wild = Appearance { face: 250, hat: 99, height_pct: 0, build_pct: 255, skin: 0xFF00_0000, ..Appearance::default() }; sanitize_look(&mut wild);
        assert!((wild.face as usize) < FACES.len() && wild.height_pct == 85 && wild.build_pct == 130 && wild.skin == 0);
        let mut d = Appearance::default(); sanitize_look(&mut d); assert_eq!(d, Appearance::default());
        for k in KITS { assert!(k.items.len() <= 9, "{}", k.name); for (key, n) in k.items { assert!(Sym::try_new(key).is_some() && *n >= 1 && *n <= 64); } }
        assert_eq!(kit_items(200).len(), KITS[0].items.len());
    }

    #[test]
    fn formatters() {
        let mut s = String::new(); world_line(&WorldCard { day: 41, laws: 17, play_secs: 6 * 3600 + 5, ..Default::default() }, &mut s); assert_eq!(s, "Day 41 · 17 laws · 6 h");
        s.clear(); file_size(12_340_000, &mut s); assert_eq!(s, "12.3 MB"); s.clear(); ago(1000, 400, &mut s); assert_eq!(s, "10 min ago");
        let mut t = String::new(); value_text(Opt::Gravity, 40, &mut t); assert_eq!(t, "0.40x"); value_text(Opt::ChangeSpeed, 200, &mut t); assert_eq!(t, "Fast · 200%"); value_text(Opt::Director, 2, &mut t); assert_eq!(t, "Trickster");
        assert!(matches("Hollow Vale", "vale hol") && !matches("Hollow Vale", "fen"));
        assert_eq!(safe("a\u{202E}<b>\n", 64), "a<b>"); assert_eq!(safe(&"x".repeat(10_000), 64).len(), 64);
    }
}
