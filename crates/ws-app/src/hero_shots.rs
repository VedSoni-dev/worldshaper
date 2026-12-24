//! The shot list. A shot is a camera path, a sky script and timed things that happen in front of the camera.
//! Classic valley shots are authored by hand against docs/build/gen-valley.md; any other world gets shots built from
//! its terrain around a point of interest. All numbers here are plain tuning values: change them and look at the frames
//! (`hero_check.rs`).
use super::cast::{G_FARM, G_HUT, G_SKY, G_VILLAGE, G_WILD, G_WOLVES};
use super::title::{Placement, WORD_LEN};
use glam::Vec3;
use ws_gen::Generator;
use ws_types::*;

/// Cubic Bezier.
#[derive(Clone, Copy, Debug)]
pub struct Curve(pub [Vec3; 4]);
impl Curve {
    pub fn at(&self, u: f32) -> Vec3 {
        let u = u.clamp(0.0, 1.0); let v = 1.0 - u; let p = &self.0;
        p[0] * (v * v * v) + p[1] * (3.0 * v * v * u) + p[2] * (3.0 * v * u * u) + p[3] * (u * u * u)
    }
    pub fn line(a: Vec3, b: Vec3) -> Curve { Curve([a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b]) }
    /// From `a` to `b`, bowed towards `m` (the curve passes near it at half way).
    pub fn via(a: Vec3, m: Vec3, b: Vec3) -> Curve { let c = m * 2.0 - (a + b) * 0.5; Curve([a, a.lerp(c, 2.0 / 3.0), b.lerp(c, 2.0 / 3.0), b]) }
    pub fn hold(a: Vec3) -> Curve { Curve([a; 4]) }
    pub fn shifted(&self, d: Vec3) -> Curve { Curve(self.0.map(|p| p + d)) }
}

#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// Time of day at the start and the end of the shot (0 sunrise, 0.25 noon, 0.5 sunset). The gap is the time-lapse.
    pub time: (f32, f32),
    pub weather: WeatherKind, pub strength: f32,
    pub cloud: f32, pub fog: f32,
    /// Cloud drift (the renderer moves clouds with the wind).
    pub wind: [f32; 2],
    pub moon_phase: f32, pub moon_size: f32, pub stars: f32, pub wet: f32, pub cave: f32,
}
impl Sky {
    pub const fn day(t0: f32, t1: f32) -> Sky { Sky { time: (t0, t1), weather: WeatherKind::Clear, strength: 0.0, cloud: 0.32, fog: 1.0, wind: [0.5, 0.15], moon_phase: 0.5, moon_size: 1.0, stars: 1.0, wet: 0.0, cave: 0.0 } }
    pub const fn weather(mut self, w: WeatherKind, s: f32) -> Sky { self.weather = w; self.strength = s; self }
    pub const fn cloud(mut self, c: f32) -> Sky { self.cloud = c; self }
    pub const fn fog(mut self, f: f32) -> Sky { self.fog = f; self }
    pub const fn wind(mut self, x: f32, z: f32) -> Sky { self.wind = [x, z]; self }
    pub const fn moon(mut self, phase: f32, size: f32) -> Sky { self.moon_phase = phase; self.moon_size = size; self }
    pub const fn wet(mut self, w: f32) -> Sky { self.wet = w; self }
    pub const fn cave(mut self, c: f32) -> Sky { self.cave = c; self }
}

#[derive(Clone, Copy, Debug)]
pub enum Ev {
    /// The law ripple: a ring runs out over the ground from `at`.
    Ripple { at: Vec3, color: u32 },
    /// A forming site (ghost lattice and motes) that resolves after `secs`.
    Form { at: Vec3, size: f32, secs: f32, color: u32, kind: ThingKind },
    Fx { at: Vec3, fx: Sym, color: u32, n: u8 },
    /// Lightning: the sky flashes, sparks at `at`, the camera shakes.
    Bolt { at: Vec3 },
    /// Living greens turn towards this colour over `secs` (0 = back to the world's own).
    Tint { grass: u32, secs: f32 },
    Shake { at: Vec3, power: f32 },
    /// Start build `0` (title) or `1` (the shot's own structure).
    Build(u8),
}
#[derive(Clone, Copy, Debug)]
pub struct Cue { pub t: f32, pub ev: Ev }
/// A steady source of effects along a line, between two moments of the shot.
#[derive(Clone, Copy, Debug)]
pub struct Emit { pub a: Vec3, pub b: Vec3, pub fx: Sym, pub color: u32, pub n: u8, pub rate: f32, pub from: f32, pub to: f32 }

#[derive(Clone, Debug)]
pub struct Shot {
    pub name: &'static str,
    pub secs: f32,
    pub eye: Curve, pub look: Curve,
    /// Vertical field of view at the start and the end, degrees.
    pub fov: (f32, f32),
    /// Where the look-at point sits on screen: 0 = centre, 0.33 = the right third line.
    pub frame_x: f32,
    pub sky: Sky,
    pub cues: Vec<Cue>, pub emits: Vec<Emit>,
    /// Cast groups on stage.
    pub cast: u32,
    /// Played only the first time round (the title assembling).
    pub once: bool,
    /// Skipped while the title is not standing.
    pub title: bool,
    /// The camera may be inside the hill: no terrain push-up.
    pub free: bool,
    /// Solve the camera from what must stay in view (the title); `eye` and `look` then only say roughly where.
    pub fit: Option<Fit>,
}
impl Shot {
    pub fn new(name: &'static str, secs: f32, eye: Curve, look: Curve, fov: (f32, f32), sky: Sky) -> Shot {
        Shot { name, secs, eye, look, fov, frame_x: 0.3, sky, cues: Vec::new(), emits: Vec::new(), cast: 0, once: false, title: false, free: false, fit: None }
    }
    pub fn cast(mut self, g: u32) -> Shot { self.cast = g; self }
    pub fn frame(mut self, x: f32) -> Shot { self.frame_x = x; self }
    pub fn cue(mut self, t: f32, ev: Ev) -> Shot { self.cues.push(Cue { t, ev }); self }
    pub fn emit(mut self, e: Emit) -> Shot { self.emits.push(e); self }
    pub fn once(mut self) -> Shot { self.once = true; self }
    pub fn with_title(mut self) -> Shot { self.title = true; self }
    pub fn free(mut self) -> Shot { self.free = true; self }
    fn done(mut self) -> Shot { self.cues.sort_by(|a, b| a.t.total_cmp(&b.t)); self }
}

pub struct Stage {
    pub shots: Vec<Shot>,
    pub title: Option<Placement>,
    /// Base block of the structure that forms in one of the shots (build 1), if the stage has one.
    pub tower: Option<BlockPos>,
}

const GOLD: u32 = 0xF2B45A;
const fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
fn fx(at: Vec3, key: &str, color: u32, n: u8) -> Ev { Ev::Fx { at, fx: Sym::new(key), color, n } }
fn emit(a: Vec3, b: Vec3, key: &str, color: u32, n: u8, rate: f32) -> Emit { Emit { a, b, fx: Sym::new(key), color, n, rate, from: 0.0, to: 1.0e6 } }

/// Where the word stands in the Classic valley: across the meadow south of the Waking Knoll, reading west to east and
/// facing south. The first sun comes along it from the east; the knoll and the bell tower of Wrenfold stand behind it.
pub const CLASSIC_TITLE: (i32, i32) = (-28, 26);

/// A shot that keeps the whole name in a given part of the frame whatever the window: only the direction the camera looks
/// from is authored, the distance and the aim are solved every frame (`Fit::camera`).
#[derive(Clone, Copy, Debug)]
pub struct Fit { pub corners: [Vec3; 8], pub front: Vec3, /** degrees to the reader's right of straight ahead, start and end */ pub turn: (f32, f32), /** degrees above, start and end */ pub rise: (f32, f32), /** share of the room it fills, start and end */ pub fill: (f32, f32) }
impl Fit {
    /// Eye, yaw, pitch and field of view for moment `u` (0..1). `room` = the free part of the frame, (left, top, right, bottom) from 0 to 1.
    pub fn camera(&self, u: f32, fov_deg: f32, aspect: f32, room: [f32; 4]) -> (Vec3, f32, f32, f32) {
        // a narrow room would push the camera back into the hills: from FAR on the lens widens instead
        const FAR: f32 = 54.0;
        let s = self.solve(u, fov_deg, aspect, room);
        if s.3 <= FAR { return (s.0, s.1, s.2, fov_deg); }
        let mut wide = fov_deg;
        for _ in 0..4 { let s = self.solve(u, wide, aspect, room); wide = (2.0 * ((wide.to_radians() * 0.5).tan() * s.3 / FAR).atan()).to_degrees().clamp(20.0, 85.0); }
        let s = self.solve(u, wide, aspect, room);
        (s.0, s.1, s.2, wide)
    }
    /// (eye, yaw, pitch, distance)
    fn solve(&self, u: f32, fov_deg: f32, aspect: f32, room: [f32; 4]) -> (Vec3, f32, f32, f32) {
        let u = { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }; let mix = |a: (f32, f32)| a.0 + (a.1 - a.0) * u;
        let (turn, rise, fill) = (mix(self.turn).to_radians(), mix(self.rise).to_radians(), mix(self.fill));
        let c = self.corners.iter().copied().sum::<Vec3>() / 8.0;
        let right = Vec3::new(self.front.z, 0.0, -self.front.x);
        let out = (self.front * turn.cos() + right * turn.sin()) * rise.cos() + Vec3::Y * rise.sin();
        let th = (fov_deg.to_radians() * 0.5).tan();
        let (want_w, want_h) = ((room[2] - room[0]) * 2.0 * fill, (room[3] - room[1]) * 2.0 * fill);
        let (want_x, want_y) = ((room[0] + room[2]) - 1.0, 1.0 - (room[1] + room[3]));
        let (yaw0, pitch0) = crate::camera::aim(out, Vec3::ZERO);
        let (mut dist, mut yaw, mut pitch) = (50.0f32, yaw0, pitch0);
        for _ in 0..12 {
            let cam = ws_render::Camera { pos: c + out * dist, yaw, pitch, fov_deg, third_person: false };
            let (f, r, up) = cam.basis();
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in &self.corners { let d = *p - cam.pos; let z = d.dot(f).max(1.0); let q = [d.dot(r) / (z * th * aspect), d.dot(up) / (z * th)]; for k in 0..2 { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]); } }
            dist = (dist * ((hi[0] - lo[0]) / want_w).max((hi[1] - lo[1]) / want_h)).clamp(12.0, 200.0);
            yaw += (((lo[0] + hi[0]) * 0.5 - want_x) * th * aspect).atan();
            pitch += (((lo[1] + hi[1]) * 0.5 - want_y) * th).atan();
        }
        (c + out * dist, yaw, pitch, dist)
    }
}

/// The opening: the name stands in the free part of the frame from the first moment to the last while the camera swings
/// slowly past the front of it. `evening` = the word faces west and is shot at sunset.
fn title_shot(p: &Placement, evening: bool) -> Shot {
    let tc = p.centre();
    let sky = if evening { Sky::day(0.462, 0.478) } else { Sky::day(0.020, 0.040) };
    let mut s = Shot::new("title", 24.0, Curve::hold(tc + p.front() * 50.0), Curve::hold(tc), (50.0, 50.0), sky.cloud(0.36))
        .frame(0.0)
        .cue(0.2, Ev::Build(0))
        .cue(5.0, Ev::Ripple { at: p.at(super::title::WORD_LEN / 2, 0, -3).center(), color: GOLD });
    let (a, b) = if evening { (12.0, -14.0) } else { (-13.0, 14.0) };
    s.fit = Some(Fit { corners: p.corners(), front: p.front(), turn: (a, b), rise: (5.0, 11.0), fill: (0.97, 0.90) });
    s
}

/// The Classic valley, staged. Heights assume sea level 96; `dy` moves everything with the world's sea level.
pub fn classic(g: &Generator) -> Stage {
    let dy = g.settings.sea_level as i32 - DEFAULT_SEA_LEVEL;
    let top = |x: i32, z: i32| g.ground_y(x, z) as f32;
    // ---- the word ----
    let (tx, tz) = CLASSIC_TITLE;
    #[cfg(test)]
    let (tx, tz) = std::env::var("HERO_TITLE").ok().and_then(|s| { let (a, b) = s.split_once(',')?; Some((a.trim().parse().ok()?, b.trim().parse().ok()?)) }).unwrap_or((tx, tz));
    let base = (0..WORD_LEN).flat_map(|i| (0..3).map(move |d| (i, d))).map(|(i, d)| g.ground_y(tx + i, tz - d)).max().unwrap_or(100) + 1;
    let title = Placement { origin: BlockPos::new(tx, base, tz), along: (1, 0), back: (0, -1) };
    let mut s = Vec::new();

    // 0. The word assembles.
    s.push(title_shot(&title, false).cast(G_VILLAGE | G_FARM | G_WILD | G_SKY).done());

    // 1. Wrenfold at golden hour: a drone comes up off the river and the village opens out under its smoke.
    s.push(Shot::new("wrenfold", 14.0,
            Curve::via(v(38.0, 103.5, -14.0), v(35.0, 110.0, -27.0), v(31.0, 121.0, -39.0)).shifted(Vec3::Y * dy as f32),
            Curve::line(v(1.0, 105.0, -80.0), v(-2.0, 105.0, -86.0)).shifted(Vec3::Y * dy as f32), (50.0, 46.0), Sky::day(0.470, 0.492).cloud(0.4).weather(WeatherKind::Fog, 0.10))
        .cast(G_VILLAGE | G_FARM | G_WILD | G_SKY)
        .emit(emit(v(-50.0, 96.6, -46.0), v(40.0, 96.6, -30.0), "steam", 0, 10, 26.0))
        .emit(emit(v(20.0, 109.0, -57.0), v(20.0, 109.0, -57.0), "smoke", 0, 6, 1.6))
        .emit(emit(v(-20.0, 109.0, -57.0), v(-20.0, 109.0, -57.0), "smoke", 0, 6, 1.6))
        .done());

    // 2. First light on the river: skimming the water towards the bridge, the sun coming up ahead.
    s.push(Shot::new("river", 13.0,
            Curve::via(v(-58.0, 98.6, -47.2), v(-30.0, 98.3, -41.4), v(-10.0, 98.9, -37.6)).shifted(Vec3::Y * dy as f32),
            Curve::line(v(-20.0, 98.5, -39.6), v(30.0, 99.0, -31.0)).shifted(Vec3::Y * dy as f32), (52.0, 48.0), Sky::day(0.008, 0.030).cloud(0.3).weather(WeatherKind::Fog, 0.22))
        .frame(0.18).cast(G_VILLAGE | G_WILD | G_FARM)
        .emit(emit(v(-60.0, 96.6, -48.0), v(40.0, 96.6, -30.0), "steam", 0, 12, 40.0))
        .done());

    // 3. The dive past Founder's Oak: down along its crown and out over the green.
    s.push(Shot::new("oak", 12.0,
            Curve([v(46.0, 141.0, -138.0), v(40.0, 129.0, -118.0), v(31.0, 108.0, -100.0), v(13.0, 104.5, -89.0)]).shifted(Vec3::Y * dy as f32),
            Curve([v(16.0, 122.0, -114.0), v(12.0, 112.0, -106.0), v(2.0, 104.0, -86.0), v(-3.0, 103.0, -76.0)]).shifted(Vec3::Y * dy as f32), (54.0, 50.0), Sky::day(0.44, 0.46).cloud(0.3))
        .frame(0.2).cast(G_VILLAGE | G_SKY)
        .emit(emit(v(13.0, 116.0, -116.0), v(19.0, 119.0, -112.0), "leaves", 0x9DB86A, 4, 2.2))
        .done());

    // 4. The whole valley from the air while an afternoon runs down to dusk, and a law goes out from the bell tower:
    //    a ring crosses the ground and every living green turns to gold behind it.
    s.push(Shot::new("law", 16.0,
            Curve::via(v(-58.0, 172.0, 104.0), v(-34.0, 164.0, 90.0), v(-10.0, 156.0, 76.0)).shifted(Vec3::Y * dy as f32),
            Curve::line(v(0.0, 100.0, -40.0), v(2.0, 100.0, -50.0)).shifted(Vec3::Y * dy as f32), (50.0, 50.0), Sky::day(0.36, 0.497).cloud(0.45).wind(3.2, 1.1))
        .frame(0.16).cast(G_VILLAGE | G_FARM | G_WILD | G_SKY)
        .cue(6.0, Ev::Ripple { at: v(0.5, 101.2 + dy as f32, -89.5), color: GOLD })
        .cue(6.0, fx(v(0.5, 116.0 + dy as f32, -89.5), "stars", GOLD, 16))
        .cue(6.4, Ev::Tint { grass: 0xF0C060, secs: 5.0 })
        .done());

    // 5. Wolves on the knoll, the moon coming up behind the one that sings. The camera stands in the pen on the line
    //    from the moon through the wolf (the moon rises at yaw 112, 25 degrees up, at this hour) and creeps in along it.
    let kt = top(0, 0) + 1.0;
    let singer = v(-1.23, kt + 0.9, -2.40);
    let line = v(0.934, 0.0, 0.358);
    let stand = |d: f32| { let p = singer - line * d; v(p.x, top(p.x.floor() as i32, p.z.floor() as i32) + 2.6, p.z) };
    s.push(Shot::new("wolves", 12.0,
            Curve::line(stand(21.0), stand(17.5)),
            Curve::hold(singer + Vec3::Y * 0.5), (25.0, 22.0), Sky::day(0.531, 0.538).cloud(0.12).moon(0.49, 2.1).wind(0.3, 0.1))
        .frame(0.2).cast(G_WOLVES)
        .emit(emit(v(-12.0, kt - 4.0, -4.0), v(4.0, kt - 2.0, 4.0), "glow_motes", 0xBFD0FF, 2, 1.2))
        .done());

    // 6. The glowcap chamber at the end of the Yawn.
    s.push(Shot::new("glowcaps", 12.0,
            Curve::via(v(17.0, 96.4, 140.0), v(17.4, 95.4, 144.5), v(18.6, 95.6, 149.0)).shifted(Vec3::Y * dy as f32),
            Curve::line(v(18.0, 94.5, 152.0), v(18.5, 95.5, 156.0)).shifted(Vec3::Y * dy as f32), (62.0, 58.0), Sky::day(0.30, 0.30).cave(1.0))
        .frame(0.12).free()
        .emit(emit(v(14.0, 93.0, 150.0), v(22.0, 96.0, 158.0), "glow_motes", 0x8FE6C8, 3, 3.0))
        .done());

    // 7. The magician's hut at dusk: two makings that go wrong.
    let hut = v(-62.5, 127.5 + dy as f32, -116.5);
    let over = hut + v(0.2, 1.4, 5.6);
    s.push(Shot::new("hut", 13.0,
            Curve::via(v(-73.0, 128.6, -98.0), v(-69.5, 129.2, -96.0), v(-65.5, 129.8, -95.0)).shifted(Vec3::Y * dy as f32),
            Curve::line(hut + v(0.0, 1.6, 3.0), hut + v(0.0, 2.0, 3.0)), (48.0, 44.0), Sky::day(0.497, 0.512).cloud(0.2).moon(0.49, 1.6))
        .frame(0.2).cast(G_HUT)
        .cue(1.2, Ev::Form { at: over, size: 2.6, secs: 3.6, color: 0x6FC7B5, kind: ThingKind::Spell })
        .cue(4.3, fx(over, "fizzle", 0, 8))
        .cue(4.75, fx(over, "shock", 0xB8A0FF, 14))
        .cue(4.8, fx(over, "confetti", 0, 12))
        .cue(4.8, Ev::Shake { at: over, power: 0.5 })
        .cue(5.0, fx(over - Vec3::Y * 0.8, "smoke", 0, 14))
        .cue(7.4, Ev::Form { at: over + v(-1.5, -0.3, 0.5), size: 1.8, secs: 2.4, color: 0xF0B45C, kind: ThingKind::Creature })
        .cue(9.6, fx(over + v(-1.5, -0.3, 0.5), "fizzle", 0, 8))
        .cue(9.9, fx(over + v(-1.5, -0.3, 0.5), "stars", 0xF4D26A, 14))
        .emit(emit(hut + v(2.0, 4.6, -1.0), hut + v(2.0, 4.6, -1.0), "smoke", 0, 5, 1.4))
        .emit(emit(over, over, "spark", 0, 3, 0.8))
        .done());

    // 8. Storm over The Count at the end of the day: the stones stand dark until the sky answers.
    let altar = v(70.5, 129.0 + dy as f32, -109.5);
    s.push(Shot::new("storm", 13.0,
            Curve::via(altar + v(-19.0, 2.6, 13.0), altar + v(-22.0, 3.4, 2.0), altar + v(-18.0, 4.6, -10.0)),
            Curve::line(altar + v(0.0, 2.5, 0.0), altar + v(0.0, 3.0, 0.0)), (50.0, 46.0), Sky::day(0.484, 0.493).weather(WeatherKind::Storm, 1.0).cloud(0.9).wind(2.6, 1.4).wet(0.8))
        .frame(0.22)
        .cue(2.6, Ev::Bolt { at: altar + v(6.0, 4.5, 0.0) })
        .cue(2.9, Ev::Bolt { at: altar + v(6.0, 4.5, 0.0) })
        .cue(6.9, Ev::Bolt { at: altar + v(-1.0, 5.0, -6.0) })
        .cue(8.0, Ev::Bolt { at: altar + v(0.0, 1.5, 0.0) })
        .cue(8.1, Ev::Ripple { at: altar, color: 0x9FB8FF })
        .cue(8.3, Ev::Bolt { at: altar + v(-5.0, 4.0, 3.0) })
        .done());

    Stage { shots: s, title: Some(title), tower: None }
}

/// Shots for a world nobody authored: built from the ground around `home` (the saved player position).
pub fn generic(g: &Generator, home: Vec3) -> Stage {
    let (hx, hz) = (home.x.floor() as i32, home.z.floor() as i32);
    let sea = g.settings.sea_level as f32;
    // Height of the land (or water) plus whatever grows on it.
    let land = |x: f32, z: f32| -> f32 { let s = g.surface(x.floor() as i32, z.floor() as i32); (s.y as f32 + 1.0).max(sea) + s.canopy as f32 };
    let bare = |x: f32, z: f32| -> f32 { (g.ground_y(x.floor() as i32, z.floor() as i32) as f32 + 1.0).max(sea) };
    // Highest land along a segment, so a path can be lifted clear of it.
    let ridge = |a: Vec3, b: Vec3| -> f32 { (0..=12).map(|i| { let p = a.lerp(b, i as f32 / 12.0); land(p.x, p.z) }).fold(f32::MIN, f32::max) };
    // The most open direction: where the land falls away furthest from home.
    let hy = bare(home.x, home.z);
    let mut best = (f32::MIN, 0.0f32);
    for k in 0..16 {
        let a = k as f32 * std::f32::consts::TAU / 16.0;
        let (dx, dz) = (a.sin(), -a.cos());
        let score: f32 = (1..=6).map(|i| { let d = i as f32 * 30.0; hy - bare(home.x + dx * d, home.z + dz * d) }).sum::<f32>() + rng::hash2(g.settings.seed, k as u64) as f32 / u64::MAX as f32 * 3.0;
        if score > best.0 { best = (score, a); }
    }
    let view = v(best.1.sin(), 0.0, -best.1.cos());
    let side = v(view.z, 0.0, -view.x);
    let centre = v(home.x, hy + 1.5, home.z);
    let lift = |p: Vec3, clear: f32, a: Vec3, b: Vec3| -> Vec3 { v(p.x, p.y.max(ridge(a, b) + clear), p.z) };
    let mut s = Vec::new();

    // The word stands across the view, a little ahead of home, on the flattest strip there. It never faces north
    // (the sun never gets there): looking south it is turned to face east or west instead.
    let (along, back) = if view.z < 0.0 && view.z.abs() >= view.x.abs() { ((1, 0), (0, -1)) } else if view.x >= 0.0 { ((0, 1), (1, 0)) } else { ((0, -1), (-1, 0)) };
    let evening = back == (1, 0);
    let mut spot = (i32::MAX, hx, hz);
    for d in [26, 34, 42, 52] { for sidle in [-16, 0, 16] {
        let (cx, cz) = (hx + back.0 * d + along.0 * sidle, hz + back.1 * d + along.1 * sidle);
        let (ox, oz) = (cx - along.0 * WORD_LEN / 2, cz - along.1 * WORD_LEN / 2);
        let hs: Vec<i32> = (0..WORD_LEN).map(|i| g.ground_y(ox + along.0 * i, oz + along.1 * i)).collect();
        let (lo, hi) = (*hs.iter().min().unwrap_or(&0), *hs.iter().max().unwrap_or(&0));
        let wet = (0..WORD_LEN).step_by(8).filter(|i| g.surface(ox + along.0 * i, oz + along.1 * i).water).count() as i32;
        let trees: i32 = (0..WORD_LEN).step_by(4).map(|i| g.surface(ox + along.0 * i, oz + along.1 * i).canopy as i32).sum();
        let cost = (hi - lo) * 8 + wet * 40 + trees + d / 4;
        if cost < spot.0 { spot = (cost, ox, oz); }
    } }
    let tbase = (0..WORD_LEN).map(|i| g.ground_y(spot.1 + along.0 * i, spot.2 + along.1 * i)).max().unwrap_or(hy as i32).max(sea as i32) + 1;
    let title = Placement { origin: BlockPos::new(spot.1, tbase, spot.2), along, back };

    // 0. The word assembles.
    s.push(title_shot(&title, evening).done());

    // 1. Crane: from the grass at home up to the view.
    let (a, b) = (centre - view * 16.0 + side * 5.0, centre - view * 30.0 + side * 12.0 + Vec3::Y * 22.0);
    s.push(Shot::new("crane", 14.0, Curve::via(lift(a + Vec3::Y, 2.5, a, a), lift((a + b) * 0.5 + Vec3::Y * 4.0, 4.0, a, b), lift(b, 6.0, a, b)),
            Curve::line(centre + view * 20.0, centre + view * 70.0 - Vec3::Y * 4.0), (52.0, 48.0), Sky::day(0.470, 0.492).cloud(0.4).weather(WeatherKind::Fog, 0.10)).frame(0.2).done());

    // 2. Orbit of home at first light.
    let orbit = |ang: f32, r: f32, h: f32| centre + v(ang.sin() * r, h, -ang.cos() * r);
    let a0 = best.1 + 2.4;
    let (o0, o1, o2) = (orbit(a0, 30.0, 9.0), orbit(a0 + 0.35, 30.0, 10.0), orbit(a0 + 0.7, 30.0, 11.0));
    s.push(Shot::new("orbit", 14.0, Curve::via(lift(o0, 5.0, o0, o1), lift(o1, 5.0, o0, o2), lift(o2, 5.0, o1, o2)),
            Curve::hold(centre + Vec3::Y), (50.0, 48.0), Sky::day(0.008, 0.030).cloud(0.3).weather(WeatherKind::Fog, 0.2)).frame(0.18).done());

    // 3. High drone over the land while the afternoon runs down; the law ripple goes out from home.
    let (d0, d1) = (centre - view * 90.0 - side * 30.0 + Vec3::Y * 58.0, centre - view * 40.0 - side * 12.0 + Vec3::Y * 48.0);
    s.push(Shot::new("law", 16.0, Curve::line(lift(d0, 22.0, d0, d1), lift(d1, 22.0, d0, d1)),
            Curve::line(centre + view * 30.0, centre + view * 44.0), (50.0, 50.0), Sky::day(0.36, 0.497).cloud(0.45).wind(3.2, 1.1))
        .frame(0.16).cue(6.0, Ev::Ripple { at: v(home.x, hy + 0.3, home.z), color: GOLD }).cue(6.4, Ev::Tint { grass: 0xF0C060, secs: 5.0 }).done());

    // 4. Low glide across the view.
    let (g0, g1) = (centre + view * 24.0 - side * 34.0, centre + view * 30.0 + side * 10.0);
    s.push(Shot::new("glide", 13.0, Curve::line(lift(g0 + Vec3::Y * 2.0, 3.0, g0, g1), lift(g1 + Vec3::Y * 2.0, 3.0, g0, g1)),
            Curve::line(centre + view * 60.0 + side * 10.0, centre + view * 70.0 + side * 40.0), (54.0, 50.0), Sky::day(0.44, 0.46).cloud(0.3)).frame(0.15).done());

    // 5. Night: the moon over home.
    let moon = v(0.93, 0.0, 0.36).normalize();
    let (n0, n1) = (centre - moon * 34.0 + Vec3::Y * 4.0, centre - moon * 30.0 + moon.cross(Vec3::Y) * 5.0 + Vec3::Y * 5.0);
    s.push(Shot::new("moon", 12.0, Curve::line(lift(n0, 3.0, n0, n1), lift(n1, 3.0, n0, n1)),
            Curve::line(centre + Vec3::Y * 6.0, centre + Vec3::Y * 7.0), (34.0, 31.0), Sky::day(0.531, 0.538).cloud(0.12).moon(0.49, 2.1).wind(0.3, 0.1)).frame(0.2).done());

    // 6. Storm from above the trees.
    let (s0, s1) = (centre + side * 26.0 - view * 14.0 + Vec3::Y * 9.0, centre + side * 18.0 - view * 24.0 + Vec3::Y * 12.0);
    s.push(Shot::new("storm", 13.0, Curve::line(lift(s0, 5.0, s0, s1), lift(s1, 5.0, s0, s1)),
            Curve::hold(centre + view * 24.0 + Vec3::Y * 3.0), (50.0, 46.0), Sky::day(0.484, 0.493).weather(WeatherKind::Storm, 1.0).cloud(0.9).wind(2.6, 1.4).wet(0.8))
        .frame(0.2).cue(3.4, Ev::Bolt { at: centre + view * 40.0 + Vec3::Y * 8.0 }).cue(8.0, Ev::Bolt { at: centre + view * 30.0 - side * 14.0 + Vec3::Y * 8.0 }).done());

    Stage { shots: s, title: Some(title), tower: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_name_stays_in_its_part_of_the_frame_in_every_window() {
        let p = Placement { origin: BlockPos::new(-28, 101, 26), along: (1, 0), back: (0, -1) };
        let shot = title_shot(&p, false); let fit = shot.fit.unwrap();
        for aspect in [16.0 / 9.0, 16.0 / 10.0, 4.0 / 3.0, 21.0 / 9.0] { for room in [[0.33f32, 0.10, 0.96, 0.84], [0.47, 0.10, 0.96, 0.84], [0.06, 0.06, 0.96, 0.50]] { for k in 0..=24 {
            let (pos, yaw, pitch, fov) = fit.camera(k as f32 / 24.0, 50.0, aspect, room);
            let (f, r, up) = ws_render::Camera { pos, yaw, pitch, fov_deg: fov, third_person: false }.basis(); let th = (fov.to_radians() * 0.5).tan();
            assert!((pos - p.centre()).length() < 56.0, "backs into the hills: {}", (pos - p.centre()).length());
            for c in fit.corners { let d = c - pos; let z = d.dot(f); let (x, y) = (0.5 + 0.5 * d.dot(r) / (z * th * aspect), 0.5 - 0.5 * d.dot(up) / (z * th)); assert!(z > 5.0 && x > room[0] - 0.01 && x < room[2] + 0.01 && y > room[1] - 0.01 && y < room[3] + 0.01, "aspect {aspect} room {room:?} step {k}: {x:.3} {y:.3}"); }
            // letters keep their width: the far end is never less than three fifths of the near one
            let (a, b) = ((fit.corners[4] - pos).dot(f), (fit.corners[5] - pos).dot(f)); assert!(a.min(b) / a.max(b) > 0.6, "{}", a.min(b) / a.max(b));
        } } }
    }
    #[test]
    fn curves_start_and_end_where_they_say() {
        let c = Curve::via(v(0.0, 0.0, 0.0), v(5.0, 9.0, 0.0), v(10.0, 0.0, 0.0));
        assert!((c.at(0.0) - v(0.0, 0.0, 0.0)).length() < 1e-5 && (c.at(1.0) - v(10.0, 0.0, 0.0)).length() < 1e-5);
        assert!((c.at(0.5) - v(5.0, 9.0, 0.0)).length() < 1e-4, "via passes through its middle point: {:?}", c.at(0.5));
        let l = Curve::line(v(1.0, 2.0, 3.0), v(3.0, 2.0, 3.0));
        assert!((l.at(0.25) - v(1.5, 2.0, 3.0)).length() < 1e-5);
    }
}
