//! Running the real game without a window: bots, benchmarks and soak tests drive `Game` through the same
//! input events and frame loop as the windowed host, rendering to an offscreen target.
use crate::game::{FrameReport, Game, GameOpts, InputEvent, Mode};
use crate::input;
use crate::platform::now_s;
use std::time::Duration;
use ws_types::Action;

pub struct Offscreen { pub game: Game, /** frames per second to pace at; 0 = as fast as possible */ pub fps: u32, next: f64 }

impl Offscreen {
    pub fn new(w: u32, h: u32, opts: GameOpts) -> Result<Offscreen, String> {
        let mut game = Game::new(None, w, h, 1.0, opts)?;
        game.display_hz = 60;
        Ok(Offscreen { game, fps: 60, next: now_s() })
    }
    pub fn frame(&mut self) -> FrameReport {
        if self.fps > 0 {
            let now = now_s();
            if now < self.next { std::thread::sleep(Duration::from_secs_f64(self.next - now)); }
            self.next = self.next.max(now_s() - 0.1) + 1.0 / self.fps as f64;
        }
        self.game.frame()
    }
    pub fn run(&mut self, secs: f64, mut each: impl FnMut(&mut Game, &FrameReport)) {
        let until = now_s() + secs;
        while now_s() < until && !self.game.quit_requested() { let r = self.frame(); each(&mut self.game, &r); }
    }
    pub fn frames(&mut self, n: u32) { for _ in 0..n { self.frame(); } }
    /// Until the world is on screen and playable.
    pub fn wait_playing(&mut self, timeout: f64) -> bool {
        let until = now_s() + timeout;
        while now_s() < until { self.frame(); if self.game.mode == Mode::Playing { return true; } }
        false
    }
    /// Until nothing is left to generate, mesh or upload.
    pub fn wait_idle(&mut self, timeout: f64) -> bool {
        let until = now_s() + timeout;
        let mut calm = 0;
        while now_s() < until {
            self.frame();
            let g = &self.game;
            let quiet = g.meshes.pending() == 0 && g.meshes.in_flight() == 0 && g.renderer.pending_uploads() == 0 && g.pool.idle() && g.sim_shared().is_none_or(|s| s.cols_in_flight.load(std::sync::atomic::Ordering::Relaxed) == 0);
            calm = if quiet { calm + 1 } else { 0 };
            if calm >= 20 { return true; }
        }
        false
    }
    pub fn wait_ticks(&mut self, n: u64, timeout: f64) -> bool {
        let start = self.game.snapshot().tick;
        let until = now_s() + timeout;
        while now_s() < until { self.frame(); if self.game.snapshot().tick >= start + n { return true; } }
        false
    }
    pub fn key(&mut self, code: u16, down: bool) { self.game.input(InputEvent::Key { code, down, repeat: false }); }
    pub fn action(&mut self, a: Action, down: bool) { let code = input::default_key(a); self.key(code, down); }
    pub fn tap(&mut self, code: u16, secs: f64) { self.key(code, true); self.run(secs.max(0.02), |_, _| {}); self.key(code, false); self.frame(); }
}
