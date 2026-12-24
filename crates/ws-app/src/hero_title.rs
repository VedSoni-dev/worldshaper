//! Things the hero builds out of real blocks: the WORLDSHAPER letters and the small structures that form in some shots.
//! Nothing here reaches the sim. The hero keeps the sections a build touches, writes the build into a copy (air cells
//! only, plus trees standing in the way) and hands the copy to the mesh director under the section's own version,
//! so the mesher, the sun and the shadow maps treat it like any other block. `remove` hands the originals back.
use crate::meshing::MeshDirector;
use glam::Vec3;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use ws_types::*;
use ws_voxel::{LightSection, Section};

pub const WORD: &str = "WORLDSHAPER";
pub const GLYPH_W: i32 = 6;
pub const GLYPH_H: i32 = 7;
pub const GAP: i32 = 1;
pub const DEPTH: i32 = 3;
/// Blocks from the first column of W to the last of R.
pub const WORD_LEN: i32 = WORD.len() as i32 * (GLYPH_W + GAP) - GAP;

/// 5 x 7 capitals, top row first, bit 4 = left column. Drawn two wide per stem (see `lit`).
const FONT: [(u8, [u8; 7]); 10] = [
    (b'W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001]),
    (b'O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    (b'R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    (b'L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    (b'D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    (b'S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    (b'H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    (b'A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    (b'P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    (b'E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
];

/// Is column `x` (0..GLYPH_W), row `y` (0 = bottom) of a letter filled? Every pixel of the 5 x 7 glyph is smeared one
/// column to the right, which gives two-block stems and one-block bars: a slab face that still reads from 150 m.
pub fn lit(ch: u8, x: i32, y: i32) -> bool {
    let Some(g) = FONT.iter().find(|g| g.0 == ch) else { return false };
    if !(0..GLYPH_H).contains(&y) || !(0..GLYPH_W).contains(&x) { return false; }
    let row = g.1[(GLYPH_H - 1 - y) as usize];
    let px = |c: i32| (0..5).contains(&c) && row & (1 << (4 - c)) != 0;
    px(x) || px(x - 1)
}

#[inline] fn hash01(a: u32, b: u32) -> f32 { (rng::hash2(a as u64, b as u64) >> 40) as f32 / (1u64 << 24) as f32 }

/// One block of a build and the second (from the build's start) at which it appears.
#[derive(Clone, Copy, Debug)]
pub struct Piece { pub at: BlockPos, pub t: f32, pub cell: Cell }

/// A site that glows while part of a build gathers (one per letter).
#[derive(Clone, Copy, Debug)]
pub struct Site { pub at: Vec3, pub size: f32, pub t0: f32, pub secs: f32 }

#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Sorted by `t`.
    pub pieces: Vec<Piece>,
    pub sites: Vec<Site>,
    /// Trees and plants are taken out of this box (inclusive) so nothing grows through the build.
    pub clear: Option<(BlockPos, BlockPos)>,
    pub centre: Vec3,
    /// Seconds until the last piece stands.
    pub secs: f32,
}

/// Where the word stands. `origin` is the bottom front block of the W's first column, `along` the reading direction and
/// `back` the direction away from the reader, both unit steps on x or z.
#[derive(Clone, Copy, Debug)]
pub struct Placement { pub origin: BlockPos, pub along: (i32, i32), pub back: (i32, i32) }
impl Placement {
    pub fn at(&self, i: i32, y: i32, d: i32) -> BlockPos { BlockPos::new(self.origin.x + self.along.0 * i + self.back.0 * d, self.origin.y + y, self.origin.z + self.along.1 * i + self.back.1 * d) }
    pub fn centre(&self) -> Vec3 { let a = self.at(0, 0, 0).center(); let b = self.at(WORD_LEN - 1, GLYPH_H - 1, DEPTH - 1).center(); (a + b) * 0.5 }
    /// Unit vector towards the reader.
    pub fn front(&self) -> Vec3 { Vec3::new(-self.back.0 as f32, 0.0, -self.back.1 as f32) }
    pub fn reading(&self) -> Vec3 { Vec3::new(self.along.0 as f32, 0.0, self.along.1 as f32) }
}

/// The letters, planted: every column of a letter is carried down to `ground(x, z)` (the top solid block) so that a
/// dip in the meadow never leaves a letter hanging. Letters rise one after another, each from its foot upwards, starting
/// at the last letter (where the opening shot stands) and running back to the first.
pub fn word(p: &Placement, block: Cell, foot: Cell, ground: &dyn Fn(i32, i32) -> i32) -> Plan {
    const LETTER_EVERY: f32 = 0.42;
    const ROW_EVERY: f32 = 0.12;
    let mut plan = Plan { centre: p.centre(), ..Default::default() };
    for (li, ch) in WORD.bytes().enumerate() {
        let i0 = li as i32 * (GLYPH_W + GAP);
        let t0 = (WORD.len() - 1 - li) as f32 * LETTER_EVERY;
        for x in 0..GLYPH_W { for d in 0..DEPTH {
            for y in 0..GLYPH_H {
                if !lit(ch, x, y) { continue; }
                let at = p.at(i0 + x, y, d);
                let jitter = hash01(at.x as u32 ^ (at.z as u32) << 11, at.y as u32 ^ 0x51) * 0.30;
                plan.pieces.push(Piece { at, t: t0 + y as f32 * ROW_EVERY + jitter, cell: block });
            }
            // A foot under every column that reaches the baseline.
            if lit(ch, x, 0) {
                let b = p.at(i0 + x, 0, d);
                let g = ground(b.x, b.z);
                for y in (g + 1)..b.y { if b.y - y <= 6 { plan.pieces.push(Piece { at: BlockPos::new(b.x, y, b.z), t: t0 + hash01(b.x as u32, y as u32 ^ (b.z as u32) << 9) * 0.2, cell: foot }); } }
            }
        } }
        let c = (p.at(i0, 0, 0).center() + p.at(i0 + GLYPH_W - 1, GLYPH_H - 1, DEPTH - 1).center()) * 0.5;
        plan.sites.push(Site { at: c, size: GLYPH_H as f32, t0: (t0 - 0.35).max(0.0), secs: GLYPH_H as f32 * ROW_EVERY + 0.55 });
    }
    plan.pieces.sort_by(|a, b| a.t.total_cmp(&b.t));
    plan.secs = plan.pieces.last().map_or(0.0, |x| x.t);
    // A forecourt as well: nothing tall between the word and whoever reads it.
    let (a, b) = (p.at(-4, -2, -30), p.at(WORD_LEN + 13, GLYPH_H + 14, DEPTH + 2));
    plan.clear = Some((BlockPos::new(a.x.min(b.x), a.y, a.z.min(b.z)), BlockPos::new(a.x.max(b.x), b.y, a.z.max(b.z))));
    plan
}

/// A round watchtower that rises ring by ring: the "something is being made" beat of a shot.
pub fn tower(base: BlockPos, wall: Cell, cap: Cell, lamp: Cell, floors: i32) -> Plan {
    let mut plan = Plan { centre: base.center() + Vec3::Y * floors as f32 * 0.5, ..Default::default() };
    const RING: [(i32, i32); 12] = [(-1, -2), (0, -2), (1, -2), (2, -1), (2, 0), (2, 1), (1, 2), (0, 2), (-1, 2), (-2, 1), (-2, 0), (-2, -1)];
    for y in 0..floors {
        for (k, (dx, dz)) in RING.iter().enumerate() {
            // Slit windows on alternate floors.
            if y % 4 == 2 && k % 3 == 1 { continue; }
            plan.pieces.push(Piece { at: base.offset(*dx, y, *dz), t: y as f32 * 0.22 + k as f32 * 0.018, cell: wall });
        }
    }
    let top = floors as f32 * 0.22;
    for dx in -3..=3i32 { for dz in -3..=3i32 {
        let r2 = dx * dx + dz * dz;
        if r2 <= 10 { plan.pieces.push(Piece { at: base.offset(dx, floors, dz), t: top + 0.1 + (r2 as f32).sqrt() * 0.05, cell: cap }); }
        if (5..=10).contains(&r2) && (dx + dz) % 2 == 0 { plan.pieces.push(Piece { at: base.offset(dx, floors + 1, dz), t: top + 0.5, cell: wall }); }
    } }
    plan.pieces.push(Piece { at: base.offset(0, floors + 1, 0), t: top + 0.8, cell: lamp });
    plan.sites.push(Site { at: base.center() + Vec3::Y * (floors as f32 * 0.5), size: floors as f32 * 0.8, t0: 0.0, secs: top + 0.6 });
    plan.pieces.sort_by(|a, b| a.t.total_cmp(&b.t));
    plan.secs = plan.pieces.last().map_or(0.0, |x| x.t);
    plan.clear = Some((base.offset(-4, 0, -4), base.offset(4, floors + 8, 4)));
    plan
}

struct Held { base: Arc<Section>, light: Arc<LightSection>, version: u32, /** pieces of this section already in the mesh data */ shown: usize, stale: bool, cleared: Option<(Arc<Section>, Arc<LightSection>)> }

/// A plan plus the sections it lives in.
pub struct Build {
    pub plan: Plan,
    held: FxHashMap<SectionPos, Held>,
    /// Indices into `plan.pieces` per section, in time order.
    by_sec: FxHashMap<SectionPos, Vec<u32>>,
    /// Every section the build or its clearing touches.
    zone: Vec<SectionPos>,
    /// Seconds since the build began; negative = not started (only the clearing is applied).
    pub t: f32,
    pub placed: usize,
    since_push: f32,
    natural: Vec<bool>,
    scratch: Vec<Cell>,
    /// Pieces that appeared this frame, for sparks: indices `fresh.0..fresh.1` of `plan.pieces`.
    pub fresh: (usize, usize),
}

impl Build {
    pub fn new(plan: Plan, reg: &Registry) -> Build {
        let mut by_sec: FxHashMap<SectionPos, Vec<u32>> = FxHashMap::default();
        for (i, p) in plan.pieces.iter().enumerate() { if p.at.in_height() { by_sec.entry(p.at.section()).or_default().push(i as u32); } }
        let mut zone: Vec<SectionPos> = by_sec.keys().copied().collect();
        if let Some((a, b)) = plan.clear {
            for sx in (a.x >> 5)..=(b.x >> 5) { for sy in (a.y.max(0) >> 5)..=(b.y.min(WORLD_HEIGHT - 1) >> 5) { for sz in (a.z >> 5)..=(b.z >> 5) {
                let s = SectionPos::new(sx, sy, sz); if !zone.contains(&s) { zone.push(s); }
            } } }
        }
        zone.sort();
        // What may be cleared out of the way: trees and soft plants, never anything built.
        let soft = ["leaf", "trunk", "plant", "sapling", "flower", "fungus"].map(Sym::new);
        let natural = reg.blocks.iter().map(|d| d.tags.iter().any(|t| soft.contains(t)) && !d.tags.contains(&Sym::new("built"))).collect();
        Build { plan, held: FxHashMap::default(), by_sec, zone, t: -1.0, placed: 0, since_push: 0.0, natural, scratch: vec![Cell::AIR; SECTION_VOLUME], fresh: (0, 0) }
    }
    pub fn wants(&self, pos: SectionPos) -> bool { self.zone.binary_search(&pos).is_ok() }
    pub fn zone(&self) -> &[SectionPos] { &self.zone }
    /// True when every section of the build is known, so it can appear whole.
    pub fn ready(&self) -> bool { self.zone.iter().all(|s| self.held.contains_key(s)) }
    pub fn standing(&self) -> bool { self.t >= self.plan.secs && self.placed >= self.plan.pieces.len() }

    /// A section of the zone as the world has it now.
    pub fn on_section(&mut self, pos: SectionPos, blocks: &Arc<Section>, light: &Arc<LightSection>, version: u32) {
        if !self.wants(pos) { return; }
        if let Some(h) = self.held.get_mut(&pos) {
            if version < h.version { return; }
            h.base = blocks.clone(); h.light = light.clone(); h.version = version; h.stale = true; h.cleared = None;
        } else {
            self.held.insert(pos, Held { base: blocks.clone(), light: light.clone(), version, shown: 0, stale: true, cleared: None });
        }
    }

    pub fn start(&mut self) { if self.t < 0.0 { self.t = 0.0; } }
    pub fn finish(&mut self) { self.t = self.plan.secs + 1.0; }
    pub fn restart(&mut self) { self.t = -1.0; self.placed = 0; for h in self.held.values_mut() { h.stale = true; } }

    /// The base section with the clearing applied (cached until the world changes it).
    fn cleared(h: &mut Held, pos: SectionPos, clear: Option<(BlockPos, BlockPos)>, natural: &[bool], scratch: &mut [Cell]) -> (Arc<Section>, Arc<LightSection>) {
        if let Some(c) = &h.cleared { return c.clone(); }
        let o = pos.origin();
        let mut out = (h.base.clone(), h.light.clone());
        if let Some((a, b)) = clear {
            let lo = (a.x.max(o.x), a.y.max(o.y), a.z.max(o.z));
            let hi = (b.x.min(o.x + 31), b.y.min(o.y + 31), b.z.min(o.z + 31));
            if lo.0 <= hi.0 && lo.1 <= hi.1 && lo.2 <= hi.2 && h.base.any(|c| natural.get(c.block().0 as usize).copied().unwrap_or(false)) {
                h.base.unpack(scratch);
                let (mut sec, mut lit, mut changed) = ((*h.base).clone(), (*h.light).clone(), false);
                for y in lo.1..=hi.1 { for z in lo.2..=hi.2 { for x in lo.0..=hi.0 {
                    let i = local_index((x - o.x) as usize, (y - o.y) as usize, (z - o.z) as usize);
                    let c = scratch[i];
                    if !c.is_air() && natural.get(c.block().0 as usize).copied().unwrap_or(false) { sec.set(i, Cell::AIR); lit.set_raw(i, 0xF0); changed = true; }
                } } }
                if changed { out = (Arc::new(sec), Arc::new(lit)); }
            }
        }
        h.cleared = Some(out.clone());
        out
    }

    /// Advance and push changed sections to the mesh director. Returns true when anything was pushed.
    pub fn update(&mut self, dt: f32, meshes: &mut MeshDirector, now_ns: u64) -> bool {
        if self.t >= 0.0 { self.t += dt; }
        self.since_push += dt;
        let n = if self.t < 0.0 { 0 } else { self.plan.pieces.partition_point(|p| p.t <= self.t) };
        self.fresh = (self.placed.min(n), n);
        let grew = n != self.placed;
        let any_stale = self.held.values().any(|h| h.stale);
        // Remeshing a section costs a worker a millisecond or two: pace the pushes.
        if !(any_stale || grew && (self.since_push >= 0.07 || n == self.plan.pieces.len())) { self.fresh = (n, n); return false; }
        self.since_push = 0.0;
        self.placed = n;
        let mut pushed = false;
        for zi in 0..self.zone.len() {
            let pos = self.zone[zi];
            let Some(h) = self.held.get_mut(&pos) else { continue };
            let list = self.by_sec.get(&pos).map(|v| v.as_slice()).unwrap_or(&[]);
            let want = list.partition_point(|i| (*i as usize) < n);
            if !h.stale && want == h.shown { continue; }
            let (base, light) = Self::cleared(h, pos, self.plan.clear, &self.natural, &mut self.scratch);
            let blocks = if want == 0 { base } else {
                let mut sec = (*base).clone();
                for &i in &list[..want] { let p = &self.plan.pieces[i as usize]; let li = p.at.local(); if sec.get(li).is_air() { sec.set(li, p.cell); } }
                Arc::new(sec)
            };
            h.shown = want; h.stale = false;
            meshes.on_section(pos, blocks, light, h.version, true, now_ns);
            pushed = true;
        }
        pushed
    }

    /// Hand every section back as the world has it.
    pub fn remove(&mut self, meshes: &mut MeshDirector, now_ns: u64) {
        for (pos, h) in self.held.iter_mut() {
            if h.shown > 0 || h.cleared.as_ref().is_some_and(|c| !Arc::ptr_eq(&c.0, &h.base)) { meshes.on_section(*pos, h.base.clone(), h.light.clone(), h.version, true, now_ns); }
            h.shown = 0; h.stale = true;
        }
        self.t = -1.0; self.placed = 0; self.fresh = (0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_letter_of_the_word_has_a_glyph_and_stands_on_its_baseline() {
        for ch in WORD.bytes() {
            assert!(FONT.iter().any(|g| g.0 == ch), "no glyph for {}", ch as char);
            assert!((0..GLYPH_W).any(|x| lit(ch, x, 0)), "{} has nothing on the baseline", ch as char);
            assert!((0..GLYPH_W).any(|x| lit(ch, x, GLYPH_H - 1)), "{} has no top row", ch as char);
            assert!(!lit(ch, GLYPH_W, 0) && !lit(ch, -1, 0) && !lit(ch, 0, GLYPH_H));
        }
    }
    #[test]
    fn the_word_is_planted_and_rises_from_its_last_letter() {
        let p = Placement { origin: BlockPos::new(10, 100, -20), along: (1, 0), back: (0, -1) };
        let plan = word(&p, Cell(5), Cell(6), &|x, _| 96 + (x & 1));
        assert!(plan.pieces.len() > 300 && plan.sites.len() == WORD.len());
        assert!(plan.pieces.windows(2).all(|w| w[0].t <= w[1].t));
        // Feet reach the ground under every baseline column, and nothing is below the ground.
        let lowest = plan.pieces.iter().map(|x| x.at.y).min().unwrap();
        assert!((97..=98).contains(&lowest), "lowest piece at {lowest}");
        // The first piece belongs to the R at the end, the last to the W.
        assert!(plan.pieces[0].at.x >= 10 + WORD_LEN - GLYPH_W && plan.pieces.last().unwrap().at.x < 10 + GLYPH_W);
        assert!((p.centre() - Vec3::new(10.0 + WORD_LEN as f32 * 0.5, 103.5, -20.0)).length() < 1.0);
        assert!(plan.secs > 3.0 && plan.secs < 7.0, "assembly takes {}", plan.secs);
    }
    #[test]
    fn a_build_only_fills_air_and_gives_the_world_back() {
        let reg = Registry::default();
        let p = Placement { origin: BlockPos::new(2, 4, 2), along: (1, 0), back: (0, 1) };
        let mut b = Build::new(word(&p, Cell(5), Cell(6), &|_, _| 3), &reg);
        assert!(!b.ready());
        let mut meshes = MeshDirector::new();
        let mut cells = vec![Cell::AIR; SECTION_VOLUME];
        cells[BlockPos::new(2, 4, 2).local()] = Cell(9);
        let light = Arc::new(LightSection::uniform(0xF0));
        for s in b.zone().to_vec() { let sec = Arc::new(if s == SectionPos::new(0, 0, 0) { Section::from_cells(&cells) } else { Section::default() }); meshes.on_section(s, sec.clone(), light.clone(), 3, false, 0); b.on_section(s, &sec, &light, 3); }
        assert!(b.ready());
        b.start(); b.finish();
        assert!(b.update(0.1, &mut meshes, 1));
        assert!(b.standing());
        assert_eq!(meshes.cell(BlockPos::new(2, 4, 2)), Some(Cell(9)), "an existing block is never overwritten");
        assert_eq!(meshes.cell(BlockPos::new(2, 5, 2)), Some(Cell(5)));
        b.remove(&mut meshes, 2);
        assert_eq!(meshes.cell(BlockPos::new(2, 5, 2)), Some(Cell::AIR));
        assert_eq!(meshes.cell(BlockPos::new(2, 4, 2)), Some(Cell(9)));
    }
}
