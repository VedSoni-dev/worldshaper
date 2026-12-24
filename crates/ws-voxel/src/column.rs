use crate::{LightSection, Section}; use std::sync::Arc; use ws_types::*;
/// 32x32x256 blocks. `biomes` indexes Registry::biomes; `height` = y of the highest non-air cell + 1. Both indexed x | z << 5.
#[derive(Clone)] pub struct Column { pub pos: ColumnPos, pub sections: [Arc<Section>; 8], pub light: [Arc<LightSection>; 8], pub biomes: Arc<[u8; 1024]>, pub height: Box<[u16; 1024]> }
impl Column {
    pub fn empty(pos: ColumnPos) -> Self { Column { pos, sections: std::array::from_fn(|_| Arc::new(Section::default())), light: std::array::from_fn(|_| Arc::new(LightSection::uniform(0xF0))), biomes: Arc::new([0; 1024]), height: Box::new([0; 1024]) } }
    #[inline] pub fn get(&self, p: BlockPos) -> Cell { if p.in_height() { self.sections[(p.y >> 5) as usize].get(p.local()) } else { Cell::AIR } }
    pub fn recompute_height(&mut self) { todo!() }
    /// Light from this column's own blocks only. Pure. Borders are stitched by the sim when columns meet.
    pub fn light_alone(&mut self, _reg: &Registry) { todo!() }
}
/// Distant terrain, 2 m cells, 16x16 per column.
#[derive(Clone, Debug)] pub struct LodTile { pub pos: ColumnPos, pub height: [u8; 256], pub top: [BlockId; 256], pub canopy: [u8; 256], pub water: [u32; 8] }
