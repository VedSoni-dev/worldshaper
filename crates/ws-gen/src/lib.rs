//! World generation: pure functions of (settings, registry, position). Callable from any thread.
use std::sync::Arc; use ws_types::*; use ws_voxel::{Column, LodTile};
#[derive(Clone, Copy, Debug)] pub struct Surface { /** y of the top solid block */ pub y: i32, pub biome: u8, pub top: BlockId, pub water: bool, pub canopy: u8 }
#[derive(Clone, Debug)] pub struct Landmark { pub key: Sym, pub name: String, pub at: BlockPos, pub r: u16 }
pub struct Generator { pub settings: WorldSettings, pub reg: Arc<Registry> }
impl Generator {
    pub fn new(settings: &WorldSettings, reg: Arc<Registry>) -> Self { Generator { settings: settings.clone(), reg } }
    /// Blocks, biomes, height and own light. Never depends on neighbours having been generated.
    pub fn column(&self, pos: ColumnPos) -> Column { Column::empty(pos) }
    pub fn surface(&self, _x: i32, _z: i32) -> Surface { Surface { y: 96, biome: 0, top: BlockId::AIR, water: false, canopy: 0 } }
    pub fn lod_tile(&self, pos: ColumnPos) -> LodTile { LodTile { pos, height: [96; 256], top: [BlockId::AIR; 256], canopy: [0; 256], water: [0; 8] } }
    /// Named places within r blocks: the authored valley plus generated structures.
    pub fn landmarks(&self, _x: i32, _z: i32, _r: i32) -> Vec<Landmark> { vec![] }
    /// Where a new player stands (feet) and which way they face.
    pub fn spawn(&self) -> (BlockPos, f32) { (BlockPos::new(0, 97, 0), 0.0) }
}
