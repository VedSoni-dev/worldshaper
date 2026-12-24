//! What each biome sounds like: wildlife, wind character and the music's key and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomeProfile {
    pub birds: f32, pub insects: f32, pub frogs: f32, pub leaves: f32, pub whistle: f32, pub surf: f32,
    /// Semitones above C3 for the tonic.
    pub root: f32,
    /// -1 dark .. 1 bright, shifts the mode.
    pub bright: f32, pub density: f32, pub tempo: f32,
    /// 0 warm felt .. 1 glass and bells.
    pub glass: f32,
    /// Open fourths and fifths instead of thirds.
    pub wide: bool,
}
impl Default for BiomeProfile { fn default() -> Self { profile("home_valley") } }

const fn p(birds: f32, insects: f32, frogs: f32, leaves: f32, whistle: f32, surf: f32, root: f32, bright: f32, density: f32, tempo: f32, glass: f32, wide: bool) -> BiomeProfile {
    BiomeProfile { birds, insects, frogs, leaves, whistle, surf, root, bright, density, tempo, glass, wide }
}

/// Accepts biome keys and music keys; anything unknown gets a stable profile from its name.
pub fn profile(key: &str) -> BiomeProfile {
    let has = |w: &[&str]| w.iter().any(|x| key.contains(x));
    if has(&["valley", "meadow", "home"]) { p(0.8, 0.8, 0.15, 0.5, 0.0, 0.0, 2.0, 0.3, 1.0, 0.0, 0.1, false) }
    else if has(&["paleleaf", "wood", "forest", "grove"]) { p(1.0, 0.9, 0.1, 1.0, 0.0, 0.0, 5.0, 0.5, 0.9, -2.0, 0.25, false) }
    else if has(&["pine", "taiga"]) { p(0.7, 0.5, 0.0, 0.8, 0.15, 0.0, 9.0, -0.3, 0.8, -4.0, 0.1, false) }
    else if has(&["fen", "bog", "swamp", "marsh"]) { p(0.6, 1.0, 1.0, 0.4, 0.0, 0.0, 1.0, -0.6, 0.7, -6.0, 0.2, false) }
    else if has(&["steppe", "dry", "desert", "dune"]) { p(0.35, 0.7, 0.0, 0.1, 0.25, 0.0, 4.0, 0.1, 0.75, 2.0, 0.15, true) }
    else if has(&["salt"]) { p(0.1, 0.2, 0.0, 0.0, 0.4, 0.0, 11.0, 0.0, 0.5, -6.0, 0.7, true) }
    else if has(&["crag", "mountain", "peak", "cliff"]) { p(0.25, 0.2, 0.0, 0.1, 0.8, 0.0, 7.0, 0.0, 0.6, -2.0, 0.3, true) }
    else if has(&["snow", "ice", "frost", "tundra"]) { p(0.1, 0.0, 0.0, 0.0, 1.0, 0.0, 8.0, 0.4, 0.45, -8.0, 0.9, false) }
    else if has(&["shore", "beach", "coast"]) { p(0.5, 0.5, 0.3, 0.2, 0.1, 1.0, 0.0, 0.4, 0.9, 2.0, 0.2, false) }
    else if has(&["sea", "ocean"]) { p(0.15, 0.0, 0.0, 0.0, 0.3, 0.7, 10.0, 0.1, 0.5, -8.0, 0.4, true) }
    else if has(&["lumen", "grotto", "glow"]) { p(0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 6.0, 0.2, 0.6, -6.0, 1.0, false) }
    else if has(&["keening", "hollow", "deep"]) { p(0.0, 0.0, 0.0, 0.0, 0.6, 0.0, 3.0, -1.0, 0.45, -10.0, 0.8, true) }
    else {
        let h = ws_types::rng::hash_str(key);
        let f = |s: u32| ((h >> s) & 255) as f32 / 255.0;
        p(0.2 + 0.6 * f(0), 0.2 + 0.6 * f(8), 0.3 * f(16), 0.6 * f(24), 0.4 * f(32), 0.0, (h % 12) as f32, f(40) * 1.4 - 0.7, 0.5 + 0.5 * f(48), f(56) * 10.0 - 6.0, f(4), h & 1 == 1)
    }
}
