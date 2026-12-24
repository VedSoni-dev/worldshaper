//! Light inside the tick: a thin driver around `ws_voxel::LightEngine` (rules in docs/build/voxel-light.md).
//! Light is derived state: not saved, not hashed; recomputed when columns arrive.
use crate::world::{ColumnMap, World};
use std::sync::Arc;
use ws_types::*;
use ws_voxel::{LightEngine, LightScratch, LightSection, LightTable, LightWorld, Section};

/// Light operations per tick. `limits::LIGHT_NODES_PER_TICK` (60 000) costs 4 to 5 ms when a big change uses
/// all of it; a third of that keeps the light step near 1.5 ms and a darkened area fills in over a few more ticks.
pub const TICK_BUDGET: usize = if limits::LIGHT_NODES_PER_TICK < 20_000 { limits::LIGHT_NODES_PER_TICK } else { 20_000 };

/// Newly active columns whose light borders are joined per tick.
pub const JOIN_PER_TICK: usize = 3;

pub struct Light {
    pub engine: LightEngine,
    pub table: LightTable,
    pub(crate) scratch: LightScratch,
    /// Columns waiting for a full relight after a law changed Opaque or Glow, nearest handled first.
    relight: Vec<ColumnPos>,
    /// Light of a relight in the making. Nothing of it is shown until every column has its own: old light beside new would leak into it
    /// and never be taken back.
    fresh: std::collections::BTreeMap<ColumnPos, [Arc<LightSection>; 8]>,
    /// The table differs from the one columns are generated with (a law on Opaque or Glow): a new column has to be lit again here.
    pub(crate) lawful: bool, plain: LightTable,
    /// Columns waiting in the prefetch ring that were lit with a table that no longer holds.
    pub(crate) outdated: std::collections::BTreeSet<ColumnPos>,
    /// Columns that became active and still have to join their light to their neighbours', oldest first.
    /// Joining one column's borders costs about 0.3 ms whatever the operation count says, so a few per tick.
    pub(crate) joining: std::collections::VecDeque<ColumnPos>,
    /// Number of block ids the table was built for.
    known: usize,
    /// Operations done in the last tick (telemetry).
    pub last_nodes: u32,
}
impl Light {
    pub fn new(reg: &Registry) -> Light { Light { engine: LightEngine::new(), table: LightTable::new(reg), scratch: LightScratch::default(), relight: Vec::new(), fresh: Default::default(), outdated: Default::default(), lawful: false, plain: LightTable::new(reg), joining: Default::default(), known: reg.blocks.len(), last_nodes: 0 } }
    /// A block changed in a column whose new light was already worked out: it is worked out again when they all change over.
    #[inline] pub(crate) fn touched(&mut self, c: ColumnPos) { if !self.fresh.is_empty() { self.fresh.remove(&c); } }
    pub fn backlog(&self) -> usize { self.engine.pending() + self.relight.len() * 4096 + self.joining.len() * 32 }
}

impl LightWorld for ColumnMap {
    fn blocks(&self, p: SectionPos) -> Option<&Arc<Section>> { self.get(p.column())?.col.sections.get(p.y as usize) }
    fn light(&self, p: SectionPos) -> Option<&Arc<LightSection>> { self.get(p.column())?.col.light.get(p.y as usize) }
    fn set_light(&mut self, p: SectionPos, light: Arc<LightSection>, remesh: u32) {
        if !p.in_height() { return; }
        if let Some(l) = self.get_mut(p.column()) { l.col.light[p.y as usize] = light; } else { return; }
        // bit (dx+1) + (dz+1)*3 + (dy+1)*9: the section and the neighbours that bake its border cells
        for i in 0..27u32 {
            if remesh & (1 << i) == 0 { continue; }
            let (dx, dz, dy) = ((i % 3) as i32 - 1, ((i / 3) % 3) as i32 - 1, (i / 9) as i32 - 1);
            let s = SectionPos::new(p.x + dx, p.y + dy, p.z + dz);
            if !s.in_height() { continue; }
            if let Some(l) = self.get_mut(s.column()) { let bit = 1u8 << s.y; l.mesh_dirty |= bit; l.version[s.y as usize] = l.version[s.y as usize].wrapping_add(1); }
        }
        self.any_mesh_dirty = true;
    }
}

/// Tick phase "light": at most `limits::LIGHT_NODES_PER_TICK` operations; the rest waits in order.
pub fn step(w: &mut World) {
    // a law changed how blocks pass or give light: relight a few columns per tick
    if !w.lightq.relight.is_empty() {
        for _ in 0..4 {
            let Some(c) = w.lightq.relight.pop() else { break };
            let l = &mut w.lightq;
            if let Some(col) = w.cols.get(c) { let mut own = col.col.clone(); own.light_with(&l.table, &mut l.scratch); l.fresh.insert(c, own.light); }
        }
        // all of them at once, then their borders
        if w.lightq.relight.is_empty() {
            let fresh = std::mem::take(&mut w.lightq.fresh); w.lightq.engine.clear();
            for i in 0..w.cols.order.len() {
                let c = w.cols.order[i]; let l = &mut w.lightq; let Some(col) = w.cols.get_mut(c) else { continue };
                match fresh.get(&c) { Some(light) => col.col.light = light.clone(), None => col.col.light_with(&l.table, &mut l.scratch) }
                col.mesh_dirty = 0xFF; for v in &mut col.version { *v = v.wrapping_add(1); } l.engine.column_added(c);
            }
            w.lightq.joining.clear(); w.cols.any_mesh_dirty = true;
        }
    }
    for _ in 0..JOIN_PER_TICK { let Some(c) = w.lightq.joining.pop_front() else { break }; if w.cols.has(c) { w.lightq.engine.column_added(c); } }
    let l = &mut w.lightq;
    l.last_nodes = l.engine.run(&mut w.cols, &l.table, TICK_BUDGET) as u32;
}

/// The registry was rebuilt. If any block now passes or gives light differently, relight what is loaded.
pub fn registry_changed(w: &mut World) {
    let t = LightTable::new(&w.reg);
    // only blocks that existed before can be in the world: a brand-new block needs no relight
    let known = w.lightq.known.min(w.reg.blocks.len());
    let same = (0..known as u32).all(|i| t.get(BlockId(i as u16)) == w.lightq.table.get(BlockId(i as u16)));
    w.lightq.table = t; w.lightq.known = w.reg.blocks.len();
    if same { return; }
    let l = &mut w.lightq; l.lawful = (0..known as u32).any(|i| l.plain.get(BlockId(i as u16)) != l.table.get(BlockId(i as u16))); l.fresh.clear();
    l.outdated = w.cols.staged.keys().copied().collect();
    let pc = BlockPos::from_vec(w.player.pos).column();
    let mut all = w.cols.order.clone();
    all.sort_by(|a, b| b.dist2(pc).cmp(&a.dist2(pc)).then(a.cmp(b))); // popped from the back: nearest first
    w.lightq.relight = all;
}

/// Run the queues dry (world load and tests; never inside a normal tick).
pub fn settle(w: &mut World) {
    while let Some(c) = w.lightq.joining.pop_front() { if w.cols.has(c) { w.lightq.engine.column_added(c); } }
    let mut guard = 0; while w.lightq.backlog() > 0 && guard < 100_000 { step(w); guard += 1; } }
