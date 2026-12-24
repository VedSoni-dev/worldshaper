//! The window: winit 0.30 event loop, fullscreen, mouse capture, raw mouse motion, key events,
//! files opened from Finder, and frame pacing (FPS cap, background throttle).
use crate::game::{Game, GameOpts, InputEvent};
use crate::governor::Attention;
use crate::input::MOUSE;
use crate::platform;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;
use winit::window::{CursorGrabMode, CursorIcon, Fullscreen, Window, WindowId};

pub enum UserEvent { OpenFile(PathBuf) }

struct App {
    opts: GameOpts, game: Option<Game>, window: Option<Arc<Window>>, files: Vec<PathBuf>,
    next_frame: Instant, interval: f32, captured: bool, fullscreen: bool, text_cursor: bool, focused: bool, occluded: bool, done: bool,
    error: Option<String>,
}

pub fn run(opts: GameOpts, files: Vec<PathBuf>) -> Result<(), String> {
    let el = EventLoop::<UserEvent>::with_user_event().build().map_err(|e| e.to_string())?;
    let proxy = el.create_proxy();
    if !platform::install_open_handler(move |p| { let _ = proxy.send_event(UserEvent::OpenFile(p)); }) { log::warn!("files opened from Finder will not reach the game (open hook not installed)"); }
    let mut app = App { opts, game: None, window: None, files, next_frame: Instant::now(), interval: 0.0, captured: false, fullscreen: false, text_cursor: false, focused: true, occluded: false, done: false, error: None };
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.error { Some(e) => Err(e), None => Ok(()) }
}

impl App {
    fn attention(&self) -> Attention { if self.occluded { Attention::Hidden } else if self.focused { Attention::Focused } else { Attention::Visible } }

    fn frame(&mut self) {
        let (Some(game), Some(window)) = (&mut self.game, &self.window) else { return };
        let r = game.frame();
        self.interval = r.interval;
        if r.capture_mouse != self.captured {
            self.captured = r.capture_mouse;
            if self.captured {
                if window.set_cursor_grab(CursorGrabMode::Locked).is_err() { let _ = window.set_cursor_grab(CursorGrabMode::Confined); }
                window.set_cursor_visible(false);
            } else {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
            }
        }
        if r.fullscreen != self.fullscreen {
            self.fullscreen = r.fullscreen;
            window.set_fullscreen(self.fullscreen.then(|| Fullscreen::Borderless(None)));
        }
        if r.text_cursor != self.text_cursor { self.text_cursor = r.text_cursor; window.set_cursor(if r.text_cursor { CursorIcon::Text } else { CursorIcon::Default }); }
    }

    fn finish(&mut self, el: &ActiveEventLoop) {
        if self.done { return; }
        self.done = true;
        if let Some(g) = &mut self.game { g.shutdown(); }
        el.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() { return; }
        let attrs = Window::default_attributes().with_title("Worldshaper").with_inner_size(LogicalSize::new(1280.0, 800.0)).with_min_inner_size(LogicalSize::new(1024.0, 640.0));
        // Windows: the title bar and taskbar show the icon that scripts/windows-build.sh puts in the .exe (resource 1).
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            let icon = winit::window::Icon::from_resource(1, None).ok();
            attrs.with_window_icon(icon.clone()).with_taskbar_icon(icon)
        };
        let window = match el.create_window(attrs) { Ok(w) => Arc::new(w), Err(e) => { self.error = Some(format!("Could not open a window: {e}")); el.exit(); return; } };
        let size = window.inner_size();
        match Game::new(Some(window.clone()), size.width, size.height, window.scale_factor() as f32, self.opts.clone()) {
            Ok(mut g) => {
                if let Some(hz) = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()) { g.display_hz = (hz as f32 / 1000.0).round().max(30.0) as u32; }
                for f in self.files.drain(..) { g.open_file(f); }
                if g.settings.fullscreen { self.fullscreen = true; window.set_fullscreen(Some(Fullscreen::Borderless(None))); }
                self.game = Some(g);
            }
            Err(e) => { self.error = Some(format!("Could not start the renderer: {e}")); el.exit(); return; }
        }
        self.window = Some(window);
        platform::activate_app();
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEvent) {
        let UserEvent::OpenFile(p) = ev;
        match &mut self.game { Some(g) => g.open_file(p), None => if self.files.len() < 8 { self.files.push(p) } }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        if let WindowEvent::RedrawRequested = ev { self.frame(); return; }
        let (Some(game), Some(window)) = (&mut self.game, &self.window) else { return };
        match ev {
            WindowEvent::CloseRequested => game.request_quit(),
            WindowEvent::Resized(s) => game.resize(s.width, s.height, window.scale_factor() as f32),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => { let s = window.inner_size(); game.resize(s.width, s.height, scale_factor as f32); }
            WindowEvent::Focused(f) => { self.focused = f; let a = self.attention(); self.game.as_mut().unwrap().set_attention(a); }
            WindowEvent::Occluded(o) => { self.occluded = o; let a = self.attention(); self.game.as_mut().unwrap().set_attention(a); }
            WindowEvent::ModifiersChanged(m) => { let s = m.state(); game.input(InputEvent::Mods { shift: s.shift_key(), cmd: s.super_key(), ctrl: s.control_key() }); }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(_) = event.physical_key && let Some(code) = event.physical_key.to_scancode() { game.input(InputEvent::Key { code: code as u16, down, repeat: event.repeat }); }
                if down && let Some(t) = &event.text { game.input(InputEvent::Text(t.to_string())); }
            }
            WindowEvent::CursorMoved { position, .. } => { let s = window.scale_factor(); game.input(InputEvent::Cursor { x: (position.x / s) as f32, y: (position.y / s) as f32 }); }
            WindowEvent::MouseInput { state, button, .. } => {
                let n = match button { MouseButton::Left => 0, MouseButton::Right => 1, MouseButton::Middle => 2, MouseButton::Back => 3, MouseButton::Forward => 4, MouseButton::Other(_) => return };
                game.input(InputEvent::Key { code: MOUSE + n, down: state == ElementState::Pressed, repeat: false });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta { MouseScrollDelta::LineDelta(x, y) => (x, y), MouseScrollDelta::PixelDelta(p) => { let s = window.scale_factor(); ((p.x / s / 40.0) as f32, (p.y / s / 40.0) as f32) } };
                game.input(InputEvent::Scroll { dx, dy });
            }
            WindowEvent::DroppedFile(p) => game.open_file(p),
            _ => {}
        }
        if self.game.as_ref().is_some_and(|g| g.quit_requested()) { self.finish(el); }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, ev: DeviceEvent) {
        // Raw motion, applied to the camera before the next frame is drawn.
        if let (DeviceEvent::MouseMotion { delta }, Some(g)) = (ev, &mut self.game) { g.input(InputEvent::Motion { dx: delta.0 as f32, dy: delta.1 as f32 }); }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.done { return; }
        let Some(window) = self.window.clone() else { return };
        if self.game.as_ref().is_some_and(|g| g.quit_requested()) { self.finish(el); return; }
        let now = Instant::now();
        if self.occluded {
            // Hidden: nothing is drawn, the world is paused; keep the queues moving a few times a second.
            if now >= self.next_frame { self.frame(); self.next_frame = now + Duration::from_millis(200); }
            el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
            return;
        }
        if self.interval <= 0.0 {
            // The display paces us (v-sync).
            el.set_control_flow(ControlFlow::Poll);
            window.request_redraw();
            return;
        }
        if now + Duration::from_micros(500) >= self.next_frame {
            window.request_redraw();
            let step = Duration::from_secs_f32(self.interval);
            self.next_frame += step;
            if self.next_frame < now { self.next_frame = now + step; }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        if !self.done { self.done = true; if let Some(g) = &mut self.game { g.shutdown(); } }
    }
}
