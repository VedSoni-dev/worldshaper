//! Frame checks for the hero: the real generator, mesher and renderer driven offscreen, exactly as Home drives them.
//!
//!   scripts/cargo-lock.sh test --release -p ws-app --no-run
//!   WS_BIN=<test binary> HERO_OUT=<dir> scripts/game-lock.sh hero::check::stills --ignored --nocapture --test-threads=1
//!
//! `stills` writes one PNG per shot moment in `HERO_SHOTS` ("shot:secs,shot:secs", default: three moments of every shot).
//! `HERO_CAM="x,y,z,lx,ly,lz,fov,time"` writes one free still instead. `HERO_SEED=n` uses a wild world, `HERO_SIZE=WxH`.
//! `timing` plays the whole reel at 30 fps and prints frame times.
use super::*;
use crate::game::write_png;
use crate::colgen::ColumnSource;
use crate::meshing::{LodDirector, PreviewDirector};
use crate::pool::{default_layout, Pool};
use crate::syncworld::SyncWorld;
use ws_render::FrameInput;
use ws_sim::VoxelEvent;
use ws_ui::DrawList;

struct Rig {
    w: SyncWorld, r: Renderer, meshes: MeshDirector, lod: LodDirector, preview: PreviewDirector, source: Arc<ColumnSource>, lod_seen: u64, hero: Hero, pool: Arc<Pool>, registry: Arc<Registry>, generator: Arc<Generator>,
    list: DrawList, time: f32, size: (u32, u32), vox: Vec<VoxelEvent>, rev: Vec<RenderEvent>, snap: Snapshot,
    staged: bool, reduce: bool, mouse: [f32; 2], scrim: bool, last: Option<HeroOut>,
}

fn env_or<T: std::str::FromStr>(k: &str, d: T) -> T { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d) }

impl Rig {
    fn new() -> Rig {
        let size: (u32, u32) = std::env::var("HERO_SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1280, 720));
        let app = AppSettings { view_chunks: env_or("HERO_VIEW", AppSettings::default().view_chunks), ..AppSettings::default() };
        let (hot, cold) = default_layout();
        let pool = Arc::new(Pool::new(hot, cold));
        let mut ws = WorldSettings::default();
        if let Ok(seed) = std::env::var("HERO_SEED") { ws.seed = seed.parse().unwrap_or(7); ws.classic_valley = false; }
        let staged = ws.classic_valley;
        let w = SyncWorld::new(ws, &PlayerProfile::default(), pool.clone());
        let r = Renderer::new(None, size.0, size.1, &app).expect("offscreen renderer");
        let mut meshes = MeshDirector::new();
        meshes.radius_m = app.view_chunks.clamp(4, 16) as f32 * VIEW_CHUNK as f32 + 16.0;
        let (registry, generator) = (w.registry.clone(), w.generator.clone());
        let snap = w.snap.clone();
        let source = Arc::new(ColumnSource { generator: generator.clone(), store: None, overlay: Default::default() });
        let mut rig = Rig { w, r, meshes, lod: LodDirector::new(), preview: PreviewDirector::new(), source, lod_seen: 0, hero: Hero::new(), pool, registry, generator, list: DrawList { items: Vec::new(), scale: size.1 as f32 / 720.0, atlas_dirty: None }, time: 0.0, size,
            vox: Vec::new(), rev: Vec::new(), snap, staged, reduce: false, mouse: [f32::NAN; 2], scrim: true, last: None };
        rig.r.registry(rig.registry.clone());
        rig.pump();
        rig
    }
    /// Everything the world wants to tell the main thread.
    fn pump(&mut self) {
        self.vox.clear(); self.w.world.voxel_events(&mut self.vox);
        let now = now_ns();
        for e in self.vox.drain(..) {
            match e {
                VoxelEvent::Section { pos, blocks, light, version, urgent } => { self.hero.on_section(pos, &blocks, &light, version); self.meshes.on_section(pos, blocks, light, version, urgent, now); }
                VoxelEvent::ColumnGone(c) => self.meshes.on_column_gone(c, &mut self.r),
            }
        }
        self.rev.clear(); self.w.world.render_events(&mut self.rev);
        for e in self.rev.drain(..) {
            match &e { RenderEvent::Registry(r) => { self.registry = r.clone(); self.r.registry(r.clone()); } RenderEvent::People(p) => self.r.people(p.clone()), RenderEvent::Sound { .. } | RenderEvent::Ai(_) | RenderEvent::Toast { .. } => {} _ => self.r.event(&e) }
        }
        self.w.world.snapshot(&mut self.snap);
    }
    fn points(&self) -> [f32; 2] { [self.size.0 as f32 / self.list.scale, self.size.1 as f32 / self.list.scale] }
    /// One Home frame, the way `Game::frame` runs it.
    fn frame(&mut self, dt: f32) -> ws_render::FrameStats {
        for _ in 0..8 { self.pump(); if self.vox.is_empty() { break; } }
        self.time += dt;
        let size = self.points();
        let mouse = if self.mouse[0].is_nan() { [size[0] * 0.5, size[1] * 0.5] } else { self.mouse };
        let out = self.hero.frame(&HeroIn { dt, snap: &self.snap, registry: &self.registry, generator: &self.generator, mouse, size, reduce_motion: self.reduce, staged: self.staged, covered: false, greeting: false, brisk: false, left: 0.35 }, &mut self.meshes, &mut self.r);
        self.last = Some(out);
        let t = now_ns();
        self.meshes.drain(&mut self.r, t);
        self.meshes.schedule(out.focus, &mut self.r, &self.pool, &self.registry, t);
        self.lod.step(out.focus, &mut self.r, &self.pool, &self.generator, true);
        // Terrain away from the player, as `Game` does it for the backdrop.
        let (hero, meshes) = (&mut self.hero, &mut self.meshes);
        self.preview.take(4, |col| for y in 0..COLUMN_SECTIONS { let p = col.pos.section(y); let (b, l) = (col.sections[y as usize].clone(), col.light[y as usize].clone()); hero.on_section(p, &b, &l, 0); meshes.on_section(p, b, l, 0, false, t); });
        self.preview.request(out.focus, &self.meshes, &self.pool, &self.source, &self.registry);
        self.list.items.clear();
        self.list.items.extend_from_slice(self.hero.draws());
        if self.scrim {
            // The Home scrim as ws-ui draws it (`Ui::scrim_left(520)`), so stills show the real composition.
            let (w, n) = (520.0f32, 26);
            for k in 0..n { let (x0, x1) = ((k as f32 * w / n as f32).round(), ((k + 1) as f32 * w / n as f32).round()); let f = (k as f32 + 0.5) / n as f32; let a = ((0.45 * (1.0 - f).powf(1.6)) * 255.0) as u8;
                self.list.items.push(Draw::Box { r: Rect::new(x0, 0.0, x1 - x0, size[1]), radius: 0.0, fill: [0, 0, 0, a], fill2: [0, 0, 0, a], border: [0; 4], border_w: 0.0, clip: Rect::EVERYTHING }); }
        }
        let f = FrameInput { snap: self.hero.snapshot(), alpha: 1.0, cam: out.cam, time: self.time, dt, ui: Some(&self.list), atlas: &[], hide_hand: true };
        self.r.frame(&f)
    }
    fn idle(&mut self) -> bool { let lod_still = self.lod.tiles == self.lod_seen; self.lod_seen = self.lod.tiles; lod_still && self.meshes.pending() == 0 && self.meshes.in_flight() == 0 && self.pool.idle() && self.r.pending_uploads() == 0 }
    /// Frames without time passing until nothing is left to mesh or upload.
    fn settle(&mut self, max: u32) -> u32 {
        let mut calm = 0;
        for n in 0..max {
            self.frame(0.0);
            calm = if self.idle() { calm + 1 } else { 0 };
            if calm >= 6 { return n; }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        max
    }
    fn png(&mut self, path: &std::path::Path) {
        let (w, h) = self.size;
        let rgba = self.r.capture(w, h);
        assert_eq!(rgba.len(), (w * h * 4) as usize, "capture size");
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        write_png(path, w, h, &rgba).expect("png");
    }
    /// Play `secs` of real hero time at 30 fps.
    fn play(&mut self, secs: f32) { let n = (secs * 30.0).round() as u32; for _ in 0..n { self.frame(1.0 / 30.0); } }
}

fn out_dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("HERO_OUT").unwrap_or_else(|_| "target/tmp/hero".into())) }

#[test]
#[ignore = "renders frames on the GPU: run through scripts/game-lock.sh"]
fn stills() {
    let mut rig = Rig::new();
    rig.scrim = env_or("HERO_SCRIM", 1) != 0;
    rig.reduce = env_or("HERO_REDUCE", 0) != 0;
    let dir = out_dir();
    // Let the launch run until the scene is up, as a player would see it.
    let t0 = std::time::Instant::now();
    let mut frames = 0;
    while !rig.hero.running() && frames < 3000 { rig.frame(1.0 / 30.0); frames += 1; std::thread::sleep(std::time::Duration::from_millis(2)); }
    eprintln!("hero: scene ready after {frames} frames, {:.2} s wall", t0.elapsed().as_secs_f32());
    rig.settle(1500);
    if let Ok(t) = std::env::var("HERO_TUNE") { rig.hero.tune(&t); }
    if let Ok(cam) = std::env::var("HERO_CAM") {
        let v: Vec<f32> = cam.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        assert!(v.len() >= 8, "HERO_CAM=x,y,z,lx,ly,lz,fov,time");
        rig.hero.seek(1, 3.0);
        rig.settle(1500);
        let (eye, look) = (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
        let (yaw, pitch) = aim(eye, look);
        let cam = Camera { pos: eye, yaw, pitch, fov_deg: v[6], third_person: false };
        let mut snap = rig.hero.snapshot().clone();
        snap.sky.time = v[7]; snap.sky.fog = 1.0;
        for pass in 0..400 {
            let t = now_ns();
            rig.meshes.drain(&mut rig.r, t); rig.meshes.schedule(eye, &mut rig.r, &rig.pool, &rig.registry, t); rig.lod.step(eye, &mut rig.r, &rig.pool, &rig.generator, true);
            rig.list.items.clear();
            rig.r.frame(&FrameInput { snap: &snap, alpha: 1.0, cam, time: rig.time, dt: 0.0, ui: Some(&rig.list), atlas: &[], hide_hand: true });
            if pass > 20 && rig.idle() { break; }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let p = dir.join(format!("{}.png", std::env::var("HERO_NAME").unwrap_or_else(|_| "cam".into())));
        rig.png(&p);
        eprintln!("hero: wrote {}", p.display());
        return;
    }
    let n = rig.hero.shots();
    let want: Vec<(usize, f32)> = match std::env::var("HERO_SHOTS") {
        Ok(s) => s.split(',').filter_map(|p| { let (a, b) = p.split_once(':')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) }).collect(),
        Err(_) => (0..n).flat_map(|i| [(i, 2.5), (i, 6.5), (i, 10.5)]).collect(),
    };
    let lead: f32 = env_or("HERO_LEAD", 2.0);
    for (shot, at) in want {
        if shot >= n { continue; }
        // Arrive a little early and play up to the moment, so cues, particles and actors are in their stride.
        let from = (at - lead).max(0.0);
        rig.hero.seek(shot, from);
        if shot == 0 { rig.hero.seek(0, 0.0); rig.settle(1500); rig.play(at); } else { rig.settle(1500); rig.play(at - from); }
        rig.settle(600);
        let (name, t) = rig.hero.shot();
        let p = dir.join(format!("{shot}_{name}_{:04.1}.png", t));
        rig.png(&p);
        let c = rig.last.map(|o| o.cam).unwrap();
        eprintln!("hero: wrote {}  cam ({:.1}, {:.1}, {:.1}) yaw {:.0} pitch {:.0} fov {:.0}  ents {}", p.display(), c.pos.x, c.pos.y, c.pos.z, c.yaw.to_degrees(), c.pitch.to_degrees(), c.fov_deg, rig.hero.snapshot().ents.len());
    }
}

/// Frames across one cut (`HERO_CUT=shot`, default 1): the mist closing in, the cover, the next shot clearing.
#[test]
#[ignore = "renders frames on the GPU: run through scripts/game-lock.sh"]
fn cut() {
    let mut rig = Rig::new();
    rig.scrim = env_or("HERO_SCRIM", 1) != 0;
    let dir = out_dir();
    let mut frames = 0;
    while !rig.hero.running() && frames < 3000 { rig.frame(1.0 / 30.0); frames += 1; std::thread::sleep(std::time::Duration::from_millis(2)); }
    rig.settle(1500);
    if let Ok(t) = std::env::var("HERO_TUNE") { rig.hero.tune(&t); }
    let shot: usize = env_or("HERO_CUT", 1);
    let secs = rig.hero.secs(shot);
    rig.hero.seek(shot, secs - 4.0);
    rig.settle(1500);
    rig.play(4.0 - MIST_OUT - 0.1);
    let mut n = 0;
    let mut cut_ms = 0.0f32;
    // 3.6 s around the cut, a still every 0.3 s; meshing gets real time, as in the app.
    for k in 0..108 {
        let t = std::time::Instant::now();
        rig.frame(1.0 / 30.0);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        if rig.last.is_some_and(|o| o.cut) { cut_ms = ms; }
        if ms < 33.3 { std::thread::sleep(std::time::Duration::from_secs_f32((33.3 - ms) / 1000.0)); }
        if k % 9 == 4 { let (name, t) = rig.hero.shot(); rig.png(&dir.join(format!("cut_{n:02}_{name}_{t:04.1}.png"))); n += 1; }
    }
    eprintln!("hero cut: {n} stills in {}, the frame of the cut took {cut_ms:.1} ms", dir.display());
}

#[test]
#[ignore = "renders frames on the GPU: run through scripts/game-lock.sh"]
fn timing() {
    let mut rig = Rig::new();
    let t0 = std::time::Instant::now();
    let mut frames = 0;
    while !rig.hero.running() && frames < 3000 { rig.frame(1.0 / 30.0); frames += 1; std::thread::sleep(std::time::Duration::from_millis(2)); }
    eprintln!("hero timing: scene ready after {:.2} s ({frames} frames); world built in {:.2} s", t0.elapsed().as_secs_f32(), rig.w.gen_ms / 1000.0);
    let total: f32 = env_or("HERO_SECS", 130.0);
    let (mut cpu, mut gpu, mut whole, mut cuts, mut worst_cut) = (Vec::new(), Vec::new(), Vec::new(), 0, 0.0f32);
    let mut name = "";
    for _ in 0..(total * 30.0) as u32 {
        let t = std::time::Instant::now();
        let st = rig.frame(1.0 / 30.0);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        whole.push(ms); cpu.push(st.cpu_ms); gpu.push(st.gpu_ms);
        if rig.last.is_some_and(|o| o.cut) { cuts += 1; worst_cut = worst_cut.max(ms); }
        let (n, _) = rig.hero.shot();
        if n != name { name = n; eprintln!("  shot {n:10} at {:.1} s, entities {}", rig.time, rig.hero.snapshot().ents.len()); }
        // Pace like a 30 fps cap, so workers get the same breathing room as in the app.
        if ms < 33.3 { std::thread::sleep(std::time::Duration::from_secs_f32((33.3 - ms) / 1000.0)); }
    }
    let stat = |v: &mut Vec<f32>| { v.sort_by(|a, b| a.total_cmp(b)); (v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() * 99 / 100], *v.last().unwrap()) };
    let (w, c, g) = (stat(&mut whole), stat(&mut cpu), stat(&mut gpu));
    eprintln!("hero timing over {total} s: frame ms median {:.2} p95 {:.2} p99 {:.2} max {:.2}; renderer cpu median {:.2} p95 {:.2}; gpu median {:.2} p95 {:.2}; cuts {cuts}, slowest cut frame {:.2} ms", w.0, w.1, w.2, w.3, c.0, c.1, g.0, g.1, worst_cut);
    assert!(w.1 < 33.3, "the hero must hold 30 fps: p95 {:.2} ms", w.1);
}

/// Every authored and generated shot is long enough for its cuts, keeps its subject right of centre and stays inside
/// the world it was made for.
#[test]
fn shot_lists_are_sound() {
    let (hot, cold) = default_layout();
    let pool = Arc::new(Pool::new(hot.min(2), cold.min(2)));
    let w = SyncWorld::new(WorldSettings::default(), &PlayerProfile::default(), pool);
    let stage = shots::classic(&w.generator);
    assert!(stage.shots.len() >= 8 && stage.title.is_some());
    for s in &stage.shots {
        assert!(s.secs >= MIST_OUT + MIST_IN + 4.0, "{} is too short to breathe between its cuts", s.name);
        assert!(s.cues.windows(2).all(|c| c[0].t <= c[1].t) && s.cues.iter().all(|c| c.t < s.secs), "{} cues", s.name);
        assert!((0.0..0.45).contains(&s.frame_x), "{} keeps its subject right of centre", s.name);
        for k in 0..=20 { let e = s.eye.at(k as f32 / 20.0); assert!(e.y > 60.0 && e.y < 250.0 && e.x.abs() < 230.0 && e.z.abs() < 230.0, "{} leaves the loaded valley: {e:?}", s.name); }
    }
    let wild = Generator::new(&WorldSettings { seed: 99, classic_valley: false, ..WorldSettings::default() }, w.registry.clone());
    let g = shots::generic(&wild, Vec3::new(40.0, 0.0, -300.0));
    assert!(g.shots.len() >= 6);
    for s in &g.shots { for k in 0..=20 { let e = s.eye.at(k as f32 / 20.0); let floor = wild.ground_y(e.x.floor() as i32, e.z.floor() as i32) as f32; assert!(e.y > floor + 1.5, "{} goes into the ground at {e:?} (ground {floor})", s.name); } }
}
