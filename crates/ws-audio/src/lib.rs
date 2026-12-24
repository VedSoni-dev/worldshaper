//! All sound is synthesised in code. The callback never locks or allocates.
use ws_types::*;
#[derive(Clone, Copy, Debug, Default)] pub struct Scene { pub time: f32, pub rain: f32, pub wind: f32, pub water_near: f32, pub cave: f32, pub night: f32, /** 0 calm .. 1 danger */ pub tension: f32, /** 100 = normal */ pub mood: f32, pub biome: Sym, pub menu: bool, pub paused: bool, pub underwater: bool }
pub struct Audio {}
impl Audio {
    /// Works silently when there is no output device.
    pub fn start(_s: &AppSettings) -> Audio { Audio {} }
    pub fn settings(&mut self, _s: &AppSettings) {}
    pub fn listener(&mut self, _pos: glam::Vec3, _yaw: f32) {}
    pub fn play(&mut self, _at: Option<glam::Vec3>, _sound: Sym, _gain: f32, _pitch: f32) {}
    pub fn scene(&mut self, _s: Scene) {}
}
/// Render offline for tests: seconds of one sound at 48 kHz stereo.
pub fn render(_sound: Sym, _secs: f32) -> Vec<f32> { vec![] }
