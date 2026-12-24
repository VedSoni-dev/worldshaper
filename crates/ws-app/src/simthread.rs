//! The `ws-sim` thread: fixed 20 TPS tick runner, column streaming, snapshot publishing and autosave capture.
//! The simulation itself never sees a clock; all timing lives here.
use crate::alloc::{self, HotScope};
use crate::colgen::{ColumnSource, Overlay};
use crate::platform::{self, now_ns, Qos};
use crate::pool::{Job, Pool};
use crate::stats::SharedRing;
use crate::triple::{self, Reader, Writer};
use crossbeam_channel::{bounded, unbounded, Receiver, Sender, TrySendError};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;
use ws_gen::Generator;
use ws_save::{Notice, SaveStatus, Store, Thumb, WorldMeta, WorldParts};
use ws_sim::{proving::{Prover, Retry}, ws_save_parts::SimParts, VoxelEvent, World};
use ws_types::*;
use ws_voxel::{Column, Section};

pub const TICK_NS: u64 = 1_000_000_000 / TPS as u64;
/// Checkpoint cadence (30 s of game time).
pub const AUTOSAVE_TICKS: u64 = 600;
const CMDS_PER_TICK: usize = 256;
const MAX_COLS_IN_FLIGHT: usize = 48;
const EVT_CAP: usize = 8192;

pub enum Start {
    New { name: String, settings: Box<WorldSettings>, profile: Box<PlayerProfile>, persist: bool },
    Open { id: String, profile: Box<PlayerProfile> },
}

pub enum SimCtl {
    Pause(bool),
    /// Checkpoint now.
    Save { thumb: Option<Thumb> },
    /// Give an unsaved world a folder on disk.
    Persist { name: String },
    /// Bots only: leave the nearest of a species with this much of its health.
    Wound { species: Sym, pct: u8 },
    Export { to: PathBuf },
    Fork { name: String },
    /// Final checkpoint, wait for the disk, end the thread.
    Stop { thumb: Option<Thumb> },
}

pub enum MainMsg {
    Started { id: String, name: String, registry: Arc<Registry>, generator: Arc<Generator>, source: Arc<ColumnSource>, spawn_yaw: f32 },
    /// The world got a folder: columns now come with its saved sections.
    Source(Arc<ColumnSource>),
    Failed(String),
    Voxel(VoxelEvent),
    Render(RenderEvent),
    Persisted { id: String, name: String },
    SaveFailed(String),
    /// Something the save files did that the player should hear about.
    Note(String),
    Exported(Result<(PathBuf, u64), String>),
    Forked(Result<WorldMeta, String>),
    /// The Proving Ground found fault with an AI's first draft: ask it once more, with what failed.
    AiRetry(Retry),
    Stopped,
}

/// Counters the main thread reads without waiting.
pub struct SimShared {
    pub tick: AtomicU64, pub ticks_run: AtomicU64, pub ready: AtomicBool, pub paused: AtomicBool,
    pub stall_ns: AtomicU64, pub longest_stall_ns: AtomicU64, pub slips: AtomicU64,
    pub tick_ms: SharedRing, pub hot_allocs: AtomicU64, pub cols_provided: AtomicU64, pub cols_loaded: AtomicUsize,
    pub cols_in_flight: AtomicUsize, pub backlog: AtomicUsize, pub last_save_tick: AtomicU64, pub capture_us: AtomicU64, pub state_hash: AtomicU64,
}
impl SimShared {
    fn new() -> SimShared {
        SimShared { tick: AtomicU64::new(0), ticks_run: AtomicU64::new(0), ready: AtomicBool::new(false), paused: AtomicBool::new(true), stall_ns: AtomicU64::new(0), longest_stall_ns: AtomicU64::new(0), slips: AtomicU64::new(0),
            tick_ms: SharedRing::new(4096), hot_allocs: AtomicU64::new(0), cols_provided: AtomicU64::new(0), cols_loaded: AtomicUsize::new(0), cols_in_flight: AtomicUsize::new(0), backlog: AtomicUsize::new(0), last_save_tick: AtomicU64::new(0), capture_us: AtomicU64::new(0), state_hash: AtomicU64::new(0) }
    }
}

/// Main-thread handle of a running world.
pub struct SimHandle {
    pub cmd: Sender<Command>, pub ctl: Sender<SimCtl>, pub msgs: Receiver<MainMsg>, pub shared: Arc<SimShared>,
    join: Option<std::thread::JoinHandle<()>>, retry: Vec<Command>,
}
impl SimHandle {
    /// Never blocks. Commands that do not fit are retried on the next call.
    pub fn send(&mut self, c: Command) {
        self.flush();
        if !self.retry.is_empty() { if self.retry.len() < 1024 { self.retry.push(c); } return; }
        if let Err(TrySendError::Full(c)) = self.cmd.try_send(c) { self.retry.push(c); }
    }
    pub fn flush(&mut self) {
        let mut i = 0;
        while i < self.retry.len() {
            match self.cmd.try_send(std::mem::replace(&mut self.retry[i], Command::Attack)) {
                Ok(()) => i += 1,
                Err(TrySendError::Full(c)) | Err(TrySendError::Disconnected(c)) => { self.retry[i] = c; break; }
            }
        }
        self.retry.drain(..i);
    }
    pub fn ctl(&self, c: SimCtl) { let _ = self.ctl.send(c); }
    pub fn finished(&self) -> bool { self.join.as_ref().is_none_or(|j| j.is_finished()) }
    /// Ask for the final save and wait up to `secs` for it.
    pub fn stop(&mut self, thumb: Option<Thumb>, secs: f32) {
        self.ctl(SimCtl::Stop { thumb });
        let until = now_ns() + (secs as f64 * 1e9) as u64;
        while !self.finished() && now_ns() < until {
            while self.msgs.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_millis(2));
        }
        if self.finished() && let Some(j) = self.join.take() { let _ = j.join(); }
    }
}
impl Drop for SimHandle {
    fn drop(&mut self) { if self.join.is_some() { let _ = self.ctl.send(SimCtl::Stop { thumb: None }); } }
}

/// Returns the handle and the reading end of the snapshot buffer.
pub fn start(start: Start, pool: Arc<Pool>, begin_paused: bool) -> (SimHandle, Reader<Snapshot>) {
    let (cmd_tx, cmd_rx) = bounded::<Command>(1024);
    let (ctl_tx, ctl_rx) = unbounded::<SimCtl>();
    let (msg_tx, msg_rx) = bounded::<MainMsg>(EVT_CAP);
    let (writer, reader) = triple::triple::<Snapshot>();
    let shared = Arc::new(SimShared::new());
    shared.paused.store(begin_paused, Relaxed);
    let sh = shared.clone();
    let join = platform::spawn("ws-sim", Qos::Interactive, move || {
        let tx = msg_tx.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || run(start, pool, cmd_rx, ctl_rx, msg_tx, writer, sh, begin_paused)));
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => { let _ = tx.send(MainMsg::Failed(e)); }
            Err(p) => { let _ = tx.send(MainMsg::Failed(format!("The world stopped unexpectedly: {}", panic_text(&p)))); }
        }
        let _ = tx.send(MainMsg::Stopped);
    });
    (SimHandle { cmd: cmd_tx, ctl: ctl_tx, msgs: msg_rx, shared, join: Some(join), retry: Vec::new() }, reader)
}

pub fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown error".into())
}
/// Run a save-layer call so that a failure in it can never take the game down.
pub fn guarded<T>(what: &str, f: impl FnOnce() -> Result<T, ws_save::SaveError>) -> Result<T, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(v)) => Ok(v), Ok(Err(e)) => Err(format!("{what}: {e}")), Err(p) => Err(format!("{what}: {}", panic_text(&p))),
    }
}

pub fn to_world_parts(p: SimParts) -> WorldParts { WorldParts { settings: p.settings, tick: p.tick, creations: p.creations, laws: p.laws, history: p.history, state: p.state } }
pub fn to_sim_parts(p: WorldParts) -> SimParts { SimParts { settings: p.settings, tick: p.tick, creations: p.creations, laws: p.laws, history: p.history, state: p.state } }

struct Out { tx: Sender<MainMsg>, q: VecDeque<MainMsg> }
impl Out {
    fn push(&mut self, m: MainMsg) {
        if self.q.is_empty() {
            match self.tx.try_send(m) { Ok(()) => return, Err(TrySendError::Full(m)) | Err(TrySendError::Disconnected(m)) => self.q.push_back(m) }
        } else { self.q.push_back(m); }
        if self.q.len() > 4 * EVT_CAP { self.compact(); }
    }
    fn flush(&mut self) {
        while let Some(m) = self.q.pop_front() {
            if let Err(TrySendError::Full(m)) | Err(TrySendError::Disconnected(m)) = self.tx.try_send(m) { self.q.push_front(m); break; }
        }
    }
    /// The main thread is stalled (a system dialog is open). Keep only what must not be lost:
    /// the newest handle of every section, and events that carry state.
    fn compact(&mut self) {
        let mut newest: FxHashMap<SectionPos, u32> = FxHashMap::default();
        for m in &self.q { if let MainMsg::Voxel(VoxelEvent::Section { pos, version, .. }) = m { let v = newest.entry(*pos).or_insert(*version); if *version > *v { *v = *version; } } }
        self.q.retain(|m| match m {
            MainMsg::Voxel(VoxelEvent::Section { pos, version, .. }) => newest.get(pos) == Some(version),
            MainMsg::Render(RenderEvent::Fx { .. } | RenderEvent::Sound { .. } | RenderEvent::Ripple { .. } | RenderEvent::Shake { .. } | RenderEvent::Bubble { .. }) => false,
            _ => true,
        });
    }
}

struct Saver { store: Option<Arc<Store>>, pending: BTreeMap<SectionPos, Arc<Section>>, overlay: Overlay, last_tick: u64, retry_at: u64, thumb: Option<Thumb>, failed: bool, lost: u32 }
impl Saver {
    fn absorb(&mut self, world: &mut World) {
        let dirty = world.take_dirty();
        if dirty.is_empty() { return; }
        let mut ov = self.overlay.write();
        for (p, s) in dirty { ov.insert(p, s.clone()); self.pending.insert(p, s); }
    }
    /// Hand a checkpoint to the save thread. Pointer clones only; never waits for the disk.
    fn checkpoint(&mut self, world: &mut World, thumb: Option<Thumb>, sh: &SimShared, out: &mut Out) -> bool {
        let t0 = now_ns();
        self.absorb(world);
        if thumb.is_some() { self.thumb = thumb; }
        let Some(store) = self.store.clone() else { return true; };
        let parts = to_world_parts(world.save());
        let tick = parts.tick;
        let dirty: Vec<(SectionPos, Arc<Section>)> = self.pending.iter().map(|(p, s)| (*p, s.clone())).collect();
        let thumb = self.thumb.take();
        let thumb_back = thumb.clone();
        let ok = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.save(parts, dirty, thumb))) {
            Ok(ok) => ok,
            Err(p) => { out.push(MainMsg::SaveFailed(panic_text(&p))); false }
        };
        if ok {
            self.pending.clear(); self.overlay.write().clear();
            self.last_tick = tick; sh.last_save_tick.store(tick, Relaxed);
            out.push(MainMsg::Render(RenderEvent::Saved));
        } else {
            self.thumb = thumb_back; self.retry_at = tick + 20;
        }
        sh.capture_us.store((now_ns() - t0) / 1000, Relaxed);
        ok
    }
    /// Tell the player what the save thread reports: failures once (it retries by itself), repairs once.
    fn report(&mut self, out: &mut Out) {
        let Some(store) = &self.store else { return };
        match store.status() {
            SaveStatus::Failed(e) => { if !self.failed { self.failed = true; out.push(MainMsg::SaveFailed(e)); } }
            SaveStatus::Saved { .. } => self.failed = false,
            _ => {}
        }
        for n in store.take_notices() {
            match n {
                Notice::RestoredPreviousSave => out.push(MainMsg::Note("The newest save could not be read. The one before it was restored.".into())),
                Notice::ItemsDropped(n) => out.push(MainMsg::Note(format!("{n} thing{} in this world could not be read and {} left out.", if n == 1 { "" } else { "s" }, if n == 1 { "was" } else { "were" }))),
                Notice::ContentUpdated => out.push(MainMsg::Note("This world was updated for this version. A copy of the old one was kept.".into())),
                Notice::SectionLost(_) => { self.lost += 1; if self.lost == 1 { out.push(MainMsg::Note("A piece of the world could not be read and regrew from the seed.".into())); } }
            }
        }
    }
    /// For export, fork and quit: checkpoint and wait until it is on disk.
    fn commit(&mut self, world: &mut World, thumb: Option<Thumb>, sh: &SimShared, out: &mut Out) -> bool {
        if self.store.is_none() { return false; }
        let until = now_ns() + 5_000_000_000;
        let mut thumb = thumb;
        loop {
            if self.checkpoint(world, thumb.take(), sh, out) { break; }
            if now_ns() > until { return false; }
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(s) = &self.store { let s = s.clone(); return std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || s.flush_timeout(Duration::from_secs(5)))).unwrap_or(false); }
        true
    }
}

#[allow(clippy::too_many_arguments)]
fn run(start: Start, pool: Arc<Pool>, cmd_rx: Receiver<Command>, ctl_rx: Receiver<SimCtl>, msg_tx: Sender<MainMsg>, mut snap: Writer<Snapshot>, sh: Arc<SimShared>, begin_paused: bool) -> Result<(), String> {
    let mut out = Out { tx: msg_tx, q: VecDeque::new() };
    let overlay: Overlay = Default::default();
    let mut first_cmds: Vec<Command> = Vec::new();
    // ---- create or load ----
    let (mut world, store, mut id, mut name) = match start {
        Start::New { name, mut settings, profile, persist } => {
            settings.sanitize();
            let world = World::new(*settings, &profile);
            let (store, id) = if persist {
                let parts = to_world_parts(world.save());
                let store = guarded("Could not create the world", || Store::create(&name, &parts))?;
                let id = store.meta().id;
                (Some(Arc::new(store)), id)
            } else { (None, String::new()) };
            (world, store, id, name)
        }
        Start::Open { id, profile } => {
            let (store, parts) = guarded("Could not open the world", || Store::open(&id))?;
            let name = store.meta().name;
            let world = World::load(to_sim_parts(parts))?;
            first_cmds.push(Command::SetLook(profile));
            (world, Some(Arc::new(store)), id, name)
        }
    };
    // everything made here is tried in a pocket world first, on a thread of its own (docs/build/proving.md)
    let prover = Prover::start();
    prover.set_world(world.registry().clone(), world.laws_view.clone());
    world.proving.live = true;
    let mut registry = world.registry().clone();
    let generator = Arc::new(Generator::new(world.settings(), registry.clone()));
    let (_, spawn_yaw) = generator.spawn();
    let mut source = Arc::new(ColumnSource { generator: generator.clone(), store: store.clone(), overlay: overlay.clone() });
    let mut saver = Saver { store, pending: BTreeMap::new(), overlay, last_tick: 0, retry_at: 0, thumb: None, failed: false, lost: 0 };
    out.push(MainMsg::Started { id: id.clone(), name: name.clone(), registry: registry.clone(), generator: generator.clone(), source: source.clone(), spawn_yaw });
    saver.report(&mut out);

    let (col_tx, col_rx) = bounded::<(ColumnPos, Option<Column>)>(64);
    let mut in_flight: FxHashSet<ColumnPos> = FxHashSet::default();
    let mut want: Vec<ColumnPos> = Vec::with_capacity(512);
    let mut want_set: FxHashSet<ColumnPos> = FxHashSet::default();
    let mut vox: Vec<VoxelEvent> = Vec::with_capacity(256);
    let mut rev: Vec<RenderEvent> = Vec::with_capacity(256);
    let mut cmds: Vec<Command> = Vec::with_capacity(CMDS_PER_TICK + 8);
    let mut held_move: Option<MoveInput> = None;
    let mut paused = begin_paused;
    let mut next = now_ns();
    let mut burst = 0u32;
    let mut stall_from: Option<u64> = None;
    let mut player_col: Option<ColumnPos> = None;
    let mut last_paused_publish = 0u64;
    let mut stopping: Option<Option<Thumb>> = None;
    let mut need_snapshot = true;
    let mut loaded = 0usize;

    loop {
        // ---- control ----
        while let Ok(c) = ctl_rx.try_recv() {
            match c {
                SimCtl::Pause(p) => { if paused && !p { next = now_ns(); } paused = p; sh.paused.store(p, Relaxed); need_snapshot = true; }
                SimCtl::Save { thumb } => { saver.checkpoint(&mut world, thumb, &sh, &mut out); }
                SimCtl::Wound { species, pct } => { if !world.wound(species, pct) { log::warn!("wound: no {species} here"); } }
                SimCtl::Persist { name: n } => {
                    if saver.store.is_none() {
                        let parts = to_world_parts(world.save());
                        match guarded("Could not create the world", || Store::create(&n, &parts)) {
                            Ok(s) => {
                                id = s.meta().id; name = n;
                                let s = Arc::new(s);
                                saver.store = Some(s.clone());
                                source = Arc::new(ColumnSource { generator: generator.clone(), store: Some(s), overlay: saver.overlay.clone() });
                                out.push(MainMsg::Source(source.clone()));
                                saver.checkpoint(&mut world, None, &sh, &mut out);
                                out.push(MainMsg::Persisted { id: id.clone(), name: name.clone() });
                            }
                            Err(e) => out.push(MainMsg::SaveFailed(e)),
                        }
                    }
                }
                SimCtl::Export { to } => {
                    let r = if saver.commit(&mut world, None, &sh, &mut out) { guarded("Could not export", || ws_save::export(&id, &to)).map(|n| (to, n)) } else { Err("This world could not be saved, so it was not exported.".to_string()) };
                    out.push(MainMsg::Exported(r)); next = now_ns();
                }
                SimCtl::Fork { name: n } => {
                    let r = if saver.commit(&mut world, None, &sh, &mut out) { guarded("Could not fork", || ws_save::fork(&id, &n)) } else { Err("This world could not be saved, so it was not forked.".to_string()) };
                    out.push(MainMsg::Forked(r)); next = now_ns();
                }
                SimCtl::Stop { thumb } => stopping = Some(thumb),
            }
        }
        if let Some(thumb) = stopping.take() {
            saver.commit(&mut world, thumb, &sh, &mut out);
            out.flush();
            return Ok(());
        }
        if ctl_rx.is_empty() && matches!(ctl_rx.try_recv(), Err(crossbeam_channel::TryRecvError::Disconnected)) {
            // The handle was dropped without a Stop: save what we have and leave.
            saver.commit(&mut world, None, &sh, &mut out);
            return Ok(());
        }

        // ---- streamer: finished columns in, missing columns out ----
        let ready_before = world.ready();
        let mut applied = 0;
        let apply_cap = if ready_before { 6 } else { 64 };
        while applied < apply_cap {
            let Ok((pos, col)) = col_rx.try_recv() else { break };
            in_flight.remove(&pos);
            if want_set.contains(&pos) || !ready_before {
                let col = col.unwrap_or_else(|| Column::empty(pos));
                // The sim only shows a column once a tick has activated it. Before the first tick (loading, or the
                // paused world behind the menu) the renderer gets the generated sections directly; the sim's own
                // versions replace them as soon as it runs.
                if sh.ticks_run.load(Relaxed) == 0 {
                    for y in 0..COLUMN_SECTIONS { out.push(MainMsg::Voxel(VoxelEvent::Section { pos: pos.section(y), blocks: col.sections[y as usize].clone(), light: col.light[y as usize].clone(), version: 0, urgent: false })); }
                }
                world.provide(col);
                applied += 1; loaded += 1;
                sh.cols_provided.fetch_add(1, Relaxed);
            }
        }
        world.wanted(&mut want);
        want_set.clear(); want_set.extend(want.iter().copied());
        let ready = world.ready();
        for c in &want {
            if in_flight.len() >= MAX_COLS_IN_FLIGHT { break; }
            if in_flight.contains(c) { continue; }
            let near = player_col.is_none_or(|p| (c.x - p.x).abs().max((c.z - p.z).abs()) <= limits::R_BLOCK);
            let pri = if !ready || near { 0 } else { 1 };
            let ok = pool.submit(pri, Job::Column { src: source.clone(), reg: registry.clone(), pos: *c, tx: col_tx.clone() });
            if !ok { break; }
            in_flight.insert(*c);
        }
        sh.cols_in_flight.store(in_flight.len(), Relaxed);
        sh.ready.store(ready, Relaxed);

        // ---- events that do not need a tick (columns arriving while paused still reach the renderer) ----
        forward(&mut world, &mut vox, &mut rev, &mut out, &mut registry, &mut saver, &mut loaded, &prover);
        while let Some(r) = prover.retry() { out.push(MainMsg::AiRetry(r)); }
        sh.cols_loaded.store(loaded, Relaxed);
        out.flush();
        sh.backlog.store(out.q.len(), Relaxed);

        let now = now_ns();
        if paused || !ready {
            if !paused && sh.ticks_run.load(Relaxed) > 0 { stall_from.get_or_insert(now); }
            if need_snapshot || now - last_paused_publish > 100_000_000 {
                publish(&world, &mut snap, paused, &mut player_col, &sh);
                last_paused_publish = now; need_snapshot = false;
            }
            // Commands sent while paused (menus changing options) are kept for the first tick.
            wait(&ctl_rx, &col_rx, if ready { 10 } else { 4 });
            next = now_ns(); burst = 0;
            continue;
        }
        if let Some(from) = stall_from.take() {
            let d = now - from;
            sh.stall_ns.fetch_add(d, Relaxed); sh.longest_stall_ns.fetch_max(d, Relaxed);
        }
        if now < next {
            wait(&ctl_rx, &col_rx, ((next - now) / 1_000_000).clamp(1, 50));
            if now_ns() < next { continue; }
        }

        // ---- one tick ----
        cmds.clear();
        cmds.append(&mut first_cmds);
        let mut moved = None;
        while cmds.len() < CMDS_PER_TICK {
            match cmd_rx.try_recv() { Ok(Command::Move(m)) => moved = Some(m), Ok(Command::Ai(r)) => if let Some(r) = prover.ai_reply(*r) { cmds.push(Command::Ai(Box::new(r))); }, Ok(c) => cmds.push(c), Err(_) => break }
        }
        while cmds.len() < CMDS_PER_TICK { match prover.poll() { Some(c) => cmds.push(c), None => break } }
        if let Some(m) = moved { held_move = Some(m); }
        if let Some(m) = held_move { cmds.insert(0, Command::Move(m)); }
        let t0 = now_ns();
        let hot = sh.ticks_run.load(Relaxed) > 200;
        {
            let _scope = hot.then(HotScope::enter);
            world.advance(&cmds);
        }
        if hot { sh.hot_allocs.fetch_add(alloc::take_hot_allocs(), Relaxed); } else { alloc::take_hot_allocs(); }
        let tick = publish(&world, &mut snap, false, &mut player_col, &sh);
        let dt = now_ns() - t0;
        sh.tick_ms.push(dt as f32 / 1e6);
        sh.ticks_run.fetch_add(1, Relaxed);
        if tick.is_multiple_of(200) { sh.state_hash.store(world.state_hash(), Relaxed); }

        // ---- autosave ----
        if saver.store.is_some() && ((tick >= saver.last_tick + AUTOSAVE_TICKS && tick >= saver.retry_at) || saver.pending.len() > 20_000) {
            saver.checkpoint(&mut world, None, &sh, &mut out);
        }

        if tick.is_multiple_of(100) { saver.report(&mut out); }

        // ---- pacing: never more than 2 ticks back to back, slow motion instead of a catch-up spiral ----
        next += TICK_NS;
        let now = now_ns();
        if now > next { burst += 1; } else { burst = 0; }
        if burst >= 2 || now > next + 150_000_000 { if now > next + 150_000_000 { sh.slips.fetch_add(1, Relaxed); } next = now; burst = 0; }
    }
}

fn wait(ctl: &Receiver<SimCtl>, cols: &Receiver<(ColumnPos, Option<Column>)>, ms: u64) {
    let mut sel = crossbeam_channel::Select::new();
    sel.recv(ctl); sel.recv(cols);
    let _ = sel.ready_timeout(Duration::from_millis(ms));
}

fn publish(world: &World, snap: &mut Writer<Snapshot>, paused: bool, player_col: &mut Option<ColumnPos>, sh: &SimShared) -> u64 {
    let s = snap.back();
    world.snapshot(s);
    s.paused = paused;
    s.publish_ns = now_ns();
    let tick = s.tick;
    *player_col = Some(BlockPos::from_vec(s.player.pos).column());
    snap.publish();
    sh.tick.store(tick, Relaxed);
    tick
}

fn forward(world: &mut World, vox: &mut Vec<VoxelEvent>, rev: &mut Vec<RenderEvent>, out: &mut Out, registry: &mut Arc<Registry>, saver: &mut Saver, loaded: &mut usize, prover: &Prover) {
    vox.clear(); world.voxel_events(vox);
    let mut gone = false;
    for e in vox.drain(..) {
        if matches!(e, VoxelEvent::ColumnGone(_)) { gone = true; *loaded = loaded.saturating_sub(1); }
        out.push(MainMsg::Voxel(e));
    }
    // An unloaded column may come back before the next checkpoint: its edits must be visible to the generator.
    if gone { saver.absorb(world); }
    rev.clear(); world.render_events(rev);
    for e in rev.drain(..) {
        if let RenderEvent::Registry(r) = &e { *registry = r.clone(); prover.set_world(r.clone(), world.laws_view.clone()); }
        // a making goes on trial; the AI (when there is one) is asked by the main thread and proven the same way
        if let RenderEvent::Ai(req) = &e && prover.request(req) && matches!(&**req, AiRequest::Enrich { id, .. } if id & ws_sim::proving::MINE != 0) { continue; }
        out.push(MainMsg::Render(e));
    }
}
