//! The window path for real: a window, a surface, vsync presents. Flies the valley for a number of frames, prints how evenly
//! frames reached the screen, and quits. Run it through the game lock so it never shares the screen with the game:
//! `WS_BIN=target/release/examples/window scripts/game-lock.sh [--frames 600] [--size 1920x1080] [--no-hooks]`
use glam::Vec3;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};
use ws_render::{Camera, FrameInput, Renderer};
use ws_types::*;

#[path = "shared/world.rs"] mod world;

struct App {
    world: Option<world::World>, size: (u32, u32), frames: usize, window: Option<Arc<Window>>, r: Option<Renderer>, snap: Snapshot, sp: Vec3,
    n: usize, start: Instant, last: Instant, gaps: Vec<f32>, cpu: Vec<f32>, gpu_ms: f32, skipped: usize, settled: bool, resized: usize,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() { return; }
        let attrs = Window::default_attributes().with_title("ws-render window check").with_inner_size(PhysicalSize::new(self.size.0, self.size.1));
        let window = match el.create_window(attrs) { Ok(w) => Arc::new(w), Err(e) => { println!("no window: {e}"); el.exit(); return; } };
        let s = window.inner_size();
        println!("window {}x{} px, scale factor {:.2}, monitor {:?}", s.width, s.height, window.scale_factor(), window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map(|r| r as f32 / 1000.0));
        let hooks = !std::env::args().any(|a| a == "--no-hooks");
        let mut r = match Renderer::new(Some(window.clone()), s.width, s.height, &AppSettings::default()) { Ok(r) => r, Err(e) => { println!("no renderer: {e}"); el.exit(); return; } };
        if !hooks { println!("(hooks stay on in a window; --no-hooks is offscreen only)"); }
        if let Some(e) = r.hook_error() { println!("hooks failed, world only: {e}"); }
        let w = self.world.take().expect("world");
        r.registry(w.reg.clone());
        for m in w.meshes { r.mesh(m); }
        for t in w.tiles { r.lod(t); }
        self.sp = Vec3::new(w.spawn.x as f32 + 0.5, w.spawn.y as f32, w.spawn.z as f32 + 0.5);
        self.snap.sky = SkyState { time: 0.2, cloud: 0.4, wind: [0.9, 0.35], ..SkyState::default() };
        self.r = Some(r);
        self.window = Some(window.clone());
        self.start = Instant::now();
        self.last = Instant::now();
        window.request_redraw();
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let (Some(window), Some(r)) = (self.window.as_ref(), self.r.as_mut()) else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => { r.resize(s.width, s.height); self.resized += 1; }
            WindowEvent::RedrawRequested => {
                let t = self.start.elapsed().as_secs_f32();
                if !self.settled {
                    // load everything first, so the measurement is of steady frames
                    r.flush_uploads();
                    if r.pending_uploads() == 0 && t > 1.5 { self.settled = true; self.n = 0; self.last = Instant::now(); }
                }
                let a = t * 0.25;
                let eye = self.sp + Vec3::new(a.cos() * 40.0, 14.0, a.sin() * 40.0 - 40.0);
                let d = (self.sp + Vec3::new(0.0, 4.0, -60.0) - eye).normalize();
                let cam = Camera { pos: eye, yaw: d.x.atan2(-d.z), pitch: d.y.asin(), fov_deg: 75.0, third_person: false };
                let st = r.frame(&FrameInput { snap: &self.snap, alpha: 1.0, cam, time: 100.0 + t, dt: 1.0 / 60.0, ui: None, atlas: &[], hide_hand: true });
                let now = Instant::now();
                if self.settled {
                    if st.draws == 0 { self.skipped += 1; } else { self.gaps.push((now - self.last).as_secs_f32() * 1000.0); self.cpu.push(st.cpu_ms); self.gpu_ms = st.gpu_ms; }
                    self.n += 1;
                }
                self.last = now;
                if self.settled && self.n >= self.frames || t > 120.0 {
                    report(&self.gaps, &self.cpu, self.gpu_ms, self.skipped, self.resized, r);
                    el.exit();
                } else { window.request_redraw(); }
            }
            _ => {}
        }
    }
}

fn report(gaps: &[f32], cpu: &[f32], gpu_ms: f32, skipped: usize, resized: usize, r: &mut Renderer) {
    let pct = |v: &[f32], p: f32| { let mut s = v.to_vec(); s.sort_by(|x, y| x.total_cmp(y)); if s.is_empty() { 0.0 } else { s[((s.len() - 1) as f32 * p) as usize] } };
    println!("{} frames presented, {} skipped (no surface texture), {} resizes", gaps.len(), skipped, resized);
    if gaps.is_empty() { println!("nothing reached the screen: the window was probably occluded or there is no display"); return; }
    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
    let late = gaps.iter().filter(|g| **g > mean * 1.5).count();
    println!("frame to frame: mean {:.2} ms ({:.1} fps), median {:.2}, p95 {:.2}, p99 {:.2}, max {:.2}; {} frames over 1.5x the mean", mean, 1000.0 / mean, pct(gaps, 0.5), pct(gaps, 0.95), pct(gaps, 0.99), pct(gaps, 1.0), late);
    println!("cpu in frame(): median {:.2} ms, p99 {:.2} ms (includes waiting for the drawable); gpu {:.2} ms", pct(cpu, 0.5), pct(cpu, 0.99), gpu_ms);
    let sp = r.cpu_split();
    println!("last frame cpu: {sp:?}");
    let shot = r.capture(480, 270);
    let lit = shot.chunks(4).filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 60).count();
    println!("capture through the window path: {} of {} px lit", lit, 480 * 270);
    if let Some(dir) = std::env::args().skip_while(|a| a != "--out").nth(1) {
        let f = std::io::BufWriter::new(std::fs::File::create(std::path::Path::new(&dir).join("window.png")).expect("png"));
        let mut e = png::Encoder::new(f, 480, 270); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
        e.write_header().expect("header").write_image_data(&shot).expect("data");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut frames = 600usize; let mut size = (1920u32, 1080u32);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--frames" => { i += 1; frames = args[i].parse().expect("frames"); }
            "--size" => { i += 1; let (a, b) = args[i].split_once('x').expect("WxH"); size = (a.parse().expect("w"), b.parse().expect("h")); }
            _ => {}
        }
        i += 1;
    }
    let world = world::build(6);
    let el = EventLoop::new().expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App { world: Some(world), size, frames, window: None, r: None, snap: Snapshot::default(), sp: Vec3::ZERO, n: 0, start: Instant::now(), last: Instant::now(), gaps: Vec::new(), cpu: Vec::new(), gpu_ms: 0.0, skipped: 0, settled: false, resized: 0 };
    el.run_app(&mut app).expect("run");
}
