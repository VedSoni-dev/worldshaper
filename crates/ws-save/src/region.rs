//! Region files: append-only voxel section records, one file per 16x16 columns.
//! A record is live when its checkpoint number is not above the committed one and it is the newest such record
//! for its section. Records above the committed number belong to a checkpoint that never finished.
use crate::{fsx::{self, FileExt}, wsfile::{zstd_bounded, WLOG_RECORD}};
use std::{collections::{BTreeMap, HashMap}, fs::{self, File, OpenOptions}, io::{self, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex}};
use ws_types::SectionPos;

pub const REG_HEAD: u64 = 16; pub const REC_HEAD: usize = 32;
/// ws-voxel's worst case is 163,844 bytes.
pub const RAW_CAP: usize = 256 << 10; pub const STORED_CAP: usize = RAW_CAP + RAW_CAP / 128 + 1024;
pub const MAX_COORD: i32 = 262_144; pub const MAX_RECORDS: usize = 131_072; pub const MAX_REGIONS: usize = 16_384;
const OPEN_FILES: usize = 32;
/// Compaction thresholds; tests lower them.
pub static COMPACT_MIN: AtomicU64 = AtomicU64::new(1 << 20);
pub static COMPACT_MAX: AtomicU64 = AtomicU64::new(64 << 20);

/// (column x, column z, section y).
pub type Key = (i32, i32, u8);
pub fn key_of(p: SectionPos) -> Option<Key> { ((0..8).contains(&p.y) && p.x.unsigned_abs() <= MAX_COORD as u32 && p.z.unsigned_abs() <= MAX_COORD as u32).then_some((p.x, p.z, p.y as u8)) }
pub fn region_of(k: Key) -> (i32, i32) { (k.0 >> 4, k.1 >> 4) }
pub fn region_path(dir: &Path, r: (i32, i32)) -> PathBuf { dir.join(format!("{}.{}.wsr", r.0, r.1)) }
fn region_header(r: (i32, i32)) -> [u8; 16] { let mut h = [0u8; 16]; h[..4].copy_from_slice(b"WSRG"); h[4] = 1; h[8..12].copy_from_slice(&r.0.to_le_bytes()); h[12..16].copy_from_slice(&r.1.to_le_bytes()); h }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecHead { pub key: Key, pub generation: u32, pub raw: u32, pub stored: u32, pub hash: u64 }
fn le32(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) }
/// Structure only; the hash is checked against the payload separately. `Err(true)` = written by a newer version.
pub fn parse_head(h: &[u8]) -> Result<RecHead, bool> {
    if h.len() < REC_HEAD || h[0] != 1 || h[2] != 1 || h[3] > 7 { return Err(false); }
    if h[1] != 1 { return Err(h[1] > 1); }
    let (cx, cz) = (le32(h, 4) as i32, le32(h, 8) as i32);
    let (raw, stored) = (le32(h, 16), le32(h, 20));
    if cx.unsigned_abs() > MAX_COORD as u32 || cz.unsigned_abs() > MAX_COORD as u32 || raw == 0 || raw as usize > RAW_CAP || stored == 0 || stored as usize > STORED_CAP { return Err(false); }
    let mut a = [0u8; 8]; a.copy_from_slice(&h[24..32]);
    Ok(RecHead { key: (cx, cz, h[3]), generation: le32(h, 12), raw, stored, hash: u64::from_le_bytes(a) })
}
pub fn head24(key: Key, generation: u32, raw: u32, stored: u32) -> [u8; 24] {
    let mut h = [0u8; 24]; h[0] = 1; h[1] = 1; h[2] = 1; h[3] = key.2;
    h[4..8].copy_from_slice(&key.0.to_le_bytes()); h[8..12].copy_from_slice(&key.1.to_le_bytes()); h[12..16].copy_from_slice(&generation.to_le_bytes());
    h[16..20].copy_from_slice(&raw.to_le_bytes()); h[20..24].copy_from_slice(&stored.to_le_bytes()); h
}
pub fn rec_hash(head24: &[u8], payload: &[u8]) -> u64 { let mut x = blake3::Hasher::new(); x.update(head24); x.update(payload); crate::wsfile::first8(&x.finalize()) }
/// Append one record (header, hash, compressed payload) to `out`.
pub fn push_record(out: &mut Vec<u8>, key: Key, generation: u32, raw_len: u32, payload: &[u8]) -> RecHead {
    let h = head24(key, generation, raw_len, payload.len() as u32); let hash = rec_hash(&h, payload);
    out.extend_from_slice(&h); out.extend_from_slice(&hash.to_le_bytes()); out.extend_from_slice(payload);
    RecHead { key, generation, raw: raw_len, stored: payload.len() as u32, hash }
}
pub fn compress(raw: &[u8]) -> io::Result<Vec<u8>> { zstd::bulk::compress(raw, 3) }
pub fn decompress(payload: &[u8], raw_len: u32) -> Option<Vec<u8>> { zstd_bounded(payload, raw_len as usize, WLOG_RECORD) }

/// Sliding read window, so scanning never holds a whole file.
struct Window<'a> { f: &'a File, buf: Vec<u8>, start: u64, len: u64 }
impl Window<'_> {
    fn get(&mut self, off: u64, n: usize) -> io::Result<&[u8]> {
        if off < self.start || off + n as u64 > self.start + self.buf.len() as u64 {
            let want = (n.max(1 << 20) as u64).min(self.len - off) as usize;
            self.buf.resize(want, 0); self.f.read_exact_at(&mut self.buf, off)?; self.start = off;
        }
        let a = (off - self.start) as usize; Ok(&self.buf[a..a + n])
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Found { pub head: RecHead, pub off: u64 }
pub struct Scan { /** every intact record, in file order */ pub recs: Vec<Found>, /** end of the last intact record */ pub end: u64 }
/// Read a region file from the start. A damaged stretch is skipped: the scan picks up at the next intact record.
pub fn scan(f: &File, r: (i32, i32)) -> io::Result<Scan> {
    let len = f.metadata()?.len();
    let mut out = Scan { recs: Vec::new(), end: REG_HEAD };
    let mut w = Window { f, buf: Vec::new(), start: 0, len };
    if len < REG_HEAD || w.get(0, 16)? != region_header(r) { out.end = 0; return Ok(out); }
    let mut off = REG_HEAD;
    while off + REC_HEAD as u64 <= len {
        if let Ok(h) = parse_head(w.get(off, REC_HEAD)?) && region_of(h.key) == r && off + (REC_HEAD + h.stored as usize) as u64 <= len {
            let b = w.get(off, REC_HEAD + h.stored as usize)?;
            if rec_hash(&b[..24], &b[REC_HEAD..]) == h.hash { out.recs.push(Found { head: h, off }); off += (REC_HEAD + h.stored as usize) as u64; out.end = off; continue; }
        }
        off += 1;
    }
    Ok(out)
}
/// Newest record per section among those not above `committed`.
pub fn live(recs: &[Found], committed: u32) -> BTreeMap<Key, Found> {
    let mut m: BTreeMap<Key, Found> = BTreeMap::new();
    for f in recs { if f.head.generation <= committed && m.get(&f.head.key).is_none_or(|o| o.head.generation <= f.head.generation) { m.insert(f.head.key, *f); } }
    m
}
/// Record payload at a known place, hash checked again (bytes can rot after the scan).
pub fn read_payload(f: &File, at: &Found) -> Option<Vec<u8>> {
    let mut b = vec![0u8; REC_HEAD + at.head.stored as usize];
    f.read_exact_at(&mut b, at.off).ok()?;
    if parse_head(&b).ok()? != at.head || rec_hash(&b[..24], &b[REC_HEAD..]) != at.head.hash { return None; }
    b.drain(..REC_HEAD); Some(b)
}
/// All region files of a world directory, by number.
pub fn list_files(dir: &Path) -> Vec<((i32, i32), PathBuf)> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() {
        let name = e.file_name(); let Some(name) = name.to_str() else { continue };
        let mut it = name.split('.');
        if let (Some(a), Some(b), Some("wsr"), None) = (it.next(), it.next(), it.next(), it.next()) && let (Ok(x), Ok(z)) = (a.parse::<i32>(), b.parse::<i32>()) && format!("{x}.{z}.wsr") == name { v.push(((x, z), e.path())); }
    } }
    v.sort(); v
}
pub fn remove_tmp(dir: &Path) { if let Ok(rd) = fs::read_dir(dir) { for e in rd.flatten() { if e.file_name().to_string_lossy().ends_with(".tmp") { let _ = fs::remove_file(e.path()); } } } }

pub struct Region {
    r: (i32, i32), path: PathBuf, loaded: bool, file: Option<File>, used: u64,
    pub idx: BTreeMap<Key, Found>,
    /// Bytes of the file that are known good; anything beyond is cut before the next append.
    pub len: u64,
    /// Size after the last compaction: no second pass until the file has grown again.
    floor: u64,
}
impl Region {
    fn file(&mut self) -> io::Result<&File> {
        if self.file.is_none() { self.file = Some(OpenOptions::new().read(true).write(true).open(&self.path)?); }
        self.file.as_ref().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn load(&mut self, committed: u32) -> io::Result<()> {
        if self.loaded { return Ok(()); }
        match OpenOptions::new().read(true).write(true).open(&self.path) {
            Ok(f) => { let s = scan(&f, self.r)?; self.idx = live(&s.recs, committed); self.len = s.end; self.file = Some(f); }
            Err(e) if e.kind() == io::ErrorKind::NotFound => { self.idx.clear(); self.len = 0; }
            Err(e) => return Err(e),
        }
        self.loaded = true; Ok(())
    }
    pub fn read(&mut self, key: Key) -> Option<(u32, Vec<u8>)> {
        let at = *self.idx.get(&key)?;
        let p = read_payload(self.file().ok()?, &at)?;
        Some((at.head.raw, p))
    }
    /// Write `bytes` after the known-good part. Returns where they start. Nothing is live until `commit`.
    pub fn append(&mut self, bytes: &[u8]) -> io::Result<u64> {
        if self.len < REG_HEAD {
            if let Some(d) = self.path.parent() { fs::create_dir_all(d)?; }
            let f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&self.path)?;
            f.write_all_at(&region_header(self.r), 0)?; self.file = Some(f); self.len = REG_HEAD;
        }
        let at = self.len; let f = self.file()?;
        if f.metadata()?.len() != at { f.set_len(at)?; }
        f.write_all_at(bytes, at)?;
        Ok(at)
    }
    pub fn sync(&mut self) -> io::Result<()> { let f = self.file()?; fsx::sync(f, false) }
    pub fn commit(&mut self, new: &[Found], end: u64) { for f in new { self.idx.insert(f.head.key, *f); } self.len = self.len.max(end); }
    pub fn waste(&self) -> u64 { self.len.saturating_sub(REG_HEAD + self.idx.values().map(|f| (REC_HEAD + f.head.stored as usize) as u64).sum::<u64>()) }
    /// Rewrite the file with only `keep` (given in the order to write). Atomic: tmp, sync, rename.
    fn rewrite(&mut self, keep: &[Found], committed: u32) -> io::Result<()> {
        let tmp = fsx::tmp_path(&self.path);
        let mut out = io::BufWriter::new(File::create(&tmp)?);
        out.write_all(&region_header(self.r))?;
        { let f = self.file()?; for k in keep { let mut b = vec![0u8; REC_HEAD + k.head.stored as usize]; f.read_exact_at(&mut b, k.off)?; out.write_all(&b)?; } }
        let f = out.into_inner().map_err(|e| e.into_error())?; fsx::sync(&f, false)?; drop(f);
        // Windows: close our handle first, an open file is only replaceable on recent versions.
        #[cfg(windows)] { self.file = None; }
        fs::rename(&tmp, &self.path)?;
        if let Some(d) = self.path.parent() { fsx::sync_dir(d); }
        self.file = None; self.loaded = false; self.load(committed)
    }
    /// Drop records no committed state can need: per section keep the newest at `committed` and at `committed - 1`
    /// (the previous state file may still be opened).
    pub fn compact(&mut self, committed: u32) -> io::Result<u64> {
        let before = self.len;
        let r = self.r; let s = scan(self.file()?, r)?;
        let (a, b) = (live(&s.recs, committed), live(&s.recs, committed.saturating_sub(1)));
        let mut keep: Vec<Found> = a.values().chain(b.values()).copied().collect();
        keep.sort_by_key(|f| (f.head.generation, f.off)); keep.dedup_by_key(|f| f.off);
        self.rewrite(&keep, committed)?; self.floor = self.len;
        Ok(before.saturating_sub(self.len))
    }
    /// After an unclean stop: physically remove records of checkpoints that never committed, so their numbers can be reused.
    pub fn scrub(&mut self, committed: u32) -> io::Result<()> {
        if self.len < REG_HEAD { return Ok(()); }
        let r = self.r; let s = scan(self.file()?, r)?;
        if s.recs.iter().all(|f| f.head.generation <= committed) { return Ok(()); }
        let keep: Vec<Found> = s.recs.iter().filter(|f| f.head.generation <= committed).copied().collect();
        self.rewrite(&keep, committed)
    }
}

/// The region files of one open world.
pub struct Regions { pub dir: PathBuf, map: Mutex<HashMap<(i32, i32), Arc<Mutex<Region>>>>, clock: AtomicU64 }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
impl Regions {
    pub fn new(dir: PathBuf) -> Self { Regions { dir, map: Mutex::new(HashMap::new()), clock: AtomicU64::new(1) } }
    /// Run `f` on a region with its index loaded (first touch reads the file once).
    pub fn with<T>(&self, r: (i32, i32), committed: u32, f: impl FnOnce(&mut Region) -> T) -> io::Result<T> {
        let (reg, n) = { let mut m = lock(&self.map); let n = m.len();
            (m.entry(r).or_insert_with(|| Arc::new(Mutex::new(Region { r, path: region_path(&self.dir, r), loaded: false, file: None, used: 0, idx: BTreeMap::new(), len: 0, floor: 0 }))).clone(), n) };
        let now = self.clock.fetch_add(1, Ordering::Relaxed);
        let out = { let mut g = lock(&reg); g.load(committed)?; g.used = now; f(&mut g) };
        if n > OPEN_FILES && now.is_multiple_of(16) { self.trim(); }
        Ok(out)
    }
    /// Keep at most `OPEN_FILES` descriptors: close the least recently used.
    fn trim(&self) {
        let m = lock(&self.map);
        let mut open: Vec<(u64, &Arc<Mutex<Region>>)> = m.values().filter_map(|r| r.try_lock().ok().filter(|g| g.file.is_some()).map(|g| (g.used, r))).collect();
        if open.len() <= OPEN_FILES { return; }
        open.sort_by_key(|x| x.0);
        for (_, r) in &open[..open.len() - OPEN_FILES] { if let Ok(mut g) = r.try_lock() { g.file = None; } }
    }
    pub fn scrub_all(&self, committed: u32) -> io::Result<()> {
        remove_tmp(&self.dir);
        for (r, _) in list_files(&self.dir) { self.with(r, committed, |g| g.scrub(committed))??; }
        Ok(())
    }
    /// At most one region per call: the one wasting the most space, if it is over the thresholds.
    pub fn compact_one(&self, committed: u32) -> u64 {
        let (min, max) = (COMPACT_MIN.load(Ordering::Relaxed), COMPACT_MAX.load(Ordering::Relaxed));
        let pick = { let m = lock(&self.map);
            m.iter().filter_map(|(r, g)| { let g = g.try_lock().ok()?; let w = g.waste(); (g.len > g.floor + g.floor / 4 && ((g.len > min && w * 2 > g.len) || (g.len > max && w > 0))).then_some((w, *r)) }).max() };
        let Some((_, r)) = pick else { return 0 };
        match self.with(r, committed, |g| g.compact(committed)) { Ok(Ok(n)) => n, Ok(Err(e)) | Err(e) => { log::warn!("save: compaction failed: {e}"); 0 } }
    }
}

/// Collects records for many regions and appends them in batches. Used by import and migration.
pub struct RegionWriter { dir: PathBuf, bufs: BTreeMap<(i32, i32), Vec<u8>>, held: usize, made: std::collections::HashSet<(i32, i32)>, pub records: u32 }
impl RegionWriter {
    pub fn new(dir: PathBuf) -> Self { RegionWriter { dir, bufs: BTreeMap::new(), held: 0, made: Default::default(), records: 0 } }
    /// False = the world spans more region files than any real one could.
    pub fn push(&mut self, key: Key, generation: u32, raw_len: u32, payload: &[u8]) -> io::Result<bool> {
        let r = region_of(key);
        if !self.made.contains(&r) && !self.bufs.contains_key(&r) && self.made.len() + self.bufs.len() >= MAX_REGIONS { return Ok(false); }
        let b = self.bufs.entry(r).or_default(); let before = b.len();
        push_record(b, key, generation, raw_len, payload);
        self.held += b.len() - before; self.records += 1;
        if self.held > 8 << 20 { self.flush()?; }
        Ok(true)
    }
    pub fn flush(&mut self) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        for (r, b) in std::mem::take(&mut self.bufs) {
            let p = region_path(&self.dir, r);
            let mut f = OpenOptions::new().append(true).create(true).open(&p)?;
            if self.made.insert(r) { f.write_all(&region_header(r))?; }
            f.write_all(&b)?; fsx::sync(&f, false)?;
        }
        self.held = 0; Ok(())
    }
}
