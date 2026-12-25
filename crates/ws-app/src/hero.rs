//! The live cinematic behind the Home menu: a director that walks a list of shots over the real world.
//! It only decides (camera, sky, who is on stage, what forms); terrain, light, creatures and effects are drawn by the
//! ordinary renderer from the ordinary data. Hook-in and tuning: docs/build/hero.md.
#![allow(dead_code)] // a few readers are only used by the frame checks in hero_check.rs
#[path = "hero_cast.rs"] pub mod cast;
#[path = "hero_shots.rs"] pub mod shots;
#[path = "hero_title.rs"] pub mod title;
#[cfg(test)] #[path = "hero_check.rs"] mod check;

use crate::camera::aim;
use crate::meshing::MeshDirector;
use crate::platform::now_ns;
use cast::Cast;
use glam::{Vec2, Vec3};
use rustc_hash::FxHashMap;
use shots::{Ev, Shot, Stage};
use std::sync::Arc;
use title::Build;
use ws_gen::Generator;
use ws_render::{Camera, Renderer};
use ws_types::*;
use ws_ui::{Draw, Rect};
use ws_voxel::{LightSection, Section};

/// Sideways camera travel per metre of distance to the subject, at the edge of the window.
pub const PARALLAX: f32 = 0.016;
/// A cut: fog swells for `MIST_OUT` seconds, the camera jumps behind a sky-coloured cover, the next shot clears in `MIST_IN`.
const MIST_OUT: f32 = 1.5;
const MIST_IN: f32 = 2.0;
const COVER_OUT: f32 = 0.45;
const COVER_IN: f32 = 0.6;
/// Fog density at the height of a cut: nothing further than about 15 m is left.
const MIST_PEAK: f32 = 0.10;
/// The launch cover lifts over this long once the first shot is meshed.
const FADE_IN: f32 = 1.6;
/// Never keep the menu on a blank cover longer than this, whatever the meshing says.
const LOAD_LIMIT: f32 = 9.0;
/// The launch cover: the dawn haze the first shot opens in, high sky over horizon. Never black.
const DAWN: [[u8; 3]; 2] = [[199, 193, 216], [234, 214, 178]];
const SPARK: u32 = 0xF6C56A;
/// The lattice of a letter being made. Eleven of them add up along the line of sight, so each is dim.
const LATTICE: u32 = 0x4A3A1C;

pub struct HeroIn<'a> {
    /// Real seconds since the last Home frame.
    pub dt: f32,
    /// The world behind the menu (paused is fine).
    pub snap: &'a Snapshot,
    pub registry: &'a Arc<Registry>,
    pub generator: &'a Arc<Generator>,
    /// Cursor and window size in points.
    pub mouse: [f32; 2],
    pub size: [f32; 2],
    pub reduce_motion: bool,
    /// The world is the fresh Classic valley nobody has played: the hero brings its own cast.
    pub staged: bool,
    /// A sheet hides most of the scene.
    pub covered: bool,
    /// The first-run card stands in the lower left.
    pub greeting: bool,
    /// The first-launch intro is up: shorter shots, so it shows more of the valley.
    pub brisk: bool,
    /// Share of the width the signpost takes on the left.
    pub left: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct HeroOut {
    pub cam: Camera,
    /// Centre for mesh and distant-terrain scheduling.
    pub focus: Vec3,
    /// The camera jumped this frame (hidden behind the cover).
    pub cut: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase { Idle, Loading, Running }

pub struct Hero {
    phase: Phase, world: usize, stage: Option<Stage>, cast: Cast, builds: [Option<Build>; 2],
    stash: FxHashMap<SectionPos, (Arc<Section>, Arc<LightSection>, u32)>,
    at: usize, t: f32, clock: f32, load_t: f32, fade: f32, entered: u32, came_by_cut: bool,
    cue_at: usize, site_at: usize, emit_acc: Vec<f32>,
    snap: Snapshot, draws: Vec<Draw>,
    cover: f32, cut_cover: f32, cover_rgb: [[u8; 3]; 2], sampled: bool,
    par: Vec2, lift: f32, flash: f32, tint: (Vec3, Vec3, f32, f32), seed: u64, /** `brisk`, latched when the shot began */ brisk: bool,
    cam: Camera, fx_shock: Sym, fx_spark: Sym, fx_motes: Sym, people_sent: bool, /** which HudView and biome `snap.hud` was made from */ land: (usize, u8),
}

impl Default for Hero { fn default() -> Self { Self::new() } }

#[inline] fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
#[inline] fn rgb_vec(c: u32) -> Vec3 { Vec3::new((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32) / 255.0 }
#[inline] fn vec_rgb(v: Vec3) -> u32 { let c = (v.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round(); (c.x as u32) << 16 | (c.y as u32) << 8 | c.z as u32 }

/// When a shot is cut. The camera keeps its own pace either way.
fn shot_end(s: &Shot, brisk: bool) -> f32 { if brisk { s.secs.min(if s.title { 7.0 } else { 6.0 }) } else { s.secs } }

impl Hero {
    pub fn new() -> Hero {
        Hero { phase: Phase::Idle, world: 0, stage: None, cast: Cast::empty(), builds: [None, None], stash: FxHashMap::default(),
            at: 0, t: 0.0, clock: 0.0, load_t: 0.0, fade: 0.0, entered: 0, came_by_cut: false, cue_at: 0, site_at: 0, emit_acc: Vec::with_capacity(8),
            snap: Snapshot::default(), draws: Vec::with_capacity(4), cover: 1.0, cut_cover: 0.0, cover_rgb: DAWN, sampled: false,
            par: Vec2::ZERO, lift: 0.0, flash: 0.0, tint: (Vec3::ONE, Vec3::ONE, 1.0, 1.0), seed: 0x5EED, brisk: false,
            cam: Camera { pos: Vec3::new(0.0, 120.0, 0.0), yaw: 0.0, pitch: 0.0, fov_deg: 50.0, third_person: false },
            fx_shock: Sym::new("shock"), fx_spark: Sym::new("spark"), fx_motes: Sym::new("glow_motes"), people_sent: false, land: (0, 255) }
    }

    /// The hero's own view of the world: its sky and its cast. Give this to the renderer instead of the session's.
    pub fn snapshot(&self) -> &Snapshot { &self.snap }
    /// Full-screen draws that belong under the menu: the launch cover and the cover of a cut. Canvas points.
    pub fn draws(&self) -> &[Draw] { &self.draws }
    /// Name of the shot on screen and seconds into it.
    pub fn shot(&self) -> (&'static str, f32) { (self.stage.as_ref().and_then(|s| s.shots.get(self.at)).map_or("", |s| s.name), self.t) }
    pub fn running(&self) -> bool { self.phase == Phase::Running }
    /// 1 = the scene is hidden behind the launch cover, 0 = fully shown.
    pub fn cover(&self) -> f32 { self.cover }

    /// A section as the simulation published it. The hero keeps the ones its builds stand in.
    pub fn on_section(&mut self, pos: SectionPos, blocks: &Arc<Section>, light: &Arc<LightSection>, version: u32) {
        if self.stage.is_some() { for b in self.builds.iter_mut().flatten() { b.on_section(pos, blocks, light, version); } }
        else if self.stash.len() < 8192 || self.stash.contains_key(&pos) { self.stash.insert(pos, (blocks.clone(), light.clone(), version)); }
    }

    /// Home is on screen but there is no world yet: only the cover.
    pub fn waiting(&mut self, size: [f32; 2]) {
        self.cover = 1.0; self.cut_cover = 0.0;
        self.draws.clear(); self.draws.push(haze(size, 1.0));
    }

    /// Home is being left for the world: take everything the hero built out of the mesh data. Safe to call twice.
    pub fn leave(&mut self, meshes: &mut MeshDirector) {
        let now = now_ns();
        for b in self.builds.iter_mut().flatten() { b.remove(meshes, now); }
        self.phase = Phase::Idle; self.cover = 1.0; self.cut_cover = 0.0; self.draws.clear(); self.snap.ents.clear();
    }
    /// The world behind the menu was closed (call with `end_session`).
    pub fn world_closed(&mut self) {
        self.stage = None; self.builds = [None, None]; self.stash.clear(); self.cast = Cast::empty(); self.world = 0;
        self.phase = Phase::Idle; self.cover = 1.0; self.cut_cover = 0.0; self.snap.ents.clear();
    }

    fn begin(&mut self, i: &HeroIn) {
        let g = i.generator;
        let classic = g.valley.is_some();
        let stage = if classic { shots::classic(g) } else { shots::generic(g, i.snap.player.pos) };
        let reg = i.registry;
        let pick = |keys: &[&str]| keys.iter().map(|k| reg.block_id(Sym::new(k))).find(|b| *b != BlockId::AIR).map(Cell::new);
        self.builds = [None, None];
        if let (Some(p), Some(block)) = (&stage.title, pick(&["chalk", "stonework", "stone"])) {
            let ground = |x: i32, z: i32| g.ground_y(x, z);
            let earth = pick(&["loam", "dirt"]).unwrap_or(block); let turf = pick(&["meadow_turf", "turf"]).unwrap_or(earth);
            self.builds[0] = Some(Build::new(title::word(p, title::Stuff { letter: block, foot: block, earth, turf }, &ground), reg));
        }
        if let (Some(base), Some(wall)) = (stage.tower, pick(&["stonework", "brick", "stone"])) {
            let cap = pick(&["plank", "stonework"]).unwrap_or(wall);
            let lamp = pick(&["lantern", "lumen", "torch"]).unwrap_or(wall);
            self.builds[1] = Some(Build::new(title::tower(base, wall, cap, lamp, 11), reg));
        }
        for (pos, (blocks, light, version)) in self.stash.drain() { for b in self.builds.iter_mut().flatten() { b.on_section(pos, &blocks, &light, version); } }
        self.stash.shrink_to_fit();
        self.cast = if i.staged && classic { Cast::classic(reg) } else { Cast::empty() };
        self.stage = Some(stage);
        self.world = Arc::as_ptr(g) as usize;
        self.entered = 0;
    }

    fn enter(&mut self, i: &HeroIn) {
        self.people_sent = false;
        self.phase = Phase::Loading; self.load_t = 0.0; self.fade = 0.0; self.cover = 1.0; self.cut_cover = 0.0; self.came_by_cut = false;
        self.t = 0.0; self.cue_at = 0; self.site_at = 0; self.lift = 0.0; self.par = Vec2::ZERO; self.flash = 0.0;
        let base = if i.snap.sky.grass_tint & 0xFF_FFFF == 0 { Vec3::ONE } else { rgb_vec(i.snap.sky.grass_tint) };
        self.tint = (base, base, 1.0, 1.0);
        let first_time = self.entered == 0;
        self.entered += 1;
        // The word assembles once per launch; afterwards (and with reduced motion) it simply stands there.
        let assemble = first_time && !i.reduce_motion;
        self.at = 0;
        if let Some(b) = &mut self.builds[0] { b.restart(); if !assemble { b.finish(); } }
        if let Some(b) = &mut self.builds[1] { b.restart(); }
        self.arm();
    }

    fn arm(&mut self) {
        self.cue_at = 0; self.sampled = false;
        let n = self.stage.as_ref().and_then(|s| s.shots.get(self.at)).map_or(0, |s| s.emits.len());
        self.emit_acc.clear(); self.emit_acc.resize(n, 0.0);
    }

    /// The shot after `from`, skipping what must not play again.
    fn next_shot(&self, from: usize) -> usize {
        let Some(stage) = &self.stage else { return 0 };
        let n = stage.shots.len();
        let title_up = self.builds[0].as_ref().is_some_and(|b| b.t >= 0.0);
        for k in 1..=n {
            let i = (from + k) % n;
            let s = &stage.shots[i];
            if s.once || (s.title && !title_up) { continue; }
            return i;
        }
        from
    }

    /// One Home frame.
    pub fn frame(&mut self, i: &HeroIn, meshes: &mut MeshDirector, renderer: &mut Renderer) -> HeroOut {
        if self.stage.is_none() || self.world != Arc::as_ptr(i.generator) as usize { self.begin(i); self.phase = Phase::Idle; }
        if self.phase == Phase::Idle { self.enter(i); }
        let dt = i.dt.clamp(0.0, 0.25);
        let now = now_ns();
        let reg: &Registry = i.registry;
        let mut cut = false;

        // ---- time ----
        if self.t == 0.0 { self.brisk = i.brisk; }
        if self.phase == Phase::Running {
            self.t += dt; self.clock += dt;
            self.fade = (self.fade + dt / FADE_IN).min(1.0);
            let secs = self.stage.as_ref().map_or(1.0, |s| shot_end(&s.shots[self.at], self.brisk));
            if self.t >= secs {
                let next = self.next_shot(self.at);
                if next != self.at { self.at = next; self.t = 0.0; self.lift = 0.0; cut = true; self.came_by_cut = true; self.arm();
                    // A law's colour does not follow the camera to the next place.
                    self.tint.1 = self.tint.0; self.tint.2 = 1.0; }
                else { self.t = secs; }
            }
        } else { self.load_t += dt; }
        self.flash = (self.flash - dt * 3.2).max(0.0);
        if self.tint.2 < 1.0 { self.tint.2 = (self.tint.2 + dt / self.tint.3.max(0.05)).min(1.0); }

        let Some(stage) = &self.stage else { return HeroOut { cam: self.cam, focus: self.cam.pos, cut } };
        let shot: &Shot = &stage.shots[self.at];
        let running = self.phase == Phase::Running;
        let t = self.t;
        let end = shot_end(shot, self.brisk);

        // ---- camera ----
        let u = if i.reduce_motion { if shot.once { 1.0 } else { 0.6 } } else { t / shot.secs };
        let fov = shot.fov.0 + (shot.fov.1 - shot.fov.0) * u;
        let aspect = if i.size[1] > 1.0 { (i.size[0] / i.size[1]).clamp(0.5, 4.0) } else { 16.0 / 9.0 };
        // The name keeps clear of the signpost, or of the first-run card in the lower left.
        let fitted = shot.fit.map(|f| f.camera(u, fov, aspect, if i.greeting { [0.10, 0.06, 0.95, 0.50] } else { [(i.left + 0.035).clamp(0.05, 0.6), 0.12, 0.955, 0.80] }));
        let fov = fitted.map_or(fov, |f| f.3);
        let (mut eye, look) = match fitted { Some((e, yaw, pitch, _)) => (e, e + crate::camera::forward(yaw, pitch) * 50.0), None => (shot.eye.at(u), shot.look.at(u)) };
        if !shot.free {
            // Stay out of the ground and out of tree crowns.
            let b = BlockPos::from_vec(eye);
            let mut need = f32::MIN;
            for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] { for dy in -2..=1 {
                let p = b.offset(dx, dy, dz);
                if meshes.cell(p).is_some_and(|c| !c.is_air() && { let pr = reg.bprops(c.block()); pr.get(Prop::Solid) > 0 || pr.get(Prop::Opaque) > 30 }) { need = need.max(p.y as f32 + 2.7); }
            } }
            let want = (need - eye.y).max(0.0);
            if running { let k = if want > self.lift { 7.0 } else { 1.2 }; self.lift += (want - self.lift) * (1.0 - (-dt * k).exp()); } else { self.lift = want; }
            eye.y += self.lift;
        }
        let dist = (look - eye).length().max(1.0);
        if !i.reduce_motion && i.size[0] > 1.0 && i.size[1] > 1.0 {
            let m = Vec2::new((i.mouse[0] / i.size[0]) * 2.0 - 1.0, (i.mouse[1] / i.size[1]) * 2.0 - 1.0);
            let m = if m.x.is_finite() && m.y.is_finite() && m.x.abs() <= 1.5 && m.y.abs() <= 1.5 { m.clamp(Vec2::NEG_ONE, Vec2::ONE) } else { Vec2::ZERO };
            self.par += (m - self.par) * (1.0 - (-dt * 2.6).exp());
        } else { self.par = Vec2::ZERO; }
        let (yaw0, _) = aim(eye, look);
        let right = Vec3::new(yaw0.cos(), 0.0, yaw0.sin());
        // The eye slides, the subject stays put: near things move against far things.
        let amp = (dist * PARALLAX).clamp(0.05, 1.6);
        eye += right * (self.par.x * amp) - Vec3::Y * (self.par.y * amp * 0.5);
        let (yaw, pitch) = aim(eye, look);
        let off = (shot.frame_x * (fov.to_radians() * 0.5).tan() * aspect).atan();
        // The very first launch has a card in the lower left: the word stands above and beside it.
        let (off, pitch) = if i.greeting && fitted.is_none() { let th = (fov.to_radians() * 0.5).tan(); (((shot.frame_x + 0.10) * th * aspect).atan(), pitch - (0.30 * th).atan()) } else { (off, pitch) };
        let cam = Camera { pos: eye, yaw: crate::camera::wrap_angle(yaw - off), pitch, fov_deg: fov, third_person: false };
        self.cam = cam;

        // ---- loading -> running ----
        let mut focus = eye;
        if !running {
            for b in self.builds.iter_mut().flatten() { b.update(0.0, meshes, now); }
            let col = BlockPos::from_vec(eye).column();
            // the first moments are in mist, so the near land is enough
            let meshed = meshes.progress_within(col, 2) >= 0.98 && renderer.pending_sections() < 24;
            let built = self.builds[0].as_ref().is_none_or(|b| b.ready()) || self.load_t > 4.0;
            if (meshed && built && self.load_t > 0.15) || self.load_t > LOAD_LIMIT { log::info!("home scene ready after {:.2} s (land {meshed}, word {built})", self.load_t); self.phase = Phase::Running; }
        }

        // ---- the mist of a cut ----
        let out = smooth((t - (end - MIST_OUT)) / MIST_OUT);
        let inn = if self.came_by_cut { 1.0 - smooth(t / MIST_IN) } else { 1.0 - smooth(self.fade * 1.4) };
        let mist = if running { out.max(inn) } else { 1.0 };
        let leaving = running && t > end - MIST_OUT;
        if leaving {
            // Meshes near the next camera start early, behind the fog.
            let n = self.next_shot(self.at);
            if n != self.at && t > end - MIST_OUT * 0.6 { focus = stage.shots[n].eye.at(if i.reduce_motion { 0.6 } else { 0.0 }); }
        }
        let cover_out = smooth((t - (end - COVER_OUT)) / COVER_OUT);
        let cover_in = if self.came_by_cut { 1.0 - smooth(t / COVER_IN) } else { 0.0 };
        self.cut_cover = if running { cover_out.max(cover_in) } else { 0.0 };
        self.cover = if running { 1.0 - smooth(self.fade) } else { 1.0 };

        // ---- sky ----
        let sk = &shot.sky;
        let mut sky = i.snap.sky;
        let ut = if i.reduce_motion { 0.6 } else { t / shot.secs };
        sky.time = (sk.time.0 + (sk.time.1 - sk.time.0) * ut).rem_euclid(1.0);
        sky.weather = sk.weather; sky.weather_strength = sk.strength; sky.cloud = sk.cloud; sky.wind = sk.wind;
        sky.moon_phase = sk.moon_phase; sky.moon_size = sk.moon_size; sky.stars = sk.stars; sky.wetness = sk.wet; sky.in_cave = sk.cave;
        sky.underwater = false; sky.lightning = self.flash; sky.moons = sky.moons.max(1);
        sky.fog = 1.0;
        let dens = ws_render::sky::env(&sky).fog_density.max(1.0e-4) * sk.fog;
        sky.fog = sk.fog * (MIST_PEAK / dens).max(1.0).powf(mist);
        let tint = self.tint.0.lerp(self.tint.1, smooth(self.tint.2));
        sky.grass_tint = if (tint - Vec3::ONE).abs().max_element() < 0.004 { 0 } else { vec_rgb(tint) };

        // ---- the colour of the cover, taken from the picture just before it is needed ----
        if leaving && !self.sampled && t > end - COVER_OUT - 0.12 {
            self.sampled = true;
            let guess = sky_guess(&sky);
            self.cover_rgb = if i.covered { guess } else { sample(renderer).unwrap_or(guess) };
        }

        // ---- things that happen ----
        if running && dt > 0.0 {
            while self.cue_at < shot.cues.len() && shot.cues[self.cue_at].t <= t {
                let ev = shot.cues[self.cue_at].ev; self.cue_at += 1;
                match ev {
                    Ev::Ripple { at, color } => renderer.event(&RenderEvent::Ripple { at, color }),
                    Ev::Form { at, size, secs, color, kind } => renderer.event(&RenderEvent::Forming { at, size, kind, ticks: (secs * TPS as f32) as u16, color }),
                    Ev::Fx { at, fx, color, n } => renderer.event(&RenderEvent::Fx { at, fx, color, n }),
                    Ev::Bolt { at } => {
                        self.flash = 1.0;
                        renderer.event(&RenderEvent::Fx { at, fx: self.fx_shock, color: 0xDCEBFF, n: 32 });
                        renderer.event(&RenderEvent::Fx { at, fx: self.fx_spark, color: 0, n: 16 });
                        if !i.reduce_motion { renderer.event(&RenderEvent::Shake { at, power: 0.7 }); }
                    }
                    Ev::Tint { grass, secs } => { let now_c = self.tint.0.lerp(self.tint.1, smooth(self.tint.2)); self.tint = (now_c, if grass == 0 { Vec3::ONE } else { rgb_vec(grass) }, 0.0, secs); }
                    Ev::Shake { at, power } => if !i.reduce_motion { renderer.event(&RenderEvent::Shake { at, power }) },
                    Ev::Build(k) => if let Some(b) = self.builds.get_mut(k as usize).and_then(|b| b.as_mut()) { b.start(); if k == 0 { self.site_at = 0; } },
                }
            }
            for (k, e) in shot.emits.iter().enumerate() {
                if t < e.from || t > e.to { continue; }
                let acc = &mut self.emit_acc[k];
                *acc += e.rate * dt;
                let mut left = 6;
                while *acc >= 1.0 && left > 0 {
                    *acc -= 1.0; left -= 1;
                    self.seed = rng::mix(self.seed);
                    let f = (self.seed >> 40) as f32 / (1u64 << 24) as f32;
                    renderer.event(&RenderEvent::Fx { at: e.a.lerp(e.b, f), fx: e.fx, color: e.color, n: e.n });
                }
                if *acc > 8.0 { *acc = 8.0; }
            }
        }

        // ---- builds: blocks appear, with a glint where they land ----
        for (k, slot) in self.builds.iter_mut().enumerate() {
            let Some(b) = slot else { continue };
            let was = b.t;
            b.update(if running { dt } else { 0.0 }, meshes, now);
            if !running || b.t < 0.0 || b.t > b.plan.secs + 1.0 { continue; }
            if k == 0 || was < b.t {
                while self.site_at < b.plan.sites.len() && k == 0 && b.plan.sites[self.site_at].t0 <= b.t {
                    let s = b.plan.sites[self.site_at]; self.site_at += 1;
                    renderer.event(&RenderEvent::Forming { at: s.at, size: s.size, kind: ThingKind::Block, ticks: (s.secs * TPS as f32) as u16, color: LATTICE });
                }
                if k == 1 && was <= 0.0 && let Some(s) = b.plan.sites.first() { renderer.event(&RenderEvent::Forming { at: s.at, size: s.size, kind: ThingKind::Building, ticks: (s.secs * TPS as f32) as u16, color: 0 }); }
            }
            let (f0, f1) = b.fresh;
            for j in (f0..f1).filter(|j| j % 6 == 0) { renderer.event(&RenderEvent::Fx { at: b.plan.pieces[j].at.center(), fx: self.fx_motes, color: SPARK, n: 2 }); }
        }

        // ---- snapshot ----
        let s = &mut self.snap;
        s.tick = i.snap.tick; s.publish_ns = i.snap.publish_ns; s.paused = false; s.sky = sky;
        s.player = PlayerView { target: None, target_entity: EntityId::NONE, dig: 0.0, hurt_flash: 0.0, swing: 0, ..i.snap.player };
        // The look of a land hangs on its name. The paused world has not walked anywhere yet, and the camera stands elsewhere.
        let here = i.generator.ground(cam.pos.x.floor() as i32 , cam.pos.z.floor() as i32).biome; let from = Arc::as_ptr(&i.snap.hud) as usize;
        if self.land != (from, here) { self.land = (from, here); let mut hud = (*i.snap.hud).clone(); hud.biome = reg.biomes.get(here as usize).map(|b| b.name.clone()).unwrap_or_default(); s.hud = Arc::new(hud); }
        s.ents.clear();
        if !self.cast.is_empty() {
            if !self.people_sent { self.people_sent = true; renderer.people(self.cast.looks.clone()); }
            let g = i.generator;
            let solid = |x: i32, y: i32, z: i32| meshes.cell(BlockPos::new(x, y, z)).map(|c| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0);
            let ground = |x: f32, z: f32, near: f32| -> f32 {
                let (bx, bz) = (x.floor() as i32, z.floor() as i32);
                let gy = g.ground_y(bx, bz);
                // The first solid block at or below `top`. Known feet stay on their level (a bridge deck, a floor);
                // new feet start from the terrain, and from a deck above it when the terrain there is under water.
                let scan = |top: i32| -> Option<i32> { for y in (top - 9..=top).rev() { match solid(bx, y, bz) { Some(true) => return Some(y), Some(false) => {}, None => return None } } None };
                let found = if near.is_finite() { scan(near.floor() as i32 + 1) } else {
                    match scan(gy + 2) { Some(y) if meshes.cell(BlockPos::new(bx, y + 1, bz)).is_some_and(|c| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) == 0 && reg.bprops(c.block()).get(Prop::Opaque) == 0) => scan(gy + 7).or(Some(y)), other => other }
                };
                found.unwrap_or(gy) as f32 + 1.0
            };
            self.cast.stage(self.clock, if running { dt } else { 0.0 }, shot.cast, &ground, &mut s.ents);
        } else {
            // A paused world must not look frozen in mid-stride: everyone stands or rests where they are.
            for e in &i.snap.ents {
                let mut e = *e;
                e.prev = e.pos; e.yaw_prev = e.yaw; e.speed = 0.0;
                if matches!(e.anim, Anim::Walk | Anim::Run | Anim::Attack | Anim::Swim) { e.anim = Anim::Idle; }
                s.ents.push(e);
            }
        }

        // ---- covers ----
        self.draws.clear();
        let full = Rect::new(-2.0, -2.0, i.size[0] + 4.0, i.size[1] + 4.0);
        if self.cut_cover > 0.003 {
            let a = (self.cut_cover * 255.0) as u8; let [c0, c1] = self.cover_rgb;
            self.draws.push(Draw::Box { r: full, radius: 0.0, fill: [c0[0], c0[1], c0[2], a], fill2: [c1[0], c1[1], c1[2], a], border: [0; 4], border_w: 0.0, clip: Rect::EVERYTHING });
        }
        if self.cover > 0.003 { self.draws.push(haze(i.size, self.cover)); }
        HeroOut { cam, focus, cut }
    }

    /// Jump to a shot and a moment in it, with everything standing as it would be then (frame checks).
    #[cfg(test)]
    pub fn seek(&mut self, shot: usize, t: f32) {
        self.phase = Phase::Running; self.at = shot; self.t = t; self.fade = 1.0; self.came_by_cut = false; self.lift = 0.0; self.arm();
        if let Some(b) = &mut self.builds[0] { if shot != 0 { b.finish(); } else if t == 0.0 { b.restart(); } }
    }
    #[cfg(test)]
    pub fn shots(&self) -> usize { self.stage.as_ref().map_or(0, |s| s.shots.len()) }
    #[cfg(test)]
    pub fn secs(&self, shot: usize) -> f32 { self.stage.as_ref().and_then(|s| s.shots.get(shot)).map_or(0.0, |s| s.secs) }
    /// Change shots without recompiling while looking for a framing: "shot key numbers; ...". Keys: time, fx, fov, secs, cloud, fog,
    /// eye and look (3, 6, 9 or 12 numbers: hold, line, via, bezier), teye / tlook (the same relative to the word:
    /// along, front, up).
    #[cfg(test)]
    pub fn tune(&mut self, spec: &str) {
        use shots::Curve;
        let Some(stage) = &mut self.stage else { return };
        let title = stage.title;
        for cmd in spec.split(';') {
            let mut it = cmd.split_whitespace();
            let (Some(shot), Some(key)) = (it.next().and_then(|s| s.parse::<usize>().ok()), it.next()) else { continue };
            let v: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
            let Some(s) = stage.shots.get_mut(shot) else { continue };
            let rel = key.starts_with('t') && key != "time";
            let p = |i: usize| { let a = Vec3::new(v[i], v[i + 1], v[i + 2]); match (&title, rel) { (Some(t), true) => t.centre() + t.reading() * a.x + t.front() * a.y + Vec3::Y * a.z, _ => a } };
            let curve = |n: usize| match n { 3 => Some(Curve::hold(p(0))), 6 => Some(Curve::line(p(0), p(3))), 9 => Some(Curve::via(p(0), p(3), p(6))), 12 => Some(Curve([p(0), p(3), p(6), p(9)])), _ => None };
            match (key, v.len()) {
                ("time", 2) => s.sky.time = (v[0], v[1]),
                ("fx", 1) => s.frame_x = v[0],
                ("fov", 2) => s.fov = (v[0], v[1]),
                ("secs", 1) => s.secs = v[0],
                ("cloud", 1) => s.sky.cloud = v[0],
                ("fog", 1) => s.sky.fog = v[0],
                ("eye" | "teye", n) => if let Some(c) = curve(n) { s.eye = c },
                ("look" | "tlook", n) => if let Some(c) = curve(n) { s.look = c },
                _ => eprintln!("hero tune: cannot read {cmd:?}"),
            }
        }
    }
}

fn haze(size: [f32; 2], a: f32) -> Draw {
    let a = (a.clamp(0.0, 1.0) * 255.0) as u8; let [t, b] = DAWN;
    Draw::Box { r: Rect::new(-2.0, -2.0, size[0] + 4.0, size[1] + 4.0), radius: 0.0, fill: [t[0], t[1], t[2], a], fill2: [b[0], b[1], b[2], a], border: [0; 4], border_w: 0.0, clip: Rect::EVERYTHING }
}

/// Average colour of the upper and the lower half of the right side of the last frame (the menu is on the left).
fn sample(renderer: &mut Renderer) -> Option<[[u8; 3]; 2]> {
    const W: usize = 32; const H: usize = 18;
    let px = renderer.capture(W as u32, H as u32);
    if px.len() != W * H * 4 { return None; }
    let band = |y0: usize, y1: usize| -> [u8; 3] {
        let (mut s, mut n) = ([0u32; 3], 0u32);
        for y in y0..y1 { for x in W * 2 / 5..W { let i = (y * W + x) * 4; for k in 0..3 { s[k] += px[i + k] as u32; } n += 1; } }
        [(s[0] / n.max(1)) as u8, (s[1] / n.max(1)) as u8, (s[2] / n.max(1)) as u8]
    };
    let (top, bottom) = (band(1, 7), band(11, 17));
    // A capture that did not happen comes back black; a real fogged frame never is.
    if top == [0; 3] && bottom == [0; 3] { None } else { Some([top, bottom]) }
}

/// The fogged sky without looking at the picture: zenith over horizon, roughly tone-mapped.
fn sky_guess(sky: &SkyState) -> [[u8; 3]; 2] {
    let e = ws_render::sky::env(sky);
    let tone = |c: Vec3| -> [u8; 3] {
        let c = c * e.fog_tint * e.exposure;
        let m = (c / (c + Vec3::splat(0.6))).clamp(Vec3::ZERO, Vec3::ONE);
        let s = Vec3::new(m.x.powf(1.0 / 2.2), m.y.powf(1.0 / 2.2), m.z.powf(1.0 / 2.2)) * 255.0;
        [s.x as u8, s.y as u8, s.z as u8]
    };
    [tone(e.zenith.lerp(e.horizon, 0.55)), tone(e.horizon)]
}
