//! Settlements: villages of the wild, one candidate per 900 m cell, 600 to 1200 m from their neighbours, each with a culture that
//! fits its biome and a trade that explains why anyone lives there. Streets follow the roads to the neighbouring settlements, plots
//! line the streets on the real ground, and roads join neighbours with bridges, trail markers and signposts.
//!
//! Everything is a pure function of (settings, registry, cell): a column stamps its own part of a settlement or road and never looks
//! at another column. Sites, roads and plans are remembered per thread, so a column near a village costs a few cache lookups.
//! `Generator::settlements_near` hands the sim the same plan: homes with beds and doors, workplaces with jobs, square and bell.
use crate::{noise::{hash2, seed32}, structures, valley, ColumnBuf, Generator, Landmark};
use std::{cell::RefCell, sync::Arc};
use ws_types::*;

/// Side of a settlement cell. A site lies `JIT..2 * JIT` into its cell on both axes, so neighbours are 600 to 1200 blocks apart.
pub const CELL: i32 = 900;
const JIT: i32 = 300;
/// Nothing a settlement builds is farther than this from its centre.
pub const REACH: i32 = 100;
/// Length of the built-up part of a street.
const STREET: f32 = 78.0;

/// What ws-sim needs to people a settlement.
#[derive(Clone, Debug, PartialEq)]
pub struct Settlement {
    /// Stable for a world: the cell, packed.
    pub id: u64, pub name: String,
    /// Key of the culture (`saltwright`, `stiltfolk`, ...): building style and naming.
    pub culture: Sym,
    /// Nobody lives here any more: `homes` and `works` are empty, the buildings are ruins.
    pub abandoned: bool,
    /// Middle of the square, feet level.
    pub center: BlockPos,
    /// One entry per bed: (the bed, the free cell outside that house's door).
    pub homes: Vec<(BlockPos, BlockPos)>,
    /// (job key of content/jobs, where the worker stands).
    pub works: Vec<(Sym, BlockPos)>,
    /// Where people gather: beside the well.
    pub square: BlockPos,
    /// The bell block, or the shrine where a culture keeps no bell.
    pub bell: BlockPos,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Home, Hall, Forge, Bakery, Store, Shrine, Stall, Pan, Rack, Field, Pen, Mine, Tower, Dorm, Library, Well, Bell }
impl Kind {
    fn job(self) -> Option<&'static str> {
        Some(match self { Kind::Hall => "elder", Kind::Forge => "smith", Kind::Bakery => "baker", Kind::Store | Kind::Stall | Kind::Pan => "trader", Kind::Shrine | Kind::Library => "keeper",
            Kind::Rack => "hunter", Kind::Field => "farmer", Kind::Pen => "herder", Kind::Mine => "builder", Kind::Tower => "healer", _ => return None })
    }
    /// Loot table of a crate in such a building.
    pub fn loot(self) -> &'static str {
        match self { Kind::Hall => "inn", Kind::Stall => "market", Kind::Shrine | Kind::Library => "sacred", Kind::Home | Kind::Dorm | Kind::Tower => "home", _ => "work" }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)] enum Roof { Gable, Flat }

struct Style {
    key: &'static str, biomes: &'static [&'static str],
    wall: &'static str, base: &'static str, beam: &'static str, floor: &'static str, roof: &'static str, ridge: &'static str, kind: Roof,
    window: &'static str, door: &'static str, fence: &'static str, lamp: &'static str, path: &'static str, square: &'static str, bed: &'static str, crop: &'static str,
    /// Floor this many layers above the ground: 3 = on stilts, 7 = round a trunk.
    raise: u8, /** May stand in shallow water. */ wet: bool, /** Largest height difference across the site. */ steep: i32,
    /// Buildings every settlement of the culture has, nearest the square first; then `fill` repeats.
    core: &'static [Kind], fill: &'static [Kind],
    pre: &'static [&'static str], suf: &'static [&'static str],
}
use Kind::*;
const STYLES: &[Style] = &[
    Style { key: "saltwright", biomes: &["saltflat", "glass_dunes", "stranded_reef", "dry_steppe"], wall: "plaster_white", base: "dressed_chalk", beam: "chalk_pillar", floor: "chalk_tiles", roof: "brick_tiles", ridge: "brick_slab", kind: Roof::Flat,
        window: "saltglass_pane", door: "paleleaf_door", fence: "stone_wall", lamp: "paper_lantern", path: "chalk_tiles", square: "chalk_tiles", bed: "bed", crop: "saltwort_ripe", raise: 0, wet: false, steep: 6,
        core: &[Pan, Hall, Pan, Store, Home, Shrine], fill: &[Home, Pan, Home, Home, Stall], pre: &["Salt", "White", "Brine", "Pan", "Glass", "Crust", "Dry", "Pale"], suf: &["mere", "pans", "reach", "flats", "rake", "wick", "stead", "shine"] },
    Style { key: "stiltfolk", biomes: &["fen", "black_mire", "lantern_marsh"], wall: "willow_plank", base: "willow_plank", beam: "willow_beam", floor: "willow_plank", roof: "reed_thatch", ridge: "reed_thatch", kind: Roof::Gable,
        window: "willow_panel", door: "willow_door", fence: "willow_fence", lamp: "paper_lantern", path: "willow_slab", square: "willow_plank", bed: "hammock", crop: "mirerice_ripe", raise: 3, wet: true, steep: 5,
        core: &[Rack, Hall, Home, Rack, Store, Shrine], fill: &[Home, Home, Rack, Home, Field], pre: &["Reed", "Eel", "Mire", "Low", "Heron", "Sedge", "Lantern", "Peat"], suf: &["stilts", "wade", "moor", "walk", "pool", "stake", "holm", "water"] },
    Style { key: "terracer", biomes: &["blossom_terraces", "paleleaf_wood", "amber_grove"], wall: "half_timber", base: "cobble", beam: "paleleaf_beam", floor: "paleleaf_plank", roof: "clay_rooftile", ridge: "clay_ridge", kind: Roof::Gable,
        window: "bullseye_pane", door: "paleleaf_door", fence: "paleleaf_fence", lamp: "paper_lantern", path: "cobble", square: "stone_tiles", bed: "bed", crop: "hullgrain_ripe", raise: 0, wet: false, steep: 9,
        core: &[Field, Hall, Bakery, Field, Home, Shrine, Field], fill: &[Home, Field, Home, Store, Home, Pen], pre: &["Blossom", "Step", "Plum", "Amber", "Terrace", "Pale", "Orchard", "Sweet"], suf: &["rise", "steps", "garth", "field", "hollow", "croft", "bank", "ley"] },
    Style { key: "canopy", biomes: &["fig_jungle", "whorl_wood", "mistwood", "inverted_forest", "amber_grove"], wall: "elder_plank", base: "elder_plank", beam: "lanternfig_log", floor: "elder_plank", roof: "lanternfig_leaves", ridge: "lanternfig_leaves", kind: Roof::Flat,
        window: "elder_panel", door: "elder_door", fence: "elder_fence", lamp: "moth_lamp", path: "reed_mat", square: "elder_plank", bed: "hammock", crop: "kettleleaf_bush_ripe", raise: 7, wet: false, steep: 8,
        core: &[Home, Hall, Home, Store, Shrine, Rack], fill: &[Home, Home, Home, Field], pre: &["Fig", "High", "Bough", "Mist", "Whorl", "Lamp", "Moss", "Under"], suf: &["nest", "crown", "perch", "roost", "bower", "loft", "hang", "reach"] },
    Style { key: "cloister", biomes: &["highcrag", "sky_meadow", "rime_spires", "snowfell", "pinehold", "heather_moor", "chalk_downs"], wall: "dressed_stone", base: "dressed_stone", beam: "stone_pillar", floor: "stone_tiles", roof: "pine_shingles", ridge: "stone_slab", kind: Roof::Gable,
        window: "stained_pane_blue", door: "pine_door", fence: "stone_wall", lamp: "chandelier", path: "stone_tiles", square: "stone_tiles", bed: "bed", crop: "rimekale_ripe", raise: 0, wet: false, steep: 12,
        core: &[Library, Dorm, Shrine, Dorm, Bakery, Field], fill: &[Dorm, Field, Store, Tower], pre: &["Saint", "High", "Quiet", "Cloud", "Bell", "Stone", "Vigil", "Long"], suf: &["hold", "cloister", "watch", "rest", "silence", "crag", "abbey", "stair"] },
    Style { key: "delver", biomes: &["pinehold", "heather_moor", "singing_mesa"], wall: "pine_beam", base: "cobble", beam: "pine_log", floor: "pine_plank", roof: "pine_shingles", ridge: "pine_slab", kind: Roof::Gable,
        window: "leaded_pane", door: "pine_door", fence: "pine_fence", lamp: "shuttered_lantern", path: "gravel", square: "cobble", bed: "bed", crop: "stormradish_ripe", raise: 0, wet: false, steep: 11,
        core: &[Mine, Forge, Hall, Mine, Store, Home], fill: &[Home, Home, Mine, Home, Pen], pre: &["Pick", "Deep", "Russet", "Char", "Adit", "Hammer", "Slag", "Lode"], suf: &["delve", "shaft", "ton", "works", "pit", "camp", "drift", "bank"] },
    Style { key: "crossroads", biomes: &["dry_steppe", "flatcrown_veldt", "chalk_downs", "paleleaf_wood", "singing_mesa"], wall: "plaster_ochre", base: "mud_brick", beam: "mud_brick", floor: "brick_tiles", roof: "mud_brick", ridge: "brick_slab", kind: Roof::Flat,
        window: "paleleaf_panel", door: "paleleaf_door", fence: "stone_wall", lamp: "paper_lantern", path: "path", square: "brick_tiles", bed: "bed", crop: "hullgrain_ripe", raise: 0, wet: false, steep: 7,
        core: &[Stall, Hall, Stall, Store, Stall, Home, Bakery], fill: &[Home, Stall, Home, Pen, Home], pre: &["Four", "Dust", "Market", "Cross", "Way", "Toll", "Camel", "Ochre"], suf: &["ways", "cross", "market", "halt", "well", "meet", "gate", "stop"] },
    Style { key: "boneholt", biomes: &["bone_orchard", "ember_steppe"], wall: "wool_white", base: "bonebed", beam: "great_rib", floor: "hide_rug", roof: "wool_red", ridge: "wool_red", kind: Roof::Gable,
        window: "curtain", door: "curtain", fence: "great_rib", lamp: "candle", path: "bonedust", square: "bonebed", bed: "bedroll", crop: "cinderpod_ripe", raise: 0, wet: false, steep: 7,
        core: &[Home, Hall, Pen, Rack, Home, Shrine], fill: &[Home, Pen, Home, Rack], pre: &["Rib", "Spine", "Marrow", "Tusk", "Skull", "Jaw", "Long", "Old"], suf: &["holt", "cage", "rest", "back", "barrow", "camp", "hall", "watch"] },
    Style { key: "conclave", biomes: &["glass_dunes", "lantern_marsh", "inverted_forest", "ember_steppe", "sky_meadow"], wall: "plaster_sky", base: "carved_stone", beam: "elder_beam", floor: "elder_plank", roof: "elder_shingles", ridge: "lumen_glass", kind: Roof::Gable,
        window: "stained_pane_gold", door: "elder_door", fence: "elder_fence", lamp: "gloam_lamp", path: "stepping_stones", square: "glazed_tile_blue", bed: "bed", crop: "moonmarrow_ripe", raise: 0, wet: false, steep: 9,
        core: &[Tower, Library, Tower, Tower, Shrine, Field], fill: &[Tower, Home, Tower, Store], pre: &["Star", "Odd", "Nine", "Quill", "Moth", "Glim", "Hex", "Wand"], suf: &["conclave", "college", "towers", "study", "circle", "lectern", "moot", "folly"] },
    Style { key: "shorefolk", biomes: &["shore", "palm_strand"], wall: "tabby", base: "tabby", beam: "drowned_timber", floor: "pine_plank", roof: "thatch_stairs", ridge: "thatch_slab", kind: Roof::Gable,
        window: "bullseye_pane", door: "willow_door", fence: "willow_fence", lamp: "lure_lamp", path: "sand", square: "tabby", bed: "bed", crop: "gourd_ripe", raise: 0, wet: false, steep: 5,
        core: &[Rack, Hall, Rack, Home, Store, Shrine], fill: &[Home, Rack, Home, Home, Stall], pre: &["Gull", "Tide", "Shell", "Net", "Kelp", "Oyster", "Drift", "Spray"], suf: &["haven", "strand", "landing", "cove", "hythe", "sands", "wash", "staithe"] },
    Style { key: "fellherd", biomes: &["snowfell", "lichen_barrens", "heather_moor", "pinehold"], wall: "cobble", base: "cobble", beam: "pine_log", floor: "pine_plank", roof: "sod_roof", ridge: "sod_roof", kind: Roof::Gable,
        window: "pine_panel", door: "pine_door", fence: "stone_wall", lamp: "shuttered_lantern", path: "gravel", square: "cobble", bed: "bed", crop: "rimekale_ripe", raise: 0, wet: false, steep: 10,
        core: &[Pen, Hall, Pen, Home, Store, Shrine], fill: &[Home, Pen, Home, Forge, Home], pre: &["Wool", "Fell", "Snow", "Heather", "Cold", "Drover", "Rime", "Lamb"], suf: &["fold", "garth", "thwaite", "shiel", "side", "stead", "beck", "pen"] },
];

/// Where a settlement stands. Depends on the cell and the terrain only, never on plans or neighbours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site { pub cell: (i32, i32), /** Top ground block under the middle of the square. */ pub center: BlockPos, pub culture: u8, pub seed: u32, pub abandoned: bool }

/// A road or street: a straight run from `a` to `b` with a slow wander that is zero at both ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road { a: (f32, f32), dir: (f32, f32), pub len: f32, amp: f32, phase: f32 }
impl Road {
    fn new(a: (i32, i32), b: (i32, i32), h: u32, wander: bool) -> Road {
        let (dx, dz) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32);
        let len = (dx * dx + dz * dz).sqrt().max(1.0);
        Road { a: (a.0 as f32 + 0.5, a.1 as f32 + 0.5), dir: (dx / len, dz / len), len, amp: if wander { (len * 0.03).min(26.0) } else { 0.0 }, phase: (h % 628) as f32 / 100.0 }
    }
    #[inline] fn off(&self, s: f32) -> f32 { let u = (s / self.len).clamp(0.0, 1.0); self.amp * (std::f32::consts::PI * u).sin().powi(2) * (std::f32::consts::TAU * 2.0 * u + self.phase).sin() }
    /// Point `s` blocks from `a`.
    #[inline] fn pt(&self, s: f32) -> (f32, f32) { let o = self.off(s); (self.a.0 + self.dir.0 * s - self.dir.1 * o, self.a.1 + self.dir.1 * s + self.dir.0 * o) }
    /// (distance along from `a`, signed distance to the left of the line).
    #[inline] fn dist(&self, x: f32, z: f32) -> (f32, f32) { let (rx, rz) = (x - self.a.0, z - self.a.1); let s = rx * self.dir.0 + rz * self.dir.1; (s, -rx * self.dir.1 + rz * self.dir.0 - self.off(s)) }
}
/// A street: the first `STREET` blocks of a road, seen from one end.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spoke { road: Road, rev: bool }
impl Spoke {
    #[inline] fn s(&self, s: f32) -> f32 { if self.rev { self.road.len - s } else { s } }
    #[inline] fn pt(&self, s: f32) -> (f32, f32) { self.road.pt(self.s(s)) }
    /// Unit vector pointing away from the square along the street.
    #[inline] fn out(&self) -> (f32, f32) { if self.rev { (-self.road.dir.0, -self.road.dir.1) } else { self.road.dir } }
    #[inline] fn dist(&self, x: f32, z: f32) -> (f32, f32) { let (s, d) = self.road.dist(x, z); (self.s(s), d) }
}

/// One building of a plan, ready to stamp.
pub struct Built { pub kind: Kind, pub def: StructureDef, pub origin: BlockPos, pub rot: u8, /** Free cell outside the door. */ pub door: BlockPos }
pub struct Plan {
    pub site: Site, pub settlement: Settlement, pub built: Vec<Built>,
    spokes: Vec<Spoke>, square_r: i32,
    /// Cells of the little paths from doors to their street.
    walks: Vec<(i32, i32, i32)>,
    /// Things that stand on the ground wherever it is: (x, z, first and last layer above the ground, block).
    props: Vec<(i32, i32, i8, i8, Sym)>,
}

// ---------------------------------------------------------------------------------------------- building a house in a box
struct B { sx: i32, sy: i32, sz: i32, c: Vec<u8>, pal: Vec<Sym>, door: (i32, i32, i32), beds: Vec<(i32, i32, i32)>, work: Option<(i32, i32, i32)>, bell: Option<(i32, i32, i32)> }
impl B {
    fn new(sx: i32, sy: i32, sz: i32) -> B { B { sx, sy, sz, c: vec![0; (sx * sy * sz) as usize], pal: vec![Sym::new("air")], door: (sx / 2, 1, sz), beds: Vec::new(), work: None, bell: None } }
    fn id(&mut self, k: &str) -> u8 {
        let s = Sym::new(k);
        if let Some(i) = self.pal.iter().skip(1).position(|p| *p == s) { return i as u8 + 1; }
        if self.pal.len() >= 60 { return 1; }
        self.pal.push(s); (self.pal.len() - 1) as u8
    }
    fn set(&mut self, x: i32, y: i32, z: i32, k: &str) { if x >= 0 && y >= 0 && z >= 0 && x < self.sx && y < self.sy && z < self.sz { let i = self.id(k); self.c[(x + z * self.sx + y * self.sx * self.sz) as usize] = i; } }
    fn clear(&mut self, x: i32, y: i32, z: i32) { if x >= 0 && y >= 0 && z >= 0 && x < self.sx && y < self.sy && z < self.sz { self.c[(x + z * self.sx + y * self.sx * self.sz) as usize] = 0; } }
    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, k: &str) { for y in y0..=y1 { for z in z0..=z1 { for x in x0..=x1 { self.set(x, y, z, k); } } } }
    #[allow(clippy::too_many_arguments)]
    fn ring(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, k: &str) { for y in y0..=y1 { for z in z0..=z1 { for x in x0..=x1 { if x == x0 || x == x1 || z == z0 || z == z1 { self.set(x, y, z, k); } } } } }
    /// Time and weather: most of the roof gone, the top of the walls ragged, nothing left that glows or can be slept in.
    fn ruin(&mut self, h: u32, top: i32) {
        for y in 0..self.sy { for z in 0..self.sz { for x in 0..self.sx {
            let i = (x + z * self.sx + y * self.sx * self.sz) as usize;
            if self.c[i] == 0 || self.pal[self.c[i] as usize].as_str() == "air" { continue; }
            let r = hash2(h ^ (y as u32).wrapping_mul(0x9E37), x, z) % 100;
            if (y > top && r < 62) || (y == top && r < 35) || (y == top - 1 && r < 12) { self.c[i] = 0; }
        } } }
        let (web, rub) = (Sym::new("cobweb"), Sym::new("rubble"));
        for p in self.pal.iter_mut().skip(1) {
            match p.as_str() { "bed" | "hammock" | "bedroll" | "candle" | "table" | "chair" => *p = rub, "paper_lantern" | "moth_lamp" | "chandelier" | "shuttered_lantern" | "gloam_lamp" | "lure_lamp" | "lamp_post" => *p = web, _ => {} }
        }
        self.beds.clear(); self.work = None;
    }
    fn def(&self) -> StructureDef {
        let ch = |i: u8| match i { 0 => b'.', 1..=26 => b'a' + i - 1, 27..=52 => b'A' + i - 27, _ => b'0' + (i - 53).min(9) } as char;
        let layers = (0..self.sy).map(|y| (0..self.sz).map(|z| (0..self.sx).map(|x| ch(self.c[(x + z * self.sx + y * self.sx * self.sz) as usize])).collect::<String>()).collect()).collect();
        StructureDef { size: (self.sx as u8, self.sy as u8, self.sz as u8), palette: self.pal.clone(), layers, ..Default::default() }
    }
}

/// Interior size (w along x, d along z) of a building kind in a style.
fn dims(kind: Kind, st: &Style, h: u32) -> (i32, i32) {
    if st.raise == 7 { return (5, 5); }
    match kind { Home => (5 + 2 * (h & 1) as i32, 5 + 2 * (h >> 1 & 1) as i32), Hall => (9, 7), Forge | Bakery => (7, 5), Store => (5, 5), Library => (7, 7), Dorm => (9, 5), _ => (5, 5) }
}

/// A walled, roofed building of the style with the furniture of its kind. The door is in the south wall.
fn house(st: &Style, kind: Kind, h: u32) -> (B, i32) {
    let (w, d) = dims(kind, st, h);
    let f = st.raise as i32;                                        // floor layer
    let wh = if matches!(kind, Hall | Library) { 4 } else { 3 };       // wall height
    let roof_h = if st.kind == Roof::Gable { (d + 3) / 2 + 1 } else { 2 };
    let mut b = B::new(w + 2, f + wh + roof_h + 1 + if st.raise == 7 { 3 } else { 0 }, d + 2);
    let (mx, mz) = (1 + w / 2, 1 + d / 2);
    if f > 0 {
        if st.raise == 7 {                                          // a great trunk through the middle, a ladder on its south face
            b.fill(mx, 0, mz, mx, f + wh + 2, mz, st.beam);
            for y in 1..=f { b.set(mx, y, mz + 1, "ladder"); }
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] { b.set(mx + dx, f - 1, mz + dz, st.beam); }   // boughs under the floor
        } else {
            for (x, z) in [(1, 1), (w, 1), (1, d), (w, d), (mx, d)] { b.fill(x, 0, z, x, f - 1, z, st.beam); }
            for y in 1..=f { b.set(mx, y, d + 1, "ladder"); }
        }
    }
    b.fill(1, f, 1, w, f, d, st.floor); b.ring(1, f, 1, w, f, d, st.base);
    for y in f + 1..=f + wh { b.fill(2, y, 2, w - 1, y, d - 1, "air"); b.ring(1, y, 1, w, y, d, if y == f + 1 { st.base } else { st.wall }); for (x, z) in [(1, 1), (w, 1), (1, d), (w, d)] { b.set(x, y, z, st.beam); } }
    if st.raise == 7 { b.fill(mx, f, mz, mx, f + wh, mz, st.beam); b.set(mx, f, mz + 1, "ladder"); }
    b.set(mx, f + 1, d, st.door); b.set(mx, f + 2, d, st.door);
    for (x, z) in [(1, mz), (w, mz), (mx - 1, 1)] { b.set(x, f + 2, z, st.window); }
    if w >= 7 { b.set(mx - 2, f + 2, d, st.window); b.set(mx + 2, f + 2, d, st.window); }
    let top = f + wh;
    match st.kind {
        Roof::Gable => {
            let mut j = 0;
            loop {
                let (b0, b1) = (j, d + 1 - j);
                if b0 > b1 { break; }
                let y = top + j;
                for x in 0..=w + 1 { let k = if b0 == b1 { st.ridge } else { st.roof }; b.set(x, y, b0, k); b.set(x, y, b1, k); }
                if y > top { for z in b0 + 1..b1 { for x in 1..=w { if x == 1 || x == w { b.set(x, y, z, st.wall); } else { b.set(x, y, z, "air"); } } } }
                j += 1;
            }
            if st.raise != 7 { b.fill(2, top + 1, mz, w - 1, top + 1, mz, st.beam); }                  // tie beam, and the lamp under it
        }
        Roof::Flat => {
            b.fill(1, top + 1, 1, w, top + 1, d, st.roof);
            if st.raise == 7 { b.fill(0, top + 1, 0, w + 1, top + 1, d + 1, st.roof); b.fill(1, top + 2, 1, w, top + 2, d, st.roof); b.fill(mx, top + 1, mz, mx, top + 2, mz, st.beam); }
            else { for z in 1..=d { for x in 1..=w { if (x == 1 || x == w || z == 1 || z == d) && (x + z) % 2 == 0 { b.set(x, top + 2, z, st.ridge); } } } }
        }
    }
    let lamp_x = if st.raise == 7 { mx + 1 } else { mx };
    if st.lamp == "candle" { b.set(2, f + 1, d - 1, "candle"); } else { b.set(lamp_x, top, mz, st.lamp); }
    let y = f + 1;
    let hearth = st.raise == 0 && st.wall != "wool_white";
    match kind {
        Home => {
            b.set(2, y, 2, st.bed); b.beds.push((2, y, 2));
            if w >= 7 { b.set(w - 1, y, 2, st.bed); b.beds.push((w - 1, y, 2)); }
            if d >= 7 && h & 4 != 0 { b.set(2, y, 4, st.bed); b.beds.push((2, y, 4)); }
            if hearth { b.set(mx, y, 2, "hearth"); }
            b.set(w - 1, y, d - 1, "table"); b.set(w - 1, y, d - 2, "chair"); b.set(2, y, d - 1, if h & 8 != 0 { "barrel" } else { "clay_pot" });
        }
        Dorm => { for x in [2, 4, 6, 8] { b.set(x, y, 2, st.bed); b.beds.push((x, y, 2)); } b.set(2, y, d - 1, "clay_pot"); b.set(w - 1, y, d - 1, "candle"); }
        Hall => {
            b.set(2, y, 2, st.bed); b.beds.push((2, y, 2));
            if hearth { b.set(mx, y, 2, "hearth"); }
            for x in [4, 6] { b.set(x, y, 4, "table"); b.set(x, y, 5, "chair"); }
            b.set(w - 1, y, 2, "barrel"); b.set(w - 1, y, 3, "barrel"); b.set(2, y, d - 1, "bookshelf"); b.set(mx + 1, y, d - 1, "high_seat"); b.work = Some((mx, y, mz));
        }
        Forge => { b.set(2, y, 2, "forge"); b.set(3, y, 2, "bench"); b.set(w - 1, y, 2, "barrel"); b.set(w - 1, y, d - 1, "strongbox"); b.work = Some((3, y, 3)); b.fill(2, top + 1, 2, 2, top + 3, 2, "dark_brick"); }
        Bakery => { b.set(2, y, 2, "kiln"); b.set(3, y, 2, "bench"); b.set(w - 1, y, 2, "grain_sack"); b.set(w - 1, y, 3, "grain_sack"); b.set(w - 1, y, d - 1, "barrel"); b.set(2, y, d - 1, "table"); b.work = Some((3, y, 3)); }
        Store => { b.set(2, y, 2, "barrel"); b.set(3, y, 2, "barrel"); b.set(2, y + 1, 2, "barrel"); b.set(w - 1, y, 2, "crate"); b.set(w - 1, y, d - 1, "market_counter"); b.set(2, y, d - 1, "basket"); b.work = Some((mx, y, mz)); }
        Library => { for z in [2, 4] { for x in [2, w - 1] { b.set(x, y, z, "bookshelf"); b.set(x, y + 1, z, "bookshelf"); } } b.set(mx, y, 2, "bookshelf"); b.set(mx, y, mz, "table"); b.set(mx, y, mz + 1, "chair"); b.set(mx, y + 1, mz, "candle"); b.work = Some((mx - 1, y, mz)); }
        _ => {}
    }
    b.door = if f > 0 { (mx, 1, if st.raise == 7 { mz + 2 } else { d + 2 }) } else { (mx, 1, d + 1) };
    if st.raise == 7 { b.set(mx, f + 1, d, "air"); b.set(mx, f + 2, d, st.wall); b.set(mx, f + 1, mz + 1, "air"); b.set(mx, f + 2, mz + 1, "air"); }   // no outer door up a tree: you arrive by the trunk
    (b, top)
}

/// Open-air workplaces, the well, the bell and the mage's tower.
fn special(st: &Style, kind: Kind, h: u32) -> (B, i32) {
    match kind {
        Pan => {
            let mut b = B::new(7, 3, 7);
            b.fill(0, 0, 0, 6, 0, 6, "clay"); b.ring(0, 1, 0, 6, 1, 6, "brick"); b.fill(1, 1, 1, 5, 1, 5, if h & 1 == 0 { "water" } else { "salt_crystal" });
            if h & 2 != 0 { b.fill(1, 1, 1, 2, 1, 5, "salt_crystal"); b.set(3, 2, 3, "salt_crystal"); }
            b.door = (3, 2, 7); b.work = Some((3, 2, 7)); (b, 1)
        }
        Rack => {
            let mut b = B::new(5, 4, 3);
            for x in [0, 4] { b.fill(x, 1, 1, x, 2, 1, st.fence); }
            b.fill(0, 3, 1, 4, 3, 1, "pine_slab"); b.set(1, 2, 1, "ropevine"); b.set(3, 2, 1, "ropevine"); b.set(2, 1, 0, "fish_trap"); b.set(4, 1, 0, "barrel"); b.set(0, 1, 2, "basket");
            b.door = (2, 1, 3); b.work = Some((2, 1, 2)); (b, 2)
        }
        Field => {
            let mut b = B::new(9, 4, 7);
            b.fill(0, 0, 0, 8, 0, 6, "tilled_soil"); b.ring(0, 0, 0, 8, 0, 6, st.base); b.fill(0, 1, 0, 8, 3, 6, "air");
            for z in 1..=5 { for x in 1..=7 { if !hash2(h, x, z).is_multiple_of(7) { b.set(x, 1, z, st.crop); } } }
            b.set(4, 0, 3, "well"); b.clear(4, 1, 3); b.set(4, 1, 3, "air"); b.set(1, 1, 1, "scarecrow"); b.set(8, 0, 3, "tilled_soil"); b.set(8, 0, 3, st.floor);
            b.door = (9, 1, 3); b.work = Some((8, 1, 3)); (b, 1)
        }
        Pen => {
            let mut b = B::new(7, 3, 7);
            b.ring(0, 1, 0, 6, 1, 6, st.fence); b.clear(3, 1, 6); b.set(1, 1, 1, "hay_bale"); b.set(2, 1, 1, "hay_bale"); b.set(5, 0, 1, "well"); b.set(5, 1, 5, "grain_sack");
            b.door = (3, 1, 7); b.work = Some((3, 1, 5)); (b, 1)
        }
        Stall => {
            let mut b = B::new(5, 4, 4);
            b.fill(1, 1, 1, 3, 1, 1, "market_counter"); for x in [0, 4] { b.fill(x, 1, 0, x, 2, 0, st.fence); b.fill(x, 1, 2, x, 2, 2, st.fence); }
            b.fill(0, 3, 0, 4, 3, 2, if h & 1 == 0 { "awning" } else { "striped_awning" }); b.set(1, 2, 1, "basket"); b.set(3, 2, 1, if h & 2 == 0 { "scales" } else { "clay_pot" }); b.set(2, 1, 0, "barrel");
            b.door = (2, 1, 3); b.work = Some((2, 1, 0)); (b, 2)
        }
        Shrine => {
            let mut b = B::new(5, 6, 5);
            b.fill(0, 0, 0, 4, 0, 4, st.square); for (x, z) in [(0, 0), (4, 0), (0, 4), (4, 4)] { b.fill(x, 1, z, x, 3, z, st.beam); }
            b.fill(0, 4, 0, 4, 4, 4, if st.kind == Roof::Flat { st.roof } else { st.ridge }); b.fill(1, 5, 1, 3, 5, 3, st.ridge); b.set(2, 1, 2, st.base); b.set(2, 2, 2, "shrine"); b.set(1, 1, 2, "candle"); b.set(3, 1, 2, "candle"); b.set(2, 3, 1, st.lamp);
            if st.lamp == "candle" { b.set(2, 3, 1, "air"); }
            b.door = (2, 1, 5); b.work = Some((2, 1, 3)); b.bell = Some((2, 2, 2)); (b, 4)
        }
        Mine => {
            let mut b = B::new(5, 14, 5);                           // ten layers under the ground, the head frame above
            let g = 10;
            b.fill(0, 0, 0, 4, g - 1, 4, "stone"); b.fill(1, 1, 1, 3, 2, 3, "air"); b.fill(2, 3, 2, 2, g, 2, "air"); for y in 1..=g { b.set(2, y, 2, "ladder"); }
            b.set(1, 1, 1, "russet_ore"); b.set(3, 1, 1, "char_seam"); b.set(1, 2, 1, "char_seam"); b.set(3, 1, 3, "crate"); b.set(1, 1, 3, "candle"); b.fill(2, 1, 1, 2, g - 1, 1, "stone");
            b.ring(1, g, 1, 3, g, 3, "cobble"); b.set(2, g, 2, "ladder"); b.set(2, g, 1, "cobble");
            for (x, z) in [(0, 0), (4, 0), (0, 4), (4, 4)] { b.fill(x, g, z, x, g + 2, z, st.beam); }
            b.fill(0, g + 3, 0, 4, g + 3, 4, "pine_slab"); b.set(4, g + 1, 2, "barrel"); b.set(0, g + 1, 2, "rubble"); b.set(0, g, 2, "gravel");
            b.door = (2, g + 1, 5); b.work = Some((2, g + 1, 3)); (b, g + 2)
        }
        Tower => {
            let floors = 2 + (h % 2) as i32; let top = floors * 4;
            let mut b = B::new(7, top + 5, 7);
            let disc = |x: i32, z: i32, r: i32| (x - 3) * (x - 3) + (z - 3) * (z - 3) <= r;
            for y in 0..=top { for z in 0..7 { for x in 0..7 {
                if disc(x, z, 10) { let wall = !disc(x, z, 5); b.set(x, y, z, if wall { if y % 4 == 0 { st.base } else { st.wall } } else if y % 4 == 0 { st.floor } else { "air" }); }
            } } }
            for y in 1..=top { b.set(3, y, 1, "ladder"); }
            for (i, r) in [10, 5, 2, 0].iter().enumerate() { for z in 0..7 { for x in 0..7 { if disc(x, z, *r) { b.set(x, top + 1 + i as i32, z, if i == 3 { st.ridge } else { st.roof }); } } } }
            for z in 1..6 { for x in 1..6 { if disc(x, z, 5) { b.set(x, top + 1, z, "air"); } } }
            b.set(3, 1, 6, st.door); b.set(3, 2, 6, st.door);
            for k in 0..floors { let y = k * 4 + 2; b.set(0, y, 3, st.window); b.set(6, y, 3, st.window); b.set(3, y + 1, 5, st.lamp); }
            b.set(2, 1, 4, "bookshelf"); b.set(4, 1, 4, "table"); b.set(4, 2, 4, "candle"); b.set(2, 1, 2, "clay_pot");
            b.set(4, top - 3, 4, st.bed); b.beds.push((4, top - 3, 4)); b.set(2, top - 3, 4, "bookshelf"); b.set(4, top - 3, 2, "strongbox");
            b.door = (3, 1, 7); b.work = Some((3, 1, 3)); (b, top)
        }
        Well => {
            let mut b = B::new(3, 5, 3);
            b.ring(0, 0, 0, 2, 0, 2, st.base); b.set(1, 0, 1, "well"); b.set(1, 1, 1, "well"); b.set(0, 1, 1, st.fence); b.set(2, 1, 1, st.fence); b.set(0, 2, 1, st.fence); b.set(2, 2, 1, st.fence); b.fill(0, 3, 1, 2, 3, 1, st.ridge);
            b.door = (1, 1, 3); (b, 3)
        }
        _ => {
            let mut b = B::new(3, 5, 1);                             // the bell frame
            b.fill(0, 0, 0, 2, 0, 0, st.base); b.fill(0, 1, 0, 0, 3, 0, st.beam); b.fill(2, 1, 0, 2, 3, 0, st.beam); b.fill(0, 4, 0, 2, 4, 0, st.beam); b.set(1, 3, 0, "bell");
            b.door = (1, 1, 1); b.bell = Some((1, 3, 0)); (b, 4)
        }
    }
}

// ---------------------------------------------------------------------------------------------- sites and roads
fn salt(g: &Generator) -> u32 { seed32(g.settings.seed, 0x005E_771E) }
#[inline] fn in_valley(g: &Generator, x: i32, z: i32, pad: i32) -> bool { g.valley.is_some() && x.abs() < valley::HALF + valley::BLEND + pad && z.abs() < valley::HALF + valley::BLEND + pad }

fn site_new(g: &Generator, cx: i32, cz: i32) -> Option<Site> {
    let h0 = hash2(salt(g), cx, cz);
    if h0 % 100 >= 88 { return None; }
    let lim = g.settings.size.half_extent().min(WORLD_LIMIT) - 160;
    for t in 0..4u32 {
        let h = hash2(h0 ^ t.wrapping_mul(0x85EB_CA6B), cz, cx);
        let (x, z) = (cx * CELL + JIT + (h % JIT as u32) as i32, cz * CELL + JIT + (h / 977 % JIT as u32) as i32);
        if x.abs() > lim || z.abs() > lim || in_valley(g, x, z, REACH + 40) { continue; }
        let gr = g.ground(x, z);
        if gr.water > gr.y { continue; }
        let Some(biome) = g.reg.biomes.get(gr.biome as usize).map(|b| b.key.as_str()) else { continue };
        // Magicians settle where they like, now and then; everyone else where their trade is.
        let fits: Vec<usize> = STYLES.iter().enumerate().filter(|(_, s)| s.biomes.contains(&biome)).map(|(i, _)| i).collect();
        let culture = if h >> 9 & 15 == 0 { 8 } else if fits.is_empty() { continue } else { fits[(h >> 13) as usize % fits.len()] };
        let st = &STYLES[culture];
        // The ground must be something a street can cross.
        let (mut lo, mut hi, mut wet) = (gr.y, gr.y, 0);
        for k in 0..16 { let a = k as f32 * 0.785 + 0.2; let rr = if k < 8 { 30.0 } else { 62.0 }; let c = g.ground(x + (a.cos() * rr) as i32, z + (a.sin() * rr) as i32); lo = lo.min(c.y); hi = hi.max(c.y); if c.water > c.y { wet += 1; } }
        if hi - lo > st.steep + 3 || wet > if st.wet || culture == 9 { 11 } else { 4 } { continue; }
        return Some(Site { cell: (cx, cz), center: BlockPos::new(x, gr.y, z), culture: culture as u8, seed: h, abandoned: (h >> 20).is_multiple_of(9) });
    }
    None
}
/// The road between two sites, if the ground lets one be built: not through the valley, not across open water.
fn road_new(g: &Generator, a: &Site, b: &Site) -> Option<Way> {
    let r = Road::new((a.center.x, a.center.z), (b.center.x, b.center.z), a.seed ^ b.seed.rotate_left(7), true);
    let (mut wet, mut run, mut worst) = (0, 0, 0);
    for i in 1..32 {
        let (x, z) = r.pt(r.len * i as f32 / 32.0);
        if in_valley(g, x as i32, z as i32, 24) { return None; }
        let c = g.ground(x as i32, z as i32);
        if c.water > c.y { wet += 1; run += 1; worst = worst.max(run); } else { run = 0; }
    }
    (wet <= 6 && worst <= 2).then(|| Way { spans: Arc::new(spans(g, &r)), road: r })
}

/// A stretch of a road over water: from s0 to s1 along it, with the height of the bank at each end.
type Span = (f32, f32, i32, i32);
/// A road between two settlements and where it needs bridges.
#[derive(Clone)] struct Way { road: Road, spans: Arc<Vec<Span>> }
#[derive(Clone)] struct CellInfo { east: Option<Way>, south: Option<Way> }
/// A way out of the authored valley: a trail of straight legs over valley ground, then a road to the nearest settlement that can be reached.
struct Link { trail: Vec<Road>, way: Way, cell: (i32, i32) }
/// North through The Gap from the end of the village path; east past Glasswater and down the stream to the Sink.
const TRAILS: [&[(i32, i32)]; 2] = [
    &[(10, -232), (10, -300), (13, -414)],
    &[(84, 26), (99, 8), (124, 4), (146, 20), (178, 34), (212, 12), (254, 3), (284, -19), (330, -24), (414, -24)],
];
fn links_new(g: &Generator, fp: u64) -> Vec<Link> {
    let mut out = Vec::new();
    if g.valley.is_none() { return out; }
    for (ti, pts) in TRAILS.iter().enumerate() {
        let end = pts[pts.len() - 1];
        let node = Site { cell: (i32::MIN, ti as i32), center: BlockPos::new(end.0, g.ground_y(end.0, end.1), end.1), culture: 0, seed: hash2(salt(g), 77, ti as i32), abandoned: false };
        let (cx, cz) = (end.0.div_euclid(CELL), end.1.div_euclid(CELL));
        let mut near: Vec<(i64, Site)> = Vec::new();
        for dz in -2..=2 { for dx in -2..=2 { if let Some(s) = site(g, fp, cx + dx, cz + dz) { near.push((((s.center.x - end.0) as i64).pow(2) + ((s.center.z - end.1) as i64).pow(2), s)); } } }
        near.sort_by_key(|e| (e.0, e.1.cell));
        for (_, s) in near.iter().take(6) {
            if out.iter().any(|l: &Link| l.cell == s.cell) { continue; }
            if let Some(way) = road_new(g, &node, s) {
                out.push(Link { trail: pts.windows(2).map(|w| Road::new(w[0], w[1], 0, false)).collect(), way, cell: s.cell });
                break;
            }
        }
    }
    out
}
fn links(g: &Generator, fp: u64) -> Arc<Vec<Link>> {
    if let Some(v) = LINKS.with(|c| c.borrow().iter().find(|e| e.0 == fp).map(|e| e.1.clone())) { return v; }
    let v = Arc::new(links_new(g, fp));
    LINKS.with(|c| { let mut c = c.borrow_mut(); if c.len() >= 4 { c.remove(0); } c.push((fp, v.clone())); });
    v
}
fn spans(g: &Generator, r: &Road) -> Vec<Span> {
    // The ground along the road, every two blocks: (land height, water height or -1).
    let n = (r.len / 2.0) as usize;
    let prof: Vec<(i32, i32)> = (0..=n).map(|i| { let (x, z) = r.pt(i as f32 * 2.0); let c = g.ground(x.floor() as i32, z.floor() as i32); (c.y, if c.water > c.y { c.water } else { -1 }) }).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i <= n {
        if prof[i].1 < 0 { i += 1; continue; }
        let (i0, water) = (i, prof[i].1);
        while i <= n && prof[i].1 >= 0 { i += 1; }
        let i1 = i - 1;
        // A bridge springs from the shoulder of each bank, not from the waterline: the highest ground within 16 blocks, at most 9 above the water.
        let bank = |range: &mut dyn Iterator<Item = usize>| -> (usize, i32) {
            let mut best: Option<(usize, i32)> = None;
            for j in range { if prof[j].1 >= 0 { break; } let h = prof[j].0.min(water + 9); if best.is_none_or(|b| h > b.1) { best = Some((j, h)); } }
            best.unwrap_or((i0, water + 1))
        };
        let (j0, y0) = bank(&mut (i0.saturating_sub(8)..i0).rev());
        let (j1, y1) = bank(&mut (i1 + 1..(i1 + 9).min(n + 1)));
        let (j0, j1) = (if j0 > i0 { i0 } else { j0 }, if j1 < i1 { i1 } else { j1 });
        out.push((j0 as f32 * 2.0, j1 as f32 * 2.0 + 0.5, y0.max(water + 1), y1.max(water + 1)));
    }
    out
}
thread_local! {
    static SITES: RefCell<Vec<(u64, i32, i32, Option<Site>)>> = const { RefCell::new(Vec::new()) };
    static CELLS: RefCell<Vec<(u64, i32, i32, Arc<CellInfo>)>> = const { RefCell::new(Vec::new()) };
    static PLANS: RefCell<Vec<(u64, i32, i32, Arc<Plan>)>> = const { RefCell::new(Vec::new()) };
    static LINKS: RefCell<Vec<(u64, Arc<Vec<Link>>)>> = const { RefCell::new(Vec::new()) };
    static SOFT: RefCell<(usize, usize, Arc<Vec<u8>>)> = RefCell::new((0, 0, Arc::new(Vec::new())));
}
/// Tells one generator from another in the per-thread caches.
fn print(g: &Generator) -> u64 {
    let s = &g.settings;
    rng::hash2(rng::hash2(s.seed, s.sea_level as u64 ^ (s.size.half_extent() as u64) << 16 ^ (g.valley.is_some() as u64) << 40), Arc::as_ptr(&g.reg) as usize as u64 ^ (g.ground_y(7717, -5519) as u64) << 48)
}
fn cached<T: Clone>(store: &'static std::thread::LocalKey<RefCell<Vec<(u64, i32, i32, T)>>>, cap: usize, key: (u64, i32, i32), make: impl FnOnce() -> T) -> T {
    if let Some(v) = store.with(|c| c.borrow().iter().find(|e| (e.0, e.1, e.2) == key).map(|e| e.3.clone())) { return v; }
    let v = make();
    store.with(|c| { let mut c = c.borrow_mut(); if c.len() >= cap { c.remove(0); } c.push((key.0, key.1, key.2, v.clone())); });
    v
}
/// The site of a cell, if it has one.
pub fn site(g: &Generator, fp: u64, cx: i32, cz: i32) -> Option<Site> { cached(&SITES, 96, (fp, cx, cz), || site_new(g, cx, cz)) }
fn cell(g: &Generator, fp: u64, cx: i32, cz: i32) -> Arc<CellInfo> {
    cached(&CELLS, 48, (fp, cx, cz), || {
        let s = site(g, fp, cx, cz);
        let link = |ox: i32, oz: i32| s.as_ref().and_then(|a| site(g, fp, cx + ox, cz + oz).and_then(|b| road_new(g, a, &b)));
        Arc::new(CellInfo { east: link(1, 0), south: link(0, 1) })
    })
}
/// 1 trunk, 2 leaves and what hangs from them, 3 small plants a path tramples.
fn soft(reg: &Arc<Registry>) -> Arc<Vec<u8>> {
    SOFT.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != Arc::as_ptr(reg) as usize || c.1 != reg.blocks.len() {
            let (trunk, leaf, plant) = (sym!("trunk"), sym!("leaf"), sym!("plant"));
            let v = reg.blocks.iter().map(|b| if b.tags.contains(&trunk) { 1 } else if b.tags.contains(&leaf) || (b.shape == Shape::Hanging && (b.tags.contains(&plant) || b.tags.contains(&sym!("natural")))) { 2 }
                else if matches!(b.shape, Shape::Cross | Shape::Tuft | Shape::Crop | Shape::Mushroom | Shape::Carpet) && b.tags.contains(&plant) { 3 } else { 0 }).collect();
            *c = (Arc::as_ptr(reg) as usize, reg.blocks.len(), Arc::new(v));
        }
        c.2.clone()
    })
}

// ---------------------------------------------------------------------------------------------- the plan
fn name(st: &Style, h: u32) -> String { format!("{}{}", st.pre[(h >> 3) as usize % st.pre.len()], st.suf[(h >> 11) as usize % st.suf.len()]) }

fn plan_new(g: &Generator, fp: u64, s: Site) -> Plan {
    let st = &STYLES[s.culture as usize];
    let (cx, cz) = s.cell;
    let c = s.center;
    // Streets: the roads to the neighbours, then stubs until there are at least two.
    let mut spokes: Vec<Spoke> = Vec::new();
    let here = cell(g, fp, cx, cz);
    if let Some(r) = &here.east { spokes.push(Spoke { road: r.road, rev: false }); }
    if let Some(r) = &here.south { spokes.push(Spoke { road: r.road, rev: false }); }
    if let Some(r) = &cell(g, fp, cx - 1, cz).east { spokes.push(Spoke { road: r.road, rev: true }); }
    if let Some(r) = &cell(g, fp, cx, cz - 1).south { spokes.push(Spoke { road: r.road, rev: true }); }
    for l in links(g, fp).iter().filter(|l| l.cell == s.cell) { spokes.push(Spoke { road: l.way.road, rev: true }); }
    let want = 2 + (s.seed >> 5 & 1) as usize;
    let mut k = 0u32;
    while spokes.len() < want && k < 8 {
        k += 1;
        // Of sixteen directions, the driest and most level one that is not already a street.
        let mut best = (f32::MAX, 0.0f32);
        for i in 0..16 {
            let a = i as f32 * std::f32::consts::FRAC_PI_8 + (s.seed % 39) as f32 / 100.0;
            let (ax, az) = (a.cos(), a.sin());
            if spokes.iter().any(|q| { let o = q.out(); o.0 * ax + o.1 * az > 0.5 }) { continue; }
            let mut cost = (hash2(s.seed, i, k as i32) % 5) as f32;
            for dist in [22.0f32, 44.0, 66.0] { let gr = g.ground(c.x + (ax * dist) as i32, c.z + (az * dist) as i32); cost += if gr.water > gr.y { 60.0 } else { (gr.y - c.y).abs() as f32 * 3.0 + gr.steep as f32 * 2.0 }; }
            if cost < best.0 { best = (cost, a); }
        }
        let a = best.1;
        let end = (c.x + (a.cos() * (STREET + 4.0)) as i32, c.z + (a.sin() * (STREET + 4.0)) as i32);
        spokes.push(Spoke { road: Road::new((c.x, c.z), end, 0, false), rev: false });
    }
    let n = 4 + (s.seed >> 7) as usize % 11;                        // 4..=14 buildings
    let square_r = 5 + (n as i32) / 5;
    let mut built: Vec<Built> = Vec::new();
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut walks = Vec::new();
    let mut homes = Vec::new(); let mut works = Vec::new();
    let mut bell = None;
    let world = |def: &StructureDef, o: BlockPos, rot: u8, l: (i32, i32, i32)| { let (rx, rz) = structures::rot_point(def, rot, l.0, l.2); BlockPos::new(o.x + rx, o.y + l.1, o.z + rz) };
    let mut put = |b: B, kind: Kind, origin: BlockPos, rot: u8, built: &mut Vec<Built>| {
        let def = b.def();
        let door = world(&def, origin, rot, b.door);
        if !s.abandoned {
            for bed in &b.beds { homes.push((world(&def, origin, rot, *bed), door)); }
            if let (Some(j), Some(w)) = (kind.job(), b.work) { works.push((Sym::new(j), world(&def, origin, rot, w))); }
        }
        if let Some(p) = b.bell && (bell.is_none() || kind == Bell) { bell = Some(world(&def, origin, rot, p)); }
        built.push(Built { kind, def, origin, rot, door });
    };
    // The square: well in the middle, the bell beside it (unless the culture has a shrine instead).
    let (wb, _) = special(st, Well, s.seed);
    put(wb, Well, BlockPos::new(c.x - 1, c.y, c.z - 1), 0, &mut built);
    rects.push((c.x - square_r, c.z - square_r, c.x + square_r, c.z + square_r));
    if !st.core.contains(&Shrine) || s.seed >> 17 & 1 == 0 { let (bb, _) = special(st, Bell, s.seed); put(bb, Bell, BlockPos::new(c.x + 3, c.y, c.z - 1), 0, &mut built); }
    // Plots along the streets, nearest first.
    let bedroom = match st.key { "cloister" => Dorm, "conclave" => Tower, _ => Home };
    let mut trade = st.core.iter().chain(st.fill.iter().cycle()).copied();
    let kinds = (0..40).map(move |i| if i >= 2 && i % 2 == 0 { bedroom } else { trade.next().unwrap_or(Home) });
    let mut slots = Vec::new();
    for j in 0..6 { for (i, _) in spokes.iter().enumerate() { for side in [1.0f32, -1.0] { slots.push((i, square_r as f32 + 9.0 + 12.0 * j as f32, side)); } } }
    let mut slot = slots.into_iter();
    let mut placed = 0;
    'kinds: for kind in kinds {
        if placed >= n { break; }
        let hk = hash2(s.seed, placed as i32, kind as i32);
        let (mut b, top) = if matches!(kind, Home | Hall | Forge | Bakery | Store | Library | Dorm) { house(st, kind, hk) } else { special(st, kind, hk) };
        if s.abandoned { b.ruin(hk, top); }
        let sink = if kind == Mine { 10 } else { 0 };
        loop {
            let Some((i, dist, side)) = slot.next() else { break 'kinds };
            let sp = &spokes[i];
            if dist > STREET { continue; }
            let (px, pz) = sp.pt(dist);
            let o = sp.out();
            let nrm = (-o.1 * side, o.0 * side);                    // away from the street
            let rot: u8 = if nrm.0.abs() > nrm.1.abs() { if nrm.0 > 0.0 { 1 } else { 3 } } else if nrm.1 > 0.0 { 2 } else { 0 };
            let def = b.def();
            let (fx, fz) = structures::rot_size(&def, rot);
            let half = if nrm.0.abs() > nrm.1.abs() { fx } else { fz } as f32 / 2.0;
            let mut ok = None;
            for extra in [0.0f32, 1.5, 3.0] {
                let (mx, mz) = (px + nrm.0 * (3.0 + half + extra), pz + nrm.1 * (3.0 + half + extra));
                let (x0, z0) = ((mx - fx as f32 / 2.0).round() as i32, (mz - fz as f32 / 2.0).round() as i32);
                let (x1, z1) = (x0 + fx - 1, z0 + fz - 1);
                if rects.iter().any(|r| x0 <= r.2 + 1 && x1 >= r.0 - 1 && z0 <= r.3 + 1 && z1 >= r.1 - 1) { continue; }
                let pts = [(x0, z0), (x1, z0), (x0, z1), (x1, z1), ((x0 + x1) / 2, (z0 + z1) / 2), ((x0 + x1) / 2, z0), ((x0 + x1) / 2, z1), (x0, (z0 + z1) / 2), (x1, (z0 + z1) / 2)];
                if spokes.iter().any(|q| pts.iter().any(|p| { let (ss, d) = q.dist(p.0 as f32 + 0.5, p.1 as f32 + 0.5); ss > -3.0 && ss < STREET + 6.0 && d.abs() < 2.4 })) { continue; }
                // The ground under the plot.
                let (mut lo, mut hi, mut wet) = (i32::MAX, i32::MIN, false);
                for p in &pts[..5] { let gr = g.ground(p.0, p.1); let y = if gr.water > gr.y { wet = true; gr.water } else { gr.y }; lo = lo.min(y); hi = hi.max(y); }
                if (wet && !st.wet) || hi - lo > 3 + st.steep / 4 || (hi - c.y).abs() > 10 { continue; }
                ok = Some((x0, z0, x1, z1, if st.raise > 0 || wet { hi } else { (hi + lo + 1) / 2 })); break;
            }
            let Some((x0, z0, x1, z1, y)) = ok else { continue };
            rects.push((x0, z0, x1, z1));
            let origin = BlockPos::new(x0, y - sink, z0);
            put(b, kind, origin, rot, &mut built);
            // A walk from the door to the street.
            let door = built.last().map(|b| b.door).unwrap_or(origin);
            let (ss, _) = sp.dist(door.x as f32 + 0.5, door.z as f32 + 0.5);
            let (tx, tz) = sp.pt(ss.clamp(0.0, STREET));
            let steps = ((tx - door.x as f32).abs().max((tz - door.z as f32).abs()) as i32).clamp(1, 12);
            let (y_door, y_street) = (door.y - 1, g.ground_y(tx as i32, tz as i32));
            if st.raise == 0 && !matches!(kind, Mine) { for t in 0..=steps { let f = t as f32 / steps as f32; walks.push(((door.x as f32 + (tx - door.x as f32 - 0.5) * f).round() as i32, (door.z as f32 + (tz - door.z as f32 - 0.5) * f).round() as i32, (y_door as f32 + (y_street - y_door) as f32 * f).round() as i32)); } }
            placed += 1;
            break;
        }
    }
    // A place too cramped for its trades still needs work: stalls or racks go up on the square itself.
    if !s.abandoned {
        let small = if st.core.contains(&Rack) { Rack } else { Stall };
        for (k, (ox, oz)) in [(-square_r - 1, 2), (2, -square_r - 1), (-square_r - 1, -5)].into_iter().enumerate() {
            if built.iter().filter(|b| b.kind.job().is_some()).count() >= 3 { break; }
            let (b, _) = special(st, small, hash2(s.seed, 900 + k as i32, 3));
            let (x0, z0) = (c.x + ox, c.z + oz);
            if rects[1..].iter().any(|r| x0 <= r.2 + 1 && x0 + b.sx > r.0 - 1 && z0 <= r.3 + 1 && z0 + b.sz > r.1 - 1) { continue; }
            rects.push((x0, z0, x0 + b.sx - 1, z0 + b.sz - 1));
            put(b, small, BlockPos::new(x0, c.y, z0), 0, &mut built);
        }
    }
    let mut props: Vec<(i32, i32, i8, i8, Sym)> = Vec::new();
    let free = |x: i32, z: i32, rects: &[(i32, i32, i32, i32)]| !rects.iter().any(|r| x >= r.0 - 1 && x <= r.2 + 1 && z >= r.1 - 1 && z <= r.3 + 1);
    match st.key {
        // The village on the giant: ribs arch over the two oldest streets, and the skull looks down the first.
        "boneholt" => {
            let rib = Sym::new("great_rib");
            for sp in spokes.iter().take(2) {
                let o = sp.out();
                let mut d = square_r as f32 + 5.0;
                while d < STREET - 4.0 {
                    let (px, pz) = sp.pt(d);
                    for side in [1.0f32, -1.0] {
                        let (x, z) = ((px - o.1 * 3.6 * side).floor() as i32, (pz + o.0 * 3.6 * side).floor() as i32);
                        if free(x, z, &rects[1..]) { props.push((x, z, 1, 6, rib)); }
                        let (x, z) = ((px - o.1 * 2.5 * side).floor() as i32, (pz + o.0 * 2.5 * side).floor() as i32);
                        props.push((x, z, 7, 7, rib));
                    }
                    props.push((px.floor() as i32, pz.floor() as i32, 8, 8, Sym::new("chalk")));
                    d += 9.0;
                }
            }
        }
        // The cloister keeps a wall, with a gap where each street goes out.
        "cloister" => {
            let (wall, cap) = (Sym::new("dressed_stone"), Sym::new("stone_wall"));
            let rw = 44.0f32;
            let mut last = (i32::MAX, i32::MAX);
            for i in 0..360 {
                let a = i as f32 * std::f32::consts::TAU / 360.0;
                let (x, z) = (c.x + (a.cos() * rw).round() as i32, c.z + (a.sin() * rw).round() as i32);
                if (x, z) == last { continue; }
                last = (x, z);
                if spokes.iter().any(|q| { let (ss, dd) = q.dist(x as f32 + 0.5, z as f32 + 0.5); ss > 0.0 && dd.abs() < 2.6 }) || !free(x, z, &rects[1..]) { continue; }
                props.push((x, z, 1, 3, wall));
                if (x + z) & 1 == 0 { props.push((x, z, 4, 4, cap)); }
            }
        }
        _ => {}
    }
    let square = BlockPos::new(c.x + 1, c.y + 1, c.z + 2);
    let settlement = Settlement { id: (cx as u32 as u64) << 32 | cz as u32 as u64, name: name(st, s.seed), culture: Sym::new(st.key), abandoned: s.abandoned, center: BlockPos::new(c.x, c.y + 1, c.z),
        homes, works, square, bell: bell.unwrap_or(BlockPos::new(c.x, c.y + 1, c.z)) };
    Plan { site: s, settlement, built, spokes, square_r, walks, props }
}
impl Plan {
    /// The open ground of a village: its square, a strip along each street, its buildings and a few paces round them. Tree-top folk keep their trees.
    pub(crate) fn no_tree(&self, x: i32, z: i32) -> bool {
        let c = self.site.center;
        if STYLES[self.site.culture as usize].raise == 7 { return false; }
        let r = self.square_r + 13;
        (x - c.x) * (x - c.x) + (z - c.z) * (z - c.z) <= r * r
            || self.spokes.iter().any(|q| { let (ss, d) = q.dist(x as f32 + 0.5, z as f32 + 0.5); ss > -2.0 && ss < STREET + 12.0 && d.abs() < 18.0 })
            || self.built.iter().any(|b| { let (fx, fz) = structures::rot_size(&b.def, b.rot); x >= b.origin.x - 5 && z >= b.origin.z - 5 && x < b.origin.x + fx + 5 && z < b.origin.z + fz + 5 })
    }
}
/// The villages whose clearings may reach into a box of ground.
pub(crate) fn clearings(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, out: &mut Vec<Arc<Plan>>) {
    if g.reg.biomes.is_empty() { return; }
    let fp = print(g);
    let m = REACH + 8;
    for cz in (z0 - m).div_euclid(CELL)..=(z1 + m).div_euclid(CELL) { for cx in (x0 - m).div_euclid(CELL)..=(x1 + m).div_euclid(CELL) {
        let Some(s) = site(g, fp, cx, cz) else { continue };
        if s.center.x < x0 - m || s.center.x > x1 + m || s.center.z < z0 - m || s.center.z > z1 + m { continue; }
        if let Some(p) = plan(g, fp, cx, cz) { out.push(p); }
    } }
}
/// The whole plan of the settlement of a cell.
pub fn plan(g: &Generator, fp: u64, cx: i32, cz: i32) -> Option<Arc<Plan>> {
    let s = site(g, fp, cx, cz)?;
    Some(cached(&PLANS, 12, (fp, cx, cz), || Arc::new(plan_new(g, fp, s))))
}

// ---------------------------------------------------------------------------------------------- painting a column
struct Paint { surf: Cell, deck: Cell, rail: Cell, pier: Cell, width: f32, marks: bool, sign: Cell, marker: Cell, /** May cross the authored valley. */ inside: bool }

/// Lay the part of a road between s0 and s1 that crosses this column: a surface on land, a deck on piles over water.
#[allow(clippy::too_many_arguments)]
fn paint_road(g: &Generator, buf: &mut ColumnBuf, r: &Road, s0: f32, s1: f32, p: &Paint, soft: &[u8], keep: &[(i32, i32, i32, i32)], spans: &[Span]) {
    let (ox, oz) = buf.origin();
    // Cheap reject: the column against the straight line.
    let (sc, dc) = { let (rx, rz) = (ox as f32 + 16.0 - r.a.0, oz as f32 + 16.0 - r.a.1); (rx * r.dir.0 + rz * r.dir.1, -rx * r.dir.1 + rz * r.dir.0) };
    if sc < s0 - 26.0 || sc > s1 + 26.0 || dc.abs() > r.amp + 28.0 { return; }
    for lz in 0..32usize { for lx in 0..32usize {
        let (x, z) = (ox + lx as i32, oz + lz as i32);
        let (s, d) = r.dist(x as f32 + 0.5, z as f32 + 0.5);
        if s < s0 || s > s1 { continue; }
        let ad = d.abs();
        if ad > p.width + 1.3 || (!p.inside && in_valley(g, x, z, 16)) || keep.iter().any(|k| x >= k.0 && x <= k.2 && z >= k.1 && z <= k.3) { continue; }
        let i = lx | lz << 5;
        let (gy, wy) = (buf.ground[i] as i32, buf.water[i] as i32);
        // A bridge runs level with its banks: from the height of one to the height of the other, never lower than the water.
        let span = spans.iter().find(|sp| s >= sp.0 && s <= sp.1);
        if wy > gy || span.is_some_and(|sp| { let t = ((s - sp.0) / (sp.1 - sp.0).max(1.0)).clamp(0.0, 1.0); (sp.2 as f32 + (sp.3 - sp.2) as f32 * t).round() as i32 > gy + 1 }) {
            let dy = match span { Some(sp) => { let t = ((s - sp.0) / (sp.1 - sp.0).max(1.0)).clamp(0.0, 1.0); ((sp.2 as f32 + (sp.3 - sp.2) as f32 * t).round() as i32).max(wy + 1) } None => wy + 1 };
            if ad <= p.width { buf.set(x, dy, z, p.deck); for y in dy + 1..=dy + 3 { if !buf.get(x, y, z).is_air() { buf.set(x, y, z, Cell::AIR); } } if (s as i32).rem_euclid(6) == 0 && ad < 0.8 { for y in (buf.ground[i] as i32) + 1..dy { buf.set(x, y, z, p.pier); } } }
            else if ad <= p.width + 1.0 && (s as i32).rem_euclid(3) == 0 { buf.set(x, dy, z, p.deck); buf.set(x, dy + 1, z, p.rail); }
            continue;
        }
        if ad <= p.width {
            buf.set(x, gy, z, p.surf);
            for y in gy + 1..=gy + 9 { let c = buf.get(x, y, z); if !c.is_air() && soft.get(c.block().0 as usize).is_some_and(|k| *k > 0 && (y <= gy + 3 || *k < 3)) { buf.set(x, y, z, Cell::AIR); } }
        } else {
            for y in gy + 1..=gy + 9 { let c = buf.get(x, y, z); if !c.is_air() && soft.get(c.block().0 as usize) == Some(&1) { buf.set(x, y, z, Cell::AIR); } }
            if p.marks && d > 0.0 && ad > p.width + 0.3 && buf.get(x, gy + 1, z).is_air() {
                let si = s as i32;
                if si == 46 || si == r.len as i32 - 46 || si == r.len as i32 / 2 { buf.set(x, gy + 1, z, p.sign); } else if si.rem_euclid(56) == 28 && (x + z) & 1 == 0 { buf.set(x, gy + 1, z, p.marker); }
            }
        }
    } }
}

/// Pass 6: roads and settlements that touch this column.
pub fn place(g: &Generator, buf: &mut ColumnBuf) {
    if g.reg.biomes.is_empty() { return; }
    let (ox, oz) = buf.origin();
    let fp = print(g);
    let reg = &g.reg;
    let id = |k: &str| Cell::new(reg.block_id(Sym::new(k)));
    let (ccx, ccz) = ((ox + 16).div_euclid(CELL), (oz + 16).div_euclid(CELL));
    let here = cell(g, fp, ccx, ccz);
    let (west, north) = (cell(g, fp, ccx - 1, ccz), cell(g, fp, ccx, ccz - 1));
    let roads = [here.east.clone(), here.south.clone(), west.east.clone(), north.south.clone()];
    let mut sm: Option<Arc<Vec<u8>>> = None;
    // The two ways out of the valley.
    let lk = links(g, fp);
    for l in lk.iter() {
        let sf = sm.get_or_insert_with(|| soft(reg)).clone();
        let p = Paint { surf: id("path"), deck: id("pine_slab"), rail: id("pine_fence"), pier: id("pine_beam"), width: 1.5, marks: true, sign: id("signpost"), marker: id("trail_marker"), inside: true };
        let mut keep = Vec::new();
        paint_road(g, buf, &l.way.road, 0.0, l.way.road.len - STREET + 2.0, &p, &sf, &keep, &l.way.spans);
        let q = Paint { marks: false, ..p };
        for leg in &l.trail { paint_road(g, buf, leg, 0.0, leg.len, &q, &sf, &keep, &[]); }
        keep.clear();
    }
    if roads.iter().any(|r| r.is_some()) {
        let sf = sm.get_or_insert_with(|| soft(reg)).clone();
        // A find that sits on the line of the road keeps its ground: the road stops at its edge and goes on beyond.
        let mut keep = Vec::new();
        structures::footprints(g, ox, oz, &mut keep);
        let p = Paint { surf: id("path"), deck: id("pine_slab"), rail: id("pine_fence"), pier: id("pine_beam"), width: 1.5, marks: true, sign: id("signpost"), marker: id("trail_marker"), inside: false };
        for w in roads.iter().flatten() { paint_road(g, buf, &w.road, STREET - 2.0, w.road.len - STREET + 2.0, &p, &sf, &keep, &w.spans); }
    }
    // Settlements in reach of this column.
    for cz in (oz - REACH).div_euclid(CELL)..=(oz + 31 + REACH).div_euclid(CELL) { for cx in (ox - REACH).div_euclid(CELL)..=(ox + 31 + REACH).div_euclid(CELL) {
        let Some(s) = site(g, fp, cx, cz) else { continue };
        let c = s.center;
        if c.x < ox - REACH || c.x > ox + 31 + REACH || c.z < oz - REACH || c.z > oz + 31 + REACH { continue; }
        let Some(pl) = plan(g, fp, cx, cz) else { continue };
        let st = &STYLES[s.culture as usize];
        let sf = sm.get_or_insert_with(|| soft(reg)).clone();
        // A village makes a clearing: no trees on the square or within a few paces of a street. Tree-top folk keep theirs.
        if st.raise != 7 {
            let r2 = (pl.square_r + 9) * (pl.square_r + 9);
            for lz in 0..32usize { for lx in 0..32usize {
                let (x, z) = (ox + lx as i32, oz + lz as i32);
                let near = (x - c.x) * (x - c.x) + (z - c.z) * (z - c.z) <= r2 || pl.spokes.iter().any(|q| { let (ss, d) = q.dist(x as f32 + 0.5, z as f32 + 0.5); ss > -2.0 && ss < STREET + 10.0 && d.abs() < 15.0 });
                if !near { continue; }
                let gy = buf.ground[lx | lz << 5] as i32;
                for y in gy + 1..=(gy + 40).min(WORLD_HEIGHT - 1) { let cc = buf.get(x, y, z); if !cc.is_air() && sf.get(cc.block().0 as usize).is_some_and(|k| *k == 1 || *k == 2) { buf.set(x, y, z, Cell::AIR); } }
            } }
        }
        // Streets.
        let p = Paint { surf: id(st.path), deck: id(if st.wet { st.path } else { "pine_slab" }), rail: id(st.fence), pier: id(st.beam), width: 1.5, marks: false, sign: Cell::AIR, marker: Cell::AIR, inside: false };
        let surf_is_thin = !matches!(reg.block(p.surf.block()).shape, Shape::Cube);
        for sp in &pl.spokes {
            let (a, b) = if sp.rev { (sp.road.len - STREET, sp.road.len) } else { (0.0, STREET.min(sp.road.len)) };
            if surf_is_thin { let q = Paint { surf: id("path"), ..p }; paint_road(g, buf, &sp.road, a, b, &q, &sf, &[], &[]); } else { paint_road(g, buf, &sp.road, a, b, &p, &sf, &[], &[]); }
        }
        // The square: level, paved, open to the sky.
        let r = pl.square_r;
        let (sq, base) = (id(st.square), id(st.base));
        for z in (c.z - r).max(oz)..=(c.z + r).min(oz + 31) { for x in (c.x - r).max(ox)..=(c.x + r).min(ox + 31) {
            let (dx, dz) = (x - c.x, z - c.z);
            if dx * dx + dz * dz > r * r + 2 { continue; }
            let gy = buf.ground[(x - ox) as usize | ((z - oz) as usize) << 5] as i32;
            if (gy - c.y).abs() > 5 { continue; }
            for y in gy.min(c.y)..c.y { buf.set(x, y, z, base); }
            buf.set(x, c.y, z, sq);
            for y in c.y + 1..=(gy.max(c.y) + 12) { if !buf.get(x, y, z).is_air() { buf.set(x, y, z, Cell::AIR); } }
        } }
        let walk = if surf_is_thin { id("path") } else { p.surf };
        // Walks from the doors, graded between the floor and the street: cut where the hill is higher, built up where it is lower.
        for (x, z, ty) in &pl.walks {
            if *x < ox || *x > ox + 31 || *z < oz || *z > oz + 31 { continue; }
            let i = (*x - ox) as usize | ((*z - oz) as usize) << 5;
            let (gy, wy) = (buf.ground[i] as i32, buf.water[i] as i32);
            if wy > gy { buf.set(*x, wy + 1, *z, p.deck); continue; }
            for y in gy + 1..*ty { buf.set(*x, y, *z, base); }
            buf.set(*x, *ty, *z, walk);
            for y in *ty + 1..=(*ty + 3).max(gy + 1) { let c = buf.get(*x, y, *z); if !c.is_air() { buf.set(*x, y, *z, Cell::AIR); } }
        }
        // Buildings: a clearing, the building, a step where the door stands above the ground.
        for b in &pl.built {
            let (fx, fz) = structures::rot_size(&b.def, b.rot);
            if b.origin.x + fx + 4 <= ox || b.origin.x - 4 > ox + 31 || b.origin.z + fz + 4 <= oz || b.origin.z - 4 > oz + 31 { continue; }
            if st.raise != 7 { structures::clear_box(buf, b.origin.x, b.origin.z, fx, fz, b.origin.y - 2, &sf); }
            structures::stamp(reg, &b.def, b.origin, b.rot, buf, true);
        }
        for (x, z, y0, y1, k) in &pl.props {
            if *x < ox || *x > ox + 31 || *z < oz || *z > oz + 31 { continue; }
            let i = (*x - ox) as usize | ((*z - oz) as usize) << 5;
            let gy = (buf.ground[i] as i32).max(buf.water[i] as i32);
            let cell = Cell::new(reg.block_id(*k));
            for y in gy + *y0 as i32..=gy + *y1 as i32 { buf.set(*x, y, *z, cell); }
        }
        // Lamps where the streets leave the square.
        if !s.abandoned {
            let lamp = id("lamp_post");
            for sp in &pl.spokes {
                let (px, pz) = sp.pt(r as f32 + 2.5); let o = sp.out();
                let (x, z) = ((px - o.1 * 2.6).floor() as i32, (pz + o.0 * 2.6).floor() as i32);
                if x >= ox && x <= ox + 31 && z >= oz && z <= oz + 31 { let gy = buf.ground[(x - ox) as usize | ((z - oz) as usize) << 5] as i32; if buf.get(x, gy + 1, z).is_air() && !buf.get(x, gy, z).is_air() { buf.set(x, gy + 1, z, lamp); } }
            }
        }
    } }
}

/// True where a settlement claims the ground: the finds of `structures` keep off.
pub fn claims(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
    let fp = print(g);
    for cz in (z0 - REACH).div_euclid(CELL)..=(z1 + REACH).div_euclid(CELL) { for cx in (x0 - REACH).div_euclid(CELL)..=(x1 + REACH).div_euclid(CELL) {
        if let Some(s) = site(g, fp, cx, cz) && s.center.x >= x0 - REACH && s.center.x <= x1 + REACH && s.center.z >= z0 - REACH && s.center.z <= z1 + REACH { return true; }
    } }
    false
}
/// The settlement building whose box holds `pos`: (kind, abandoned).
pub fn building_at(g: &Generator, pos: BlockPos) -> Option<(Kind, bool)> {
    let fp = print(g);
    for cz in (pos.z - REACH).div_euclid(CELL)..=(pos.z + REACH).div_euclid(CELL) { for cx in (pos.x - REACH).div_euclid(CELL)..=(pos.x + REACH).div_euclid(CELL) {
        let Some(s) = site(g, fp, cx, cz) else { continue };
        if (s.center.x - pos.x).abs() > REACH || (s.center.z - pos.z).abs() > REACH { continue; }
        let Some(pl) = plan(g, fp, cx, cz) else { continue };
        for b in &pl.built { if structures::local_of(&b.def, b.origin, b.rot, pos).is_some() { return Some((b.kind, s.abandoned)); } }
    } }
    None
}
/// Settlements whose centre lies within r blocks of (x, z), nearest first.
pub fn near(g: &Generator, x: i32, z: i32, r: i32) -> Vec<Settlement> {
    let fp = print(g);
    let r = r.clamp(0, 8192);
    let mut out: Vec<(i64, Settlement)> = Vec::new();
    for cz in (z - r).div_euclid(CELL)..=(z + r).div_euclid(CELL) { for cx in (x - r).div_euclid(CELL)..=(x + r).div_euclid(CELL) {
        let Some(s) = site(g, fp, cx, cz) else { continue };
        let d = (s.center.x - x) as i64 * (s.center.x - x) as i64 + (s.center.z - z) as i64 * (s.center.z - z) as i64;
        if d > r as i64 * r as i64 { continue; }
        if let Some(p) = plan(g, fp, cx, cz) { out.push((d, p.settlement.clone())); }
    } }
    out.sort_by_key(|e| (e.0, e.1.id));
    out.into_iter().map(|e| e.1).collect()
}
pub fn landmarks(g: &Generator, x: i32, z: i32, r: i32, out: &mut Vec<Landmark>) {
    for s in near(g, x, z, r.min(2048)) { out.push(Landmark { key: s.culture, name: s.name, at: s.center, r: REACH as u16 }); }
}

/// Roads with an end within r of (x, z), as points every 12 blocks from one square to the other.
pub fn roads(g: &Generator, x: i32, z: i32, r: i32) -> Vec<Vec<(i32, i32)>> {
    let fp = print(g);
    let r = r.clamp(0, 8192);
    let mut out = Vec::new();
    for l in links(g, fp).iter() {
        let mut pts: Vec<(i32, i32)> = l.trail.iter().map(|t| (t.a.0.floor() as i32, t.a.1.floor() as i32)).collect();
        let n = (l.way.road.len / 12.0).ceil() as i32;
        pts.extend((0..=n).map(|i| { let p = l.way.road.pt(l.way.road.len * i as f32 / n as f32); (p.0.floor() as i32, p.1.floor() as i32) }));
        if pts.iter().any(|p| ((p.0 - x) as i64).pow(2) + ((p.1 - z) as i64).pow(2) <= (r as i64).pow(2)) { out.push(pts); }
    }
    for cz in (z - r).div_euclid(CELL) - 1..=(z + r).div_euclid(CELL) { for cx in (x - r).div_euclid(CELL) - 1..=(x + r).div_euclid(CELL) {
        let info = cell(g, fp, cx, cz);
        for road in [&info.east, &info.south].into_iter().flatten().map(|w| &w.road) {
            let n = (road.len / 12.0).ceil() as i32;
            let pts: Vec<(i32, i32)> = (0..=n).map(|i| { let p = road.pt(road.len * i as f32 / n as f32); (p.0.floor() as i32, p.1.floor() as i32) }).collect();
            let near = |p: &(i32, i32)| ((p.0 - x) as i64).pow(2) + ((p.1 - z) as i64).pow(2) <= (r as i64).pow(2);
            if pts.first().is_some_and(near) || pts.last().is_some_and(near) { out.push(pts); }
        }
    } }
    out
}

impl Generator {
    /// Roads between settlements with an end within `r` of (x, z): each a line of points 12 blocks apart, for maps and for finding the way.
    pub fn roads_near(&self, x: i32, z: i32, r: i32) -> Vec<Vec<(i32, i32)>> { roads(self, x, z, r) }
    /// Settlements whose centre is within `r` blocks of (x, z), nearest first. Deterministic for a world and cheap: nothing is generated,
    /// a settlement costs about a hundred ground samples the first time a thread asks and nothing after.
    pub fn settlements_near(&self, x: i32, z: i32, r: i32) -> Vec<Settlement> { near(self, x, z, r) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Generator { Generator::new(&WorldSettings::default(), Arc::new(ws_content::content().registry.clone())) }
    #[test]
    fn settlements_are_spaced_peopled_and_stable() {
        let g = world();
        let all = g.settlements_near(0, 0, 6000);
        assert!(all.len() >= 40, "{} settlements within 6 km", all.len());
        assert_eq!(all, world().settlements_near(0, 0, 6000), "same world, same settlements");
        let mut cultures = std::collections::BTreeSet::new();
        let (mut beds, mut jobs, mut lived) = (0, 0, 0);
        for (i, s) in all.iter().enumerate() {
            cultures.insert(s.culture.as_str());
            assert!(!s.name.is_empty() && s.center.x.abs().max(s.center.z.abs()) > valley::HALF + valley::BLEND, "{} at {:?}", s.name, s.center);
            for o in &all[i + 1..] { let d = (((s.center.x - o.center.x) as f64).powi(2) + ((s.center.z - o.center.z) as f64).powi(2)).sqrt(); assert!(d >= 590.0, "{} and {} are {d:.0} apart", s.name, o.name); }
            if s.abandoned { assert!(s.homes.is_empty() && s.works.is_empty()); continue; }
            lived += 1; beds += s.homes.len(); jobs += s.works.len();
            assert!(s.homes.len() <= 40, "{} has {} beds", s.name, s.homes.len());
            for (bed, door) in &s.homes { assert!((bed.x - s.center.x).abs() <= REACH && (bed.z - s.center.z).abs() <= REACH && (door.x - bed.x).abs() + (door.z - bed.z).abs() <= 14, "{} bed {bed:?} door {door:?}", s.name); }
            for (job, _) in &s.works { assert!(["elder", "smith", "baker", "trader", "keeper", "hunter", "farmer", "herder", "builder", "healer"].contains(&job.as_str()), "unknown job {job}"); }
        }
        assert!(cultures.len() >= 9, "cultures within 6 km: {cultures:?}");
        assert!(beds >= lived * 4 && jobs >= lived * 2, "{lived} living settlements, {beds} beds, {jobs} jobs");
    }
    #[test]
    fn beds_and_doors_are_where_the_plan_says() {
        let g = world();
        let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
        let (mut seen, mut ok_beds, mut free_doors) = (0, 0, 0);
        for s in g.settlements_near(0, 0, 2600).iter().filter(|s| !s.abandoned).take(6) {
            for (bed, door) in &s.homes {
                seen += 1;
                g.fill(ColumnPos::new(bed.x >> 5, bed.z >> 5), &mut buf);
                if g.reg.block(buf.get(bed.x, bed.y, bed.z).block()).role == BlockRole::Bed { ok_beds += 1; }
                g.fill(ColumnPos::new(door.x >> 5, door.z >> 5), &mut buf);
                let c = buf.get(door.x, door.y, door.z);
                if c.is_air() || g.reg.bprops(c.block()).get(Prop::Solid) < 50 { free_doors += 1; }
            }
        }
        assert!(seen >= 20 && ok_beds == seen, "{ok_beds} of {seen} beds are beds");
        assert!(free_doors * 10 >= seen * 9, "{free_doors} of {seen} doors are free");
    }
}
