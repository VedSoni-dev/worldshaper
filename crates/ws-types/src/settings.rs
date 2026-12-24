//! World options (part of a world, deterministic) and app options (per Mac, never exported).
use serde::{Deserialize, Serialize};

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident = $l:literal),+ $(,)? } default $d:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, PartialOrd, Ord, Hash)]
        pub enum $n { $($v),+ }
        impl $n {
            pub const ALL: &'static [$n] = &[$($n::$v),+];
            pub const fn label(self) -> &'static str { match self { $($n::$v => $l),+ } }
        }
        impl Default for $n { fn default() -> Self { $n::$d } }
    };
}
pub(crate) use choice;

choice!(GameMode { Survival = "Survival", Creative = "Creative", Peaceful = "Peaceful" } default Survival);
choice!(Difficulty { Gentle = "Gentle", Fair = "Fair", Hard = "Hard", Brutal = "Brutal" } default Fair);
choice!(WorldSize { Small = "Small island", Medium = "Region", Large = "Continent", Infinite = "Infinite" } default Infinite);
choice!(TerrainStyle { Classic = "Classic", Rolling = "Rolling", Jagged = "Jagged", Flat = "Flat", Archipelago = "Archipelago", Floating = "Floating isles", Canyon = "Canyons", Hollow = "Hollow" } default Classic);
choice!(BiomeMix { Balanced = "Balanced", Lush = "Lush", Arid = "Arid", Frozen = "Frozen", Strange = "Strange", Single = "One biome" } default Balanced);
choice!(DirectorKind { Balanced = "Storyteller", Gentle = "Gentle", Trickster = "Trickster", Tragedian = "Tragedian", Warden = "Warden", Naturalist = "Naturalist", Chaotic = "Chaotic", Silent = "Silent" } default Balanced);
choice!(WeatherMode { Calm = "Calm", Natural = "Natural", Stormy = "Stormy", Off = "Always clear" } default Natural);

choice!(
/// How survival players come by powers. Creative always has all of them.
Powers { Earned = "Earned", Given = "From the start", None = "None" } default Earned);

impl WorldSize {
    /// Half width in blocks.
    pub const fn half_extent(self) -> i32 { match self { Self::Small => 512, Self::Medium => 2048, Self::Large => 16384, Self::Infinite => crate::coords::WORLD_LIMIT } }
}

/// All percentages are integers where 100 = Classic. Integers keep saves and replays exact.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldSettings {
    // fixed at creation
    pub seed: u64,
    /// Authored Classic valley at the origin.
    pub classic_valley: bool,
    pub size: WorldSize,
    pub terrain: TerrainStyle,
    pub biomes: BiomeMix,
    pub single_biome: u8,
    pub sea_level: u8,
    /// A sentence the world is born with, "" for Classic.
    pub strange_truth: String,
    // changeable mid-game
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub gravity_pct: u16,
    pub day_minutes: u16,
    pub seasons: bool,
    pub season_days: u16,
    pub weather: WeatherMode,
    pub creature_pct: u16,
    pub villager_count: u16,
    pub emotion_pct: u16,
    pub magic_pct: u16,
    pub change_speed_pct: u16,
    pub change_wildness_pct: u16,
    pub director: DirectorKind,
    pub ai_enabled: bool,
    pub powers: Powers,
    pub rules: RuleToggles,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleToggles {
    pub fire_spreads: bool, pub water_flows: bool, pub keep_inventory: bool, pub hunger: bool, pub fall_damage: bool,
    pub creatures_grief: bool, pub villagers_can_die: bool, pub disasters: bool, pub laws_enabled: bool,
    pub creations_spread: bool, pub magicians: bool, pub plants_grow: bool, pub time_passes: bool, pub show_coordinates: bool,
}
impl Default for RuleToggles {
    fn default() -> Self {
        Self { fire_spreads: true, water_flows: true, keep_inventory: false, hunger: true, fall_damage: true, creatures_grief: true, villagers_can_die: true, disasters: true, laws_enabled: true, creations_spread: true, magicians: true, plants_grow: true, time_passes: true, show_coordinates: false }
    }
}

pub const CLASSIC_SEED: u64 = 0x0057_4F52_4C44_5348;

impl Default for WorldSettings {
    fn default() -> Self {
        Self {
            seed: CLASSIC_SEED, classic_valley: true, size: WorldSize::Infinite, terrain: TerrainStyle::Classic, biomes: BiomeMix::Balanced, single_biome: 0,
            sea_level: crate::coords::DEFAULT_SEA_LEVEL as u8, strange_truth: String::new(),
            mode: GameMode::Survival, difficulty: Difficulty::Fair, gravity_pct: 100, day_minutes: 20, seasons: true, season_days: 6,
            weather: WeatherMode::Natural, creature_pct: 100, villager_count: 12, emotion_pct: 100, magic_pct: 100,
            change_speed_pct: 100, change_wildness_pct: 100, director: DirectorKind::Balanced, ai_enabled: true, powers: Powers::Earned, rules: RuleToggles::default(),
        }
    }
}

impl WorldSettings {
    pub fn ticks_per_day(&self) -> u64 { self.day_minutes.max(1) as u64 * 60 * crate::TPS as u64 }
    /// Clamp every field to its legal range. Called on create, on edit and on import.
    pub fn sanitize(&mut self) {
        self.sea_level = self.sea_level.clamp(16, 176);
        self.gravity_pct = self.gravity_pct.clamp(10, 300);
        self.day_minutes = self.day_minutes.clamp(2, 120);
        self.season_days = self.season_days.clamp(1, 60);
        self.creature_pct = self.creature_pct.min(300);
        self.villager_count = self.villager_count.min(64);
        self.emotion_pct = self.emotion_pct.min(300);
        self.magic_pct = self.magic_pct.min(300);
        self.change_speed_pct = self.change_speed_pct.min(500);
        self.change_wildness_pct = self.change_wildness_pct.min(300);
        self.strange_truth = crate::text::clean(&self.strange_truth, 200);
    }
}

/// How a person looks. Used by the player and every villager. Colours are 0xRRGGBB.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub height_pct: u8, pub build_pct: u8,
    pub skin: u32, pub hair: u32, pub eyes: u32, pub top: u32, pub bottom: u32, pub accent: u32, pub shoes: u32,
    pub face: u8, pub hair_style: u8, pub beard: u8, pub outfit: u8, pub hat: u8, pub cloak: u8,
}
impl Default for Appearance {
    fn default() -> Self { Self { height_pct: 100, build_pct: 100, skin: 0xC98E68, hair: 0x3A2A22, eyes: 0x3E5C52, top: 0x54718A, bottom: 0x4A4640, accent: 0xD9A441, shoes: 0x33291F, face: 0, hair_style: 1, beard: 0, outfit: 0, hat: 0, cloak: 0 } }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerProfile { pub name: String, pub look: Appearance, pub kit: u8 }
impl Default for PlayerProfile { fn default() -> Self { Self { name: "Wanderer".into(), look: Appearance::default(), kit: 0 } } }

choice!(Quality { Auto = "Auto", Low = "Low", Medium = "Medium", High = "High", Ultra = "Ultra" } default Auto);
choice!(ColorVision { Off = "Off", Protan = "Protanopia", Deutan = "Deuteranopia", Tritan = "Tritanopia" } default Off);

choice!(
/// Who imagines things for the player. Auto = local model if one is running, else an API key, else built-in imagination.
/// Claude and ChatGPT run the player's own signed-in agent over ACP and are only used when chosen.
AiProvider { Auto = "Automatic", Local = "On this Mac (Qwen)", Claude = "Claude", ChatGpt = "ChatGPT", Agent = "Any ACP agent", Server = "Any compatible server", ApiKey = "API key", Off = "Built-in only" } default Auto);

/// Per-Mac preferences.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub quality: Quality, pub view_chunks: u8, pub fps_cap: u16, pub background_fps: u16, pub battery_mode: bool, pub thermal_auto: bool,
    pub fullscreen: bool, pub fov: u8, pub render_scale_pct: u8, pub brightness_pct: u8, pub shadows: bool, pub bloom: bool, pub clouds: bool, pub particles_pct: u8, pub view_bob: bool,
    pub mouse_sensitivity_pct: u16, pub invert_y: bool, pub toggle_sprint: bool, pub toggle_crouch: bool, pub keys: Vec<(Action, u16)>,
    pub vol_master: u8, pub vol_music: u8, pub vol_world: u8, pub vol_voices: u8, pub vol_ui: u8, pub captions: bool,
    pub ui_scale_pct: u8, pub high_contrast: bool, pub reduce_motion: bool, pub reduce_flashes: bool, pub color_vision: ColorVision, pub large_text: bool, /** Simple panels instead of the valley's objects. */ pub plain_ui: bool, /** A small frame counter in the corner of play. */ pub show_fps: bool,
    pub profile: PlayerProfile, pub last_world: String, pub ai_provider: AiProvider, /** empty = the provider's default */ pub ai_model: String, /** Agent: the command that speaks ACP on stdio, e.g. `gemini --acp`. Server: base URL of an OpenAI-compatible API. Only ever typed or picked by the player, never read from a world or creation file. */ pub ai_target: String,
}
impl Default for AppSettings {
    fn default() -> Self {
        Self { quality: Quality::Auto, view_chunks: 12, fps_cap: 60, background_fps: 10, battery_mode: false, thermal_auto: true, fullscreen: false, fov: 75, render_scale_pct: 100, brightness_pct: 50, shadows: true, bloom: true, clouds: true, particles_pct: 100, view_bob: true,
            mouse_sensitivity_pct: 100, invert_y: false, toggle_sprint: false, toggle_crouch: false, keys: Vec::new(), vol_master: 80, vol_music: 60, vol_world: 90, vol_voices: 80, vol_ui: 60, captions: false,
            ui_scale_pct: 100, high_contrast: false, reduce_motion: false, reduce_flashes: false, color_vision: ColorVision::Off, large_text: false, plain_ui: false, show_fps: false, profile: PlayerProfile::default(), last_world: String::new(), ai_provider: AiProvider::Auto, ai_model: String::new(), ai_target: String::new() }
    }
}

choice!(
/// Rebindable input actions. `AppSettings::keys` holds overrides as (action, key code).
Action {
    Forward = "Walk forward", Back = "Walk back", Left = "Step left", Right = "Step right", Jump = "Jump", Sprint = "Sprint", Crouch = "Crouch",
    Dig = "Dig / attack", Use = "Place / use", Pick = "Pick block", Drop = "Drop item", Inventory = "Pack & crafting", Talk = "Talk", Describe = "Describe anything",
    Fuse = "Fuse", Cast = "Cast spell", NextSpell = "Next spell", History = "World History", Map = "Map", Camera = "Change view", HideUi = "Hide interface", Screenshot = "Screenshot", Pause = "Pause", Fly = "Fly (creative)",
} default Forward);
