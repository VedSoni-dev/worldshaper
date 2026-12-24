//! World folders, autosave, .world and .wscreation files. Design: docs/design/world-format.md.
use std::{path::{Path, PathBuf}, sync::Arc}; use serde::{Deserialize, Serialize}; use ws_types::*; use ws_voxel::Section;
/// Everything about a world except voxels. The sim produces and consumes it.
#[derive(Clone, Default, Serialize, Deserialize)] pub struct WorldParts { pub settings: WorldSettings, pub tick: u64, pub creations: Vec<(u16, Creation)>, pub laws: Vec<Law>, pub history: Vec<HistoryEntry>, /** opaque postcard blobs by name; each owner validates its own on load */ pub state: Vec<(String, Vec<u8>)> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)] pub struct WorldMeta { pub id: String, pub name: String, pub created: u64, pub last_played: u64, pub play_ticks: u64, pub day: u32, pub laws: u32, pub mode: GameMode, pub bytes: u64, pub forked_from: Option<String>, pub lineage: Vec<String> }
pub const THUMB_W: usize = 384; pub const THUMB_H: usize = 216;
/// RGBA8, THUMB_W x THUMB_H.
pub type Thumb = Vec<u8>;
#[derive(Debug, thiserror::Error)] pub enum SaveError { #[error("{0}")] Io(#[from] std::io::Error), #[error("This file is damaged or not a Worldshaper file: {0}")] Bad(String), #[error("This file is too large")] TooBig, #[error("This file was made by a newer version")] Newer }
/// ~/Library/Application Support/Worldshaper, or $WORLDSHAPER_HOME.
pub fn home() -> PathBuf { PathBuf::new() }
/// An open world folder. Thread-safe; writes happen on its own save thread.
pub struct Store {}
impl Store {
    pub fn create(_name: &str, _parts: &WorldParts) -> Result<Store, SaveError> { todo!() }
    pub fn open(_id: &str) -> Result<(Store, WorldParts), SaveError> { todo!() }
    pub fn meta(&self) -> WorldMeta { todo!() }
    /// Only edited sections are stored.
    pub fn section(&self, _p: SectionPos) -> Option<Arc<Section>> { None }
    pub fn has_column(&self, _c: ColumnPos) -> bool { false }
    /// Queue an atomic checkpoint. Never blocks. False = still busy with the last one, try later.
    pub fn save(&self, _parts: WorldParts, _dirty: Vec<(SectionPos, Arc<Section>)>, _thumb: Option<Thumb>) -> bool { false }
    /// Wait for queued writes (quit only).
    pub fn flush(&self) {}
}
pub fn list() -> Vec<WorldMeta> { vec![] }
pub fn thumb(_id: &str) -> Option<Thumb> { None }
pub fn rename(_id: &str, _name: &str) -> Result<(), SaveError> { todo!() }
/// Moves to the Trash, never deletes outright.
pub fn trash(_id: &str) -> Result<(), SaveError> { todo!() }
pub fn fork(_id: &str, _name: &str) -> Result<WorldMeta, SaveError> { todo!() }
pub fn export(_id: &str, _to: &Path) -> Result<u64, SaveError> { todo!() }
/// Untrusted. Validates everything; always becomes a new forked world.
pub fn import(_from: &Path) -> Result<WorldMeta, SaveError> { todo!() }
pub fn library() -> Vec<Creation> { vec![] }
pub fn library_add(_c: &Creation) -> Result<(), SaveError> { todo!() }
pub fn library_remove(_t: Thing) -> Result<(), SaveError> { todo!() }
pub fn export_creation(_c: &Creation, _to: &Path) -> Result<(), SaveError> { todo!() }
pub fn import_creation(_from: &Path) -> Result<Creation, SaveError> { todo!() }
pub fn load_settings() -> AppSettings { AppSettings::default() }
pub fn save_settings(_s: &AppSettings) {}
