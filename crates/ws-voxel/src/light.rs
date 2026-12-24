//! Light: one byte per voxel, sky in the high nibble, block light in the low nibble. Deterministic; runs in the sim.
#[derive(Clone, Debug, Default)] pub struct LightSection { uniform: u8 }
impl LightSection {
    pub fn uniform(v: u8) -> Self { LightSection { uniform: v } }
    #[inline] pub fn sky(&self, i: usize) -> u8 { self.raw(i) >> 4 }
    #[inline] pub fn block(&self, i: usize) -> u8 { self.raw(i) & 15 }
    #[inline] pub fn raw(&self, _i: usize) -> u8 { self.uniform }
    pub fn set_raw(&mut self, _i: usize, _v: u8) { todo!() }
}
