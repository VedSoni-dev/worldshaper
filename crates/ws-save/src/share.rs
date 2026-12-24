//! My Worlds (list, rename, trash, fork) and `.world` files (export, preview, import).
use crate::{bad, fsx::{self, Uuid}, model::{self, MetaV1, ParentRef}, region::{self, Found, Key}, store::{self, *}, wsfile::{self, *}, ImportPreview, SaveError, WorldMeta};
use std::{collections::HashMap, fs::{self, File}, io::{BufWriter, Read, Write}, os::unix::fs::FileExt, path::{Path, PathBuf}, time::Duration};

pub(crate) fn list_in(root: &Path) -> Vec<WorldMeta> {
    store::cleanup(root, Duration::from_secs(900));
    let wd = worlds_dir(root);
    // A migration cut between its two renames leaves a world only in backups/: put it back.
    if let Ok(rd) = fs::read_dir(root.join("backups")) { for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.get(..36) && Uuid::parse(id).is_some() && !wd.join(id).exists() { let _ = fs::create_dir_all(&wd); let _ = fs::rename(e.path(), wd.join(id)); }
    } }
    let mut v = Vec::new();
    let Ok(rd) = fs::read_dir(&wd) else { return v };
    for e in rd.flatten() {
        let name = e.file_name(); let Some(id) = name.to_str() else { continue };
        if Uuid::parse(id).is_none() || !e.path().is_dir() { continue; }
        let bytes = fsx::dir_size(&e.path());
        v.push(match find_open(&e.path()) {
            Some(i) => { let mut m = lock(&i.io).meta.public(id, bytes); m.id = id.to_string(); m }
            None => match read_card(&e.path()) { Some(m) => m.public(id, bytes), None => WorldMeta { id: id.to_string(), name: "Damaged world".into(), bytes, ..Default::default() } },
        });
    }
    v.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
    v
}
pub(crate) fn thumb_in(root: &Path, id: &str) -> Option<Vec<u8>> {
    Uuid::parse(id)?; let dir = worlds_dir(root).join(id);
    if !dir.is_dir() { return None; }
    read_thumb(&dir).or_else(|| read_card(&dir).map(|m| model::gradient(m.seed)))
}
pub(crate) fn rename_in(root: &Path, id: &str, name: &str) -> Result<(), SaveError> {
    let name = crate::sanitize(name, model::NAME, "Unnamed world");
    with_world(root, id, |inner, p| {
        let mut m = p.meta.clone(); m.name = name;
        rewrite_meta(&state_path(&inner.dir), &inner.dir, &m, true)?;
        p.meta = m; inner.refresh_pub(&p.meta); Ok(())
    })
}
pub(crate) fn trash_in(root: &Path, id: &str) -> Result<(), SaveError> {
    Uuid::parse(id).ok_or(SaveError::NotFound)?;
    let dir = worlds_dir(root).join(id);
    if !dir.is_dir() { return Err(SaveError::NotFound); }
    if find_open(&dir).is_some() { return Err(SaveError::AlreadyOpen); }
    let lk = fsx::try_lock(&dir)?.ok_or(SaveError::AlreadyOpen)?;
    drop(lk);
    Ok(fsx::trash(root, &dir)?)
}
pub(crate) fn has_backup_in(root: &Path, id: &str) -> bool { Uuid::parse(id).is_some() && find_backup(root, id).is_some() }
pub(crate) fn restore_backup_in(root: &Path, id: &str) -> Result<(), SaveError> {
    Uuid::parse(id).ok_or(SaveError::NotFound)?;
    let b = find_backup(root, id).ok_or(SaveError::NotFound)?;
    let dir = worlds_dir(root).join(id);
    if dir.is_dir() { trash_in(root, id)?; }
    fs::create_dir_all(worlds_dir(root))?;
    Ok(fs::rename(b, dir)?)
}

fn push_parent(l: &mut model::Lineage, p: ParentRef) {
    l.ancestors.push(p); l.depth = l.depth.saturating_add(1).max(l.ancestors.len() as u16);
    while l.ancestors.len() > model::CAP_ANCESTORS { l.ancestors.remove(1); }
}
/// Turn a validated world into somebody's new copy of it.
fn adopt(root: &Path, l: &mut model::Loaded, parent_hash: [u8; 16], name: Option<String>) -> Uuid {
    let id = Uuid::new(); let now = fsx::now_unix();
    let parent = ParentRef { world_id: l.meta.world_id, snapshot_hash: parent_hash, tick: l.meta.tick, name: l.meta.name.clone(), author: l.meta.author.clone() };
    let day = (l.parts.tick / l.parts.settings.ticks_per_day().max(1)) as u32;
    l.parts.history.push(model::fork_entry(&l.parts.history, l.parts.tick, day, &parent.name));
    push_parent(&mut l.meta.lineage, parent);
    l.meta.world_id = id.0; l.meta.author = crate::settings::author(root); l.meta.created_unix = now; l.meta.last_played = now;
    if let Some(n) = name { l.meta.name = n; }
    let edited = l.meta.stats.edited_sections; l.meta.refresh(&l.parts); l.meta.stats.edited_sections = edited;
    id
}
fn place(root: &Path, tmp: &TmpDir, id: Uuid, meta: &MetaV1) -> Result<WorldMeta, SaveError> {
    let dir = worlds_dir(root).join(id.to_string());
    fs::create_dir_all(worlds_dir(root))?; fsx::sync_dir(&tmp.path);
    fs::rename(&tmp.path, &dir)?; fsx::sync_dir(&worlds_dir(root));
    Ok(meta.public(&id.to_string(), fsx::dir_size(&dir)))
}

/// Copy a world (copy-on-write on APFS) and give the copy its own id and lineage. The original is not touched.
pub(crate) fn fork_in(root: &Path, id: &str, name: &str) -> Result<WorldMeta, SaveError> {
    with_world(root, id, |inner, p| {
        let tmp = TmpDir::reserve(root)?;
        fsx::clone_dir(&inner.dir, &tmp.path)?;
        for f in ["world.lock", "state.prev.bin", "state.tmp", "state.prev.tmp"] { let _ = fs::remove_file(tmp.path.join(f)); }
        let mut l = read_state(&state_path(&tmp.path))?;
        let mut tail = [0u8; 32];
        { let f = File::open(state_path(&inner.dir))?; let len = f.metadata()?.len(); if len < 32 { return Err(bad("the world is damaged")); } f.read_exact_at(&mut tail, len - 32)?; }
        let mut hash = [0u8; 16]; hash.copy_from_slice(&tail[..16]);
        let name = if name.trim().is_empty() { format!("{} (fork)", p.meta.name) } else { name.to_string() };
        let new = adopt(root, &mut l, hash, Some(crate::sanitize(&name, model::NAME, "Unnamed world")));
        // The copy may carry records of a checkpoint that never committed; its first open checks.
        l.meta.clean = false;
        commit_state(&tmp.path, &build_state(&l.meta, &l.parts)?, false)?;
        let _ = fs::hard_link(state_path(&tmp.path), prev_path(&tmp.path));
        place(root, &tmp, new, &l.meta)
    })
}

/// The API key and the home path must never leave this Mac, whatever another system put into its state.
fn leaks(hay: &[u8]) -> bool {
    let mut needles: Vec<Vec<u8>> = Vec::new();
    if let Ok(k) = std::env::var("GAME_AI_KEY") && k.trim().len() >= 8 { needles.push(k.trim().as_bytes().to_vec()); }
    if let Ok(h) = std::env::var("HOME") && h.len() >= 8 { needles.push(h.into_bytes()); }
    needles.iter().any(|n| { let first = n[0]; let mut at = 0;
        while let Some(i) = hay[at..].iter().position(|b| *b == first) { let s = at + i; if hay[s..].starts_with(n) { return true; } at = s + 1; }
        false })
}

struct Files { paths: Vec<PathBuf>, open: HashMap<usize, File> }
impl Files { fn get(&mut self, i: usize) -> std::io::Result<&File> { if !self.open.contains_key(&i) { if self.open.len() >= 48 { self.open.clear(); } self.open.insert(i, File::open(&self.paths[i])?); } Ok(&self.open[&i]) } }

pub(crate) fn export_in(root: &Path, id: &str, to: &Path) -> Result<u64, SaveError> { with_world(root, id, |inner, _| export_dir(&inner.dir, to)) }
fn export_dir(dir: &Path, to: &Path) -> Result<u64, SaveError> {
    let l = read_state(&state_path(dir))?;
    // Pass 1: which records are live, and what the CHUNKS section will hash to once they are renumbered to 0.
    let mut files = Files { paths: Vec::new(), open: HashMap::new() };
    let mut recs: Vec<(Key, usize, Found)> = Vec::new();
    for (r, path) in region::list_files(&dir.join("regions")) {
        let f = File::open(&path)?;
        for (key, at) in region::live(&region::scan(&f, r)?.recs, l.meta.committed) { recs.push((key, files.paths.len(), at)); }
        files.paths.push(path);
    }
    recs.sort_by_key(|x| x.0);
    let (mut out, mut hasher, mut len) = (Vec::with_capacity(recs.len()), blake3::Hasher::new(), 0u64);
    for (key, fi, at) in recs {
        let Some(payload) = region::read_payload(files.get(fi)?, &at) else { continue };
        let h = region::head24(key, 0, at.head.raw, at.head.stored); let rh = region::rec_hash(&h, &payload);
        hasher.update(&h); hasher.update(&rh.to_le_bytes()); hasher.update(&payload);
        len += (region::REC_HEAD + payload.len()) as u64;
        out.push((key, fi, at, rh));
    }
    if out.len() > region::MAX_RECORDS || len > CAP_CHUNKS { return Err(SaveError::TooBig); }

    let mut meta = l.meta.clone();
    meta.refresh(&l.parts); meta.committed = 0; meta.clean = true; meta.stats.edited_sections = out.len() as u32;
    let thumb = read_thumb(dir).unwrap_or_else(|| model::gradient(meta.seed));
    let raws = [meta.encode(), model::enc_rules(&model::current_keys(), &l.parts), model::enc_history(&l.parts.history), model::enc_state(l.parts.tick, &l.parts.state)];
    if raws.iter().any(|r| leaks(r)) { return Err(bad("it holds private data from this Mac, so it was not shared")); }
    let [m, r, h, s] = raws;
    let secs = [sec_raw(K_META, m), sec_zstd(K_THUMB, &thumb, 9)?, sec_zstd(K_RULES, &r, 9)?, sec_zstd(K_HISTORY, &h, 9)?, sec_zstd(K_STATE, &s, 9)?,
        Sec { kind: K_CHUNKS, codec: 0, raw_len: len, stored_len: len, hash: wsfile::first8(&hasher.finalize()), data: None }];
    let head = wsfile::head_bytes(F_WORLD, &secs);
    let total = head.len() as u64 + secs.iter().map(|s| s.stored_len).sum::<u64>() + TRAILER as u64;
    if total > MAX_WORLD_FILE { return Err(SaveError::TooBig); }

    // Pass 2: write beside the destination, then rename.
    let mut tmp = to.as_os_str().to_owned(); tmp.push(format!(".tmp-{}", Uuid::new())); let tmp = PathBuf::from(tmp);
    let res = (|| -> Result<u64, SaveError> {
        let mut w = HashWrite::new(BufWriter::with_capacity(1 << 20, File::create(&tmp)?));
        w.write_all(&head)?;
        for s in &secs { if let Some(d) = &s.data { w.write_all(d)?; } }
        for (key, fi, at, rh) in &out {
            let payload = region::read_payload(files.get(*fi)?, at).ok_or_else(|| bad("the world changed while it was being shared"))?;
            w.write_all(&region::head24(*key, 0, at.head.raw, at.head.stored))?; w.write_all(&rh.to_le_bytes())?; w.write_all(&payload)?;
        }
        let (bw, _, n) = w.finish()?;
        let f = bw.into_inner().map_err(|e| e.into_error())?;
        fsx::sync(&f, true)?;
        if n != total { return Err(bad("the world changed while it was being shared")); }
        fs::rename(&tmp, to)?;
        if let Some(d) = to.parent() { fsx::sync_dir(d); }
        Ok(n)
    })();
    if res.is_err() { let _ = fs::remove_file(&tmp); }
    res
}

fn open_world_file(from: &Path) -> Result<Opened, SaveError> {
    let o = wsfile::open(from, F_WORLD, MAX_WORLD_FILE)?;
    if o.entries.len() < 2 || o.entries[0].kind != K_META || o.entries[1].kind != K_THUMB { return Err(bad("the world card is missing")); }
    for k in [K_RULES, K_HISTORY, K_STATE, K_CHUNKS] { if o.entry(k).is_none() { return Err(bad("a required part is missing")); } }
    if o.entry(K_CHUNKS).is_some_and(|e| e.codec != 0) { return Err(bad("the section table is damaged")); }
    Ok(o)
}
/// The card of a `.world` file: reads only the header, the card and the picture. Nothing is imported.
pub(crate) fn preview(from: &Path) -> Result<ImportPreview, SaveError> {
    let o = open_world_file(from)?;
    let (m, _) = model::check_meta(&o.raw(K_META)?, true)?;
    let thumb = o.raw(K_THUMB)?;
    Ok(ImportPreview { author: m.author.clone(), headlines: m.headlines.clone(), meta: m.public(&Uuid(m.world_id).to_string(), o.len), thumb })
}

struct Span<'a> { f: &'a File, at: u64, end: u64 }
impl Read for Span<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = (b.len() as u64).min(self.end - self.at) as usize;
        let n = self.f.read_at(&mut b[..n], self.at)?; self.at += n as u64; Ok(n)
    }
}
/// Stream the voxel records of a `.world` into region files, one record in memory at a time.
/// Wrong order, count, hash or header = reject the file. A record that is intact but not a valid section,
/// or lies outside the world's size, is dropped and that piece regrows from the seed.
fn import_chunks(o: &Opened, l: &model::Loaded, regions: PathBuf) -> Result<u32, SaveError> {
    let e = *o.entry(K_CHUNKS).ok_or_else(|| bad("a required part is missing"))?;
    let damaged = || bad("the world's terrain is damaged");
    let mut rd = std::io::BufReader::with_capacity(256 << 10, Span { f: &o.file, at: e.offset, end: e.offset + e.stored_len });
    let half = l.parts.settings.size.half_extent() as i64;
    let inside = |c: i32| { let b = (c as i64) << 5; b >= -half && b < half };
    let (mut w, mut hasher, mut left, mut count, mut prev) = (region::RegionWriter::new(regions), blake3::Hasher::new(), e.stored_len, 0usize, None::<Key>);
    let (mut hb, mut payload) = ([0u8; region::REC_HEAD], Vec::new());
    while left > 0 {
        if left < region::REC_HEAD as u64 { return Err(damaged()); }
        rd.read_exact(&mut hb)?;
        let h = region::parse_head(&hb).map_err(|newer| if newer { SaveError::Newer } else { damaged() })?;
        count += 1;
        if h.generation != 0 || prev.is_some_and(|p| p >= h.key) || left < (region::REC_HEAD + h.stored as usize) as u64 { return Err(damaged()); }
        if count > region::MAX_RECORDS { return Err(SaveError::TooBig); }
        prev = Some(h.key);
        payload.resize(h.stored as usize, 0); rd.read_exact(&mut payload)?;
        left -= (region::REC_HEAD + h.stored as usize) as u64;
        hasher.update(&hb); hasher.update(&payload);
        if region::rec_hash(&hb[..24], &payload) != h.hash { return Err(damaged()); }
        if !inside(h.key.0) || !inside(h.key.1) { continue; }
        let Some((sec, changed)) = region::decompress(&payload, h.raw).and_then(|raw| model::decode_section(&raw, &l.remap)) else { continue };
        let ok = if changed { let raw = model::encode_section(&sec).ok_or_else(damaged)?; w.push(h.key, 0, raw.len() as u32, &region::compress(&raw)?)? } else { w.push(h.key, 0, h.raw, &payload)? };
        if !ok { return Err(SaveError::TooBig); }
    }
    if wsfile::first8(&hasher.finalize()) != e.hash { return Err(damaged()); }
    w.flush()?;
    Ok(w.records)
}

/// Untrusted file in, a new world of your own out. The file is opened read-only and never changed.
/// Everything is built in `imports/tmp-*` and appears in `worlds/` with one rename, or not at all.
pub(crate) fn import_in(root: &Path, from: &Path) -> Result<WorldMeta, SaveError> {
    let o = open_world_file(from)?;
    let trailer = o.verify()?;
    let mut l = model::decode_world(&o.raw(K_META)?, &o.raw(K_RULES)?, &o.raw(K_HISTORY)?, &o.raw(K_STATE)?, true)?;
    let thumb = o.raw(K_THUMB)?;
    let tmp = TmpDir::new(root)?;
    let n = import_chunks(&o, &l, tmp.path.join("regions"))?;
    let mut hash = [0u8; 16]; hash.copy_from_slice(&trailer[..16]);
    let id = adopt(root, &mut l, hash, None);
    l.meta.committed = 0; l.meta.clean = true; l.meta.stats.edited_sections = n;
    write_thumb(&tmp.path, &thumb)?;
    commit_state(&tmp.path, &build_state(&l.meta, &l.parts)?, false)?;
    let _ = fs::hard_link(state_path(&tmp.path), prev_path(&tmp.path));
    place(root, &tmp, id, &l.meta)
}
