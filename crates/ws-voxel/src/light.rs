//! Light: one byte per voxel, sky in the high nibble, block light in the low nibble. Deterministic; runs in the sim.
//!
//! Rules (the same for the whole-column pass and the incremental engine, so both reach the same result):
//! * every block has an attenuation `att` 0..=15 (15 = opaque, nothing enters) and an emission 0..=15, see `LightTable`;
//! * light entering a cell from a neighbour with level `v` is `v - max(1, att)`;
//! * sky light of 15 going straight down into a cell with `att == 0` stays 15; above y = 255 everything is sky 15;
//! * a cell holds at least its own emission (opaque emitters too, so they light their neighbours);
//! * columns that are not loaded are walls: never read, never written.
//!
//! How the sim uses it: `Column::light_alone` when a column is made, `LightEngine::column_added` when it joins the
//! world, `LightEngine::edit` for every block change, and one `LightEngine::run` per tick with an operation budget.
//! Whatever does not fit in the budget stays queued for the next tick. Details: docs/build/voxel-light.md.
use crate::Section;
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};
use ws_types::*;

const VOL: usize = SECTION_VOLUME;
const COL: usize = VOL * COLUMN_SECTIONS as usize;
/// Light channels.
pub const SKY: u8 = 0;
pub const BLOCK: u8 = 1;

#[derive(Clone, Debug)]
enum Store { Uniform(u8), Full(Box<[u8; VOL]>) }
#[derive(Clone, Debug)]
pub struct LightSection { d: Store }
impl Default for LightSection { fn default() -> Self { LightSection::uniform(0) } }
impl LightSection {
    pub fn uniform(v: u8) -> Self { LightSection { d: Store::Uniform(v) } }
    /// From 32768 raw bytes in `local_index` order; collapses to uniform when they are all equal.
    pub fn from_raw(b: &[u8; VOL]) -> Self {
        if b.iter().all(|&v| v == b[0]) { LightSection::uniform(b[0]) } else { LightSection { d: Store::Full(Box::new(*b)) } }
    }
    #[inline] pub fn sky(&self, i: usize) -> u8 { self.raw(i) >> 4 }
    #[inline] pub fn block(&self, i: usize) -> u8 { self.raw(i) & 15 }
    #[inline] pub fn raw(&self, i: usize) -> u8 { match &self.d { Store::Uniform(v) => *v, Store::Full(b) => b[i & (VOL - 1)] } }
    pub fn set_raw(&mut self, i: usize, v: u8) {
        match &mut self.d {
            Store::Full(b) => b[i & (VOL - 1)] = v,
            Store::Uniform(u) => if *u != v {
                let mut b: Box<[u8; VOL]> = match vec![*u; VOL].into_boxed_slice().try_into() { Ok(b) => b, Err(_) => unreachable!() };
                b[i & (VOL - 1)] = v;
                self.d = Store::Full(b);
            },
        }
    }
    pub fn is_uniform(&self) -> Option<u8> { if let Store::Uniform(v) = self.d { Some(v) } else { None } }
    /// All 32768 bytes, unless uniform.
    pub fn bytes(&self) -> Option<&[u8; VOL]> { if let Store::Full(b) = &self.d { Some(b) } else { None } }
    pub fn unpack(&self, out: &mut [u8]) { match &self.d { Store::Uniform(v) => out.fill(*v), Store::Full(b) => { let n = out.len().min(VOL); out[..n].copy_from_slice(&b[..n]); } } }
    /// Drop the array if every byte is equal. True if it did.
    pub fn compact(&mut self) -> bool {
        if let Store::Full(b) = &self.d { if b.iter().all(|&v| v == b[0]) { self.d = Store::Uniform(b[0]); return true; } }
        false
    }
    pub fn heap_bytes(&self) -> usize { if self.is_uniform().is_some() { 0 } else { VOL } }
}

/// What a creature or a rule sees: block light, or sky light dimmed by `sky_loss` (0 at noon, up to 15 at night).
#[inline] pub fn effective_light(raw: u8, sky_loss: u8) -> u8 { (raw & 15).max((raw >> 4).saturating_sub(sky_loss)) }

/// Per block id: emission in the high nibble, attenuation in the low nibble. Rebuild it whenever the registry's
/// effective properties change (then relight: see `LightEngine::clear`).
#[derive(Clone, Debug, Default)]
pub struct LightTable { v: Vec<u8> }
impl LightTable {
    /// `Opaque` 90 and up blocks light completely (the same threshold that culls faces); below that
    /// attenuation is `15 * Opaque / 100`. Emission is `15 * Glow / 100`. Both rounded to nearest.
    pub fn new(reg: &Registry) -> Self {
        let n = reg.blocks.len().max(reg.eff_blocks.len());
        LightTable { v: (0..n).map(|i| { let p = reg.bprops(BlockId(i as u16)); Self::entry(p.get(Prop::Opaque), p.get(Prop::Glow)) }).collect() }
    }
    pub fn entry(opaque: u8, glow: u8) -> u8 {
        let att = if opaque >= 90 { 15 } else { ((opaque as u32 * 15 + 50) / 100).min(14) as u8 };
        (((glow.min(100) as u32 * 15 + 50) / 100) as u8) << 4 | att
    }
    /// Table from explicit `(attenuation, emission)` pairs indexed by block id.
    pub fn from_pairs(p: &[(u8, u8)]) -> Self { LightTable { v: p.iter().map(|&(a, e)| e.min(15) << 4 | a.min(15)) .collect() } }
    /// Unknown ids behave like air.
    #[inline] pub fn get(&self, b: BlockId) -> u8 { self.v.get(b.0 as usize).copied().unwrap_or(0) }
    #[inline] pub fn att(&self, b: BlockId) -> u8 { self.get(b) & 15 }
    #[inline] pub fn emit(&self, b: BlockId) -> u8 { self.get(b) >> 4 }
}

/// Level a cell holds with no help from its neighbours.
#[inline] fn base_of(ae: u8, ch: u8, y: i32) -> u8 {
    if ch == BLOCK { ae >> 4 } else if y == WORLD_HEIGHT - 1 && ae & 15 != 15 { 15 - (ae & 15) } else { 0 }
}
#[inline] fn chan(raw: u8, ch: u8) -> u8 { if ch == SKY { raw >> 4 } else { raw & 15 } }
#[inline] fn with_chan(raw: u8, ch: u8, v: u8) -> u8 { if ch == SKY { (raw & 15) | v << 4 } else { (raw & 0xF0) | v } }

// ---------------------------------------------------------------------------------------------------------------
// Whole column, from nothing.

/// Reusable buffers for `light_column`, about 0.8 MB.
#[derive(Default)]
pub struct LightScratch { ae: Vec<u8>, sky: Vec<u8>, blk: Vec<u8>, q: [Vec<u32>; 16] }

fn flood(light: &mut [u8], ae: &[u8], q: &mut [Vec<u32>; 16], sky: bool) {
    for lv in (2..16u8).rev() {
        while let Some(n) = q[lv as usize].pop() {
            let i = n as usize;
            if light[i] != lv { continue; }
            let (x, z, y) = (i & 31, (i >> 5) & 31, i >> 10);
            let mut step = |ok: bool, m: usize, down: bool| {
                if !ok { return; }
                let a = ae[m] & 15;
                if a == 15 { return; }
                let nv = if down && sky && lv == 15 && a == 0 { 15 } else { lv.saturating_sub(a.max(1)) };
                if nv > light[m] { light[m] = nv; if nv > 1 { q[nv as usize].push(m as u32); } }
            };
            step(x < 31, i.wrapping_add(1), false); step(x > 0, i.wrapping_sub(1), false);
            step(z < 31, i.wrapping_add(32), false); step(z > 0, i.wrapping_sub(32), false);
            step(y < 255, i.wrapping_add(1024), false); step(y > 0, i.wrapping_sub(1024), true);
        }
    }
    q[0].clear(); q[1].clear();
}

/// Light of one column from its own blocks, as if nothing existed beside it. Pure.
pub fn light_column(sections: &[Arc<Section>; 8], t: &LightTable, s: &mut LightScratch) -> [Arc<LightSection>; 8] {
    s.ae.resize(COL, 0);
    s.sky.clear(); s.sky.resize(COL, 0);
    s.blk.clear(); s.blk.resize(COL, 0);
    for q in &mut s.q { q.clear(); }
    let (mut emits, mut clear) = ([false; 8], [false; 8]);
    for (sy, sec) in sections.iter().enumerate() {
        sec.map_into(&mut s.ae[sy * VOL..(sy + 1) * VOL], |c| t.get(c.block()));
        emits[sy] = sec.any(|c| t.emit(c.block()) != 0);
        clear[sy] = sec.is_uniform().is_some_and(|c| t.att(c.block()) == 0);
    }
    // Sky: straight down every open column.
    let (mut open, mut h, mut n_open) = ([1u8; 1024], [256u16; 1024], 1024u32);
    let mut y = 255i32;
    while y >= 0 && n_open > 0 {
        let base = (y as usize) << 10;
        if n_open == 1024 && y & 31 == 31 && clear[(y >> 5) as usize] {
            s.sky[base - 31 * 1024..base + 1024].fill(15);
            y -= 32; continue;
        }
        let (row, out) = (&s.ae[base..base + 1024], &mut s.sky[base..base + 1024]);
        n_open = 0;
        for i in 0..1024 {
            let was = open[i];
            let o = was & (row[i] & 15 == 0) as u8;
            out[i] = o * 15;
            if was != o { h[i] = y as u16 + 1; }
            open[i] = o; n_open += o as u32;
        }
        y -= 1;
    }
    for i in 0..1024 { if open[i] == 1 { h[i] = 0; } }
    // Seeds: the lowest lit cell of each column, and lit cells that stand beside a taller neighbour column.
    for i in 0..1024usize {
        let (x, z, hh) = (i & 31, i >> 5, h[i]);
        if hh == 256 {
            let a = s.ae[255 << 10 | i] & 15;
            if a < 15 { let v = 15 - a; s.sky[255 << 10 | i] = v; if v > 1 { s.q[v as usize].push((255 << 10 | i) as u32); } }
            continue;
        }
        let mut hi = hh + 1;
        if x > 0 { hi = hi.max(h[i - 1]); }
        if x < 31 { hi = hi.max(h[i + 1]); }
        if z > 0 { hi = hi.max(h[i - 32]); }
        if z < 31 { hi = hi.max(h[i + 32]); }
        for y in hh..hi.min(256) { s.q[15].push(((y as usize) << 10 | i) as u32); }
    }
    flood(&mut s.sky, &s.ae, &mut s.q, true);
    // Block light.
    for sy in 0..8 {
        if !emits[sy] { continue; }
        for i in sy * VOL..(sy + 1) * VOL {
            let e = s.ae[i] >> 4;
            if e > 0 { s.blk[i] = e; if e > 1 { s.q[e as usize].push(i as u32); } }
        }
    }
    flood(&mut s.blk, &s.ae, &mut s.q, false);
    std::array::from_fn(|sy| {
        let (sk, bl) = (&s.sky[sy * VOL..(sy + 1) * VOL], &s.blk[sy * VOL..(sy + 1) * VOL]);
        if sk.iter().all(|&v| v == sk[0]) && bl.iter().all(|&v| v == bl[0]) { return Arc::new(LightSection::uniform(sk[0] << 4 | bl[0])); }
        let mut b: Box<[u8; VOL]> = match vec![0u8; VOL].into_boxed_slice().try_into() { Ok(b) => b, Err(_) => unreachable!() };
        for (o, (a, c)) in b.iter_mut().zip(sk.iter().zip(bl)) { *o = a << 4 | c; }
        Arc::new(LightSection { d: Store::Full(b) })
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Incremental engine.

/// How the engine reaches the world's sections. `p.y` is always 0..8.
pub trait LightWorld {
    /// `None` when the column is not loaded.
    fn blocks(&self, p: SectionPos) -> Option<&Arc<Section>>;
    fn light(&self, p: SectionPos) -> Option<&Arc<LightSection>>;
    /// The light of a loaded section changed; store it and remesh. Called at most once per section per `run`
    /// (rarely twice). `remesh` has bit `(dx+1) + (dz+1)*3 + (dy+1)*9` set for every section whose mesh may have
    /// changed (bit 13 is the section itself, the rest are neighbours that bake its border cells).
    fn set_light(&mut self, p: SectionPos, light: Arc<LightSection>, remesh: u32);
}
/// A plain map of columns is a world (used by tools and tests; ignores remesh hints).
impl LightWorld for BTreeMap<ColumnPos, crate::Column> {
    fn blocks(&self, p: SectionPos) -> Option<&Arc<Section>> { self.get(&p.column())?.sections.get(p.y as usize) }
    fn light(&self, p: SectionPos) -> Option<&Arc<LightSection>> { self.get(&p.column())?.light.get(p.y as usize) }
    fn set_light(&mut self, p: SectionPos, light: Arc<LightSection>, _remesh: u32) {
        if let Some(l) = self.get_mut(&p.column()).and_then(|c| c.light.get_mut(p.y as usize)) { *l = light; }
    }
}

const EMPTY: u8 = 0; const MISSING: u8 = 1; const OK: u8 = 2;
const SLOTS: usize = 128;
#[derive(Default)]
struct Slot { pos: SectionPos, state: u8, dirty: bool, edge: [u8; 3], blocks: Option<Arc<Section>>, light: Option<Arc<LightSection>> }
/// Sections open during one `run`. Direct mapped so that the six neighbours of a section never share its slot.
struct Cache { slots: Vec<Slot> }
impl Cache {
    #[inline] fn find<W: LightWorld>(&mut self, w: &mut W, sp: SectionPos) -> Option<usize> {
        let h = ((sp.x & 3) | (sp.z & 3) << 2 | (sp.y & 7) << 4) as usize;
        let s = &self.slots[h];
        if s.state != EMPTY && s.pos == sp { return if s.state == OK { Some(h) } else { None }; }
        self.load(w, h, sp)
    }
    #[cold] fn load<W: LightWorld>(&mut self, w: &mut W, h: usize, sp: SectionPos) -> Option<usize> {
        self.flush(w, h);
        let s = &mut self.slots[h];
        s.pos = sp; s.state = MISSING;
        if let (Some(b), Some(l)) = (w.blocks(sp), w.light(sp)) { s.blocks = Some(b.clone()); s.light = Some(l.clone()); s.state = OK; }
        if s.state == OK { Some(h) } else { None }
    }
    fn flush<W: LightWorld>(&mut self, w: &mut W, h: usize) {
        let s = &mut self.slots[h];
        s.blocks = None; s.state = EMPTY;
        let Some(mut l) = s.light.take() else { return };
        if !std::mem::take(&mut s.dirty) { return; }
        Arc::make_mut(&mut l).compact();
        let mut mask = 0u32;
        for dy in 0..3 { for dz in 0..3 { for dx in 0..3 {
            if s.edge[0] >> dx & 1 != 0 && s.edge[1] >> dy & 1 != 0 && s.edge[2] >> dz & 1 != 0 { mask |= 1 << (dx + dz * 3 + dy * 9); }
        } } }
        s.edge = [0; 3];
        w.set_light(s.pos, l, mask);
    }
    #[inline] fn cell(&self, si: usize, li: usize) -> Cell { match &self.slots[si].blocks { Some(b) => b.get(li), None => Cell::AIR } }
    #[inline] fn raw(&self, si: usize, li: usize) -> u8 { match &self.slots[si].light { Some(l) => l.raw(li), None => 0 } }
    #[inline] fn put(&mut self, si: usize, li: usize, v: u8) {
        let s = &mut self.slots[si];
        let Some(l) = &mut s.light else { return };
        Arc::make_mut(l).set_raw(li, v);
        s.dirty = true;
        let e = |c: usize| 2 | (c == 0) as u8 | ((c == 31) as u8) << 2;
        s.edge[0] |= e(li & 31); s.edge[1] |= e(li >> 10); s.edge[2] |= e((li >> 5) & 31);
    }
}

const DIRS: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
const DOWN: usize = 3;
const BIAS: i32 = 1 << 21;
#[inline] fn pack(x: i32, y: i32, z: i32, ch: u8, lv: u8) -> u64 {
    (x + BIAS) as u64 | ((z + BIAS) as u64) << 22 | (y as u64) << 44 | (lv as u64) << 52 | (ch as u64) << 56
}
#[inline] fn unpack(n: u64) -> (i32, i32, i32, u8, u8) {
    ((n & 0x3F_FFFF) as i32 - BIAS, (n >> 44 & 0xFF) as i32, (n >> 22 & 0x3F_FFFF) as i32 - BIAS, (n >> 56 & 1) as u8, (n >> 52 & 15) as u8)
}
#[inline] fn in_world(x: i32, z: i32) -> bool { x.abs() < BIAS - 64 && z.abs() < BIAS - 64 }

/// Sky and block light kept up to date as the world changes. One per world, owned by the sim.
/// Everything it does is a function of the calls made to it, in order: no clocks, no hash order.
pub struct LightEngine {
    cache: Cache,
    /// Cells whose light was taken away and whose dependants must be found: (position, channel, old level).
    rem: Vec<u64>,
    /// Lit cells that may brighten their neighbours, by level. Entries whose cell no longer has that level are stale.
    add: [Vec<u64>; 16],
    add_len: usize,
    edits: Vec<(BlockPos, Cell)>,
    /// Borders waiting to be compared: (x, z, axis) is the face between column (x, z) and its +x (0) or +z (1) neighbour.
    stitch: BTreeSet<(i32, i32, u8)>,
    stitch_at: Option<((i32, i32, u8), u8)>,
    /// Operations done since creation.
    pub total_ops: u64,
}
impl Default for LightEngine { fn default() -> Self { Self::new() } }

impl LightEngine {
    pub fn new() -> Self {
        LightEngine { cache: Cache { slots: (0..SLOTS).map(|_| Slot::default()).collect() }, rem: Vec::new(), add: Default::default(), add_len: 0, edits: Vec::new(), stitch: BTreeSet::new(), stitch_at: None, total_ops: 0 }
    }

    /// A column with its own light (`Column::light_alone`) has been put into the world. Queues its four borders;
    /// borders with a neighbour that is not loaded are dropped when reached and queued again when that neighbour arrives.
    pub fn column_added(&mut self, c: ColumnPos) {
        if !in_world(c.x << 5, c.z << 5) { return; }
        for j in [(c.x, c.z, 0), (c.x, c.z, 1), (c.x - 1, c.z, 0), (c.x, c.z - 1, 1)] { self.stitch.insert(j); }
    }

    /// The cell at `p` changed from `old` to `new`; the world already holds `new`. Cheap; the work happens in `run`.
    /// Changes of level or flags alone are ignored, so it is fine to call this for every write.
    #[inline] pub fn edit(&mut self, p: BlockPos, old: Cell, new: Cell) {
        if old.block() != new.block() && p.in_height() && in_world(p.x, p.z) { self.edits.push((p, old)); }
    }

    /// Forget all queued work. Use before relighting everything: after the light table changed, call
    /// `light_alone` on every column, `clear`, then `column_added` for each.
    pub fn clear(&mut self) {
        self.rem.clear(); for q in &mut self.add { q.clear(); } self.add_len = 0; self.edits.clear(); self.stitch.clear(); self.stitch_at = None;
    }

    /// Rough amount of queued work, 0 when light is settled.
    pub fn pending(&self) -> usize { self.rem.len() + self.add_len + self.edits.len() + self.stitch.len() * 8 }
    pub fn is_idle(&self) -> bool { self.pending() == 0 }

    #[inline] fn push_add(&mut self, x: i32, y: i32, z: i32, ch: u8, lv: u8) {
        if lv > 1 { self.add[lv as usize].push(pack(x, y, z, ch, lv)); self.add_len += 1; }
    }

    /// Do up to `budget` operations (one per queued cell visited; the sim passes `limits::LIGHT_NODES_PER_TICK`).
    /// Returns the number done. All edits queued since the last call are taken in, whatever the budget.
    pub fn run<W: LightWorld>(&mut self, w: &mut W, t: &LightTable, budget: usize) -> usize {
        let mut ops = 0usize;
        let mut edits = std::mem::take(&mut self.edits);
        for (p, old) in edits.drain(..) { self.apply_edit(w, t, p, old); ops += 1; }
        self.edits = edits;
        while ops < budget { let Some(n) = self.rem.pop() else { break }; self.do_rem(w, t, n); ops += 1; }
        // Light is only spread once nothing is waiting to be taken away, or stale light would flow back.
        if self.rem.is_empty() {
            while ops < budget { let Some(&job) = self.stitch.first() else { break }; ops += self.do_stitch(w, job, budget - ops); }
            let mut lv = 15;
            while ops < budget && self.add_len > 0 {
                let Some(n) = self.add[lv].pop() else { lv -= 1; if lv < 2 { break; } continue };
                self.add_len -= 1;
                self.do_add(w, t, n); ops += 1;
                // A level-15 sky cell pushes its own level; everything else pushes lower ones.
            }
        }
        for h in 0..SLOTS { if self.cache.slots[h].state != EMPTY { self.cache.flush(w, h); } }
        self.total_ops += ops as u64;
        ops
    }

    #[inline] fn locate<W: LightWorld>(&mut self, w: &mut W, x: i32, y: i32, z: i32) -> Option<(usize, usize)> {
        if !(0..WORLD_HEIGHT).contains(&y) { return None; }
        let si = self.cache.find(w, SectionPos::new(x >> 5, y >> 5, z >> 5))?;
        Some((si, local_index((x & 31) as usize, (y & 31) as usize, (z & 31) as usize)))
    }
    /// Neighbour lookup that stays in the current slot when the neighbour is in the same section.
    #[inline] fn near<W: LightWorld>(&mut self, w: &mut W, si: usize, from: (i32, i32, i32), q: (i32, i32, i32)) -> Option<(usize, usize)> {
        if !(0..WORLD_HEIGHT).contains(&q.1) { return None; }
        if (from.0 ^ q.0) >> 5 == 0 && (from.1 ^ q.1) >> 5 == 0 && (from.2 ^ q.2) >> 5 == 0 {
            Some((si, local_index((q.0 & 31) as usize, (q.1 & 31) as usize, (q.2 & 31) as usize)))
        } else { self.locate(w, q.0, q.1, q.2) }
    }

    fn do_add<W: LightWorld>(&mut self, w: &mut W, t: &LightTable, n: u64) {
        let (x, y, z, ch, lv) = unpack(n);
        let Some((si, li)) = self.locate(w, x, y, z) else { return };
        if chan(self.cache.raw(si, li), ch) != lv { return; }
        for (d, &(dx, dy, dz)) in DIRS.iter().enumerate() {
            let q = (x + dx, y + dy, z + dz);
            let Some((sj, lj)) = self.near(w, si, (x, y, z), q) else { continue };
            let att = t.get(self.cache.cell(sj, lj).block()) & 15;
            if att == 15 { continue; }
            let nv = if ch == SKY && d == DOWN && lv == 15 && att == 0 { 15 } else { lv.saturating_sub(att.max(1)) };
            let raw = self.cache.raw(sj, lj);
            if nv > chan(raw, ch) { self.cache.put(sj, lj, with_chan(raw, ch, nv)); self.push_add(q.0, q.1, q.2, ch, nv); }
        }
    }

    fn do_rem<W: LightWorld>(&mut self, w: &mut W, t: &LightTable, n: u64) {
        let (x, y, z, ch, old) = unpack(n);
        let Some((si, _)) = self.locate(w, x, y, z) else { return };
        for (d, &(dx, dy, dz)) in DIRS.iter().enumerate() {
            let q = (x + dx, y + dy, z + dz);
            let Some((sj, lj)) = self.near(w, si, (x, y, z), q) else { continue };
            let raw = self.cache.raw(sj, lj);
            let v = chan(raw, ch);
            if v == 0 { continue; }
            let base = base_of(t.get(self.cache.cell(sj, lj).block()), ch, q.1);
            if v > base && (v < old || (ch == SKY && d == DOWN && old == 15)) {
                // It may have been lit through the removed cell: take it back to what it holds by itself.
                self.cache.put(sj, lj, with_chan(raw, ch, base));
                self.rem.push(pack(q.0, q.1, q.2, ch, v));
                self.push_add(q.0, q.1, q.2, ch, base);
            } else {
                // Lit some other way: it may fill the hole.
                self.push_add(q.0, q.1, q.2, ch, v);
            }
        }
    }

    fn apply_edit<W: LightWorld>(&mut self, w: &mut W, t: &LightTable, p: BlockPos, old: Cell) {
        let Some((si, li)) = self.locate(w, p.x, p.y, p.z) else { return };
        let (ao, an) = (t.get(old.block()), t.get(self.cache.cell(si, li).block()));
        if ao == an { return; }
        for ch in [SKY, BLOCK] {
            let (co, cn) = (ao & 15, an & 15);
            let (bo, bn) = (base_of(ao, ch, p.y), base_of(an, ch, p.y));
            if co == cn && bo == bn { continue; }
            let raw = self.cache.raw(si, li);
            let lv = chan(raw, ch);
            // Light can only have grown if the cell lets at least as much through and holds at least as much.
            let grew = bn >= bo && if ch == SKY { cn <= co } else { cn.max(1) <= co.max(1) };
            if lv > bn && !grew {
                self.cache.put(si, li, with_chan(raw, ch, bn));
                self.rem.push(pack(p.x, p.y, p.z, ch, lv));
                self.push_add(p.x, p.y, p.z, ch, bn);
            } else if bn > lv {
                self.cache.put(si, li, with_chan(raw, ch, bn));
                self.push_add(p.x, p.y, p.z, ch, bn);
            }
            if cn == 15 { continue; }
            for &(dx, dy, dz) in &DIRS {
                let q = (p.x + dx, p.y + dy, p.z + dz);
                if let Some((sj, lj)) = self.near(w, si, (p.x, p.y, p.z), q) { let v = chan(self.cache.raw(sj, lj), ch); self.push_add(q.0, q.1, q.2, ch, v); }
            }
        }
    }

    /// Compare the two sides of a column border and queue the brighter cells. Returns operations used.
    fn do_stitch<W: LightWorld>(&mut self, w: &mut W, job: (i32, i32, u8), budget: usize) -> usize {
        let (a, b) = (ColumnPos::new(job.0, job.1), if job.2 == 0 { ColumnPos::new(job.0 + 1, job.1) } else { ColumnPos::new(job.0, job.1 + 1) });
        let mut sy = match self.stitch_at { Some((j, at)) if j == job => at, _ => 0 };
        let mut ops = 0;
        while sy < 8 {
            if ops >= budget { self.stitch_at = Some((job, sy)); return ops; }
            let (Some(la), Some(lb)) = (w.light(a.section(sy as i32)), w.light(b.section(sy as i32))) else { break };
            sy += 1; ops += 1;
            if let (Some(ua), Some(ub)) = (la.is_uniform(), lb.is_uniform()) { if ua == ub { continue; } }
            ops += 31;
            let (ox, oz, y0) = (a.x << 5, a.z << 5, (sy as i32 - 1) << 5);
            for y in 0..32usize { for u in 0..32usize {
                let (ia, ib, pa, pb) = if job.2 == 0 {
                    (local_index(31, y, u), local_index(0, y, u), (ox + 31, oz + u as i32), (ox + 32, oz + u as i32))
                } else {
                    (local_index(u, y, 31), local_index(u, y, 0), (ox + u as i32, oz + 31), (ox + u as i32, oz + 32))
                };
                let (ra, rb) = (la.raw(ia), lb.raw(ib));
                if ra == rb { continue; }
                for ch in [SKY, BLOCK] {
                    let (va, vb) = (chan(ra, ch), chan(rb, ch));
                    if va > vb + 1 { if va > 1 { self.add[va as usize].push(pack(pa.0, y0 + y as i32, pa.1, ch, va)); self.add_len += 1; } }
                    else if vb > va + 1 { self.add[vb as usize].push(pack(pb.0, y0 + y as i32, pb.1, ch, vb)); self.add_len += 1; }
                }
            } }
        }
        self.stitch.remove(&job); self.stitch_at = None;
        ops.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Column;
    type World = BTreeMap<ColumnPos, Column>;
    const STONE: u16 = 1; const WATER: u16 = 2; const LEAF: u16 = 3; const TORCH: u16 = 4; const LUMEN: u16 = 5; const FOG: u16 = 6; const GLASS: u16 = 7;
    fn table() -> LightTable { LightTable::from_pairs(&[(0, 0), (15, 0), (3, 0), (6, 0), (0, 14), (15, 9), (1, 5), (0, 0)]) }
    fn cell(b: u16) -> Cell { Cell::new(BlockId(b)) }

    /// Hills between y `lo` and `hi` with caves, pools, trees, lamps and overhangs.
    fn terrain(seed: u64, lo: i32, hi: i32) -> impl Fn(i32, i32, i32) -> Cell {
        move |x, y, z| {
            let n = |s: u64, cx: i32, cz: i32| (rng::hash_pos(seed ^ s, cx, 0, cz) % 1000) as i32;
            let (cx, cz, fx, fz) = (x >> 3, z >> 3, x & 7, z & 7);
            let lerp = |a: i32, b: i32, f: i32| a + (b - a) * f / 8;
            let hn = lerp(lerp(n(1, cx, cz), n(1, cx + 1, cz), fx), lerp(n(1, cx, cz + 1), n(1, cx + 1, cz + 1), fx), fz);
            let h = lo + (hi - lo) * hn / 1000;
            let r = rng::hash_pos(seed, x, y, z) % 1000;
            let sea = lo + (hi - lo) * 2 / 5;
            if y < lo - 8 { return cell(STONE); }
            if y < h {
                let cave = rng::hash_pos(seed ^ 9, x >> 2, y >> 2, z >> 2) % 10 < 3 && y > lo - 6;
                if cave { return if r < 4 { cell(TORCH) } else if r < 10 { cell(FOG) } else { Cell::AIR }; }
                return if r < 6 { cell(LUMEN) } else { cell(STONE) };
            }
            if y < sea { return cell(WATER); }
            let tree = rng::hash_pos(seed ^ 5, x >> 2, 0, z >> 2) % 10 < 2;
            if tree && y >= h + 3 && y < h + 6 { return cell(LEAF); }
            if y == h && r < 12 { return cell(TORCH); }
            if y == h + 9 && rng::hash_pos(seed ^ 6, x >> 3, 0, z >> 3) % 10 < 2 { return cell(if r < 500 { STONE } else { GLASS }); }
            Cell::AIR
        }
    }
    fn world(seed: u64, cols: &[(i32, i32)], lo: i32, hi: i32, t: &LightTable) -> World {
        let f = terrain(seed, lo, hi);
        cols.iter().map(|&(x, z)| { let p = ColumnPos::new(x, z); let mut c = Column::from_fn(p, &f); c.light_with(t, &mut LightScratch::default()); (p, c) }).collect()
    }

    /// Slow and obvious: sweep the rules over a box of columns until nothing changes. Columns that are not loaded are walls.
    fn reference(w: &World, t: &LightTable, c0: (i32, i32), nx: i32, nz: i32, y_min: i32) -> Vec<u8> {
        let (sx, sz, sy) = ((nx * 32) as usize, (nz * 32) as usize, (256 - y_min) as usize);
        let at = |x: usize, y: usize, z: usize| x + z * sx + y * sx * sz;
        let mut ae = vec![0xFFu8; sx * sz * sy];
        for cz in 0..nz { for cx in 0..nx {
            let Some(col) = w.get(&ColumnPos::new(c0.0 + cx, c0.1 + cz)) else { continue };
            let o = col.pos.origin();
            for y in 0..sy { for z in 0..32 { for x in 0..32 {
                ae[at(cx as usize * 32 + x, y, cz as usize * 32 + z)] = t.get(col.get(o.offset(x as i32, y as i32 + y_min, z as i32)).block());
            } } }
        } }
        let mut l = vec![0u8; ae.len()];
        loop {
            let mut changed = false;
            for y in (0..sy).rev() { for z in 0..sz { for x in 0..sx {
                let i = at(x, y, z);
                if ae[i] == 0xFF { continue; }
                let (att, wy) = (ae[i] & 15, y as i32 + y_min);
                let (mut s, mut b) = (base_of(ae[i], SKY, wy), base_of(ae[i], BLOCK, wy));
                if att < 15 {
                    let mut pull = |ok: bool, j: usize, from_above: bool| {
                        if !ok || ae[j] == 0xFF { return; }
                        let (ns, nb) = (l[j] >> 4, l[j] & 15);
                        s = s.max(if from_above && ns == 15 && att == 0 { 15 } else { ns.saturating_sub(att.max(1)) });
                        b = b.max(nb.saturating_sub(att.max(1)));
                    };
                    pull(x > 0, i.wrapping_sub(1), false); pull(x + 1 < sx, i + 1, false);
                    pull(z > 0, i.wrapping_sub(sx), false); pull(z + 1 < sz, i + sx, false);
                    pull(y > 0, i.wrapping_sub(sx * sz), false); pull(y + 1 < sy, i + sx * sz, true);
                }
                let v = s << 4 | b;
                if v != l[i] { l[i] = v; changed = true; }
            } } }
            if !changed { return l; }
        }
    }
    fn compare(w: &World, t: &LightTable, c0: (i32, i32), nx: i32, nz: i32, y_min: i32, what: &str) {
        let want = reference(w, t, c0, nx, nz, y_min);
        let (sx, sz) = ((nx * 32) as usize, (nz * 32) as usize);
        let mut bad = 0;
        for (p, col) in w {
            let (cx, cz) = ((p.x - c0.0) as usize, (p.z - c0.1) as usize);
            for y in 0..256i32 { for z in 0..32usize { for x in 0..32usize {
                let got = col.light_raw(col.pos.origin().offset(x as i32, y, z as i32));
                let exp = if y < y_min { 0 } else { want[cx * 32 + x + (cz * 32 + z) * sx + (y - y_min) as usize * sx * sz] };
                if got != exp { bad += 1; if bad < 6 { eprintln!("{what}: column {p:?} cell ({x},{y},{z}) has {got:#04x}, expected {exp:#04x}, block {:?}", col.get(col.pos.origin().offset(x as i32, y, z as i32))); } }
            } } }
        }
        assert_eq!(bad, 0, "{what}: {bad} cells differ");
    }
    fn settle(e: &mut LightEngine, w: &mut World, t: &LightTable, budget: usize) -> usize {
        let (mut total, mut rounds) = (0, 0);
        while !e.is_idle() { total += e.run(w, t, budget); rounds += 1; assert!(rounds < 2_000_000, "light never settles"); }
        total
    }
    fn set(w: &mut World, e: &mut LightEngine, p: BlockPos, c: Cell) {
        if let Some(col) = w.get_mut(&p.column()) { let old = col.set(p, c); e.edit(p, old, c); }
    }

    #[test]
    fn table_from_registry() {
        let mut reg = Registry::default();
        reg.insert_block_at(BlockId(0), BlockDef::default());
        reg.insert_block_at(BlockId(1), BlockDef { key: Sym::new("s"), props: Props::of(&[(Prop::Opaque, 100)]), ..Default::default() });
        reg.insert_block_at(BlockId(2), BlockDef { key: Sym::new("w"), props: Props::of(&[(Prop::Opaque, 20)]), ..Default::default() });
        reg.insert_block_at(BlockId(3), BlockDef { key: Sym::new("l"), props: Props::of(&[(Prop::Opaque, 95), (Prop::Glow, 60)]), ..Default::default() });
        reg.rebuild(&[]);
        let t = LightTable::new(&reg);
        assert_eq!([t.get(BlockId(0)), t.get(BlockId(1)), t.get(BlockId(2)), t.get(BlockId(3)), t.get(BlockId(999))], [0, 15, 3, 0x9F, 0]);
        assert_eq!(LightTable::entry(89, 100), 0xFD);
        assert_eq!(effective_light(0xC3, 0), 12); assert_eq!(effective_light(0xC3, 11), 3);
    }

    #[test]
    fn light_section_storage() {
        let mut l = LightSection::uniform(0xF0);
        l.set_raw(5, 0xF0); assert_eq!(l.is_uniform(), Some(0xF0));
        l.set_raw(5, 0x3A); assert_eq!((l.sky(5), l.block(5), l.raw(6)), (3, 10, 0xF0));
        assert_eq!(l.heap_bytes(), VOL);
        l.set_raw(5, 0xF0); assert!(l.compact()); assert_eq!(l.is_uniform(), Some(0xF0));
    }

    #[test]
    fn column_alone_matches_the_reference() {
        let t = table();
        for (seed, lo, hi) in [(1u64, 200, 230), (2, 226, 262), (3, 215, 250), (4, 236, 256)] {
            let w = world(seed, &[(0, 0)], lo, hi, &t);
            compare(&w, &t, (0, 0), 1, 1, lo - 16, &format!("seed {seed}"));
        }
        // Hand cases: open sky, a roof, water, a lamp in a sealed room.
        let f = |x: i32, y: i32, z: i32| {
            if y < 100 { cell(STONE) } else if y < 104 && x < 16 { cell(WATER) } else if y == 120 && z < 20 { cell(STONE) }
            else if (x, y, z) == (20, 60, 20) { cell(TORCH) } else { Cell::AIR }
        };
        let mut c = Column::from_fn(ColumnPos::new(3, -2), f);
        c.set(BlockPos::new(96 + 20, 60, -64 + 20), cell(TORCH));
        c.set(BlockPos::new(96 + 21, 60, -64 + 20), Cell::AIR);
        c.light_with(&t, &mut LightScratch::default());
        let at = |x, y, z| c.light_raw(BlockPos::new(96 + x, y, -64 + z));
        assert_eq!(at(20, 130, 25), 0xF0);
        assert_eq!(at(20, 110, 25), 0xF0, "open column beside the roof");
        assert_eq!(at(20, 110, 19), 0xE0, "one step under the roof");
        assert_eq!(at(20, 110, 10), 0x50, "ten steps under the roof");
        assert_eq!(at(20, 110, 0), 0x00);
        assert_eq!((at(5, 103, 30), at(5, 102, 30), at(5, 100, 30), at(5, 99, 30)), (0xC0, 0x90, 0x30, 0), "water dims by 3 a block");
        assert_eq!((at(20, 60, 20), at(21, 60, 20), at(22, 60, 20)), (0x0E, 0x0D, 0), "lamp lights the one open cell beside it");
        assert!(c.light[7].is_uniform() == Some(0xF0) && c.light[0].is_uniform() == Some(0));
    }

    #[test]
    fn stitching_columns_matches_the_reference() {
        let t = table();
        let cols: Vec<(i32, i32)> = (0..3).flat_map(|z| (0..3).map(move |x| (x - 1, z - 1))).collect();
        for (seed, budget) in [(11u64, usize::MAX), (12, 700)] {
            let mut w = world(seed, &cols, 200, 240, &t);
            let mut e = LightEngine::new();
            for &(x, z) in &cols { e.column_added(ColumnPos::new(x, z)); }
            let ops = settle(&mut e, &mut w, &t, budget);
            assert!(ops > 0);
            compare(&w, &t, (-1, -1), 3, 3, 180, &format!("stitched, seed {seed}"));
        }
        // Columns arriving one at a time, in an awkward order, with a hole in the middle until the end.
        let mut all = world(13, &cols, 200, 240, &t);
        let (mut w, mut e) = (World::new(), LightEngine::new());
        for p in [(1, 1), (-1, -1), (0, 1), (-1, 0), (1, 0), (0, -1), (1, -1), (-1, 1), (0, 0)] {
            let p = ColumnPos::new(p.0, p.1);
            w.insert(p, all.remove(&p).unwrap());
            e.column_added(p);
            settle(&mut e, &mut w, &t, 5000);
            compare(&w, &t, (-1, -1), 3, 3, 180, &format!("after adding {p:?}"));
        }
    }

    fn edit_storm(seed: u64, budget: usize, interleave: bool) -> (World, u64) {
        let t = table();
        let cols = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let mut w = world(seed, &cols, 205, 250, &t);
        let mut e = LightEngine::new();
        for &(x, z) in &cols { e.column_added(ColumnPos::new(x, z)); }
        settle(&mut e, &mut w, &t, budget);
        let mut r = Rng::from_seed(seed);
        for round in 0..10 {
            let centre = (r.range(2, 61), r.range(215, 252), r.range(2, 61));
            for _ in 0..60 {
                // Mostly a busy patch (so edits interact), sometimes anywhere, sometimes the very top or a border.
                let p = match r.below(10) {
                    0 => BlockPos::new(r.range(0, 63), 255, r.range(0, 63)),
                    1 => BlockPos::new(r.range(30, 33), r.range(190, 255), r.range(0, 63)),
                    2 | 3 => BlockPos::new(r.range(0, 63), r.range(186, 255), r.range(0, 63)),
                    _ => BlockPos::new((centre.0 + r.range(-3, 3)).clamp(0, 63), (centre.1 + r.range(-4, 4)).min(255), (centre.2 + r.range(-3, 3)).clamp(0, 63)),
                };
                let b = [0, 0, 0, STONE, STONE, WATER, LEAF, TORCH, LUMEN, FOG, GLASS][r.below(11) as usize];
                set(&mut w, &mut e, p, cell(b));
                if interleave && r.below(4) == 0 { e.run(&mut w, &t, budget.min(40)); }
            }
            // A roof and a shaft: the big sky cases.
            if round % 3 == 1 { for z in 8..24 { for x in 8..24 { set(&mut w, &mut e, BlockPos::new(x, 254, z), cell(if round == 1 { STONE } else { Cell::AIR.0 as u16 })); } } }
            if round % 3 == 2 { for y in 190..256 { set(&mut w, &mut e, BlockPos::new(40, y, 40), Cell::AIR); } }
            settle(&mut e, &mut w, &t, budget);
            compare(&w, &t, (0, 0), 2, 2, 180, &format!("seed {seed} budget {budget} round {round}"));
        }
        let mut h = 0u64;
        for c in w.values() { for l in &c.light { for i in 0..VOL { h = rng::hash2(h, l.raw(i) as u64); } } }
        (w, h ^ e.total_ops)
    }

    #[test]
    fn edits_match_the_reference() { edit_storm(21, usize::MAX, false); }
    #[test]
    fn edits_with_a_small_budget_match_the_reference() { edit_storm(22, 150, true); }
    #[test]
    fn same_calls_give_the_same_light_and_the_same_work() {
        assert_eq!(edit_storm(23, 300, true).1, edit_storm(23, 300, true).1);
    }

    #[test]
    fn remesh_hints_cover_the_touched_borders() {
        struct Spy { w: World, seen: Vec<(SectionPos, u32)> }
        impl LightWorld for Spy {
            fn blocks(&self, p: SectionPos) -> Option<&Arc<Section>> { self.w.blocks(p) }
            fn light(&self, p: SectionPos) -> Option<&Arc<LightSection>> { LightWorld::light(&self.w, p) }
            fn set_light(&mut self, p: SectionPos, l: Arc<LightSection>, m: u32) { self.seen.push((p, m)); self.w.set_light(p, l, m); }
        }
        let t = table();
        let mut c = Column::from_fn(ColumnPos::new(0, 0), |_, y, _| if y < 64 { cell(STONE) } else { Cell::AIR });
        // A sealed cave room in section 0, far from any border, then one at a section corner.
        for (x, y, z) in [(16, 16, 16), (17, 16, 16), (0, 31, 0), (1, 31, 0)] { c.set(BlockPos::new(x, y, z), Cell::AIR); }
        c.light_with(&t, &mut LightScratch::default());
        let mut s = Spy { w: World::from([(c.pos, c)]), seen: vec![] };
        let mut e = LightEngine::new();
        let old = s.w.get_mut(&ColumnPos::new(0, 0)).unwrap().set(BlockPos::new(16, 16, 16), cell(TORCH));
        e.edit(BlockPos::new(16, 16, 16), old, cell(TORCH));
        e.run(&mut s, &t, 1000);
        assert_eq!(s.seen, vec![(SectionPos::new(0, 0, 0), 1 << 13)], "interior change: only the section itself");
        s.seen.clear();
        let old = s.w.get_mut(&ColumnPos::new(0, 0)).unwrap().set(BlockPos::new(0, 31, 0), cell(TORCH));
        e.edit(BlockPos::new(0, 31, 0), old, cell(TORCH));
        e.run(&mut s, &t, 1000);
        assert_eq!(s.seen.len(), 1);
        let m = s.seen[0].1;
        for (dx, dy, dz) in [(0, 0, 0), (-1, 0, 0), (0, 1, 0), (0, 0, -1), (-1, 1, -1)] { assert!(m >> ((dx + 1) + (dz + 1) * 3 + (dy + 1) * 9) & 1 == 1, "{dx} {dy} {dz}"); }
        for (dx, dy, dz) in [(1, 0, 0), (0, -1, 0), (0, 0, 1)] { assert!(m >> ((dx + 1) + (dz + 1) * 3 + (dy + 1) * 9) & 1 == 0, "{dx} {dy} {dz}"); }
        // Nothing to do: no calls at all.
        s.seen.clear(); e.edit(BlockPos::new(5, 5, 5), cell(STONE), cell(STONE)); e.run(&mut s, &t, 1000);
        assert!(s.seen.is_empty() && e.is_idle());
    }

    #[test]
    fn budget_is_respected_and_work_carries_over() {
        let t = table();
        let mut w = world(31, &[(0, 0)], 100, 110, &t);
        let mut e = LightEngine::new();
        // Roof over the whole column: a lot of sky to take away.
        for z in 0..32 { for x in 0..32 { set(&mut w, &mut e, BlockPos::new(x, 200, z), cell(STONE)); } }
        let first = e.run(&mut w, &t, 2000);
        assert!((1024..=2000 + 1024).contains(&first), "edits are always taken in, then the budget holds: {first}");
        assert!(!e.is_idle());
        let mut ticks = 1;
        while !e.is_idle() { assert!(e.run(&mut w, &t, 2000) <= 2000); ticks += 1; }
        assert!(ticks > 5, "{ticks}");
        compare(&w, &t, (0, 0), 1, 1, 80, "after the roof");
        // Edits outside the world or in columns that are not loaded are harmless.
        e.edit(BlockPos::new(5000, 10, 5000), Cell::AIR, cell(TORCH));
        e.edit(BlockPos::new(i32::MAX, 10, i32::MIN), Cell::AIR, cell(TORCH));
        e.edit(BlockPos::new(0, 999, 0), Cell::AIR, cell(TORCH));
        e.column_added(ColumnPos::new(i32::MAX, 0)); e.column_added(ColumnPos::new(77, 77));
        settle(&mut e, &mut w, &t, 100);
    }

    /// What generation makes: rolling ground near y 100, stone below with caves, a lake, trees, a few lamps.
    fn typical(seed: u64, cols: &[(i32, i32)], t: &LightTable) -> World { world(seed, cols, 84, 124, t) }

    #[test] #[ignore = "benchmark"]
    fn bench_light() {
        use std::{hint::black_box, time::Instant};
        let t = table();
        let cols: Vec<(i32, i32)> = (0..5).flat_map(|z| (0..5).map(move |x| (x, z))).collect();
        let mut w = typical(41, &cols, &t);
        // light_alone
        let mut s = LightScratch::default();
        let mut times: Vec<f64> = Vec::new();
        for c in w.values_mut() { for _ in 0..8 { let i = Instant::now(); c.light_with(&t, &mut s); times.push(i.elapsed().as_secs_f64() * 1e3); black_box(&c.light); } }
        times.sort_by(|a, b| a.total_cmp(b));
        println!("light_alone: median {:.3} ms, worst {:.3} ms over {} runs", times[times.len() / 2], times[times.len() - 1], times.len());
        let flat = Column::from_fn(ColumnPos::new(0, 0), |_, y, _| if y < 96 { cell(STONE) } else { Cell::AIR });
        let i = Instant::now(); for _ in 0..50 { let mut c = flat.clone(); c.light_with(&t, &mut s); black_box(&c.light); }
        println!("light_alone, flat ground: {:.3} ms", i.elapsed().as_secs_f64() * 1e3 / 50.0);
        // stitch 25 columns
        let mut e = LightEngine::new();
        for &(x, z) in &cols { e.column_added(ColumnPos::new(x, z)); }
        let i = Instant::now(); let ops = settle(&mut e, &mut w, &t, 60_000);
        let dt = i.elapsed().as_secs_f64();
        println!("stitch 25 columns: {:.2} ms, {ops} ops, {:.0} ns/op", dt * 1e3, dt * 1e9 / ops as f64);
        // single edits on the surface: place and remove a lamp, place and remove a stone
        let mut r = Rng::from_seed(5);
        let (mut total, mut n, i) = (0usize, 0, Instant::now());
        for _ in 0..2000 {
            let (x, z) = (r.range(40, 120), r.range(40, 120));
            let col = &w[&BlockPos::new(x, 0, z).column()];
            let y = col.height[((x & 31) | (z & 31) << 5) as usize] as i32;
            let p = BlockPos::new(x, y.min(255), z);
            for b in [TORCH, 0, STONE, 0] { set(&mut w, &mut e, p, cell(b)); total += settle(&mut e, &mut w, &t, 60_000); n += 1; }
        }
        let dt = i.elapsed().as_secs_f64();
        println!("surface edits: {:.1} us and {} ops per edit, {:.0} ns/op", dt * 1e6 / n as f64, total / n, dt * 1e9 / total as f64);
        // worst case: a 64x64 roof high over the land, then remove it
        for b in [STONE, 0] {
            for z in 48..112 { for x in 48..112 { set(&mut w, &mut e, BlockPos::new(x, 200, z), cell(b)); } }
            let (i, mut ticks, mut worst, mut total) = (Instant::now(), 0, 0f64, 0usize);
            while !e.is_idle() { let j = Instant::now(); total += e.run(&mut w, &t, 60_000); worst = worst.max(j.elapsed().as_secs_f64() * 1e3); ticks += 1; }
            let dt = i.elapsed().as_secs_f64();
            println!("64x64 roof {}: {total} ops over {ticks} ticks of 60k, worst tick {worst:.2} ms, {:.0} ns/op", if b == 0 { "removed" } else { "placed" }, dt * 1e9 / total as f64);
        }
    }
}
