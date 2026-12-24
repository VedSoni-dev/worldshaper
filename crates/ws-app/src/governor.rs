//! Quality governor and frame pacing policy (performance.md 11). It only ever changes render and worker
//! settings; nothing here is read by the simulation.
use crate::platform::{self, Thermal};
use crate::stats::Ring;
use ws_types::{AppSettings, Quality};

pub const MAX_LEVEL: u8 = 4;
const WINDOW: usize = 120;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attention { Focused, Visible, Hidden }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Decision {
    /// 0 = best .. 4 = cheapest; passed to `Renderer::quality_step`.
    pub level: u8,
    /// Frames per second to pace at; 0 = let the display pace (v-sync).
    pub fps_cap: u32,
    /// Battery saver: fewer workers.
    pub saver: bool,
    /// Do not render at all (window hidden).
    pub stop_render: bool,
}

pub struct Governor {
    level: u8, frames: Ring, over_since: Option<f64>, under_since: Option<f64>, last_change: f64,
    pub thermal: Thermal, pub on_battery: bool, pub low_power: bool, next_thermal: f64, next_power: f64,
    /// Benchmarks and captures hold quality still.
    pub locked: bool,
    pub changes: u32,
}
impl Default for Governor { fn default() -> Self { Self::new() } }

impl Governor {
    pub fn new() -> Governor {
        Governor { level: 0, frames: Ring::new(WINDOW), over_since: None, under_since: None, last_change: -1e9, thermal: Thermal::Nominal, on_battery: false, low_power: false, next_thermal: 0.0, next_power: 0.0, locked: false, changes: 0 }
    }
    pub fn level(&self) -> u8 { self.level }

    /// Ask macOS: heat every 2 s, power every 5 s.
    pub fn poll_system(&mut self, now: f64) {
        if now >= self.next_thermal { self.thermal = platform::thermal_state(); self.next_thermal = now + 2.0; }
        if now >= self.next_power { self.on_battery = platform::on_battery(); self.low_power = platform::low_power_mode(); self.next_power = now + 5.0; }
    }

    fn saver(&self, s: &AppSettings) -> bool { s.battery_mode || self.low_power }
    fn floor(&self, s: &AppSettings) -> u8 {
        let heat = if !s.thermal_auto { 0 } else { match self.thermal { Thermal::Nominal => 0, Thermal::Fair => 1, Thermal::Serious => 3, Thermal::Critical => 4 } };
        heat.max(if self.saver(s) { 2 } else { 0 })
    }

    /// Call once per rendered frame with its duration. `menu` = home screen (always a calm 30 fps).
    pub fn frame(&mut self, now: f64, frame_ms: f32, s: &AppSettings, attention: Attention, menu: bool, display_hz: u32) -> Decision {
        let saver = self.saver(s);
        let mut cap = s.fps_cap as u32;
        let limit = |cap: u32, to: u32| if cap == 0 { to } else { cap.min(to) };
        if saver || (s.thermal_auto && self.thermal == Thermal::Critical) || menu { cap = limit(cap, 30); }
        if attention == Attention::Visible { cap = limit(cap, (s.background_fps as u32).clamp(5, 30)); }
        let floor = if self.locked { 0 } else { self.floor(s) };
        if self.locked { self.level = 0; }
        else {
            let target_fps = if cap == 0 { display_hz.max(30) } else { cap };
            let budget = 1000.0 / target_fps as f32;
            if attention == Attention::Focused && !menu { self.frames.push(frame_ms); }
            let p95 = if self.frames.len() >= WINDOW / 2 { self.frames.percentile(0.95) } else { budget * 0.8 };
            if s.quality == Quality::Auto {
                if p95 > 0.90 * budget { self.over_since.get_or_insert(now); self.under_since = None; }
                else if p95 < 0.65 * budget { self.under_since.get_or_insert(now); self.over_since = None; }
                else { self.over_since = None; self.under_since = None; }
                let settled = now - self.last_change >= 5.0;
                if settled && self.over_since.is_some_and(|t| now - t >= 2.0) && self.level < MAX_LEVEL { self.set(self.level + 1, now); }
                else if settled && self.under_since.is_some_and(|t| now - t >= 10.0) && self.level > floor { self.set(self.level - 1, now); }
            } else if self.level > floor && now - self.last_change >= 5.0 { self.set(self.level - 1, now); }
            if self.level < floor && now - self.last_change >= 5.0 { self.set(self.level + 1, now); }
        }
        Decision { level: self.level, fps_cap: cap, saver, stop_render: attention == Attention::Hidden }
    }
    fn set(&mut self, l: u8, now: f64) { self.level = l.min(MAX_LEVEL); self.last_change = now; self.over_since = None; self.under_since = None; self.frames.clear(); self.changes += 1; }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(g: &mut Governor, s: &AppSettings, from: f64, secs: f64, ms: f32) -> (f64, Vec<(f64, u8)>) {
        let mut t = from; let mut changes = vec![]; let mut last = g.level();
        while t < from + secs {
            let d = g.frame(t, ms, s, Attention::Focused, false, 60);
            if d.level != last { changes.push((t, d.level)); last = d.level; }
            t += 1.0 / 60.0;
        }
        (t, changes)
    }
    #[test]
    fn slow_frames_step_down_one_level_at_a_time_and_stop_at_the_bottom() {
        let (mut g, s) = (Governor::new(), AppSettings::default());
        let (_, ch) = run(&mut g, &s, 0.0, 60.0, 20.0); // 1.2x the 16.7 ms budget
        assert_eq!(ch.iter().map(|c| c.1).collect::<Vec<_>>(), [1, 2, 3, 4]);
        for w in ch.windows(2) { assert!(w[1].0 - w[0].0 >= 5.0, "changed twice within 5 s"); }
    }
    #[test]
    fn fast_frames_recover() {
        let (mut g, s) = (Governor::new(), AppSettings::default());
        let (t, _) = run(&mut g, &s, 0.0, 30.0, 20.0);
        assert!(g.level() >= 3);
        run(&mut g, &s, t, 120.0, 6.0);
        assert_eq!(g.level(), 0);
    }
    #[test]
    fn heat_sets_a_floor_and_battery_caps_frames() {
        let (mut g, mut s) = (Governor::new(), AppSettings::default());
        g.thermal = Thermal::Serious;
        run(&mut g, &s, 0.0, 40.0, 5.0);
        assert_eq!(g.level(), 3);
        g.thermal = Thermal::Nominal; s.battery_mode = true;
        let d = g.frame(100.0, 5.0, &s, Attention::Focused, false, 60);
        assert_eq!(d.fps_cap, 30); assert!(d.saver);
        let (_, _) = run(&mut g, &s, 100.0, 60.0, 5.0);
        assert_eq!(g.level(), 2);
    }
    #[test]
    fn locked_stays_at_best_and_fixed_quality_ignores_slow_frames() {
        let (mut g, mut s) = (Governor::new(), AppSettings::default());
        g.locked = true;
        run(&mut g, &s, 0.0, 30.0, 40.0);
        assert_eq!(g.level(), 0);
        g.locked = false; s.quality = Quality::High;
        run(&mut g, &s, 40.0, 30.0, 40.0);
        assert_eq!(g.level(), 0);
    }
    #[test]
    fn background_and_menu_are_throttled() {
        let (mut g, s) = (Governor::new(), AppSettings::default());
        assert_eq!(g.frame(0.0, 5.0, &s, Attention::Visible, false, 60).fps_cap, 10);
        assert_eq!(g.frame(0.0, 5.0, &s, Attention::Focused, true, 60).fps_cap, 30);
        assert!(g.frame(0.0, 5.0, &s, Attention::Hidden, false, 60).stop_render);
    }
}
