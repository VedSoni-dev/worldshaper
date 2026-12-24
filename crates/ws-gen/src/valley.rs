//! The authored Classic valley: Wrenfold and everything around the Waking Knoll (docs/design/first-ten-minutes.md 2,
//! docs/design/villagers.md 13). Nothing is stored: the ground is a formula, every landmark is a table row, and each
//! column redraws the rows that touch it. Layout, coordinates and tuning: docs/build/gen-valley.md.
//!
//! Axes: +x east, +z south, north is -z. All heights in the tables are for sea level 96 and shift with the setting.
use crate::{noise::{fbm2, hash2, hash3, lerp, seed32, smoothstep, unit}, structures, trees, ColumnBuf, Generator, Landmark};
use ws_types::{glam::Vec3, *};

include!("valley_tables.rs");

/// Everything placed by hand lies within HALF blocks of the origin on both axes. The ground itself is authored out to
/// a noisy outline (see `Valley::weight`) and has faded into the wild well before OUTER = HALF + BLEND.
pub const HALF: i32 = 256;
pub const BLEND: i32 = 128;
pub const OUTER: i32 = HALF + BLEND;

/// Authored ground at one position.
#[derive(Clone, Copy, Debug)]
pub struct ValleyGround {
    /// Ground height: the top solid block is `floor(h)`.
    pub h: f32,
    /// 1 inside the authored rect, falling smoothly to 0 across the blend band. The terrain uses `lerp(procedural, h, w)`.
    pub w: f32,
    /// y of the top water cell, -1 for dry. Authoritative where `w >= 1`; in the band the sea still fills low ground.
    pub water: i32,
    /// Biome index to force where `w >= 0.5`, 255 = let the climate decide.
    pub biome: u8,
}

/// The river from Wren Spring to Glasswater. Water stands one block higher west of the weir at x = 2.
const RIVER: [(f32, f32); 8] = [(-176.0, -88.0), (-120.0, -70.0), (-60.0, -48.0), (0.0, -36.0), (40.0, -30.0), (80.0, -6.0), (92.0, 20.0), (106.0, 30.0)];
/// Hills and hollows: (x, z, height, sigma x, sigma z).
const BUMPS: [(f32, f32, f32, f32, f32); 8] = [
    (292.0, -8.0, -7.0, 7.0, 7.0),      // the Sink, where the stream ends

    (0.0, 0.0, 8.6, 7.0, 7.0),          // Waking Knoll
    (70.0, -110.0, 26.0, 26.0, 26.0),   // hill of The Count
    (-64.0, -118.0, 24.0, 17.0, 17.0),  // the magician's crag
    (-130.0, 30.0, 4.0, 40.0, 40.0),    // Wolf Wood rise
    (120.0, 36.0, -9.0, 21.0, 15.0),    // Glasswater basin
    (128.0, 40.0, 7.5, 3.0, 3.0),       // its islet
    (-151.0, 42.0, 4.5, 4.5, 4.5),      // wolf den mound
];
const LAKE: usize = 5;
const WOOD: (f32, f32, f32) = (-130.0, 30.0, 55.0);

/// Level ground under buildings: a rectangle (x0, z0, x1, z1) or a disc (x, z, r, unused), then ground y and the width of the eased rim.
#[derive(Clone, Copy)] enum Pad { Rect(f32, f32, f32, f32, f32, f32), Disc(f32, f32, f32, f32, f32) }
const PADS: [Pad; 11] = [
    Pad::Rect(-39.0, -113.0, 25.0, -51.0, 100.0, 5.0),  // Wrenfold
    Pad::Rect(-49.0, -34.0, -39.0, -22.0, 100.0, 3.0),  // barn
    Pad::Rect(-35.0, -32.0, -14.0, -17.0, 99.0, 3.0),   // Low Field
    Pad::Disc(0.0, 0.0, 2.5, 108.0, 3.0),               // where you wake
    Pad::Disc(70.0, -110.0, 8.0, 128.0, 6.0),           // The Count
    Pad::Disc(-63.0, -117.0, 7.0, 125.0, 5.0),          // magician's hut
    Pad::Rect(15.0, 74.0, 21.0, 81.0, 103.0, 3.0),      // apron of The Yawn
    Pad::Rect(-2.0, -46.0, 1.0, -43.0, 98.0, 2.0), Pad::Rect(-2.0, -29.0, 1.0, -26.0, 98.0, 2.0),    // bridge heads
    Pad::Rect(56.0, -31.0, 59.0, -29.0, 98.0, 2.0), Pad::Rect(56.0, -11.0, 59.0, -9.0, 98.0, 2.0),   // heads of the Old arch
];
/// Trodden paths, two blocks wide.
const PATHS: [&[(f32, f32)]; 12] = [
    &[(-0.5, -4.0), (-0.5, -28.0)],                                              // knoll to the bridge
    &[(-0.5, -44.0), (-0.5, -62.0)],                                             // bridge to the green
    &[(14.0, -83.5), (26.0, -83.5), (42.0, -92.0), (58.0, -104.0), (65.0, -108.0)],  // green to The Count
    &[(-14.0, -74.5), (-28.0, -74.5), (-46.0, -84.0)],                           // green to the west fork
    &[(-46.0, -84.0), (-54.0, -100.0), (-60.0, -109.0), (-63.0, -112.5)],        // fork to the hut
    &[(-60.5, -56.0), (-56.0, -66.0), (-46.0, -84.0)],                           // stepping stones to the fork
    &[(-1.0, -4.0), (-8.0, -13.0), (-13.0, -17.5)],                              // knoll to Low Field
    &[(-40.0, -27.5), (-52.0, -34.0), (-60.5, -40.5)],                           // barn to the stepping stones
    &[(1.5, 4.0), (10.0, 40.0), (17.5, 74.0)],                                   // knoll to The Yawn
    &[(4.0, 2.0), (40.0, 14.0), (84.0, 26.0)],                                   // knoll to Glasswater
    &[(9.5, -101.0), (9.5, -150.0), (10.0, -200.0), (10.0, -232.0)],             // green to The Gap
    &[(-13.0, -17.5), (-13.5, -22.0)],                                           // field gate
];
const FIELD: (i32, i32, i32, i32) = (-34, -31, -15, -18);
const PEN: (i32, i32, i32, i32) = (-20, -16, -8, -4);
/// The Count: seven stones around the altar at (70, -110).
const STONES: [(i32, i32); 7] = [(6, 0), (4, 5), (-1, 6), (-5, 3), (-5, -3), (-1, -6), (4, -5)];
const GROVE: [(i32, i32); 5] = [(-42, -104), (-50, -98), (-36, -112), (-48, -110), (-47, -92)];
/// The Yawn: tunnel floor line from the mouth to the glowcap chamber (x, y, z), then the chamber.
const YAWN: [(f32, f32, f32); 5] = [(18.0, 104.0, 77.0), (18.0, 102.0, 100.0), (22.0, 98.0, 120.0), (16.0, 94.0, 138.0), (18.0, 91.0, 147.0)];
const CHAMBER: (i32, i32, i32) = (18, 95, 154);
/// Natural landmarks: (key, name, x, z, radius). Height is the ground there.
const NATURAL: [(&str, &str, i32, i32, u16); 22] = [
    ("knoll", "Waking Knoll", 0, 0, 9), ("first_alder", "First Alder", 5, -3, 2), ("copse", "Knoll Copse", 14, 10, 8), ("pen", "Grazer pen", -14, -10, 7),
    ("farm", "Low Field", -24, -24, 12), ("fisher_rock", "Fisher's rock", 8, -32, 2), ("bridge", "Plank bridge", 0, -36, 7), ("village", "Wrenfold", 0, -78, 32),
    ("green", "Village green", 0, -70, 12), ("oak", "Founder's Oak", 16, -114, 7), ("grove", "Old grove", -43, -104, 12), ("boundary", "Boundary stones", -32, -15, 9),
    ("stones", "The Count", 70, -110, 8), ("old_arch", "Old arch", 58, -20, 9), ("lake", "Glasswater", 120, 36, 30), ("wolf_wood", "Wolf Wood", -130, 30, 55),
    ("wolf_den", "Wolf den", -146, 41, 5), ("cave", "The Yawn", 18, 79, 5), ("stepping", "Stepping stones", -60, -48, 7), ("gap", "The Gap", 10, -200, 20),
    ("spring", "Wren Spring", -176, -88, 6), ("sink", "The Sink", 292, -8, 10),
];

/// Stand-in for exp(-t) built from + * / only, so every machine agrees to the last bit.
#[inline] fn bell(t: f32) -> f32 { let t = t.max(0.0); 1.0 / (1.0 + t * (1.0 + t * (0.5 + t * (1.0 / 6.0 + t * (1.0 / 24.0 + t / 120.0))))) }
#[inline] fn seg_d(px: f32, pz: f32, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1); let l2 = dx * dx + dz * dz;
    let t = if l2 > 0.0 { (((px - a.0) * dx + (pz - a.1) * dz) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qz) = (a.0 + dx * t - px, a.1 + dz * t - pz);
    ((qx * qx + qz * qz).sqrt(), t)
}
/// The stream out of Glasswater. It winds east through a gap in the hills and ends in the Sink, a deep pool in a wooded hollow.
const OUTFLOW: [(f32, f32); 5] = [(136.0, 36.0), (176.0, 44.0), (214.0, 22.0), (258.0, 14.0), (292.0, -8.0)];
fn outflow_d(x: f32, z: f32) -> f32 { OUTFLOW.windows(2).map(|s| seg_d(x, z, s[0], s[1]).0).fold(f32::MAX, f32::min) }
fn river_d(x: f32, z: f32) -> f32 { RIVER.windows(2).map(|s| seg_d(x, z, s[0], s[1]).0).fold(f32::MAX, f32::min) }
/// Distance to the nearest path centre line (large when none is near).
fn path_d(x: f32, z: f32) -> f32 {
    let mut best = 99.0f32;
    for p in PATHS { for s in p.windows(2) {
        let (a, b) = (s[0], s[1]);
        if x < a.0.min(b.0) - 5.0 || x > a.0.max(b.0) + 5.0 || z < a.1.min(b.1) - 5.0 || z > a.1.max(b.1) + 5.0 { continue; }
        best = best.min(seg_d(x, z, a, b).0);
    } }
    best
}
#[inline] fn in_rect(r: (i32, i32, i32, i32), x: i32, z: i32) -> bool { x >= r.0 && x <= r.2 && z >= r.1 && z <= r.3 }
/// The ring of trodden earth around the green, and the paths.
fn on_path(x: i32, z: i32) -> bool {
    if (-101..=-61).contains(&z) && (-14..=14).contains(&x) && (x <= -13 || x >= 13 || z >= -62 || z <= -100) { return true; }
    if (-62..=-61).contains(&z) && (-24..=24).contains(&x) { return true; }
    path_d(x as f32, z as f32) <= 1.0
}

pub struct Valley {
    /// Sea level of the world minus 96.
    dy: i32,
    seed: u32,
    home: u8, wood: u8,
    paleleaf: Option<u16>, pine: Option<u16>, willow: Option<u16>, elder: Option<u16>,
}

impl Valley {
    /// None when the world has no authored valley (`!settings.classic_valley`).
    pub fn new(settings: &WorldSettings, reg: &Registry) -> Option<Valley> {
        if !settings.classic_valley { return None; }
        let biome = |k: &str| reg.biome_ix.get(&Sym::new(k)).map_or(255, |i| (*i).min(255) as u8);
        let tree = |k: &str| reg.tree_ix.get(&Sym::new(k)).copied();
        let home = biome("home_valley");
        let wood = match biome("pinehold") { 255 => home, b => b };
        Some(Valley { dy: settings.sea_level as i32 - DEFAULT_SEA_LEVEL, seed: seed32(settings.seed, 0x7A11), home, wood, paleleaf: tree("paleleaf"), pine: tree("pine"), willow: tree("willow"), elder: tree("elder") })
    }

    /// How much of the ground is authored here: 1 around the knoll and Wrenfold, fading to 0 between about 236 and 340
    /// blocks out along an outline bent by slow noise, so there is no straight edge anywhere. The stream that leaves
    /// Glasswater keeps a corridor of authored ground a little further, down to the sea or wherever the wild takes it.
    pub fn weight(&self, x: f32, z: f32) -> f32 {
        let r2 = x * x + z * z;
        if r2 < 190.0 * 190.0 { return 1.0; }
        if r2 >= (OUTER * OUTER) as f32 { return 0.0; }
        let r = r2.sqrt();
        let warped = r + 30.0 * fbm2(self.seed ^ 0x60, x as f64 / 120.0, z as f64 / 120.0, 2) + 9.0 * fbm2(self.seed ^ 0x61, x as f64 / 35.0, z as f64 / 35.0, 2);
        let w = 1.0 - smoothstep(236.0, 340.0, warped);
        let corridor = if x > 120.0 { (1.0 - smoothstep(10.0, 42.0, outflow_d(x, z))) * (1.0 - smoothstep(330.0, 380.0, r)) } else { 0.0 };
        w.max(corridor)
    }

    /// Ground height (sea level 96), distance to the river and the lake's bell parameter at a position.
    fn shape(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let d = river_d(x, z).min(if x > 120.0 { outflow_d(x, z) } else { f32::MAX });
        let bank = if d < 2.5 { -5.0 } else { lerp(-5.0, 0.0, smoothstep(2.5, 7.0, d)) };
        let far = (d - 7.0).max(0.0);
        let rise = (0.00045 * far * far).min(50.0);
        let (mut bumps, mut lake) = (0.0, f32::MAX);
        for (i, b) in BUMPS.iter().enumerate() {
            let (dx, dz) = (x - b.0, z - b.1);
            let t = dx * dx / (2.0 * b.3 * b.3) + dz * dz / (2.0 * b.4 * b.4);
            if t < 12.0 { bumps += b.2 * bell(t); }
            if i == LAKE { lake = t; }
        }
        // The heights never stand on the water.
        let dry = smoothstep(10.0, 45.0, d);
        // The south cliff: sheer and 36 high at The Yawn, bending north to either side into a bowl, where it also
        // loses height and leans back into ordinary hillside. Its line and its crest both wander.
        let (ss, sn) = ((x - 18.0).abs(), (x - 10.0).abs());
        let line_s = z + 19.0 * fbm2(self.seed ^ 0x51, x as f64 / 46.0, 0.5, 3) * smoothstep(8.0, 60.0, ss) + (0.0007 * ss * ss).min(30.0);
        let crest_s = 36.0 * (0.35 + 0.65 * bell(ss * ss / 28_800.0)) * (1.0 + 0.4 * fbm2(self.seed ^ 0x53, x as f64 / 60.0, 1.5, 2) * smoothstep(30.0, 90.0, ss));
        let cliff = crest_s * smoothstep(80.0, 92.0 + 26.0 * smoothstep(50.0, 170.0, ss), line_s) * dry;
        // The north ridge, notched by The Gap at x = 10.
        let gap = bell(sn * sn / 400.0);
        let line_n = 16.0 * fbm2(self.seed ^ 0x52, x as f64 / 80.0, 3.5, 2) * smoothstep(20.0, 60.0, sn) - z + (0.0006 * sn * sn).min(34.0);
        let crest_n = 40.0 * (0.62 + 0.38 * fbm2(self.seed ^ 0x54, x as f64 / 75.0, 7.5, 2) * smoothstep(30.0, 90.0, sn));
        let ridge = crest_n * smoothstep(150.0, 200.0, line_n) * (1.0 - gap) * dry;
        // Rolling hills towards the rim, so the skyline has no level stretch.
        let r = (x * x + z * z).sqrt();
        let rim = 12.0 * fbm2(self.seed ^ 0x62, x as f64 / 85.0, z as f64 / 85.0, 3) * smoothstep(110.0, 210.0, r) * dry * (1.0 - bell(sn * sn / 900.0) * smoothstep(100.0, 160.0, -z));
        let n = 1.5 * fbm2(self.seed, x as f64 / 24.0, z as f64 / 24.0, 3);
        let mut h = 99.0 + bank + rise + bumps + cliff + ridge + rim + n;
        for p in &PADS {
            let (dist, y, fall) = match *p {
                Pad::Rect(x0, z0, x1, z1, y, fall) => { let (dx, dz) = ((x0 - x).max(x - x1).max(0.0), (z0 - z).max(z - z1).max(0.0)); ((dx * dx + dz * dz).sqrt(), y, fall) }
                Pad::Disc(cx, cz, r, y, fall) => { let (dx, dz) = (x - cx, z - cz); (((dx * dx + dz * dz).sqrt() - r).max(0.0), y, fall) }
            };
            if dist < fall { h = lerp(h, y + 0.5, 1.0 - smoothstep(0.0, fall, dist)); }
        }
        (h, d, lake)
    }
    /// Distance to the middle of Wolf Wood, with a ragged edge.
    fn wood_d(&self, x: f32, z: f32) -> f32 { let (dx, dz) = (x - WOOD.0, z - WOOD.1); (dx * dx + dz * dz).sqrt() + 9.0 * fbm2(self.seed ^ 0x44, x as f64 / 28.0, z as f64 / 28.0, 2) }
    /// y of the top ground block of the authored valley at (x, z).
    pub fn top(&self, x: i32, z: i32) -> i32 { self.shape(x as f32, z as f32).0.floor() as i32 + self.dy }
    /// Could the valley have any say at (x, z)? A cheap outer bound.
    #[inline] pub fn covers(&self, x: i32, z: i32) -> bool { x * x + z * z < OUTER * OUTER }

    /// None where the valley has no say. Called for every terrain sample: cheap and exact, no stored map.
    pub fn ground(&self, x: i32, z: i32) -> Option<ValleyGround> {
        if x.abs() >= OUTER || z.abs() >= OUTER { return None; }
        let (xf, zf) = (x as f32, z as f32);
        let w = self.weight(xf, zf);
        if w <= 0.0 { return None; }
        let (h, d, lake) = self.shape(xf, zf);
        let level = if d < 9.0 { if x < 2 { 96 } else { 95 } } else if lake < 2.6 || (xf - 292.0) * (xf - 292.0) + (zf + 8.0) * (zf + 8.0) < 196.0 { 95 } else { -1 };
        let water = if level > h.floor() as i32 { level + self.dy } else { -1 };
        // The valley's biomes end in tongues and islands, not along the outline.
        let own = w >= 1.0 || w > 0.5 + 0.3 * fbm2(self.seed ^ 0x63, x as f64 / 17.0, z as f64 / 17.0, 2);
        let biome = if !own { 255 } else if self.wood_d(xf, zf) < WOOD.2 { self.wood } else { self.home };
        Some(ValleyGround { h: h + self.dy as f32, w, water, biome })
    }

    /// Where the ground is authored the valley decides where trees root: trees per 100 blocks of ground and which tree
    /// (index into `Registry::trees`). None where the wild decides; towards the rim the two are mixed root by root, so
    /// the woods feather into each other. Clearings, paths and the five sight lines stay open.
    pub fn tree_rule(&self, x: i32, z: i32) -> Option<(f32, Option<u16>)> {
        if x.abs() >= OUTER || z.abs() >= OUTER { return None; }
        const OPEN: Option<(f32, Option<u16>)> = Some((0.0, None));
        let (xf, zf) = (x as f32, z as f32);
        let w = self.weight(xf, zf);
        if w <= 0.0 || (w < 1.0 && unit(hash2(self.seed ^ 0x71, x, z)) >= smoothstep(0.15, 0.85, w)) { return None; }
        let near = |cx: f32, cz: f32, r: f32| { let (dx, dz) = (xf - cx, zf - cz); dx * dx + dz * dz < r * r };
        if near(0.0, 0.0, 13.0) || near(70.0, -110.0, 11.0) || near(-63.0, -117.0, 10.0) || near(-43.0, -104.0, 15.0) || near(16.0, -114.0, 9.0) || near(-146.0, 41.0, 7.0) { return OPEN; }
        if in_rect((-44, -120, 30, -48), x, z) || in_rect((-52, -38, -5, -1), x, z) || in_rect((9, 68, 27, 84), x, z) { return OPEN; }
        // Nothing tall inside the wedge around each sight line from the knoll.
        for (tx, tz) in [(0.0f32, -90.0f32), (65.0, -107.0), (-63.0, -117.0), (8.0, -32.0)] {
            let len = (tx * tx + tz * tz).sqrt();
            let along = (xf * tx + zf * tz) / len;
            if along > 2.0 && along < len + 6.0 && (xf * tz - zf * tx).abs() / len < 4.0 + 0.09 * along { return OPEN; }
        }
        let (h, d, _) = self.shape(xf, zf);
        if d < 6.0 || path_d(xf, zf) < 3.5 { return OPEN; }
        let dw = self.wood_d(xf, zf);
        if dw < WOOD.2 { return Some((6.5 * (1.0 - smoothstep(44.0, WOOD.2, dw)) + 0.4, self.pine)); }
        if near(14.0, 10.0, 8.5) { return Some((5.5, self.paleleaf)); }
        if d < 13.0 { return Some((0.8, self.willow)); }
        // Meadow: lone paleleaf and loose clumps. The higher the ground, the more pine stands, with gaps between them.
        let clump = fbm2(self.seed ^ 0x33, x as f64 / 38.0, z as f64 / 38.0, 2);
        let high = smoothstep(108.0, 126.0, h + 5.0 * fbm2(self.seed ^ 0x34, x as f64 / 21.0, z as f64 / 21.0, 2));
        let stand = smoothstep(-0.15, 0.35, clump);
        let meadow = 0.15 + 1.6 * smoothstep(0.1, 0.5, clump);
        Some((lerp(meadow, 0.3 + 3.2 * stand, high), if high * stand > 0.3 { self.pine } else { self.paleleaf }))
    }

    /// Pass 6: paths, fields, buildings, authored trees, the cave and anything else placed by hand.
    pub fn decorate(&self, g: &Generator, buf: &mut ColumnBuf) {
        let (ox, oz) = buf.origin();
        if ox >= HALF || ox + 32 <= -HALF || oz >= HALF || oz + 32 <= -HALF { return; }
        let reg = &*g.reg;
        let dy = self.dy;
        let id = |k: &str| reg.block_id(Sym::new(k));
        let or = |a: BlockId, b: BlockId| if a.is_air() { b } else { a };
        let stone = g.ids.stone;
        let (path, plank, stonework, tilled, fence, log) = (or(id("path"), g.ids.loam), or(id("plank"), stone), or(id("stonework"), stone), or(id("tilled_soil"), g.ids.loam), id("fence"), or(id("pine_log"), id("plank")));
        let crops = [[id("hullgrain_crop"), id("hullgrain_ripe")], [id("knobroot_crop"), id("knobroot_ripe")], [id("gourd_crop"), id("gourd_ripe")]];
        let soft = |c: Cell| !c.is_air() && { let p = reg.bprops(c.block()); p.get(Prop::Solid) == 0 && p.get(Prop::Fluid) == 0 };

        // 1. The ground: paths, the field, things standing in the river.
        for lz in 0..32usize { for lx in 0..32usize {
            let (x, z) = (ox + lx as i32, oz + lz as i32);
            if x.abs() >= HALF || z.abs() >= HALF { continue; }
            let i = lx | lz << 5;
            let (gy, wy) = (buf.ground[i] as i32, buf.water[i] as i32);
            let fill = |buf: &mut ColumnBuf, b: BlockId, from: i32, to: i32| for y in from..=to { buf.set(x, y, z, Cell::new(b)); };
            if wy > gy {
                // The weir: a stone lip under the higher water.
                if x == 2 && wy >= 96 + dy { fill(buf, stone, gy + 1, 95 + dy); }
                // Stepping stones: seven slabs awash at the surface, each touching the next.
                if (-61..=-60).contains(&x) && (-55..=-41).contains(&z) { let k = (z + 55) / 2; if x == -60 - (k & 1) || (z + 55) % 2 == 0 && k > 0 && x == -60 - ((k - 1) & 1) { fill(buf, stone, gy + 1, wy); } }
                // Corner posts of the plank bridge and the two piers of the Old arch.
                if (x == -2 || x == 1) && (z == -41 || z == -31) { fill(buf, log, gy + 1, 99 + dy); }
                if (57..=58).contains(&x) && (z == -24 || z == -15) { fill(buf, stonework, gy + 1, 97 + dy); }
            }
            // Fisher's rock.
            if (7..=9).contains(&x) && (-33..=-31).contains(&z) && gy < 97 + dy { fill(buf, stone, gy + 1, 97 + dy); }
            // Decks: the plank bridge and the broken Old arch (two blocks are gone).
            if (-1..=0).contains(&x) && (-43..=-29).contains(&z) && gy < 98 + dy { buf.set(x, 98 + dy, z, Cell::new(plank)); for y in 99..=100 { buf.set(x, y + dy, z, Cell::AIR); } }
            if (57..=58).contains(&x) && (-28..=-11).contains(&z) && z != -20 && z != -19 && gy < 98 + dy { buf.set(x, 98 + dy, z, Cell::new(stonework)); }
            if (x, z) == (57, -27) || (x, z) == (58, -12) { buf.set(x, 99 + dy, z, Cell::new(stonework)); }
            if wy > gy { continue; }
            let above = buf.get(x, gy + 1, z);
            if in_rect(FIELD, x, z) {
                buf.set(x, gy, z, Cell::new(tilled));
                let h = hash2(self.seed, x, z);
                let kind = if z <= -27 { 0 } else if z <= -23 { 1 } else { 2 };
                let crop = if (x, z) == (-24, -24) { id("scarecrow") } else if x & 1 == 0 { crops[kind][h.is_multiple_of(4) as usize] } else { BlockId::AIR };
                if above.is_air() || soft(above) { buf.set(x, gy + 1, z, Cell::new(crop)); }
            } else if on_path(x, z) {
                buf.set(x, gy, z, Cell::new(path));
                if soft(above) { buf.set(x, gy + 1, z, Cell::AIR); }
            }
            // The pen: a fence with its gate left open towards the knoll.
            if in_rect(PEN, x, z) && (x == PEN.0 || x == PEN.2 || z == PEN.1 || z == PEN.3) && !(x == PEN.2 && (z == -10 || z == -9)) && !fence.is_air() { buf.set(x, gy + 1, z, Cell::new(fence)); }
            if z == -15 && matches!(x, -40 | -35 | -30 | -25) { buf.set(x, gy + 1, z, Cell::new(or(id("boundary_stone"), stone))); }
            match (x, z) { (11, 7) | (17, 13) | (12, 14) => { buf.set(x, gy + 1, z, Cell::new(id("paleleaf_sapling"))); } (18, 8) => { buf.set(x, gy + 1, z, Cell::new(or(id("duskberry_bush_ripe"), id("duskberry_bush")))); } _ => {} }
        } }

        // 2. The Count.
        let standing = or(id("standing_stone"), stone);
        for (sx, sz) in STONES { for y in 129..=132 { buf.set(70 + sx, y + dy, -110 + sz, Cell::new(standing)); } }
        buf.set(70, 129 + dy, -110, Cell::new(or(id("altar"), stonework)));

        // 3. Buildings.
        for &(key, x, y, z, rot) in STAMPS {
            let Some(def) = reg.structure(Sym::new(key)) else { continue };
            let y = if y == 0 { self.top(x + 1, z + 1) + 1 } else { y + dy };
            structures::stamp(reg, def, BlockPos::new(x, y, z), rot, buf, true);
        }

        // 4. Trees planted by hand.
        let mut tree = |def: Option<u16>, x: i32, z: i32, shape: Option<TreeShape>, h: u8, crown: u8| {
            let Some(d) = def.and_then(|i| reg.trees.get(i as usize)) else { return };
            if x + trees::FAR < ox || x - trees::FAR >= ox + 32 || z + trees::FAR < oz || z - trees::FAR >= oz + 32 { return; }
            let d = TreeDef { shape: shape.unwrap_or(d.shape), h_min: h, h_max: h, crown, fruit: Sym::NONE, ..d.clone() };
            let t = trees::grow(reg, &d, BlockPos::new(x, self.top(x, z) + 1, z), hash2(self.seed, x, z) as u64);
            trees::write(buf, reg, &t);
        };
        tree(self.paleleaf, 5, -3, Some(TreeShape::Round), 6, 1);
        tree(self.elder.or(self.paleleaf), 16, -114, Some(TreeShape::Giant), 20, 7);
        for (i, (x, z)) in GROVE.iter().enumerate() { tree(self.elder.or(self.paleleaf), *x, *z, Some(TreeShape::Giant), 14 + i as u8, 5); }
        tree(self.paleleaf, 128, 40, Some(TreeShape::Dead), 6, 1);

        self.yawn(g, buf);
        self.den(buf);
    }

    /// The Yawn: a mouth five wide and four high in the south cliff, a tunnel, and the glowcap chamber with the first ore.
    fn yawn(&self, g: &Generator, buf: &mut ColumnBuf) {
        let (ox, oz) = buf.origin();
        if !(ox <= 34 && ox + 32 > 4 && oz <= 170 && oz + 32 > 70) { return; }
        let reg = &*g.reg; let dy = self.dy;
        let id = |k: &str| reg.block_id(Sym::new(k));
        let solid = |c: Cell| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0;
        for s in YAWN.windows(2) {
            let (a, b) = (s[0], s[1]);
            let (x0, x1, z0, z1) = ((a.0.min(b.0) - 3.0) as i32, (a.0.max(b.0) + 3.0) as i32, (a.2.min(b.2) - 3.0) as i32, (a.2.max(b.2) + 3.0) as i32);
            for z in z0.max(oz)..=z1.min(oz + 31) { for x in x0.max(ox)..=x1.min(ox + 31) {
                let (d, t) = seg_d(x as f32, z as f32, (a.0, a.2), (b.0, b.2));
                if d > 2.6 { continue; }
                let fy = lerp(a.1, b.1, t).round() as i32 + dy;
                for y in fy..fy + if d > 1.9 { 3 } else { 4 } { buf.set(x, y, z, Cell::AIR); }
                // A glowcap every dozen steps leads the eye down.
                if d < 2.0 && z > 84 && hash2(self.seed ^ 0x9A, x, z).is_multiple_of(37) && solid(buf.get(x, fy - 1, z)) { buf.set(x, fy, z, Cell::new(id("glowcap"))); }
            } }
        }
        let (cx, cy, cz) = (CHAMBER.0, CHAMBER.1 + dy, CHAMBER.2);
        let floor = 91 + dy;
        for z in (cz - 9).max(oz)..=(cz + 9).min(oz + 31) { for x in (cx - 9).max(ox)..=(cx + 9).min(ox + 31) {
            let q = 1.0 - ((x - cx) * (x - cx) + (z - cz) * (z - cz)) as f32 / 82.0;
            if q <= 0.0 { continue; }
            let half = (5.0 * q.sqrt()) as i32;
            let (lo, hi) = ((cy - half).max(floor), cy + half);
            if hi < lo { continue; }
            for y in lo..=hi { buf.set(x, y, z, Cell::AIR); }
            let h = hash2(self.seed ^ 0xC4, x, z) % 100;
            if solid(buf.get(x, lo - 1, z)) {
                let b = match h { 0..=11 => id("glowcap"), 12..=15 => id("mushroom"), 16..=20 => id("chert"), 21..=27 => id("moss"), _ => BlockId::AIR };
                buf.set(x, lo, z, Cell::new(b));
            }
            if h >= 94 && solid(buf.get(x, hi + 1, z)) { buf.set(x, hi + 1, z, Cell::new(id("lumen"))); }
        } }
        // The first ore: a black seam in the east wall, russet to the south.
        for (key, bx, by, bz) in [("char_seam", 27, 93, 154), ("char_seam", 26, 95, 150), ("russet_ore", 12, 93, 161), ("russet_ore", 22, 96, 162), ("russet_ore", 9, 94, 151)] {
            let ore = id(key);
            if ore.is_air() { continue; }
            for z in bz - 2..=bz + 2 { for y in by - 2..=by + 2 { for x in bx - 2..=bx + 2 {
                let d2 = (x - bx) * (x - bx) + (y - by) * (y - by) + (z - bz) * (z - bz);
                let c = buf.get(x, y + dy, z).block();
                if d2 <= 5 && (c == g.ids.stone || c == g.ids.deepstone) && !hash3(self.seed, x, y, z).is_multiple_of(5) { buf.set(x, y + dy, z, Cell::new(ore)); }
            } } }
        }
    }

    /// The wolf den: a pocket under the mound at the west end of Wolf Wood, open to the east.
    fn den(&self, buf: &mut ColumnBuf) {
        let (ox, oz) = buf.origin();
        if !(ox <= -140 && ox + 32 > -158 && oz <= 47 && oz + 32 > 36) { return; }
        let f = self.top(-144, 41);
        for z in 38..=46 { for x in -155..=-144 { for y in f + 1..=f + 3 {
            let (dx, dy, dz) = ((x + 151) as f32 / 3.4, (y - f - 1) as f32 / 2.4, (z - 42) as f32 / 3.4);
            let room = dx * dx + dy * dy + dz * dz < 1.0;
            let hall = (41..=42).contains(&z) && x >= -151 && y <= f + 2;
            if room || hall { buf.set(x, y, z, Cell::AIR); }
        } } }
    }

    /// Every named place of the valley: the landmarks plus spots inside buildings (`home_tull_bed`, `forge_work`, ...).
    pub fn places(&self) -> Vec<(Sym, BlockPos)> {
        let mut v: Vec<(Sym, BlockPos)> = PLACES.iter().map(|p| (Sym::new(p.0), BlockPos::new(p.2, p.3 + self.dy, p.4))).collect();
        v.extend(NATURAL.iter().map(|n| (Sym::new(n.0), self.natural(n.2, n.3))));
        v.push((Sym::new("yawn_chamber"), BlockPos::new(CHAMBER.0, 91 + self.dy, CHAMBER.2)));
        v
    }
    /// Feet position of one named place.
    pub fn place(&self, key: &str) -> Option<BlockPos> { let k = Sym::new(key); self.places().into_iter().find(|p| p.0 == k).map(|p| p.1) }
    fn natural(&self, x: i32, z: i32) -> BlockPos {
        let g = self.ground(x, z);
        let y = self.top(x, z).max(g.map_or(0, |g| g.water));
        BlockPos::new(x, y + 1, z)
    }
    pub fn landmarks(&self, out: &mut Vec<Landmark>) {
        out.extend(NATURAL.iter().map(|n| Landmark { key: Sym::new(n.0), name: n.1.into(), at: self.natural(n.2, n.3), r: n.4 }));
        out.extend(PLACES.iter().filter(|p| !p.1.is_empty()).map(|p| Landmark { key: Sym::new(p.0), name: p.1.into(), at: BlockPos::new(p.2, p.3 + self.dy, p.4), r: p.5 }));
        out.push(Landmark { key: Sym::new("yawn_chamber"), name: "Glowcap chamber".into(), at: BlockPos::new(CHAMBER.0, 91 + self.dy, CHAMBER.2), r: 9 });
    }
    /// The five things a new player must see from the knoll: (eye, target). Each ray is free of blocks at generation.
    pub fn sight_lines(&self) -> [(Vec3, Vec3); 5] {
        let dy = self.dy as f32;
        let eye = Vec3::new(0.5, self.top(0, 0) as f32 + 2.6, 0.5);
        [
            (eye, Vec3::new(0.5, 116.5 + dy, -89.5)),                       // bell tower roof
            (eye, Vec3::new(65.5, 132.5 + dy, -106.5)),                     // a stone of The Count
            (eye, Vec3::new(-62.5, 136.9 + dy, -116.5)),                    // the rock above the hut
            (eye, Vec3::new(8.5, 99.6 + dy, -31.5)),                        // whoever stands on Fisher's rock
            (eye, Vec3::new(5.5, self.top(5, -3) as f32 + 3.5, -2.5)),      // First Alder
        ]
    }
    /// Feet position and facing (radians, 0 = north) of a new player.
    pub fn spawn(&self, g: &Generator) -> (BlockPos, f32) { (BlockPos::new(0, g.ground_y(0, 0) + 1, 0), 0.0) }
}
