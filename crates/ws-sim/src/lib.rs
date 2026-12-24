//! The deterministic 20 TPS simulation. Nothing in here reads a clock, a file or the network.
use std::sync::Arc; use ws_save_parts::*; use ws_types::*; use ws_voxel::{Column, LightSection, Section};
pub mod ws_save_parts { /// Same shape as ws_save::WorldParts without depending on ws-save.
    #[derive(Default, Clone)] pub struct SimParts { pub settings: ws_types::WorldSettings, pub tick: u64, pub creations: Vec<(u16, ws_types::Creation)>, pub laws: Vec<ws_types::Law>, pub history: Vec<ws_types::HistoryEntry>, pub state: Vec<(String, Vec<u8>)> } }
/// Section changed: remesh it. Lossless.
pub enum VoxelEvent { Section { pos: SectionPos, blocks: Arc<Section>, light: Arc<LightSection>, version: u32, /** edited by hand nearby: remesh first */ urgent: bool }, ColumnGone(ColumnPos) }
pub struct World {}
impl World {
    pub fn new(_settings: WorldSettings, _profile: &PlayerProfile) -> World { World {} }
    pub fn load(_p: SimParts) -> Result<World, String> { Ok(World {}) }
    /// State blobs, laws, history. Sections come from `take_dirty`.
    pub fn save(&self) -> SimParts { SimParts::default() }
    /// Sections edited since the last call (never pristine generated ones).
    pub fn take_dirty(&mut self) -> Vec<(SectionPos, Arc<Section>)> { vec![] }
    /// Columns the sim wants, nearest first; the caller generates them (applying saved sections) and hands them in.
    pub fn wanted(&self, _out: &mut Vec<ColumnPos>) {}
    pub fn provide(&mut self, _c: Column) {}
    /// False while a column inside R_BLOCK is missing: do not tick, wait (determinism).
    pub fn ready(&self) -> bool { true }
    pub fn tick(&mut self, _cmds: &[Command]) {}
    pub fn snapshot(&self, _out: &mut Snapshot) {}
    pub fn voxel_events(&mut self, _out: &mut Vec<VoxelEvent>) {}
    pub fn render_events(&mut self, _out: &mut Vec<RenderEvent>) {}
    pub fn registry(&self) -> &Arc<Registry> { todo!() }
    pub fn settings(&self) -> &WorldSettings { todo!() }
    pub fn state_hash(&self) -> u64 { 0 }
    pub fn signature(&self) -> ws_law::Signature { Default::default() }
}
