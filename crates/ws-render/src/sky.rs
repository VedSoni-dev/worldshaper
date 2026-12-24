//! Sky state -> light and colour. Everything the shaders need about time of day and weather is decided here, once per frame.
use crate::hooks::GlobalsData;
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
}

fn hex(c: u32) -> Vec3 { Vec3::from(srgb_to_linear(c)) }
fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn tint_or_white(c: u32) -> Vec3 { if c & 0xFF_FFFF == 0 { Vec3::ONE } else { hex(c) } }

struct Key { e: f32, zenith: u32, horizon: u32, glow: Vec3, sun: Vec3, sky_amb: Vec3, ground: Vec3 }
/// Keyframes over the sine of the sun's elevation. Colours are painted, not physical: a gouache sky.
const KEYS: [Key; 6] = [
    Key { e: -0.30, zenith: 0x060A1C, horizon: 0x121A38, glow: Vec3::new(0.0, 0.0, 0.0), sun: Vec3::new(0.0, 0.0, 0.0), sky_amb: Vec3::new(0.030, 0.042, 0.085), ground: Vec3::new(0.012, 0.014, 0.022) },
    Key { e: -0.10, zenith: 0x161E4A, horizon: 0x6A4E80, glow: Vec3::new(0.55, 0.20, 0.16), sun: Vec3::new(0.0, 0.0, 0.0), sky_amb: Vec3::new(0.085, 0.085, 0.17), ground: Vec3::new(0.035, 0.030, 0.040) },
    Key { e: 0.00, zenith: 0x33498E, horizon: 0xF09868, glow: Vec3::new(1.60, 0.62, 0.22), sun: Vec3::new(2.05, 1.02, 0.50), sky_amb: Vec3::new(0.30, 0.27, 0.38), ground: Vec3::new(0.17, 0.115, 0.085) },
    Key { e: 0.14, zenith: 0x4672BC, horizon: 0xF6C993, glow: Vec3::new(1.20, 0.72, 0.36), sun: Vec3::new(2.35, 1.58, 0.92), sky_amb: Vec3::new(0.33, 0.39, 0.60), ground: Vec3::new(0.22, 0.17, 0.12) },
    Key { e: 0.34, zenith: 0x437FD0, horizon: 0xCFE2EE, glow: Vec3::new(0.70, 0.60, 0.42), sun: Vec3::new(2.60, 2.30, 1.82), sky_amb: Vec3::new(0.40, 0.50, 0.72), ground: Vec3::new(0.26, 0.225, 0.18) },
    Key { e: 1.00, zenith: 0x3C7AD2, horizon: 0xBEDCF0, glow: Vec3::new(0.55, 0.52, 0.42), sun: Vec3::new(2.70, 2.50, 2.14), sky_amb: Vec3::new(0.42, 0.52, 0.74), ground: Vec3::new(0.27, 0.235, 0.19) },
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

pub fn env(sky: &SkyState) -> Env {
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
        WeatherKind::Clear => (0.0, 0.0022),
        WeatherKind::Cloudy => (0.55 * s, 0.0026),
        WeatherKind::Rain => (0.80 * s, 0.0022 + 0.0040 * s),
        WeatherKind::Storm => (0.95 * s, 0.0022 + 0.0085 * s),
        WeatherKind::Snow => (0.75 * s, 0.0022 + 0.0060 * s),
        WeatherKind::Fog => (0.50 * s, 0.0022 + 0.0170 * s),
        WeatherKind::Ash => (0.85 * s, 0.0022 + 0.0080 * s),
    };
    // how much thicker than clear air the weather has made it
    let dens_extra = (dens - 0.0022f32).max(0.0) * sky.fog.max(0.0);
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

    let tint = tint_or_white(sky.sky_tint);
    zenith *= tint; horizon *= tint; amb_sky *= tint.lerp(Vec3::ONE, 0.5);

    // Key light: the sun while it is up, then the moon. Both are faint at the hand-over, so the switch does not pop.
    let moon_up = sstep(-0.02, 0.16, moon.y);
    let phase_light = 0.35 + 0.65 * (0.5 - 0.5 * (sky.moon_phase * std::f32::consts::TAU).cos());
    let moon_col = Vec3::new(0.34, 0.44, 0.78) * 0.34 * phase_light * moon_up * sstep(-0.07, -0.22, e) * sky.moon_size.clamp(0.3, 3.0).sqrt();
    // the sun counts from just below the horizon: the first minute of a day is already warm and readable
    let use_sun = e > -0.07;
    let (mut key_dir, key_color) = if use_sun { (sun, sun_col * sstep(-0.07, 0.035, e)) } else { (moon, moon_col) };
    key_dir = Vec3::new(key_dir.x, key_dir.y.max(0.14), key_dir.z).normalize();
    key_dir = quantize(key_dir);
    sun_col *= 1.0;
    let _ = sun_col;

    let night = 1.0 - day;
    let stars = night * sky.stars.clamp(0.0, 2.0) * (1.0 - overcast);
    let cave = sky.in_cave.clamp(0.0, 1.0);
    let mut fog_tint = tint_or_white(sky.fog_tint);
    let mut fog_density = dens * sky.fog.max(0.0);
    if sky.underwater {
        let w = if sky.water_tint & 0xFF_FFFF != 0 { hex(sky.water_tint) } else { Vec3::new(0.10, 0.36, 0.46) };
        fog_tint = w * (0.6 + 1.9 * day) / horizon.max_element().max(0.05);
        fog_density = 0.075;
    } else {
        // Haze is a touch bluer and deeper than the horizon itself; in caves it must not glow with sky colour.
        fog_tint *= Vec3::new(0.84, 0.92, 1.0) * 0.94 * (1.0 - 0.93 * cave);
    }
    // the eye opens up a little when the sun is on the horizon
    let low = 1.0 - sstep(0.0, 0.24, e.abs());
    let exposure = 0.40 * (1.0 + 1.6 * night * (1.0 - cave * 0.3)) * (1.0 + 0.9 * cave * day) * (1.0 + 0.3 * overcast * day * (1.0 - gloom)) * (1.0 + 0.16 * low * day) * (1.0 - 0.22 * (dens_extra / (dens_extra + 0.004)) * day);
    Env { sun_dir: sun, moon_dir: moon, key_dir, key_color, key_vis, zenith, horizon, glow, ambient_sky: amb_sky, ambient_ground: amb_ground, night_floor: 0.012 + 0.018 * night, day,
        stars, cloud: (sky.cloud.clamp(0.0, 1.0) * (1.0 - overcast) + overcast * 0.92).clamp(0.0, 1.0), fog_tint, fog_density, exposure, overcast }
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
        g.sky_glow = self.glow.extend(sky.moon_size.clamp(0.2, 4.0)).into();
        g.ambient_sky = self.ambient_sky.extend(self.day).into();
        g.ambient_ground = self.ambient_ground.extend(self.night_floor).into();
        g.block_light = [1.0, 0.70, 0.40, 1.55];
        g.fog_color = self.fog_tint.extend(self.fog_density).into();
        let precip = match sky.weather { WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow | WeatherKind::Ash => sky.weather_strength.clamp(0.0, 1.0), _ => 0.0 };
        g.weather = [sky.wetness.clamp(0.0, 1.0), sky.snow.clamp(0.0, 1.0), precip, sky.lightning.clamp(0.0, 1.0)];
        let gt = tint_or_white(sky.grass_tint);
        g.grass_tint = gt.extend(if sky.grass_tint & 0xFF_FFFF == 0 { 0.0 } else { 1.0 }).into();
        let wt = if sky.water_tint & 0xFF_FFFF == 0 { Vec3::new(0.11, 0.42, 0.50) } else { hex(sky.water_tint) };
        g.water_tint = wt.extend(1.0).into();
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
        assert!(night.key_color.max_element() < 0.4 && night.key_color.max_element() > 0.01, "moonlight exists: {:?}", night.key_color);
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
    fn storms_dim_the_sun() {
        let clear = env(&SkyState { time: 0.25, ..SkyState::default() });
        let storm = env(&SkyState { time: 0.25, weather: WeatherKind::Storm, weather_strength: 1.0, ..SkyState::default() });
        assert!(storm.key_vis < 0.25 && clear.key_vis > 0.99 && storm.fog_density > clear.fog_density * 3.0);
        assert!(storm.zenith.max_element() < clear.zenith.max_element() * 0.25 && storm.horizon.max_element() < 0.5, "storm sky is dark: {:?} {:?}", storm.zenith, storm.horizon);
        assert!(storm.exposure <= clear.exposure * 1.03);
    }
}
