//! Day and night, weather, seasons, sky. Integer state only; everything is driven by ticks, settings and dials.
use crate::world::World;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use ws_types::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimeState {
    /// Ticks since sunrise inside the current day (0..day_len).
    pub clock: u32,
    /// Length of the lit half and of the dark half in ticks, after the DayLength / NightLength dials.
    pub day_half: u32, pub night_half: u32,
    pub day: u32,
    /// Broad phase right now: Dawn, Day, Dusk or Night.
    pub phase: Phase,
    /// 0..=15 multiplier for sky light (time of day and weather).
    pub sky_light: u8,
    pub weather: WeatherKind,
    pub weather_left: u32,
    /// 0..=100
    pub weather_strength: u8,
    /// 0..=1000: how wet the ground is.
    pub wetness: u16,
    /// 0..=1000: snow cover.
    pub snow: u16,
    /// 0 spring, 1 summer, 2 autumn, 3 winter.
    pub season: u8,
    /// 0..=100, 50 = mild. Season and the Warmth dial.
    pub warmth: u8,
    /// Ticks left of the current lightning flash.
    pub lightning: u8,
    /// World ticks that pass per sim tick (1, or more while the player sleeps). Growth should scale with it.
    pub lapse: u32,
    pub wind: [i8; 2],
    pub cloud: u8,
    /// 0..=1000 smoothed "how far underground is the player" for the renderer.
    pub cave: u16,
    /// Ticks of this night so far, and how many of them the player was awake under the open sky.
    pub night_ticks: u32, pub night_out: u32,
}
impl Default for TimeState {
    fn default() -> Self { TimeState { clock: 0, day_half: 12_000, night_half: 12_000, day: 0, phase: Phase::Dawn, sky_light: 15, weather: WeatherKind::Clear, weather_left: 3600, weather_strength: 0, wetness: 0, snow: 0, season: 0, warmth: 55, lightning: 0, lapse: 1, wind: [40, 10], cloud: 30, cave: 0, night_ticks: 0, night_out: 0 } }
}

/// Points of the day at which `EventKind::DayPhase` fires, as per-mille of the cycle (0 = sunrise, 500 = sunset).
const MARKS: [(u32, Phase); 7] = [(0, Phase::Dawn), (50, Phase::Day), (250, Phase::Noon), (500, Phase::Dusk), (550, Phase::Night), (580, Phase::Moonrise), (750, Phase::Midnight)];

impl TimeState {
    pub fn day_len(&self) -> u32 { self.day_half + self.night_half }
    /// 0..1000 through the cycle: 0 sunrise, 250 noon, 500 sunset, 750 midnight (independent of the dials).
    pub fn permille(&self) -> u32 {
        if self.clock < self.day_half { self.clock * 500 / self.day_half.max(1) } else { 500 + (self.clock - self.day_half).min(self.night_half) * 500 / self.night_half.max(1) }
    }
    /// 0..1 from sunrise, as `SkyState::time`.
    pub fn time(&self) -> f32 { self.permille() as f32 / 1000.0 }
    pub fn is_night(&self) -> bool { let p = self.permille(); (550..970).contains(&p) }
    fn broad(p: u32) -> Phase { if !(50..970).contains(&p) { Phase::Dawn } else if p < 450 { Phase::Day } else if p < 550 { Phase::Dusk } else { Phase::Night } }
    /// True for the fine-grained phases too (Noon, Midnight, Moonrise hold for 3% of the cycle).
    pub fn is_phase(&self, ph: Phase) -> bool {
        let p = self.permille();
        match ph { Phase::Noon => (250..280).contains(&p), Phase::Midnight => (750..780).contains(&p), Phase::Moonrise => (580..610).contains(&p), _ => self.phase == ph }
    }
    fn daylight(p: u32) -> u32 { // 4 (night) ..= 15 (day), linear ramps at dusk and dawn
        if (40..460).contains(&p) { 15 } else if (460..560).contains(&p) { 15 - (p - 460) * 11 / 100 } else if (560..940).contains(&p) { 4 } else { let q = if p >= 940 { p - 940 } else { p + 60 }; 4 + q * 11 / 100 }
    }
}

fn season_warmth(season: u8) -> u32 { [55, 75, 45, 20][(season & 3) as usize] }

/// Start-of-world values that depend on settings.
pub fn init(w: &mut World) { refresh_lengths(w);
    // a new world wakes a little after sunrise: the sun is up, the light is full and warm, the shadows long
    w.time.clock = w.time.day_len() * 45 / 1000;
    let p = w.time.permille(); w.time.phase = TimeState::broad(p); w.time.sky_light = TimeState::daylight(p) as u8; w.time.warmth = season_warmth(0) as u8; }

fn refresh_lengths(w: &mut World) {
    let base = w.settings.ticks_per_day() as u32 / 2;
    w.time.day_half = (base as u64 * w.dial(Dial::DayLength) as u64 / 100).clamp(600, 400_000) as u32;
    w.time.night_half = (base as u64 * w.dial(Dial::NightLength) as u64 / 100).clamp(600, 400_000) as u32;
    if w.time.clock >= w.time.day_len() { w.time.clock = 0; }
}

/// Jump to a tick of the day (bots, sleeping). Fires no phase events for the part skipped.
pub fn set_clock(w: &mut World, clock: u32) { refresh_lengths(w); w.time.clock = clock % w.time.day_len(); let p = w.time.permille(); w.time.phase = TimeState::broad(p); }

/// Force a weather for a while (Op::Weather, Effect::Weather, spells).
pub fn set_weather(w: &mut World, kind: WeatherKind, ticks: u32) {
    if w.settings.weather == WeatherMode::Off && kind != WeatherKind::Clear { return; }
    let changed = w.time.weather != kind;
    w.time.weather = kind; w.time.weather_left = ticks.clamp(200, 48_000);
    if changed { let at = BlockPos::from_vec(w.player.pos); w.emit(at, EntityId::NONE, EventKind::WeatherStarted(kind)); }
}

pub fn step(w: &mut World) {
    if w.tick % 20 == 1 { refresh_lengths(w); }
    let at = BlockPos::from_vec(w.player.pos);
    // ---- clock
    if w.settings.rules.time_passes {
        let before = w.time.permille();
        let mut c = w.time.clock + w.time.lapse.max(1);
        let len = w.time.day_len(); let mut wrapped = false;
        if c >= len { c -= len; wrapped = true; }
        w.time.clock = c;
        let after = w.time.permille();
        for (m, ph) in MARKS {
            let crossed = if wrapped { m > before || m <= after } else { m > before && m <= after };
            if crossed { w.emit(at, EntityId::NONE, EventKind::DayPhase(ph)); }
        }
        if wrapped {
            w.time.day += 1;
            let season = if w.settings.seasons { ((w.time.day / w.settings.season_days.max(1) as u32) % 4) as u8 } else { 0 };
            if season != w.time.season { w.time.season = season; w.emit(at, EntityId::NONE, EventKind::SeasonStarted(season)); }
        }
        w.time.phase = TimeState::broad(after);
        // a night spent awake under the sky is a deed of its own
        if (550..970).contains(&after) { w.time.night_ticks += 1; let eye = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, w.player.eye, 0.0)); if !w.player.dead && !w.player.sleeping && w.light_raw(eye) >> 4 >= 12 { w.time.night_out += 1; } }
        else if w.time.night_ticks > 0 {
            if w.time.night_out * 10 >= w.time.night_ticks * 6 && w.time.night_ticks >= 600 { w.emit(at, EntityId::PLAYER, EventKind::Recorded { kind: sym!("night_awake") }); }
            w.time.night_ticks = 0; w.time.night_out = 0;
        }
    }
    let p = w.time.permille();
    // ---- weather
    if w.time.weather_left > 0 { w.time.weather_left -= 1; }
    if w.time.weather_left == 0 {
        let mut r = w.rng(0x7EA7, 1);
        let warm = w.time.warmth as u32;
        let (rain, storm) = (w.dial(Dial::RainRate), w.dial(Dial::StormRate));
        let wet_kind = if warm < 30 { WeatherKind::Snow } else { WeatherKind::Rain };
        let (kinds, weights): ([WeatherKind; 5], [u32; 5]) = match w.settings.weather {
            WeatherMode::Off => ([WeatherKind::Clear; 5], [1, 0, 0, 0, 0]),
            WeatherMode::Calm => ([WeatherKind::Clear, WeatherKind::Cloudy, wet_kind, WeatherKind::Storm, WeatherKind::Fog], [70, 20, 6 * rain / 100, 0, 4]),
            WeatherMode::Natural => ([WeatherKind::Clear, WeatherKind::Cloudy, wet_kind, WeatherKind::Storm, WeatherKind::Fog], [50, 22, 16 * rain / 100, 5 * storm / 100, 7]),
            WeatherMode::Stormy => ([WeatherKind::Clear, WeatherKind::Cloudy, wet_kind, WeatherKind::Storm, WeatherKind::Fog], [20, 25, 28 * rain / 100, 20 * storm / 100, 7]),
        };
        let k = r.weighted(&weights).map(|i| kinds[i]).unwrap_or(WeatherKind::Clear);
        // the first day of a world stays dry until the afternoon so that the opening is always readable
        let k = if w.time.day == 0 && p < 300 && !matches!(k, WeatherKind::Clear | WeatherKind::Cloudy) { WeatherKind::Cloudy } else { k };
        let len = match k { WeatherKind::Clear => r.range(3600, 12_000), WeatherKind::Storm => r.range(1200, 3600), _ => r.range(2400, 7200) } as u32;
        let changed = k != w.time.weather;
        w.time.weather = k; w.time.weather_left = len;
        w.time.wind = [r.range(-90, 90) as i8, r.range(-90, 90) as i8];
        if changed { w.emit(at, EntityId::NONE, EventKind::WeatherStarted(k)); }
    }
    let (target_strength, target_cloud) = match w.time.weather { WeatherKind::Clear => (0u8, 25u8), WeatherKind::Cloudy => (0, 70), WeatherKind::Rain => (70, 90), WeatherKind::Storm => (100, 100), WeatherKind::Snow => (70, 90), WeatherKind::Fog => (60, 60), WeatherKind::Ash => (80, 95) };
    if w.tick.is_multiple_of(4) {
        w.time.weather_strength = approach(w.time.weather_strength as i32, target_strength as i32, 1) as u8;
        w.time.cloud = approach(w.time.cloud as i32, target_cloud as i32, 1) as u8;
        let s = w.time.weather_strength as i32;
        match w.time.weather {
            WeatherKind::Rain | WeatherKind::Storm => { w.time.wetness = (w.time.wetness as i32 + s / 20).min(1000) as u16; w.time.snow = w.time.snow.saturating_sub(4); }
            WeatherKind::Snow => { w.time.snow = (w.time.snow as i32 + s / 25).min(1000) as u16; }
            _ => { w.time.wetness = w.time.wetness.saturating_sub(1); if w.time.warmth > 35 { w.time.snow = w.time.snow.saturating_sub(1); } }
        }
    }
    // ---- warmth and light
    let warm = (season_warmth(w.time.season) * w.dial(Dial::Warmth) / 100).min(100);
    w.time.warmth = warm as u8;
    let dim = match w.time.weather { WeatherKind::Storm => 3, WeatherKind::Rain | WeatherKind::Snow | WeatherKind::Ash => 2, WeatherKind::Fog => 1, _ => 0 } * w.time.weather_strength as u32 / 100;
    w.time.sky_light = TimeState::daylight(p).saturating_sub(dim).max(3) as u8;
    // ---- lightning
    if w.time.lightning > 0 { w.time.lightning -= 1; }
    if w.time.weather == WeatherKind::Storm && w.time.weather_strength > 60 {
        let mut r = w.rng(0x7EA7, 2);
        if r.below(260) == 0 {
            let (x, z) = (at.x + r.range(-72, 72), at.z + r.range(-72, 72));
            if let Some(y) = w.height_at(x, z) {
                let hit = BlockPos::new(x, y, z);
                w.time.lightning = 6;
                w.sound(hit.center(), sym!("thunder"), 1.0, 1.0);
                w.fx(hit.center(), sym!("shock"), 0xE8F0FF, 12);
                w.render.push(RenderEvent::Shake { at: hit.center(), power: 0.4 });
                w.emit(hit, EntityId::NONE, EventKind::SignalFired { signal: sym!("lightning") });
                if w.settings.rules.fire_spreads && r.below(100) < 35 { crate::natives::ignite(w, hit.down(), EntityId::NONE); }
            }
        }
    }
    // ---- how enclosed the player is (renderer fog and ambience)
    let eye = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, w.player.eye, 0.0));
    let open = (w.light_raw(eye) >> 4) as i32;
    w.time.cave = approach(w.time.cave as i32, (15 - open) * 1000 / 15, 25) as u16;
}

#[inline] fn approach(v: i32, to: i32, step: i32) -> i32 { if v < to { (v + step).min(to) } else { (v - step).max(to) } }

/// Fill the sky part of a snapshot.
pub fn sky(w: &World) -> SkyState {
    let t = &w.time;
    let tint = |d: Dial| w.dial(d) & 0xFF_FFFF;
    let eye = BlockPos::from_vec(w.player.pos + Vec3::new(0.0, w.player.eye, 0.0));
    let eye_cell = w.get_cell(eye);
    let biome = w.reg.biome(w.player.biome);
    let season_grass = [0u32, 0, 0xB0904A, 0xC8CCD0][(t.season & 3) as usize];
    let fog_weather = match t.weather { WeatherKind::Fog => 3.0, WeatherKind::Rain | WeatherKind::Snow => 1.5, WeatherKind::Storm | WeatherKind::Ash => 2.0, _ => 1.0 };
    SkyState {
        time: t.time(), day: t.day, moon_phase: (t.day % 8) as f32 / 8.0, moon_size: w.dial(Dial::MoonSize) as f32 / 100.0, moons: ((w.dial(Dial::MoonCount) + 50) / 100).min(5) as u8,
        stars: w.dial(Dial::StarDensity) as f32 / 100.0, cloud: t.cloud as f32 / 100.0, wind: [t.wind[0] as f32 / 100.0, t.wind[1] as f32 / 100.0],
        weather: t.weather, weather_strength: t.weather_strength as f32 / 100.0, wetness: t.wetness as f32 / 1000.0, snow: t.snow as f32 / 1000.0,
        fog: w.dial(Dial::FogDensity) as f32 / 100.0 * (1.0 + (fog_weather - 1.0) * t.weather_strength as f32 / 100.0), season: t.season,
        sky_tint: if tint(Dial::SkyTint) != 0 { tint(Dial::SkyTint) } else { biome.map(|b| b.sky_tint).unwrap_or(0) },
        grass_tint: if tint(Dial::GrassTint) != 0 { tint(Dial::GrassTint) } else if season_grass != 0 && w.settings.seasons { season_grass } else { biome.map(|b| b.grass_tint).unwrap_or(0) },
        water_tint: tint(Dial::WaterTint), fog_tint: biome.map(|b| b.fog_tint).unwrap_or(0),
        lightning: t.lightning as f32 / 6.0, underwater: !eye_cell.is_air() && w.reg.bprops(eye_cell.block()).has(Prop::Fluid), in_cave: t.cave as f32 / 1000.0,
    }
}
