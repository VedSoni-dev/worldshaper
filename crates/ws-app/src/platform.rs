//! Everything that talks to macOS directly: thread QoS, power and thermal state, memory footprint,
//! hardware description, native open/save panels and the "open this file" hook.
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

// ---------- time ----------
static T0: OnceLock<Instant> = OnceLock::new();
/// Monotonic nanoseconds since the first call in this process.
pub fn now_ns() -> u64 { T0.get_or_init(Instant::now).elapsed().as_nanos() as u64 }
pub fn now_s() -> f64 { now_ns() as f64 * 1e-9 }
pub fn unix_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

// ---------- threads ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Qos { Interactive = 0x21, Initiated = 0x19, Utility = 0x11, Background = 0x09 }
unsafe extern "C" { fn pthread_set_qos_class_self_np(qos: u32, rel: i32) -> i32; }
/// Sets the scheduling class of the calling thread. Wrong classes put the sim on efficiency cores.
pub fn set_qos(q: Qos) { unsafe { pthread_set_qos_class_self_np(q as u32, 0); } }

/// Spawn a named thread with a QoS class.
pub fn spawn<F: FnOnce() + Send + 'static>(name: &str, qos: Qos, f: F) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new().name(name.to_string()).stack_size(4 << 20)
        .spawn(move || { set_qos(qos); f() })
        .expect("thread spawn")
}

// ---------- power, heat, memory ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Default)]
pub enum Thermal { #[default] Nominal, Fair, Serious, Critical }
impl Thermal { pub fn label(self) -> &'static str { match self { Thermal::Nominal => "nominal", Thermal::Fair => "fair", Thermal::Serious => "serious", Thermal::Critical => "critical" } } }

fn process_info() -> Option<Retained<AnyObject>> {
    let cls = AnyClass::get(c"NSProcessInfo")?;
    unsafe { msg_send![cls, processInfo] }
}
pub fn thermal_state() -> Thermal {
    let Some(pi) = process_info() else { return Thermal::Nominal };
    let s: isize = unsafe { msg_send![&*pi, thermalState] };
    match s { 1 => Thermal::Fair, 2 => Thermal::Serious, 3 => Thermal::Critical, _ => Thermal::Nominal }
}
pub fn low_power_mode() -> bool {
    let Some(pi) = process_info() else { return false };
    unsafe { msg_send![&*pi, isLowPowerModeEnabled] }
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSGetProvidingPowerSourceType(blob: *const c_void) -> *const c_void;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(p: *const c_void);
    fn CFStringGetCString(s: *const c_void, buf: *mut c_char, len: isize, enc: u32) -> u8;
}
/// True when the Mac is running from its battery.
pub fn on_battery() -> bool {
    unsafe {
        let blob = IOPSCopyPowerSourcesInfo();
        if blob.is_null() { return false; }
        let kind = IOPSGetProvidingPowerSourceType(blob);
        let mut buf = [0 as c_char; 64];
        let ok = !kind.is_null() && CFStringGetCString(kind, buf.as_mut_ptr(), 64, 0x0800_0100) != 0;
        let battery = ok && CStr::from_ptr(buf.as_ptr()).to_bytes().starts_with(b"Battery");
        CFRelease(blob);
        battery
    }
}

/// The number Activity Monitor shows. Includes GPU memory on Apple Silicon.
pub fn footprint_bytes() -> u64 {
    unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        if libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V2, &mut info as *mut _ as *mut libc::rusage_info_t) == 0 { info.ri_phys_footprint } else { 0 }
    }
}

fn sysctl_str(name: &CStr) -> String {
    unsafe {
        let mut len = 0usize;
        if libc::sysctlbyname(name.as_ptr(), std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) != 0 || len == 0 || len > 512 { return String::new(); }
        let mut buf = vec![0u8; len];
        if libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut(), 0) != 0 { return String::new(); }
        buf.truncate(len);
        while buf.last() == Some(&0) { buf.pop(); }
        String::from_utf8_lossy(&buf).into_owned()
    }
}
fn sysctl_u64(name: &CStr) -> u64 {
    unsafe {
        let mut v = 0u64; let mut len = 8usize;
        if libc::sysctlbyname(name.as_ptr(), &mut v as *mut u64 as *mut c_void, &mut len, std::ptr::null_mut(), 0) != 0 { return 0; }
        if len == 4 { v & 0xFFFF_FFFF } else { v }
    }
}
#[derive(Clone, Debug)]
pub struct Hardware { pub model: String, pub chip: String, pub p_cores: u32, pub e_cores: u32, pub ram_gb: u32, pub os: String }
pub fn hardware() -> Hardware {
    let total = sysctl_u64(c"hw.physicalcpu") as u32;
    let p = sysctl_u64(c"hw.perflevel0.physicalcpu") as u32;
    let e = sysctl_u64(c"hw.perflevel1.physicalcpu") as u32;
    let (p, e) = if p == 0 { (total.max(1), 0) } else { (p, e) };
    Hardware {
        model: sysctl_str(c"hw.model"), chip: sysctl_str(c"machdep.cpu.brand_string"), p_cores: p, e_cores: e,
        ram_gb: ((sysctl_u64(c"hw.memsize") + (1 << 29)) >> 30) as u32, os: sysctl_str(c"kern.osproductversion"),
    }
}
impl Hardware {
    pub fn cores(&self) -> u32 { self.p_cores + self.e_cores }
    /// The brief's target machine; only then may numbers be reported as verified.
    pub fn is_target(&self) -> bool { self.chip.trim() == "Apple M1" && self.ram_gb == 8 }
}

// ---------- panels and Finder (main thread only) ----------
fn ns(s: &str) -> Retained<NSString> { NSString::from_str(s) }
fn url_path(url: &NSURL) -> Option<PathBuf> { url.path().map(|p| PathBuf::from(p.to_string())) }

fn allowed_types(exts: &[&str]) -> Option<Retained<AnyObject>> {
    let ut = AnyClass::get(c"UTType")?;
    let arr_cls = AnyClass::get(c"NSMutableArray")?;
    let arr: Retained<AnyObject> = unsafe { msg_send![arr_cls, array] };
    for e in exts {
        let t: Option<Retained<AnyObject>> = unsafe { msg_send![ut, typeWithFilenameExtension: &*ns(e)] };
        if let Some(t) = t { let _: () = unsafe { msg_send![&*arr, addObject: &*t] }; }
    }
    Some(arr)
}

/// Native open panel. Blocks the main thread while it is up (the caller pauses the sim first).
pub fn open_panel(title: &str, exts: &[&str]) -> Option<PathBuf> {
    let cls = AnyClass::get(c"NSOpenPanel")?;
    unsafe {
        let panel: Retained<AnyObject> = msg_send![cls, openPanel];
        let _: () = msg_send![&*panel, setMessage: &*ns(title)];
        let _: () = msg_send![&*panel, setCanChooseFiles: true];
        let _: () = msg_send![&*panel, setCanChooseDirectories: false];
        let _: () = msg_send![&*panel, setAllowsMultipleSelection: false];
        if let Some(t) = allowed_types(exts) { let _: () = msg_send![&*panel, setAllowedContentTypes: &*t]; }
        let r: isize = msg_send![&*panel, runModal];
        if r != 1 { return None; }
        let url: Option<Retained<NSURL>> = msg_send![&*panel, URL];
        url.and_then(|u| url_path(&u))
    }
}
/// Native save panel.
pub fn save_panel(title: &str, default_name: &str, ext: &str) -> Option<PathBuf> {
    let cls = AnyClass::get(c"NSSavePanel")?;
    unsafe {
        let panel: Retained<AnyObject> = msg_send![cls, savePanel];
        let _: () = msg_send![&*panel, setMessage: &*ns(title)];
        let _: () = msg_send![&*panel, setNameFieldStringValue: &*ns(default_name)];
        let _: () = msg_send![&*panel, setCanCreateDirectories: true];
        if let Some(t) = allowed_types(&[ext]) { let _: () = msg_send![&*panel, setAllowedContentTypes: &*t]; }
        let r: isize = msg_send![&*panel, runModal];
        if r != 1 { return None; }
        let url: Option<Retained<NSURL>> = msg_send![&*panel, URL];
        let mut p = url.and_then(|u| url_path(&u))?;
        if p.extension().and_then(|e| e.to_str()) != Some(ext) { p.set_extension(ext); }
        Some(p)
    }
}
/// Show a file or folder in Finder.
pub fn reveal(path: &Path) {
    let Some(ws) = AnyClass::get(c"NSWorkspace") else { return };
    let Some(s) = path.to_str() else { return };
    unsafe {
        let shared: Retained<AnyObject> = msg_send![ws, sharedWorkspace];
        let url = NSURL::fileURLWithPath(&ns(s));
        let urls = NSArray::from_retained_slice(&[url]);
        let _: () = msg_send![&*shared, activateFileViewerSelectingURLs: &*urls];
    }
}
/// Bring the app to the front (needed when launched as a bare binary from a terminal).
pub fn activate_app() {
    let Some(cls) = AnyClass::get(c"NSApplication") else { return };
    unsafe {
        let app: Retained<AnyObject> = msg_send![cls, sharedApplication];
        let _: () = msg_send![&*app, activateIgnoringOtherApps: true];
    }
}

// ---------- "open with" files ----------
type OpenFn = Box<dyn Fn(PathBuf) + Send + Sync>;
static OPEN_SINK: OnceLock<OpenFn> = OnceLock::new();

extern "C-unwind" fn open_urls(_this: &AnyObject, _cmd: Sel, _app: &AnyObject, urls: &NSArray<NSURL>) {
    let Some(sink) = OPEN_SINK.get() else { return };
    for url in urls.iter().take(8) {
        if let Some(p) = url_path(&url) { sink(p); }
    }
}

/// winit 0.30 has no open-file event, so `application:openURLs:` is added to its delegate class.
/// Call after the event loop exists and before it runs. Returns false when the hook could not be installed
/// (files named on the command line still work).
pub fn install_open_handler(sink: impl Fn(PathBuf) + Send + Sync + 'static) -> bool {
    if OPEN_SINK.set(Box::new(sink)).is_err() { return false; }
    let Some(cls) = AnyClass::get(c"NSApplication") else { return false };
    unsafe {
        let app: Retained<AnyObject> = msg_send![cls, sharedApplication];
        let delegate: Option<Retained<AnyObject>> = msg_send![&*app, delegate];
        let Some(delegate) = delegate else { return false };
        let dcls: *const AnyClass = delegate.class();
        let imp: Imp = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>), Imp>(open_urls);
        let added: Bool = objc2::ffi::class_addMethod(dcls as *mut AnyClass, sel!(application:openURLs:), imp, c"v@:@@".as_ptr());
        // AppKit caches which optional methods a delegate implements when it is set.
        let none: Option<&AnyObject> = None;
        let _: () = msg_send![&*app, setDelegate: none];
        let _: () = msg_send![&*app, setDelegate: &*delegate];
        added.as_bool()
    }
}

/// Is this path one of ours? Returns the lowercase extension.
pub fn document_kind(p: &Path) -> Option<&'static str> {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("world") => Some("world"), Some("wscreation") => Some("wscreation"), _ => None,
    }
}

/// Put text on the system clipboard.
pub fn set_clipboard(text: &str) {
    let Some(cls) = AnyClass::get(c"NSPasteboard") else { return };
    unsafe {
        let pb: Retained<AnyObject> = msg_send![cls, generalPasteboard];
        let _: isize = msg_send![&*pb, clearContents];
        let _: bool = msg_send![&*pb, setString: &*ns(text), forType: &*ns("public.utf8-plain-text")];
    }
}

// ---------- termination signals ----------
static QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "C" fn on_signal(_sig: libc::c_int) { QUIT.store(true, std::sync::atomic::Ordering::Relaxed); }
/// SIGTERM and SIGINT ask for a normal quit, so the world is saved and helper processes are stopped.
pub fn install_quit_signals() {
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
}
pub fn quit_signalled() -> bool { QUIT.load(std::sync::atomic::Ordering::Relaxed) }
