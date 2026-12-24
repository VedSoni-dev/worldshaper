//! Distant terrain: `LodTile`s meshed with `ws_voxel::mesh_lod`, kept in their own small arena, cross-faded against full sections.
use crate::{arena::Arena, gpu::Gpu, hooks::Frustum, sections::{Draw, Sections, FADE_TIME}};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use ws_types::{ColumnPos, Registry};
use ws_voxel::{mesh_lod, LodMesh, LodParams, LodQuad, LodTile};

const MAX_TILES: usize = 2048;
const LOD_QUADS: u32 = 1024 * 1024;
const QUAD_BYTES: u64 = 8;
/// Fade start that means "not covered by full detail".
const NEVER: f32 = 1.0e30;
/// Tiles that stay on under the rim of full detail sit this far lower, so they only show where full detail has no wall.
const UNDERLAY_DROP: f32 = -0.5;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct TileGpu { origin: [i32; 2], fade_t0: f32, y_off: f32 }

struct Tile { used: bool, data: LodTile, off: u32, len: u32, y_min: f32, y_max: f32, /** the ground without its trees, which are drawn on their own */ land: LodTile, tree_off: u32, tree_len: u32, step: u8, dirty: bool, gpu_t0: f32, gpu_off: f32 }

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
    trees: Vec<LodQuad>,
    kinds: Vec<Kind>,
    params: LodParams,
    have_params: bool,
    /// Tiles nothing covers.
    pub solid: Vec<Draw>,
    /// Tiles being replaced by full sections right now.
    pub fading: Vec<Draw>,
    /// Far trees of the same tiles.
    pub trees_solid: Vec<Draw>,
    pub trees_fading: Vec<Draw>,
    pub quads: u32,
}

/// What a leaf block says about the trees that carry it: outline, crown radius in metres.
#[derive(Clone, Copy)]
struct Kind { shape: u8, radius: f32 }

fn mix(x: i32, z: i32, s: u32) -> u32 { let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ s; h ^= h >> 15; h = h.wrapping_mul(0x2c1b_3c6d); h ^= h >> 12; h = h.wrapping_mul(0x297a_2d39); h ^ h >> 15 }

/// The tile says how high leaves stand over each 2 m cell. Stand single trees on those cells: the strongest cell of each
/// neighbourhood takes the cells round it into its crown. Same tile, same trees.
fn trees_of(t: &LodTile, kinds: &[Kind], out: &mut Vec<LodQuad>) {
    out.clear();
    let mut order: [(u32, u8); 256] = [(0, 0); 256];
    let mut n = 0;
    for i in 0..256usize { if t.canopy[i] > 0 { order[n] = (mix(t.pos.x * 16 + (i & 15) as i32, t.pos.z * 16 + (i >> 4) as i32, 7), i as u8); n += 1; } }
    order[..n].sort_unstable();
    let mut taken = [false; 256];
    for &(h, i) in &order[..n] {
        let i = i as usize;
        if taken[i] { continue; }
        let (x, z) = ((i & 15) as i32, (i >> 4) as i32);
        let k = kinds.get(t.canopy_block[i].0 as usize).copied().unwrap_or(Kind { shape: 0, radius: 3.0 });
        let reach = (k.radius * 0.5).clamp(1.0, 3.0);
        for dz in -3..=3i32 { for dx in -3..=3i32 {
            if (dx * dx + dz * dz) as f32 > reach * reach || !(0..16).contains(&(x + dx)) || !(0..16).contains(&(z + dz)) { continue; }
            taken[((x + dx) | (z + dz) << 4) as usize] = true;
        } }
        let r = k.radius * (0.85 + 0.35 * (h & 255) as f32 / 255.0);
        let (px, pz) = ((x * 4 + ((h >> 8) & 3) as i32) as u32, (z * 4 + ((h >> 10) & 3) as i32) as u32);
        let mat = t.canopy_block[i].0 as u32 & 0x1FFF;
        out.push(LodQuad([px.min(63) | pz.min(63) << 6 | (t.height[i] as u32 + 1) << 12 | (t.canopy[i] as u32 + 1).min(63) << 21 | ((r * 2.0) as u32).clamp(2, 31) << 27, mat | (k.shape as u32) << 13 | (h >> 17) << 17]));
    }
}

fn blank() -> LodTile { LodTile { pos: ColumnPos::new(0, 0), height: [0; 256], top: [ws_types::BlockId::AIR; 256], canopy: [0; 256], canopy_block: [ws_types::BlockId::AIR; 256], water: [0; 8] } }

impl Lod {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("lod"), entries: &[
            crate::gpu::storage_entry(0, wgpu::ShaderStages::VERTEX), crate::gpu::storage_entry(1, wgpu::ShaderStages::VERTEX)] });
        let buf = gpu.buffer("lod arena", LOD_QUADS as u64 * QUAD_BYTES, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let table = gpu.buffer("lod table", (MAX_TILES * 16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lod"), layout: &layout, entries: &[crate::gpu::bind_buf(0, &buf), crate::gpu::bind_buf(1, &table)] });
        let mut tiles = Vec::with_capacity(MAX_TILES);
        for _ in 0..MAX_TILES { tiles.push(Tile { used: false, data: blank(), land: blank(), tree_off: 0, tree_len: 0, off: 0, len: 0, y_min: 0.0, y_max: 0.0, step: 1, dirty: false, gpu_t0: NEVER, gpu_off: 0.0 }); }
        Lod { arena: Arena::new(LOD_QUADS), buf, table, layout, bind, tiles, free: (0..MAX_TILES as u32).rev().collect(), map: FxHashMap::default(), dirty: Vec::with_capacity(MAX_TILES),
            scratch: LodMesh::default(), trees: Vec::with_capacity(256), kinds: Vec::new(), params: LodParams { sea_level: ws_types::DEFAULT_SEA_LEVEL, water: ws_types::BlockId::AIR, leaf: ws_types::BlockId::AIR, step: 1, edge_drop: 24 }, have_params: false,
            solid: Vec::with_capacity(MAX_TILES), fading: Vec::with_capacity(512), trees_solid: Vec::with_capacity(MAX_TILES), trees_fading: Vec::with_capacity(512), quads: 0 }
    }
    pub fn gpu_bytes(&self) -> u64 { LOD_QUADS as u64 * QUAD_BYTES + (MAX_TILES * 16) as u64 }
    pub fn loaded(&self) -> usize { self.map.len() }

    /// New registry or sea level: water and leaf materials may have moved, so every tile is meshed again.
    pub fn set_world(&mut self, reg: &Registry, sea_level: i32) {
        let p = LodParams::new(reg, sea_level);
        self.kinds.clear();
        self.kinds.resize(reg.blocks.len(), Kind { shape: 0, radius: 3.0 });
        for t in &reg.trees { let id = reg.block_id(t.leaf).0 as usize; if id > 0 && id < self.kinds.len() { self.kinds[id] = Kind { shape: t.shape as u8, radius: (t.crown as f32 + 0.5).clamp(1.5, 9.0) }; } }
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
                t.used = true; t.off = 0; t.len = 0; t.tree_off = 0; t.tree_len = 0; t.step = 1; t.gpu_t0 = -1.0; t.gpu_off = 0.0; t.dirty = false;
                i
            }
        };
        self.tiles[i as usize].data = tile;
        { let t = &mut self.tiles[i as usize]; t.land.clone_from(&t.data); t.land.canopy = [0; 256]; }
        self.mark(i);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { if let Some(&n) = self.map.get(&ColumnPos::new(pos.x + dx, pos.z + dz)) { self.mark(n); } }
    }
    fn farthest(&self, c: ColumnPos) -> Option<u32> { self.map.iter().max_by_key(|(p, i)| (p.dist2(c), **i)).map(|(_, &i)| i) }
    fn drop_tile(&mut self, i: u32) {
        let t = &mut self.tiles[i as usize];
        if !t.used { return; }
        self.arena.free(t.off, t.len);
        self.arena.free(t.tree_off, t.tree_len);
        t.used = false; t.len = 0; t.tree_len = 0;
        self.map.remove(&t.data.pos);
        self.free.push(i);
    }
    pub fn clear(&mut self) {
        self.map.clear(); self.arena.clear(); self.dirty.clear(); self.solid.clear(); self.fading.clear(); self.trees_solid.clear(); self.trees_fading.clear();
        self.free.clear(); self.free.extend((0..MAX_TILES as u32).rev());
        for t in &mut self.tiles { t.used = false; t.len = 0; t.tree_len = 0; t.dirty = false; }
    }

    fn remesh(&mut self, gpu: &Gpu, i: u32) {
        let (pos, step) = { let t = &self.tiles[i as usize]; (t.data.pos, t.step) };
        let nb = |dx: i32, dz: i32| self.map.get(&ColumnPos::new(pos.x + dx, pos.z + dz)).map(|&n| &self.tiles[n as usize].land);
        let nbr = [nb(1, 0), nb(-1, 0), nb(0, 1), nb(0, -1)];
        let mut p = self.params; p.step = step;
        mesh_lod(&self.tiles[i as usize].land, nbr, &p, &mut self.scratch);
        let n = self.scratch.quads.len() as u32;
        let t = &mut self.tiles[i as usize];
        self.arena.free(t.off, t.len);
        t.len = 0;
        if let Some(off) = self.arena.alloc(n) {
            if n > 0 { gpu.queue.write_buffer(&self.buf, off as u64 * QUAD_BYTES, bytemuck::cast_slice(&self.scratch.quads)); }
            t.off = off; t.len = n; t.y_min = self.scratch.y_min as f32; t.y_max = self.scratch.y_max as f32 + 1.0;
        }
        self.arena.free(t.tree_off, t.tree_len);
        t.tree_len = 0;
        trees_of(&t.data, &self.kinds, &mut self.trees);
        let n = self.trees.len() as u32;
        if n > 0 && let Some(off) = self.arena.alloc(n) {
            gpu.queue.write_buffer(&self.buf, off as u64 * QUAD_BYTES, bytemuck::cast_slice(&self.trees));
            t.tree_off = off; t.tree_len = n;
            let top = (0..256).map(|k| t.data.height[k] as f32 + t.data.canopy[k] as f32).fold(0.0, f32::max);
            t.y_max = t.y_max.max(top + 4.0);
        }
    }

    /// Mesh what changed (bounded per frame), drop tiles that fell far behind, and list what to draw.
    pub fn update(&mut self, gpu: &Gpu, secs: &Sections, cam_block: IVec3, cam_frac: Vec3, frustum: &Frustum, far: f32, now: f32, budget: usize) {
        let cam_col = ColumnPos::new(cam_block.x >> 5, cam_block.z >> 5);
        self.solid.clear(); self.fading.clear(); self.trees_solid.clear(); self.trees_fading.clear(); self.quads = 0;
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
            // One cell size everywhere: where 2 m and 4 m tiles meet, their skirts are computed against different
            // neighbour heights and leave slits. The far ring is cheap enough at 2 m (measured in docs/build/renderer.md).
            if t.len == 0 || dist > far + 24.0 { continue; }
            // Full detail replaces a tile only where it is actually drawn. Where it is loaded but out of the view radius,
            // or not there yet, the tile stays: there is never a column with neither.
            let (mut fade, mut y_off) = (match secs.column_fade(pos) { None => NEVER, Some(t0) => t0 }, 0.0);
            if fade != NEVER && now >= fade + FADE_TIME {
                // Replaced. Along the rim of full detail the tile stays on underneath: the outermost sections have no side
                // walls, and without something below them the sky would show through.
                let open = |dx: i32, dz: i32| secs.column_fade(ColumnPos::new(pos.x + dx, pos.z + dz)).is_none_or(|t0| now < t0 + FADE_TIME);
                if !(open(1, 0) || open(-1, 0) || open(0, 1) || open(0, -1)) { continue; }
                fade = NEVER; y_off = UNDERLAY_DROP;
            }
            if !frustum.aabb(base + Vec3::new(0.0, t.y_min - 1.0, 0.0), base + Vec3::new(32.0, t.y_max, 32.0)) { continue; }
            if t.gpu_t0 != fade || t.gpu_off != y_off {
                t.gpu_t0 = fade; t.gpu_off = y_off;
                gpu.queue.write_buffer(&self.table, i as u64 * 16, bytemuck::bytes_of(&TileGpu { origin: [pos.x << 5, pos.z << 5], fade_t0: fade, y_off }));
            }
            let d = Draw { first: t.off, count: t.len, slot: i };
            self.quads += t.len;
            if fade == NEVER { self.solid.push(d); } else { self.fading.push(d); }
            // (the underlay beneath the rim of full detail has no trees: the real ones stand there)
            if t.tree_len > 0 && y_off == 0.0 {
                let d = Draw { first: t.tree_off, count: t.tree_len, slot: i };
                self.quads += t.tree_len;
                if fade == NEVER { self.trees_solid.push(d); } else { self.trees_fading.push(d); }
            }
        }
        if let Some(i) = evict { self.drop_tile(i); }
    }
    /// The low ground round a column: a height that a fifth of the land nearby lies under.
    pub fn low_ground(&self, c: ColumnPos) -> Option<f32> {
        let mut count = [0u32; 256]; let mut total = 0;
        for dz in -2..=2 { for dx in -2..=2 { if let Some(&i) = self.map.get(&ColumnPos::new(c.x + dx, c.z + dz)) { let t = &self.tiles[i as usize].data; for k in (0..256).step_by(5) { count[t.height[k] as usize] += 1; total += 1; } } } }
        if total == 0 { return None; }
        let mut sum = 0;
        for (y, n) in count.iter().enumerate() { sum += n; if sum * 5 >= total { return Some(y as f32 + 1.0); } }
        None
    }
    pub fn pending(&self) -> usize { self.dirty.len() }
}
