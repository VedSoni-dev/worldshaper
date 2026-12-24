//! Coloured lamplight. The voxel light says how much block light reaches a cell but not its colour or where it comes from. This
//! keeps a 64 x 64 x 64 grid of 4 m cells (256 m, wrapped round the camera) saying, for every place, the colour of the lamps
//! near it, how much glow hangs in the air there, and the way to their middle. Shaders use it to tint block light, to light
//! relief and shine from the side the lamp is on, and to make the air round lamps glow (docs/build/renderer.md).
use crate::gpu::Gpu;
use crate::material::MaterialGpu;
use glam::Vec3;
use rustc_hash::FxHashMap;
use ws_types::{ColumnPos, SectionPos};
use ws_voxel::MeshOutput;

pub const CELLS: u32 = 64;
const CELL: f32 = 4.0;
/// Cells per section side; a section is one brick of the grid.
const BRICK: usize = 8;
const WINDOW: i32 = 8;
/// Lamps further than this do not count at a cell.
const REACH: f32 = 20.0;
/// Hue of block light where no lamp is known.
pub const WARM: [f32; 3] = [1.0, 0.62, 0.30];
/// Bricks computed per frame in the game loop.
const PER_FRAME: usize = 3;

#[derive(Clone, Copy)]
struct Lamp { at: Vec3, color: Vec3, power: f32 }

pub struct GlowMap {
    tint: wgpu::Texture,
    way: wgpu::Texture,
    pub(crate) tint_view: wgpu::TextureView,
    pub(crate) way_view: wgpu::TextureView,
    lamps: FxHashMap<SectionPos, Vec<Lamp>>,
    /// Which section each brick of the grid holds now, and whether it must be computed again.
    owner: Vec<Option<SectionPos>>,
    dirty: Vec<bool>,
    plain: Vec<bool>,
    center: Option<ColumnPos>,
    /// Emission per block id, from the material table.
    emit: Vec<[f32; 4]>,
    near: Vec<Lamp>,
}

#[inline] fn slot(p: SectionPos) -> usize { ((p.x & 7) + p.y * 8 + (p.z & 7) * 64) as usize }

impl GlowMap {
    pub fn new(gpu: &Gpu) -> GlowMap {
        let tex = |label: &str, format| gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: CELLS, height: CELLS, depth_or_array_layers: CELLS }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        let (tint, way) = (tex("lamp tint", wgpu::TextureFormat::Rgba8Unorm), tex("lamp way", wgpu::TextureFormat::Rgba16Float));
        GlowMap { tint_view: tint.create_view(&Default::default()), way_view: way.create_view(&Default::default()), tint, way, lamps: FxHashMap::default(), owner: vec![None; 512], dirty: vec![true; 512], plain: vec![false; 512], center: None, emit: Vec::new(), near: Vec::with_capacity(1024) }
    }
    pub const BYTES: u64 = (CELLS * CELLS * CELLS) as u64 * 12;

    pub fn materials(&mut self, m: &[MaterialGpu]) {
        self.emit.clear();
        self.emit.extend(m.iter().map(|m| { let e = m.emissive; let k = e[0].max(e[1]).max(e[2]); if k > 0.12 { [e[0] / k, e[1] / k, e[2] / k, k * if m.params2[2] == 1.0 { 0.35 } else { 1.0 }] } else { [0.0; 4] } }));
        self.dirty.fill(true);
    }
    pub fn clear(&mut self) { self.lamps.clear(); self.dirty.fill(true); }

    fn touch(&mut self, p: SectionPos) {
        for dz in -1..=1 { for dy in -1..=1 { for dx in -1..=1 {
            let q = SectionPos::new(p.x + dx, p.y + dy, p.z + dz);
            if (0..8).contains(&q.y) && self.owner[slot(q)] == Some(q) { self.dirty[slot(q)] = true; }
        } } }
    }
    pub fn remove(&mut self, p: SectionPos) { if self.lamps.remove(&p).is_some() { self.touch(p); } }

    /// Find what glows in a section mesh: faces of emitting blocks, gathered per 4 m cell.
    pub fn section(&mut self, m: &MeshOutput) {
        let mut cells: Vec<(u16, Vec3, Vec3, f32)> = Vec::new();
        let o = m.pos.origin();
        let mut put = |id: u16, at: Vec3, area: f32, emit: &[[f32; 4]]| {
            let Some(e) = emit.get(id as usize) else { return };
            if e[3] <= 0.0 { return; }
            let c = (at / CELL).floor().clamp(Vec3::ZERO, Vec3::splat(7.0));
            let key = c.x as u16 | (c.y as u16) << 3 | (c.z as u16) << 6;
            let w = e[3] * area.min(6.0);
            let col = Vec3::new(e[0], e[1], e[2]);
            match cells.iter_mut().find(|k| k.0 == key) { Some(k) => { k.1 += at * w; k.2 += col * w; k.3 += w; } None => cells.push((key, at * w, col * w, w)) }
        };
        for list in [&m.opaque, &m.cutout, &m.translucent, &m.water] {
            for q in list.iter() {
                if q.0[0] >> 31 == 0 {
                    let c = q.unpack_cube();
                    if self.emit.get(c.material as usize).is_none_or(|e| e[3] <= 0.0) { continue; }
                    let (w, h) = (c.w as f32, c.h as f32);
                    let at = Vec3::new(c.x as f32, c.y as f32, c.z as f32) + match c.face { 0 | 1 => Vec3::new(0.5, h * 0.5, w * 0.5), 2 | 3 => Vec3::new(w * 0.5, 0.5, h * 0.5), _ => Vec3::new(w * 0.5, h * 0.5, 0.5) };
                    put(c.material, at, w * h, &self.emit);
                } else {
                    let id = ((q.0[2] >> 18) & 0x1FFF) as u16;
                    if self.emit.get(id as usize).is_none_or(|e| e[3] <= 0.0) { continue; }
                    let f = |s: u32| ((q.0[0] >> s & 1023) as f32 - 64.0) / 16.0;
                    put(id, Vec3::new(f(0), f(10), f(20)).clamp(Vec3::ZERO, Vec3::splat(31.9)), 0.35, &self.emit);
                }
            }
        }
        let had = self.lamps.remove(&m.pos).is_some();
        if cells.is_empty() { if had { self.touch(m.pos); } return; }
        let org = Vec3::new(o.x as f32, o.y as f32, o.z as f32);
        self.lamps.insert(m.pos, cells.into_iter().map(|(_, at, c, w)| Lamp { at: org + at / w, color: c / w, power: w }).collect());
        self.touch(m.pos);
    }

    /// Keep the grid round the camera and compute what changed, at most a few bricks a frame (`all` = everything now).
    pub fn update(&mut self, gpu: &Gpu, cam: ColumnPos, all: bool) {
        if self.center != Some(cam) {
            self.center = Some(cam);
            for z in 0..WINDOW { for x in 0..WINDOW { for y in 0..8 {
                // the section nearest the camera among those that share this place in the grid
                let near = |c: i32, i: i32| c - WINDOW / 2 + (i - (c - WINDOW / 2)).rem_euclid(WINDOW);
                let p = SectionPos::new(near(cam.x, x), y, near(cam.z, z));
                let s = slot(p);
                if self.owner[s] != Some(p) { self.owner[s] = Some(p); self.dirty[s] = true; }
            } } }
        }
        let mut done = 0;
        for s in 0..512 {
            if !self.dirty[s] { continue; }
            let Some(p) = self.owner[s] else { continue };
            self.dirty[s] = false;
            self.near.clear();
            for dz in -1..=1 { for dy in -1..=1 { for dx in -1..=1 { if let Some(l) = self.lamps.get(&SectionPos::new(p.x + dx, p.y + dy, p.z + dz)) { self.near.extend_from_slice(l); } } } }
            if self.near.is_empty() { if self.plain[s] { continue; } self.plain[s] = true; } else { self.plain[s] = false; done += 1; }
            self.brick(gpu, p);
            if !all && done >= PER_FRAME { break; }
        }
    }

    fn brick(&self, gpu: &Gpu, p: SectionPos) {
        const N: usize = BRICK * BRICK * BRICK;
        let mut tint = [0u8; N * 4];
        let mut way = [0u16; N * 4];
        let o = p.origin();
        for i in 0..N {
            let (x, y, z) = (i % BRICK, i / BRICK % BRICK, i / (BRICK * BRICK));
            let at = Vec3::new(o.x as f32 + (x as f32 + 0.5) * CELL, o.y as f32 + (y as f32 + 0.5) * CELL, o.z as f32 + (z as f32 + 0.5) * CELL);
            let (mut col, mut mid, mut sum, mut glow) = (Vec3::from(WARM) * 1.0e-5, Vec3::ZERO, 1.0e-5f32, 0.0f32);
            for l in &self.near {
                let d2 = l.at.distance_squared(at);
                if d2 > REACH * REACH { continue; }
                let fade = 1.0 - d2 / (REACH * REACH);
                let w = l.power.sqrt() * fade * fade / ((6.0 + d2) * (6.0 + d2));
                col += l.color * w; mid += (l.at - at) * w; sum += w;
                glow += l.power.min(12.0) * fade * fade / (14.0 + d2);
            }
            let c = col / sum; let c = c / c.max_element().max(1.0e-3); let v = mid / sum;
            for (k, x) in [c.x, c.y, c.z, (glow * 0.8).min(1.0)].into_iter().enumerate() { tint[i * 4 + k] = (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; }
            for (k, x) in [v.x, v.y, v.z, 0.0].into_iter().enumerate() { way[i * 4 + k] = half(x); }
        }
        let at = wgpu::Origin3d { x: (p.x & 7) as u32 * 8, y: p.y as u32 * 8, z: (p.z & 7) as u32 * 8 };
        let put = |tex: &wgpu::Texture, data: &[u8], bpp: u32| gpu.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: at, aspect: wgpu::TextureAspect::All }, data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8 * bpp), rows_per_image: Some(8) }, wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 8 });
        put(&self.tint, &tint, 4);
        put(&self.way, bytemuck::cast_slice(&way), 8);
    }
}

/// f32 to IEEE half, for values that are small and finite.
fn half(x: f32) -> u16 {
    let b = x.to_bits(); let s = (b >> 16) & 0x8000; let e = ((b >> 23) & 255) as i32 - 112;
    if e <= 0 { return s as u16; }
    if e >= 31 { return (s | 0x7BFF) as u16; }
    (s | (e as u32) << 10 | (b >> 13) & 0x3FF) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halves_are_right() { for (x, h) in [(0.0f32, 0u16), (1.0, 0x3C00), (-2.0, 0xC000), (0.5, 0x3800), (20.0, 0x4D00)] { assert_eq!(half(x), h); } }
    #[test]
    fn grid_slots_are_unique_in_the_window() {
        let mut seen = std::collections::HashSet::new();
        for x in -3..5 { for z in 12..20 { for y in 0..8 { assert!(seen.insert(slot(SectionPos::new(x, y, z)))); } } }
        assert_eq!(seen.len(), 512);
    }
}
