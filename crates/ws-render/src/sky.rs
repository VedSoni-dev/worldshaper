//! Sky state -> light and colour. Everything the shaders need about time of day and weather is decided here, once per frame.
use crate::hooks::GlobalsData;
use crate::looks::{Look, HOME};
use crate::material::srgb_to_linear;
use glam::Vec3;
use ws_types::{SkyState, WeatherKind};

/// Height of the cloud layer in world metres.
pub const CLOUD_Y: f32 = 236.0;

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub sun_dir: Vec3,
    pub moon_dir: Vec3,
    /// Unit vector to the light that casts shadows.
    pub key_dir: Vec3,
    pub key_color: Vec3,
    /// 0..1 how much of the key light gets through the weather.
    pub key_vis: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub glow: Vec3,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    pub night_floor: f32,
    pub day: f32,
    pub stars: f32,
    pub cloud: f32,
    pub fog_tint: Vec3,
    pub fog_density: f32,
    pub exposure: f32,
    pub overcast: f32,
    /// Multiplier on living greens and the water colour, from the mood.
    pub grass: Vec3,
    pub water: Vec3,
    pub moon_size: f32,
    /// How many moons are up, fractional while one fades in or out.
    pub moons: f32,
    /// 1 = the usual sky, up to 4 = crowded.
    pub star_density: f32,
    /// The moons after the first: direction and size relative to the first.
    pub more_moons: [[f32; 4]; 4],
    /// The biome's art direction, as far as it has arrived.
    pub look: Look,
    /// Low mist after weather and the hour have had their say, 0..1.
    pub mist: f32,
}

fn hex(c: u32) -> Vec3 { Vec3::from(srgb_to_linear(c)) }
fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Biome and law tints are written as the colour the thing should have on screen. These are the home valley's, which the
/// untinted renderer is tuned to: a tint is read as its distance from them.
pub const REF_SKY: u32 = 0xA9C6D8;
pub const REF_FOG: u32 = 0xD9DDCF;
pub const REF_GRASS: u32 = 0x7F9B62;
/// No water colour asked for: the biome's own.
const NO_WATER: Vec3 = Vec3::new(-1.0, -1.0, -1.0);
/// Seconds for the air to settle after a biome border or a new law.
pub const MOOD_TIME: f32 = 2.8;

/// What the biome and the world's laws ask of the air and the sky. The renderer eases towards it (`approach`), so crossing a
/// border or a law taking hold is a change you watch, not a cut. Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood { pub sky: Vec3, pub fog: Vec3, pub grass: Vec3, pub water: Vec3, pub air: f32, pub moon_size: f32, pub moons: f32, pub stars: f32, pub look: Look }

impl Mood {
    /// The same with the look of the biome the player stands in.
    pub fn with(sky: &SkyState, look: Look) -> Mood { Mood { look, ..Mood::of(sky) } }
    pub fn of(sky: &SkyState) -> Mood {
        let or = |c: u32, d: u32| hex(if c & 0xFF_FFFF == 0 { d } else { c });
        Mood { sky: or(sky.sky_tint, REF_SKY), fog: or(sky.fog_tint, REF_FOG), grass: or(sky.grass_tint, REF_GRASS), water: if sky.water_tint & 0xFF_FFFF == 0 { NO_WATER } else { hex(sky.water_tint) },
            air: if sky.fog.is_finite() { sky.fog.clamp(0.0, 12.0) } else { 1.0 }, moon_size: if sky.moon_size.is_finite() { sky.moon_size.clamp(0.2, 6.0) } else { 1.0 }, moons: sky.moons.min(5) as f32,
            stars: if sky.stars.is_finite() { sky.stars.clamp(0.0, 4.0) } else { 1.0 }, look: HOME }
    }
    fn water(&self) -> Vec3 { if self.water.x < 0.0 { self.look.water } else { self.water } }
    /// Move a share `k` of the way to `to` (`k = 1 - exp(-dt / MOOD_TIME)`; 1 = be there now).
    pub fn approach(&mut self, to: &Mood, k: f32) {
        let k = k.clamp(0.0, 1.0);
        self.sky = self.sky.lerp(to.sky, k); self.fog = self.fog.lerp(to.fog, k); self.grass = self.grass.lerp(to.grass, k); 
        self.look.approach(&to.look, k);
        // a law's water colour eases in from the biome's and back to it
        self.water = if to.water.x < 0.0 { if self.water.x < 0.0 { NO_WATER } else { let w = self.water.lerp(self.look.water, k); if k >= 1.0 || (w - self.look.water).abs().max_element() < 0.004 { NO_WATER } else { w } } } else { self.water().lerp(to.water, k) };
        self.air += (to.air - self.air) * k; self.moon_size += (to.moon_size - self.moon_size) * k; self.moons += (to.moons - self.moons) * k; self.stars += (to.stars - self.stars) * k;
    }
}

/// A target colour as a multiplier on what the reference gives. The hue difference is exaggerated by `gain` (authored tints
/// sit close together, and a biome has to be felt) but bends over before it burns; brightness follows to the power `dark`.
fn shift(target: Vec3, reference: u32, gain: f32, dark: f32) -> Vec3 {
    let (a, b) = (target.max(Vec3::splat(1e-4)), hex(reference));
    let l = (LUMA.dot(a) / LUMA.dot(b)).max(1e-3);
    let bend = |x: f32| (0.95 * ((x / l).ln() * gain / 0.95).tanh()).exp();
    let r = a / b;
    Vec3::new(bend(r.x), bend(r.y), bend(r.z)) * brightness(a, b).powf(dark).clamp(0.03, 2.0)
}
/// A biome's grass colour as the multiplier on living greens.
pub(crate) fn grass_shift(tint: u32) -> Vec3 { shift(hex(if tint & 0xFF_FFFF == 0 { REF_GRASS } else { tint }), REF_GRASS, 1.2, 1.0).clamp(Vec3::splat(0.25), Vec3::splat(3.0)) }
/// How bright `a` is beside `b`. A strong colour looks brighter than its luminance says, so the largest channel counts too.
fn brightness(a: Vec3, b: Vec3) -> f32 { ((LUMA.dot(a) / LUMA.dot(b)) * (a.max_element() / b.max_element())).max(1e-6).sqrt() }
/// 0 = the target is a neighbour of the reference (a biome's own blue), 1 = it is another colour altogether (a law's red sky).
fn strangeness(target: Vec3, reference: u32) -> f32 {
    let (a, b) = (target.max(Vec3::splat(1e-4)), hex(reference));
    let l = (LUMA.dot(a) / LUMA.dot(b)).max(1e-3);
    let r = a / b / l;
    sstep(0.30, 1.0, r.x.ln().abs().max(r.y.ln().abs()).max(r.z.ln().abs()))
}
/// Darker or more coloured haze than the valley's means thicker air: 1 = the valley, up to about 2.6.
fn thickness(fog: Vec3) -> f32 {
    let dark = (1.0 - LUMA.dot(fog) / LUMA.dot(hex(REF_FOG))).max(0.0);
    let sat = (1.0 - fog.min_element() / fog.max_element().max(1e-4) - 0.16).max(0.0);
    (1.0 + 2.4 * dark + 1.2 * sat).min(2.6)
}

/// (turn ahead of the first moon, lean off its path, size relative to it) for moons two to five.
/// They keep close company, so a sky of five is a procession and not a scatter.
const MORE_MOONS: [(f32, f32, f32); 4] = [(0.42, 0.08, 0.62), (-0.36, 0.70, 0.44), (0.88, 0.58, 0.80), (-0.78, 0.02, 0.36)];

struct Key { e: f32, zenith: u32, horizon: u32, glow: Vec3, sun: Vec3, sky_amb: Vec3, ground: Vec3 }
/// Keyframes over the sine of the sun's elevation. Colours are painted, not physical: a gouache sky.
const KEYS: [Key; 6] = [
    Key { e: -0.30, zenith: 0x060A1C, horizon: 0x121A38, glow: Vec3::new(0.0, 0.0, 0.0), sun: Vec3::new(0.0, 0.0, 0.0), sky_amb: Vec3::new(0.044, 0.064, 0.130), ground: Vec3::new(0.020, 0.023, 0.036) },
    Key { e: -0.10, zenith: 0x161E4A, horizon: 0x6A4E80, glow: Vec3::new(0.55, 0.20, 0.16), sun: Vec3::new(0.0, 0.0, 0.0), sky_amb: Vec3::new(0.090, 0.088, 0.185), ground: Vec3::new(0.040, 0.032, 0.042) },
    Key { e: 0.00, zenith: 0x33498E, horizon: 0xF09868, glow: Vec3::new(1.60, 0.62, 0.22), sun: Vec3::new(2.05, 1.02, 0.50), sky_amb: Vec3::new(0.42, 0.37, 0.52), ground: Vec3::new(0.24, 0.16, 0.12) },
    Key { e: 0.14, zenith: 0x4672BC, horizon: 0xF6C993, glow: Vec3::new(1.20, 0.72, 0.36), sun: Vec3::new(2.35, 1.58, 0.92), sky_amb: Vec3::new(0.38, 0.43, 0.66), ground: Vec3::new(0.24, 0.18, 0.12) },
    Key { e: 0.34, zenith: 0x437FD0, horizon: 0xCFE2EE, glow: Vec3::new(0.70, 0.60, 0.42), sun: Vec3::new(2.95, 2.45, 1.72), sky_amb: Vec3::new(0.35, 0.44, 0.67), ground: Vec3::new(0.24, 0.20, 0.14) },
    Key { e: 1.00, zenith: 0x3C7AD2, horizon: 0xBEDCF0, glow: Vec3::new(0.55, 0.52, 0.42), sun: Vec3::new(2.70, 2.50, 2.14), sky_amb: Vec3::new(0.36, 0.45, 0.67), ground: Vec3::new(0.24, 0.205, 0.15) },
];

/// Direction to the sun for a time of day (0 sunrise, 0.25 noon, 0.5 sunset). Rises in the east (+X), leans south.
pub fn sun_direction(time: f32) -> Vec3 { let a = time * std::f32::consts::TAU; Vec3::new(a.cos(), a.sin(), 0.28).normalize() }

/// Round a direction to 0.1 degree steps so shadow maps do not crawl every frame.
fn quantize(d: Vec3) -> Vec3 {
    let az = d.z.atan2(d.x); let el = d.y.clamp(-1.0, 1.0).asin();
    let q = 0.1f32.to_radians();
    let (az, el) = ((az / q).round() * q, (el / q).round() * q);
    Vec3::new(az.cos() * el.cos(), el.sin(), az.sin() * el.cos())
}

/// The environment for a sky state with its mood already arrived.
pub fn env(sky: &SkyState) -> Env { env_mood(sky, &Mood::of(sky)) }

pub fn env_mood(sky: &SkyState, m: &Mood) -> Env {
    let sun = sun_direction(sky.time);
    let a = sky.time * std::f32::consts::TAU;
    let moon = Vec3::new(-(a + 0.25).cos(), -(a + 0.25).sin(), 0.36).normalize();
    let e = sun.y;
    let (mut i, mut t) = (0, 0.0);
    if e <= KEYS[0].e { i = 0; t = 0.0; } else if e >= KEYS[5].e { i = 4; t = 1.0; } else {
        for k in 0..5 { if e >= KEYS[k].e && e < KEYS[k + 1].e { i = k; t = (e - KEYS[k].e) / (KEYS[k + 1].e - KEYS[k].e); } }
    }
    let (k0, k1) = (&KEYS[i], &KEYS[i + 1]);
    let mut zenith = hex(k0.zenith).lerp(hex(k1.zenith), t);
    let mut horizon = hex(k0.horizon).lerp(hex(k1.horizon), t);
    let mut glow = k0.glow.lerp(k1.glow, t);
    let mut sun_col = k0.sun.lerp(k1.sun, t);
    let mut amb_sky = k0.sky_amb.lerp(k1.sky_amb, t);
    let mut amb_ground = k0.ground.lerp(k1.ground, t);
    let day = sstep(-0.12, 0.22, e);
    // Sky colours are written as they should appear on screen; lift them so the exposure used for lit ground lands them there.
    let gain = 2.3;
    zenith *= gain; horizon *= gain; glow *= 1.6;
    amb_sky *= 1.3; amb_ground *= 1.3;

    // Weather greys the sky and takes the sun away.
    let s = sky.weather_strength.clamp(0.0, 1.0);
    let (overcast, dens) = match sky.weather {
        WeatherKind::Clear => (0.0, 0.0017),
        WeatherKind::Cloudy => (0.55 * s, 0.0026),
        WeatherKind::Rain => (0.80 * s, 0.0017 + 0.0040 * s),
        WeatherKind::Storm => (0.95 * s, 0.0017 + 0.0085 * s),
        WeatherKind::Snow => (0.75 * s, 0.0017 + 0.0060 * s),
        WeatherKind::Fog => (0.50 * s, 0.0017 + 0.0170 * s),
        WeatherKind::Ash => (0.85 * s, 0.0017 + 0.0080 * s),
    };
    // how much thicker than clear air the weather has made it
    let dens_extra = (dens - 0.0017f32).max(0.0) * m.air;
    let grey_l = (zenith.dot(Vec3::new(0.2126, 0.7152, 0.0722)) * 0.6 + horizon.dot(Vec3::new(0.2126, 0.7152, 0.0722)) * 0.5).max(0.004);
    let mut grey = Vec3::new(0.80, 0.84, 0.92) * grey_l;
    if sky.weather == WeatherKind::Ash { grey = Vec3::new(0.95, 0.74, 0.58) * grey_l; }
    // A storm is not a pale overcast: the sky goes to dark slate and the land under it dims with it.
    let gloom = if sky.weather == WeatherKind::Storm { overcast } else { 0.0 };
    let lum = 0.07 + 0.93 * day;
    zenith = zenith.lerp(grey * 0.85, overcast).lerp(Vec3::new(0.085, 0.105, 0.145) * lum, gloom);
    horizon = horizon.lerp(grey * 1.15, overcast * 0.9).lerp(Vec3::new(0.30, 0.34, 0.40) * lum, gloom);
    glow *= 1.0 - overcast * 0.9;
    amb_sky = amb_sky.lerp(Vec3::splat(amb_sky.dot(Vec3::splat(1.0 / 3.0))) * Vec3::new(0.95, 1.0, 1.08), overcast * 0.8) * (1.0 + 0.25 * overcast * day) * (1.0 - 0.5 * gloom);
    amb_ground *= 1.0 - 0.35 * overcast;
    let key_vis = 1.0 - 0.88 * overcast;

    // The mood: the zenith takes the sky's shift, the horizon leans to the haze's, and the light takes some of both.
    let sky_k = shift(m.sky, REF_SKY, 3.0, 1.5);
    let fog_k = shift(m.fog, REF_FOG, 2.5, 1.0);
    let haze_k = sky_k.lerp(fog_k, 0.6);
    let grass_k = shift(m.grass, REF_GRASS, 1.2, 1.0).clamp(Vec3::splat(0.25), Vec3::splat(3.0));
    // A sky tint far from the valley's blue (a law's red sky) cannot be reached by nudging blue: there the sky becomes
    // the asked colour itself, deeper overhead and paler at the horizon, at the brightness the hour gives.
    let strange = strangeness(m.sky, REF_SKY);
    let hue = { let a = m.sky.max(Vec3::splat(1e-4)); a / LUMA.dot(a) };
    let deep = { let d = hue * hue; d / LUMA.dot(d) };
    let bright = brightness(m.sky, hex(REF_SKY)).powf(1.5).clamp(0.03, 2.0);
    zenith = (zenith * sky_k).lerp(deep * (LUMA.dot(zenith) * bright), strange);
    horizon = (horizon * haze_k).lerp(hue.lerp(Vec3::ONE, 0.3) * (LUMA.dot(horizon) * bright), strange * 0.85);
    glow *= haze_k.lerp(Vec3::ONE, 0.5);
    amb_sky *= sky_k.lerp(Vec3::ONE, 0.35 - 0.2 * strange);
    amb_ground *= grass_k.lerp(Vec3::ONE, 0.65) * haze_k.lerp(Vec3::ONE, 0.6);
    sun_col *= sky_k.lerp(Vec3::ONE, 0.6);

    // The biome's own light, on top of whatever tints ask for.
    let look = &m.look;
    sun_col *= look.light; amb_sky *= look.shade; amb_ground *= look.shade.lerp(look.light, 0.5);
    glow *= look.light.lerp(Vec3::ONE, 0.3);

    // Key light: the sun while it is up, then the moon. Both are faint at the hand-over, so the switch does not pop.
    let moon_up = sstep(-0.02, 0.16, moon.y);
    let phase_light = 0.35 + 0.65 * (0.5 - 0.5 * (sky.moon_phase * std::f32::consts::TAU).cos());
    // no moon leaves starlight; more moons add a little each
    let moon_n = if m.moons < 1.0 { 0.22 + 0.78 * m.moons.max(0.0) } else { 1.0 + 0.28 * (m.moons - 1.0) };
    let moon_col = Vec3::new(0.34, 0.44, 0.78) * 0.34 * phase_light * moon_up * sstep(-0.07, -0.22, e) * m.moon_size.clamp(0.3, 4.0).sqrt() * moon_n * sky_k.lerp(Vec3::ONE, 0.6) * look.shade.lerp(Vec3::ONE, 0.4);
    // the sun counts from just below the horizon: the first minute of a day is already warm and readable
    let use_sun = e > -0.07;
    let (mut key_dir, key_color) = if use_sun { (sun, sun_col * sstep(-0.07, 0.035, e)) } else { (moon, moon_col) };
    key_dir = Vec3::new(key_dir.x, key_dir.y.max(0.14), key_dir.z).normalize();
    key_dir = quantize(key_dir);

    let night = 1.0 - day;
    // a sky that a law has made near black shows its stars by day
    // (not underground: a dark cave biome's sky tint is not a sky the player can see)
    let cave = sky.in_cave.clamp(0.0, 1.0);
    let void = sstep(0.30, 0.06, bright) * (1.0 - cave);
    let stars = night.max(void) * m.stars.min(1.6) * (1.0 - overcast);
    // Haze is the horizon's colour (which already leans to the biome's fog), a touch bluer and deeper.
    let mut fog_tint = (fog_k / haze_k).clamp(Vec3::splat(0.5), Vec3::splat(2.0)) * Vec3::new(0.84, 0.92, 1.0) * 0.94;
    let mut fog_density = (0.0017 * thickness(m.fog) + (dens - 0.0017)) * m.air;
    if sky.underwater {
        fog_tint = m.water() * Vec3::new(0.91, 0.86, 0.92) * (0.6 + 1.9 * day) / horizon.max_element().max(0.05);
        fog_density = 0.075;
    } else if cave > 0.0 {
        // Underground the haze must not glow with sky colour: it goes nearly dark, unless the biome's fog is a colour
        // of its own (a glowing grotto), which then fills the dark.
        let hz = horizon.max_element().max(0.02);
        let glowing = sstep(0.22, 0.45, 1.0 - m.fog.min_element() / m.fog.max_element().max(1e-4));
        let own = m.fog / m.fog.max_element().max(1e-4) * (0.030 + 0.12 * LUMA.dot(m.fog)) / hz;
        fog_tint = fog_tint.lerp((fog_tint * 0.042).lerp(own.min(Vec3::splat(4.0)), glowing), cave);
        fog_density += 0.006 * cave;
    }
    // the eye opens up a little when the sun is on the horizon
    let low = 1.0 - sstep(0.0, 0.24, e.abs());
    let exposure = 0.40 * (1.0 + 1.6 * night * (1.0 - cave * 0.3)) * (1.0 + 0.9 * cave * day) * (1.0 + 0.3 * overcast * day * (1.0 - gloom)) * (1.0 + 0.16 * low * day) * (1.0 - 0.22 * (dens_extra / (dens_extra + 0.004)) * day)
        // a pale land (salt, snow, glass) is looked at through narrowed eyes by day; at night they open again
        * (1.0 + (look.exposure - 1.0) * (0.35 + 0.65 * day.max(cave)));
    // mist gathers in the cool hours and after rain, and burns off by noon
    let cool = 1.0 - sstep(0.05, 0.65, e) * 0.86;
    let mist = if sky.underwater { 0.0 } else { (look.mist * cool * m.air.min(3.0) * (1.0 - 0.6 * overcast * (1.0 - look.mist)) + sky.wetness.clamp(0.0, 1.0) * 0.10 * cool + if sky.weather == WeatherKind::Fog { 0.5 * s } else { 0.0 }).clamp(0.0, 1.6) };
    Env { sun_dir: sun, moon_dir: moon, key_dir, key_color, key_vis, zenith, horizon, glow, ambient_sky: amb_sky, ambient_ground: amb_ground, night_floor: 0.014 + 0.020 * night + 0.11 * cave * (1.0 - night * 0.45), day,
        stars, look: *look, mist, cloud: ((sky.cloud.clamp(0.0, 1.0) + look.cloud).clamp(0.0, 1.0) * (1.0 - overcast) + overcast * 0.92).clamp(0.0, 1.0), fog_tint, fog_density, exposure, overcast,
        grass: grass_k, water: m.water(), moon_size: m.moon_size, moons: m.moons, star_density: m.stars,
        more_moons: MORE_MOONS.map(|(turn, lean, size)| { let b = a + 0.25 + turn; let d = Vec3::new(-b.cos(), -b.sin(), lean).normalize(); [d.x, d.y, d.z, size] }) }
}

impl Env {
    /// Copy the environment into the uniform block. Camera fields are filled by the caller.
    pub fn write(&self, sky: &SkyState, g: &mut GlobalsData) {
        g.key_dir = self.key_dir.extend(self.key_vis).into();
        g.key_color = self.key_color.extend(1.0).into();
        g.sun_dir = self.sun_dir.extend(self.sun_dir.y).into();
        g.moon_dir = self.moon_dir.extend(sky.moon_phase).into();
        g.sky_zenith = self.zenith.extend(self.stars).into();
        g.sky_horizon = self.horizon.extend(self.cloud).into();
        g.sky_glow = self.glow.extend(self.moon_size).into();
        g.ambient_sky = self.ambient_sky.extend(self.day).into();
        g.ambient_ground = self.ambient_ground.extend(self.night_floor).into();
        g.block_light = [1.0, 0.62, 0.30, 2.7];
        g.fog_color = self.fog_tint.extend(self.fog_density).into();
        let precip = match sky.weather { WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow | WeatherKind::Ash => sky.weather_strength.clamp(0.0, 1.0), _ => 0.0 };
        g.weather = [sky.wetness.clamp(0.0, 1.0), sky.snow.clamp(0.0, 1.0), precip, sky.lightning.clamp(0.0, 1.0)];
        g.grass_tint = self.grass.extend(1.0).into();
        g.water_tint = self.water.extend(1.0).into();
        g.sky_fx = [self.moons, self.star_density, sky.time.rem_euclid(1.0) * std::f32::consts::TAU, 0.0];
        g.moons = self.more_moons;
        let l = &self.look;
        g.grade_lo = l.lows.extend(l.contrast * 1.13).into();
        g.grade_hi = l.highs.extend(l.saturation).into();
        g.air = [self.mist, 0.0, 3.0, l.shafts * (1.0 - 0.8 * self.overcast) * (1.0 - 0.35 * sstep(0.45, 0.95, self.sun_dir.y))];
        // aurora belongs to the dead of night
        g.mote = [l.motes as u8 as f32, l.mote_n, l.aurora * sstep(-0.12, -0.35, self.sun_dir.y), l.streaks];
        g.mote_color = l.mote_color.extend(0.0).into();
        g.bloom = l.bloom_color.extend(l.bloom).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn day_is_bright_night_is_dim_and_never_black() {
        let at = |time: f32| env(&SkyState { time, ..SkyState::default() });
        let (noon, dusk, night) = (at(0.25), at(0.5), at(0.75));
        assert!(noon.key_color.max_element() > 2.0 && noon.day > 0.99);
        assert!(night.key_color.max_element() < 0.45 && night.key_color.max_element() > 0.01, "moonlight exists: {:?}", night.key_color);
        assert!(night.ambient_sky.max_element() > 0.02 && night.night_floor > 0.02);
        assert!(dusk.horizon.x > dusk.horizon.z * 1.5, "sunset horizon is warm: {:?}", dusk.horizon);
        assert!(noon.zenith.z > noon.zenith.x * 2.0, "noon zenith is blue");
        assert!(night.stars > 0.9 && noon.stars < 0.01);
        for t in 0..200 { let e = at(t as f32 / 200.0); assert!(e.key_dir.y > 0.1 && (e.key_dir.length() - 1.0).abs() < 1e-3); assert!(e.key_color.min_element() >= 0.0); }
    }
    #[test]
    fn light_has_no_jump_through_the_day() {
        // A real discontinuity keeps its size however fine the steps; a steep but continuous dawn shrinks with them.
        const N: usize = 20_000;
        let mut prev = env(&SkyState { time: (N - 1) as f32 / N as f32, ..SkyState::default() });
        for t in 0..N {
            let e = env(&SkyState { time: t as f32 / N as f32, ..SkyState::default() });
            assert!((e.key_color - prev.key_color).abs().max_element() < 0.02, "key colour jump at {t}");
            assert!((e.horizon - prev.horizon).abs().max_element() < 0.012, "horizon jump at {t}");
            assert!((e.ambient_sky - prev.ambient_sky).abs().max_element() < 0.004, "ambient jump at {t}");
            assert!((e.exposure - prev.exposure).abs() < 0.004, "exposure jump at {t}");
            prev = e;
        }
    }
    #[test]
    fn the_home_valley_tints_change_nothing() {
        for time in [0.02f32, 0.25, 0.5, 0.75] {
            let plain = env(&SkyState { time, ..SkyState::default() });
            let home = env(&SkyState { time, sky_tint: REF_SKY, fog_tint: REF_FOG, grass_tint: REF_GRASS, ..SkyState::default() });
            assert!((plain.zenith - home.zenith).abs().max_element() < 1e-4 && (plain.horizon - home.horizon).abs().max_element() < 1e-4);
            assert!((plain.key_color - home.key_color).abs().max_element() < 1e-4 && (plain.fog_density - home.fog_density).abs() < 1e-6);
            assert!((home.grass - Vec3::ONE).abs().max_element() < 1e-4, "{:?}", home.grass);
        }
    }
    #[test]
    fn tints_move_the_sky_the_way_they_say_and_stay_bounded() {
        let noon = |sky_tint: u32, fog_tint: u32, grass_tint: u32| env(&SkyState { time: 0.25, sky_tint, fog_tint, grass_tint, ..SkyState::default() });
        let plain = noon(0, 0, 0);
        // a redder target reddens zenith and light, a darker one darkens them
        let red = noon(0xC8402C, 0, 0);
        assert!(red.zenith.x > red.zenith.z * 3.0 && red.zenith.x > red.zenith.y * 3.0, "{:?}", red.zenith);
        assert!(red.key_color.x / red.key_color.z > plain.key_color.x / plain.key_color.z * 1.3);
        let dark = noon(0x55636C, 0, 0);
        assert!(dark.zenith.max_element() < plain.zenith.max_element() * 0.4 && dark.key_color.max_element() < plain.key_color.max_element());
        // a small authored difference is exaggerated but keeps its direction: pinehold's sky is a little darker and bluer
        let pine = noon(0x9DB9CC, 0xC5D2CE, 0x6C8A66);
        assert!(pine.zenith.z / pine.zenith.x > plain.zenith.z / plain.zenith.x * 1.02 && pine.zenith.z < plain.zenith.z);
        assert!(pine.grass.y < 1.0 && pine.grass.y > 0.5);
        // dark or coloured haze is thick air; pale haze is the valley's air
        assert!(noon(0, 0xA9B4AC, 0).fog_density > plain.fog_density * 1.6 && noon(0, 0x8FC0B4, 0).fog_density > plain.fog_density * 1.6);
        assert!((noon(0, 0xEFE8DE, 0).fog_density - plain.fog_density).abs() < plain.fog_density * 0.2);
        // nothing a law can write breaks the light
        for c in [0x000001u32, 0x010101, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x101018] { for time in [0.0f32, 0.25, 0.5, 0.75] {
            let e = env(&SkyState { time, sky_tint: c, fog_tint: c, grass_tint: c, water_tint: c, moon_size: 99.0, moons: 200, stars: 1.0e9, fog: f32::NAN, ..SkyState::default() });
            for v in [e.zenith, e.horizon, e.key_color, e.ambient_sky, e.ambient_ground, e.fog_tint, e.grass, e.glow] { assert!(v.is_finite() && v.min_element() >= 0.0 && v.max_element() < 40.0, "{c:06X} at {time}: {v:?}"); }
            assert!(e.fog_density.is_finite() && e.exposure.is_finite() && e.moons <= 5.0 && e.moon_size <= 6.0 && e.star_density <= 4.0);
        } }
    }
    #[test]
    fn a_cave_is_dark_unless_its_fog_glows() {
        let cave = |fog_tint: u32| { let e = env(&SkyState { time: 0.25, in_cave: 1.0, fog_tint, ..SkyState::default() }); e.fog_tint * e.horizon };
        let (plain, grotto) = (cave(0), cave(0x9FD8C4));
        assert!(plain.max_element() < 0.12, "{plain:?}");
        assert!(grotto.y > plain.y * 1.5 && grotto.y > grotto.x * 1.5, "a lumen grotto fills the dark with its green: {grotto:?} against {plain:?}");
    }
    #[test]
    fn moods_arrive_smoothly_and_moons_add_light() {
        let from = Mood::of(&SkyState::default());
        let to = Mood::of(&SkyState { sky_tint: 0xC8402C, grass_tint: 0x9A60D0, moons: 5, moon_size: 3.0, stars: 4.0, fog: 3.0, ..SkyState::default() });
        let mut m = from;
        let k = 1.0 - (-(1.0f32 / 60.0) / MOOD_TIME).exp();
        let mut prev = m;
        for frame in 0..(60.0 * MOOD_TIME * 6.0) as usize {
            m.approach(&to, k);
            assert!((m.sky - prev.sky).abs().max_element() < 0.012 && (m.moons - prev.moons).abs() < 0.03, "a step too big to be smooth at frame {frame}");
            prev = m;
        }
        assert!((m.sky - to.sky).abs().max_element() < 0.01 && (m.moons - 5.0).abs() < 0.02 && (m.stars - 4.0).abs() < 0.02);
        let mut cut = from; cut.approach(&to, 1.0);
        assert_eq!(cut, to);
        let night = |moons: u8| env(&SkyState { time: 0.75, moons, moon_phase: 0.5, ..SkyState::default() }).key_color.max_element();
        assert!(night(0) < night(1) * 0.4 && night(0) > 0.0 && night(5) > night(1) * 1.5 && night(5) < night(1) * 3.0);
        let e = env(&SkyState { time: 0.75, moons: 5, ..SkyState::default() });
        for m in e.more_moons { assert!((Vec3::new(m[0], m[1], m[2]).length() - 1.0).abs() < 1e-3 && m[3] > 0.2 && m[3] < 1.0); }
    }
    #[test]
    fn storms_dim_the_sun() {
        let clear = env(&SkyState { time: 0.25, ..SkyState::default() });
        let storm = env(&SkyState { time: 0.25, weather: WeatherKind::Storm, weather_strength: 1.0, ..SkyState::default() });
        assert!(storm.key_vis < 0.25 && clear.key_vis > 0.99 && storm.fog_density > clear.fog_density * 3.0);
        assert!(storm.zenith.max_element() < clear.zenith.max_element() * 0.25 && storm.horizon.max_element() < 0.5, "storm sky is dark: {:?} {:?}", storm.zenith, storm.horizon);
        assert!(storm.exposure <= clear.exposure * 1.03);
    }
}
