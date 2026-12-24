//! Windows 10/11 replacements for the macOS calls in `fsx.rs`. Compiled only for Windows; never tested on a real
//! machine from the Mac build host, see docs/build/windows.md.
//!
//! macOS                                   Windows
//! F_FULLFSYNC / F_BARRIERFSYNC            FlushFileBuffers (`File::sync_all`)
//! getentropy                              RtlGenRandom
//! flock                                   LockFileEx (`File::try_lock`)
//! clonefile                               plain copy
//! NSFileManager trashItemAtURL            SHFileOperationW with FOF_ALLOWUNDO (Recycle Bin)
//! pthread QoS utility                     THREAD_PRIORITY_BELOW_NORMAL
//! ~/Library/Application Support           %APPDATA%
//! pread / pwrite (`unix::fs::FileExt`)    `FileExt` below, over seek_read / seek_write
use std::{ffi::c_void, fs::{self, File}, io, os::windows::{ffi::OsStrExt, fs::FileExt as WinFileExt}, path::{Path, PathBuf}};

/// The three positioned calls the save code uses, with the Unix names. Unlike pread these move the file cursor,
/// which nothing in this crate relies on: every read and write of a region or `.world` file names its offset.
pub trait FileExt {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
    fn read_exact_at(&self, buf: &mut [u8], offset: u64) -> io::Result<()>;
    fn write_all_at(&self, buf: &[u8], offset: u64) -> io::Result<()>;
}
impl FileExt for File {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        match self.seek_read(buf, offset) {
            // Reading at or past the end is "0 bytes" on Unix and an error here.
            Err(e) if e.raw_os_error() == Some(38 /* ERROR_HANDLE_EOF */) => Ok(0),
            r => r,
        }
    }
    fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match FileExt::read_at(self, buf, offset) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Ok(n) => { buf = &mut buf[n..]; offset += n as u64; }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.seek_write(buf, offset) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(n) => { buf = &buf[n..]; offset += n as u64; }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[repr(C)]
struct ShFileOp { hwnd: *mut c_void, func: u32, from: *const u16, to: *const u16, flags: u16, aborted: i32, mappings: *mut c_void, title: *const u16 }
#[link(name = "advapi32")]
unsafe extern "system" { #[link_name = "SystemFunction036"] fn RtlGenRandom(buf: *mut u8, len: u32) -> u8; }
#[link(name = "shell32")]
unsafe extern "system" { fn SHFileOperationW(op: *mut ShFileOp) -> i32; }
#[link(name = "kernel32")]
unsafe extern "system" { fn GetCurrentThread() -> *mut c_void; fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32; }

/// Both durability levels are FlushFileBuffers: Windows has no cheaper ordered barrier.
pub fn sync(f: &File) -> io::Result<()> { f.sync_all() }

/// False = the system generator refused; the caller falls back to its own mixer.
pub fn random(b: &mut [u8]) -> bool {
    // SAFETY: the buffer is ours and its exact length is passed.
    b.is_empty() || unsafe { RtlGenRandom(b.as_mut_ptr(), b.len() as u32) } != 0
}

/// `%APPDATA%\Worldshaper` (roaming, like other games' saves), else beside the user profile.
pub fn default_home() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("APPDATA").or_else(|| var("USERPROFILE").map(|p| p.join("AppData").join("Roaming"))).unwrap_or_else(std::env::temp_dir).join("Worldshaper")
}

/// Ok(false) = another instance holds the lock. The lock goes when the file is closed.
pub fn try_lock(f: &File) -> io::Result<bool> {
    match f.try_lock() {
        Ok(()) => Ok(true),
        Err(fs::TryLockError::WouldBlock) => Ok(false),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

/// A plain recursive copy. `world.lock` is left out: the open world holds a byte-range lock on it, which makes
/// reading it an error here, and the copy gets its own.
pub fn clone_dir(src: &Path, dst: &Path) -> io::Result<()> {
    fn copy(src: &Path, dst: &Path, depth: u8) -> io::Result<()> {
        if depth > 4 { return Ok(()); }
        fs::create_dir(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?; let t = e.file_type()?;
            if t.is_dir() { copy(&e.path(), &dst.join(e.file_name()), depth + 1)?; }
            else if t.is_file() && e.file_name() != "world.lock" { fs::copy(e.path(), dst.join(e.file_name()))?; }
        }
        Ok(())
    }
    copy(src, dst, 0)
}

/// Move a file or folder to the Recycle Bin. False = it is still where it was (the caller then moves it to
/// `<root>\trash`). Never deletes for good without asking: when the Recycle Bin cannot take the item,
/// FOF_WANTNUKEWARNING makes Windows ask the player first, and "No" comes back as aborted.
pub fn recycle(path: &Path) -> bool {
    const FO_DELETE: u32 = 3;
    const FOF_SILENT: u16 = 0x0004; const FOF_NOCONFIRMATION: u16 = 0x0010; const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400; const FOF_WANTNUKEWARNING: u16 = 0x4000;
    // The shell wants a full path with no `\\?\` prefix, ended by two NULs.
    let Ok(full) = std::path::absolute(path) else { return false };
    let mut from: Vec<u16> = full.as_os_str().encode_wide().collect();
    if from.starts_with(&[92, 92, 63, 92]) { from.drain(..4); }
    if from.is_empty() || from.len() >= 260 || from.contains(&0) { return false; }
    from.extend([0, 0]);
    let mut op = ShFileOp { hwnd: std::ptr::null_mut(), func: FO_DELETE, from: from.as_ptr(), to: std::ptr::null(),
        flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING, aborted: 0, mappings: std::ptr::null_mut(), title: std::ptr::null() };
    // SAFETY: `op` and the path buffer outlive the call; the struct layout is SHFILEOPSTRUCTW for x64.
    let rc = unsafe { SHFileOperationW(&mut op) };
    rc == 0 && op.aborted == 0 && !path.exists()
}

/// The save thread must never compete with frames.
pub fn utility_priority() {
    // SAFETY: changes the calling thread only; the pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), -1 /* THREAD_PRIORITY_BELOW_NORMAL */); }
}
