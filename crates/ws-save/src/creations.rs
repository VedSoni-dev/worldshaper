//! `.wscreation` files and the Creations library (`creations/<hash>.wscreation`).
//! A file holds up to 32 definitions: the creation first, then anything it needs. Names on disk are content
//! hashes, so saving the same thing twice keeps one file.
use crate::{bad, fsx, model::{self, Rd}, pc::{self, Lim, SymSet}, wsfile::{self, *}, SaveError};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};
use ws_types::*;

pub const MAX_DEFS: usize = 32; const MAX_LIBRARY: usize = 4096;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CreationMeta { name: String, author: String, kind: ThingKind, source_world: [u8; 16], content_version: u32, defs: u8 }

fn encode(list: &[Creation], author: &str) -> Result<(Vec<u8>, [u8; 16]), SaveError> {
    let first = list.first().ok_or_else(|| bad("there is nothing to save"))?;
    if list.len() > MAX_DEFS { return Err(bad("this creation is too tangled to save")); }
    let mut defs = Vec::new(); defs.extend_from_slice(&(list.len() as u32).to_le_bytes());
    for c in list {
        let b = postcard::to_stdvec(c).map_err(|_| bad("this creation cannot be saved"))?;
        if b.len() > model::ITEM_CREATION { return Err(SaveError::TooBig); }
        defs.extend_from_slice(&(b.len() as u32).to_le_bytes()); defs.extend_from_slice(&b);
    }
    if defs.len() as u64 > CAP_DEFS { return Err(SaveError::TooBig); }
    let meta = CreationMeta { name: crate::sanitize(first.name(), model::NAME, "Unnamed"), author: author.to_string(), kind: first.thing().kind, source_world: [0; 16], content_version: model::content_version(), defs: list.len() as u8 };
    let file = wsfile::build(F_CREATION, &[sec_raw(K_META, postcard::to_stdvec(&meta).unwrap_or_default()), sec_zstd(K_DEFS, &defs, 9)?]);
    if file.len() as u64 > MAX_CREATION_FILE { return Err(SaveError::TooBig); }
    Ok((file, wsfile::h128(&defs)))
}
/// Untrusted. The first definition is the creation itself and must survive validation.
fn decode(path: &Path) -> Result<Vec<Creation>, SaveError> {
    let o = wsfile::open(path, F_CREATION, MAX_CREATION_FILE)?;
    o.verify()?;
    let damaged = || bad("this creation file is damaged");
    pc::from_bytes::<CreationMeta>(&o.raw(K_META)?, Lim { seq: 4, text: 1024, total: 8 }).map_err(|_| damaged())?;
    let raw = o.raw(K_DEFS)?;
    let mut r = Rd::new(&raw);
    let n = r.u32().ok_or_else(damaged)? as usize;
    if n == 0 || n > MAX_DEFS { return Err(damaged()); }
    let mut frames = Vec::with_capacity(n);
    for _ in 0..n { let len = r.u32().ok_or_else(damaged)? as usize; if len > model::ITEM_CREATION { return Err(damaged()); } frames.push(r.take(len).ok_or_else(damaged)?); }
    if !r.done() { return Err(damaged()); }
    let mut set = SymSet::new(4096);
    for f in &frames { pc::dry::<Creation>(f, model::L_CREATION, &mut set); }
    if set.over { return Err(SaveError::TooBig); }
    let mut items = Vec::with_capacity(n);
    for (i, f) in frames.iter().enumerate() { items.push((FIRST_RUNTIME_BLOCK + i as u16, pc::from_bytes::<Creation>(f, model::L_CREATION).map_err(|_| damaged())?)); }
    let main = items[0].1.thing();
    let (ok, _) = model::check_creations(items, true, &mut 0)?;
    if ok.first().map(|c| c.1.thing()) != Some(main) { return Err(bad("this creation does not work in this version of the game")); }
    Ok(ok.into_iter().map(|c| c.1).collect())
}

pub(crate) fn export_in(root: &Path, list: &[Creation], to: &Path) -> Result<(), SaveError> { Ok(fsx::write_atomic(to, &encode(list, &crate::settings::author(root))?.0, true)?) }
pub(crate) fn import(from: &Path) -> Result<Vec<Creation>, SaveError> { decode(from) }

fn files(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(root.join("creations")).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| {
        p.extension().is_some_and(|x| x == "wscreation") && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    }).collect()).unwrap_or_default();
    v.sort(); v.truncate(MAX_LIBRARY); v
}
/// Every saved creation, by name. Files that do not validate are skipped, not deleted.
pub(crate) fn library_in(root: &Path) -> Vec<Creation> {
    let mut v: Vec<Creation> = files(root).iter().filter_map(|p| decode(p).ok()?.into_iter().next()).collect();
    v.sort_by(|a, b| a.name().cmp(b.name()).then(a.thing().cmp(&b.thing())));
    v
}
/// The creation with what it needs, for bringing it into a world.
pub(crate) fn library_get_in(root: &Path, t: Thing) -> Option<Vec<Creation>> { files(root).iter().filter_map(|p| decode(p).ok()).find(|d| d.first().map(|c| c.thing()) == Some(t)) }
pub(crate) fn library_add_in(root: &Path, list: &[Creation]) -> Result<(), SaveError> {
    let (file, hash) = encode(list, &crate::settings::author(root))?;
    let dir = root.join("creations"); fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.wscreation", fsx::hex(&hash)));
    if path.exists() { return Ok(()); }
    if files(root).len() >= MAX_LIBRARY { return Err(bad("the library is full")); }
    Ok(fsx::write_atomic(&path, &file, true)?)
}
pub(crate) fn library_remove_in(root: &Path, t: Thing) -> Result<(), SaveError> {
    for p in files(root) { if decode(&p).ok().and_then(|d| d.first().map(|c| c.thing())) == Some(t) { fsx::trash(root, &p)?; } }
    Ok(())
}
