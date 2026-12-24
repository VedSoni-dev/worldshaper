//! An open world folder and its save thread.
//! Commit point of a checkpoint = the rename of `state.tmp` onto `state.bin`. Everything before it can be lost
//! without harm; nothing after it is needed to read the world back.
use crate::{bad, fsx::{self, Uuid}, model::{self, Loaded, MetaV1, Remap}, region::{self, Found, Key, Regions}, wsfile::{self, *}, Notice, SaveError, SaveStatus, WorldMeta, WorldParts};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs::{self, File}, io::Write, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering}, Arc, Condvar, Mutex, MutexGuard, Weak}, time::{Duration, Instant}};
use ws_types::*;
use ws_voxel::Section;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) struct Job { seq: u64, parts: WorldParts, dirty: Vec<(Key, Arc<Section>)>, thumb: Option<Vec<u8>> }
#[derive(Default)]
struct Queue { job: Option<Job>, /** kept after an IO error, retried every 5 s and merged into the next save */ failed: Option<Job>, busy: bool, quit: bool, seq: u64 }
/// What the save thread owns. Export, fork and rename take the same lock.
pub(crate) struct Persist { pub meta: MetaV1, /** state.bin already says "records newer than me may exist" */ marked: bool }

pub(crate) struct Inner {
    pub dir: PathBuf, pub id: String,
    _lock: fsx::Lock,
    regions: Regions,
    /// Sections handed to `save` and not yet committed: readers see their own writes.
    overlay: Mutex<HashMap<Key, (u64, Arc<Section>)>>,
    lost: Mutex<HashSet<Key>>,
    q: Mutex<Queue>, cv: Condvar,
    pub io: Mutex<Persist>,
    committed: AtomicU32,
    remap: Mutex<Arc<Remap>>,
    meta_pub: Mutex<WorldMeta>, status: Mutex<SaveStatus>, notices: Mutex<Vec<Notice>>,
    fault: AtomicU8, dead: AtomicBool,
}

static OPEN: Mutex<Vec<(PathBuf, Weak<Inner>)>> = Mutex::new(Vec::new());
pub(crate) fn find_open(dir: &Path) -> Option<Arc<Inner>> { let mut o = lock(&OPEN); o.retain(|x| x.1.strong_count() > 0); o.iter().find(|x| x.0 == dir).and_then(|x| x.1.upgrade()) }

/// Import staging directory. Removed when dropped unless it was renamed into place.
pub(crate) struct TmpDir { pub path: PathBuf }
static ACTIVE_TMP: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
impl TmpDir {
    /// Reserve a name; the directory itself is not created.
    pub fn reserve(root: &Path) -> Result<TmpDir, SaveError> {
        let base = root.join("imports"); fs::create_dir_all(&base)?;
        let path = base.join(format!("tmp-{}", Uuid::new())); lock(&ACTIVE_TMP).push(path.clone());
        Ok(TmpDir { path })
    }
    pub fn new(root: &Path) -> Result<TmpDir, SaveError> { let t = Self::reserve(root)?; fs::create_dir_all(&t.path)?; Ok(t) }
}
impl Drop for TmpDir { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.path); lock(&ACTIVE_TMP).retain(|p| p != &self.path); } }
/// Delete staging directories left by a crash or a cancelled import.
pub(crate) fn cleanup(root: &Path, min_age: Duration) {
    let Ok(rd) = fs::read_dir(root.join("imports")) else { return };
    let active = lock(&ACTIVE_TMP).clone();
    for e in rd.flatten() {
        let p = e.path();
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|a| a >= min_age);
        if old && e.file_name().to_string_lossy().starts_with("tmp-") && !active.contains(&p) { let _ = fs::remove_dir_all(&p); }
    }
}

pub(crate) fn worlds_dir(root: &Path) -> PathBuf { root.join("worlds") }
pub(crate) fn state_path(dir: &Path) -> PathBuf { dir.join("state.bin") }
pub(crate) fn prev_path(dir: &Path) -> PathBuf { dir.join("state.prev.bin") }

/// The whole local state file for one checkpoint.
pub(crate) fn build_state(meta: &MetaV1, parts: &WorldParts) -> Result<Vec<u8>, SaveError> {
    let keys = model::current_keys();
    let secs = [sec_raw(K_META, meta.encode()), sec_zstd(K_RULES, &model::enc_rules(&keys, parts), 3)?, sec_zstd(K_HISTORY, &model::enc_history(&parts.history), 3)?, sec_zstd(K_STATE, &model::enc_state(parts.tick, &parts.state), 3)?];
    Ok(wsfile::build(F_LOCAL, &secs))
}
/// Keep the current state as `state.prev.bin` (hard link, so it costs nothing).
fn rotate_prev(dir: &Path) -> std::io::Result<()> {
    let (cur, tmp) = (state_path(dir), dir.join("state.prev.tmp"));
    if !cur.exists() { return Ok(()); }
    let _ = fs::remove_file(&tmp);
    if fs::hard_link(&cur, &tmp).is_err() { fs::copy(&cur, &tmp)?; }
    fs::rename(&tmp, prev_path(dir))
}
/// Durably replace `state.bin`. The rename is the commit.
pub(crate) fn commit_state(dir: &Path, bytes: &[u8], rotate: bool) -> std::io::Result<()> {
    let tmp = dir.join("state.tmp");
    { let mut f = File::create(&tmp)?; f.write_all(bytes)?; fsx::sync(&f, true)?; }
    if rotate { rotate_prev(dir)?; }
    fs::rename(&tmp, state_path(dir))?; fsx::sync_dir(dir); Ok(())
}
/// New card, every other section copied as stored from `src`.
pub(crate) fn rewrite_meta(src: &Path, dir: &Path, meta: &MetaV1, rotate: bool) -> Result<(), SaveError> {
    let o = wsfile::open(src, F_LOCAL, MAX_LOCAL_FILE)?;
    let mut secs = vec![sec_raw(K_META, meta.encode())];
    for e in &o.entries { if e.kind != K_META { secs.push(sec_stored(e, o.stored(e)?)); } }
    drop(o);
    Ok(commit_state(dir, &wsfile::build(F_LOCAL, &secs), rotate)?)
}
/// Read and validate a local state file. Local files are repaired where an import would be refused.
pub(crate) fn read_state(path: &Path) -> Result<Loaded, SaveError> {
    let o = wsfile::open(path, F_LOCAL, MAX_LOCAL_FILE)?;
    o.verify()?;
    model::decode_world(&o.raw(K_META)?, &o.raw(K_RULES)?, &o.raw(K_HISTORY)?, &o.raw(K_STATE)?, false)
}
/// The card of a world that is not open, from whichever state file is readable.
pub(crate) fn read_card(dir: &Path) -> Option<MetaV1> {
    [state_path(dir), prev_path(dir)].iter().find_map(|p| { let o = wsfile::open(p, F_LOCAL, MAX_LOCAL_FILE).ok()?; model::check_meta(&o.raw(K_META).ok()?, false).ok().map(|x| x.0) })
}
pub(crate) fn write_thumb(dir: &Path, rgba: &[u8]) -> Result<(), SaveError> {
    if rgba.len() != THUMB_BYTES { return Err(bad("the picture has the wrong size")); }
    Ok(fsx::write_atomic(&dir.join("thumb.bin"), &wsfile::build(F_LOCAL, &[sec_zstd(K_THUMB, rgba, 3)?]), false)?)
}
pub(crate) fn read_thumb(dir: &Path) -> Option<Vec<u8>> {
    let o = wsfile::open(&dir.join("thumb.bin"), F_LOCAL, 2 << 20).ok()?;
    o.raw(K_THUMB).ok().filter(|t| t.len() == THUMB_BYTES)
}
pub(crate) fn find_backup(root: &Path, id: &str) -> Option<PathBuf> {
    let prefix = format!("{id}-");
    fs::read_dir(root.join("backups")).ok()?.flatten().find(|e| e.file_name().to_string_lossy().starts_with(&prefix) && e.path().is_dir()).map(|e| e.path())
}

/// Shipped block ids moved (a game update). Rewrite every stored section with today's ids into a fresh folder,
/// then swap: the old folder becomes the backup. A crash at any point leaves one complete world.
fn migrate(root: &Path, dir: &Path, id: &str, l: &mut Loaded, old: fsx::Lock) -> Result<fsx::Lock, SaveError> {
    let tmp = TmpDir::new(root)?;
    let committed = l.meta.committed;
    let mut w = region::RegionWriter::new(tmp.path.join("regions"));
    for (r, path) in region::list_files(&dir.join("regions")) {
        let f = File::open(&path)?;
        for (key, at) in region::live(&region::scan(&f, r)?.recs, committed) {
            let Some(payload) = region::read_payload(&f, &at) else { continue };
            let Some((sec, changed)) = region::decompress(&payload, at.head.raw).and_then(|raw| model::decode_section(&raw, &l.remap)) else { continue };
            let ok = if changed { let raw = model::encode_section(&sec).ok_or_else(|| bad("a section could not be stored"))?; w.push(key, committed, raw.len() as u32, &region::compress(&raw)?)? } else { w.push(key, committed, at.head.raw, &payload)? };
            if !ok { return Err(SaveError::TooBig); }
        }
    }
    w.flush()?;
    if dir.join("thumb.bin").exists() { let _ = fs::copy(dir.join("thumb.bin"), tmp.path.join("thumb.bin")); }
    let old_version = l.meta.content_version;
    l.meta.clean = true; l.meta.content_version = model::content_version();
    l.file_keys = model::current_keys().to_vec(); l.remap = Remap::current(&l.parts.creations);
    commit_state(&tmp.path, &build_state(&l.meta, &l.parts)?, false)?;
    let _ = fs::hard_link(state_path(&tmp.path), prev_path(&tmp.path));
    let new = fsx::try_lock(&tmp.path)?.ok_or(SaveError::AlreadyOpen)?;
    let backups = root.join("backups"); fs::create_dir_all(&backups)?;
    while let Some(b) = find_backup(root, id) { fs::remove_dir_all(&b)?; }
    let backup = backups.join(format!("{id}-c{old_version:08x}"));
    // Windows refuses to rename a folder while a file inside it is open, and both locks are such files:
    // let go of them for the swap and lock the folder again under its final name.
    #[cfg(windows)] { drop(old); drop(new); }
    fs::rename(dir, &backup)?;
    if let Err(e) = fs::rename(&tmp.path, dir) { let _ = fs::rename(&backup, dir); return Err(e.into()); }
    fsx::sync_dir(&worlds_dir(root));
    #[cfg(windows)] { fsx::try_lock(dir)?.ok_or(SaveError::AlreadyOpen) }
    #[cfg(not(windows))] { drop(old); Ok(new) }
}

impl Inner {
    fn fault(&self, step: u8) -> Result<(), SaveError> {
        if self.fault.load(Ordering::Relaxed) != step { return Ok(()); }
        self.dead.store(true, Ordering::Relaxed); Err(bad("the save was cut off (test)"))
    }
    pub fn refresh_pub(&self, meta: &MetaV1) { *lock(&self.meta_pub) = meta.public(&self.id, fsx::dir_size(&self.dir)); }

    /// One checkpoint. Returns bytes written.
    fn run_job(&self, job: &Job) -> Result<u64, SaveError> {
        let mut p = lock(&self.io);
        let committed = p.meta.committed;
        let g = committed.checked_add(1).ok_or_else(|| bad("this world has been saved too many times"))?;
        if !p.marked { let mut m = p.meta.clone(); m.clean = false; rewrite_meta(&state_path(&self.dir), &self.dir, &m, true)?; p.meta = m; p.marked = true; }

        // 1. Section records, appended to their region files.
        let mut bufs: BTreeMap<(i32, i32), (Vec<u8>, Vec<Found>)> = BTreeMap::new();
        for (key, sec) in &job.dirty {
            let Some(raw) = model::encode_section(sec) else { log::error!("save: a section could not be encoded and was skipped"); continue };
            let z = region::compress(&raw)?;
            let (buf, found) = bufs.entry(region::region_of(*key)).or_default();
            let off = buf.len() as u64;
            found.push(Found { head: region::push_record(buf, *key, g, raw.len() as u32, &z), off });
        }
        let (mut bytes, mut fresh, mut touched) = (0u64, 0u32, Vec::with_capacity(bufs.len()));
        for (i, (r, (buf, mut found))) in bufs.into_iter().enumerate() {
            if i == 0 && self.fault.load(Ordering::Relaxed) == 1 { self.regions.with(r, committed, |reg| reg.append(&buf[..buf.len() / 2]))??; return self.fault(1).map(|_| 0); }
            let (base, n) = self.regions.with(r, committed, |reg| {
                let n = found.iter().filter(|f| !reg.idx.contains_key(&f.head.key)).count();
                let base = reg.append(&buf)?;
                // 2. Ordered flush: the records are on disk before the state that names them.
                reg.sync()?; Ok::<_, std::io::Error>((base, n))
            })??;
            for f in &mut found { f.off += base; }
            bytes += buf.len() as u64; fresh += n as u32;
            touched.push((r, found, base + buf.len() as u64));
        }
        self.fault(1)?; self.fault(2)?;
        if let Some(t) = &job.thumb && let Err(e) = write_thumb(&self.dir, t) { log::warn!("save: thumbnail not written: {e}"); }

        // 3. The new state, complete, beside the old one.
        let mut meta = p.meta.clone();
        meta.refresh(&job.parts); meta.last_played = fsx::now_unix(); meta.committed = g; meta.clean = false;
        meta.stats.edited_sections = meta.stats.edited_sections.saturating_add(fresh);
        let file = build_state(&meta, &job.parts)?;
        let tmp = self.dir.join("state.tmp");
        if self.fault.load(Ordering::Relaxed) == 3 { fs::write(&tmp, &file[..file.len() / 2])?; return self.fault(3).map(|_| 0); }
        { let mut f = File::create(&tmp)?; f.write_all(&file)?; fsx::sync(&f, true)?; }
        // 4. Commit.
        rotate_prev(&self.dir)?;
        self.fault(4)?;
        fs::rename(&tmp, state_path(&self.dir))?; fsx::sync_dir(&self.dir);
        self.fault(5)?;
        // 5. Now the records are live: index them, let go of the in-memory copies.
        p.meta = meta; self.committed.store(g, Ordering::Release);
        for (r, found, end) in &touched { self.regions.with(*r, g, |reg| reg.commit(found, *end))?; }
        lock(&self.overlay).retain(|_, v| v.0 > job.seq);
        { let mut lost = lock(&self.lost); for (k, _) in &job.dirty { lost.remove(k); } }
        self.regions.compact_one(g);
        self.refresh_pub(&p.meta);
        Ok(bytes + file.len() as u64)
    }

    fn work(self: Arc<Self>) {
        fsx::utility_priority();
        loop {
            let job = {
                let mut q = lock(&self.q);
                loop {
                    if self.dead.load(Ordering::Relaxed) { return; }
                    if let Some(j) = q.job.take() { q.busy = true; break Some(j); }
                    if q.quit { break q.failed.take().inspect(|_| q.busy = true); }
                    if q.failed.is_some() {
                        let (g, t) = self.cv.wait_timeout(q, Duration::from_secs(5)).unwrap_or_else(|e| e.into_inner()); q = g;
                        if t.timed_out() && q.job.is_none() && let Some(j) = q.failed.take() { q.busy = true; break Some(j); }
                    } else { q = self.cv.wait(q).unwrap_or_else(|e| e.into_inner()); }
                }
            };
            let Some(job) = job else { break };
            *lock(&self.status) = SaveStatus::Saving;
            let t0 = Instant::now();
            let res = self.run_job(&job);
            let mut q = lock(&self.q);
            match res {
                Ok(bytes) => *lock(&self.status) = SaveStatus::Saved { tick: job.parts.tick, ms: t0.elapsed().as_secs_f32() * 1000.0, bytes },
                Err(e) => { log::error!("save failed: {e}"); *lock(&self.status) = SaveStatus::Failed(e.to_string()); if !self.dead.load(Ordering::Relaxed) { q.failed = Some(job); } }
            }
            q.busy = false; self.cv.notify_all();
            if q.quit && q.job.is_none() { break; }
        }
        // Clean stop: say so in the state file, so the next open need not check the region files.
        if self.dead.load(Ordering::Relaxed) { return; }
        // A checkpoint that never got through may have left its records behind: then the files are not clean.
        if lock(&self.q).failed.is_some() { return; }
        let mut p = lock(&self.io);
        if p.marked { let mut m = p.meta.clone(); m.clean = true; if rewrite_meta(&state_path(&self.dir), &self.dir, &m, true).is_ok() { p.meta = m; p.marked = false; } }
    }

    /// Wait until nothing is queued or running. A failed checkpoint gets one immediate retry.
    pub fn flush(&self) {
        let mut q = lock(&self.q);
        if q.job.is_none() && !q.busy && let Some(j) = q.failed.take() { q.job = Some(j); self.cv.notify_all(); }
        while (q.job.is_some() || q.busy) && !self.dead.load(Ordering::Relaxed) { q = self.cv.wait_timeout(q, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0; }
    }
    pub fn committed(&self) -> u32 { self.committed.load(Ordering::Acquire) }
    pub fn meta_public(&self) -> WorldMeta { lock(&self.meta_pub).clone() }
}

/// An open world folder. Thread-safe; writes happen on its own save thread.
pub struct Store { pub(crate) inner: Arc<Inner>, thread: Option<std::thread::JoinHandle<()>> }

pub(crate) fn create_in(root: &Path, name: &str, parts: &WorldParts) -> Result<Store, SaveError> {
    let id = Uuid::new();
    let tmp = TmpDir::new(root)?;
    let name = crate::sanitize(name, model::NAME, "Unnamed world");
    let now = fsx::now_unix();
    let mut meta = MetaV1 { world_id: id.0, name: name.clone(), author: crate::settings::author(root), created_unix: now, last_played: now, clean: true,
        lineage: model::Lineage { origin_id: id.0, origin_name: name, depth: 0, ancestors: Vec::new() }, ..Default::default() };
    meta.refresh(parts);
    commit_state(&tmp.path, &build_state(&meta, parts)?, false)?;
    let _ = fs::hard_link(state_path(&tmp.path), prev_path(&tmp.path));
    fs::create_dir_all(worlds_dir(root))?;
    fs::rename(&tmp.path, worlds_dir(root).join(id.to_string()))?; fsx::sync_dir(&worlds_dir(root));
    open_in(root, &id.to_string()).map(|x| x.0)
}

pub(crate) fn open_in(root: &Path, id: &str) -> Result<(Store, WorldParts), SaveError> {
    Uuid::parse(id).ok_or(SaveError::NotFound)?;
    let dir = worlds_dir(root).join(id);
    if !dir.is_dir() {
        // A content migration that was cut between its two renames left the world in backups/.
        let b = find_backup(root, id).ok_or(SaveError::NotFound)?;
        fs::create_dir_all(worlds_dir(root))?; fs::rename(b, &dir)?;
    }
    if find_open(&dir).is_some() { return Err(SaveError::AlreadyOpen); }
    let mut lk = fsx::try_lock(&dir)?.ok_or(SaveError::AlreadyOpen)?;
    for f in ["state.tmp", "state.prev.tmp", "thumb.bin.tmp"] { let _ = fs::remove_file(dir.join(f)); }
    region::remove_tmp(&dir.join("regions"));

    let mut notices = Vec::new();
    // A damaged header can look like a newer version, so "newer" is only believed when the save before agrees.
    let (mut l, fallback) = match read_state(&state_path(&dir)) {
        Ok(l) => (l, false),
        Err(first) => match read_state(&prev_path(&dir)) { Ok(l) => (l, true), Err(SaveError::Newer) => return Err(SaveError::Newer), Err(_) => return Err(first) },
    };
    if fallback { notices.push(Notice::RestoredPreviousSave); }
    if l.dropped > 0 { notices.push(Notice::ItemsDropped(l.dropped)); }
    if fallback || !l.meta.clean {
        // The last session did not end cleanly: remove records of the checkpoint that never committed.
        Regions::new(dir.join("regions")).scrub_all(l.meta.committed)?;
        l.meta.clean = true;
        rewrite_meta(&if fallback { prev_path(&dir) } else { state_path(&dir) }, &dir, &l.meta, false)?;
    }
    if !l.remap.same_table { lk = migrate(root, &dir, id, &mut l, lk)?; notices.push(Notice::ContentUpdated); }

    let inner = Arc::new(Inner {
        dir: dir.clone(), id: id.to_string(), _lock: lk, regions: Regions::new(dir.join("regions")),
        overlay: Mutex::new(HashMap::new()), lost: Mutex::new(HashSet::new()), q: Mutex::new(Queue::default()), cv: Condvar::new(),
        committed: AtomicU32::new(l.meta.committed), remap: Mutex::new(Arc::new(l.remap)),
        meta_pub: Mutex::new(l.meta.public(id, fsx::dir_size(&dir))), status: Mutex::new(SaveStatus::Idle), notices: Mutex::new(notices),
        io: Mutex::new(Persist { meta: l.meta, marked: false }), fault: AtomicU8::new(0), dead: AtomicBool::new(false),
    });
    lock(&OPEN).push((dir, Arc::downgrade(&inner)));
    let worker = inner.clone();
    let thread = std::thread::Builder::new().name("save".into()).spawn(move || worker.work())?;
    Ok((Store { inner, thread: Some(thread) }, l.parts))
}

impl Store {
    /// A new world in the user's folder. `parts` is its first state.
    pub fn create(name: &str, parts: &WorldParts) -> Result<Store, SaveError> { create_in(&fsx::home(), name, parts) }
    /// Open by id. The returned parts are validated: anything broken was repaired or dropped (see `take_notices`).
    pub fn open(id: &str) -> Result<(Store, WorldParts), SaveError> { open_in(&fsx::home(), id) }
    pub fn id(&self) -> &str { &self.inner.id }
    pub fn meta(&self) -> WorldMeta { self.inner.meta_public() }
    /// Only edited sections are stored. None = generate it from the seed.
    pub fn section(&self, p: SectionPos) -> Option<Arc<Section>> {
        let key = region::key_of(p)?; let i = &self.inner;
        if let Some((_, s)) = lock(&i.overlay).get(&key) { return Some(s.clone()); }
        if lock(&i.lost).contains(&key) { return None; }
        let (raw_len, payload) = i.regions.with(region::region_of(key), i.committed(), |r| r.idx.contains_key(&key).then(|| r.read(key))).ok()??.or_else(|| { self.lose(key, p); None })?;
        let remap = lock(&i.remap).clone();
        match region::decompress(&payload, raw_len).and_then(|raw| model::decode_section(&raw, &remap)) { Some((s, _)) => Some(Arc::new(s)), None => { self.lose(key, p); None } }
    }
    fn lose(&self, key: Key, p: SectionPos) { if lock(&self.inner.lost).insert(key) { lock(&self.inner.notices).push(Notice::SectionLost(p)); } }
    /// Bit `y` set = section `y` of this column is stored.
    pub fn saved_mask(&self, c: ColumnPos) -> u8 {
        let i = &self.inner; let mut m = 0u8;
        if region::key_of(SectionPos::new(c.x, 0, c.z)).is_none() { return 0; }
        { let o = lock(&i.overlay); for y in 0..8u8 { if o.contains_key(&(c.x, c.z, y)) { m |= 1 << y; } } }
        m | i.regions.with(region::region_of((c.x, c.z, 0)), i.committed(), |r| r.idx.range((c.x, c.z, 0)..=(c.x, c.z, 7)).fold(0u8, |a, (k, _)| a | 1 << k.2)).unwrap_or(0)
    }
    pub fn has_column(&self, c: ColumnPos) -> bool { self.saved_mask(c) != 0 }
    /// Queue an atomic checkpoint. Never blocks. False = still busy with the last one, try later (keep your dirty set).
    pub fn save(&self, parts: WorldParts, dirty: Vec<(SectionPos, Arc<Section>)>, thumb: Option<crate::Thumb>) -> bool {
        let i = &self.inner;
        let mut q = lock(&i.q);
        if q.job.is_some() || q.busy || q.quit || i.dead.load(Ordering::Relaxed) { return false; }
        q.seq += 1; let seq = q.seq;
        { let mut r = lock(&i.remap); let mut n = (**r).clone(); n.set_runtime(&parts.creations); *r = Arc::new(n); }
        let mut job = Job { seq, parts, dirty: Vec::with_capacity(dirty.len()), thumb: thumb.filter(|t| t.len() == THUMB_BYTES) };
        { let mut o = lock(&i.overlay); for (p, s) in dirty { if let Some(k) = region::key_of(p) { o.insert(k, (seq, s.clone())); job.dirty.push((k, s)); } } }
        if let Some(old) = q.failed.take() {
            let have: HashSet<Key> = job.dirty.iter().map(|d| d.0).collect();
            job.dirty.extend(old.dirty.into_iter().filter(|d| !have.contains(&d.0)));
            if job.thumb.is_none() { job.thumb = old.thumb; }
        }
        job.dirty.sort_by_key(|d| d.0); job.dirty.dedup_by_key(|d| d.0);
        q.job = Some(job); i.cv.notify_all();
        true
    }
    /// Wait for queued writes (quit only).
    pub fn flush(&self) { self.inner.flush() }
    /// Wait at most `d`. True = everything is on disk.
    pub fn flush_timeout(&self, d: Duration) -> bool {
        let i = &self.inner; let end = Instant::now() + d;
        let mut q = lock(&i.q);
        if q.job.is_none() && !q.busy && let Some(j) = q.failed.take() { q.job = Some(j); i.cv.notify_all(); }
        while q.job.is_some() || q.busy { let Some(left) = end.checked_duration_since(Instant::now()) else { return false }; q = i.cv.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0; }
        q.failed.is_none()
    }
    pub fn status(&self) -> SaveStatus { lock(&self.inner.status).clone() }
    /// Things that happened to the files that the player should hear about. Each is returned once.
    pub fn take_notices(&self) -> Vec<Notice> { std::mem::take(&mut *lock(&self.inner.notices)) }
    /// Sections waiting in memory for their checkpoint.
    pub fn pending_sections(&self) -> usize { lock(&self.inner.overlay).len() }
    /// Tests: make the save thread stop dead at a step (1 mid-append, 2 before state, 3 mid-state, 4 before rename, 5 after rename), like a kill.
    #[doc(hidden)] pub fn inject_fault(&self, step: u8) { self.inner.fault.store(step, Ordering::Relaxed) }
    /// Tests: stop the save thread where it stands, as if the process had been killed between checkpoints.
    #[cfg(test)] pub(crate) fn kill(&self) { self.inner.dead.store(true, Ordering::Relaxed); let _g = lock(&self.inner.q); self.inner.cv.notify_all(); }
}
impl Drop for Store {
    fn drop(&mut self) {
        { let mut q = lock(&self.inner.q); q.quit = true; self.inner.cv.notify_all(); }
        if let Some(t) = self.thread.take() { let _ = t.join(); }
        lock(&OPEN).retain(|x| !std::ptr::eq(x.1.as_ptr(), Arc::as_ptr(&self.inner)));
    }
}

/// Run `f` on a world with its save thread idle and its files held still. Opens the world for the moment if needed.
pub(crate) fn with_world<T>(root: &Path, id: &str, f: impl FnOnce(&Inner, &mut Persist) -> Result<T, SaveError>) -> Result<T, SaveError> {
    Uuid::parse(id).ok_or(SaveError::NotFound)?;
    let dir = worlds_dir(root).join(id);
    let (inner, _own) = match find_open(&dir) { Some(i) => (i, None), None => { let s = open_in(root, id)?.0; (s.inner.clone(), Some(s)) } };
    inner.flush();
    let mut p = lock(&inner.io);
    let out = f(&inner, &mut p);
    drop(p); drop(inner);
    out
}
