//! Worlds and creations on disk: listing, thumbnails, import, export, fork, rename, trash.
//! Every disk operation runs on a short-lived `ws-io` thread; the main thread only receives results.
use crate::platform::{self, Qos};
use crate::simthread::guarded;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::path::{Path, PathBuf};
use ws_save::{Thumb, WorldMeta};
use ws_types::*;

pub enum ShelfMsg {
    Worlds(Vec<WorldMeta>),
    Thumb(String, Thumb),
    Creations(Vec<Creation>),
    Presets(Vec<(String, WorldSettings)>),
    /// The file's card was read and looks like a world; the full check is running.
    ImportRead { file: PathBuf },
    /// `read` = the card could be read (the failure, if any, came from the full check).
    Imported { file: PathBuf, read: bool, result: Result<WorldMeta, String> },
    CreationImported(Result<Creation, String>),
    /// A finished operation the player should hear about: (message, ok).
    Note(String, bool),
}

pub struct Shelf { tx: Sender<ShelfMsg>, pub rx: Receiver<ShelfMsg>, pub worlds: Vec<WorldMeta>, pub creations: Vec<Creation>, /** the world list has been read at least once */ pub listed: bool }

impl Default for Shelf { fn default() -> Self { Self::new() } }
impl Shelf {
    pub fn new() -> Shelf { let (tx, rx) = unbounded(); Shelf { tx, rx, worlds: Vec::new(), creations: Vec::new(), listed: false } }

    fn io(&self, f: impl FnOnce(&Sender<ShelfMsg>) + Send + 'static) {
        let tx = self.tx.clone();
        platform::spawn("ws-io", Qos::Utility, move || f(&tx));
    }
    /// Re-read the world list, newest first, and any thumbnails not in `have`.
    pub fn refresh_worlds(&self, have: Vec<String>) {
        self.io(move |tx| {
            let mut worlds = std::panic::catch_unwind(ws_save::list).unwrap_or_default();
            worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.id.cmp(&b.id)));
            let ids: Vec<String> = worlds.iter().map(|w| w.id.clone()).collect();
            let _ = tx.send(ShelfMsg::Worlds(worlds));
            for id in ids {
                if have.contains(&id) { continue; }
                if let Ok(Some(t)) = std::panic::catch_unwind(|| ws_save::thumb(&id)) && t.len() == ws_save::THUMB_W * ws_save::THUMB_H * 4 { let _ = tx.send(ShelfMsg::Thumb(id, t)); }
            }
        });
    }
    pub fn refresh_creations(&self) {
        self.io(|tx| { let _ = tx.send(ShelfMsg::Creations(std::panic::catch_unwind(ws_save::library).unwrap_or_default())); });
    }
    pub fn refresh_presets(&self) {
        self.io(|tx| { let _ = tx.send(ShelfMsg::Presets(std::panic::catch_unwind(ws_save::presets).unwrap_or_default())); });
    }
    pub fn save_preset(&self, name: String, settings: WorldSettings) {
        self.io(move |tx| {
            if let Err(e) = guarded("Could not keep that bundle", || ws_save::save_preset(&name, &settings)) { let _ = tx.send(ShelfMsg::Note(e, false)); }
            let _ = tx.send(ShelfMsg::Presets(std::panic::catch_unwind(ws_save::presets).unwrap_or_default()));
        });
    }
    pub fn import(&self, file: PathBuf) {
        self.io(move |tx| {
            match platform::document_kind(&file) {
                Some("wscreation") => {
                    let r = guarded("This creation could not be read", || ws_save::import_creation(&file))
                        .and_then(|c| guarded("This creation could not be saved", || ws_save::library_add(&c)).map(|_| c));
                    let _ = tx.send(ShelfMsg::CreationImported(r));
                }
                _ => {
                    // Card first (reads under 1 MB), then the full validation into a new copy.
                    if let Err(e) = guarded("This file could not be read", || ws_save::import_preview(&file)) { let _ = tx.send(ShelfMsg::Imported { file, read: false, result: Err(e) }); return; }
                    let _ = tx.send(ShelfMsg::ImportRead { file: file.clone() });
                    let result = guarded("This world could not be imported", || ws_save::import(&file));
                    let _ = tx.send(ShelfMsg::Imported { file, read: true, result });
                }
            }
        });
    }
    pub fn export(&self, id: String, to: PathBuf) {
        self.io(move |tx| {
            let r = guarded("Could not export", || ws_save::export(&id, &to));
            let _ = tx.send(match r { Ok(n) => ShelfMsg::Note(format!("Exported {} ({})", file_name(&to), size_text(n)), true), Err(e) => ShelfMsg::Note(e, false) });
        });
    }
    pub fn fork(&self, id: String, name: String) {
        self.io(move |tx| {
            let r = guarded("Could not fork", || ws_save::fork(&id, &name));
            let _ = tx.send(match r { Ok(m) => ShelfMsg::Note(format!("Forked as {}", m.name), true), Err(e) => ShelfMsg::Note(e, false) });
            let _ = tx.send(ShelfMsg::Worlds(sorted_worlds()));
        });
    }
    pub fn rename(&self, id: String, name: String) {
        self.io(move |tx| {
            if let Err(e) = guarded("Could not rename", || ws_save::rename(&id, &name)) { let _ = tx.send(ShelfMsg::Note(e, false)); }
            let _ = tx.send(ShelfMsg::Worlds(sorted_worlds()));
        });
    }
    pub fn trash(&self, id: String) {
        self.io(move |tx| {
            let _ = tx.send(match guarded(ws_ui::os_str!("Could not move the world to the Trash", "Could not move the world to the Recycle Bin"), || ws_save::trash(&id)) { Ok(()) => ShelfMsg::Note(ws_ui::os_str!("Moved to the Trash", "Moved to the Recycle Bin").into(), true), Err(e) => ShelfMsg::Note(e, false) });
            let _ = tx.send(ShelfMsg::Worlds(sorted_worlds()));
        });
    }
    pub fn save_creation(&self, c: Creation) {
        self.io(move |tx| {
            let name = c.name().to_string();
            let _ = tx.send(match guarded("Could not save the creation", || ws_save::library_add(&c)) { Ok(()) => ShelfMsg::Note(format!("{name} saved to Creations"), true), Err(e) => ShelfMsg::Note(e, false) });
            let _ = tx.send(ShelfMsg::Creations(std::panic::catch_unwind(ws_save::library).unwrap_or_default()));
        });
    }
    pub fn delete_creation(&self, t: Thing) {
        self.io(move |tx| {
            if let Err(e) = guarded("Could not delete the creation", || ws_save::library_remove(t)) { let _ = tx.send(ShelfMsg::Note(e, false)); }
            let _ = tx.send(ShelfMsg::Creations(std::panic::catch_unwind(ws_save::library).unwrap_or_default()));
        });
    }
    pub fn export_creation(&self, c: Creation, to: PathBuf) {
        self.io(move |tx| {
            let _ = tx.send(match guarded("Could not export the creation", || ws_save::export_creation(&c, &to)) { Ok(()) => ShelfMsg::Note(format!("Exported {}", file_name(&to)), true), Err(e) => ShelfMsg::Note(e, false) });
        });
    }
    pub fn world(&self, id: &str) -> Option<&WorldMeta> { self.worlds.iter().find(|w| w.id == id) }
    pub fn creation(&self, t: Thing) -> Option<&Creation> { self.creations.iter().find(|c| c.thing() == t) }
}

fn sorted_worlds() -> Vec<WorldMeta> {
    let mut worlds = std::panic::catch_unwind(ws_save::list).unwrap_or_default();
    worlds.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.id.cmp(&b.id)));
    worlds
}
pub fn file_name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
pub fn size_text(bytes: u64) -> String {
    if bytes >= 1 << 20 { format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64) } else { format!("{} KB", bytes.div_ceil(1024)) }
}
/// A file name that is safe on disk, from a world or creation name.
pub fn safe_file_name(name: &str, fallback: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(48).collect();
    let s = s.trim();
    if s.is_empty() { fallback.to_string() } else { s.to_string() }
}
/// Find a creation among everything a world's registry holds.
pub fn creation_in(reg: &Registry, t: Thing) -> Option<Creation> {
    match t.kind {
        ThingKind::Block => reg.block_by_key(t.key).cloned().map(Creation::Block),
        ThingKind::Item => reg.item(t.key).cloned().map(Creation::Item),
        ThingKind::Creature => reg.species(t.key).cloned().map(Creation::Species),
        ThingKind::Spell => reg.spell(t.key).cloned().map(Creation::Spell),
        ThingKind::Building => reg.structure(t.key).cloned().map(Creation::Building),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_names_never_carry_path_parts() {
        assert_eq!(safe_file_name("../../etc/passwd", "World"), "etcpasswd");
        assert_eq!(safe_file_name("  Hollow Vale  ", "World"), "Hollow Vale");
        assert_eq!(safe_file_name("///", "World"), "World");
        assert_eq!(size_text(1500), "2 KB");
    }
}
