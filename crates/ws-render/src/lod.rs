//! Distant terrain: `LodTile`s meshed with `ws_voxel::mesh_lod`, kept in their own small arena, cross-faded against full sections.
use crate::{arena::Arena, gpu::Gpu, hooks::Frustum, sections::{Draw, Sections, FADE_TIME}};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use ws_types::{ColumnPos, Registry};
use ws_voxel::{mesh_lod, LodMesh, LodParams, LodTile};

const MAX_TILES: usize = 2048;
const LOD_QUADS: u32 = 1024 * 1024;
const QUAD_BYTES: u64 = 8;
/// Fade start that means "not covered by full detail".
const NEVER: f32 = 1.0e30;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct TileGpu { origin: [i32; 2], fade_t0: f32, step: f32 }

struct Tile { used: bool, data: LodTile, off: u32, len: u32, y_min: f32, y_max: f32, step: u8, dirty: bool, gpu_t0: f32 }

pub struct Lod {
    arena: Arena,
    pub(crate) buf: wgpu::Buffer,
    table: wgpu::Buffer,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bind: wgpu::BindGroup,
    tiles: Vec<Tile>,
    free: Vec<u32>,
    map: FxHashMap<ColumnPos, u32>,
    dirty: Vec<u32>,
    scratch: LodMesh,
    params: LodParams,
    have_params: bool,
    /// Tiles nothing covers.
    pub solid: Vec<Draw>,
    /// Tiles being replaced by full sections right now.
    pub fading: Vec<Draw>,
    pub quads: u32,
}

/// Tree tops arrive as one bump per tree; from far away a wood should read as one mass. Close small gaps between
/// neighbouring crowns and round crown heights to 3 m so the mesher can merge them into slabs.
fn soften_canopy(t: &mut LodTile) {
    let top = |t: &LodTile, i: usize| t.height[i] as i32 + t.canopy[i] as i32;
    let mut fill = [0u8; 256];
    for z in 0..16i32 { for x in 0..16i32 {
        let i = (x | z << 4) as usize;
        if t.canopy[i] > 0 { continue; }
        let (mut n, mut sum) = (0, 0);
        for (dx, dz) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (nx, nz) = (x + dx, z + dz);
            if !(0..16).contains(&nx) || !(0..16).contains(&nz) { continue; }
            let k = (nx | nz << 4) as usize;
            if t.canopy[k] > 0 { n += 1; sum += top(t, k); }
        }
        if n >= 3 { fill[i] = (sum / n - 1 - t.height[i] as i32).clamp(0, 40) as u8; }
    } }
    for i in 0..256 {
        if t.water[i >> 5] >> (i & 31) & 1 != 0 { continue; }
        let c = t.canopy[i].max(fill[i]);
        if c == 0 { continue; }
        let h = t.height[i] as i32;
        let q = ((h + c as i32 + 1) / 3) * 3;
        t.canopy[i] = (q - h).clamp(1, 60) as u8;
    }
}

fn blank() -> LodTile { LodTile { pos: ColumnPos::new(0, 0), height: [0; 256], top: [ws_types::BlockId::AIR; 256], canopy: [0; 256], water: [0; 8] } }

impl Lod {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("lod"), entries: &[
            crate::gpu::storage_entry(0, wgpu::ShaderStages::VERTEX), crate::gpu::storage_entry(1, wgpu::ShaderStages::VERTEX)] });
        let buf = gpu.buffer("lod arena", LOD_QUADS as u64 * QUAD_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let table = gpu.buffer("lod table", (MAX_TILES * 16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lod"), layout: &layout, entries: &[crate::gpu::bind_buf(0, &buf), crate::gpu::bind_buf(1, &table)] });
        let mut tiles = Vec::with_capacity(MAX_TILES);
        for _ in 0..MAX_TILES { tiles.push(Tile { used: false, data: blank(), off: 0, len: 0, y_min: 0.0, y_max: 0.0, step: 1, dirty: false, gpu_t0: NEVER }); }
        Lod { arena: Arena::new(LOD_QUADS), buf, table, layout, bind, tiles, free: (0..MAX_TILES as u32).rev().collect(), map: FxHashMap::default(), dirty: Vec::with_capacity(MAX_TILES),
            scratch: LodMesh::default(), params: LodParams { sea_level: ws_types::DEFAULT_SEA_LEVEL, water: ws_types::BlockId::AIR, leaf: ws_types::BlockId::AIR, step: 1, edge_drop: 24 }, have_params: false,
            solid: Vec::with_capacity(MAX_TILES), fading: Vec::with_capacity(512), quads: 0 }
    }
    pub fn gpu_bytes(&self) -> u64 { LOD_QUADS as u64 * QUAD_BYTES + (MAX_TILES * 16) as u64 }
    pub fn loaded(&self) -> usize { self.map.len() }

    /// New registry or sea level: water and leaf materials may have moved, so every tile is meshed again.
    pub fn set_world(&mut self, reg: &Registry, sea_level: i32) {
        let p = LodParams::new(reg, sea_level);
        if self.have_params && p.sea_level == self.params.sea_level && p.water == self.params.water && p.leaf == self.params.leaf { return; }
        self.params = p; self.have_params = true;
        for i in 0..self.tiles.len() as u32 { if self.tiles[i as usize].used { self.mark(i); } }
    }
    pub fn sea_level(&self) -> i32 { self.params.sea_level }
    fn mark(&mut self, i: u32) { let t = &mut self.tiles[i as usize]; if !t.dirty { t.dirty = true; self.dirty.push(i); } }

    pub fn insert(&mut self, tile: LodTile, cam_col: ColumnPos) {
        let pos = tile.pos;
        let i = match self.map.get(&pos) {
            Some(&i) => i,
            None => {
                let i = match self.free.pop() { Some(i) => i, None => match self.farthest(cam_col) { Some(i) => { self.drop_tile(i); match self.free.pop() { Some(i) => i, None => return } } None => return } };
                self.map.insert(pos, i);
                let t = &mut self.tiles[i as usize];
                t.used = true; t.off = 0; t.len = 0; t.step = 1; t.gpu_t0 = -1.0; t.dirty = false;
                i
            }
        };
        self.tiles[i as usize].data = tile;
        soften_canopy(&mut self.tiles[i as usize].data);
        self.mark(i);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { if let Some(&n) = self.map.get(&ColumnPos::new(pos.x + dx, pos.z + dz)) { self.mark(n); } }
    }
    fn farthest(&self, c: ColumnPos) -> Option<u32> { self.map.iter().max_by_key(|(p, i)| (p.dist2(c), **i)).map(|(_, &i)| i) }
    fn drop_tile(&mut self, i: u32) {
        let t = &mut self.tiles[i as usize];
        if !t.used { return; }
        self.arena.free(t.off, t.len);
        t.used = false; t.len = 0;
        self.map.remove(&t.data.pos);
        self.free.push(i);
    }
    pub fn clear(&mut self) {
        self.map.clear(); self.arena.clear(); self.dirty.clear(); self.solid.clear(); self.fading.clear();
        self.free.clear(); self.free.extend((0..MAX_TILES as u32).rev());
        for t in &mut self.tiles { t.used = false; t.len = 0; t.dirty = false; }
    }

    fn remesh(&mut self, gpu: &Gpu, i: u32) {
        let (pos, step) = { let t = &self.tiles[i as usize]; (t.data.pos, t.step) };
        let nb = |dx: i32, dz: i32| self.map.get(&ColumnPos::new(pos.x + dx, pos.z + dz)).map(|&n| &self.tiles[n as usize].data);
        let nbr = [nb(1, 0), nb(-1, 0), nb(0, 1), nb(0, -1)];
        let mut p = self.params; p.step = step;
        mesh_lod(&self.tiles[i as usize].data, nbr, &p, &mut self.scratch);
        let n = self.scratch.quads.len() as u32;
        let t = &mut self.tiles[i as usize];
        self.arena.free(t.off, t.len);
        t.len = 0;
        if let Some(off) = self.arena.alloc(n) {
            if n > 0 { gpu.queue.write_buffer(&self.buf, off as u64 * QUAD_BYTES, bytemuck::cast_slice(&self.scratch.quads)); }
            t.off = off; t.len = n; t.y_min = self.scratch.y_min as f32; t.y_max = self.scratch.y_max as f32 + 1.0;
        }
    }

    /// Mesh what changed (bounded per frame), drop tiles that fell far behind, and list what to draw.
    pub fn update(&mut self, gpu: &Gpu, secs: &Sections, cam_block: IVec3, cam_frac: Vec3, frustum: &Frustum, far: f32, now: f32, budget: usize) {
        let cam_col = ColumnPos::new(cam_block.x >> 5, cam_block.z >> 5);
        self.solid.clear(); self.fading.clear(); self.quads = 0;
        let mut done = 0;
        while done < budget {
            let Some(i) = self.dirty.pop() else { break };
            let t = &mut self.tiles[i as usize];
            if !t.used || !t.dirty { continue; }
            t.dirty = false;
            self.remesh(gpu, i);
            done += 1;
        }
        let keep = ((far / 32.0) as i64 + 3).max(8);
        let mut evict: Option<u32> = None;
        for i in 0..self.tiles.len() as u32 {
            let t = &mut self.tiles[i as usize];
            if !t.used { continue; }
            let pos = t.data.pos;
            let (dx, dz) = ((pos.x - cam_col.x) as i64, (pos.z - cam_col.z) as i64);
            if dx.abs().max(dz.abs()) > keep + 4 { evict = Some(i); continue; }
            let base = Vec3::new(((pos.x << 5) - cam_block.x) as f32, -(cam_block.y as f32), ((pos.z << 5) - cam_block.z) as f32) - cam_frac;
            let dist = Vec3::new(base.x + 16.0, 0.0, base.z + 16.0).length();
            // 4 m cells in the far ring, with hysteresis so tiles do not flip back and forth at the border
            let want = if dist > 300.0 { 2 } else if dist < 268.0 { 1 } else { t.step };
            if want != t.step { t.step = want; if !t.dirty { t.dirty = true; self.dirty.push(i); } }
            if t.len == 0 || dist > far + 24.0 { continue; }
            let fade = match secs.column_fade(pos) { None => NEVER, Some(t0) => t0 };
            if fade != NEVER && now >= fade + FADE_TIME { continue; }
            if !frustum.aabb(base + Vec3::new(0.0, t.y_min, 0.0), base + Vec3::new(32.0, t.y_max, 32.0)) { continue; }
            if t.gpu_t0 != fade {
                t.gpu_t0 = fade;
                gpu.queue.write_buffer(&self.table, i as u64 * 16, bytemuck::bytes_of(&TileGpu { origin: [pos.x << 5, pos.z << 5], fade_t0: fade, step: t.step as f32 }));
            }
            let d = Draw { first: t.off, count: t.len, slot: i };
            self.quads += t.len;
            if fade == NEVER { self.solid.push(d); } else { self.fading.push(d); }
        }
        if let Some(i) = evict { self.drop_tile(i); }
    }
    pub fn pending(&self) -> usize { self.dirty.len() }
}
