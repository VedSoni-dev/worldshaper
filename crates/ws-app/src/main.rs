//! `worldshaper`: the game, plus `bot`, `headless`, `bench`, `bench-compare`, `soak` and `icon`.
//! Design: docs/design/performance.md. Notes: docs/build/app.md.
#![recursion_limit = "256"]
mod alloc;
mod bench;
mod bot;
mod camera;
mod colgen;
mod game;
mod governor;
mod headless;
mod hero;
mod mapper;
mod offer;
mod beginner;
mod host;
mod icon;
mod input;
mod meshing;
mod offscreen;
mod persona;
#[cfg(not(windows))]
mod platform;
// Windows: the same functions over Win32 (docs/build/windows.md).
#[cfg(windows)]
#[path = "platform_windows.rs"]
mod platform;
mod pool;
mod shelf;
mod simthread;
mod soak;
#[allow(dead_code)] mod soundscape;
mod stats;
mod syncworld;
mod triple;
mod uihost;

use game::{GameOpts, StartMode};
use std::path::PathBuf;

#[global_allocator]
static ALLOC: alloc::CountingAlloc = alloc::CountingAlloc;

/// `--name value` and `--flag` arguments after the subcommand.
pub struct Args { list: Vec<String> }
impl Args {
    pub fn value(&self, name: &str) -> Option<&str> { self.list.iter().position(|a| a == name).and_then(|i| self.list.get(i + 1)).map(|s| s.as_str()) }
    pub fn flag(&self, name: &str) -> bool { self.list.iter().any(|a| a == name) }
    pub fn num<T: std::str::FromStr>(&self, name: &str, default: T) -> T { self.value(name).and_then(|v| v.parse().ok()).unwrap_or(default) }
    pub fn path(&self, name: &str) -> Option<PathBuf> { self.value(name).map(PathBuf::from) }
    /// "2,4" -> (2, 4)
    pub fn workers(&self) -> Option<(usize, usize)> {
        let v = self.value("--workers")?;
        let (h, c) = v.split_once(',')?;
        Some((h.trim().parse().ok()?, c.trim().parse().ok()?))
    }
    /// Arguments that are not options or their values.
    pub fn free(&self) -> Vec<&str> {
        let mut out = Vec::new(); let mut i = 0;
        while i < self.list.len() {
            let a = &self.list[i];
            if a.starts_with("--") { if !FLAGS.contains(&a.as_str()) { i += 1; } } else { out.push(a.as_str()); }
            i += 1;
        }
        out
    }
}
const FLAGS: &[&str] = &["--help", "--version", "--verbose", "--quick"];

const HELP: &str = "Worldshaper

  worldshaper [file.world | file.wscreation]     play; a file is imported first
      --world <id|new>     go straight into a world
      --workers <hot,cold> worker thread layout (default 2 and cores-4)

  worldshaper bot --script <file> --shots <dir>  scripted inputs, offscreen screenshots
  worldshaper headless --persona <name> --minutes <n> --json <out>
                                                 fast simulation without rendering
  worldshaper bench [--scenario <name|all>] [--runs <n>] [--out <file>] [--compare <base.json>]
  worldshaper bench-compare <base.json> <new.json>
  worldshaper soak --minutes <n> [--out <soak.jsonl>]
  worldshaper icon --out <dir>                   write the app icon images
";

fn main() {
    platform::now_ns();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).format_timestamp_millis().init();
    platform::set_qos(platform::Qos::Interactive);
    platform::install_quit_signals();
    let mut raw: Vec<String> = std::env::args().skip(1).collect();
    // Finder passes a process serial number to bundled apps.
    raw.retain(|a| !a.starts_with("-psn_"));
    let sub = raw.first().filter(|a| !a.starts_with("--")).cloned();
    let code = match sub.as_deref() {
        _ if raw.iter().any(|a| a == "--help" || a == "-h") => { print!("{HELP}"); 0 }
        _ if raw.iter().any(|a| a == "--version") => { println!("worldshaper {}", env!("CARGO_PKG_VERSION")); 0 }
        Some("bot") => bot::run(&Args { list: raw[1..].to_vec() }),
        Some("headless") => headless::run(&Args { list: raw[1..].to_vec() }),
        Some("bench") => bench::run(&Args { list: raw[1..].to_vec() }),
        Some("bench-compare") => bench::compare_cmd(&Args { list: raw[1..].to_vec() }),
        Some("soak") => soak::run(&Args { list: raw[1..].to_vec() }),
        Some("icon") => icon::run(&Args { list: raw[1..].to_vec() }),
        _ => play(Args { list: raw }),
    };
    std::process::exit(code);
}

fn play(args: Args) -> i32 {
    let files: Vec<PathBuf> = args.free().into_iter().map(PathBuf::from).filter(|p| platform::document_kind(p).is_some()).collect();
    let start = match args.value("--world") {
        Some("new") => StartMode::New { name: game::CLASSIC_NAME.into(), settings: Box::default(), persist: true },
        Some(id) => StartMode::Open(id.to_string()),
        None => StartMode::Home,
    };
    let opts = GameOpts { start, workers: args.workers(), job_delay_ms: args.num("--job-delay-ms", 0), ..Default::default() };
    match host::run(opts, files) { Ok(()) => 0, Err(e) => { eprintln!("worldshaper: {e}"); 1 } }
}
