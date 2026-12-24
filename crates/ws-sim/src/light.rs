//! Incremental light inside the tick. Sky in the high nibble, block light in the low nibble.
//! Rules (must match `Column::light_alone` in ws-voxel):
//!   attenuation into a cell = max(1, 15 * Opaque / 100); Opaque 0 lets sky light fall straight down undimmed;
//!   a block emits 15 * Glow / 100. The steady state is the unique fixed point, so incremental == from scratch.
//! Light is derived state: not saved, not hashed.
use crate::world::World;
use std::{collections::VecDeque, sync::Arc};
use ws_types::*;

#[derive(Default)]
pub struct LightQueues {
    /// (pos, sky channel?, level that was removed)
    del: VecDeque<(BlockPos, bool, u8)>,
    /// (pos, sky channel?): spread this cell's light to its neighbours
    add: VecDeque<(BlockPos, bool)>,
    /// Nodes processed in the last tick (telemetry).
    pub last_nodes: u32,
}
impl LightQueues { pub fn backlog(&self) -> usize { self.del.len() + self.add.len() } }

#[inline] fn atten(w: &World, b: BlockId) -> u8 { if b.is_air() { return 1; } let o = w.reg.bprops(b).get(Prop::Opaque) as u32; ((15 * o / 100) as u8).max(1) }
#[inline] fn glow(w: &World, b: BlockId) -> u8 { if b.is_air() { return 0; } (15 * w.reg.bprops(b).get(Prop::Glow) as u32 / 100) as u8 }

#[inline] fn get(w: &World, p: BlockPos, sky: bool) -> u8 { let r = w.light_raw(p); if sky { r >> 4 } else { r & 15 } }
fn set(w: &mut World, p: BlockPos, sky: bool, v: u8) {
    if (p.y as u32) >= WORLD_HEIGHT as u32 { return; }
    let sy = (p.y >> SECTION_BITS) as usize; let li = p.local();
    let Some(l) = w.cols.get_mut(p.column()) else { return };
    let r = l.col.light[sy].raw(li);
    let n = if sky { (r & 0x0F) | (v << 4) } else { (r & 0xF0) | (v & 15) };
    if n == r { return; }
    Arc::make_mut(&mut l.col.light[sy]).set_raw(li, n);
    let bit = 1u8 << sy; l.mesh_dirty |= bit; l.version[sy] = l.version[sy].wrapping_add(1);
    w.cols.any_mesh_dirty = true;
    // meshes sample the light of the cells next to their faces: neighbours on a border remesh too
    let (lx, ly, lz) = (p.x & 31, p.y & 31, p.z & 31);
    if lx == 0 || lx == 31 || ly == 0 || ly == 31 || lz == 0 || lz == 31 {
        let s = p.section();
        if lx == 0 { w.touch_section(SectionPos::new(s.x - 1, s.y, s.z), false); } if lx == 31 { w.touch_section(SectionPos::new(s.x + 1, s.y, s.z), false); }
        if ly == 0 { w.touch_section(SectionPos::new(s.x, s.y - 1, s.z), false); } if ly == 31 { w.touch_section(SectionPos::new(s.x, s.y + 1, s.z), false); }
        if lz == 0 { w.touch_section(SectionPos::new(s.x, s.y, s.z - 1), false); } if lz == 31 { w.touch_section(SectionPos::new(s.x, s.y, s.z + 1), false); }
    }
}

/// Called by `set_cell` when the block id of a cell changed.
pub fn on_block_change(w: &mut World, p: BlockPos, old: BlockId, new: BlockId) {
    let (ao, an, go, gn) = (atten(w, old), atten(w, new), glow(w, old), glow(w, new));
    if ao == an && go == gn { return; }
    for sky in [false, true] {
        let cur = get(w, p, sky);
        if cur > 0 { set(w, p, sky, 0); w.lightq.del.push_back((p, sky, cur)); }
        if !sky && gn > 0 { set(w, p, false, gn); w.lightq.add.push_back((p, false)); }
        // light may now flow in from any side
        for f in Face::ALL { let n = p.step(f); if get(w, n, sky) > 1 || (sky && n.y >= WORLD_HEIGHT) { w.lightq.add.push_back((n, sky)); } }
    }
    if p.y == WORLD_HEIGHT - 1 && an == 1 { set(w, p, true, 15); w.lightq.add.push_back((p, true)); }
}

/// Light this cell would pass to its neighbour in direction `f`.
#[inline] fn passed(w: &World, level: u8, sky: bool, f: Face, nb: BlockId) -> u8 {
    let a = atten(w, nb);
    if sky && f == Face::NegY && level == 15 && a == 1 && (nb.is_air() || w.reg.bprops(nb).get(Prop::Opaque) == 0) { 15 } else { level.saturating_sub(a) }
}

/// Process the queues up to `limits::LIGHT_NODES_PER_TICK`; the rest waits in order.
pub fn step(w: &mut World) {
    let mut nodes = 0usize; let cap = limits::LIGHT_NODES_PER_TICK;
    while nodes < cap {
        let Some((p, sky, old)) = w.lightq.del.pop_front() else { break };
        nodes += 1;
        for f in Face::ALL {
            let n = p.step(f);
            if (n.y as u32) >= WORLD_HEIGHT as u32 || !w.cols.has(n.column()) { continue; }
            let ln = get(w, n, sky); if ln == 0 { continue; }
            let depends = ln < old || (sky && f == Face::NegY && old == 15 && ln == 15);
            if depends {
                let own = if sky { 0 } else { glow(w, w.block(n)) };
                set(w, n, sky, own);
                w.lightq.del.push_back((n, sky, ln));
                if own > 0 { w.lightq.add.push_back((n, sky)); }
            } else { w.lightq.add.push_back((n, sky)); }
        }
    }
    if w.lightq.del.is_empty() {
        while nodes < cap {
            let Some((p, sky)) = w.lightq.add.pop_front() else { break };
            nodes += 1;
            let level = if sky && p.y >= WORLD_HEIGHT { 15 } else { get(w, p, sky) };
            if level <= 1 { continue; }
            for f in Face::ALL {
                let n = p.step(f);
                if (n.y as u32) >= WORLD_HEIGHT as u32 || !w.cols.has(n.column()) { continue; }
                let cand = passed(w, level, sky, f, w.block(n));
                if cand > get(w, n, sky) { set(w, n, sky, cand); w.lightq.add.push_back((n, sky)); }
            }
        }
    }
    w.lightq.last_nodes = nodes as u32;
}

/// A column just became active: let light cross the borders it shares with active neighbours.
/// Only cells where one side would brighten the other are queued.
pub fn stitch(w: &mut World, c: ColumnPos) {
    let o = c.origin();
    for (f, nc) in [(Face::NegX, ColumnPos::new(c.x - 1, c.z)), (Face::PosX, ColumnPos::new(c.x + 1, c.z)), (Face::NegZ, ColumnPos::new(c.x, c.z - 1)), (Face::PosZ, ColumnPos::new(c.x, c.z + 1))] {
        if !w.cols.has(nc) || !w.cols.has(c) { continue; }
        for y in 0..WORLD_HEIGHT { for i in 0..32 {
            let a = match f { Face::NegX => BlockPos::new(o.x, y, o.z + i), Face::PosX => BlockPos::new(o.x + 31, y, o.z + i), Face::NegZ => BlockPos::new(o.x + i, y, o.z), _ => BlockPos::new(o.x + i, y, o.z + 31) };
            let b = a.step(f);
            let (ra, rb) = (w.light_raw(a), w.light_raw(b));
            if ra == rb && (ra == 0xF0 || ra == 0) { continue; }
            let (ba, bb) = (w.block(a), w.block(b));
            for sky in [false, true] {
                let (la, lb) = if sky { (ra >> 4, rb >> 4) } else { (ra & 15, rb & 15) };
                if la > 1 && passed(w, la, sky, f, bb) > lb { w.lightq.add.push_back((a, sky)); }
                if lb > 1 && passed(w, lb, sky, f.opposite(), ba) > la { w.lightq.add.push_back((b, sky)); }
            }
        } }
    }
}

/// Run the queues dry (world load and tests; never inside a normal tick).
pub fn settle(w: &mut World) { let mut guard = 0; while w.lightq.backlog() > 0 && guard < 10_000 { step(w); guard += 1; } }
