//! Disk cache of validated model output, keyed by a hash of everything that shaped the answer,
//! plus the per-day request counter. Neither file ever contains the key or what the player typed.
use crate::prompt::{Kind, Prepared};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, time::SystemTime};

const ENTRY_MAX: u64 = 16 * 1024;
const USAGE_FILE: &str = "usage.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry { v: u8, kind: String, text: String }

/// 32 hex characters. Changing the provider, the model, a prompt or a schema changes every key.
/// `source` names the provider and its model, so a local model's answer is never served as Claude's.
pub(crate) fn key(source: &str, p: &Prepared) -> String {
    let mut h = blake3::Hasher::new();
    for part in ["ws-ai cache v1", source, p.kind.name(), crate::prompt::system_for(p), &crate::prompt::schema_for(p).to_string(), &p.user] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().to_hex()[..32].to_owned()
}

fn is_entry_name(name: &str) -> bool { name.len() == 37 && name.ends_with(".json") && name[..32].bytes().all(|b| b.is_ascii_hexdigit()) }

fn write_atomic(path: &Path, bytes: &[u8]) -> bool {
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, bytes).is_err() { return false; }
    if fs::rename(&tmp, path).is_err() { let _ = fs::remove_file(&tmp); return false; }
    true
}

pub(crate) struct Cache { dir: PathBuf, cap: usize, count: Option<usize> }

impl Cache {
    pub fn new(dir: PathBuf, cap: usize) -> Cache { Cache { dir, cap: cap.max(1), count: None } }
    fn path(&self, key: &str) -> PathBuf { self.dir.join(format!("{key}.json")) }

    pub fn get(&mut self, key: &str, kind: Kind) -> Option<String> {
        let path = self.path(key);
        if fs::metadata(&path).ok()?.len() > ENTRY_MAX { return None; }
        let e: Entry = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        if e.v != 1 || e.kind != kind.name() { return None; }
        // Recently used entries survive eviction.
        if let Ok(f) = fs::File::options().write(true).open(&path) { let _ = f.set_modified(SystemTime::now()); }
        Some(e.text)
    }

    pub fn put(&mut self, key: &str, kind: Kind, text: &str) {
        if fs::create_dir_all(&self.dir).is_err() { return; }
        let Ok(bytes) = serde_json::to_vec(&Entry { v: 1, kind: kind.name().into(), text: text.into() }) else { return };
        let path = self.path(key);
        let fresh = !path.exists();
        if !write_atomic(&path, &bytes) { return; }
        let count = match self.count { Some(c) => c + fresh as usize, None => self.entries().len() };
        self.count = Some(count);
        if count > self.cap { self.evict(); }
    }

    pub fn remove(&mut self, key: &str) {
        if fs::remove_file(self.path(key)).is_ok() && let Some(c) = &mut self.count { *c = c.saturating_sub(1); }
    }

    fn entries(&self) -> Vec<(SystemTime, PathBuf)> {
        let Ok(rd) = fs::read_dir(&self.dir) else { return Vec::new() };
        rd.flatten().filter(|e| e.file_name().to_str().is_some_and(is_entry_name))
            .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), e.path())).collect()
    }

    /// Drops the least recently used tenth, so eviction runs once per many writes.
    fn evict(&mut self) {
        let mut all = self.entries();
        all.sort();
        let keep = self.cap - self.cap / 10;
        let drop = all.len().saturating_sub(keep);
        for (_, p) in all.iter().take(drop) { let _ = fs::remove_file(p); }
        self.count = Some(all.len() - drop);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize { self.entries().len() }
}

pub(crate) fn today() -> u64 { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) }

/// Requests sent per UTC day. Survives restarts so quitting does not reset the cap.
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Count { pub day: u64, pub count: u32 }

pub(crate) struct Usage { dir: PathBuf, now: Count }

impl Usage {
    pub fn load(dir: PathBuf) -> Usage {
        let path = dir.join(USAGE_FILE);
        let small = fs::metadata(&path).map(|m| m.len() <= 256).unwrap_or(false);
        let mut now: Count = if small { fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() } else { Count::default() };
        if now.day != today() { now = Count { day: today(), count: 0 }; }
        Usage { dir, now }
    }
    pub fn now(&self) -> Count { self.now }
    /// Counts one request against today's cap. False when the cap is reached.
    pub fn spend(&mut self, cap: u32) -> bool {
        let day = today();
        if self.now.day != day { self.now = Count { day, count: 0 }; }
        if self.now.count >= cap { return false; }
        self.now.count += 1;
        if fs::create_dir_all(&self.dir).is_ok() && let Ok(b) = serde_json::to_vec(&self.now) { write_atomic(&self.dir.join(USAGE_FILE), &b); }
        true
    }
}
