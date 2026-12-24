//! Which green grows where. The snapshot tints living things for the biome the player stands in; this keeps the tint of every 16 m
//! square within 512 m (a 64 x 64 texture, wrapped round the camera) so grass and leaves change across a border and not with the
//! player. Fed by `Renderer::biomes`; squares nobody described use the snapshot's tint. A law or a season that recolours all
//! growing things overrules it (`GlobalsData::land` z = 0).
use crate::gpu::Gpu;
use glam::Vec3;
use ws_types::{ColumnPos, Registry};

pub const SIDE: u32 = 64;
/// Tint 1.0 is stored as this share of the byte range, so tints up to 3 fit.
const ONE: f32 = 1.0 / 3.0;

pub struct Land { tex: wgpu::Texture, pub(crate) view: wgpu::TextureView, tint: Vec<Vec3>, pub any: bool }

impl Land {
    pub fn new(gpu: &Gpu) -> Land {
        let tex = gpu.texture("land tints", SIDE, SIDE, 1, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let mut l = Land { tex, view, tint: Vec::new(), any: false };
        l.clear(gpu);
        l
    }
    pub fn registry(&mut self, reg: &Registry) { self.tint.clear(); self.tint.extend(reg.biomes.iter().map(|b| crate::sky::grass_shift(b.grass_tint))); }
    pub fn clear(&mut self, gpu: &Gpu) { self.any = false; self.write(gpu, 0, 0, SIDE, &vec![0u8; (SIDE * SIDE * 4) as usize]); }
    fn write(&self, gpu: &Gpu, x: u32, y: u32, side: u32, data: &[u8]) {
        gpu.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &self.tex, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) }, wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 });
    }
    /// Biome ids of the four quarters of a column: (-x -z), (+x -z), (-x +z), (+x +z).
    pub fn column(&mut self, gpu: &Gpu, pos: ColumnPos, ids: [u8; 4]) {
        let mut d = [0u8; 16];
        for (i, id) in ids.iter().enumerate() {
            let Some(t) = self.tint.get(*id as usize) else { continue };
            let c = (*t * ONE).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            d[i * 4..i * 4 + 4].copy_from_slice(&[(c.x + 0.5) as u8, (c.y + 0.5) as u8, (c.z + 0.5) as u8, 255]);
        }
        self.any = true;
        self.write(gpu, (pos.x.rem_euclid(32) * 2) as u32, (pos.z.rem_euclid(32) * 2) as u32, 2, &d);
    }
}
