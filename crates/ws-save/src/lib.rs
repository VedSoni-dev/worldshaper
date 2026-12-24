//! World folders, autosave, .world and .wscreation files. Design: docs/design/world-format.md, notes: docs/build/save.md.
//!
//! Nothing here is ever given the AI key, and no file this crate writes contains a path, a user name or app settings.
use std::path::{Path, PathBuf}; use serde::{Deserialize, Serialize}; use ws_types::*;
mod creations; mod fsx; #[cfg(windows)] mod platform_windows; mod model; mod pc; mod region; mod settings; mod share; mod store; mod text; mod wsfile;
#[cfg(test)] mod tests;
pub use store::Store;
pub use text::sanitize;

/// Everything about a world except voxels. The sim produces and consumes it.
#[derive(Clone, Default, Serialize, Deserialize)] pub struct WorldParts { pub settings: WorldSettings, pub tick: u64, pub creations: Vec<(u16, Creation)>, pub laws: Vec<Law>, pub history: Vec<HistoryEntry>, /** opaque postcard blobs by name; each owner validates its own on load */ pub state: Vec<(String, Vec<u8>)> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)] pub struct WorldMeta { pub id: String, pub name: String, pub created: u64, pub last_played: u64, pub play_ticks: u64, pub day: u32, pub laws: u32, pub mode: GameMode, pub bytes: u64, pub forked_from: Option<String>, pub lineage: Vec<String> }
pub const THUMB_W: usize = 384; pub const THUMB_H: usize = 216;
/// RGBA8, THUMB_W x THUMB_H.
pub type Thumb = Vec<u8>;
#[derive(Debug, thiserror::Error)] pub enum SaveError {
    #[error("{0}")] Io(#[from] std::io::Error),
    /// The text is always one of our own sentences, never a string taken from the file.
    #[error("This file is damaged or not a Worldshaper file: {0}")] Bad(String),
    #[error("This file is too large")] TooBig, #[error("This file was made by a newer version")] Newer,
    #[error("This world is already open")] AlreadyOpen, #[error("That world is not here any more")] NotFound,
}
pub(crate) fn bad(what: &'static str) -> SaveError { SaveError::Bad(what.to_string()) }
/// What the save thread last did. Show `Failed` to the player; it retries by itself every 5 s and keeps every edit meanwhile.
#[derive(Clone, Debug, PartialEq, Default)] pub enum SaveStatus { #[default] Idle, Saving, Saved { tick: u64, ms: f32, bytes: u64 }, Failed(String) }
/// Repairs made while opening or reading a world.
#[derive(Clone, Debug, PartialEq)] pub enum Notice {
    /// The newest save was unreadable; the one before it (at most 30 s older) was loaded.
    RestoredPreviousSave,
    /// A stored section was unreadable; `Store::section` answered None so it regrows from the seed. Worth a History entry.
    SectionLost(SectionPos),
    /// Creations, laws or history entries that no longer validate were left out.
    ItemsDropped(u32),
    /// Shipped block ids changed since this world was saved; it was rewritten and the old folder kept in `backups/`.
    ContentUpdated,
}
/// What the import sheet shows before anything is imported.
#[derive(Clone, Debug)] pub struct ImportPreview { pub meta: WorldMeta, pub author: String, pub headlines: Vec<String>, pub thumb: Thumb }

/// ~/Library/Application Support/Worldshaper, or $WORLDSHAPER_HOME.
pub fn home() -> PathBuf { fsx::home() }
/// Every world, most recently played first. A world whose files cannot be read is listed as "Damaged world".
pub fn list() -> Vec<WorldMeta> { share::list_in(&home()) }
/// The world's picture, or a soft gradient made from its seed when it has none yet.
pub fn thumb(id: &str) -> Option<Thumb> { share::thumb_in(&home(), id) }
pub fn rename(id: &str, name: &str) -> Result<(), SaveError> { share::rename_in(&home(), id, name) }
/// Moves to the Trash, never deletes outright. Refused while the world is open.
pub fn trash(id: &str) -> Result<(), SaveError> { share::trash_in(&home(), id) }
/// Works on an open world too (its last queued checkpoint is waited for). Empty name = "<name> (fork)".
pub fn fork(id: &str, name: &str) -> Result<WorldMeta, SaveError> { share::fork_in(&home(), id, name) }
/// Writes the last checkpoint. Call `Store::save` first if the world is open; this waits for it. Returns the file size.
/// The same checkpoint always gives the same bytes. Blocks: call it from a job thread.
pub fn export(id: &str, to: &Path) -> Result<u64, SaveError> { share::export_in(&home(), id, to) }
/// Untrusted. Validates everything; always becomes a new forked world.
pub fn import(from: &Path) -> Result<WorldMeta, SaveError> { share::import_in(&home(), from) }
/// Untrusted. Card and picture only; reads under 1 MB whatever the file size.
pub fn import_preview(from: &Path) -> Result<ImportPreview, SaveError> { share::preview(from) }
/// True when a content update kept an older copy of this world.
pub fn has_backup(id: &str) -> bool { share::has_backup_in(&home(), id) }
/// Put the kept copy back; the current folder goes to the Trash.
pub fn restore_backup(id: &str) -> Result<(), SaveError> { share::restore_backup_in(&home(), id) }
pub fn library() -> Vec<Creation> { creations::library_in(&home()) }
pub fn library_add(c: &Creation) -> Result<(), SaveError> { creations::library_add_in(&home(), std::slice::from_ref(c)) }
/// With the definitions it depends on (at most 32, the creation first).
pub fn library_add_with(defs: &[Creation]) -> Result<(), SaveError> { creations::library_add_in(&home(), defs) }
/// A saved creation and what it depends on.
pub fn library_get(t: Thing) -> Option<Vec<Creation>> { creations::library_get_in(&home(), t) }
pub fn library_remove(t: Thing) -> Result<(), SaveError> { creations::library_remove_in(&home(), t) }
pub fn export_creation(c: &Creation, to: &Path) -> Result<(), SaveError> { creations::export_in(&home(), std::slice::from_ref(c), to) }
pub fn export_creations(defs: &[Creation], to: &Path) -> Result<(), SaveError> { creations::export_in(&home(), defs, to) }
/// Untrusted. Validated against shipped content; hand the result to the sim as `Command::Import`, which validates against the world.
pub fn import_creation(from: &Path) -> Result<Creation, SaveError> { creations::import(from)?.into_iter().next().ok_or_else(|| bad("this creation file is empty")) }
pub fn import_creations(from: &Path) -> Result<Vec<Creation>, SaveError> { creations::import(from) }
pub fn load_settings() -> AppSettings { settings::load_cached(&home()) }
/// Returns at once; the file is written 0.5 s after the last change. Call `flush_settings` before quitting.
pub fn save_settings(s: &AppSettings) { settings::save_later(home(), s) }
pub fn flush_settings() { settings::flush() }
pub fn presets() -> Vec<(String, WorldSettings)> { settings::presets_in(&home()) }
pub fn save_preset(name: &str, s: &WorldSettings) -> Result<(), SaveError> { Ok(settings::save_preset_in(&home(), name, s)?) }
pub fn delete_preset(name: &str) -> Result<(), SaveError> { Ok(settings::delete_preset_in(&home(), name)?) }
