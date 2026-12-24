//! Every hard cap in one place. Sim budgets count operations, never time (determinism).
pub const RULES_PER_DEF: usize = 8; pub const RULES_PER_LAW: usize = 8; pub const MODS_PER_LAW: usize = 8; pub const DIALS_PER_LAW: usize = 4;
pub const ACTIVE_LAWS: usize = 256; pub const RULE_EVALS_PER_TICK: u32 = 8000; pub const EVENTS_PER_TICK: usize = 4096; pub const EDITS_PER_TICK: usize = 2048;
pub const EFFECT_RADIUS: u8 = 8; pub const SPREAD_COUNT: u8 = 4; pub const SPAWN_COUNT: u8 = 4; pub const RING_MAX: u8 = 16; pub const DROP_COUNT: u8 = 8; pub const CHAIN_DEPTH: u8 = 4;
pub const MIN_EVERY: u16 = 20; pub const CD_SPREAD: u16 = 20; pub const CD_SPAWN: u16 = 200; pub const CD_EXPLODE: u16 = 100; pub const CD_TEACH: u16 = 1200; pub const CD_WEATHER: u16 = 6000;
pub const BUDGET_CAP: u8 = 64; pub const BUDGET_REGEN: u8 = 60; pub const SECTION_RULE_UNITS: u32 = 48; pub const SECTION_NATIVE_UNITS: u32 = 240; pub const GLOBAL_UNITS_PER_SEC: u32 = 400;
pub const RANDOM_TICKS_PER_SECTION: u32 = 16; pub const ACTIVE_CELLS_PER_TICK: usize = 4096; pub const WATER_CELLS_PER_TICK: usize = 2048; pub const LIGHT_NODES_PER_TICK: usize = 60_000; pub const PATH_NODES_PER_TICK: usize = 4000; pub const DIRTY_SECTIONS_PER_TICK: usize = 64;
pub const RUNTIME_BLOCKS: usize = 2048; pub const RUNTIME_SPECIES: usize = 512; pub const RUNTIME_ITEMS: usize = 1024; pub const RUNTIME_SPELLS: usize = 256; pub const RUNTIME_BUILDINGS: usize = 256;
pub const RUNTIME_BLOCK_CELLS: u32 = 150_000; pub const SECTION_COPIES: u32 = 16_384; pub const SECTION_COPIES_RUNTIME: u32 = 4096;
pub const ENTITIES: usize = 1536; pub const CREATURES: usize = 600; pub const PER_SPECIES: usize = 48; pub const VILLAGERS: usize = 64; pub const SAVED_ENTITIES: usize = 16_384;
/// Column rings (Chebyshev, 32 m columns).
pub const R_TICK: i32 = 4; pub const R_BLOCK: i32 = 6; pub const R_PREFETCH: i32 = 7; pub const R_UNLOAD: i32 = 9; pub const R_LOD: i32 = 16; pub const MAX_COLUMNS: usize = 400;
pub const HISTORY_ENTRIES: usize = 20_000; pub const NAME_LEN: usize = 48; pub const LORE_LEN: usize = 240; pub const SAY_LEN: usize = 240; pub const DESCRIBE_LEN: usize = 400;
