//! The WSFILE container used by `state.bin`, `thumb.bin`, `.world` and `.wscreation`. One parser, one validator.
//! Layout: 32 B header, 40 B per section table entry, payloads back to back, 32 B BLAKE3 trailer.
use crate::{bad, SaveError};
use std::{fs::File, io::{self, Read, Write}, os::unix::fs::FileExt, path::Path};

pub const MAGIC: [u8; 8] = *b"WSFILE\x1A\n";
pub const FORMAT: u16 = 1;
pub const SCHEMA: u16 = 1;
pub const HEAD: usize = 32; pub const ENTRY: usize = 40; pub const TRAILER: usize = 32; pub const MAX_SECTIONS: usize = 16;
pub const F_WORLD: u8 = 1; pub const F_CREATION: u8 = 2; pub const F_LOCAL: u8 = 3;
pub const K_META: u16 = 1; pub const K_THUMB: u16 = 2; pub const K_RULES: u16 = 3; pub const K_HISTORY: u16 = 4; pub const K_STATE: u16 = 5; pub const K_CHUNKS: u16 = 8; pub const K_DEFS: u16 = 16;
pub const THUMB_BYTES: usize = crate::THUMB_W * crate::THUMB_H * 4;
pub const MAX_WORLD_FILE: u64 = 256 << 20; pub const MAX_CREATION_FILE: u64 = 4 << 20; pub const MAX_LOCAL_FILE: u64 = 160 << 20; pub const MAX_RAW_TOTAL: u64 = 1 << 30;
pub const CAP_META: u64 = 64 << 10; pub const CAP_RULES: u64 = 40 << 20; pub const CAP_HISTORY: u64 = 16 << 20; pub const CAP_STATE: u64 = 33 << 20; pub const CAP_CHUNKS: u64 = 224 << 20; pub const CAP_DEFS: u64 = 3 << 20;
/// zstd back-reference window allowed when reading: 8 MiB for sections, 256 KiB for voxel records.
pub const WLOG_SECTION: u32 = 23; pub const WLOG_RECORD: u32 = 18;

pub fn h256(b: &[u8]) -> [u8; 32] { *blake3::hash(b).as_bytes() }
pub fn h64(b: &[u8]) -> u64 { let mut a = [0u8; 8]; a.copy_from_slice(&h256(b)[..8]); u64::from_le_bytes(a) }
pub fn h128(b: &[u8]) -> [u8; 16] { let mut a = [0u8; 16]; a.copy_from_slice(&h256(b)[..16]); a }
pub fn first8(h: &blake3::Hash) -> u64 { let mut a = [0u8; 8]; a.copy_from_slice(&h.as_bytes()[..8]); u64::from_le_bytes(a) }

/// Largest raw size per section kind. None = a kind this version does not know.
fn cap(kind: u16) -> Option<u64> {
    Some(match kind { K_META => CAP_META, K_THUMB => THUMB_BYTES as u64, K_RULES => CAP_RULES, K_HISTORY => CAP_HISTORY, K_STATE => CAP_STATE, K_CHUNKS => CAP_CHUNKS, K_DEFS => CAP_DEFS, _ => return None })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub kind: u16, pub schema: u16, pub codec: u8, pub flags: u8, pub offset: u64, pub stored_len: u64, pub raw_len: u64, pub hash: u64 }
fn le16(b: &[u8], at: usize) -> u16 { u16::from_le_bytes([b[at], b[at + 1]]) }
fn le32(b: &[u8], at: usize) -> u32 { let mut a = [0u8; 4]; a.copy_from_slice(&b[at..at + 4]); u32::from_le_bytes(a) }
fn le64(b: &[u8], at: usize) -> u64 { let mut a = [0u8; 8]; a.copy_from_slice(&b[at..at + 8]); u64::from_le_bytes(a) }

/// Check the header and section table. `head` holds at least the first `HEAD + ENTRY * n` bytes of the file.
/// Sections of unknown kind that are marked optional are left out of the result.
pub fn parse(head: &[u8], actual_len: u64, expect: u8, max_len: u64) -> Result<Vec<Entry>, SaveError> {
    if head.len() < HEAD || head[..8] != MAGIC { return Err(bad("it is not a Worldshaper file")); }
    let ver = le16(head, 8);
    if ver > FORMAT { return Err(SaveError::Newer); }
    if ver == 0 { return Err(bad("the header is damaged")); }
    if head[10] != expect { return Err(bad("it is a different kind of Worldshaper file")); }
    let n = head[11] as usize;
    if n == 0 || n > MAX_SECTIONS || le32(head, 12) != 0 { return Err(bad("the header is damaged")); }
    let file_len = le64(head, 16);
    if file_len != actual_len { return Err(bad("the file is cut short or has extra data")); }
    if file_len > max_len { return Err(SaveError::TooBig); }
    let table_end = HEAD + ENTRY * n;
    if head.len() < table_end || file_len < (table_end + TRAILER) as u64 { return Err(bad("the header is damaged")); }
    let mut hasher = blake3::Hasher::new(); hasher.update(&head[..24]); hasher.update(&head[HEAD..table_end]);
    if first8(&hasher.finalize()) != le64(head, 24) { return Err(bad("the header is damaged")); }
    let (mut out, mut next, mut raw_total, mut seen) = (Vec::with_capacity(n), table_end as u64, 0u64, 0u32);
    for i in 0..n {
        let e = &head[HEAD + ENTRY * i..HEAD + ENTRY * (i + 1)];
        let x = Entry { kind: le16(e, 0), schema: le16(e, 2), codec: e[4], flags: e[5], offset: le64(e, 8), stored_len: le64(e, 16), raw_len: le64(e, 24), hash: le64(e, 32) };
        if x.codec > 1 || x.flags & !1 != 0 || le16(e, 6) != 0 || x.offset != next { return Err(bad("the section table is damaged")); }
        next = x.offset.checked_add(x.stored_len).filter(|v| *v <= file_len - TRAILER as u64).ok_or_else(|| bad("the section table is damaged"))?;
        if x.kind < 32 { if seen & (1 << x.kind) != 0 { return Err(bad("the section table is damaged")); } seen |= 1 << x.kind; }
        let Some(cap) = cap(x.kind) else { if x.flags & 1 == 1 { continue; } return Err(SaveError::Newer); };
        if x.schema > SCHEMA { return Err(SaveError::Newer); }
        if x.schema == 0 { return Err(bad("the section table is damaged")); }
        if x.raw_len > cap || (x.kind == K_THUMB && x.raw_len != cap) { return Err(SaveError::TooBig); }
        let stored_ok = if x.codec == 0 { x.stored_len == x.raw_len } else { x.stored_len <= x.raw_len + x.raw_len / 128 + 1024 };
        if !stored_ok { return Err(bad("the section table is damaged")); }
        raw_total += x.raw_len;
        out.push(x);
    }
    if next != file_len - TRAILER as u64 { return Err(bad("the section table is damaged")); }
    if raw_total > MAX_RAW_TOTAL { return Err(SaveError::TooBig); }
    Ok(out)
}

/// Streaming zstd decode that cannot be made to allocate or produce more than `raw_len`.
/// One frame, no dictionary, bounded window, exact length, no trailing bytes.
pub fn zstd_bounded(stored: &[u8], raw_len: usize, window_log: u32) -> Option<Vec<u8>> {
    let mut d = zstd::stream::read::Decoder::with_buffer(stored).ok()?.single_frame();
    d.window_log_max(window_log).ok()?;
    let mut out = Vec::with_capacity(raw_len.min(1 << 20));
    let n = (&mut d).take(raw_len as u64 + 1).read_to_end(&mut out).ok()?;
    if n != raw_len || !d.finish().is_empty() { return None; }
    Some(out)
}
/// Stored bytes of a section to raw bytes. The hash is checked before anything is decompressed.
pub fn unpack(e: &Entry, stored: &[u8]) -> Result<Vec<u8>, SaveError> {
    if stored.len() as u64 != e.stored_len || h64(stored) != e.hash { return Err(bad("a part of the file is damaged")); }
    if e.codec == 0 { return Ok(stored.to_vec()); }
    zstd_bounded(stored, e.raw_len as usize, WLOG_SECTION).ok_or_else(|| bad("a part of the file does not unpack"))
}

/// A file whose header and table passed `parse`.
pub struct Opened { pub file: File, pub len: u64, pub entries: Vec<Entry> }
pub fn open(path: &Path, expect: u8, max_len: u64) -> Result<Opened, SaveError> {
    let file = File::open(path)?;
    let md = file.metadata()?;
    if !md.is_file() { return Err(bad("it is not a file")); }
    let len = md.len();
    if len > max_len { return Err(SaveError::TooBig); }
    let mut head = vec![0u8; (HEAD + ENTRY * MAX_SECTIONS).min(len as usize)];
    file.read_exact_at(&mut head, 0)?;
    let entries = parse(&head, len, expect, max_len)?;
    Ok(Opened { file, len, entries })
}
impl Opened {
    pub fn entry(&self, kind: u16) -> Option<&Entry> { self.entries.iter().find(|e| e.kind == kind) }
    pub fn stored(&self, e: &Entry) -> Result<Vec<u8>, SaveError> {
        let mut b = vec![0u8; e.stored_len as usize];
        self.file.read_exact_at(&mut b, e.offset)?;
        Ok(b)
    }
    pub fn raw(&self, kind: u16) -> Result<Vec<u8>, SaveError> {
        let e = self.entry(kind).ok_or_else(|| bad("a required part is missing"))?;
        if e.kind == K_CHUNKS { return Err(bad("a part of the file is damaged")); } // terrain is streamed, never held whole
        unpack(e, &self.stored(e)?)
    }
    /// Hash the whole file against its trailer. Returns the trailer (the snapshot hash is its first 16 bytes).
    pub fn verify(&self) -> Result<[u8; 32], SaveError> {
        let body = self.len - TRAILER as u64;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; 1 << 20]; let mut at = 0u64;
        while at < body {
            let n = ((body - at) as usize).min(buf.len());
            self.file.read_exact_at(&mut buf[..n], at)?; hasher.update(&buf[..n]); at += n as u64;
        }
        let mut t = [0u8; 32]; self.file.read_exact_at(&mut t, body)?;
        if hasher.finalize().as_bytes() != &t { return Err(bad("the file is damaged")); }
        Ok(t)
    }
}

/// A section ready to be written. `data` None = the caller streams exactly `stored_len` bytes itself.
pub struct Sec { pub kind: u16, pub codec: u8, pub raw_len: u64, pub stored_len: u64, pub hash: u64, pub data: Option<Vec<u8>> }
pub fn sec_raw(kind: u16, raw: Vec<u8>) -> Sec { Sec { kind, codec: 0, raw_len: raw.len() as u64, stored_len: raw.len() as u64, hash: h64(&raw), data: Some(raw) } }
pub fn sec_zstd(kind: u16, raw: &[u8], level: i32) -> io::Result<Sec> {
    let z = zstd::bulk::compress(raw, level)?;
    Ok(Sec { kind, codec: 1, raw_len: raw.len() as u64, stored_len: z.len() as u64, hash: h64(&z), data: Some(z) })
}
/// Copy an already stored section as it is.
pub fn sec_stored(e: &Entry, stored: Vec<u8>) -> Sec { Sec { kind: e.kind, codec: e.codec, raw_len: e.raw_len, stored_len: e.stored_len, hash: e.hash, data: Some(stored) } }

pub fn head_bytes(file_kind: u8, secs: &[Sec]) -> Vec<u8> {
    let n = secs.len(); let table_end = HEAD + ENTRY * n;
    let mut b = vec![0u8; table_end];
    let mut off = table_end as u64;
    for (i, s) in secs.iter().enumerate() {
        let e = &mut b[HEAD + ENTRY * i..HEAD + ENTRY * (i + 1)];
        e[0..2].copy_from_slice(&s.kind.to_le_bytes()); e[2..4].copy_from_slice(&SCHEMA.to_le_bytes()); e[4] = s.codec;
        e[8..16].copy_from_slice(&off.to_le_bytes()); e[16..24].copy_from_slice(&s.stored_len.to_le_bytes()); e[24..32].copy_from_slice(&s.raw_len.to_le_bytes()); e[32..40].copy_from_slice(&s.hash.to_le_bytes());
        off += s.stored_len;
    }
    b[..8].copy_from_slice(&MAGIC); b[8..10].copy_from_slice(&FORMAT.to_le_bytes()); b[10] = file_kind; b[11] = n as u8;
    b[16..24].copy_from_slice(&(off + TRAILER as u64).to_le_bytes());
    let mut hasher = blake3::Hasher::new(); hasher.update(&b[..24]); hasher.update(&b[HEAD..]);
    let th = first8(&hasher.finalize());
    b[24..32].copy_from_slice(&th.to_le_bytes());
    b
}
/// Whole file in memory. Every section must carry its data.
pub fn build(file_kind: u8, secs: &[Sec]) -> Vec<u8> {
    let mut b = head_bytes(file_kind, secs);
    for s in secs { if let Some(d) = &s.data { b.extend_from_slice(d); } }
    let t = h256(&b); b.extend_from_slice(&t);
    b
}
/// Writer that hashes what passes through, for files too large to hold in memory.
pub struct HashWrite<W: Write> { pub w: W, hasher: blake3::Hasher, pub n: u64 }
impl<W: Write> HashWrite<W> {
    pub fn new(w: W) -> Self { HashWrite { w, hasher: blake3::Hasher::new(), n: 0 } }
    /// Append the trailer. Returns the writer, the trailer and the total length.
    pub fn finish(mut self) -> io::Result<(W, [u8; 32], u64)> {
        let t = *self.hasher.finalize().as_bytes(); self.w.write_all(&t)?;
        Ok((self.w, t, self.n + TRAILER as u64))
    }
}
impl<W: Write> Write for HashWrite<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { let n = self.w.write(b)?; self.hasher.update(&b[..n]); self.n += n as u64; Ok(n) }
    fn flush(&mut self) -> io::Result<()> { self.w.flush() }
}
