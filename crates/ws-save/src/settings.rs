//! App settings (`settings.ron`) and world-option presets (`presets/*.ron`). Per Mac, never part of a world.
use crate::{fsx, store::lock, text::sanitize};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, sync::{Condvar, Mutex}, time::{Duration, Instant}};
use ws_types::*;

#[derive(Serialize, Deserialize)] #[serde(default)]
struct SettingsFile { version: u32, settings: AppSettings }
impl Default for SettingsFile { fn default() -> Self { SettingsFile { version: 1, settings: AppSettings::default() } } }
const MAX_FILE: u64 = 256 << 10;

/// Every value into its legal range. Called on load and on save.
pub fn clamp(s: &mut AppSettings) {
    s.view_chunks = s.view_chunks.clamp(4, 16);
    if s.fps_cap != 0 { s.fps_cap = s.fps_cap.clamp(30, 240); }
    s.background_fps = s.background_fps.clamp(1, 60); s.fov = s.fov.clamp(50, 110); s.render_scale_pct = s.render_scale_pct.clamp(50, 200);
    s.brightness_pct = s.brightness_pct.min(100); s.particles_pct = s.particles_pct.min(200); s.mouse_sensitivity_pct = s.mouse_sensitivity_pct.clamp(10, 400);
    for v in [&mut s.vol_master, &mut s.vol_music, &mut s.vol_world, &mut s.vol_voices, &mut s.vol_ui] { *v = (*v).min(100); }
    s.ui_scale_pct = s.ui_scale_pct.clamp(80, 160);
    let mut seen = Vec::new(); s.keys.retain(|k| if seen.contains(&k.0) { false } else { seen.push(k.0); true }); s.keys.truncate(Action::ALL.len());
    s.profile.name = sanitize(&s.profile.name, crate::model::AUTHOR, "Wanderer");
    let a = &mut s.profile.look; a.height_pct = a.height_pct.clamp(50, 150); a.build_pct = a.build_pct.clamp(50, 150);
    for c in [&mut a.skin, &mut a.hair, &mut a.eyes, &mut a.top, &mut a.bottom, &mut a.accent, &mut a.shoes] { *c &= 0xFF_FFFF; }
    if fsx::Uuid::parse(&s.last_world).is_none() { s.last_world.clear(); }
    if s.ai_model.len() > 64 || !s.ai_model.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':')) { s.ai_model.clear(); }
}
fn read_small(p: &Path) -> Option<String> { if fs::metadata(p).ok()?.len() > MAX_FILE { return None; } fs::read_to_string(p).ok() }
pub(crate) fn load_in(root: &Path) -> AppSettings {
    let p = root.join("settings.ron");
    if !p.exists() { return AppSettings::default(); }
    match read_small(&p).and_then(|t| ron::from_str::<SettingsFile>(&t).ok()) {
        Some(mut f) => { clamp(&mut f.settings); f.settings }
        None => { log::warn!("settings.ron could not be read; kept as settings.bad.ron and defaults are used"); let _ = fs::rename(&p, root.join("settings.bad.ron")); AppSettings::default() }
    }
}
pub(crate) fn save_in(root: &Path, s: &AppSettings) -> std::io::Result<()> {
    let mut f = SettingsFile { version: 1, settings: s.clone() }; clamp(&mut f.settings);
    let text = ron::ser::to_string_pretty(&f, ron::ser::PrettyConfig::default()).map_err(std::io::Error::other)?;
    fs::create_dir_all(root)?;
    fsx::write_atomic(&root.join("settings.ron"), text.as_bytes(), false)
}
/// The name worlds and creations are signed with: the profile name, never the macOS account.
pub(crate) fn author(root: &Path) -> String {
    let s = { let p = lock(&PENDING.0); p.as_ref().filter(|x| x.0 == root).map(|x| x.1.clone()) }.unwrap_or_else(|| load_in(root));
    sanitize(&s.profile.name, crate::model::AUTHOR, "Wanderer")
}

// Writes are debounced: sliders call `save_settings` many times a second.
static PENDING: (Mutex<Option<(PathBuf, AppSettings, Instant)>>, Condvar) = (Mutex::new(None), Condvar::new());
static WRITER: std::sync::Once = std::sync::Once::new();
const DEBOUNCE: Duration = Duration::from_millis(500);
pub(crate) fn load_cached(root: &Path) -> AppSettings {
    if let Some(x) = lock(&PENDING.0).as_ref().filter(|x| x.0 == root) { let mut s = x.1.clone(); clamp(&mut s); return s; }
    load_in(root)
}
pub(crate) fn save_later(root: PathBuf, s: &AppSettings) {
    *lock(&PENDING.0) = Some((root, s.clone(), Instant::now())); PENDING.1.notify_all();
    WRITER.call_once(|| { let _ = std::thread::Builder::new().name("settings".into()).spawn(|| loop {
        let mut p = lock(&PENDING.0);
        loop {
            match p.as_ref().map(|x| x.2.elapsed()) {
                None => p = PENDING.1.wait(p).unwrap_or_else(|e| e.into_inner()),
                Some(age) if age < DEBOUNCE => p = PENDING.1.wait_timeout(p, DEBOUNCE - age).unwrap_or_else(|e| e.into_inner()).0,
                Some(_) => break,
            }
        }
        // Written while the lock is held, so `flush` cannot return before the file is there.
        if let Some((root, s, _)) = p.take() && let Err(e) = save_in(&root, &s) { log::warn!("settings not saved: {e}"); }
    }); });
}
/// Write any waiting settings now (call at quit).
pub(crate) fn flush() { let mut p = lock(&PENDING.0); if let Some((root, s, _)) = p.take() && let Err(e) = save_in(&root, &s) { log::warn!("settings not saved: {e}"); } }

#[derive(Serialize, Deserialize, Default)] #[serde(default)]
struct PresetFile { version: u32, name: String, settings: WorldSettings }
fn preset_path(root: &Path, name: &str) -> PathBuf { root.join("presets").join(format!("{:016x}.ron", crate::wsfile::h64(name.as_bytes()))) }
fn preset_name(name: &str) -> String { sanitize(name, crate::model::NAME, "My preset") }
pub(crate) fn presets_in(root: &Path) -> Vec<(String, WorldSettings)> {
    let mut v: Vec<(String, WorldSettings)> = fs::read_dir(root.join("presets")).map(|rd| rd.flatten().take(1024).filter_map(|e| {
        let mut f = ron::from_str::<PresetFile>(&read_small(&e.path())?).ok()?;
        f.settings.sanitize(); Some((preset_name(&f.name), f.settings))
    }).collect()).unwrap_or_default();
    v.sort_by(|a, b| a.0.cmp(&b.0)); v.dedup_by(|a, b| a.0 == b.0); v.truncate(256); v
}
pub(crate) fn save_preset_in(root: &Path, name: &str, s: &WorldSettings) -> std::io::Result<()> {
    let name = preset_name(name); let mut f = PresetFile { version: 1, name: name.clone(), settings: s.clone() }; f.settings.sanitize();
    let text = ron::ser::to_string_pretty(&f, ron::ser::PrettyConfig::default()).map_err(std::io::Error::other)?;
    fs::create_dir_all(root.join("presets"))?;
    fsx::write_atomic(&preset_path(root, &name), text.as_bytes(), false)
}
pub(crate) fn delete_preset_in(root: &Path, name: &str) -> std::io::Result<()> {
    match fs::remove_file(preset_path(root, &preset_name(name))) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
}
