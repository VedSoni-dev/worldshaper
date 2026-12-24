//! Section meshes on the GPU: the quad arena, the section table, uploads, visibility (frustum + connectivity flood) and draw lists.
use crate::{arena::Arena, gpu::Gpu, hooks::Frustum};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use ws_types::{ColumnPos, SectionPos};
use ws_voxel::{faces_connected, MeshOutput, Quad, ALL_CONNECTED};

pub const MAX_SLOTS: usize = 4096;
/// Bytes per quad in the arena.
pub const QUAD_BYTES: u64 = 12;
const START_QUADS: u32 = 2 * 1024 * 1024;
const MAX_QUADS: u32 = 8 * 1024 * 1024;
/// Seconds a new column waits before it starts to fade in, and how long the fade lasts.
pub const FADE_DELAY: f32 = 0.20;
pub const FADE_TIME: f32 = 0.45;
/// Face groups that cannot be seen are skipped, unless skipping costs a draw call for fewer than this many quads.
const RUN_GAP: u32 = 256;
/// Depth-only quads are nearly free, draw calls are not: shadow casters go out as one run per section.
const SHADOW_RUN_GAP: u32 = 8192;
/// Foliage shells are drawn for sections with geometry this close, metres.
pub const SHELL_RANGE: f32 = 46.0;
const SHELL_NEAR: f32 = 26.0;
/// Waterfall feet remembered per section, and mist emitters drawn at once.
const MAX_FALLS: usize = 3;
pub const MAX_MIST: usize = 24;
const WIN: i32 = 32;
const WIN_Y: i32 = 8;
const CELLS: usize = (WIN * WIN * WIN_Y) as usize;
const NONE: u32 = u32::MAX;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct SectionGpu { origin: [i32; 3], fade_t0: f32 }

#[derive(Clone, Copy, Default)]
struct Slot {
    pos: SectionPos,
    used: bool,
    off: u32,
    len: u32,
    /// Absolute quad index where each opaque face group starts; [6] = end of opaque.
    face: [u32; 7],
    cutout: (u32, u32),
    water: (u32, u32),
    translucent: (u32, u32),
    conn: u16,
    aabb_min: [u8; 3],
    aabb_max: [u8; 3],
    fade_t0: f32,
    seen: u64,
    /// Has geometry, so its column counts as covered by full detail.
    counted: bool,
    /// Feet of waterfalls in this section (section-local position, width, height), for mist.
    falls: [[f32; 5]; MAX_FALLS],
    n_falls: u8,
    /// Any face of it has sky light. One without lies wholly under others: no sun or rain reaches it, so it shades nothing that is not shaded already.
    open: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Draw { pub first: u32, pub count: u32, pub slot: u32 }

#[derive(Default)]
pub struct DrawLists {
    pub opaque: Vec<Draw>,
    /// Opaque quads of sections that are still fading in: drawn with the dithered pipeline.
    pub fading: Vec<Draw>,
    pub cutout: Vec<Draw>,
    /// Back to front.
    pub water: Vec<Draw>,
    pub translucent: Vec<Draw>,
    /// Cut-out ranges of sections close enough for foliage shells.
    pub shells: Vec<Draw>,
    /// Those near enough for the second, outer shell.
    pub shells_near: Vec<Draw>,
    /// See-through ranges again, for the pass that draws the leaves among them solid.
    pub leaves: Vec<Draw>,
    /// Waterfall feet near the camera: render-space position, width, height, seed.
    pub falls: Vec<[f32; 6]>,
    pub quads: u32,
    pub sections: u32,
}
impl DrawLists {
    fn clear(&mut self) { self.opaque.clear(); self.fading.clear(); self.cutout.clear(); self.water.clear(); self.translucent.clear(); self.shells.clear(); self.shells_near.clear(); self.leaves.clear(); self.falls.clear(); self.quads = 0; self.sections = 0; }
    pub fn draws(&self) -> u32 { (self.opaque.len() + self.fading.len() + self.cutout.len() + self.water.len() + self.translucent.len()) as u32 }
}

#[derive(Clone, Copy, Default)]
struct ColInfo { count: u16, fade_t0: f32, /** inside the radius the flood covers, so its sections can be drawn */ in_range: bool }

pub struct Sections {
    arena: Arena,
    pub(crate) quad_buf: wgpu::Buffer,
    pub(crate) table_buf: wgpu::Buffer,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bind: wgpu::BindGroup,
    slots: Vec<Slot>,
    free_slots: Vec<u32>,
    map: FxHashMap<SectionPos, u32>,
    cols: FxHashMap<ColumnPos, ColInfo>,
    /// Toroidal window over section space for O(1) neighbour lookups in the flood.
    grid: Vec<u32>,
    pending: Vec<MeshOutput>,
    frame: u64,
    // flood scratch
    mark: Vec<u64>,
    entered: Vec<u8>,
    queue: Vec<u32>,
    vis: Vec<u32>,
    sort: Vec<(f32, Draw)>,
    pub lists: DrawLists,
    /// Caster lists: near cascade, far cascade, and the top-down rain map.
    pub shadow: [Vec<Draw>; 3],
    /// See-through ranges of the same casters: the leaves among them cast too.
    pub shadow_leaf: [Vec<Draw>; 3],
    /// Cut-out ranges of the casters: crowns, which let some sun through, and plants.
    pub shadow_cut: [Vec<Draw>; 3],
    /// Set when geometry changed since the far cascade was last drawn.
    pub shadow_dirty: bool,
    /// Same for the rain map.
    pub rain_dirty: bool,
    /// The last cull found a way out of the detailed land (or a section not there yet): distant terrain may be in view. Deep in a cave it is not.
    pub outside: bool,
    resync: Vec<(ColumnPos, f32)>,
    pub uploaded_bytes: u64,
}

#[inline] fn cell_index(p: SectionPos) -> usize { ((p.x & (WIN - 1)) + (p.z & (WIN - 1)) * WIN + p.y * WIN * WIN) as usize }

impl Sections {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sections"), entries: &[
            crate::gpu::storage_entry(0, wgpu::ShaderStages::VERTEX), crate::gpu::storage_entry(1, wgpu::ShaderStages::VERTEX)] });
        let quad_buf = Self::make_quads(gpu, START_QUADS);
        let table_buf = gpu.buffer("section table", (MAX_SLOTS * 16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let bind = Self::make_bind(gpu, &layout, &quad_buf, &table_buf);
        Sections {
            arena: Arena::new(START_QUADS), quad_buf, table_buf, layout, bind,
            slots: vec![Slot::default(); MAX_SLOTS], free_slots: (0..MAX_SLOTS as u32).rev().collect(), map: FxHashMap::default(), cols: FxHashMap::default(),
            grid: vec![NONE; CELLS], pending: Vec::with_capacity(256), frame: 1,
            mark: vec![0; CELLS], entered: vec![0; CELLS], queue: Vec::with_capacity(CELLS * 6), vis: Vec::with_capacity(MAX_SLOTS), sort: Vec::with_capacity(1024),
            lists: DrawLists { opaque: Vec::with_capacity(4096), fading: Vec::with_capacity(1024), cutout: Vec::with_capacity(2048), water: Vec::with_capacity(1024), translucent: Vec::with_capacity(1024), shells: Vec::with_capacity(256), shells_near: Vec::with_capacity(128), leaves: Vec::with_capacity(1024), falls: Vec::with_capacity(256), quads: 0, sections: 0 },
            shadow: [Vec::with_capacity(2048), Vec::with_capacity(4096), Vec::with_capacity(512)], shadow_leaf: [Vec::with_capacity(512), Vec::with_capacity(1024), Vec::with_capacity(256)], shadow_cut: [Vec::with_capacity(512), Vec::with_capacity(1024), Vec::with_capacity(256)], outside: true, shadow_dirty: true, rain_dirty: true, resync: Vec::with_capacity(512), uploaded_bytes: 0,
        }
    }
    fn make_quads(gpu: &Gpu, quads: u32) -> wgpu::Buffer {
        gpu.buffer("quad arena", quads as u64 * QUAD_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC)
    }
    fn make_bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, quads: &wgpu::Buffer, table: &wgpu::Buffer) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("sections"), layout, entries: &[crate::gpu::bind_buf(0, quads), crate::gpu::bind_buf(1, table)] })
    }
    pub fn gpu_bytes(&self) -> u64 { self.arena.capacity() as u64 * QUAD_BYTES + (MAX_SLOTS * 16) as u64 }
    pub fn arena_used(&self) -> (u32, u32) { (self.arena.used(), self.arena.capacity()) }
    pub fn pending(&self) -> usize { self.pending.len() }
    pub fn loaded(&self) -> usize { self.map.len() }

    /// Queue a mesh; the newest version of a section replaces an older one still waiting.
    pub fn submit(&mut self, m: MeshOutput) {
        if let Some(p) = self.pending.iter_mut().find(|p| p.pos == m.pos) { if m.version.wrapping_sub(p.version) < u32::MAX / 2 { *p = m; } } else { self.pending.push(m); }
    }
    pub fn remove(&mut self, pos: SectionPos) {
        self.pending.retain(|p| p.pos != pos);
        if let Some(i) = self.map.remove(&pos) { self.release(i); }
    }
    fn release(&mut self, i: u32) {
        let s = self.slots[i as usize];
        self.arena.free(s.off, s.len);
        let c = cell_index(s.pos);
        if self.grid[c] == i { self.grid[c] = NONE; }
        if s.counted { self.uncount(s.pos.column()); }
        self.slots[i as usize] = Slot::default();
        self.free_slots.push(i);
        self.shadow_dirty = true; self.rain_dirty = true;
    }
    fn uncount(&mut self, col: ColumnPos) {
        if let Some(ci) = self.cols.get_mut(&col) { ci.count = ci.count.saturating_sub(1); if ci.count == 0 { self.cols.remove(&col); } }
    }
    pub fn clear(&mut self) {
        self.pending.clear(); self.map.clear(); self.cols.clear(); self.arena.clear();
        self.slots.iter_mut().for_each(|s| *s = Slot::default());
        self.free_slots.clear(); self.free_slots.extend((0..MAX_SLOTS as u32).rev());
        self.grid.fill(NONE); self.lists.clear(); for k in 0..3 { self.shadow[k].clear(); self.shadow_leaf[k].clear(); self.shadow_cut[k].clear(); } self.shadow_dirty = true; self.rain_dirty = true;
    }
    /// When the column started fading in. None = full detail is not drawn there (nothing loaded, or outside the view radius),
    /// so the distant tile must cover it. The LOD layer fades out against this.
    pub fn column_fade(&self, c: ColumnPos) -> Option<f32> { self.cols.get(&c).filter(|c| c.in_range).map(|c| c.fade_t0) }
    /// Give every section of a column the same fade start (they fade in together against one distant tile).
    fn set_column_fade(&mut self, gpu: &Gpu, col: ColumnPos, t0: f32) {
        for y in 0..WIN_Y {
            let p = col.section(y);
            if let Some(&i) = self.map.get(&p) {
                self.slots[i as usize].fade_t0 = t0;
                let o = p.origin();
                gpu.queue.write_buffer(&self.table_buf, i as u64 * 16, bytemuck::bytes_of(&SectionGpu { origin: [o.x, o.y, o.z], fade_t0: t0 }));
            }
        }
    }

    /// Upload queued meshes, nearest to the camera first, until a budget is hit. `max_sections = usize::MAX` drains everything.
    pub fn flush(&mut self, gpu: &Gpu, cam: Vec3, now: f32, max_sections: usize, max_bytes: u64) -> usize {
        let (mut n, mut bytes) = (0usize, 0u64);
        while !self.pending.is_empty() && n < max_sections && bytes < max_bytes {
            let mut best = (0usize, f32::MAX);
            for (i, p) in self.pending.iter().enumerate() {
                let c = Vec3::new(p.pos.x as f32 * 32.0 + 16.0, p.pos.y as f32 * 32.0 + 16.0, p.pos.z as f32 * 32.0 + 16.0);
                let d = c.distance_squared(cam);
                if d < best.1 { best = (i, d); }
            }
            let m = self.pending.swap_remove(best.0);
            bytes += self.upload(gpu, &m, now);
            n += 1;
        }
        self.uploaded_bytes = bytes;
        n
    }

    fn upload(&mut self, gpu: &Gpu, m: &MeshOutput, now: f32) -> u64 {
        let total = m.quad_count() as u32;
        let old = self.map.get(&m.pos).copied();
        let prev = old.map(|i| (self.slots[i as usize].fade_t0, self.slots[i as usize].counted));
        if let Some(i) = old { let s = self.slots[i as usize]; self.arena.free(s.off, s.len); self.slots[i as usize].len = 0; }
        let off = match self.arena.alloc(total) {
            Some(o) => o,
            None => {
                if !self.grow(gpu, total) { log::warn!("quad arena full ({} quads); dropping section {:?}", self.arena.capacity(), m.pos); if let Some(i) = old { self.map.remove(&m.pos); self.slots[i as usize].len = 0; self.release(i); } return 0; }
                match self.arena.alloc(total) { Some(o) => o, None => return 0 }
            }
        };
        let i = match old { Some(i) => i, None => match self.free_slots.pop() { Some(i) => i, None => { self.arena.free(off, total); return 0; } } };
        let col = m.pos.column();
        let counted = total > 0;
        let fade_t0 = match (prev, counted) {
            (Some((t, true)), true) => t,
            (Some((t, true)), false) => { self.uncount(col); t }
            (p, true) => {
                // (assumed in range until the next cull says otherwise, which happens before anything is drawn)
                let ci = self.cols.entry(col).or_insert(ColInfo { count: 0, fade_t0: now + FADE_DELAY, in_range: true });
                ci.count += 1;
                if ci.count > 1 && now < ci.fade_t0 {
                    // The column is still arriving: wait until its sections stop coming before the distant tile lets go,
                    // so a half-loaded column never shows a hole.
                    ci.fade_t0 = now + FADE_DELAY;
                    let t = ci.fade_t0;
                    self.set_column_fade(gpu, col, t);
                    t
                } else if p.is_some() { ci.fade_t0.min(now - FADE_TIME) } else { ci.fade_t0 }
            }
            (p, false) => p.map(|x| x.0).unwrap_or(now),
        };
        let mut at = off;
        let mut face = [0u32; 7];
        for (f, slot) in face.iter_mut().enumerate() { *slot = off + m.face_start[f].min(m.opaque.len() as u32); }
        let mut put = |q: &[Quad]| -> (u32, u32) {
            let r = (at, q.len() as u32);
            if !q.is_empty() { gpu.queue.write_buffer(&self.quad_buf, at as u64 * QUAD_BYTES, bytemuck::cast_slice(q)); }
            at += q.len() as u32;
            r
        };
        put(&m.opaque);
        let cutout = put(&m.cutout);
        let water = put(&m.water);
        let translucent = put(&m.translucent);
        let empty = m.aabb_max == [0; 3];
        // Falling water shows as tall side faces in the water stream. The foot of each is where mist belongs.
        // (A face that starts on the section floor may be the middle of a longer fall, so it is not taken for a foot.)
        let mut falls = [[0.0f32; 5]; MAX_FALLS];
        let mut n_falls = 0usize;
        for q in &m.water {
            let c = q.unpack_cube();
            if c.face == 2 || c.face == 3 || c.h < 3 || c.y == 0 { continue; }
            let (u, n) = (c.w as f32 * 0.5, if c.face & 1 == 0 { 1.3 } else { -0.3 });
            let at = if c.face < 2 { [c.x as f32 + n, c.y as f32, c.z as f32 + u] } else { [c.x as f32 + u, c.y as f32, c.z as f32 + n] };
            let cand = [at[0], at[1], at[2], c.w as f32, c.h as f32];
            // one emitter per fall: faces of the same column of water merge into the tallest
            if let Some(f) = falls[..n_falls].iter_mut().find(|f| (f[0] - at[0]).abs() < 3.0 && (f[2] - at[2]).abs() < 3.0 && (f[1] - at[1]).abs() < 3.0) { if cand[4] > f[4] { *f = cand; } }
            else if n_falls < MAX_FALLS { falls[n_falls] = cand; n_falls += 1; }
            else if let Some(f) = falls.iter_mut().min_by(|a, b| a[4].total_cmp(&b[4])) && cand[4] > f[4] { *f = cand; }
        }
        // sky light sits in the high nibbles of word 1 (in detail quads among them: other bits there can only err towards true)
        let open = [&m.opaque, &m.cutout, &m.translucent].iter().any(|l| l.iter().any(|q| q.0[1] & 0xF0F0_F0F0 != 0));
        let was_open = old.is_some_and(|i| self.slots[i as usize].open);
        let s = Slot { open, pos: m.pos, used: true, off, len: total, face, cutout, water, translucent, conn: m.connectivity & ALL_CONNECTED,
            aabb_min: if empty { [0; 3] } else { m.aabb_min }, aabb_max: if empty { [32; 3] } else { m.aabb_max }, fade_t0, seen: self.slots[i as usize].seen, counted, falls, n_falls: n_falls as u8 };
        self.slots[i as usize] = s;
        if old.is_none() { self.map.insert(m.pos, i); }
        let o = m.pos.origin();
        gpu.queue.write_buffer(&self.table_buf, i as u64 * 16, bytemuck::bytes_of(&SectionGpu { origin: [o.x, o.y, o.z], fade_t0 }));
        if m.pos.in_height() { self.grid[cell_index(m.pos)] = i; }
        if open || was_open { self.shadow_dirty = true; self.rain_dirty = true; }
        total as u64 * QUAD_BYTES
    }

    /// Double the arena (bounded), keeping contents. One GPU copy; rare.
    fn grow(&mut self, gpu: &Gpu, need: u32) -> bool {
        let limit = (gpu.device.limits().max_storage_buffer_binding_size / QUAD_BYTES).min(MAX_QUADS as u64) as u32;
        let cap = self.arena.capacity();
        let mut new_cap = cap;
        while new_cap < limit && new_cap - self.arena.used() < need.saturating_mul(2).max(cap / 2) { new_cap = (new_cap.saturating_mul(2)).min(limit); }
        if new_cap == cap { return false; }
        let new_buf = Self::make_quads(gpu, new_cap);
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("arena grow") });
        enc.copy_buffer_to_buffer(&self.quad_buf, 0, &new_buf, 0, Some(cap as u64 * QUAD_BYTES));
        gpu.queue.submit([enc.finish()]);
        self.quad_buf = new_buf;
        self.bind = Self::make_bind(gpu, &self.layout, &self.quad_buf, &self.table_buf);
        self.arena.grow(new_cap);
        log::info!("quad arena grown to {} MB", new_cap as u64 * QUAD_BYTES / (1 << 20));
        true
    }

    /// True when the section was drawn in the last frame, or nothing is known about it.
    pub fn is_visible(&self, p: SectionPos) -> bool {
        match self.map.get(&p) { Some(&i) => self.slots[i as usize].seen + 1 >= self.frame, None => true }
    }

    #[inline] fn slot_at(&self, p: SectionPos) -> Option<&Slot> {
        let i = self.grid[cell_index(p)];
        if i == NONE { return None; }
        let s = &self.slots[i as usize];
        if s.used && s.pos == p { Some(s) } else { None }
    }

    /// Flood from the camera section through connected faces, frustum-testing as it goes, then build the draw lists.
    /// `cam_block` + `cam_frac` is the camera; `radius` is the view distance in sections.
    pub fn cull(&mut self, gpu: &Gpu, cam_block: IVec3, cam_frac: Vec3, frustum: &Frustum, radius: i32, now: f32, occlusion: bool) {
        self.frame += 1;
        let frame = self.frame;
        self.vis.clear(); self.queue.clear(); self.lists.clear();
        let radius = radius.clamp(1, WIN / 2 - 1);
        let cs = SectionPos::new(cam_block.x >> 5, cam_block.y >> 5, cam_block.z >> 5);
        // Which columns can be drawn at all this frame. One that comes into range fades in from now, against its distant tile.
        self.resync.clear();
        for (col, ci) in self.cols.iter_mut() {
            let inr = (col.x - cs.x).abs() <= radius && (col.z - cs.z).abs() <= radius;
            if inr && !ci.in_range && ci.fade_t0 < now { ci.fade_t0 = now; self.resync.push((*col, now)); }
            ci.in_range = inr;
        }
        for k in 0..self.resync.len() { let (col, t) = self.resync[k]; self.set_column_fade(gpu, col, t); }
        let start = SectionPos::new(cs.x, cs.y.clamp(0, WIN_Y - 1), cs.z);
        self.outside = start.y != cs.y;
        let rel_min = |p: SectionPos| Vec3::new(((p.x << 5) - cam_block.x) as f32, ((p.y << 5) - cam_block.y) as f32, ((p.z << 5) - cam_block.z) as f32) - cam_frac;
        // queue entry: cell index | from face (0..5, 6 = none) << 16 | travelled directions << 20
        let c0 = cell_index(start);
        self.mark[c0] = frame; self.entered[c0] = 0x40;
        self.queue.push(c0 as u32 | 6 << 16);
        let mut head = 0;
        while head < self.queue.len() {
            let e = self.queue[head]; head += 1;
            let (ci, from, dirs) = ((e & 0xFFFF) as usize, ((e >> 16) & 7) as usize, (e >> 20) & 63);
            let y = (ci as i32) / (WIN * WIN);
            // recover the absolute position from the window cell: nearest to the camera section
            let wx = (ci as i32) & (WIN - 1); let wz = ((ci as i32) / WIN) & (WIN - 1);
            let px = cs.x + (((wx - cs.x) & (WIN - 1)) ^ (WIN / 2)) - WIN / 2;
            let pz = cs.z + (((wz - cs.z) & (WIN - 1)) ^ (WIN / 2)) - WIN / 2;
            let p = SectionPos::new(px, y, pz);
            let conn = if occlusion { self.slot_at(p).map(|s| s.conn).unwrap_or(ALL_CONNECTED) } else { ALL_CONNECTED };
            // a cave that runs off the edge of the detailed land shows rock there, not the distance
            let buried = self.slot_at(p).is_some_and(|s| s.len > 0 && !s.open);
            for f in 0..6usize {
                let opp = f ^ 1;
                if dirs >> opp & 1 != 0 { continue; }
                if from < 6 && !faces_connected(conn, from, f) { continue; }
                let d = ws_types::Face::ALL[f].dir();
                let n = SectionPos::new(p.x + d.x, p.y + d.y, p.z + d.z);
                if n.y < 0 { continue; }
                if n.y >= WIN_Y || (n.x - cs.x).abs() > radius || (n.z - cs.z).abs() > radius { self.outside |= !buried; continue; }
                let ni = cell_index(n);
                if self.mark[ni] != frame { self.mark[ni] = frame; self.entered[ni] = 0; }
                if self.entered[ni] >> opp & 1 != 0 { continue; }
                let first = self.entered[ni] == 0;
                if first {
                    let mn = rel_min(n);
                    if !frustum.aabb(mn, mn + Vec3::splat(32.0)) { self.entered[ni] = 0x80; continue; }
                } else if self.entered[ni] & 0x80 != 0 { continue; }
                self.entered[ni] |= 1 << opp;
                self.queue.push(ni as u32 | (opp as u32) << 16 | (dirs | 1 << f) << 20);
                if first { let gi = self.grid[ni]; if gi != NONE && self.slots[gi as usize].used && self.slots[gi as usize].pos == n { self.vis.push(gi); } }
            }
        }
        // the start cell itself
        { let gi = self.grid[c0]; if gi != NONE && self.slots[gi as usize].used && self.slots[gi as usize].pos == start { self.vis.push(gi); } }

        self.sort.clear();
        for k in 0..self.vis.len() {
            let i = self.vis[k];
            let s = &mut self.slots[i as usize];
            if s.len == 0 { s.seen = frame; continue; }
            let base = rel_min(s.pos);
            let mn = base + Vec3::new(s.aabb_min[0] as f32, s.aabb_min[1] as f32, s.aabb_min[2] as f32) - Vec3::splat(0.5);
            let mx = base + Vec3::new(s.aabb_max[0] as f32, s.aabb_max[1] as f32, s.aabb_max[2] as f32) + Vec3::splat(0.5);
            if !frustum.aabb(mn, mx) { continue; }
            s.seen = frame;
            let s = *s;
            self.lists.sections += 1;
            // A face group can only be seen from its own side of the geometry bounds.
            let vis_face = [mn.x < 0.0, mx.x > 0.0, mn.y < 0.0, mx.y > 0.0, mn.z < 0.0, mx.z > 0.0];
            let fading = now < s.fade_t0 + FADE_TIME;
            let out = if fading { &mut self.lists.fading } else { &mut self.lists.opaque };
            let mut run: Option<(u32, u32)> = None;
            for f in 0..6 {
                let (a, b) = (s.face[f], s.face[f + 1]);
                if b <= a { continue; }
                if vis_face[f] {
                    run = match run { Some((ra, rb)) if a - rb <= RUN_GAP => Some((ra, b)), Some((ra, rb)) => { out.push(Draw { first: ra, count: rb - ra, slot: i }); self.lists.quads += rb - ra; Some((a, b)) }, None => Some((a, b)) };
                }
            }
            if let Some((ra, rb)) = run { out.push(Draw { first: ra, count: rb - ra, slot: i }); self.lists.quads += rb - ra; }
            if s.cutout.1 > 0 {
                self.lists.cutout.push(Draw { first: s.cutout.0, count: s.cutout.1, slot: i }); self.lists.quads += s.cutout.1;
                // nearest point of the bounds within reach of the foliage shells
                let d2 = mn.max(Vec3::ZERO).min(mx).length_squared();
                let d = Draw { first: s.cutout.0, count: s.cutout.1, slot: i };
                if d2 < SHELL_RANGE * SHELL_RANGE && !fading { self.lists.shells.push(d); if d2 < SHELL_NEAR * SHELL_NEAR { self.lists.shells_near.push(d); } }
            }
            for f in &s.falls[..s.n_falls as usize] {
                let p = base + Vec3::new(f[0], f[1], f[2]);
                if p.length_squared() < 120.0 * 120.0 && self.lists.falls.len() < 256 { self.lists.falls.push([p.x, p.y, p.z, f[3], f[4], (s.pos.x * 31 + s.pos.z * 17 + s.pos.y) as f32 + f[0]]); }
            }
            if s.water.1 > 0 || s.translucent.1 > 0 {
                let c = (mn + mx) * 0.5;
                if s.water.1 > 0 { self.sort.push((c.length_squared(), Draw { first: s.water.0, count: s.water.1, slot: i })); self.lists.quads += s.water.1; }
                if s.translucent.1 > 0 {
                    let d = Draw { first: s.translucent.0, count: s.translucent.1, slot: i };
                    self.sort.push((-1.0 - c.length_squared(), d)); self.lists.quads += s.translucent.1;
                    self.lists.leaves.push(d);
                    let d2 = mn.max(Vec3::ZERO).min(mx).length_squared();
                    if d2 < SHELL_RANGE * SHELL_RANGE && !fading { self.lists.shells.push(d); if d2 < SHELL_NEAR * SHELL_NEAR { self.lists.shells_near.push(d); } }
                }
            }
        }
        // water has positive keys, glass negative: one sort, far to near within each kind
        self.sort.sort_unstable_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (k, d) in &self.sort { if *k >= 0.0 { self.lists.water.push(*d); } else { self.lists.translucent.push(*d); } }
        // nearest falls first; the mist pass draws at most MAX_MIST of them
        self.lists.falls.sort_unstable_by(|a, b| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).total_cmp(&(b[0] * b[0] + b[1] * b[1] + b[2] * b[2])));
        self.lists.falls.truncate(MAX_MIST);
    }

    /// Casters for one cascade: every loaded section whose bounds reach the cascade's light-space disc.
    /// `center` is the cascade centre in render space, `light` points to the light.
    pub fn shadow_casters(&mut self, cascade: usize, cam_block: IVec3, cam_frac: Vec3, center: Vec3, radius: f32, light: Vec3) {
        let out = &mut self.shadow[cascade];
        let leaf = &mut self.shadow_leaf[cascade];
        let cut = &mut self.shadow_cut[cascade];
        out.clear(); leaf.clear(); cut.clear();
        let lit = [light.x > 0.02, light.x < -0.02, light.y > 0.02, light.y < -0.02, light.z > 0.02, light.z < -0.02];
        for (&pos, &i) in &self.map {
            let s = &self.slots[i as usize];
            if s.len == 0 || !s.open { continue; }
            let c = Vec3::new(((pos.x << 5) - cam_block.x) as f32 + 16.0, ((pos.y << 5) - cam_block.y) as f32 + 16.0, ((pos.z << 5) - cam_block.z) as f32 + 16.0) - cam_frac - center;
            let along = c.dot(light);
            let perp = (c - light * along).length();
            if perp > radius + 27.8 || along < -(radius + 27.8) { continue; }
            let mut run: Option<(u32, u32)> = None;
            for f in 0..6 {
                let (a, b) = (s.face[f], s.face[f + 1]);
                if b <= a || !lit[f] { continue; }
                run = match run { Some((ra, rb)) if a - rb <= SHADOW_RUN_GAP => Some((ra, b)), Some((ra, rb)) => { out.push(Draw { first: ra, count: rb - ra, slot: i }); Some((a, b)) }, None => Some((a, b)) };
            }
            if let Some((ra, rb)) = run { out.push(Draw { first: ra, count: rb - ra, slot: i }); }
            if s.cutout.1 > 0 { cut.push(Draw { first: s.cutout.0, count: s.cutout.1, slot: i }); }
            if s.translucent.1 > 0 { leaf.push(Draw { first: s.translucent.0, count: s.translucent.1, slot: i }); }
        }
        // deterministic order regardless of hash iteration
        out.sort_unstable_by_key(|d| d.first);
        leaf.sort_unstable_by_key(|d| d.first);
        cut.sort_unstable_by_key(|d| d.first);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frustum_all() -> Frustum { Frustum { planes: [glam::Vec4::new(0.0, 0.0, 0.0, 1.0); 5] } }

    #[test]
    fn window_cells_are_unique_within_reach() {
        let mut seen = std::collections::HashSet::new();
        for x in -15..=15 { for z in -15..=15 { for y in 0..8 { assert!(seen.insert(cell_index(SectionPos::new(1000 + x, y, -77 + z)))); } } }
    }

    #[test]
    fn frustum_matches_brute_force() {
        let vp = crate::hooks::perspective_reverse(1.2, 16.0 / 9.0, 0.05) * crate::hooks::look_to(Vec3::ZERO, Vec3::new(0.3, -0.2, -1.0).normalize(), Vec3::Y);
        let f = Frustum::from_view_proj(&vp);
        let mut r = 12345u32;
        let mut rnd = || { r = r.wrapping_mul(1664525).wrapping_add(1013904223); (r >> 8) as f32 / 16_777_216.0 };
        let (mut inside, mut total) = (0, 0);
        for _ in 0..10_000 {
            let mn = Vec3::new(rnd() * 600.0 - 300.0, rnd() * 300.0 - 150.0, rnd() * 600.0 - 300.0);
            let mx = mn + Vec3::splat(32.0);
            // brute force: any of a dense grid of points in the box projects inside the clip volume
            let mut any = false;
            'o: for i in 0..=8 { for j in 0..=8 { for k in 0..=8 {
                let p = mn + Vec3::new(i as f32, j as f32, k as f32) * 4.0;
                let c = vp * p.extend(1.0);
                if c.w > 0.0 && c.x.abs() <= c.w && c.y.abs() <= c.w && c.z >= 0.0 { any = true; break 'o; }
            } } }
            total += 1;
            if any { inside += 1; assert!(f.aabb(mn, mx), "box with a visible point was culled: {mn:?}"); }
        }
        assert!(inside > 500 && inside < total - 500, "test covers both cases: {inside}/{total}");
        let _ = frustum_all();
    }
}
