//! Mesh director (main thread): decides which sections are meshed, in what order, and feeds the results
//! to the renderer under a per-frame upload cap. Also schedules distant-terrain tiles.
use crate::pool::{Job, Pool};
use crate::stats::Ring;
use crossbeam_channel::{bounded, Receiver, Sender};
use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::VecDeque;
use std::sync::Arc;
use ws_gen::Generator;
use ws_render::Renderer;
use ws_types::*;
use ws_voxel::{LightSection, LodTile, MeshInput, MeshOutput, Section};

pub const MAX_MESH_IN_FLIGHT: usize = 24;
const UPLOADS_PER_FRAME: usize = 8;
const UPLOAD_BYTES_PER_FRAME: usize = 2 << 20;
const NEIGHBOUR_WAIT_NS: u64 = 1_500_000_000;
const DIFFS_PER_FRAME: u32 = 24;
const SWEEP_PER_FRAME: usize = 256;

struct Sec {
    blocks: Arc<Section>, light: Arc<LightSection>, version: u32,
    /// id of the job in flight, 0 = none
    job: u64, up_version: u32,
    dirty: bool, urgent: bool, has_mesh: bool, in_work: bool, air: bool, detail: bool,
    neigh_mask: u32, last_submit_ns: u64, first_ns: u64,
    /// when the oldest unanswered hand edit arrived, for the remesh latency gate
    urgent_ns: u64, urgent_version: u32,
}

#[inline] fn nidx(dx: i32, dy: i32, dz: i32) -> u32 { ((dx + 1) + (dz + 1) * 3 + (dy + 1) * 9) as u32 }

pub struct MeshDirector {
    secs: FxHashMap<SectionPos, Sec>,
    cols: FxHashMap<ColumnPos, u8>,
    work: Vec<SectionPos>,
    scored: Vec<(f32, SectionPos, bool)>,
    flying: usize, next_job: u64,
    done_tx: Sender<(u64, Box<MeshOutput>)>, done_rx: Receiver<(u64, Box<MeshOutput>)>,
    ready: VecDeque<(u64, Box<MeshOutput>)>,
    sweep: Vec<SectionPos>, sweep_at: usize,
    diffs_left: u32,
    pub radius_m: f32, pub detail_m: f32, forget_m: f32,
    pub latency_ms: Ring, pub uploads: u64, pub jobs: u64, pub meshed: usize,
}

impl Default for MeshDirector { fn default() -> Self { Self::new() } }
impl MeshDirector {
    pub fn new() -> MeshDirector {
        let (done_tx, done_rx) = bounded(64);
        let mut secs = FxHashMap::default(); secs.reserve(4096);
        let mut cols = FxHashMap::default(); cols.reserve(512);
        MeshDirector { secs, cols, work: Vec::with_capacity(4096), scored: Vec::with_capacity(4096), flying: 0, next_job: 1, done_tx, done_rx, ready: VecDeque::with_capacity(128),
            sweep: Vec::with_capacity(4096), sweep_at: 0, diffs_left: DIFFS_PER_FRAME, radius_m: 208.0, detail_m: 48.0, forget_m: (limits::R_UNLOAD + 3) as f32 * 32.0 * 1.42, latency_ms: Ring::new(512), uploads: 0, jobs: 0, meshed: 0 }
    }
    pub fn clear(&mut self) {
        self.secs.clear(); self.cols.clear(); self.work.clear(); self.sweep.clear(); self.sweep_at = 0; self.meshed = 0;
        // Results of jobs still running are recognised as stale by their job id.
    }
    pub fn sections(&self) -> usize { self.secs.len() }
    pub fn columns(&self) -> usize { self.cols.len() }
    pub fn has_column(&self, c: ColumnPos) -> bool { self.cols.contains_key(&c) }
    pub fn in_flight(&self) -> usize { self.flying }
    pub fn pending(&self) -> usize { self.work.len() + self.ready.len() }

    /// Block at a world position, if that section is known. For camera collision.
    pub fn cell(&self, p: BlockPos) -> Option<Cell> {
        if !p.in_height() { return None; }
        self.secs.get(&p.section()).map(|s| s.blocks.get(p.local()))
    }

    /// The highest block of a column that is not air, a leaf or a plant: what the ground is from above.
    pub fn top(&self, x: i32, z: i32, reg: &Registry) -> Option<(i32, Cell)> {
        let col = BlockPos::new(x, 0, z).column();
        for sy in (0..COLUMN_SECTIONS).rev() {
            let Some(s) = self.secs.get(&col.section(sy)) else { continue };
            if s.air { continue; }
            for y in (0..32).rev() { let p = BlockPos::new(x, sy * 32 + y, z); let c = s.blocks.get(p.local()); if !c.is_air() { let b = reg.bprops(c.block()); if b.get(Prop::Solid) >= 50 || b.get(Prop::Fluid) > 0 { return Some((p.y, c)); } } }
        }
        None
    }

    /// Voxel light around the camera for things that carry none of their own (the player's body and hands).
    pub fn fill_light(&self, eye: Vec3) {
        let c = eye.floor().as_ivec3();
        let (origin, size) = (c - glam::IVec3::new(12, 8, 12), glam::IVec3::new(24, 16, 24));
        let mut last: Option<(SectionPos, Option<&Sec>)> = None;
        ws_render::entities::light_grid().lock().fill(origin, size, |x, y, z| {
            let p = BlockPos::new(x, y, z);
            if !p.in_height() { return 0xF0; }
            let sp = p.section();
            if last.is_none_or(|l| l.0 != sp) { last = Some((sp, self.secs.get(&sp))); }
            last.and_then(|l| l.1).map_or(0xF0, |s| s.light.raw(p.local() as usize))
        });
    }

    fn mark(&mut self, pos: SectionPos, urgent: bool, now: u64) {
        if let Some(s) = self.secs.get_mut(&pos) {
            s.dirty = true;
            if urgent { s.urgent = true; if s.urgent_ns == 0 { s.urgent_ns = now; s.urgent_version = s.version; } }
            if !s.in_work { s.in_work = true; self.work.push(pos); }
        }
    }

    pub fn on_section(&mut self, pos: SectionPos, blocks: Arc<Section>, light: Arc<LightSection>, version: u32, urgent: bool, now: u64) {
        let air = blocks.is_uniform().is_some_and(|c| c.is_air());
        if let Some(s) = self.secs.get_mut(&pos) {
            if version < s.version { return; }
            if Arc::ptr_eq(&s.blocks, &blocks) && Arc::ptr_eq(&s.light, &light) {
                // Same contents under a new version number (the sim re-announces neighbours of a new column).
                // New neighbours are tracked here by `neigh_mask`, so there is nothing to redo.
                s.version = version;
                if urgent { self.mark(pos, true, now); }
                return;
            }
            let mask = if self.diffs_left > 0 { self.diffs_left -= 1; boundary_diff(&s.blocks, &blocks, &s.light, &light) }
                else { FACE_NEIGHBOURS };
            s.blocks = blocks; s.light = light; s.version = version; s.air = air;
            self.mark(pos, urgent, now);
            if mask != 0 {
                for dy in -1..=1 { for dz in -1..=1 { for dx in -1..=1 {
                    if mask & (1 << nidx(dx, dy, dz)) != 0 && (dx, dy, dz) != (0, 0, 0) { self.mark(SectionPos::new(pos.x + dx, pos.y + dy, pos.z + dz), urgent, now); }
                } } }
            }
        } else {
            self.secs.insert(pos, Sec { blocks, light, version, job: 0, up_version: 0, dirty: false, urgent: false, has_mesh: false, in_work: false, air, detail: false, neigh_mask: 0, last_submit_ns: 0, first_ns: now, urgent_ns: 0, urgent_version: 0 });
            *self.cols.entry(pos.column()).or_insert(0) += 1;
            self.mark(pos, urgent, now);
            // Neighbours that were meshed without this section now have a real border.
            for dy in -1..=1 { for dz in -1..=1 { for dx in -1..=1 {
                if (dx, dy, dz) == (0, 0, 0) { continue; }
                let n = SectionPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                let bit = 1 << nidx(-dx, -dy, -dz);
                if self.secs.get(&n).is_some_and(|s| (s.has_mesh || s.job != 0) && s.neigh_mask & bit == 0) { self.mark(n, false, now); }
            } } }
        }
    }

    pub fn on_column_gone(&mut self, c: ColumnPos, r: &mut Renderer) {
        for y in 0..COLUMN_SECTIONS {
            let p = c.section(y);
            if let Some(s) = self.secs.remove(&p) && (s.has_mesh || s.job != 0) { r.remove_section(p); if s.has_mesh { self.meshed = self.meshed.saturating_sub(1); } }
        }
        self.cols.remove(&c);
    }

    fn column_ready(&self, c: ColumnPos) -> bool {
        for dz in -1..=1 { for dx in -1..=1 { if !self.cols.contains_key(&ColumnPos::new(c.x + dx, c.z + dz)) { return false; } } }
        true
    }

    /// Share of the sections around `center` (radius 3 columns) that are on screen. 1.0 = playable.
    pub fn progress(&self, center: ColumnPos) -> f32 { self.progress_within(center, 3) }
    pub fn progress_within(&self, center: ColumnPos, r: i32) -> f32 {
        let (mut have, mut total) = (0u32, 0u32);
        for dz in -r..=r { for dx in -r..=r { for y in 0..COLUMN_SECTIONS {
            total += 1;
            if self.secs.get(&SectionPos::new(center.x + dx, y, center.z + dz)).is_some_and(|s| s.air || s.has_mesh) { have += 1; }
        } } }
        have as f32 / total as f32
    }

    /// Upload finished meshes under the frame cap. Call before `schedule`.
    pub fn drain(&mut self, r: &mut Renderer, now: u64) {
        self.diffs_left = DIFFS_PER_FRAME;
        while let Ok(m) = self.done_rx.try_recv() { self.flying = self.flying.saturating_sub(1); self.ready.push_back(m); }
        let (mut n, mut bytes) = (0, 0);
        while n < UPLOADS_PER_FRAME && bytes < UPLOAD_BYTES_PER_FRAME {
            let Some((job, m)) = self.ready.pop_front() else { break };
            let Some(s) = self.secs.get_mut(&m.pos) else { continue };
            if s.job != job { continue; }
            s.job = 0;
            if s.has_mesh && m.version < s.up_version { continue; }
            bytes += (m.opaque.len() + m.cutout.len() + m.water.len() + m.translucent.len()) * 12;
            if s.urgent_ns != 0 && m.version >= s.urgent_version { self.latency_ms.push((now.saturating_sub(s.urgent_ns)) as f32 / 1e6); s.urgent_ns = 0; }
            s.up_version = m.version;
            if !s.has_mesh { s.has_mesh = true; self.meshed += 1; }
            r.mesh(*m);
            n += 1; self.uploads += 1;
        }
    }

    /// Submit the most valuable mesh jobs. `cam` in world metres.
    pub fn schedule(&mut self, cam: Vec3, r: &mut Renderer, pool: &Pool, reg: &Arc<Registry>, now: u64) {
        self.sweep_step(cam, r);
        let budget = MAX_MESH_IN_FLIGHT.saturating_sub(self.flying);
        self.scored.clear();
        let mut work = std::mem::take(&mut self.work);
        work.retain(|pos| {
            let Some(s) = self.secs.get(pos) else { return false };
            if !s.dirty { self.secs.get_mut(pos).unwrap().in_work = false; return false; }
            if s.job != 0 { return true; }
            let d2 = dist2_xz(cam, *pos);
            let lim = self.radius_m + 24.0;
            if d2 > lim * lim { self.secs.get_mut(pos).unwrap().in_work = false; return false; }
            if s.air {
                let had = s.has_mesh;
                let s = self.secs.get_mut(pos).unwrap();
                s.dirty = false; s.in_work = false; s.urgent = false; s.urgent_ns = 0;
                if had { s.has_mesh = false; self.meshed = self.meshed.saturating_sub(1); r.remove_section(*pos); }
                return false;
            }
            if budget == 0 { return true; }
            let d3 = d2 + { let dy = pos.y as f32 * 32.0 + 16.0 - cam.y; dy * dy };
            if !s.urgent {
                let gap = if d3 < 48.0 * 48.0 { 50_000_000 } else { 200_000_000 };
                if now.saturating_sub(s.last_submit_ns) < gap { return true; }
                if now.saturating_sub(s.first_ns) < NEIGHBOUR_WAIT_NS && !self.column_ready(pos.column()) { return true; }
            }
            let vis = r.visible(*pos);
            self.scored.push((d3 - if vis { 4096.0 } else { 0.0 } - if s.urgent { 16384.0 } else { 0.0 }, *pos, vis));
            true
        });
        self.work = work;
        if budget == 0 || self.scored.is_empty() { return; }
        let take = budget.min(self.scored.len());
        if take < self.scored.len() { self.scored.select_nth_unstable_by(take - 1, |a, b| a.0.total_cmp(&b.0)); }
        self.scored[..take].sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for i in 0..take {
            let (pos, vis) = (self.scored[i].1, self.scored[i].2);
            let mut sections: [Option<Arc<Section>>; 27] = Default::default();
            let mut light: [Option<Arc<LightSection>>; 27] = Default::default();
            let mut mask = 0u32;
            for dy in -1..=1 { for dz in -1..=1 { for dx in -1..=1 {
                if let Some(n) = self.secs.get(&SectionPos::new(pos.x + dx, pos.y + dy, pos.z + dz)) {
                    let k = nidx(dx, dy, dz); mask |= 1 << k;
                    sections[k as usize] = Some(n.blocks.clone()); light[k as usize] = Some(n.light.clone());
                }
            } } }
            let s = self.secs.get_mut(&pos).unwrap();
            let d2 = dist2_xz(cam, pos);
            let detail = d2 < self.detail_m * self.detail_m;
            let input = MeshInput { pos, version: s.version, sections, light, detail };
            let pri = if s.urgent { 0 } else if vis { 1 } else { 2 };
            let job = self.next_job;
            let ok = pool.submit(pri, Job::Mesh { input, reg: reg.clone(), id: job, tx: self.done_tx.clone() });
            if !ok { break; }
            self.next_job += 1; self.flying += 1; self.jobs += 1;
            s.job = job; s.dirty = false; s.urgent = false; s.detail = detail; s.neigh_mask = mask; s.last_submit_ns = now;
        }
    }

    /// A few sections per frame: drop meshes beyond the view distance, pick up the ones that came back into it.
    fn sweep_step(&mut self, cam: Vec3, r: &mut Renderer) {
        if self.sweep_at >= self.sweep.len() { self.sweep.clear(); self.sweep.extend(self.secs.keys().copied()); self.sweep_at = 0; }
        let end = (self.sweep_at + SWEEP_PER_FRAME).min(self.sweep.len());
        for i in self.sweep_at..end {
            let pos = self.sweep[i];
            let Some(s) = self.secs.get_mut(&pos) else { continue };
            let d = dist2_xz(cam, pos).sqrt();
            if d > self.forget_m {
                // Far outside anything the sim keeps loaded (previews of columns it never activated end up here).
                let Some(s) = self.secs.remove(&pos) else { continue };
                if s.has_mesh || s.job != 0 { r.remove_section(pos); }
                if s.has_mesh { self.meshed = self.meshed.saturating_sub(1); }
                if let Some(n) = self.cols.get_mut(&pos.column()) { *n = n.saturating_sub(1); if *n == 0 { self.cols.remove(&pos.column()); } }
                continue;
            }
            if s.has_mesh && d > self.radius_m + 72.0 {
                s.has_mesh = false; s.dirty = true; self.meshed = self.meshed.saturating_sub(1);
                r.remove_section(pos);
            } else if d <= self.radius_m + 24.0 {
                let want_detail = if s.detail { d < self.detail_m + 12.0 } else { d < self.detail_m - 4.0 };
                if s.has_mesh && s.detail != want_detail && s.job == 0 { s.dirty = true; }
                if s.dirty && !s.in_work { s.in_work = true; self.work.push(pos); }
            }
        }
        self.sweep_at = end;
    }
}

fn dist2_xz(cam: Vec3, p: SectionPos) -> f32 {
    let (cx, cz) = (p.x as f32 * 32.0 + 16.0, p.z as f32 * 32.0 + 16.0);
    (cx - cam.x) * (cx - cam.x) + (cz - cam.z) * (cz - cam.z)
}

const FACE_NEIGHBOURS: u32 = (1 << 12) | (1 << 14) | (1 << 10) | (1 << 16) | (1 << 4) | (1 << 22);

/// Which neighbours see a change: compares the outer shell of two versions of a section (blocks and light).
/// Returns a mask in `nidx` order.
fn boundary_diff(ob: &Section, nb: &Section, ol: &LightSection, nl: &LightSection) -> u32 {
    let same_blocks = match (ob.is_uniform(), nb.is_uniform()) { (Some(a), Some(b)) => a == b, _ => false };
    let mut mask = 0u32;
    let cell = |x: usize, y: usize, z: usize, mask: &mut u32| {
        let i = local_index(x, y, z);
        if (same_blocks || ob.get(i) == nb.get(i)) && ol.raw(i) == nl.raw(i) { return; }
        let b = |v: usize| if v == 0 { -1 } else if v == 31 { 1 } else { 0 };
        let (bx, by, bz) = (b(x), b(y), b(z));
        for sx in [0, bx] { for sy in [0, by] { for sz in [0, bz] { if (sx, sy, sz) != (0, 0, 0) { *mask |= 1 << nidx(sx, sy, sz); } } } }
    };
    for a in 0..32 { for b in 0..32 {
        cell(0, a, b, &mut mask); cell(31, a, b, &mut mask);
        cell(a, 0, b, &mut mask); cell(a, 31, b, &mut mask);
        cell(a, b, 0, &mut mask); cell(a, b, 31, &mut mask);
    } }
    mask
}

/// Full-detail terrain for a paused world away from the player (the Home backdrop's camera travels).
/// The sim only loads columns around the player, so these are generated here and shown as they are:
/// generated blocks, saved edits, each column's own light.
pub struct PreviewDirector {
    flying: FxHashSet<ColumnPos>, tx: Sender<(ColumnPos, Option<ws_voxel::Column>)>, rx: Receiver<(ColumnPos, Option<ws_voxel::Column>)>, ring: Vec<ColumnPos>, centre: Option<ColumnPos>,
    pub radius: i32, pub columns: u64,
}
impl Default for PreviewDirector { fn default() -> Self { Self::new() } }
impl PreviewDirector {
    pub fn new() -> PreviewDirector { let (tx, rx) = bounded(32); PreviewDirector { flying: FxHashSet::default(), tx, rx, ring: Vec::with_capacity(256), centre: None, radius: 6, columns: 0 } }
    pub fn clear(&mut self) { self.centre = None; self.ring.clear(); }
    /// Finished columns, at most `max` per frame. The caller hands their sections to the mesh director.
    pub fn take(&mut self, max: usize, mut each: impl FnMut(ws_voxel::Column)) {
        for _ in 0..max { let Ok((pos, col)) = self.rx.try_recv() else { break }; self.flying.remove(&pos); if let Some(c) = col { self.columns += 1; each(c); } }
    }
    pub fn request(&mut self, focus: Vec3, meshes: &MeshDirector, pool: &Pool, source: &Arc<crate::colgen::ColumnSource>, reg: &Arc<Registry>) {
        let c = BlockPos::from_vec(focus).column();
        if self.centre != Some(c) {
            self.centre = Some(c); self.ring.clear();
            let r = self.radius;
            for dz in -r..=r { for dx in -r..=r { self.ring.push(ColumnPos::new(c.x + dx, c.z + dz)); } }
            self.ring.sort_unstable_by_key(|p| (p.dist2(c), p.x, p.z));
        }
        for i in 0..self.ring.len() {
            if self.flying.len() >= 12 { break; }
            let pos = self.ring[i];
            if self.flying.contains(&pos) || meshes.has_column(pos) { continue; }
            if !pool.submit(1, Job::Column { src: source.clone(), reg: reg.clone(), pos, tx: self.tx.clone() }) { break; }
            self.flying.insert(pos);
        }
    }
}

/// Distant terrain tiles around the player.
pub struct LodDirector {
    sent: FxHashSet<ColumnPos>, flying: usize, tx: Sender<(LodTile, [u8; 4])>, rx: Receiver<(LodTile, [u8; 4])>, on: bool, center: Option<ColumnPos>, ring: Vec<ColumnPos>, at: usize,
    pub radius: i32, pub tiles: u64,
}
impl Default for LodDirector { fn default() -> Self { Self::new() } }
impl LodDirector {
    pub fn new() -> LodDirector {
        let (tx, rx) = bounded(64);
        LodDirector { sent: FxHashSet::default(), flying: 0, tx, rx, center: None, ring: Vec::with_capacity(1200), at: 0, radius: limits::R_LOD, tiles: 0, on: true }
    }
    pub fn clear(&mut self) { self.sent.clear(); self.center = None; self.ring.clear(); self.at = 0; }
    pub fn step(&mut self, cam: Vec3, r: &mut Renderer, pool: &Pool, generator: &Arc<Generator>, enabled: bool) {
        let mut n = 0;
        // the biome of every column in reach goes along, so greens change at the border and not with the player
        while n < 16 { let Ok((t, biomes)) = self.rx.try_recv() else { break }; self.flying = self.flying.saturating_sub(1); r.biomes(t.pos, biomes); if enabled { r.lod(t); } self.tiles += 1; n += 1; }
        if enabled != self.on { self.on = enabled; if enabled { self.clear(); } }
        let c = BlockPos::from_vec(cam).column();
        if self.center != Some(c) {
            self.center = Some(c);
            let rad = self.radius;
            self.sent.retain(|p| (p.x - c.x).abs().max((p.z - c.z).abs()) <= rad + 4);
            self.ring.clear();
            for dz in -rad..=rad { for dx in -rad..=rad { let p = ColumnPos::new(c.x + dx, c.z + dz); if !self.sent.contains(&p) { self.ring.push(p); } } }
            self.ring.sort_unstable_by_key(|p| (p.dist2(c), p.x, p.z));
            self.at = 0;
        }
        while self.flying < 8 && self.at < self.ring.len() {
            let p = self.ring[self.at];
            if !pool.submit(2, Job::Lod { generator: generator.clone(), pos: p, tx: self.tx.clone() }) { break; }
            self.sent.insert(p); self.flying += 1; self.at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbour_index_matches_mesh_input_order() {
        assert_eq!(nidx(0, 0, 0), 13);
        assert_eq!(nidx(-1, -1, -1), 0);
        assert_eq!(nidx(1, 1, 1), 26);
        let faces = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
        let m = faces.iter().fold(0u32, |m, f| m | 1 << nidx(f.0, f.1, f.2));
        assert_eq!(m, FACE_NEIGHBOURS);
    }
    #[test]
    fn identical_sections_touch_no_neighbour() {
        let (a, l) = (Section::default(), LightSection::uniform(0xF0));
        assert_eq!(boundary_diff(&a, &a, &l, &l), 0);
        // A light change everywhere reaches all 26 neighbours.
        let l2 = LightSection::uniform(0x00);
        let m = boundary_diff(&a, &a, &l, &l2);
        assert_eq!(m.count_ones(), 26);
    }
}
