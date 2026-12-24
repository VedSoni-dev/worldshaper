//! The Windows 10/11 twin of `platform.rs`: the same public functions, so the rest of the app does not know which
//! one it got. Compiled only for Windows; never run on a real machine from the Mac build host, see docs/build/windows.md.
//!
//! macOS                                   Windows
//! pthread QoS classes                     SetThreadPriority
//! NSProcessInfo thermalState              none (always nominal: Windows has no public thermal-pressure call)
//! low power mode, IOPS power source       GetSystemPowerStatus (battery saver, AC line)
//! phys_footprint                          working set (K32GetProcessMemoryInfo)
//! sysctl hw.*                             CPUID brand string, GetLogicalProcessorInformation, GlobalMemoryStatusEx, RtlGetVersion
//! NSOpenPanel / NSSavePanel               GetOpenFileNameW / GetSaveFileNameW (the Explorer-style common dialogs)
//! NSWorkspace reveal                      explorer.exe
//! application:openURLs:                   not needed: Explorer starts a new process with the file as an argument
//! NSPasteboard                            CF_UNICODETEXT clipboard
//! SIGTERM / SIGINT                        console control handler (Ctrl+C, console closed, log-off)
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

type Handle = *mut c_void;
#[repr(C)] struct PowerStatus { ac_line: u8, battery_flag: u8, battery_percent: u8, system_status: u8, life_time: u32, full_life_time: u32 }
#[repr(C)] struct MemoryStatus { len: u32, load: u32, total_phys: u64, rest: [u64; 6] }
#[repr(C)] struct MemoryCounters { cb: u32, page_faults: u32, peak_working_set: usize, working_set: usize, rest: [usize; 7] }
#[repr(C)] struct OsVersion { size: u32, major: u32, minor: u32, build: u32, platform: u32, csd: [u16; 128] }
#[repr(C)] #[derive(Clone, Copy)] struct ProcessorInfo { mask: usize, relationship: u32, detail: [u64; 2] }
#[repr(C)]
struct OpenFileName {
    size: u32, owner: Handle, instance: Handle, filter: *const u16, custom_filter: *mut u16, max_custom_filter: u32, filter_index: u32,
    file: *mut u16, max_file: u32, file_title: *mut u16, max_file_title: u32, initial_dir: *const u16, title: *const u16, flags: u32,
    file_offset: u16, file_extension: u16, def_ext: *const u16, cust_data: isize, hook: *const c_void, template_name: *const u16,
    reserved_ptr: *mut c_void, reserved: u32, flags_ex: u32,
}
const _: () = assert!(size_of::<PowerStatus>() == 12 && size_of::<MemoryStatus>() == 64 && size_of::<MemoryCounters>() == 80
    && size_of::<OsVersion>() == 276 && size_of::<ProcessorInfo>() == 32 && size_of::<OpenFileName>() == 152);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> Handle;
    fn GetCurrentProcess() -> Handle;
    fn SetThreadPriority(thread: Handle, priority: i32) -> i32;
    fn GetSystemPowerStatus(out: *mut PowerStatus) -> i32;
    fn GlobalMemoryStatusEx(out: *mut MemoryStatus) -> i32;
    fn K32GetProcessMemoryInfo(process: Handle, out: *mut MemoryCounters, cb: u32) -> i32;
    fn GetLogicalProcessorInformation(buf: *mut ProcessorInfo, len: *mut u32) -> i32;
    fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    fn AttachConsole(process: u32) -> i32;
    fn GetStdHandle(which: u32) -> Handle;
    fn SetStdHandle(which: u32, h: Handle) -> i32;
    fn GetFileType(h: Handle) -> u32;
    fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut c_void, disposition: u32, flags: u32, template: Handle) -> Handle;
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(mem: Handle) -> *mut c_void;
    fn GlobalUnlock(mem: Handle) -> i32;
    fn GlobalFree(mem: Handle) -> Handle;
}
#[link(name = "ntdll")]
unsafe extern "system" { fn RtlGetVersion(out: *mut OsVersion) -> i32; }
#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> Handle;
    fn OpenClipboard(owner: Handle) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, mem: Handle) -> Handle;
    fn CloseClipboard() -> i32;
}
#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
    fn GetSaveFileNameW(ofn: *mut OpenFileName) -> i32;
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

// ---------- time ----------
static T0: OnceLock<Instant> = OnceLock::new();
/// Monotonic nanoseconds since the first call in this process.
pub fn now_ns() -> u64 { T0.get_or_init(Instant::now).elapsed().as_nanos() as u64 }
pub fn now_s() -> f64 { now_ns() as f64 * 1e-9 }
pub fn unix_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

// ---------- threads ----------
/// The macOS class names are kept; here they are thread priorities within the normal process class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Qos { Interactive = 0x21, Initiated = 0x19, Utility = 0x11, Background = 0x09 }
/// Sets the priority of the calling thread: frames and the sim at normal, workers that can wait below it.
pub fn set_qos(q: Qos) {
    let p = match q { Qos::Interactive | Qos::Initiated => 0, Qos::Utility => -1, Qos::Background => -2 };
    // SAFETY: changes the calling thread only; the pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), p); }
}
/// Spawn a named thread with a priority.
pub fn spawn<F: FnOnce() + Send + 'static>(name: &str, qos: Qos, f: F) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new().name(name.to_string()).stack_size(4 << 20)
        .spawn(move || { set_qos(qos); f() })
        .expect("thread spawn")
}

// ---------- power, heat, memory ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Thermal { Nominal, Fair, Serious, Critical }
impl Thermal { pub fn label(self) -> &'static str { match self { Thermal::Nominal => "nominal", Thermal::Fair => "fair", Thermal::Serious => "serious", Thermal::Critical => "critical" } } }
/// Windows does not tell applications how hot the machine is, so the governor works from frame times alone here.
pub fn thermal_state() -> Thermal { Thermal::Nominal }

fn power() -> Option<PowerStatus> {
    let mut s = PowerStatus { ac_line: 255, battery_flag: 255, battery_percent: 255, system_status: 0, life_time: 0, full_life_time: 0 };
    // SAFETY: the out struct is SYSTEM_POWER_STATUS.
    (unsafe { GetSystemPowerStatus(&mut s) } != 0).then_some(s)
}
/// Battery saver is on.
pub fn low_power_mode() -> bool { power().is_some_and(|s| s.system_status == 1) }
/// True when the PC is running from its battery.
pub fn on_battery() -> bool { power().is_some_and(|s| s.ac_line == 0) }

/// The working set: close to what Task Manager shows. GPU memory is not in it.
pub fn footprint_bytes() -> u64 {
    let mut c = MemoryCounters { cb: size_of::<MemoryCounters>() as u32, page_faults: 0, peak_working_set: 0, working_set: 0, rest: [0; 7] };
    // SAFETY: the out struct is PROCESS_MEMORY_COUNTERS_EX with its size passed; the pseudo handle needs no closing.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) } != 0 { c.working_set as u64 } else { 0 }
}

fn cpu_brand() -> String {
    use std::arch::x86_64::__cpuid;
    // SAFETY: CPUID exists on every x86-64 processor; the extended leaves are checked before they are read.
    unsafe {
        if __cpuid(0x8000_0000).eax < 0x8000_0004 { return String::new(); }
        let mut b = Vec::with_capacity(48);
        for leaf in 0x8000_0002u32..=0x8000_0004 { let r = __cpuid(leaf); for v in [r.eax, r.ebx, r.ecx, r.edx] { b.extend_from_slice(&v.to_le_bytes()); } }
        b.retain(|c| *c != 0);
        String::from_utf8_lossy(&b).split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
fn physical_cores() -> u32 {
    let mut info = [ProcessorInfo { mask: 0, relationship: 0, detail: [0; 2] }; 512];
    let mut len = size_of_val(&info) as u32;
    // SAFETY: the buffer and its byte length are passed together; on success `len` is the number of bytes written.
    let n = if unsafe { GetLogicalProcessorInformation(info.as_mut_ptr(), &mut len) } != 0 { len as usize / size_of::<ProcessorInfo>() } else { 0 };
    let cores = info[..n.min(info.len())].iter().filter(|p| p.relationship == 0 /* RelationProcessorCore */).count() as u32;
    if cores > 0 { cores } else { std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4) }
}
#[derive(Clone, Debug)]
pub struct Hardware { pub model: String, pub chip: String, pub p_cores: u32, pub e_cores: u32, pub ram_gb: u32, pub os: String }
pub fn hardware() -> Hardware {
    let mut m = MemoryStatus { len: size_of::<MemoryStatus>() as u32, load: 0, total_phys: 0, rest: [0; 6] };
    let mut v = OsVersion { size: size_of::<OsVersion>() as u32, major: 0, minor: 0, build: 0, platform: 0, csd: [0; 128] };
    // SAFETY: both out structs carry their own size.
    unsafe { GlobalMemoryStatusEx(&mut m); RtlGetVersion(&mut v); }
    // Performance and efficiency cores are not told apart: all physical cores count as performance cores.
    Hardware {
        model: "Windows PC".into(), chip: cpu_brand(), p_cores: physical_cores(), e_cores: 0,
        ram_gb: ((m.total_phys + (1 << 29)) >> 30) as u32,
        os: format!("Windows {} (build {})", if v.build >= 22000 { 11 } else { v.major }, v.build),
    }
}
impl Hardware {
    pub fn cores(&self) -> u32 { self.p_cores + self.e_cores }
    /// The brief's target machine is a Mac; numbers measured on Windows are never reported as verified.
    pub fn is_target(&self) -> bool { false }
}

// ---------- file dialogs and Explorer (main thread only) ----------
const OFN_OVERWRITEPROMPT: u32 = 0x2; const OFN_HIDEREADONLY: u32 = 0x4; const OFN_NOCHANGEDIR: u32 = 0x8;
const OFN_PATHMUSTEXIST: u32 = 0x800; const OFN_FILEMUSTEXIST: u32 = 0x1000; const OFN_EXPLORER: u32 = 0x80000;
/// "Worldshaper files\0*.world;*.wscreation\0\0"
fn filter(exts: &[&str]) -> Vec<u16> {
    let pattern = exts.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    "Worldshaper files".encode_utf16().chain([0]).chain(pattern.encode_utf16()).chain([0, 0]).collect()
}
fn dialog(title: &str, exts: &[&str], default_name: &str, save: bool) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let (title, filter) = (wide(title), filter(exts));
    let def_ext = wide(exts.first().copied().unwrap_or(""));
    let mut file = vec![0u16; 2048];
    for (d, s) in file.iter_mut().zip(default_name.encode_utf16().take(200)) { *d = s; }
    let mut ofn = OpenFileName {
        size: size_of::<OpenFileName>() as u32, owner: std::ptr::null_mut(), instance: std::ptr::null_mut(), filter: filter.as_ptr(), custom_filter: std::ptr::null_mut(), max_custom_filter: 0, filter_index: 1,
        file: file.as_mut_ptr(), max_file: file.len() as u32, file_title: std::ptr::null_mut(), max_file_title: 0, initial_dir: std::ptr::null(), title: title.as_ptr(),
        flags: OFN_EXPLORER | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        file_offset: 0, file_extension: 0, def_ext: if save { def_ext.as_ptr() } else { std::ptr::null() }, cust_data: 0, hook: std::ptr::null(), template_name: std::ptr::null(),
        reserved_ptr: std::ptr::null_mut(), reserved: 0, flags_ex: 0,
    };
    // SAFETY: every pointer in `ofn` points at a buffer that outlives the call; the dialog is modal to the game window.
    let ok = unsafe { ofn.owner = GetActiveWindow(); if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) } } != 0;
    if !ok { return None; }
    let n = file.iter().position(|c| *c == 0).unwrap_or(0);
    (n > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&file[..n])))
}
/// Native open dialog. Blocks the main thread while it is up (the caller pauses the sim first).
pub fn open_panel(title: &str, exts: &[&str]) -> Option<PathBuf> { dialog(title, exts, "", false) }
/// Native save dialog.
pub fn save_panel(title: &str, default_name: &str, ext: &str) -> Option<PathBuf> {
    let mut p = dialog(title, &[ext], default_name, true)?;
    if p.extension().and_then(|e| e.to_str()) != Some(ext) { p.set_extension(ext); }
    Some(p)
}
/// Show a folder in Explorer, or a file selected in its folder.
pub fn reveal(path: &Path) {
    let mut cmd = std::process::Command::new("explorer.exe");
    if path.is_dir() { cmd.arg(path); } else { let mut a = std::ffi::OsString::from("/select,"); a.push(path); cmd.arg(a); }
    let _ = cmd.spawn();
}
/// A window a Windows program opens comes to the front by itself.
pub fn activate_app() {}

// ---------- "open with" files ----------
type OpenFn = Box<dyn Fn(PathBuf) + Send + Sync>;
static OPEN_SINK: OnceLock<OpenFn> = OnceLock::new();
/// Explorer hands a double-clicked or dropped file to a new process as an argument, which `main` already reads,
/// so there is nothing to hook. The sink is kept for a later single-instance hand-over.
pub fn install_open_handler(sink: impl Fn(PathBuf) + Send + Sync + 'static) -> bool { OPEN_SINK.set(Box::new(sink)).is_ok() }

/// Is this path one of ours? Returns the lowercase extension.
pub fn document_kind(p: &Path) -> Option<&'static str> {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("world") => Some("world"), Some("wscreation") => Some("wscreation"), _ => None,
    }
}

/// Put text on the system clipboard.
pub fn set_clipboard(text: &str) {
    const CF_UNICODETEXT: u32 = 13; const GMEM_MOVEABLE: u32 = 2;
    let w = wide(text);
    // SAFETY: the block is sized for `w`, locked while written, and owned by the clipboard once SetClipboardData succeeds.
    unsafe {
        if OpenClipboard(GetActiveWindow()) == 0 { return; }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if p.is_null() { GlobalFree(mem); } else {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(mem);
                if SetClipboardData(CF_UNICODETEXT, mem).is_null() { GlobalFree(mem); }
            }
        }
        CloseClipboard();
    }
}

// ---------- start-up and termination ----------
static QUIT: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn on_console_event(_kind: u32) -> i32 { QUIT.store(true, Ordering::Relaxed); 1 }

/// The game is a window program, so it has no console of its own. Started from a terminal (`worldshaper bench`,
/// `--help`), it borrows that terminal for its output; output that was redirected to a file or pipe is left alone.
fn attach_parent_console() {
    const STD_OUTPUT: u32 = -11i32 as u32; const STD_ERROR: u32 = -12i32 as u32;
    const GENERIC_READ_WRITE: u32 = 0xC000_0000; const SHARE_READ_WRITE: u32 = 3; const OPEN_EXISTING: u32 = 3;
    // SAFETY: plain handle calls; the console handle is left open for the life of the process on purpose.
    unsafe {
        if AttachConsole(u32::MAX /* ATTACH_PARENT_PROCESS */) == 0 { return; }
        for which in [STD_OUTPUT, STD_ERROR] {
            let h = GetStdHandle(which);
            let usable = !h.is_null() && h as isize != -1 && GetFileType(h) != 0;
            if usable { continue; }
            let con = CreateFileW(wide("CONOUT$").as_ptr(), GENERIC_READ_WRITE, SHARE_READ_WRITE, std::ptr::null_mut(), OPEN_EXISTING, 0, std::ptr::null_mut());
            if !con.is_null() && con as isize != -1 { SetStdHandle(which, con); }
        }
    }
}

/// Ctrl+C, a closed console window and log-off ask for a normal quit, so the world is saved and helper processes are stopped.
/// Also the first thing `main` calls after the clock, which makes it the place where the terminal is borrowed.
pub fn install_quit_signals() {
    attach_parent_console();
    // SAFETY: the handler only stores to an atomic.
    unsafe { SetConsoleCtrlHandler(Some(on_console_event), 1); }
}
pub fn quit_signalled() -> bool { QUIT.load(Ordering::Relaxed) }
