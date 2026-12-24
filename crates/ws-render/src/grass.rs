//! Grass underfoot. Every square metre of turf within a stone's throw of the camera grows a tuft of blades and here and there a small
//! flower, all made in the vertex shader (`grass.wgsl`) from one 16 byte record per square. The squares come from the top faces
//! of turf in the section meshes, so grass follows every edit and costs the simulation nothing.
use crate::gpu::Gpu;
use crate::material::MaterialGpu;
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use ws_types::SectionPos;
use ws_voxel::MeshOutput;

pub const MAX_CELLS: usize = 4096;
/// Grass is grown to this distance, metres; it shrinks away over the last third.
pub const REACH: f32 = 30.0;
/// Triangles per square: blades first, then two for a flower.
pub const BLADES: u32 = 22;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Cell { at: [i32; 3], /** block 0..13, sky 13..17, block light 17..21 */ info: u32 }

pub struct Grass {
    buf: wgpu::Buffer,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bind: wgpu::BindGroup,
    /// Squares of turf per section: x, y, z in 5 bits each, sky and block light in 4 each; and the block.
    turf: FxHashMap<SectionPos, Vec<(u32, u16)>>,
    grows: Vec<bool>,
    cells: Vec<Cell>,
    around: Option<IVec3>,
    dirty: bool,
}

impl Grass {
    pub fn new(gpu: &Gpu) -> Grass {
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("grass"), entries: &[crate::gpu::storage_entry(0, wgpu::ShaderStages::VERTEX)] });
        let buf = gpu.buffer("grass squares", (MAX_CELLS * 16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("grass"), layout: &layout, entries: &[crate::gpu::bind_buf(0, &buf)] });
        Grass { buf, layout, bind, turf: FxHashMap::default(), grows: Vec::new(), cells: Vec::with_capacity(MAX_CELLS), around: None, dirty: true }
    }
    pub fn materials(&mut self, m: &[MaterialGpu]) { self.grows.clear(); self.grows.extend(m.iter().map(|m| m.color_top[3] > 0.5 && m.params2[1] > 0.5)); self.dirty = true; }
    pub fn clear(&mut self) { self.turf.clear(); self.cells.clear(); self.dirty = true; }
    pub fn remove(&mut self, p: SectionPos) { if self.turf.remove(&p).is_some() { self.dirty = true; } }
    pub fn section(&mut self, m: &MeshOutput) {
        let mut list = self.turf.remove(&m.pos).unwrap_or_default();
        let had = !list.is_empty();
        list.clear();
        for q in &m.opaque[(m.face_start[2] as usize).min(m.opaque.len())..(m.face_start[3] as usize).min(m.opaque.len())] {
            let c = q.unpack_cube();
            if !self.grows.get(c.material as usize).copied().unwrap_or(false) { continue; }
            let (sky, blk) = c.light.iter().fold((0u32, 0u32), |a, l| (a.0 + (*l >> 4) as u32, a.1 + (*l & 15) as u32));
            let light = (sky / 4) << 15 | (blk / 4) << 19;
            for z in 0..c.h as u32 { for x in 0..c.w as u32 { list.push(((c.x as u32 + x) | (c.y as u32) << 5 | (c.z as u32 + z) << 10 | light, c.material)); } }
        }
        if !list.is_empty() || had { self.dirty = true; }
        if !list.is_empty() { self.turf.insert(m.pos, list); }
    }
    /// Pick the squares round the camera when it has moved or the ground has changed. Returns how many there are.
    pub fn update(&mut self, gpu: &Gpu, cam: Vec3) -> u32 {
        let here = (cam / 2.0).floor().as_ivec3();
        if !self.dirty && self.around == Some(here) { return self.cells.len() as u32; }
        self.around = Some(here); self.dirty = false;
        self.cells.clear();
        let r = REACH + 2.0;
        let (lo, hi) = (((cam - r) / 32.0).floor().as_ivec3(), ((cam + r) / 32.0).floor().as_ivec3());
        for z in lo.z..=hi.z { for y in lo.y..=hi.y { for x in lo.x..=hi.x {
            let Some(list) = self.turf.get(&SectionPos::new(x, y, z)) else { continue };
            for &(p, id) in list {
                let at = [x * 32 + (p & 31) as i32, y * 32 + (p >> 5 & 31) as i32 + 1, z * 32 + (p >> 10 & 31) as i32];
                let d = Vec3::new(at[0] as f32 + 0.5, at[1] as f32, at[2] as f32 + 0.5) - cam;
                if d.length_squared() > r * r || self.cells.len() >= MAX_CELLS { continue; }
                self.cells.push(Cell { at, info: id as u32 | (p >> 15 & 255) << 13 });
            }
        } } }
        if !self.cells.is_empty() { gpu.queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&self.cells)); }
        self.cells.len() as u32
    }
}
