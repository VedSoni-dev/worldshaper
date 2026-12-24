//! Terrain shape: one pure function `Terrain::sample(x, z)` gives the ground height, water level and climate of a
//! position; `fill` turns a grid of samples into blocks. `Generator::ground`, LOD tiles and the column all read the
//! same samples, so they agree exactly. How to tune: docs/build/gen.md.
use crate::{noise::*, valley::Valley, ColumnBuf, Generator, Ground};
use std::cell::RefCell;
use ws_types::*;

/// What kind of ground a sample is; decides the bed material.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Bed { Land, Sea, River, Lake, Fen }

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Ground height; the top solid block is `floor(h)`.
    pub h: f32,
    /// y of the top water cell above the ground, -1 when dry.
    pub water: i32,
    /// Climate, 0..=100.
    pub heat: f32, pub wet: f32, pub weird: f32,
    /// 0..1, how mountainous.
    pub rough: f32,
    /// 0..=100 for biome matching: 50 at sea level, rising fast over the first few blocks (so `shore` stays a thin band), 100 on the highest peaks, 0 on the deep sea floor.
    pub height: f32,
    pub bed: Bed,
    /// Open cells below the ground (`void_lo..void_hi`): the gap under a floating isle, a hollow-world cavern.
    pub void_lo: i32, pub void_hi: i32,
    /// y of the top water cell inside the void, -1 for none.
    pub void_water: i32,
    /// Biome forced by the valley, 255 = climate decides.
    pub force_biome: u8,
}
impl Sample {
    /// y of the top solid block.
    #[inline] pub fn y(&self) -> i32 { self.h.floor() as i32 }
    #[inline] pub fn has_void(&self) -> bool { self.void_hi > self.void_lo }
}

/// Shape multipliers of one `TerrainStyle`. 1 = Classic.
#[derive(Clone, Copy, Debug)]
struct Params {
    /// Continent wavelength in blocks and offset: higher bias = more land.
    cont_len: f64, cont_bias: f32,
    /// Extra land near the origin so the first steps are never open sea.
    origin: f32,
    /// Scale of the land part of the coast curve.
    land: f32,
    /// Lift of all land (canyon plateaus).
    plateau: f32,
    mount_bias: f32, mount_amp: f32, hill: f32, detail: f32,
    /// Stepped cliffs inland, sea cliffs, undercut ledges.
    terrace: f32, cliffs: f32, overhang: f32,
    river: f32, fens: f32, lakes: bool,
    /// How much mountains suppress terraces (1 = ridges stay clean, 0 = stepped mesas).
    crest: f32,
    /// Climate offset of the style.
    heat: f32, wet: f32,
}
const CLASSIC: Params = Params { cont_len: 3600.0, cont_bias: 0.14, origin: 0.5, land: 1.0, plateau: 0.0, mount_bias: 0.0, mount_amp: 1.0, hill: 1.0, detail: 1.0, terrace: 0.6, cliffs: 1.0, overhang: 1.0, river: 1.0, fens: 1.0, lakes: true, crest: 0.85, heat: 0.0, wet: 0.0 };
fn params(style: TerrainStyle) -> Params {
    match style {
        TerrainStyle::Classic => CLASSIC,
        TerrainStyle::Rolling => Params { mount_bias: -0.12, mount_amp: 0.24, hill: 1.7, terrace: 0.12, cliffs: 0.3, overhang: 0.3, ..CLASSIC },
        TerrainStyle::Jagged => Params { mount_bias: 0.28, mount_amp: 1.22, hill: 1.3, detail: 1.7, terrace: 0.8, cliffs: 1.5, overhang: 1.6, ..CLASSIC },
        TerrainStyle::Flat => Params { cont_bias: 0.45, land: 0.3, plateau: 4.0, mount_amp: 0.0, hill: 0.1, detail: 0.3, terrace: 0.0, cliffs: 0.0, overhang: 0.0, fens: 0.6, ..CLASSIC },
        TerrainStyle::Archipelago => Params { cont_len: 760.0, cont_bias: -0.3, origin: 0.55, mount_bias: 0.3, mount_amp: 0.6, hill: 0.8, cliffs: 1.3, ..CLASSIC },
        TerrainStyle::Floating => Params { cont_len: 700.0, cont_bias: -0.42, origin: 0.15, mount_amp: 0.2, hill: 0.6, terrace: 0.0, cliffs: 0.0, overhang: 0.0, river: 0.0, fens: 0.0, lakes: false, ..CLASSIC },
        TerrainStyle::Canyon => Params { cont_bias: 0.3, plateau: 34.0, mount_bias: -0.15, mount_amp: 0.35, hill: 0.55, terrace: 1.0, cliffs: 1.2, overhang: 1.4, fens: 0.0, crest: 0.0, heat: 16.0, wet: -12.0, ..CLASSIC },
        TerrainStyle::Hollow => Params { mount_amp: 0.85, ..CLASSIC },
    }
}
/// Elevation above sea level against continentalness.
const COAST: [(f32, f32); 9] = [(-1.2, -62.0), (-0.5, -44.0), (-0.2, -17.0), (-0.07, -3.5), (0.0, 2.0), (0.05, 6.5), (0.14, 10.0), (0.4, 16.0), (0.8, 24.0)];
/// Biome `height` above 50 against blocks above the sea.
const LAND_HEIGHT: [(f32, f32); 6] = [(0.0, 0.0), (1.5, 3.5), (3.0, 6.0), (12.0, 8.5), (40.0, 20.0), (104.0, 50.0)];
const LAKE_CELL: i32 = 1024;
/// Water level inside hollow-world caverns.
const CAVERN_WATER: i32 = 24;

#[derive(Clone, Copy, Debug)]
struct Lake { x: f32, z: f32, r: f32, depth: f32, /** y of the top water cell */ level: i32 }

struct Land { landm: f32, mount: f32, base: f32, e: f32, detail: f32, wx: f64, wz: f64 }

pub struct Terrain {
    s: [u32; 40], p: Params, style: TerrainStyle, mix: BiomeMix,
    sea: f32, half: f32, origin_r: f32, classic: bool,
    /// Land above the sea is squeezed by this when the sea level is high, so peaks still fit under the sky.
    squeeze: f32,
    id: u64,
}

type LakeSlot = (u64, i32, i32, Option<Lake>);
thread_local! { static LAKES: RefCell<[LakeSlot; 16]> = const { RefCell::new([(0, i32::MIN, 0, None); 16]) }; }

impl Terrain {
    pub fn new(st: &WorldSettings) -> Self {
        let s = std::array::from_fn(|i| seed32(st.seed, 0x7E44 + i as u32));
        let half = if st.size == WorldSize::Infinite { 0.0 } else { st.size.half_extent() as f32 };
        let sea = st.sea_level as f32;
        let id = rng::hash2(st.seed, st.terrain as u64 | (st.size as u64) << 8 | (st.biomes as u64) << 16 | (st.sea_level as u64) << 24 | (st.classic_valley as u64) << 32 | (st.single_biome as u64) << 40) | 1;
        Terrain { s, p: params(st.terrain), style: st.terrain, mix: st.biomes, sea, half, origin_r: if half > 0.0 { (half * 0.6).min(1700.0) } else { 1700.0 }, classic: st.classic_valley, squeeze: ((250.0 - sea) / 154.0).min(1.0), id }
    }
    /// How far below the ground the undercut pass may reach sideways; 0 = style has no overhangs.
    pub fn overhang(&self) -> f32 { self.p.overhang }

    /// Large-scale land: continents, mountains, hills, terraces and sea cliffs. No rivers, lakes or fens yet.
    fn land(&self, x: i32, z: i32) -> Land {
        let (p, s) = (&self.p, &self.s);
        let (xf, zf) = (x as f64, z as f64);
        let wx = xf + (fbm2(s[0], xf / 700.0, zf / 700.0, 2) * 120.0) as f64;
        let wz = zf + (fbm2(s[1], xf / 700.0, zf / 700.0, 2) * 120.0) as f64;
        let r = (xf * xf + zf * zf).sqrt() as f32;
        let mut cont = fbm2(s[2], wx / p.cont_len, wz / p.cont_len, 4) * 1.3 + p.cont_bias;
        cont += p.origin * (1.0 - smoothstep(self.origin_r * 0.35, self.origin_r, r));
        if self.half > 0.0 {
            let rr = r + fbm2(s[3], xf / (self.half as f64 * 0.4), zf / (self.half as f64 * 0.4), 3) * self.half * 0.16;
            cont = lerp(cont, -1.3, smoothstep(self.half * 0.6, self.half * 0.93, rr));
        }
        let mut base = curve(&COAST, cont);
        if base > 0.0 { base = base * p.land + p.plateau * smoothstep(0.0, 0.22, cont); }
        let inland = smoothstep(0.03, 0.32, cont);
        let landm = smoothstep(-0.1, 0.04, cont);
        let mut mount = 0.0; let mut peak = 0.0;
        if p.mount_amp > 0.0 && inland > 0.0 {
            mount = smoothstep(-0.06, 0.4, fbm2(s[4], wx / 1500.0, wz / 1500.0, 3) * 1.3 + p.mount_bias) * inland;
            if mount > 0.0 {
                // Mountain fronts rise sharply out of the lowland; crests are ridged, flanks cut by gullies.
                mount = mount * mount * (3.0 - 2.0 * mount);
                let ridge = ridged2(s[5], wx / 480.0, wz / 480.0, 5);
                let gully = noise2(s[22], xf / 58.0, zf / 58.0).abs() + 0.5 * noise2(s[23], xf / 23.0, zf / 23.0).abs();
                peak = mount * (12.0 + 104.0 * ridge * (0.45 + 0.55 * ridge) - 9.0 * gully * (0.3 + ridge)) * p.mount_amp;
            }
        }
        // The Classic valley is a bowl: ring it with highland so its rim meets ground of its own height, and leave
        // a pass north of the Gap (x 10, z -200).
        if self.classic {
            let sq = x.abs().max(z.abs()) as f32;
            let ring = smoothstep(170.0, 330.0, sq) * (1.0 - smoothstep(650.0, 1250.0, r));
            if ring > 0.0 {
                let gx = (x as f32 - 10.0 - 70.0 * noise2(s[16], zf / 170.0, 0.5)) / 85.0;
                let pass = if z < 0 { 1.0 - 0.75 / (1.0 + gx * gx * gx * gx) } else { 1.0 };
                base += ring * pass * (30.0 + 12.0 * noise2(s[17], xf / 260.0, zf / 260.0) + 34.0 * ridged2(s[5], xf / 330.0, zf / 330.0, 4));
            }
        }
        let hills = fbm2(s[6], xf / 210.0, zf / 210.0, 4);
        let detail = fbm2(s[7], xf / 34.0, zf / 34.0, 3);
        let hill_amp = if landm > 0.0 { (3.0 + 8.0 * inland + 9.0 * mount) * p.hill } else { 7.0 };
        let mut e = base + hills * lerp(7.0, hill_amp, landm) + peak + detail * (0.9 + 1.8 * mount) * p.detail;
        // Terraces: stepped cliffs with flat treads, where the mask says so.
        if p.terrace > 0.0 && e > 5.0 {
            let tm = smoothstep(0.08, 0.42, fbm2(s[14], wx / 800.0, wz / 800.0, 2) * 1.3 + (p.terrace - 0.6) * 0.5) * p.terrace.min(1.0);
            if tm > 0.0 {
                let step = 13.0 + 5.0 * noise2(s[16], xf / 900.0, zf / 900.0);
                let q = (e - 5.0) / step; let qi = q.floor(); let rise = smoothstep(0.44, 0.56, q - qi);
                let stepped = 5.0 + (qi + rise * rise * (3.0 - 2.0 * rise)) * step;
                // Crests stay sharp: the steps fade out where the mountains are in full swing.
                e = lerp(e, stepped, tm * 0.88 * smoothstep(5.0, 9.0, e) * (1.0 - p.crest * mount));
            }
        }
        // Sea cliffs: some coasts jump straight up from the beach.
        if p.cliffs > 0.0 && e > 0.4 && e < 44.0 {
            let cm = smoothstep(0.12, 0.45, fbm2(s[15], xf / 620.0, zf / 620.0, 2) * 1.3);
            e += cm * 12.0 * p.cliffs * smoothstep(0.9, 1.7, e) * (1.0 - smoothstep(26.0, 44.0, e));
        }
        Land { landm, mount, base, e, detail, wx, wz }
    }

    fn make_lake(&self, cx: i32, cz: i32) -> Option<Lake> {
        let h = hash2(self.s[18], cx, cz);
        if h % 100 >= 62 { return None; }
        // Mostly ponds and tarns, now and then a real lake.
        let u = unit(hash2(self.s[19], cx, cz));
        let r = 24.0 + u * u * 84.0;
        // Centres stay far enough from the cell border that a lake and its rim never leave the cell.
        let x = cx * LAKE_CELL + 310 + (hash2(self.s[20], cx, cz) % 404) as i32;
        let z = cz * LAKE_CELL + 310 + (hash2(self.s[21], cx, cz) % 404) as i32;
        if self.classic && x.abs() < 520 && z.abs() < 520 { return None; }
        let c = self.land(x, z);
        if c.e < 4.0 || c.e > 72.0 || c.mount > 0.55 { return None; }
        let ri = r as i32;
        for (dx, dz) in [(ri, 0), (-ri, 0), (0, ri), (0, -ri)] { if (self.land(x + dx, z + dz).e - c.e).abs() > 9.0 { return None; } }
        Some(Lake { x: x as f32, z: z as f32, r, depth: 3.5 + unit(h) * 6.0, level: (self.sea + c.e * self.squeeze).floor() as i32 - 1 })
    }
    fn lake(&self, x: i32, z: i32) -> Option<Lake> {
        let (cx, cz) = (x.div_euclid(LAKE_CELL), z.div_euclid(LAKE_CELL));
        let slot = (hash2(7, cx, cz) & 15) as usize;
        if let Some(l) = LAKES.with(|c| { let e = c.borrow()[slot]; (e.0 == self.id && e.1 == cx && e.2 == cz).then_some(e.3) }) { return l; }
        let l = self.make_lake(cx, cz);
        LAKES.with(|c| c.borrow_mut()[slot] = (self.id, cx, cz, l));
        l
    }

    /// The whole terrain at one position. Pure; about 0.4 microseconds.
    pub fn sample(&self, valley: Option<&Valley>, x: i32, z: i32) -> Sample {
        let (p, s) = (&self.p, &self.s);
        let (xf, zf) = (x as f64, z as f64);
        let l = self.land(x, z);
        let mut e = l.e;
        let mut bed = if e < 0.0 { Bed::Sea } else { Bed::Land };
        // Climate.
        let cf = if self.mix == BiomeMix::Strange { 2.6 } else { 1.0 };
        let (hb, wb, sb) = match self.mix { BiomeMix::Lush => (4.0, 22.0, 0.0), BiomeMix::Arid => (14.0, -28.0, 0.0), BiomeMix::Frozen => (-34.0, 0.0, 0.0), BiomeMix::Strange => (0.0, 0.0, 35.0), _ => (0.0, 0.0, 0.0) };
        let heat0 = 50.0 + 55.0 * fbm2(s[8], l.wx * cf / 2300.0, l.wz * cf / 2300.0, 3) + hb + p.heat;
        let mut wet = 50.0 + 55.0 * fbm2(s[9], l.wx * cf / 1700.0, l.wz * cf / 1700.0, 3) + wb + p.wet;
        let weird = ((fbm2(s[10], l.wx * cf / 1200.0, l.wz * cf / 1200.0, 2) * 1.3 - 0.28).max(0.0) * 150.0 + sb).min(100.0);

        // Rivers run where a slow noise crosses zero. Their beds sit just under sea level in the lowlands and climb
        // into dry passes through the mountains, so all open water shares one level.
        let mut e_bio = e;
        let mut river_t = 1.0;
        if p.river > 0.0 && l.landm > 0.0 {
            let mw = (noise2(s[11], xf / 90.0, zf / 90.0) * 16.0) as f64;
            let d = fbm2(s[12], (l.wx + mw) / 1400.0, (l.wz - mw) / 1400.0, 2).abs();
            let core = 0.011;
            let present = smoothstep(-0.4, -0.12, fbm2(s[13], xf / 2600.0, zf / 2600.0, 2) * 1.3);
            let smooth_e = l.base + l.mount * 46.0 * p.mount_amp;
            let canyon = self.style == TerrainStyle::Canyon;
            let floor_e = -3.4 + (smooth_e - if canyon { 60.0 } else { 26.0 }).max(0.0) * 0.8 + (1.0 - present) * 16.0;
            let carve = |d: f32, core: f32, width: f32, floor_e: f32, e: &mut f32| -> f32 {
                let t = smoothstep(core, core + width, d);
                if *e > floor_e {
                    let k = if canyon { let q = t * 3.0; let qi = q.floor().min(2.0); (qi + smoothstep(0.62, 0.8, q - qi)) / 3.0 } else { t * t };
                    *e = lerp(*e, floor_e + (*e - floor_e) * k, l.landm * p.river.min(1.0));
                }
                t
            };
            let t = carve(d, core, if canyon { 0.085 } else { lerp(0.055, 0.035, l.mount) }, floor_e, &mut e);
            if canyon {
                // Dry side canyons feeding the river gorge.
                let d2 = fbm2(s[24], (l.wx - mw) / 520.0, (l.wz + mw) / 520.0, 2).abs();
                carve(d2, 0.008, 0.07, floor_e.max(7.0) + 4.0, &mut e);
            }
            wet += 14.0 * (1.0 - t);
            river_t = t;
            if t < 0.3 && e < 0.0 { bed = Bed::River; }
        }
        // Fens: wet lowland flattened to the water table, a mosaic of pools, mud and hummocks.
        if p.fens > 0.0 && wet > 60.0 && e > -5.0 && e < 12.0 {
            let m = smoothstep(60.0, 74.0, wet) * (1.0 - smoothstep(0.02, 0.2, l.mount)) * smoothstep(-5.0, -1.5, e) * (1.0 - smoothstep(6.0, 12.0, e)) * smoothstep(0.02, 0.4, river_t) * p.fens;
            if m > 0.0 {
                let fe = -0.75 + 1.5 * noise2(s[25], xf / 11.0, zf / 11.0) + 0.6 * noise2(s[26], xf / 4.3, zf / 4.3);
                e = lerp(e, fe, m); e_bio = e;
                if m > 0.5 { bed = Bed::Fen; }
                wet += 10.0 * m;
            }
        }
        if bed == Bed::Land && e < -1.0 { bed = Bed::Sea; }
        if e > 0.0 { e *= self.squeeze; }
        let mut h = self.sea + e;
        let mut water = -1;
        // Lakes: a bowl with its own water level and a raised lip on the low side.
        if p.lakes && let Some(lk) = self.lake(x, z) {
            let (dx, dz) = (x as f32 - lk.x, z as f32 - lk.z);
            let reach = lk.r * 2.85;
            if dx.abs() < reach && dz.abs() < reach {
                let dn = (dx * dx + dz * dz).sqrt() / (lk.r * (0.8 + 0.42 * fbm2(s[27], xf / (lk.r as f64 * 1.3), zf / (lk.r as f64 * 1.3), 3)));
                let (lvl, lip) = (lk.level as f32 + 0.6, lk.level as f32 + 1.7);
                if dn < 1.0 {
                    h = lvl - lk.depth * (1.0 - dn * dn) + l.detail * 0.6 * (1.0 - dn);
                    if h.floor() < lk.level as f32 { water = lk.level; bed = Bed::Lake; } else { bed = Bed::Land; }
                    e_bio = e_bio.max(lk.level as f32 - self.sea);
                } else if dn < 1.5 { h = lerp(lvl, h.max(lip), smoothstep(1.0, 1.5, dn)); bed = Bed::Land; }
                else if dn < 2.3 { let hh = h.max(lip); h = lerp(hh, h, smoothstep(1.5, 2.3, dn)); if h >= self.sea { bed = Bed::Land; } }
            }
        }
        let (mut void_lo, mut void_hi, mut void_water) = (0, 0, -1);
        let mut no_sea = false;
        match self.style {
            TerrainStyle::Floating => {
                // Isles hang over an open sea: a top surface and a tapering underside, both plain height functions.
                let m = fbm2(s[28], l.wx / 300.0, l.wz / 300.0, 4) * 1.3 - 0.08;
                let (m2, high) = if m > 0.0 { (m, 0.0) } else { (fbm2(s[29], l.wx / 170.0, l.wz / 170.0, 3) * 1.3 - 0.3, 52.0) };
                if m2 > 0.0 {
                    let k = smoothstep(0.0, 0.2, m2);
                    let alt = self.sea + 44.0 + high + 20.0 * fbm2(s[30], xf / 800.0, zf / 800.0, 2);
                    let hills = fbm2(s[6], xf / 120.0, zf / 120.0, 3);
                    let crag = smoothstep(0.22, 0.55, m2) * ridged2(s[5], xf / 190.0, zf / 190.0, 4);
                    let top = alt + 1.0 + 7.0 * k + hills * 6.0 * k + l.detail * 1.2 + 36.0 * crag * crag;
                    let bot = alt - 1.0 - k * k * (26.0 + 30.0 * ridged2(s[31], xf / 44.0, zf / 44.0, 3)) - 5.0 * k * noise2(s[32], xf / 8.0, zf / 8.0).abs();
                    void_lo = h.floor() as i32 + 1; void_hi = (bot.ceil() as i32).max(void_lo); void_water = self.sea as i32 - 1;
                    if void_hi > void_lo { h = top.min(250.0); bed = Bed::Land; e_bio = (h - self.sea) * 0.35; }
                }
            }
            TerrainStyle::Hollow => {
                // A thin crust over vast caverns held up by pillars, open to the sky through sinkholes.
                let cm = fbm2(s[28], l.wx / 420.0, l.wz / 420.0, 3) * 1.3;
                let k = smoothstep(-0.12, 0.16, cm);
                if k > 0.0 {
                    let mut floor = 27.0 + 9.0 * fbm2(s[29], xf / 150.0, zf / 150.0, 2) + l.detail * 2.0;
                    let sink = smoothstep(0.5, 0.57, fbm2(s[30], l.wx / 380.0, l.wz / 380.0, 2) * 1.3 + 0.35 * k) * smoothstep(6.0, 12.0, h - self.sea);
                    if sink > 0.0 && water < 0 {
                        // The pit is far below the sea but not joined to it; it shares the cavern's own water.
                        h = lerp(h, floor + 1.0, sink); no_sea = true; bed = Bed::Land;
                        if (h.floor() as i32) < CAVERN_WATER { water = CAVERN_WATER; bed = Bed::Lake; }
                    }
                    let crust = 7.0 + 4.0 * noise2(s[31], xf / 40.0, zf / 40.0) + 2.0 * noise2(s[32], xf / 6.0, zf / 6.0).abs();
                    let mut ceil = (h - crust).min(floor + k * (52.0 + 34.0 * fbm2(s[33], xf / 260.0, zf / 260.0, 2)) - 3.0 * noise2(s[34], xf / 13.0, zf / 13.0).abs());
                    let pillar = smoothstep(0.3, 0.42, fbm2(s[35], xf / 64.0, zf / 64.0, 2));
                    if pillar > 0.0 { let mid = (floor + ceil) * 0.5; floor = lerp(floor, mid, pillar); ceil = lerp(ceil, mid, pillar); }
                    if ceil - floor >= 3.0 { void_lo = floor.floor() as i32 + 1; void_hi = ceil.floor() as i32; void_water = CAVERN_WATER; }
                }
            }
            _ => {}
        }
        let mut force_biome = 255;
        // The authored valley replaces the ground where its weight is 1 and blends across its band.
        let mut authored = false;
        if let Some(v) = valley && let Some(a) = v.ground(x, z) {
            let w = clamp01(a.w);
            h = lerp(h, a.h, w);
            e_bio = lerp(e_bio, a.h - self.sea, w);
            if w >= 1.0 { authored = true; water = a.water; bed = Bed::River; }
            else if a.water > h.floor() as i32 { water = water.max(a.water); bed = Bed::River; }
            if w > 0.6 { void_lo = 0; void_hi = 0; }
            // The biome edge wanders instead of following the straight side of the authored rect.
            if w >= 1.0 || w + 0.3 * noise2(s[36], xf / 21.0, zf / 21.0) >= 0.5 { force_biome = a.biome; }
        }
        h = h.clamp(3.0, 250.0);
        let y = h.floor() as i32;
        let sea_y = self.sea as i32 - 1;
        if water < 0 && y < sea_y && !authored && !no_sea { water = sea_y; if bed == Bed::Land { bed = Bed::Sea; } }
        if water <= y { water = -1; if bed != Bed::Fen { bed = Bed::Land; } }
        if void_hi > void_lo { void_lo = void_lo.clamp(2, 250); void_hi = void_hi.min(y - 1); if void_hi <= void_lo { void_lo = 0; void_hi = 0; } }
        let height = if e_bio >= 0.0 { 50.0 + curve(&LAND_HEIGHT, e_bio) } else { 50.0 + e_bio * 0.8 }.clamp(0.0, 100.0);
        let heat = (heat0 - e_bio.max(0.0) * 0.36).clamp(0.0, 100.0);
        Sample { h, water, heat, wet: wet.clamp(0.0, 100.0), weird, rough: l.mount * p.mount_amp.min(1.0), height, bed, void_lo, void_hi, void_water, force_biome }
    }
}

/// Picks the biome and the top blocks for a sample. `steep` = largest step to the four neighbours.
pub fn classify(g: &Generator, x: i32, z: i32, s: &Sample, steep: i32) -> Ground {
    let h = hash2(g.terrain.s[36], x, z);
    let biome = g.biomes.pick(s, x, z, h);
    let b = &g.biomes.list[biome as usize];
    let y = s.y();
    let ids = &g.ids;
    let (top, under);
    if s.water > y {
        let depth = s.water - y;
        let patch = noise2(g.terrain.s[37], x as f64 / 19.0, z as f64 / 19.0);
        top = match s.bed {
            Bed::River => if patch > 0.25 { ids.sand } else { ids.gravel },
            Bed::Fen => if patch > 0.1 { ids.mud } else { ids.peat },
            Bed::Lake => if depth <= 2 { b.shore } else if patch > 0.2 { ids.clay } else { ids.mud },
            _ => if depth <= 3 { b.shore } else if patch > 0.35 { ids.gravel } else if patch < -0.3 { ids.clay } else if depth > 14 { ids.silt } else { ids.sand },
        };
        under = top;
    } else if steep >= 3 || (steep == 2 && s.rough > 0.5 && h & 1 == 0) {
        top = b.stone; under = b.stone;
    } else if s.bed == Bed::Fen {
        top = if y <= g.sea_y() { ids.mud } else { b.surface }; under = if b.under == ids.loam { ids.peat } else { b.under };
    } else if s.water < 0 && s.bed != Bed::Lake && y <= g.sea_y() + 2 + (h >> 4 & 1) as i32 && y >= g.sea_y() - 1 && steep <= 1 && !s.has_void() {
        top = b.shore; under = b.shore;
    } else {
        top = b.surface; under = b.under;
    }
    // Bitter cold lays snow on any ground that is not a rock face: the snow line on a mountain, the plains of a frozen world.
    let top = if s.water <= y && steep <= 2 && s.heat + (h >> 20 & 7) as f32 * 0.4 < 11.0 && !ids.snow.is_air() && s.bed != Bed::Fen { ids.snow } else { top };
    Ground { y, water: if s.water > y { s.water } else { -1 }, biome, top, under, steep: steep.clamp(0, 255) as u8, heat: s.heat as u8, wet: s.wet as u8, rough: (s.rough * 100.0) as u8 }
}

/// `Generator::ground`: five samples (the position and its four neighbours).
pub fn ground(g: &Generator, x: i32, z: i32) -> Ground {
    let v = g.valley.as_ref();
    let s = g.terrain.sample(v, x, z);
    let y = s.y();
    let mut steep = 0;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { steep = steep.max((g.terrain.sample(v, x + dx, z + dz).y() - y).abs()); }
    classify(g, x, z, &s, steep)
}

/// Samples reach this far past the column edge: enough for slopes and for the undercut pass.
const M: usize = 6;
const N: usize = 32 + 2 * M;
thread_local! { static GRID: RefCell<Vec<Sample>> = const { RefCell::new(Vec::new()) }; }

/// Pass 1 of a column.
pub fn fill(g: &Generator, buf: &mut ColumnBuf) {
    GRID.with(|grid| {
        let mut grid = grid.borrow_mut();
        let (ox, oz) = buf.origin();
        let v = g.valley.as_ref();
        grid.clear();
        for j in 0..N { for i in 0..N { grid.push(g.terrain.sample(v, ox - M as i32 + i as i32, oz - M as i32 + j as i32)); } }
        let mut gy = [0i16; N * N];
        for (o, s) in gy.iter_mut().zip(grid.iter()) { *o = s.y() as i16; }
        let ids = &g.ids;
        let (stone_c, deep_c, root_c, water_c) = (Cell::new(ids.stone), Cell::new(ids.deepstone), Cell::new(ids.rootstone), Cell::new(ids.water));
        let salt = g.terrain.s[38];
        for lz in 0..32 { for lx in 0..32 {
            let c = (lz + M) * N + lx + M;
            let s = &grid[c];
            let y = gy[c] as i32;
            let steep = [gy[c - 1], gy[c + 1], gy[c - N], gy[c + N]].iter().map(|n| (*n as i32 - y).abs()).max().unwrap_or(0);
            let (x, z) = (ox + lx as i32, oz + lz as i32);
            let gr = classify(g, x, z, s, steep);
            let i = lx | lz << 5;
            buf.biomes[i] = gr.biome; buf.ground[i] = y as i16; buf.water[i] = gr.water as i16;
            let b = &g.biomes.list[gr.biome as usize];
            let h = hash2(salt, x, z);
            let rock = if b.stone.is_air() { stone_c } else { Cell::new(b.stone) };
            // Deepstone below y 48 and rootstone at the very bottom, both with a ragged edge.
            let deep_top = 44 + (h & 3) as i32 + (h >> 2 & 3) as i32;
            let root_top = 3 + (h >> 12 & 1) as i32;
            let soil = (3 + (h >> 5 & 1) as i32 - steep).max(0);
            let (top_c, under_c) = (Cell::new(gr.top), Cell::new(gr.under));
            let cells = &mut buf.cells;
            let mut yy = 0;
            while yy <= y {
                if yy == s.void_lo && s.has_void() {
                    // The floor of the gap, then the open gap itself.
                    if yy > 0 { cells[i | (yy as usize - 1) << 10] = if s.void_water >= yy { Cell::new(if h & 8 == 0 { ids.sand } else { ids.gravel }) } else if h & 24 == 0 { Cell::new(ids.gravel) } else { rock }; }
                    while yy < s.void_hi { if yy <= s.void_water { cells[i | (yy as usize) << 10] = water_c; } yy += 1; }
                    continue;
                }
                cells[i | (yy as usize) << 10] = if yy == y { top_c } else if yy >= y - soil { under_c } else if yy < root_top { root_c } else if yy < deep_top { deep_c } else { rock };
                yy += 1;
            }
            if gr.water > y {
                for wy in y + 1..=gr.water { cells[i | (wy as usize) << 10] = water_c; }
                // Cold water freezes over.
                if s.heat + (h >> 8 & 7) as f32 * 0.5 < 13.0 && !ids.ice.is_air() { cells[i | (gr.water as usize) << 10] = Cell::new(ids.ice); }
            }
            // Small plants.
            if y < WORLD_HEIGHT - 2 {
                let waterside = gr.water < 0 && [c - 1, c + 1, c - N, c + N].iter().any(|n| grid[*n].water > gy[*n] as i32 && (y - grid[*n].water).abs() <= 1);
                if let Some((plant, at, tall)) = g.biomes.plant(&gr, s, x, z, waterside) { for k in 0..tall { cells[i | ((at + k) as usize) << 10] = Cell::new(plant); } }
            }
        } }
        if g.terrain.p.overhang > 0.0 { undercut(g, buf, &grid, &gy); }
    });
}

/// Cliff faces are pushed inwards in bands, leaving ledges and overhangs. The top three blocks of every position are
/// never touched, so the ground height stays what `sample` says.
fn undercut(g: &Generator, buf: &mut ColumnBuf, grid: &[Sample], gy: &[i16; N * N]) {
    const R: usize = 5;
    // Lowest ground within R blocks, by a separable minimum.
    let mut row = [0i16; N * N]; let mut low = [0i16; N * N];
    for j in 0..N { for i in 0..N { let (a, b) = (i.saturating_sub(R), (i + R).min(N - 1)); row[j * N + i] = (a..=b).map(|k| gy[j * N + k]).min().unwrap_or(0); } }
    for j in M..N - M { for i in M..N - M { let (a, b) = (j - R.min(j), (j + R).min(N - 1)); low[j * N + i] = (a..=b).map(|k| row[k * N + i]).min().unwrap_or(0); } }
    let (ox, oz) = buf.origin();
    let amp = 5.5 * g.terrain.p.overhang.min(1.0);
    let (s_band, s_phase) = (g.terrain.s[39], g.terrain.s[33]);
    let (air, water_c) = (Cell::AIR, Cell::new(g.ids.water));
    for lz in 0..32 { for lx in 0..32 {
        let c = (lz + M) * N + lx + M;
        let (y, lo) = (gy[c] as i32, low[c] as i32);
        if y - lo < 7 || grid[c].has_void() { continue; }
        // Downhill direction from the heights two blocks away.
        let (gx, gz) = ((gy[c + 2] - gy[c - 2]) as f32, (gy[c + 2 * N] - gy[c - 2 * N]) as f32);
        let len = (gx * gx + gz * gz).sqrt();
        if len < 1.0 { continue; }
        let (ux, uz) = (-gx / len, -gz / len);
        let (x, z) = (ox + lx as i32, oz + lz as i32);
        let phase = 7.0 * noise2(s_phase, x as f64 / 23.0, z as f64 / 23.0);
        let strength = amp * smoothstep(6.0, 11.0, (y - lo) as f32);
        let i = lx | lz << 5;
        for yy in (lo + 1).max(2)..=y - 3 {
            let band = value1(s_band, (yy as f32 + phase) / 5.0);
            let mag = strength * ((band - 0.45) / 0.55).max(0.0);
            if mag < 1.0 { continue; }
            // Walk outwards from the cell. Positions still well above this height are the lip and are cut the same way;
            // the first one below it is open air, so the cut shows. A top only just above would leave a thin skin: stop.
            for k in 1..=mag.round() as i32 {
                let t = ((lz + M) as i32 + (uz * k as f32).round() as i32) as usize * N + ((lx + M) as i32 + (ux * k as f32).round() as i32) as usize;
                let ty = gy[t] as i32;
                if ty < yy { buf.cells[i | (yy as usize) << 10] = if grid[t].water >= yy { water_c } else { air }; break; }
                if ty - yy < 3 { break; }
            }
        }
    } }
}

/// First dry, fairly level ground near the origin.
pub fn spawn(g: &Generator) -> (BlockPos, f32) {
    let sea = g.sea_y();
    let mut best = (BlockPos::new(0, g.ground_y(0, 0) + 1, 0), i32::MAX);
    'search: for ring in 0..96i32 {
        let r = ring * 12;
        let steps = (ring * 6).max(1);
        for k in 0..steps {
            // Walk the square ring of half-width r.
            let t = k * 8 * r.max(1) / steps;
            let side = r.max(1) * 2;
            let (x, z) = match t / side { 0 => (-r + t % side, -r), 1 => (r, -r + t % side), 2 => (r - t % side, r), _ => (-r, r - t % side) };
            let gr = ground(g, x, z);
            if gr.water >= 0 { continue; }
            let score = gr.steep as i32 * 40 + (gr.y - sea - 6).abs() + ring;
            let here = BlockPos::new(x, gr.y + 1, z);
            if gr.steep <= 1 && gr.y > sea && gr.y < sea + 30 { best = (here, 0); break 'search; }
            if score < best.1 { best = (here, score); }
        }
    }
    (best.0, 0.0)
}
