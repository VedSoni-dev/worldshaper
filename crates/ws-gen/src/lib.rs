//! World generation: pure functions of (settings, registry, position). Callable from any thread.
//!
//! Pipeline of one column (`Generator::fill`), each pass a pure function of the world position:
//!   1. `terrain::fill`      ground, water, soil layers, cliffs and overhangs, small plants   (lead)
//!   2. `caves::carve`       caves and cave biomes                                            (features agent)
//!   3. `ores::place`        ore veins                                                        (features agent)
//!   4. `trees::plant`       trees                                                            (features agent)
//!   5. `structures::place`  generated structures                                             (features agent)
//!   6. `settlements::place` roads and villages of the wild
//!   6. `Valley::decorate`   the authored Classic valley                                      (features agent)
//!
//! A pass may write only inside the column it is given. Anything that crosses a column border (a tree crown, a cave, a hut)
//! must be recomputed from its own origin by every column it touches, never read from a neighbour.
//! Docs: docs/build/gen.md.
use std::sync::Arc;
use ws_types::*;
use ws_voxel::{Column, LodTile, Section};

pub mod biome;
pub mod caves;
pub mod fixture;
pub mod lod;
pub mod noise;
pub mod ores;
pub mod settlements;
pub mod structures;
pub mod terrain;
pub mod trees;
pub mod valley;

/// Bump whenever generated blocks change for the same settings. Saves store it; `tests::frozen` pins the output.
pub const GEN_VERSION: u32 = 1;
pub const fn gen_version() -> u32 { GEN_VERSION }

/// Cells of one column: 32 x 32 x 256.
pub const COLUMN_CELLS: usize = 1024 * WORLD_HEIGHT as usize;

#[derive(Clone, Copy, Debug)] pub struct Surface { /** y of the top solid block */ pub y: i32, pub biome: u8, pub top: BlockId, pub water: bool, pub canopy: u8 }
#[derive(Clone, Debug)] pub struct Landmark { pub key: Sym, pub name: String, pub at: BlockPos, pub r: u16 }

/// Everything the terrain knows about one (x, z), before caves, trees and structures.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    /// y of the top solid terrain block.
    pub y: i32,
    /// y of the top water cell, -1 when dry. Sea water is `sea_level - 1`; lakes sit higher.
    pub water: i32,
    /// Index into `Registry::biomes` (0 when the registry has none).
    pub biome: u8,
    /// Top solid block and the block under it.
    pub top: BlockId, pub under: BlockId,
    /// Largest height step to the four neighbours, in blocks. 3 or more is bare rock.
    pub steep: u8,
    /// Climate 0..=100 after altitude and the biome mix.
    pub heat: u8, pub wet: u8,
    /// 0..=100: how mountainous the land is here.
    pub rough: u8,
}

/// Work buffer of one column. Index = x | z << 5 | y << 10 with local x, z (0..32) and y (0..256), the same order as sections.
pub struct ColumnBuf {
    pub pos: ColumnPos,
    pub cells: Vec<Cell>,
    /// Indexed x | z << 5, like everything below.
    pub biomes: [u8; 1024],
    /// y of the top solid terrain block as made by pass 1. Later passes do not update it.
    pub ground: [i16; 1024],
    /// y of the top water cell, -1 when dry.
    pub water: [i16; 1024],
}
impl ColumnBuf {
    pub fn new(pos: ColumnPos) -> Self { ColumnBuf { pos, cells: vec![Cell::AIR; COLUMN_CELLS], biomes: [0; 1024], ground: [0; 1024], water: [-1; 1024] } }
    /// Empty the buffer for another column without giving the memory back.
    pub fn reset(&mut self, pos: ColumnPos) { self.pos = pos; self.cells.fill(Cell::AIR); self.biomes = [0; 1024]; self.ground = [0; 1024]; self.water = [-1; 1024]; }
    /// World x and z of local (0, 0).
    #[inline] pub fn origin(&self) -> (i32, i32) { (self.pos.x << SECTION_BITS, self.pos.z << SECTION_BITS) }
    /// Index of a world position, None outside this column.
    #[inline] pub fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let (lx, lz) = (x - (self.pos.x << SECTION_BITS), z - (self.pos.z << SECTION_BITS));
        if (lx | lz) as u32 >= 32 || y as u32 >= WORLD_HEIGHT as u32 { None } else { Some(lx as usize | (lz as usize) << 5 | (y as usize) << 10) }
    }
    #[inline] pub fn contains(&self, x: i32, z: i32) -> bool { (((x - (self.pos.x << SECTION_BITS)) | (z - (self.pos.z << SECTION_BITS))) as u32) < 32 }
    /// Air outside the column.
    #[inline] pub fn get(&self, x: i32, y: i32, z: i32) -> Cell { self.index(x, y, z).map_or(Cell::AIR, |i| self.cells[i]) }
    /// Ignored outside the column. Returns whether it was written.
    #[inline] pub fn set(&mut self, x: i32, y: i32, z: i32, c: Cell) -> bool { match self.index(x, y, z) { Some(i) => { self.cells[i] = c; true } None => false } }
    /// Writes only into air (leaves ground, water and earlier features alone).
    #[inline] pub fn set_if_air(&mut self, x: i32, y: i32, z: i32, c: Cell) -> bool { match self.index(x, y, z) { Some(i) if self.cells[i].is_air() => { self.cells[i] = c; true } _ => false } }
    #[inline] pub fn local(&self, lx: usize, y: usize, lz: usize) -> Cell { self.cells[lx | lz << 5 | y << 10] }
    #[inline] pub fn set_local(&mut self, lx: usize, y: usize, lz: usize, c: Cell) { self.cells[lx | lz << 5 | y << 10] = c; }
    /// Terrain ground y at a world position inside this column.
    #[inline] pub fn ground_at(&self, x: i32, z: i32) -> Option<i32> { self.index(x, 0, z).map(|i| self.ground[i] as i32) }
    /// y of the highest non-air cell + 1 per (x, z), as `Column::height` wants it.
    pub fn heights(&self) -> Box<[u16; 1024]> {
        let mut h = Box::new([0u16; 1024]);
        for (i, o) in h.iter_mut().enumerate() { let mut y = WORLD_HEIGHT as usize; while y > 0 && self.cells[i | (y - 1) << 10].is_air() { y -= 1; } *o = y as u16; }
        h
    }
    /// Stable hash of the blocks, biomes and heights. Used by the frozen-output tests.
    pub fn hash(&self) -> u64 {
        let mut h = rng::hash2(self.pos.x as u32 as u64, self.pos.z as u32 as u64);
        let (mut run, mut last) = (0u64, u32::MAX);
        for c in &self.cells { if c.0 == last { run += 1; } else { h = rng::hash2(h ^ run, last as u64); last = c.0; run = 1; } }
        h = rng::hash2(h ^ run, last as u64);
        for i in 0..1024 { h = rng::hash2(h, self.biomes[i] as u64 | (self.ground[i] as u16 as u64) << 8 | (self.water[i] as u16 as u64) << 24); }
        h
    }
}

/// Block ids every pass needs, resolved once. A key the registry lacks falls back to the nearest sensible one, in the end to air.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ids { pub stone: BlockId, pub deepstone: BlockId, pub water: BlockId, pub sand: BlockId, pub gravel: BlockId, pub clay: BlockId, pub silt: BlockId, pub mud: BlockId, pub loam: BlockId, pub turf: BlockId, pub snow: BlockId, pub ice: BlockId, pub chalk: BlockId, pub rootstone: BlockId, pub peat: BlockId }

pub struct Generator {
    /// The places a world has exactly one of (story sites, clue spots, boss arenas), found on first use.
    pub(crate) story: std::sync::OnceLock<Vec<structures::Unique>>,
    pub settings: WorldSettings,
    pub reg: Arc<Registry>,
    pub ids: Ids,
    /// Terrain shape for these settings.
    pub terrain: terrain::Terrain,
    /// Biome table resolved against the registry.
    pub biomes: biome::Biomes,
    /// The authored Classic valley, when the world has one.
    pub valley: Option<valley::Valley>,
}

thread_local! { static SCRATCH: std::cell::RefCell<Option<ColumnBuf>> = const { std::cell::RefCell::new(None) }; }

impl Generator {
    pub fn new(settings: &WorldSettings, reg: Arc<Registry>) -> Self {
        let mut settings = settings.clone(); settings.sanitize();
        let ids = biome::resolve_ids(&reg);
        let biomes = biome::Biomes::new(&settings, &reg, &ids);
        let terrain = terrain::Terrain::new(&settings);
        let valley = valley::Valley::new(&settings, &reg);
        Generator { story: std::sync::OnceLock::new(), settings, reg, ids, terrain, biomes, valley }
    }
    /// y of the top sea water cell. The sea surface plane is at `sea_level`.
    #[inline] pub fn sea_y(&self) -> i32 { self.settings.sea_level as i32 - 1 }
    /// Seed for one feature kind: `g.salt("caves")`.
    pub fn salt(&self, what: &str) -> u64 { rng::hash2(self.settings.seed, rng::hash_str(what)) }

    /// Runs every pass into `buf` (which is reset first). The packed `column` is this plus light.
    pub fn fill(&self, pos: ColumnPos, buf: &mut ColumnBuf) {
        buf.reset(pos);
        terrain::fill(self, buf);
        caves::carve(self, buf);
        ores::place(self, buf);
        trees::plant(self, buf);
        structures::place(self, buf);
        settlements::place(self, buf);
        if let Some(v) = &self.valley { v.decorate(self, buf); }
    }
    /// Blocks, biomes, height and own light. Never depends on neighbours having been generated.
    pub fn column(&self, pos: ColumnPos) -> Column {
        let mut buf = SCRATCH.with(|s| s.borrow_mut().take()).unwrap_or_else(|| ColumnBuf::new(pos));
        self.fill(pos, &mut buf);
        let mut col = Column::empty(pos);
        for (s, cells) in buf.cells.as_chunks::<SECTION_VOLUME>().0.iter().enumerate() {
            let first = cells[0];
            col.sections[s] = Arc::new(if cells.iter().all(|c| *c == first) { Section::uniform(first) } else { Section::from_cells(cells) });
        }
        col.biomes = Arc::new(buf.biomes);
        col.height = buf.heights();
        SCRATCH.with(|s| *s.borrow_mut() = Some(buf));
        col.light_alone(&self.reg);
        col
    }
    /// Terrain at one position: exactly what pass 1 builds there. About 1 microsecond.
    pub fn ground(&self, x: i32, z: i32) -> Ground { terrain::ground(self, x, z) }
    /// y of the top solid terrain block; cheaper than `ground`.
    pub fn ground_y(&self, x: i32, z: i32) -> i32 { self.terrain.sample(self.valley.as_ref(), x, z).y() }
    /// `BiomeDef::tree_density` of the biome here (same unit), shaped into groves and clearings. `trees::plant` should follow it.
    pub fn tree_density(&self, x: i32, z: i32, biome: u8) -> u8 { self.biomes.tree_density(self.settings.seed, x, z, biome) }
    pub fn surface(&self, x: i32, z: i32) -> Surface {
        let g = self.ground(x, z);
        Surface { y: g.y, biome: g.biome, top: g.top, water: g.water > g.y, canopy: trees::canopy(self, x, z, &g) }
    }
    pub fn lod_tile(&self, pos: ColumnPos) -> LodTile { lod::tile(self, pos) }
    /// Named places within r blocks: the authored valley plus generated structures.
    pub fn landmarks(&self, x: i32, z: i32, r: i32) -> Vec<Landmark> {
        let mut out = Vec::new();
        if let Some(v) = &self.valley { v.landmarks(&mut out); }
        structures::landmarks(self, x, z, r, &mut out);
        settlements::landmarks(self, x, z, r, &mut out);
        let r2 = r.max(0) as i64 * r.max(0) as i64;
        out.retain(|l| { let (dx, dz) = ((l.at.x - x) as i64, (l.at.z - z) as i64); dx * dx + dz * dz <= r2 });
        out
    }
    /// Where a new player stands (feet) and which way they face.
    pub fn spawn(&self) -> (BlockPos, f32) {
        if let Some(v) = &self.valley { return v.spawn(self); }
        terrain::spawn(self)
    }
}

#[cfg(test)] mod tests;
#[cfg(test)] mod feature_tests;
