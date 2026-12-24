//! Windows 10/11 replacements for the macOS and Unix calls in this crate. Compiled only for Windows; never run on a
//! real machine from the Mac build host, see docs/build/windows.md.
//!
//! macOS / Unix                            Windows
//! Keychain generic password               Credential Manager generic credential (CredWriteW / CredReadW / CredDeleteW)
//! process group + killpg                  job object, killed as a whole and when the game exits for any reason
//! PATH with ':' and /opt/homebrew/bin     PATH with ';' and the usual per-user install folders; .exe / .cmd / .bat
//! pthread QoS utility                     THREAD_PRIORITY_BELOW_NORMAL
//! sysctl hw.memsize                       GlobalMemoryStatusEx
//! mode 0700 temp folder                   a folder under %TEMP%, which is already private to the user
use crate::secret::{KeyStore, Secret};
use std::{ffi::c_void, os::windows::{io::AsRawHandle, process::CommandExt}, path::{Path, PathBuf}, process::{Child, Command}, sync::Mutex};

type Handle = *mut c_void;
#[repr(C)]
struct Credential { flags: u32, kind: u32, target: *const u16, comment: *const u16, written: [u32; 2], blob_len: u32, blob: *mut u8, persist: u32, attr_count: u32, attrs: *mut c_void, alias: *const u16, user: *const u16 }
#[repr(C)]
struct MemoryStatus { len: u32, load: u32, total_phys: u64, rest: [u64; 6] }
const _: () = assert!(size_of::<Credential>() == 80 && size_of::<MemoryStatus>() == 64);

#[link(name = "advapi32")]
unsafe extern "system" {
    fn CredWriteW(cred: *const Credential, flags: u32) -> i32;
    fn CredReadW(target: *const u16, kind: u32, flags: u32, out: *mut *mut Credential) -> i32;
    fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
    fn CredFree(p: *mut c_void);
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> Handle;
    fn SetThreadPriority(thread: Handle, priority: i32) -> i32;
    fn GlobalMemoryStatusEx(out: *mut MemoryStatus) -> i32;
    fn CreateJobObjectW(attrs: *mut c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, len: u32) -> i32;
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn CloseHandle(h: Handle) -> i32;
}

// ---------- the key ----------
const CRED_TYPE_GENERIC: u32 = 1;
const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
const ERROR_NOT_FOUND: i32 = 1168;
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// One credential per account name, shown in Credential Manager as "Worldshaper AI key (default)".
fn target(account: &str) -> Vec<u16> { wide(&format!("Worldshaper AI key ({account})")) }

/// The key as a generic credential of the signed-in user (Control Panel > Credential Manager > Windows Credentials).
/// Windows encrypts it with the user's sign-in; it does not roam to other PCs.
pub(crate) struct CredentialStore;
impl KeyStore for CredentialStore {
    fn load(&mut self, account: &str) -> Option<Secret> {
        let mut p: *mut Credential = std::ptr::null_mut();
        // SAFETY: on success `p` is one CREDENTIALW owned by the system until CredFree; the blob is only read inside that window.
        unsafe {
            if CredReadW(target(account).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 || p.is_null() { return None; }
            let c = &*p;
            let key = if c.blob.is_null() || c.blob_len == 0 || c.blob_len > 2560 { None } else {
                let bytes = std::slice::from_raw_parts_mut(c.blob, c.blob_len as usize);
                let key = std::str::from_utf8(bytes).ok().and_then(|s| Secret::parse(s).ok());
                bytes.fill(0);
                key
            };
            CredFree(p.cast());
            key
        }
    }
    fn save(&mut self, account: &str, key: &Secret) -> bool {
        let (target, user, comment) = (target(account), wide(account), wide("Used by Worldshaper to imagine names and stories"));
        let mut blob = key.expose().as_bytes().to_vec();
        let cred = Credential { flags: 0, kind: CRED_TYPE_GENERIC, target: target.as_ptr(), comment: comment.as_ptr(), written: [0; 2], blob_len: blob.len() as u32, blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE, attr_count: 0, attrs: std::ptr::null_mut(), alias: std::ptr::null(), user: user.as_ptr() };
        // SAFETY: every pointer in `cred` points at a buffer that lives until the call returns.
        let ok = unsafe { CredWriteW(&cred, 0) } != 0;
        blob.fill(0);
        std::hint::black_box(&blob);
        ok
    }
    fn delete(&mut self, account: &str) -> bool {
        // SAFETY: the name is NUL-terminated.
        unsafe { CredDeleteW(target(account).as_ptr(), CRED_TYPE_GENERIC, 0) != 0 || std::io::Error::last_os_error().raw_os_error() == Some(ERROR_NOT_FOUND) }
    }
}

// ---------- threads, memory ----------
pub(crate) fn lower_priority() {
    // SAFETY: changes the calling thread only; the pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), -1 /* THREAD_PRIORITY_BELOW_NORMAL */); }
}
pub(crate) fn ram_bytes() -> u64 {
    let mut m = MemoryStatus { len: size_of::<MemoryStatus>() as u32, load: 0, total_phys: 0, rest: [0; 6] };
    // SAFETY: the struct is MEMORYSTATUSEX with its length filled in.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && m.total_phys > 0 { m.total_phys } else { 8 << 30 }
}

// ---------- child processes ----------
/// Signal numbers only name the intent here: Windows has no graceful stop for a windowless child, both end the job.
pub(crate) const SIGTERM: i32 = 15;
pub(crate) const SIGKILL: i32 = 9;

/// Jobs of the children we started, by process id.
static JOBS: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());
fn jobs() -> std::sync::MutexGuard<'static, Vec<(u32, usize)>> { JOBS.lock().unwrap_or_else(|e| e.into_inner()) }

/// Before `spawn`: no console window flashes up for npx, node or ollama.
pub(crate) fn detach(cmd: &mut Command) -> &mut Command { cmd.creation_flags(0x0800_0000 /* CREATE_NO_WINDOW */) }

/// Right after `spawn`: the child and everything it starts from now on belong to one job. The job is set to die with
/// its last handle, and the only handle is ours, so the helpers also stop when the game crashes or is ended from Task Manager.
pub(crate) fn adopt(child: &Child) {
    const EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;
    // JOBOBJECT_EXTENDED_LIMIT_INFORMATION is 144 bytes on x64; LimitFlags is the u32 at byte 16.
    let mut info = [0u64; 18];
    info[2] = KILL_ON_JOB_CLOSE as u64;
    // SAFETY: plain handle calls; a failed step leaves the child running without a job, and `Child::kill` still ends it.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
        if job.is_null() { return; }
        if SetInformationJobObject(job, EXTENDED_LIMIT_INFORMATION, info.as_ptr().cast(), size_of_val(&info) as u32) == 0 || AssignProcessToJobObject(job, child.as_raw_handle().cast()) == 0 {
            CloseHandle(job);
            return;
        }
        // A child that ended by itself was never killed here: its entry is stale and its id may be this one again.
        let mut table = jobs();
        while let Some(i) = table.iter().position(|x| x.0 == child.id()) { CloseHandle(table.swap_remove(i).1 as Handle); }
        table.push((child.id(), job as usize));
    }
}

/// Ends the child and everything it started. A process id we never adopted (or already ended) is ignored.
pub(crate) fn kill_group(pid: i32, _signal: i32) {
    if pid <= 1 { return; }
    let job = { let mut j = jobs(); j.iter().position(|x| x.0 == pid as u32).map(|i| j.swap_remove(i).1) };
    // SAFETY: the handle came from CreateJobObjectW and leaves the table before it is closed, so it is closed once.
    if let Some(job) = job { unsafe { TerminateJobObject(job as Handle, 1); CloseHandle(job as Handle); } }
}

/// What the game remembers of its own environment for its children. Windows programs (Node above all) need more of it than Unix ones.
pub(crate) const ENV_KEYS: &[&str] = &["PATH", "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "USERPROFILE", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA",
    "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "CommonProgramFiles", "TEMP", "TMP", "USERNAME", "USERDOMAIN", "COMPUTERNAME", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "OS"];

/// The whole environment an agent gets: where to find its programs, the folders Windows programs expect, and nothing else.
/// GAME_AI_KEY and every other key in the game's environment stay behind.
pub(crate) fn clean_env(path_dirs: &[PathBuf], var: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut dirs: Vec<String> = path_dirs.iter().filter_map(|d| d.to_str().map(str::to_owned)).collect();
    let root = var("SystemRoot").filter(|r| Path::new(r).is_absolute()).unwrap_or_else(|| "C:\\Windows".to_owned());
    for d in [format!("{root}\\System32"), root.clone(), format!("{root}\\System32\\WindowsPowerShell\\v1.0")] { if !dirs.iter().any(|x| x.eq_ignore_ascii_case(&d)) { dirs.push(d); } }
    let mut env = vec![("PATH".to_owned(), dirs.join(";"))];
    for k in ENV_KEYS.iter().skip(1) { if let Some(v) = var(k) { env.push(((*k).to_owned(), v)); } }
    env
}

/// PATH, then the places the usual installers put Node, Claude Code, Codex and Ollama. An app started from the
/// Start menu sees the PATH of the moment it was installed, so these are searched as well.
pub(crate) fn search_dirs(var: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let abs = |k: &str| var(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut dirs: Vec<PathBuf> = var("PATH").unwrap_or_default().split(';').map(|d| PathBuf::from(d.trim().trim_matches('"'))).filter(|d| d.is_absolute()).collect();
    if let Some(home) = abs("USERPROFILE") { dirs.extend([".local\\bin", ".volta\\bin", ".bun\\bin", ".codex\\bin", ".claude\\local", "scoop\\shims"].map(|d| home.join(d))); }
    if let Some(roaming) = abs("APPDATA") { dirs.push(roaming.join("npm")); }
    if let Some(local) = abs("LOCALAPPDATA") { dirs.extend(["Programs\\Ollama", "Volta\\bin", "Microsoft\\WinGet\\Links", "Microsoft\\WindowsApps"].map(|d| local.join(d))); }
    for k in ["ProgramFiles", "ProgramFiles(x86)"] { if let Some(p) = abs(k) { dirs.extend(["nodejs", "Ollama"].map(|d| p.join(d))); } }
    dirs.dedup();
    dirs
}

/// `name.exe` first (a real program can be handed to other programs), then the `.cmd` and `.bat` wrappers npm writes.
pub(crate) fn find(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().flat_map(|d| [".exe", ".cmd", ".bat"].map(|ext| d.join(format!("{name}{ext}")))).find(|p| std::fs::metadata(p).map(|m| m.is_file()).unwrap_or(false))
}

/// An empty directory under the user's own temp folder, used as the agent's working directory.
pub(crate) fn empty_cwd() -> Option<PathBuf> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("worldshaper-agent-{}-{nanos:08x}", std::process::id()));
    std::fs::create_dir(&dir).ok()?;
    Some(dir)
}
