//! Files: where things live, durable writes, locks, ids, trash. No name on disk ever comes from inside a file.
use std::{fs::{self, File, OpenOptions}, io::{self, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}};
#[cfg(unix)] use std::{ffi::CString, os::{fd::AsRawFd, unix::ffi::OsStrExt}};
/// Positioned reads and writes: the Unix trait, or its Windows stand-in (platform_windows.rs, docs/build/windows.md).
#[cfg(unix)] pub use std::os::unix::fs::FileExt;
#[cfg(windows)] pub use crate::platform_windows::FileExt;
#[cfg(windows)] use crate::platform_windows as win;

static DURABLE: AtomicBool = AtomicBool::new(true);
/// Tests switch real fsync off: a killed process loses nothing the kernel already has, only a power cut does.
#[cfg(test)] pub fn set_durable(on: bool) { DURABLE.store(on, Ordering::Relaxed) }
pub fn durable() -> bool { DURABLE.load(Ordering::Relaxed) }

/// `full` = F_FULLFSYNC (reaches the platter), otherwise F_BARRIERFSYNC (ordered, much cheaper).
pub fn sync(f: &File, full: bool) -> io::Result<()> {
    if !durable() { return Ok(()); }
    #[cfg(target_os = "macos")]
    { let r = unsafe { libc::fcntl(f.as_raw_fd(), if full { libc::F_FULLFSYNC } else { libc::F_BARRIERFSYNC }) }; if r == -1 { f.sync_all() } else { Ok(()) } }
    #[cfg(windows)]
    { let _ = full; win::sync(f) }
}
pub fn sync_dir(p: &Path) { if durable() && let Ok(d) = File::open(p) { let _ = d.sync_all(); } }
pub fn tmp_path(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(".tmp"); PathBuf::from(s) }
pub fn write_atomic(path: &Path, bytes: &[u8], full: bool) -> io::Result<()> {
    let tmp = tmp_path(path);
    { let mut f = File::create(&tmp)?; f.write_all(bytes)?; sync(&f, full)?; }
    fs::rename(&tmp, path)?;
    if let Some(d) = path.parent() { sync_dir(d); }
    Ok(())
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    #[cfg(unix)]
    if unsafe { libc::getentropy(b.as_mut_ptr().cast(), N) } == 0 { return b; }
    #[cfg(windows)]
    if win::random(&mut b) { return b; }
    #[cfg(unix)]
    if let Ok(mut f) = File::open("/dev/urandom") && io::Read::read_exact(&mut f, &mut b).is_ok() { return b; }
    let mut s = now_unix() ^ ((std::process::id() as u64) << 32) ^ (&b as *const _ as u64);
    for v in &mut b { s = ws_types::rng::mix(s); *v = s as u8; }
    b
}
pub fn now_unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Random (v4) id. Never feeds the simulation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Uuid(pub [u8; 16]);
impl Uuid {
    pub fn new() -> Uuid { let mut b = random::<16>(); b[6] = b[6] & 0x0F | 0x40; b[8] = b[8] & 0x3F | 0x80; Uuid(b) }
    /// Canonical lowercase form only, so the text is always exactly the directory name.
    pub fn parse(s: &str) -> Option<Uuid> {
        let b = s.as_bytes(); if b.len() != 36 { return None; }
        let mut out = [0u8; 16]; let mut n = 0;
        for (i, &c) in b.iter().enumerate() {
            if matches!(i, 8 | 13 | 18 | 23) { if c != b'-' { return None; } continue; }
            let v = match c { b'0'..=b'9' => c - b'0', b'a'..=b'f' => c - b'a' + 10, _ => return None };
            if n % 2 == 0 { out[n / 2] = v << 4 } else { out[n / 2] |= v }
            n += 1;
        }
        Some(Uuid(out))
    }
}
impl std::fmt::Display for Uuid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (i, b) in self.0.iter().enumerate() { if matches!(i, 4 | 6 | 8 | 10) { f.write_str("-")?; } write!(f, "{b:02x}")?; }
        Ok(())
    }
}
pub fn hex(b: &[u8]) -> String { let mut s = String::with_capacity(b.len() * 2); for v in b { s.push_str(&format!("{v:02x}")); } s }

/// `$WORLDSHAPER_HOME`, else `~/Library/Application Support/Worldshaper` (Windows: `%APPDATA%\Worldshaper`). Unit tests never see the real folder.
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("WORLDSHAPER_HOME") && !h.is_empty() { return PathBuf::from(h); }
    #[cfg(test)]
    { std::env::temp_dir().join(format!("worldshaper-test-{}", std::process::id())) }
    #[cfg(all(not(test), not(windows)))]
    { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Worldshaper") }
    #[cfg(all(not(test), windows))]
    { win::default_home() }
}
/// The real Trash is used only for the real home folder.
pub fn system_trash_allowed() -> bool { !cfg!(test) && std::env::var_os("WORLDSHAPER_HOME").is_none_or(|h| h.is_empty()) }

pub struct Lock(#[allow(dead_code)] File);
/// None = another instance has this world open.
pub fn try_lock(dir: &Path) -> io::Result<Option<Lock>> {
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("world.lock"))?;
    // A process being spawned holds copies of our descriptors for an instant, and with them a lock we just
    // released. So "busy" is only believed after it has stayed busy for a quarter of a second.
    for attempt in 0..26 {
        #[cfg(unix)]
        {
            if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 { return Ok(Some(Lock(f))); }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::WouldBlock { return Err(e); }
        }
        #[cfg(windows)]
        if win::try_lock(&f)? { return Ok(Some(Lock(f))); }
        if attempt < 25 { std::thread::sleep(std::time::Duration::from_millis(10)); }
    }
    Ok(None)
}

#[cfg(unix)]
fn cpath(p: &Path) -> io::Result<CString> { CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput)) }
/// APFS copy-on-write clone, or a plain copy where that is not possible. `dst` must not exist.
pub fn clone_dir(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    { let (a, b) = (cpath(src)?, cpath(dst)?); if unsafe { libc::clonefile(a.as_ptr(), b.as_ptr(), 0) } == 0 { return Ok(()); } copy_dir(src, dst, 0) }
    #[cfg(windows)]
    { win::clone_dir(src, dst) }
}
#[cfg(unix)]
fn copy_dir(src: &Path, dst: &Path, depth: u8) -> io::Result<()> {
    if depth > 4 { return Ok(()); }
    fs::create_dir(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?; let t = e.file_type()?;
        if t.is_dir() { copy_dir(&e.path(), &dst.join(e.file_name()), depth + 1)?; } else if t.is_file() { fs::copy(e.path(), dst.join(e.file_name()))?; }
    }
    Ok(())
}
pub fn dir_size(p: &Path) -> u64 {
    fn walk(p: &Path, depth: u8) -> u64 {
        let Ok(rd) = fs::read_dir(p) else { return 0 };
        rd.flatten().map(|e| match e.file_type() { Ok(t) if t.is_dir() && depth < 3 => walk(&e.path(), depth + 1), Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0), _ => 0 }).sum()
    }
    walk(p, 0)
}

/// Move to the macOS Trash (Windows: the Recycle Bin). With `$WORLDSHAPER_HOME` set (tests, bots) it goes to `<root>/trash` instead.
pub fn trash(root: &Path, path: &Path) -> io::Result<()> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if system_trash_allowed() {
        if system_trash(path) { return Ok(()); }
        #[cfg(unix)]
        if let Some(h) = std::env::var_os("HOME") && fs::rename(path, PathBuf::from(h).join(".Trash").join(format!("{name} {}", Uuid::new()))).is_ok() { return Ok(()); }
    }
    let t = root.join("trash"); fs::create_dir_all(&t)?;
    fs::rename(path, t.join(format!("{name}.{}", Uuid::new())))
}
#[cfg(windows)]
fn system_trash(path: &Path) -> bool { win::recycle(path) }
#[cfg(target_os = "macos")]
fn system_trash(path: &Path) -> bool {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let Some(s) = path.to_str() else { return false };
    #[allow(unused_unsafe)]
    unsafe {
        let fm = NSFileManager::defaultManager();
        let url = NSURL::fileURLWithPath(&NSString::from_str(s));
        fm.trashItemAtURL_resultingItemURL_error(&url, None).is_ok()
    }
}
/// Lower the calling thread to utility priority (the save thread must never compete with frames).
#[cfg(target_os = "macos")]
pub fn utility_priority() { unsafe { pthread_set_qos_class_self_np(0x11 /* QOS_CLASS_UTILITY */, 0); } }
#[cfg(windows)]
pub use crate::platform_windows::utility_priority;
#[cfg(target_os = "macos")]
unsafe extern "C" { fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32; }
