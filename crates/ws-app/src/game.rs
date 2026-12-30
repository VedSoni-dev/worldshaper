//! The game core. Knows nothing about winit: a host (window or offscreen loop) feeds it input events and
//! calls `frame`. It owns the renderer, audio, AI, UI bridge, the running world and all scheduling on the main thread.
use crate::alloc::{self, HotScope};
use crate::camera::Look;
use crate::governor::{Attention, Decision, Governor};
use crate::input::{self, vk, Bindings, ACTIONS, MOUSE};
use crate::meshing::{LodDirector, MeshDirector, PreviewDirector};
use crate::platform::{self, now_ns, now_s};
use crate::pool::Pool;
use crate::shelf::{self, Shelf, ShelfMsg};
use crate::simthread::{self, MainMsg, SimCtl, SimHandle, Start};
use crate::stats::Ring;
use crate::uihost::{AiInfo, ImportStage, UiFrameOut, UiHost, UiMode, UiView};
use glam::Vec3;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use ws_ai::{Ai, AiStatus};
use ws_audio::Audio;
use ws_gen::Generator;
use ws_render::{FrameInput, FrameStats, Renderer};
use ws_save::{Thumb, THUMB_H, THUMB_W};
use ws_sim::VoxelEvent;
use ws_types::*;
use ws_ui::{UiAction, UiInput, UiKey};

pub const CLASSIC_NAME: &str = "Classic Valley";
const THUMB_EVERY_S: f64 = 300.0;
const MSGS_PER_FRAME: usize = 6000;

#[derive(Clone, Debug)]
pub enum InputEvent {
    /// Keyboard key or mouse button (`input::MOUSE + n`).
    Key { code: u16, down: bool, repeat: bool },
    Text(String),
    /// Cursor position in window points.
    Cursor { x: f32, y: f32 },
    /// Raw mouse motion in counts.
    Motion { dx: f32, dy: f32 },
    /// Wheel, in lines (positive y = away from the user).
    Scroll { dx: f32, dy: f32 },
    Mods { shift: bool, cmd: bool, ctrl: bool },
}

#[derive(Clone, Debug)]
pub enum StartMode {
    /// Menus over a live view of the last world.
    Home,
    /// Straight into a world: an existing id, or a fresh one.
    Open(String),
    New { name: String, settings: Box<WorldSettings>, persist: bool },
}

#[derive(Clone, Debug)]
pub struct GameOpts {
    pub start: StartMode,
    /// Bots, benchmarks and soak runs: no system dialogs, no AI, settings are not read or written.
    pub automation: bool,
    pub workers: Option<(usize, usize)>,
    pub job_delay_ms: u32,
    /// Hold quality at its best (benchmarks, captures).
    pub lock_quality: bool,
    /// An AI provider for an automated run that asks for one by name (bot script line `ai`); otherwise automation has none.
    /// Provider, target and model (an empty model keeps the settings' own).
    pub ai: Option<(AiProvider, String, String)>,
}
impl Default for GameOpts { fn default() -> Self { GameOpts { start: StartMode::Home, automation: false, workers: None, job_delay_ms: 0, lock_quality: false, ai: None } } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Home, Loading { since: f64 }, Playing }

struct Session {
    sim: SimHandle, snap: crate::triple::Reader<Snapshot>, id: String, name: String, registry: Option<Arc<Registry>>, generator: Option<Arc<Generator>>, source: Option<Arc<crate::colgen::ColumnSource>>,
    started: bool, told_paused: bool, dead: bool, music_mood: f32, biome: Sym, hud_seen: usize,
}

struct PendingCreate { id: u32, name: String, settings: Box<WorldSettings>, deadline: f64 }

/// What the host needs to know after a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameReport {
    pub frame_ms: f32, pub stats: FrameStats,
    /// Seconds until the next frame should start; 0 = as soon as the display allows.
    pub interval: f32,
    pub capture_mouse: bool, pub text_cursor: bool, pub fullscreen: bool,
}

/// How often each presentation event arrived, for scripts that wait for one and for the bot's report.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EventsSeen { pub impact: u32, pub kill: u32, pub heavy: u32, pub slash: u32, pub telegraph: u32, pub spell: u32, pub topple: u32, pub title: u32, pub ripple: u32, pub sound: u32, pub bubble: u32, pub toast: u32, pub forming: u32 }
impl EventsSeen {
    fn note(&mut self, e: &RenderEvent) {
        match e {
            RenderEvent::Impact { power, kill, .. } => { self.impact += 1; if *kill { self.kill += 1; } if *power >= 70 { self.heavy += 1; } }
            RenderEvent::Slash { .. } => self.slash += 1, RenderEvent::Telegraph { .. } => self.telegraph += 1, RenderEvent::Spell { .. } => self.spell += 1, RenderEvent::Topple { .. } => self.topple += 1,
            RenderEvent::Title { .. } => self.title += 1, RenderEvent::Ripple { .. } => self.ripple += 1, RenderEvent::Sound { .. } => self.sound += 1, RenderEvent::Bubble { .. } => self.bubble += 1,
            RenderEvent::Toast { .. } => self.toast += 1, RenderEvent::Forming { .. } => self.forming += 1, _ => {}
        }
    }
    pub fn list(&self) -> [(&'static str, u32); 13] { [("impact", self.impact), ("kill", self.kill), ("heavy", self.heavy), ("slash", self.slash), ("telegraph", self.telegraph), ("spell", self.spell), ("topple", self.topple), ("title", self.title), ("ripple", self.ripple), ("sound", self.sound), ("bubble", self.bubble), ("toast", self.toast), ("forming", self.forming)] }
    pub fn of(&self, kind: &str) -> Option<u32> { self.list().iter().find(|x| x.0 == kind).map(|x| x.1) }
}

pub struct Game {
    pub opts: GameOpts, pub settings: AppSettings, applied: AppSettings, save_settings_at: Option<f64>,
    pub renderer: Renderer, pub audio: Audio, pub sound: crate::soundscape::Soundscape, ai: Option<Ai>, pub pool: Arc<Pool>, pub ui: UiHost, shelf: Shelf,
    session: Option<Session>, pub mode: Mode, /** loading step 2: (since, last time meshing was busy) */ settling: Option<(f64, f64)>, pub hero: crate::hero::Hero, hero_on: bool, live_view_failed: bool, pending_create: Option<PendingCreate>, next_ai_id: u32, /** creations waiting for a world to be played: (world id, "" = whichever is next) */ pending_bring: Vec<(String, Creation)>,
    pub meshes: MeshDirector, pub lod: LodDirector, preview: PreviewDirector, pub governor: Governor, decision: Decision,
    bindings: Bindings, held: [bool; ACTIONS], pressed: Vec<Action>, listening: Option<Action>,
    pub look: Look, captured: bool, digging: bool, sprint_on: bool, crouch_on: bool, last_jump_tap: f64, use_repeat_at: f64, scroll_acc: f32, spell_ix: usize,
    hide_ui: bool, show_debug: bool, want_screenshot: bool, pub screenshot_dir: Option<PathBuf>,
    ui_in: UiInput, ui_out: UiFrameOut, actions: Vec<UiAction>, mods: (bool, bool, bool),
    size_px: (u32, u32), scale_factor: f32, pub attention: Attention, pub display_hz: u32,
    idle_snap: Snapshot, time: f64, last_frame_ns: u64, pub frames: u64, pub frame_ms: Ring, pub hot_allocs: u64, pub last_stats: FrameStats,
    thumbs_have: Vec<String>, next_thumb_at: f64, thumb_pending: bool, last_thumb: Option<Thumb>, was_paused: bool,
    opens: VecDeque<PathBuf>, import_file: Option<PathBuf>, pub export_override: Option<PathBuf>,
    /// Bots: movement decided elsewhere replaces the held keys.
    pub auto_move: Option<MoveInput>,
    /// Bots: a frame is exactly this long, whatever the clock says (film strips).
    pub fixed_dt: Option<f32>,
    /// Render events seen since the start, by kind, and the last one of each kind in words (bots, reports).
    pub seen: EventsSeen, /** the margin note last shown, as sent (bots) */ pub last_note: String, light_at: (Vec3, u64), offers: crate::offer::Offers, map: crate::mapper::Mapper,
    ai_test_on: AiProvider, quit: bool, debug: String, next_slow: f64, shed: u8, next_shed: f64, pub footprint_mb: f32, ai_info_at: f64,
}

/// Where the mouth of whoever the player is talking to is on screen, 0..1 from the top left.
fn talk_anchor(snap: &Snapshot, alpha: f32, cam: &ws_render::Camera, aspect: f32) -> Option<[f32; 2]> {
    let who = snap.hud.talk.as_ref()?.who;
    let e = snap.ents.iter().find(|e| e.id == who)?;
    let d = e.prev.lerp(e.pos, alpha) + Vec3::Y * 1.45 * e.scale.max(0.3) - cam.pos;
    let (f, r, u) = cam.basis();
    let z = d.dot(f);
    if z < 0.2 { return None; }
    let t = (cam.fov_deg.to_radians() * 0.5).tan() * z;
    Some([(0.5 + 0.5 * d.dot(r) / (t * aspect)).clamp(0.12, 0.82), (0.5 - 0.5 * d.dot(u) / t).clamp(0.2, 0.62)])
}

pub fn thumb_id(world: &str) -> u64 { rng::hash_str(world) | 1 }

impl Game {
    pub fn new(window: Option<Arc<winit::window::Window>>, w: u32, h: u32, scale_factor: f32, opts: GameOpts) -> Result<Game, String> {
        let mut settings = if opts.automation { AppSettings::default() } else { std::panic::catch_unwind(ws_save::load_settings).unwrap_or_default() };
        if opts.automation { settings.ai_provider = AiProvider::Off; }
        if let Some((p, target, model)) = &opts.ai { settings.ai_provider = *p; settings.ai_target.clone_from(target); if !model.is_empty() { settings.ai_model.clone_from(model); } }
        let renderer = Renderer::new(window, w.max(1), h.max(1), &settings)?;
        let audio = Audio::start(&settings);
        let (hot, cold) = opts.workers.unwrap_or_else(crate::pool::default_layout);
        let pool = Arc::new(Pool::new(hot, cold));
        pool.set_delay_ms(opts.job_delay_ms);
        // Bots, benchmarks and soak runs never start an AI provider (no child process, no network) unless a script names one.
        let ai = if opts.automation && opts.ai.is_none() { None } else { Some(Ai::start_with_target(settings.ai_provider, &settings.ai_model, &settings.ai_target, ws_save::home().join("cache").join("ai"))) };
        let mut governor = Governor::new();
        governor.locked = opts.lock_quality;
        let bindings = Bindings::from_settings(&settings);
        let mut g = Game {
            applied: settings.clone(), settings, save_settings_at: None, renderer, audio, sound: crate::soundscape::Soundscape::new(), ai, pool, ui: UiHost::new(), shelf: Shelf::new(),
            session: None, mode: Mode::Home, settling: None, hero: crate::hero::Hero::new(), hero_on: false, live_view_failed: false, pending_create: None, next_ai_id: 0x4000_0000, pending_bring: Vec::new(),
            meshes: MeshDirector::new(), lod: LodDirector::new(), preview: PreviewDirector::new(), governor, decision: Decision { level: 0, fps_cap: 60, saver: false, stop_render: false },
            bindings, held: [false; ACTIONS], pressed: Vec::with_capacity(16), listening: None,
            look: Look::default(), captured: false, digging: false, sprint_on: false, crouch_on: false, last_jump_tap: -10.0, use_repeat_at: 0.0, scroll_acc: 0.0, spell_ix: 0,
            hide_ui: false, show_debug: false, want_screenshot: false, screenshot_dir: None,
            ui_in: UiInput { keys: Vec::with_capacity(32), text: String::with_capacity(64), ..Default::default() }, ui_out: UiFrameOut::default(), actions: Vec::with_capacity(16), mods: (false, false, false),
            size_px: (w.max(1), h.max(1)), scale_factor: scale_factor.max(0.5), attention: Attention::Focused, display_hz: 60,
            idle_snap: Snapshot::default(), time: 0.0, last_frame_ns: now_ns(), frames: 0, frame_ms: Ring::new(4096), hot_allocs: 0, last_stats: FrameStats::default(),
            thumbs_have: Vec::new(), next_thumb_at: f64::MAX, thumb_pending: false, last_thumb: None, was_paused: true,
            opens: VecDeque::new(), import_file: None, export_override: None,
            auto_move: None, fixed_dt: None, seen: EventsSeen::default(), last_note: String::new(), light_at: (Vec3::splat(1.0e9), 0), offers: crate::offer::Offers::default(), map: Default::default(), ai_test_on: AiProvider::Off, quit: false, debug: String::with_capacity(1024), next_slow: 0.0, shed: 0, next_shed: 0.0, footprint_mb: 0.0, ai_info_at: 0.0, opts,
        };
        g.meshes.radius_m = g.settings.view_chunks.clamp(4, 16) as f32 * VIEW_CHUNK as f32 + 16.0;
        g.ui.set_bindings(&g.bindings, None);
        Ok(g)
    }

    // ------------------------------------------------------------------ host side
    pub fn resize(&mut self, w: u32, h: u32, scale_factor: f32) {
        if w == 0 || h == 0 { return; }
        self.scale_factor = scale_factor.max(0.5);
        if (w, h) != self.size_px { self.size_px = (w, h); self.renderer.resize(w, h); }
    }
    /// The mouse is steering the camera (no page is open).
    pub fn has_mouse(&self) -> bool { self.captured }
    pub fn size_px(&self) -> (u32, u32) { self.size_px }
    pub fn quit_requested(&self) -> bool { self.quit }
    pub fn request_quit(&mut self) { self.quit = true; }
    pub fn world_id(&self) -> Option<&str> { self.session.as_ref().map(|s| s.id.as_str()) }
    pub fn snapshot(&self) -> &Snapshot { self.session.as_ref().map(|s| s.snap.get()).unwrap_or(&self.idle_snap) }
    pub fn sim_shared(&self) -> Option<&Arc<simthread::SimShared>> { self.session.as_ref().map(|s| &s.sim.shared) }
    pub fn registry(&self) -> Option<&Arc<Registry>> { self.session.as_ref().and_then(|s| s.registry.as_ref()) }
    pub fn generator(&self) -> Option<&Arc<Generator>> { self.session.as_ref().and_then(|s| s.generator.as_ref()) }
    /// A file handed to the app (Finder, drag and drop, command line).
    pub fn open_file(&mut self, p: PathBuf) { if self.opens.len() < 8 { self.opens.push_back(p); } }
    /// Send a command to the running world (bots).
    pub fn command(&mut self, c: Command) { if let Some(s) = &mut self.session { s.sim.send(c); } }
    /// Bots: hurt the nearest of a species down to `pct` of its health.
    pub fn wound(&mut self, species: Sym, pct: u8) { if self.opts.automation && let Some(s) = &self.session { s.sim.ctl(SimCtl::Wound { species, pct }); } }
    pub fn ui_action(&mut self, a: UiAction) { self.actions.push(a); }
    /// Window lost or gained focus, or was hidden.
    pub fn set_attention(&mut self, a: Attention) {
        if a != Attention::Focused && self.attention == Attention::Focused {
            self.release_controls();
            if self.mode == Mode::Playing { self.checkpoint(false); }
        }
        self.attention = a;
    }

    pub fn input(&mut self, ev: InputEvent) {
        match ev {
            InputEvent::Mods { shift, cmd, ctrl } => { self.mods = (shift, cmd, ctrl); self.ui_in.shift = shift; self.ui_in.cmd = cmd; }
            InputEvent::Cursor { x, y } => self.ui_in.mouse = [x, y],
            InputEvent::Motion { dx, dy } => if self.captured { self.look.mouse(dx, dy, &self.settings); },
            // One wheel line is a hotbar slot in the world and 40 points in the menus.
            InputEvent::Scroll { dx, dy } => { if self.captured { self.scroll_acc += dy; } else { self.ui_in.scroll[0] += dx * 40.0; self.ui_in.scroll[1] += dy * 40.0; } }
            InputEvent::Text(t) => { if !self.captured { for c in t.chars() { if !c.is_control() && self.ui_in.text.len() < 256 { self.ui_in.text.push(c); } } } }
            InputEvent::Key { code, down, repeat } => self.key(code, down, repeat),
        }
    }

    fn key(&mut self, code: u16, down: bool, repeat: bool) {
        if let Some(a) = self.listening {
            if down && !repeat {
                if code != vk::ESCAPE { input::rebind(&mut self.settings, a, code); self.settings_changed(); }
                self.listening = None;
                self.ui.set_bindings(&self.bindings, None);
            }
            return;
        }
        if (MOUSE..MOUSE + 3).contains(&code) {
            let i = (code - MOUSE) as usize;
            if !self.captured {
                if down && !self.ui_in.down[i] { self.ui_in.pressed[i] = true; }
                if !down && self.ui_in.down[i] { self.ui_in.released[i] = true; }
                self.ui_in.down[i] = down;
            }
        } else if down && let Some(k) = input::ui_key(code, self.mods.1) && self.ui_in.keys.len() < 32 { self.ui_in.keys.push(k); }
        if down && !repeat && code == vk::F3 { self.show_debug = !self.show_debug; }
        // `?` (the / key) in the world asks the chronicler for ideas; so does holding the History key
        if down && !repeat && code == 44 && self.captured { self.ui.help_key(); }
        if down && !repeat && code == vk::F11 { self.settings.fullscreen = !self.settings.fullscreen; self.settings_changed(); }
        let mut n = 0;
        let mut acts = [Action::Forward; 4];
        for a in self.bindings.actions(code) { if n < 4 { acts[n] = a; n += 1; } }
        for &a in &acts[..n] {
            self.held[a as usize] = down;
            if down && !repeat {
                if a == Action::Screenshot { self.want_screenshot = true; }
                // Mouse-bound actions only reach the menus while the mouse is driving the world.
                if (code < MOUSE || self.captured) && self.ui_in.keys.len() < 32 { self.ui_in.keys.push(UiKey::Action(a)); }
                if self.captured && self.pressed.len() < 16 { self.pressed.push(a); }
            }
        }
    }

    fn release_controls(&mut self) {
        self.held = [false; ACTIONS]; self.pressed.clear(); self.sprint_on = false; self.crouch_on = false; self.scroll_acc = 0.0;
        if let Some(s) = &mut self.session && s.started {
            s.sim.send(Command::Move(MoveInput { yaw: self.look.yaw, pitch: self.look.pitch, ..Default::default() }));
            if self.digging { s.sim.send(Command::Dig(false)); }
        }
        self.digging = false;
    }

    // ------------------------------------------------------------------ sessions
    fn start_session(&mut self, start: Start, play: bool) {
        self.end_session(true);
        let (id, name) = match &start { Start::New { name, .. } => (String::new(), name.clone()), Start::Open { id, .. } => (id.clone(), self.shelf.world(id).map(|w| w.name.clone()).unwrap_or_default()) };
        let (sim, snap) = simthread::start(start, self.pool.clone(), true);
        self.session = Some(Session { sim, snap, id, name, registry: None, generator: None, source: None, started: false, told_paused: true, dead: false, music_mood: 100.0, biome: Sym::NONE, hud_seen: 0 });
        self.mode = if play { Mode::Loading { since: now_s() } } else { Mode::Home };
        self.was_paused = true;
        if play { self.ui.enter_game(); }
    }
    fn end_session(&mut self, save: bool) {
        self.release_controls();
        self.map.close();
        if let Some(mut s) = self.session.take() {
            let thumb = if save && s.started { self.last_thumb.take() } else { None };
            s.sim.stop(thumb, 5.0);
        }
        self.hero.leave(&mut self.meshes); self.hero.world_closed(); self.hero_on = false;
        self.renderer.clear_world(); self.meshes.clear(); self.lod.clear(); self.preview.clear(); self.sound.reset();
        self.last_thumb = None; self.thumb_pending = false; self.next_thumb_at = f64::MAX; self.captured = false;
    }
    fn new_world(&mut self, name: String, mut settings: Box<WorldSettings>, persist: bool, play: bool) {
        settings.sanitize();
        let name = if name.trim().is_empty() { CLASSIC_NAME.to_string() } else { text::clean(&name, limits::NAME_LEN) };
        self.start_session(Start::New { name, settings, profile: Box::new(self.settings.profile.clone()), persist }, play);
    }
    fn open_world(&mut self, id: &str, play: bool) {
        if self.session.as_ref().is_some_and(|s| s.id == id && !s.dead) {
            // Already the world behind the menu: no reload, just step in.
            if play { self.hero.leave(&mut self.meshes); self.mode = Mode::Loading { since: now_s() }; self.ui.enter_game(); }
            return;
        }
        self.start_session(Start::Open { id: id.to_string(), profile: Box::new(self.settings.profile.clone()) }, play);
    }
    /// Home's Play: the world behind the menu, the last world, or a new Classic valley.
    fn play(&mut self) {
        if let Some(s) = &self.session && !s.dead {
            if s.id.is_empty() { s.sim.ctl(SimCtl::Persist { name: s.name.clone() }); }
            self.hero.leave(&mut self.meshes);
            self.mode = Mode::Loading { since: now_s() };
            self.ui.enter_game();
        } else if !self.settings.last_world.is_empty() && self.shelf.world(&self.settings.last_world).is_some() {
            let id = self.settings.last_world.clone();
            self.open_world(&id, true);
        } else {
            self.new_world(CLASSIC_NAME.into(), Box::default(), true, true);
        }
    }
    /// The world shown behind the menus.
    fn start_live_view(&mut self) {
        if self.session.is_some() || self.live_view_failed { return; }
        let last = self.settings.last_world.clone();
        if !last.is_empty() && self.shelf.world(&last).is_some() { self.open_world(&last, false); }
        else { self.new_world(CLASSIC_NAME.into(), Box::default(), false, false); }
    }
    fn to_home(&mut self) {
        self.release_controls();
        self.checkpoint(true);
        self.mode = Mode::Home;
        self.ui.go_home();
        self.refresh_worlds();
    }
    /// Ask for an autosave now; with `thumb`, a fresh picture goes with it once it is rendered.
    fn checkpoint(&mut self, thumb: bool) {
        let Some(s) = &self.session else { return };
        if !s.started || s.dead { return; }
        if thumb && !self.thumb_pending { self.renderer.request_thumb(); self.thumb_pending = true; }
        else { s.sim.ctl(SimCtl::Save { thumb: None }); }
    }
    fn refresh_worlds(&mut self) { self.shelf.refresh_worlds(self.thumbs_have.clone()); }

    // ------------------------------------------------------------------ frame
    pub fn frame(&mut self) -> FrameReport {
        let t_start = now_ns();
        let dt = ((t_start - self.last_frame_ns) as f64 * 1e-9).clamp(0.0005, 0.25) as f32;
        let dt = self.fixed_dt.unwrap_or(dt);
        self.last_frame_ns = t_start;
        let now = now_s();
        self.time += dt as f64;
        self.frames += 1;
        if self.frames == 2 { self.first_frame_done(); }
        if platform::quit_signalled() { self.quit = true; }
        if now >= self.next_slow { self.slow_tick(now); self.next_slow = now + 1.0; }
        self.governor.poll_system(now);

        self.drain_shelf();
        self.drain_sim(now);
        self.drain_ai(now);
        self.drain_opens();

        let hot = self.frames > 600;
        let scope = hot.then(HotScope::enter);
        if let Some(s) = &mut self.session { s.snap.update(); s.sim.flush(); }

        // ---- loading -> playing ----
        let (started, publish_ns, ppos) = match &self.session { Some(s) => { let sn = s.snap.get(); (s.started, sn.publish_ns, sn.player.pos) } None => (false, 0, Vec3::ZERO) };
        let mut progress = 0.0;
        if let Mode::Loading { since } = self.mode {
            if started && publish_ns != 0 { progress = self.meshes.progress(BlockPos::from_vec(ppos).column()); }
            let waited = now - since;
            let ready = self.pending_create.is_none() && started && publish_ns != 0;
            // Step 1: the land around the player is on screen (from generated columns; the world is still paused).
            if ready && self.settling.is_none() && (progress >= 0.995 || (waited > 20.0 && progress > 0.5) || waited > 45.0) { self.settling = Some((now, now)); }
            // Step 2: the world wakes behind the card. Its first tick joins light across column borders and re-sends
            // those sections; the card lifts once they are redrawn, so the first look is finished, not popping in.
            if let Some((from, busy_at)) = self.settling {
                let ticked = self.session.as_ref().is_some_and(|s| s.sim.shared.ticks_run.load(std::sync::atomic::Ordering::Relaxed) >= 3);
                let busy = self.meshes.pending() > 0 || self.meshes.in_flight() > 0 || self.renderer.pending_sections() > 0;
                if busy || !ticked { self.settling = Some((from, now)); }
                progress = 1.0;
                if (ticked && now - busy_at > 0.2 && now - from > 0.5) || now - from > 4.0 {
                    log::info!("world shown after {:.2} s of loading and {:.2} s settling (mesh work {}, in flight {}, uploads {})", waited, now - from, self.meshes.pending(), self.meshes.in_flight(), self.renderer.pending_uploads());
                    self.settling = None;
                    self.mode = Mode::Playing;
                    self.next_thumb_at = now + 20.0;
                    if let Some(s) = &mut self.session {
                        let id = s.id.clone();
                        let mut i = 0;
                        while i < self.pending_bring.len() {
                            if self.pending_bring[i].0.is_empty() || self.pending_bring[i].0 == id { let (_, c) = self.pending_bring.remove(i); let t = c.thing(); s.sim.send(Command::Import(Box::new(c))); s.sim.send(Command::CreativeGive { thing: t, count: 1 }); } else { i += 1; }
                        }
                    }
                }
            }
            if self.session.is_none() && self.pending_create.is_none() { self.settling = None; self.mode = Mode::Home; self.ui.go_home(); }
        } else { self.settling = None; }

        // ---- controls -> commands ----
        let want_capture = self.mode == Mode::Playing && !self.ui_out.wants_pointer && self.attention == Attention::Focused && self.listening.is_none();
        if want_capture != self.captured {
            if !want_capture { self.release_controls(); } else { self.ui_in.down = [false; 3]; self.pressed.clear(); }
            self.captured = want_capture;
        }
        if self.captured { self.gameplay(now); }

        // ---- camera ----
        let (wpt, hpt) = (self.size_px.0 as f32 / self.scale_factor, self.size_px.1 as f32 / self.scale_factor);
        let alpha;
        let mut hero_focus = None;
        let cam = {
            let (snap, reg, generator, started, staged) = match &self.session { Some(s) => (s.snap.get(), s.registry.as_ref(), s.generator.as_ref(), s.started && !s.dead, s.id.is_empty()), None => (&self.idle_snap, None, None, false, false) };
            alpha = if snap.paused || snap.publish_ns == 0 { 1.0 } else { ((t_start.saturating_sub(snap.publish_ns)) as f32 / simthread::TICK_NS as f32).clamp(0.0, 1.0) };
            if self.mode == Mode::Playing { {
                let head = snap.hud.talk.as_ref().and_then(|t| snap.ents.iter().find(|e| e.id == t.who)).map(|e| e.prev.lerp(e.pos, alpha) + Vec3::Y * 1.45 * e.scale.max(0.3));
                self.look.talk(head, &snap.player, dt, &self.settings);
                self.look.player(&snap.player, alpha, dt, &self.settings, &self.meshes, reg.map(|r| &**r))
            } }
            else if self.mode == Mode::Home && started && snap.publish_ns != 0 && let (Some(registry), Some(generator)) = (reg, generator) {
                // The menu's backdrop is a directed tour of the paused world (docs/build/hero.md).
                let out = self.hero.frame(&crate::hero::HeroIn { dt, snap, registry, generator, mouse: self.ui_in.mouse, size: [wpt, hpt], reduce_motion: self.settings.reduce_motion, staged, covered: self.ui.sheet_open(), greeting: self.ui.greeting(), brisk: self.ui.in_intro(), left: self.ui.signpost_right() }, &mut self.meshes, &mut self.renderer);
                hero_focus = Some(out.focus);
                out.cam
            } else {
                if self.mode == Mode::Home { self.hero.waiting([wpt, hpt]); }
                self.look.home(&snap.player, dt, &self.settings, &self.meshes, reg.map(|r| &**r))
            }
        };
        self.hero_on = hero_focus.is_some();

        // ---- UI ----
        self.ui_in.size = [wpt, hpt]; self.ui_in.scale = self.scale_factor; self.ui_in.dt = dt;
        let real_mouse = self.ui_in.mouse;
        if self.captured { self.ui_in.mouse = [-1.0e4, -1.0e4]; }
        if self.show_debug { self.write_debug(); }
        {
            let snap = match &self.session { Some(s) => s.snap.get(), None => &self.idle_snap };
            let name = self.session.as_ref().map(|s| s.name.as_str()).unwrap_or("");
            let (thumb, line) = match &self.session { Some(s) => (if self.thumbs_have.contains(&s.id) { thumb_id(&s.id) } else { 0 }, snap.hud.history.last().map(|h| h.title.as_str()).unwrap_or("")), None => (0, "") };
            let mode = match self.mode { Mode::Home => UiMode::Home, Mode::Loading { .. } => UiMode::Loading { name, progress, thumb, line }, Mode::Playing => UiMode::Playing };
            // Under the menu: dawn haze until the first shot is meshed, then its dissolves between shots. If the land
            // behind the menu could not be loaded at all, the plain sky shows.
            let under: &[ws_ui::Draw] = if self.mode == Mode::Home && !self.live_view_failed { self.hero.draws() } else { &[] };
            if self.mode == Mode::Playing {
                self.ui.set_talk(talk_anchor(snap, alpha, &cam, wpt / hpt.max(1.0)), self.spell_ix);
                if let Some(reg) = self.session.as_ref().and_then(|s| s.registry.as_ref()) { self.offers.step(&mut self.ui, snap, reg, dt); }
            }
            let view = UiView { mode, snap, yaw: self.look.yaw, pitch: self.look.pitch, debug: self.show_debug.then_some(self.debug.as_str()), under };
            self.ui.help_hold(matches!(self.mode, Mode::Playing) && self.held[Action::History as usize], self.ui_in.dt);
            self.ui_out = self.ui.frame(&self.ui_in, &view, &mut self.settings, &mut self.actions);
        }
        self.ui_in.mouse = real_mouse;
        self.ui_in.keys.clear(); self.ui_in.text.clear(); self.ui_in.pressed = [false; 3]; self.ui_in.released = [false; 3]; self.ui_in.scroll = [0.0; 2];
        drop(scope);
        if let Some(t) = self.ui.take_copy() { platform::set_clipboard(&t); }
        if !self.actions.is_empty() { let acts = std::mem::take(&mut self.actions); for a in acts { self.act(a, now); } }
        if self.settings != self.applied { self.settings_changed(); }
        let scope = hot.then(HotScope::enter);

        // ---- pause ----
        let running = self.mode == Mode::Playing || (matches!(self.mode, Mode::Loading { .. }) && self.settling.is_some());
        let pause = !running || (self.mode == Mode::Playing && self.ui_out.pause) || self.attention == Attention::Hidden;
        if let Some(s) = &mut self.session && s.started && s.told_paused != pause { s.sim.ctl(SimCtl::Pause(pause)); s.told_paused = pause; }
        if pause && !self.was_paused && self.mode == Mode::Playing { self.checkpoint(true); }
        self.was_paused = pause;

        // ---- light for the player's own body and hands ----
        if self.mode == Mode::Playing && (self.light_at.0.distance(cam.pos) > 3.0 || self.frames >= self.light_at.1) { self.light_at = (cam.pos, self.frames + 20); self.meshes.fill_light(cam.pos); }

        // ---- the map: one column a frame, a picture only while it is open ----
        if self.mode == Mode::Playing && let Some(s) = &self.session && let Some(reg) = &s.registry {
            self.map.see(cam.pos, &self.meshes, reg);
            if self.ui.map_open() { let m = self.map.picture(cam.pos, now, &mut self.renderer); self.ui.set_map(m); }
        }

        // ---- meshing and distant terrain ----
        let t_ns = now_ns();
        self.meshes.drain(&mut self.renderer, t_ns);
        if let Some(s) = &self.session && let (Some(reg), Some(generator)) = (&s.registry, &s.generator) {
            let focus = hero_focus.unwrap_or(if self.mode == Mode::Playing { cam.pos } else { s.snap.get().player.pos });
            // The backdrop's camera travels far from the paused player: give it real terrain there too.
            if hero_focus.is_some() && let Some(source) = &s.source {
                let (hero, meshes) = (&mut self.hero, &mut self.meshes);
                self.preview.take(4, |col| for y in 0..COLUMN_SECTIONS { let p = col.pos.section(y); let (b, l) = (col.sections[y as usize].clone(), col.light[y as usize].clone()); hero.on_section(p, &b, &l, 0); meshes.on_section(p, b, l, 0, false, t_ns); });
                self.preview.request(focus, &self.meshes, &self.pool, source, reg);
            }
            self.meshes.schedule(focus, &mut self.renderer, &self.pool, reg, t_ns);
            self.lod.step(focus, &mut self.renderer, &self.pool, generator, self.settings.view_chunks >= 6);
        }

        // ---- sound ----
        {
            let (snap, reg, mood, biome) = match &self.session { Some(s) => (s.snap.get(), s.registry.as_deref(), s.music_mood, s.biome), None => (&self.idle_snap, None, 100.0, Sym::NONE) };
            let meshes = &self.meshes;
            self.sound.frame(&mut self.audio, &crate::soundscape::FrameIn { snap, reg, cam_pos: cam.pos, cam_forward: crate::camera::forward(cam.yaw, cam.pitch), dt, menu: self.mode != Mode::Playing, paused: pause && self.mode == Mode::Playing, mood, biome }, &|p| meshes.cell(p));
        }

        // ---- draw ----
        let mut rendered = false;
        if !self.decision.stop_render {
            let snap = match &self.session { Some(s) => s.snap.get(), None => &self.idle_snap };
            let (snap, alpha) = if self.hero_on { (self.hero.snapshot(), 1.0) } else { (snap, alpha) };
            let f = FrameInput { snap, alpha, cam, time: self.time as f32, dt, ui: if self.hide_ui { None } else { self.ui.draw() }, atlas: self.ui.atlas(), hide_hand: self.hide_ui || self.ui_out.hud_hidden || self.mode != Mode::Playing || cam.third_person };
            self.last_stats = self.renderer.frame(&f);
            rendered = true;
        }
        drop(scope);
        if hot { self.hot_allocs += alloc::take_hot_allocs(); } else { alloc::take_hot_allocs(); }

        if self.want_screenshot { self.want_screenshot = false; self.screenshot(); }
        self.thumbs(now);
        // ws-save writes the file itself half a second after the last change.
        if self.save_settings_at.is_some_and(|t| now >= t) { self.save_settings_at = None; if !self.opts.automation { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ws_save::save_settings(&self.settings))); } }

        // ---- pacing and quality ----
        let frame_ms = (now_ns() - t_start) as f32 / 1e6;
        if rendered { self.frame_ms.push(frame_ms); }
        let wall_ms = dt * 1000.0;
        let d = self.governor.frame(now, if self.decision.fps_cap == 0 { wall_ms } else { frame_ms }, &self.settings, self.attention, self.mode == Mode::Home, self.display_hz);
        if d.level != self.decision.level { self.renderer.quality_step(d.level); self.meshes.detail_m = if d.level >= 3 { 24.0 } else { 48.0 }; }
        if d.saver != self.decision.saver || self.frames == 1 { if d.saver { self.pool.set_active(1, 2); } else { self.pool.set_active(usize::MAX, usize::MAX); } }
        self.decision = d;
        FrameReport { frame_ms, stats: self.last_stats, interval: if d.fps_cap == 0 || d.fps_cap >= self.display_hz.max(30) && self.attention == Attention::Focused && d.fps_cap == self.settings.fps_cap as u32 && d.fps_cap >= self.display_hz { 0.0 } else { 1.0 / d.fps_cap as f32 },
            capture_mouse: self.captured, text_cursor: self.ui_out.text_cursor, fullscreen: self.settings.fullscreen }
    }

    fn first_frame_done(&mut self) {
        // The menu is on screen; everything slower starts now.
        self.refresh_worlds();
        self.shelf.refresh_creations();
        self.shelf.refresh_presets();
        match self.opts.start.clone() {
            StartMode::Home => {}
            StartMode::Open(id) => self.open_world(&id, true),
            StartMode::New { name, settings, persist } => self.new_world(name, settings, persist, true),
        }
    }

    /// Once a second: memory, AI status, settings that follow the system.
    fn slow_tick(&mut self, now: f64) {
        self.footprint_mb = platform::footprint_bytes() as f32 / (1u64 << 20) as f32;
        if now >= self.next_shed {
            // Shed ladder: give memory back in steps while over the soft ceiling.
            if self.footprint_mb > 1100.0 && self.shed < 3 { self.shed += 1; self.next_shed = now + 2.0; }
            else if self.footprint_mb < 950.0 && self.shed > 0 { self.shed -= 1; self.next_shed = now + 30.0; }
            self.lod.radius = if self.shed >= 1 { 10 } else { limits::R_LOD };
            let base = self.settings.view_chunks.clamp(4, 16) as f32 * VIEW_CHUNK as f32 + 16.0;
            self.meshes.radius_m = (base - if self.shed >= 2 { 32.0 } else { 0.0 } - if self.shed >= 3 { 32.0 } else { 0.0 }).max(80.0);
        }
        if now >= self.ai_info_at { self.ai_info_at = now + 1.0; self.push_ai_info(); }
        if self.mode == Mode::Home && self.shelf.listed && matches!(self.opts.start, StartMode::Home) { self.start_live_view(); }
        // Keep the cards of the open world current (day, laws, recent history).
        if let Some(s) = &mut self.session && s.started {
            let snap = s.snap.get();
            let seen = Arc::as_ptr(&snap.hud) as usize;
            if seen != s.hud_seen {
                s.hud_seen = seen;
                s.biome = Sym::slug(&snap.hud.biome);
                let mut mood = 100.0f32;
                for l in &snap.hud.laws { if matches!(l.status, LawStatus::Active | LawStatus::Locked) { for d in &l.dials { if d.dial == Dial::MusicMood { mood = mood * d.v as f32 / 100.0; } } } }
                s.music_mood = mood.clamp(0.0, 400.0);
                if self.mode == Mode::Home { self.ui.set_worlds(&self.shelf.worlds, &self.thumbs_have, Some((&s.id, &snap.hud)), platform::unix_secs()); }
            }
        }
    }

    fn push_ai_info(&mut self) {
        let info = match &self.ai {
            Some(ai) => {
                let env = ai.key_source() == ws_ai::KeySource::Env;
                let test = match ai.test_result() { ws_ai::ProviderTest::Idle => None, ws_ai::ProviderTest::Running => Some((true, false, 0, String::new())), ws_ai::ProviderTest::Done { ok, millis, sample, note } => Some((false, ok, millis, if ok && !sample.is_empty() { sample } else { note })) };
                if test.is_none() { self.ai_test_on = self.settings.ai_provider; }
                AiInfo { providers: ai.available(), in_use: ai.provider_in_use(), key_tail: if self.settings.ai_provider == AiProvider::Server { ai.server_key_hint().unwrap_or_default() } else if env { String::new() } else { ai.key_hint().unwrap_or_default() }, key_from_env: env && self.settings.ai_provider != AiProvider::Server,
                    agents: ai.detect_agents().into_iter().map(|a| (a.name, a.command, a.ready, a.note)).collect(), test: test.clone(), test_on: self.ai_test_on,
                    page: {
                        let (st, now, in_use) = (ai.stats(), ai.uptime_secs(), ai.provider_in_use());
                        let note = ai.available().into_iter().find(|p| p.0 == self.settings.ai_provider).map(|p| p.2).unwrap_or_default();
                        ws_ui::game::AiPage { provider: Some(in_use).filter(|p| *p != AiProvider::Off), model: ai.model_in_use(), note, answered: st.answered, from_cache: st.from_cache, failed: st.failed, sent_today: st.sent_today, cap: st.daily_cap,
                            rows: ai.activity().into_iter().map(|a| ws_ui::game::AiRow { kind: a.kind.to_owned(), source: a.source, ok: a.ok, cached: a.cached, millis: a.millis, line: a.line, ago: now.saturating_sub(a.at) }).collect(),
                            test, world_on: self.session.as_ref().is_none_or(|s| s.snap.get().hud.settings.ai_enabled) }
                    } }
            }
            None => AiInfo::default(),
        };
        self.ui.set_ai(&info);
    }
    /// Is anything answering AI requests right now?
    fn ai_live(&self) -> bool { self.ai.as_ref().is_some_and(|ai| ai.provider_in_use() != AiProvider::Off) }

    fn drain_shelf(&mut self) {
        while let Ok(m) = self.shelf.rx.try_recv() {
            match m {
                ShelfMsg::Worlds(w) => {
                    self.shelf.worlds = w;
                    let first = !self.shelf.listed; self.shelf.listed = true;
                    self.ui.set_first_run(self.shelf.worlds.is_empty() && self.settings.last_world.is_empty());
                    if first && self.mode == Mode::Home && matches!(self.opts.start, StartMode::Home) { self.start_live_view(); }
                    let open = self.session.as_ref().filter(|s| s.started).map(|s| (s.id.as_str(), &*s.snap.get().hud));
                    self.ui.set_worlds(&self.shelf.worlds, &self.thumbs_have, open, platform::unix_secs());
                }
                ShelfMsg::Thumb(id, t) => { self.renderer.image(thumb_id(&id), THUMB_W as u32, THUMB_H as u32, &t); if !self.thumbs_have.contains(&id) { self.thumbs_have.push(id); } }
                ShelfMsg::Creations(c) => { self.shelf.creations = c; self.ui.set_creations(&self.shelf.creations); }
                ShelfMsg::Presets(p) => self.ui.set_presets(p),
                ShelfMsg::ImportRead { file } => self.ui.set_import(&file.to_string_lossy(), ImportStage::Checking, "", ""),
                ShelfMsg::Imported { file, read, result } => {
                    let f = file.to_string_lossy();
                    match result {
                        Ok(meta) => { self.ui.set_import(&f, ImportStage::Done, "", &meta.id); self.refresh_worlds(); }
                        Err(e) => self.ui.set_import(&f, if read { ImportStage::FailedCheck } else { ImportStage::FailedRead }, &e, ""),
                    }
                    self.import_file = None;
                }
                ShelfMsg::CreationImported(r) => match r {
                    Ok(c) => { self.ui.notify(&format!("{} added to Creations", c.name()), true); self.shelf.refresh_creations(); }
                    Err(e) => self.ui.notify(&e, false),
                },
                ShelfMsg::Note(text, ok) => self.ui.notify(&text, ok),
            }
        }
    }

    fn drain_opens(&mut self) {
        if self.frames < 3 || self.import_file.is_some() { return; }
        let Some(p) = self.opens.pop_front() else { return };
        match platform::document_kind(&p) {
            Some("world") => { self.ui.set_import(&p.to_string_lossy(), ImportStage::Reading, "", ""); self.import_file = Some(p.clone()); self.shelf.import(p); }
            Some(_) => self.shelf.import(p),
            None => self.ui.notify("That is not a Worldshaper file.", false),
        }
    }

    fn drain_sim(&mut self, now: f64) {
        let Some(s) = &mut self.session else { return };
        let t = now_ns();
        let mut failed: Option<String> = None;
        let mut n = 0;
        while n < MSGS_PER_FRAME {
            let Ok(m) = s.sim.msgs.try_recv() else { break };
            n += 1;
            match m {
                MainMsg::Voxel(VoxelEvent::Section { pos, blocks, light, version, urgent }) => { self.hero.on_section(pos, &blocks, &light, version); self.meshes.on_section(pos, blocks, light, version, urgent, t) }
                MainMsg::Voxel(VoxelEvent::ColumnGone(c)) => self.meshes.on_column_gone(c, &mut self.renderer),
                MainMsg::Render(e) => {
                    // Every event goes to the soundscape: it voices creatures, speech, blows and spells, not only `Sound`.
                    { let meshes = &self.meshes; self.sound.event(&mut self.audio, &e, s.snap.get(), s.registry.as_deref(), &|p| meshes.cell(p)); }
                    self.seen.note(&e);
                    if self.opts.automation && let RenderEvent::Toast { icon, text, .. } = &e && icon.as_str() == "guide" { self.last_note.clear(); self.last_note.push_str(text.split('\u{1F}').next().unwrap_or("")); }
                    match &e {
                        RenderEvent::Sound { .. } => self.ui.event(&e),
                        RenderEvent::Registry(r) => { s.registry = Some(r.clone()); self.renderer.registry(r.clone()); self.ui.set_registry(r.clone()); }
                        RenderEvent::People(p) => self.renderer.people(p.clone()),
                        RenderEvent::Ai(req) => {
                            match &self.ai {
                                // the built-in draft is already being proven; a connected AI writes richer ones beside it
                                Some(ai) => match &**req {
                                    AiRequest::Enrich { .. } if ai.provider_in_use() == AiProvider::Off || !s.snap.get().hud.settings.ai_enabled => {}
                                    AiRequest::Enrich { id, words, draft } if !words.is_empty() => { if let Some(registry) = s.registry.clone() { ai.request_pack(ws_ai::PackRequest { id: *id, words: words.clone(), promises: Vec::new(), vocabulary: s.snap.get().hud.met.iter().copied().take(200).collect(), draft: vec![(**draft).clone()], limits: Default::default(), registry }); } }
                                    r => ai.request(r.clone()),
                                },
                                _ => { let id = match &**req { AiRequest::Enrich { id, .. } | AiRequest::Dialogue { id, .. } | AiRequest::Flavor { id, .. } | AiRequest::WorldFromWords { id, .. } => *id }; s.sim.send(Command::Ai(Box::new(AiReply::Failed { id }))); }
                            }
                        }
                        RenderEvent::Bubble { who, .. } if self.ui.talk_open() && s.snap.get().hud.talk.as_ref().is_some_and(|t| t.who == *who) => self.ui.event(&e),
                        _ => { self.renderer.event(&e); self.ui.event(&e); }
                    }
                }
                MainMsg::Source(src) => s.source = Some(src),
                MainMsg::Started { id, name, registry, generator, source, spawn_yaw } => {
                    s.source = Some(source);
                    self.map.open(&id);
                    s.started = true; s.id = id; if !name.is_empty() { s.name = name; }
                    self.renderer.registry(registry.clone()); self.ui.set_registry(registry.clone());
                    s.registry = Some(registry); s.generator = Some(generator);
                    self.look.yaw = spawn_yaw; self.look.pitch = 0.0;
                    if !s.id.is_empty() && self.settings.last_world != s.id { self.settings.last_world = s.id.clone(); }
                }
                MainMsg::Persisted { id, name } => { self.map.rename(&id); s.id = id.clone(); s.name = name; self.settings.last_world = id; self.shelf.refresh_worlds(self.thumbs_have.clone()); }
                MainMsg::SaveFailed(e) => self.ui.notify(&format!("Can't save: {e}"), false),
                MainMsg::Note(text) => self.ui.notify(&text, true),
                MainMsg::Exported(r) => match r { Ok((to, bytes)) => self.ui.notify(&format!("Exported {} ({})", shelf::file_name(&to), shelf::size_text(bytes)), true), Err(e) => self.ui.notify(&e, false) },
                MainMsg::Forked(r) => { match r { Ok(m) => self.ui.notify(&format!("Forked as {}", m.name), true), Err(e) => self.ui.notify(&e, false) } self.shelf.refresh_worlds(self.thumbs_have.clone()); }
                MainMsg::Failed(e) => failed = Some(e),
                MainMsg::AiRetry(r) => if let Some(ai) = &self.ai { ai.repair_pack(r.id, r.failed); },
                MainMsg::Stopped => s.dead = true,
            }
        }
        if let Some(e) = failed.or_else(|| (s.dead && !self.quit).then(|| "The world closed.".to_string())) {
            log::error!("world failed: {e}");
            let was_live = self.mode == Mode::Home;
            self.ui.notify(&e, false);
            self.end_session(false);
            if was_live { self.live_view_failed = true; }
            self.mode = Mode::Home; self.ui.go_home();
            let _ = now;
        }
    }

    fn drain_ai(&mut self, now: f64) {
        if let Some(ai) = &self.ai {
            for _ in 0..8 {
                let Some(r) = ai.poll() else { break };
                if let AiReply::World { id, settings, truth } = &r && self.pending_create.as_ref().is_some_and(|p| p.id == *id) {
                    let p = self.pending_create.take().unwrap();
                    let mut st = settings.clone();
                    if !truth.is_empty() { st.strange_truth = truth.clone(); }
                    // The player's own choices for how to play stay theirs.
                    st.mode = p.settings.mode; st.difficulty = p.settings.difficulty; st.ai_enabled = p.settings.ai_enabled;
                    self.new_world(p.name, st, true, true);
                    return;
                }
                if matches!(r, AiReply::Failed { id } if self.pending_create.as_ref().is_some_and(|p| p.id == id)) { continue; }
                if let Some(s) = &mut self.session && s.started { s.sim.send(Command::Ai(Box::new(r))); }
            }
        }
        if self.pending_create.as_ref().is_some_and(|p| now >= p.deadline) {
            let p = self.pending_create.take().unwrap();
            self.new_world(p.name, p.settings, true, true);
        }
    }

    // ------------------------------------------------------------------ gameplay input
    fn gameplay(&mut self, now: f64) {
        let Some(s) = &mut self.session else { return };
        let snap = s.snap.get();
        let (hud, player) = (&snap.hud, &snap.player);
        if player.dead { self.pressed.clear(); return; }
        let h = |a: Action| self.held[a as usize];
        let mut use_now = false;
        for i in 0..self.pressed.len() {
            match self.pressed[i] {
                Action::Dig => { if player.target_entity.is_none() { s.sim.send(Command::Dig(true)); self.digging = true; } else { s.sim.send(Command::Attack); } }
                // T begins a conversation, not only right click: the margin note says so.
                Action::Talk => if hud.talk.is_none() && !player.target_entity.is_none() && snap.ents.iter().any(|e| e.id == player.target_entity && e.kind == EntKind::Villager) { s.sim.send(Command::Use); },
                Action::Use => { use_now = true; self.use_repeat_at = now + 0.28; }
                Action::Pick => s.sim.send(Command::Pick),
                Action::Drop => s.sim.send(Command::DropSlot { slot: hud.selected, all: self.mods.2 }),
                Action::Jump => { if now - self.last_jump_tap < 0.3 && hud.mode == GameMode::Creative { s.sim.send(Command::SetFly(!player.flying)); self.last_jump_tap = -10.0; } else { self.last_jump_tap = now; } }
                Action::Sprint => if self.settings.toggle_sprint { self.sprint_on = !self.sprint_on },
                Action::Crouch => if self.settings.toggle_crouch { self.crouch_on = !self.crouch_on },
                Action::Fly => s.sim.send(Command::SetFly(!player.flying)),
                Action::Camera => self.look.third_person = !self.look.third_person,
                Action::NextSpell => if !hud.spells.is_empty() { self.spell_ix = (self.spell_ix + 1) % hud.spells.len(); },
                Action::Cast => if let Some(sp) = hud.spells.get(self.spell_ix.min(hud.spells.len().saturating_sub(1))) { s.sim.send(Command::Cast { spell: sp.key }); },
                _ => {}
            }
        }
        self.pressed.clear();
        if self.digging && !h(Action::Dig) { s.sim.send(Command::Dig(false)); self.digging = false; }
        if h(Action::Use) && now >= self.use_repeat_at && !use_now { use_now = true; self.use_repeat_at = now + 0.2; }
        if use_now {
            // Right button: use what you point at, otherwise place what you hold, otherwise use what you hold.
            let reg = s.registry.as_deref();
            let interactive = !player.target_entity.is_none() || player.target.and_then(|(p, _)| self.meshes.cell(p)).zip(reg).is_some_and(|(c, r)| r.block(c.block()).role != BlockRole::None);
            let holding_block = hud.slots.get(hud.selected as usize).filter(|st| !st.is_empty()).zip(reg).is_some_and(|(st, r)| match st.thing.kind { ThingKind::Block => true, ThingKind::Item => r.item(st.thing.key).is_some_and(|d| d.places.is_some()), _ => false });
            let crouch = h(Action::Crouch) || self.crouch_on;
            s.sim.send(if (interactive && !crouch) || !holding_block || player.target.is_none() { Command::Use } else { Command::Place });
        }
        // Hotbar: wheel and digits.
        if self.scroll_acc.abs() >= 1.0 {
            let steps = self.scroll_acc.trunc() as i32; self.scroll_acc -= steps as f32;
            s.sim.send(Command::SelectSlot((hud.selected as i32 - steps).rem_euclid(HOTBAR as i32) as u8));
        }
        for k in &self.ui_in.keys { if let UiKey::Digit(n @ 1..=9) = k && !self.ui_out.wants_keys { s.sim.send(Command::SelectSlot(n - 1)); } }
        let axis = |pos: Action, neg: Action| (h(pos) as i32 - h(neg) as i32) as f32;
        let sprint = if self.settings.toggle_sprint { self.sprint_on } else { h(Action::Sprint) };
        let crouch = if self.settings.toggle_crouch { self.crouch_on } else { h(Action::Crouch) };
        let dir = [axis(Action::Right, Action::Left), axis(Action::Forward, Action::Back)];
        if dir == [0.0, 0.0] { self.sprint_on = false; }
        let typing = self.ui_out.wants_keys;
        if let Some(m) = self.auto_move { self.look.yaw = m.yaw; self.look.pitch = m.pitch; s.sim.send(Command::Move(m)); return; }
        s.sim.send(Command::Move(MoveInput {
            dir: if typing { [0.0, 0.0] } else { dir }, yaw: self.look.yaw, pitch: self.look.pitch, jump: h(Action::Jump) && !typing, sprint, crouch,
            rise: if player.flying && !typing { (h(Action::Jump) as i32 - crouch as i32) as f32 } else { 0.0 },
        }));
    }

    // ------------------------------------------------------------------ UI actions
    fn act(&mut self, a: UiAction, now: f64) {
        match a {
            UiAction::Play => self.play(),
            UiAction::OpenWorld(id) => self.open_world(&id, true),
            UiAction::CreateWorld { name, settings, words } => {
                let words = text::clean(&words, limits::DESCRIBE_LEN);
                let ai_ready = self.ai_live() && self.ai.as_ref().is_some_and(|ai| matches!(ai.status(), AiStatus::Ready | AiStatus::Busy(_))) && settings.ai_enabled;
                if !words.is_empty() && ai_ready {
                    // The built-in reading is already in `settings`; give the AI a few seconds to do better.
                    self.next_ai_id = self.next_ai_id.wrapping_add(1);
                    let id = self.next_ai_id;
                    if let Some(ai) = &self.ai { ai.request(AiRequest::WorldFromWords { id, words }); }
                    self.end_session(true);
                    self.pending_create = Some(PendingCreate { id, name, settings, deadline: now + 8.0 });
                    self.mode = Mode::Loading { since: now }; self.ui.enter_game();
                } else {
                    let mut settings = settings;
                    if !words.is_empty() && settings.strange_truth.is_empty() && *settings == WorldSettings::default() {
                        let (s2, truth) = ws_create::world_from_words(&words);
                        *settings = s2; settings.strange_truth = truth;
                    }
                    self.new_world(name, settings, true, true);
                }
            }
            UiAction::DeleteWorld(id) => {
                if self.session.as_ref().is_some_and(|s| s.id == id) { self.end_session(true); self.mode = Mode::Home; }
                if self.settings.last_world == id { self.settings.last_world.clear(); }
                self.thumbs_have.retain(|t| *t != id);
                self.shelf.trash(id);
            }
            UiAction::RenameWorld(id, name) => {
                let name = text::clean(&name, limits::NAME_LEN);
                if name.is_empty() { return; }
                if let Some(s) = &mut self.session && s.id == id { s.name = name.clone(); }
                self.shelf.rename(id, name);
            }
            UiAction::ForkWorld(id) => {
                let id = if id.is_empty() { self.world_id().unwrap_or("").to_string() } else { id };
                let name = format!("{} (fork)", self.shelf.world(&id).map(|w| w.name.as_str()).or(self.session.as_ref().map(|s| s.name.as_str())).unwrap_or("World"));
                match &self.session { Some(s) if s.id == id && s.started => s.sim.ctl(SimCtl::Fork { name }), _ => self.shelf.fork(id, name) }
            }
            UiAction::ExportWorld(id) => {
                let id = if id.is_empty() { self.world_id().unwrap_or("").to_string() } else { id };
                let name = self.shelf.world(&id).map(|w| w.name.clone()).or(self.session.as_ref().filter(|s| s.id == id).map(|s| s.name.clone())).unwrap_or_else(|| "World".into());
                let Some(to) = self.ask_save("Export this world", &shelf::safe_file_name(&name, "World"), "world") else { return };
                match &self.session { Some(s) if s.id == id && s.started => s.sim.ctl(SimCtl::Export { to }), _ => self.shelf.export(id, to) }
            }
            UiAction::ImportFile => {
                if self.opts.automation { return; }
                self.modal_pause();
                if let Some(p) = platform::open_panel("Choose a world or creation to import", &["world", "wscreation"]) { self.open_file(p); }
            }
            UiAction::RevealWorlds => if !self.opts.automation { platform::reveal(&ws_save::home().join("worlds")) },
            UiAction::Settings(s) => { self.settings = *s; self.settings_changed(); }
            UiAction::SetAiKey(k) => {
                // The key belongs to whichever provider is chosen: an OpenAI-compatible server keeps its own.
                let server = self.settings.ai_provider == AiProvider::Server;
                if let Some(ai) = &self.ai { match if server { ai.set_server_key(k.trim()) } else { ai.set_key(k.trim()) } { Ok(()) => self.ui.notify(ws_ui::os_str!("Key saved in your Keychain", "Key saved in Credential Manager"), true), Err(e) => self.ui.notify(&e, false) } }
                self.push_ai_info();
            }
            UiAction::ClearAiKey => { if let Some(ai) = &self.ai { if self.settings.ai_provider == AiProvider::Server { ai.clear_server_key() } else { ai.clear_key() } } self.push_ai_info(); }
            UiAction::TestAi => { if let Some(ai) = &self.ai { self.ai_test_on = self.settings.ai_provider; ai.test_provider(); } self.ai_info_at = 0.0; self.push_ai_info(); }
            UiAction::SaveCreation(t) => match self.registry().and_then(|r| shelf::creation_in(r, t)) { Some(c) => self.shelf.save_creation(c), None => self.ui.notify("That cannot be saved.", false) },
            UiAction::DeleteCreation(t) => self.shelf.delete_creation(t),
            UiAction::ExportCreation(t) => {
                let Some(c) = self.shelf.creation(t).cloned().or_else(|| self.registry().and_then(|r| shelf::creation_in(r, t))) else { return };
                if let Some(to) = self.ask_save("Export this creation", &shelf::safe_file_name(c.name(), "Creation"), "wscreation") { self.shelf.export_creation(c, to); }
            }
            UiAction::BringCreation(t) => {
                let Some(c) = self.shelf.creation(t).cloned() else { return };
                let name = c.name().to_string();
                match &mut self.session {
                    Some(s) if s.started && self.mode == Mode::Playing => { s.sim.send(Command::Import(Box::new(c))); s.sim.send(Command::CreativeGive { thing: t, count: 1 }); self.ui.notify(&format!("{name} is in this world now"), true); }
                    _ => { if self.pending_bring.len() < 16 { self.pending_bring.push((String::new(), c)); } self.ui.notify(&format!("{name} will arrive when you next play"), true); }
                }
            }
            UiAction::BringCreationTo { thing, world } => {
                let Some(c) = self.shelf.creation(thing).cloned() else { return };
                let name = c.name().to_string();
                let into = self.shelf.world(&world).map(|w| w.name.clone()).unwrap_or_else(|| "that world".into());
                if self.pending_bring.len() < 16 { self.pending_bring.push((world, c)); self.ui.notify(&format!("{name} will be waiting in {into}"), true); }
            }
            UiAction::SavePreset(name, settings) => { let name = text::clean(&name, limits::NAME_LEN); if !name.is_empty() { self.shelf.save_preset(name, *settings); } }
            UiAction::Command(c) => {
                if let Command::SetLook(p) = &c { self.settings.profile = (**p).clone(); }
                self.command(c);
            }
            UiAction::Resume => { self.ui.enter_game(); }
            UiAction::SaveAndQuit => self.to_home(),
            UiAction::QuitApp => self.quit = true,
            UiAction::Sound(k) => self.sound.ui(&mut self.audio, k),
            UiAction::Rebind(a) => { self.listening = Some(a); self.ui.set_bindings(&self.bindings, Some(a)); }
            UiAction::Screenshot => self.want_screenshot = true,
        }
    }

    /// A system dialog blocks this thread: stop the world first so nothing happens unseen.
    fn modal_pause(&mut self) {
        self.release_controls();
        if let Some(s) = &mut self.session && s.started && !s.told_paused { s.sim.ctl(SimCtl::Pause(true)); s.told_paused = true; }
    }
    fn ask_save(&mut self, title: &str, name: &str, ext: &str) -> Option<PathBuf> {
        if let Some(p) = self.export_override.take() { return Some(p); }
        if self.opts.automation { return None; }
        self.modal_pause();
        platform::save_panel(title, name, ext)
    }

    /// Settings were edited (menus, key capture, F11): push the differences to every subsystem.
    fn settings_changed(&mut self) {
        let (new, old) = (&self.settings, &self.applied);
        if new.keys != old.keys { self.bindings = Bindings::from_settings(new); self.ui.set_bindings(&self.bindings, self.listening); }
        self.renderer.settings(new);
        self.audio.settings(new);
        if new.view_chunks != old.view_chunks { self.meshes.radius_m = new.view_chunks.clamp(4, 16) as f32 * VIEW_CHUNK as f32 + 16.0; }
        if new.profile != old.profile && let Some(s) = &mut self.session && s.started { s.sim.send(Command::SetLook(Box::new(new.profile.clone()))); }
        if new.ai_provider != old.ai_provider || new.ai_model != old.ai_model || new.ai_target != old.ai_target { if let Some(ai) = &self.ai { ai.set_provider_target(new.ai_provider, &new.ai_model, &new.ai_target); } self.ai_info_at = 0.0; }
        self.applied = self.settings.clone();
        self.save_settings_at = Some(now_s());
    }

    // ------------------------------------------------------------------ pictures
    fn thumbs(&mut self, now: f64) {
        if self.mode == Mode::Playing && now >= self.next_thumb_at && !self.thumb_pending { self.renderer.request_thumb(); self.thumb_pending = true; self.next_thumb_at = now + THUMB_EVERY_S; }
        if !self.thumb_pending { return; }
        let Some(t) = self.renderer.poll_thumb() else { return };
        self.thumb_pending = false;
        let Some(t) = fit_thumb(&t, Renderer::THUMB_SIZE) else { return };
        if let Some(s) = &self.session && s.started {
            if !s.id.is_empty() { self.renderer.image(thumb_id(&s.id), THUMB_W as u32, THUMB_H as u32, &t); if !self.thumbs_have.contains(&s.id) { self.thumbs_have.push(s.id.clone()); } }
            s.sim.ctl(SimCtl::Save { thumb: Some(t.clone()) });
        }
        self.last_thumb = Some(t);
    }

    fn screenshot(&mut self) {
        let (w, h) = self.size_px;
        let rgba = self.renderer.capture(w, h);
        if rgba.len() != (w * h * 4) as usize { self.ui.notify("The screenshot could not be taken.", false); return; }
        let dir = self.screenshot_dir.clone().unwrap_or_else(|| ws_save::home().join("screenshots"));
        let path = dir.join(format!("worldshaper-{}-{}.png", platform::unix_secs(), self.frames));
        let note = path.clone();
        platform::spawn("ws-io", platform::Qos::Utility, move || { let _ = std::fs::create_dir_all(&dir); if let Err(e) = write_png(&path, w, h, &rgba) { log::warn!("screenshot failed: {e}"); } });
        self.ui.notify(&format!("Screenshot saved: {}", shelf::file_name(&note)), true);
    }
    /// Blocking capture of the last frame (bots).
    pub fn capture_png(&mut self, path: &std::path::Path) -> Result<(), String> {
        let (w, h) = self.size_px;
        let rgba = self.renderer.capture(w, h);
        if rgba.len() != (w * h * 4) as usize { return Err(format!("capture returned {} bytes for {w}x{h}", rgba.len())); }
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        write_png(path, w, h, &rgba)
    }

    fn write_debug(&mut self) {
        let d = &mut self.debug; d.clear();
        let (p95, p99) = (self.frame_ms.percentile(0.95), self.frame_ms.percentile(0.99));
        let _ = writeln!(d, "frame {:.1} ms  p95 {:.1}  p99 {:.1}  cpu {:.1}  gpu {:.1}", self.frame_ms.last(), p95, p99, self.last_stats.cpu_ms, self.last_stats.gpu_ms);
        let _ = writeln!(d, "draws {}  quads {}  sections {}  entities {}  gpu {:.0} MB", self.last_stats.draws, self.last_stats.quads, self.last_stats.sections, self.last_stats.ents, self.last_stats.gpu_mb);
        if let Some(s) = &self.session {
            let sh = &s.sim.shared; let o = std::sync::atomic::Ordering::Relaxed;
            let snap = s.snap.get();
            let _ = writeln!(d, "tick {}  ready {}  stall {} ms  slips {}  columns {} (+{} coming)", snap.tick, sh.ready.load(o), sh.stall_ns.load(o) / 1_000_000, sh.slips.load(o), sh.cols_loaded.load(o), sh.cols_in_flight.load(o));
            let _ = writeln!(d, "pos {:.1} {:.1} {:.1}  yaw {:.0}  pitch {:.0}  laws {}", snap.player.pos.x, snap.player.pos.y, snap.player.pos.z, self.look.yaw.to_degrees(), self.look.pitch.to_degrees(), snap.hud.laws.len());
        }
        let _ = writeln!(d, "meshes {}  queued {}  flying {}  far tiles {}  workers busy {} queued {}", self.meshes.meshed, self.meshes.pending(), self.meshes.in_flight(), self.lod.tiles, self.pool.busy(), self.pool.queued_total());
        let _ = writeln!(d, "quality step {}  heat {}  battery {}  memory {:.0} MB  hot allocs {}", self.governor.level(), self.governor.thermal.label(), self.governor.on_battery, self.footprint_mb, self.hot_allocs);
    }

    /// Save, stop the world, stop helpers. Shows nothing; the host keeps the last frame up.
    pub fn shutdown(&mut self) {
        self.release_controls();
        if self.session.as_ref().is_some_and(|s| s.started && !s.dead) && self.mode == Mode::Playing && self.last_thumb.is_none() {
            // One more picture for the world card.
            self.renderer.request_thumb();
            let until = now_s() + 0.4;
            while now_s() < until {
                if let Some(t) = self.renderer.poll_thumb() { self.last_thumb = fit_thumb(&t, Renderer::THUMB_SIZE); break; }
                let hide = self.hide_ui; self.hide_ui = true; self.frame(); self.hide_ui = hide;
            }
        }
        self.end_session(true);
        if !self.opts.automation { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { ws_save::save_settings(&self.settings); ws_save::flush_settings(); })); }
        // Dropping the AI stops any helper process it started (local model server, signed-in agent).
        self.ai = None;
    }
}

/// The renderer's thumbnail, resampled (area average) to the size world files store.
pub fn fit_thumb(src: &[u8], (sw, sh): (u32, u32)) -> Option<Thumb> {
    let (sw, sh) = (sw as usize, sh as usize);
    if sw == 0 || sh == 0 || src.len() != sw * sh * 4 { return None; }
    if (sw, sh) == (THUMB_W, THUMB_H) { return Some(src.to_vec()); }
    let mut out = vec![0u8; THUMB_W * THUMB_H * 4];
    for y in 0..THUMB_H {
        let (y0, y1) = (y * sh / THUMB_H, ((y + 1) * sh).div_ceil(THUMB_H).clamp(y * sh / THUMB_H + 1, sh));
        for x in 0..THUMB_W {
            let (x0, x1) = (x * sw / THUMB_W, ((x + 1) * sw).div_ceil(THUMB_W).clamp(x * sw / THUMB_W + 1, sw));
            let mut acc = [0u32; 4];
            for sy in y0..y1 { for sx in x0..x1 { let i = (sy * sw + sx) * 4; for c in 0..4 { acc[c] += src[i + c] as u32; } } }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let o = (y * THUMB_W + x) * 4;
            for c in 0..4 { out[o + c] = ((acc[c] + n / 2) / n) as u8; }
        }
    }
    Some(out)
}

pub fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba); enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_are_resampled_to_the_stored_size() {
        let (w, h) = (480u32, 270u32);
        let mut src = vec![0u8; (w * h * 4) as usize];
        for (i, px) in src.chunks_exact_mut(4).enumerate() { let x = i as u32 % w; px.copy_from_slice(&[if x < w / 2 { 255 } else { 0 }, 128, 7, 255]); }
        let t = fit_thumb(&src, (w, h)).unwrap();
        assert_eq!(t.len(), THUMB_W * THUMB_H * 4);
        assert_eq!(&t[0..4], &[255, 128, 7, 255]);
        let right = (THUMB_W - 1) * 4;
        assert_eq!(&t[right..right + 4], &[0, 128, 7, 255]);
        assert!(fit_thumb(&src[..100], (w, h)).is_none());
        assert_eq!(thumb_id("a") & 1, 1);
    }
}
