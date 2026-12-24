//! 32^3 palette-compressed section.
use ws_types::*;
/// Shared as `Arc<Section>`; writers use `Arc::make_mut`.
#[derive(Clone, Debug, Default)] pub struct Section { uniform: Cell }
impl Section {
    pub fn uniform(c: Cell) -> Self { Section { uniform: c } }
    /// Build from all 32768 cells in `local_index` order.
    pub fn from_cells(_c: &[Cell]) -> Self { todo!() }
    #[inline] pub fn get(&self, _i: usize) -> Cell { self.uniform }
    /// Returns the old cell.
    pub fn set(&mut self, _i: usize, _c: Cell) -> Cell { todo!() }
    pub fn is_uniform(&self) -> Option<Cell> { Some(self.uniform) }
    /// Every distinct cell with its count.
    pub fn palette(&self) -> impl Iterator<Item = (Cell, u32)> + '_ { std::iter::once((self.uniform, SECTION_VOLUME as u32)) }
    pub fn count(&self, b: BlockId) -> u32 { self.palette().filter(|p| p.0.block() == b).map(|p| p.1).sum() }
    pub fn unpack(&self, out: &mut [Cell]) { out.fill(self.uniform) }
    /// Compact bytes for saving. `decode` must survive arbitrary hostile input.
    pub fn encode(&self, _out: &mut Vec<u8>) { todo!() }
    pub fn decode(_b: &[u8]) -> Option<Section> { todo!() }
    pub fn heap_bytes(&self) -> usize { 0 }
}
