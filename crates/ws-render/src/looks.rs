//! The art direction of each biome: what its air, light, sky and picture are like beyond the three tints content gives it.
//! `sky::Mood` eases from one look to the next, so a border is crossed in a few seconds and never cut.
use glam::Vec3;

/// What drifts in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Motes { #[default] None = 0, Pollen = 1, Fireflies = 2, Petals = 3, Leaves = 4, Embers = 5, Glitter = 6, Spores = 7, Dust = 8 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Multipliers on the key light and on the light of the sky (the colour of the shadows).
    pub light: Vec3, pub shade: Vec3,
    pub exposure: f32,
    /// Low mist: density 0..1 and how high it stands over the valley floors, metres. Its colour is the haze's.
    pub mist: f32, pub mist_top: f32,
    /// How much light the air catches: shafts between trunks, a halo round lamps.
    pub shafts: f32,
    pub contrast: f32, pub saturation: f32,
    /// Split tone: what darks and lights are multiplied by.
    pub lows: Vec3, pub highs: Vec3,
    pub water: Vec3,
    /// Added to the cloud cover, and how far the clouds are drawn out into streaks (0 = heaps, 1 = streaks).
    pub cloud: f32, pub streaks: f32,
    pub aurora: f32,
    pub motes: Motes, pub mote_n: f32, pub mote_color: Vec3,
    /// Height of the grass underfoot, metres; how many squares carry a small flower, and its colour.
    pub grass: f32, pub bloom: f32, pub bloom_color: Vec3,
    /// How much sun the crowns of the woods let through, 0..1.
    pub open: f32,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }

/// The home valley: clear, warm, a little pollen in the light.
pub const HOME: Look = Look { light: Vec3::ONE, shade: Vec3::ONE, exposure: 1.0, mist: 0.07, mist_top: 4.0, shafts: 0.9, contrast: 1.0, saturation: 1.0, lows: Vec3::ONE, highs: Vec3::ONE, water: v(0.10, 0.40, 0.47), cloud: 0.0, streaks: 0.0, aurora: 0.0, motes: Motes::Pollen, mote_n: 0.35, mote_color: v(1.0, 0.92, 0.62), grass: 0.20, bloom: 0.22, bloom_color: v(0.90, 0.62, 0.12), open: 0.75 };

/// The look of a biome by its content key. Unknown keys (biomes made by a player) look like home.
pub fn look(key: &str) -> Look {
    use Motes::*;
    match key {
        "paleleaf_wood" => Look { shade: v(0.92, 1.06, 0.92), mist: 0.28, mist_top: 6.0, shafts: 2.2, motes: Pollen, mote_n: 0.9, mote_color: v(1.0, 0.95, 0.55), lows: v(0.94, 1.02, 0.98), exposure: 1.20, grass: 0.17, bloom: 0.20, bloom_color: v(0.28, 0.32, 0.85), open: 1.0, ..HOME },
        "pinehold" => Look { light: v(1.06, 0.98, 0.86), shade: v(0.80, 0.98, 1.12), mist: 0.30, mist_top: 9.0, shafts: 1.6, contrast: 1.06, saturation: 0.92, lows: v(0.86, 1.0, 1.08), highs: v(1.05, 1.0, 0.92), water: v(0.05, 0.24, 0.30), cloud: 0.10, motes: Pollen, mote_n: 0.4, mote_color: v(0.95, 1.0, 0.75), exposure: 1.26, grass: 0.13, bloom: 0.05, open: 0.8, ..HOME },
        "fen" => Look { light: v(1.0, 0.98, 0.82), shade: v(0.95, 1.04, 0.92), mist: 0.62, mist_top: 3.5, shafts: 1.2, contrast: 0.95, saturation: 0.86, lows: v(0.96, 1.02, 0.92), water: v(0.13, 0.22, 0.13), cloud: 0.18, streaks: 0.5, motes: Fireflies, mote_n: 0.35, mote_color: v(0.85, 1.0, 0.4), exposure: 1.22, grass: 0.22, bloom: 0.05, ..HOME },
        "dry_steppe" => Look { light: v(1.12, 1.0, 0.78), shade: v(1.04, 0.98, 0.94), exposure: 0.92, mist: 0.05, shafts: 0.6, saturation: 1.04, lows: v(1.04, 0.98, 0.94), highs: v(1.04, 1.0, 0.88), water: v(0.16, 0.38, 0.38), cloud: -0.10, streaks: 0.7, motes: Dust, mote_n: 0.5, mote_color: v(1.0, 0.85, 0.55), grass: 0.30, bloom: 0.06, bloom_color: v(0.85, 0.30, 0.12), ..HOME },
        "saltflat" => Look { light: v(1.05, 1.0, 0.94), shade: v(0.94, 1.0, 1.10), exposure: 0.60, mist: 0.22, mist_top: 2.0, shafts: 0.5, contrast: 1.12, saturation: 0.9, highs: v(1.02, 1.0, 0.97), water: v(0.32, 0.66, 0.66), cloud: -0.20, streaks: 1.0, motes: Dust, mote_n: 0.3, mote_color: v(1.0, 0.97, 0.9), ..HOME },
        "highcrag" => Look { light: v(1.04, 1.0, 0.95), shade: v(0.84, 0.98, 1.16), exposure: 0.90, mist: 0.30, mist_top: 14.0, contrast: 1.12, saturation: 0.94, lows: v(0.88, 0.98, 1.12), water: v(0.08, 0.34, 0.46), cloud: 0.16, streaks: 0.3, motes: None, mote_n: 0.0, ..HOME },
        "snowfell" => Look { light: v(1.06, 0.98, 0.90), shade: v(0.78, 0.94, 1.22), exposure: 0.66, mist: 0.24, mist_top: 7.0, shafts: 0.9, contrast: 1.10, saturation: 0.96, lows: v(0.86, 0.97, 1.16), highs: v(1.04, 0.99, 0.95), water: v(0.06, 0.28, 0.44), cloud: 0.05, streaks: 0.4, aurora: 0.8, motes: Glitter, mote_n: 0.6, mote_color: v(0.9, 0.97, 1.0), ..HOME },
        "shore" => Look { light: v(1.05, 1.0, 0.92), shade: v(0.94, 1.02, 1.06), exposure: 0.80, mist: 0.10, mist_top: 3.0, water: v(0.10, 0.50, 0.56), cloud: -0.02, motes: Dust, mote_n: 0.12, ..HOME },
        "open_sea" => Look { shade: v(0.92, 1.02, 1.08), exposure: 0.88, mist: 0.12, mist_top: 3.0, water: v(0.05, 0.34, 0.50), cloud: 0.06, streaks: 0.25, motes: None, mote_n: 0.0, ..HOME },
        "lumen_grotto" => Look { shade: v(0.8, 1.08, 1.06), exposure: 1.18, mist: 0.75, mist_top: 3.0, shafts: 2.4, contrast: 1.04, saturation: 1.10, lows: v(0.76, 1.04, 1.10), water: v(0.06, 0.50, 0.46), motes: Spores, mote_n: 0.9, mote_color: v(0.35, 1.0, 0.82), ..HOME },
        "keening_hollows" => Look { shade: v(1.0, 0.86, 1.24), exposure: 1.35, mist: 0.55, mist_top: 5.0, shafts: 2.0, contrast: 1.10, lows: v(1.0, 0.86, 1.24), water: v(0.16, 0.12, 0.34), motes: Spores, mote_n: 0.45, mote_color: v(0.62, 0.42, 1.0), ..HOME },
        "blossom_terraces" => Look { light: v(1.07, 0.97, 0.94), shade: v(1.10, 0.96, 1.08), mist: 0.26, mist_top: 5.0, shafts: 1.3, highs: v(1.05, 0.98, 1.0), water: v(0.18, 0.46, 0.50), streaks: 0.35, motes: Petals, mote_n: 1.0, mote_color: v(1.0, 0.66, 0.78), grass: 0.17, bloom: 0.40, bloom_color: v(0.90, 0.42, 0.55), open: 0.9, ..HOME },
        "heather_moor" => Look { light: v(1.0, 0.95, 0.94), shade: v(1.02, 0.92, 1.14), mist: 0.45, mist_top: 6.0, contrast: 1.04, saturation: 0.88, lows: v(1.02, 0.94, 1.10), water: v(0.10, 0.16, 0.24), cloud: 0.24, streaks: 0.6, motes: Pollen, mote_n: 0.3, mote_color: v(0.9, 0.7, 1.0), grass: 0.16, bloom: 0.35, bloom_color: v(0.60, 0.30, 0.75), ..HOME },
        "mistwood" => Look { light: v(0.90, 1.0, 0.94), shade: v(0.84, 1.04, 1.02), exposure: 1.34, mist: 0.85, mist_top: 12.0, shafts: 2.0, contrast: 0.95, saturation: 0.82, lows: v(0.86, 1.04, 1.04), water: v(0.07, 0.24, 0.22), cloud: 0.20, motes: Spores, mote_n: 0.35, mote_color: v(0.8, 1.0, 0.85), grass: 0.15, bloom: 0.04, open: 0.7, ..HOME },
        "flatcrown_veldt" => Look { light: v(1.16, 0.98, 0.72), shade: v(1.06, 0.97, 0.90), exposure: 0.92, mist: 0.10, shafts: 0.7, contrast: 1.05, saturation: 1.08, lows: v(1.06, 0.96, 0.90), highs: v(1.05, 1.0, 0.86), water: v(0.22, 0.36, 0.28), cloud: -0.04, motes: Dust, mote_n: 0.7, mote_color: v(1.0, 0.80, 0.46), grass: 0.34, bloom: 0.05, bloom_color: v(0.85, 0.35, 0.10), ..HOME },
        "fig_jungle" => Look { light: v(1.08, 1.04, 0.78), shade: v(0.84, 1.14, 0.90), exposure: 1.32, mist: 0.50, mist_top: 10.0, shafts: 2.2, contrast: 1.06, saturation: 0.96, lows: v(0.86, 1.06, 0.92), highs: v(1.04, 1.02, 0.88), water: v(0.08, 0.34, 0.22), cloud: 0.14, motes: Pollen, mote_n: 0.8, mote_color: v(0.85, 1.0, 0.45), grass: 0.24, bloom: 0.10, bloom_color: v(0.90, 0.22, 0.30), open: 0.75, ..HOME },
        "palm_strand" => Look { light: v(1.08, 1.0, 0.88), shade: v(0.92, 1.05, 1.08), exposure: 0.82, mist: 0.06, contrast: 1.04, saturation: 1.12, water: v(0.12, 0.66, 0.64), cloud: -0.06, motes: None, mote_n: 0.0, ..HOME },
        "lichen_barrens" => Look { light: v(0.98, 0.98, 1.0), shade: v(0.90, 0.98, 1.12), exposure: 0.92, mist: 0.36, mist_top: 5.0, contrast: 0.98, saturation: 0.72, lows: v(0.94, 0.99, 1.08), water: v(0.10, 0.22, 0.28), cloud: 0.26, streaks: 0.9, aurora: 1.0, motes: Glitter, mote_n: 0.15, mote_color: v(0.95, 0.97, 1.0), grass: 0.08, bloom: 0.06, bloom_color: v(0.80, 0.80, 0.86), ..HOME },
        "sky_meadow" => Look { light: v(1.03, 1.02, 0.96), shade: v(0.88, 1.03, 1.14), exposure: 0.95, mist: 0.30, mist_top: 10.0, contrast: 1.03, saturation: 1.12, water: v(0.10, 0.48, 0.62), cloud: 0.16, motes: Pollen, mote_n: 0.8, mote_color: v(1.0, 1.0, 0.85), grass: 0.24, bloom: 0.55, bloom_color: v(0.35, 0.42, 0.95), ..HOME },
        "chalk_downs" => Look { light: v(1.05, 1.0, 0.88), shade: v(0.96, 1.0, 1.04), exposure: 0.90, mist: 0.10, saturation: 0.96, highs: v(1.03, 1.0, 0.92), water: v(0.20, 0.52, 0.54), cloud: 0.06, streaks: 0.2, motes: Pollen, mote_n: 0.6, mote_color: v(1.0, 0.97, 0.75), grass: 0.18, bloom: 0.40, bloom_color: v(0.85, 0.16, 0.12), ..HOME },
        "black_mire" => Look { light: v(0.94, 0.94, 0.80), shade: v(0.90, 1.0, 0.94), exposure: 1.62, mist: 0.80, mist_top: 4.0, shafts: 1.2, contrast: 1.02, saturation: 0.70, lows: v(0.92, 1.02, 0.94), water: v(0.04, 0.06, 0.05), cloud: 0.32, streaks: 0.4, motes: Fireflies, mote_n: 0.2, mote_color: v(0.5, 1.0, 0.6), ..HOME },
        "amber_grove" => Look { light: v(1.14, 0.98, 0.74), shade: v(1.08, 0.98, 0.92), mist: 0.32, mist_top: 7.0, shafts: 1.8, contrast: 1.03, saturation: 1.06, lows: v(1.06, 0.96, 0.92), highs: v(1.06, 1.0, 0.84), water: v(0.16, 0.30, 0.26), streaks: 0.3, motes: Leaves, mote_n: 0.8, mote_color: v(1.0, 0.62, 0.18), grass: 0.17, bloom: 0.12, bloom_color: v(0.85, 0.45, 0.12), open: 0.95, exposure: 1.10, ..HOME },
        "glass_dunes" => Look { light: v(0.98, 1.02, 1.0), shade: v(0.86, 1.06, 1.12), exposure: 0.58, mist: 0.14, mist_top: 3.0, contrast: 1.14, saturation: 1.0, lows: v(0.88, 1.04, 1.08), water: v(0.24, 0.72, 0.68), cloud: -0.14, streaks: 0.9, motes: Glitter, mote_n: 1.0, mote_color: v(0.75, 1.0, 0.95), ..HOME },
        "inverted_forest" => Look { light: v(1.10, 0.92, 0.70), shade: v(0.84, 1.06, 1.08), exposure: 1.48, mist: 0.55, mist_top: 8.0, shafts: 1.8, contrast: 1.02, saturation: 0.98, lows: v(0.82, 1.04, 1.10), highs: v(1.08, 0.98, 0.84), water: v(0.10, 0.36, 0.38), cloud: 0.10, streaks: 0.8, motes: Spores, mote_n: 0.9, mote_color: v(1.0, 0.80, 0.45), grass: 0.15, bloom: 0.12, bloom_color: v(0.85, 0.60, 0.25), ..HOME },
        "bone_orchard" => Look { light: v(1.04, 0.98, 0.88), shade: v(1.0, 0.95, 1.06), exposure: 0.72, mist: 0.48, mist_top: 3.0, contrast: 1.08, saturation: 0.72, lows: v(1.02, 0.95, 1.05), water: v(0.24, 0.26, 0.24), cloud: 0.16, streaks: 0.7, motes: Dust, mote_n: 0.6, mote_color: v(1.0, 0.96, 0.88), ..HOME },
        "singing_mesa" => Look { light: v(1.14, 0.94, 0.76), shade: v(1.04, 0.95, 1.04), exposure: 0.90, mist: 0.06, contrast: 1.10, saturation: 1.10, lows: v(1.08, 0.92, 0.98), highs: v(1.05, 0.98, 0.88), water: v(0.14, 0.48, 0.48), cloud: -0.12, streaks: 0.8, motes: Dust, mote_n: 0.6, mote_color: v(1.0, 0.72, 0.42), ..HOME },
        "ember_steppe" => Look { light: v(1.16, 0.86, 0.62), shade: v(1.12, 0.90, 0.88), exposure: 1.10, mist: 0.34, mist_top: 5.0, shafts: 1.5, contrast: 1.08, saturation: 1.04, lows: v(1.10, 0.90, 0.92), highs: v(1.06, 0.96, 0.80), water: v(0.20, 0.16, 0.13), cloud: 0.18, streaks: 0.8, motes: Embers, mote_n: 1.0, mote_color: v(1.0, 0.42, 0.10), ..HOME },
        "lantern_marsh" => Look { light: v(1.10, 0.98, 0.80), shade: v(0.84, 1.04, 1.06), exposure: 1.30, mist: 0.55, mist_top: 4.0, shafts: 1.8, contrast: 1.02, saturation: 1.04, lows: v(0.76, 1.06, 1.10), water: v(0.05, 0.34, 0.36), cloud: 0.12, streaks: 0.3, motes: Fireflies, mote_n: 1.0, mote_color: v(0.45, 1.0, 0.85), highs: v(1.07, 1.0, 0.88), grass: 0.2, ..HOME },
        "rime_spires" => Look { light: v(1.12, 1.14, 0.84), shade: v(0.74, 1.14, 1.10), exposure: 0.50, mist: 0.36, mist_top: 6.0, shafts: 1.1, contrast: 1.12, saturation: 1.0, lows: v(0.88, 1.04, 1.10), highs: v(1.08, 1.02, 0.92), water: v(0.18, 0.40, 0.62), cloud: 0.04, streaks: 0.6, aurora: 1.3, motes: Glitter, mote_n: 1.0, mote_color: v(0.85, 0.95, 1.0), ..HOME },
        "whorl_wood" => Look { light: v(1.06, 0.92, 1.02), shade: v(0.92, 0.94, 1.18), exposure: 1.14, mist: 0.48, mist_top: 7.0, shafts: 1.7, contrast: 1.02, saturation: 1.02, lows: v(0.90, 0.94, 1.16), highs: v(1.05, 0.97, 1.0), water: v(0.14, 0.24, 0.50), cloud: 0.02, streaks: 0.5, motes: Fireflies, mote_n: 0.6, mote_color: v(0.72, 0.62, 1.0), grass: 0.18, bloom: 0.25, bloom_color: v(0.62, 0.36, 0.90), open: 0.9, ..HOME },
        "stranded_reef" => Look { light: v(1.08, 0.98, 0.90), shade: v(0.96, 1.0, 1.08), exposure: 0.78, mist: 0.08, contrast: 1.06, saturation: 1.12, lows: v(0.98, 0.97, 1.05), water: v(0.14, 0.62, 0.62), cloud: -0.08, streaks: 0.4, motes: Dust, mote_n: 0.25, mote_color: v(1.0, 0.88, 0.8), ..HOME },
        _ => HOME,
    }
}

impl Look {
    pub fn approach(&mut self, to: &Look, k: f32) {
        let f = |a: &mut f32, b: f32| *a += (b - *a) * k;
        let c = |a: &mut Vec3, b: Vec3| *a = a.lerp(b, k);
        c(&mut self.light, to.light); c(&mut self.shade, to.shade); c(&mut self.lows, to.lows); c(&mut self.highs, to.highs); c(&mut self.water, to.water); c(&mut self.bloom_color, to.bloom_color); f(&mut self.grass, to.grass); f(&mut self.bloom, to.bloom); f(&mut self.open, to.open);
        f(&mut self.exposure, to.exposure); f(&mut self.mist, to.mist); f(&mut self.mist_top, to.mist_top); f(&mut self.shafts, to.shafts); f(&mut self.contrast, to.contrast); f(&mut self.saturation, to.saturation);
        f(&mut self.cloud, to.cloud); f(&mut self.streaks, to.streaks); f(&mut self.aurora, to.aurora);
        // one kind of thing drifts at a time: the old thins out before the new comes in
        if self.motes == to.motes { f(&mut self.mote_n, to.mote_n); c(&mut self.mote_color, to.mote_color); }
        else { self.mote_n *= 1.0 - k; if self.mote_n < 0.04 || k >= 1.0 { self.motes = to.motes; self.mote_color = to.mote_color; self.mote_n = if k >= 1.0 { to.mote_n } else { 0.0 }; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_biome_has_its_own_look_and_none_is_extreme() {
        let reg = &ws_content::content().registry;
        assert!(reg.biomes.len() >= 32);
        let looks: Vec<(String, Look)> = reg.biomes.iter().map(|b| (b.key.as_str().to_string(), look(b.key.as_str()))).collect();
        for (i, (k, a)) in looks.iter().enumerate() {
            if k != "home_valley" { assert!(*a != HOME, "{k} has no look of its own"); }
            for c in [a.light, a.shade, a.lows, a.highs] { assert!(c.min_element() > 0.5 && c.max_element() < 1.4, "{k}: {c:?}"); }
            assert!((0.45..1.8).contains(&a.exposure) && (0.0..=1.0).contains(&a.mist) && (0.8..1.3).contains(&a.contrast), "{k}");
            for (l, b) in &looks[i + 1..] { assert!(a != b, "{k} and {l} look the same"); }
        }
    }
    #[test]
    fn motes_change_kind_only_when_they_have_thinned_out() {
        let (mut a, b) = (look("blossom_terraces"), look("ember_steppe"));
        let mut prev = a;
        for _ in 0..2000 { a.approach(&b, 0.01); assert!((a.mote_n - prev.mote_n).abs() < 0.05); if a.motes != prev.motes { assert!(prev.mote_n < 0.06); } prev = a; }
        assert!(a.motes == b.motes && (a.mote_n - b.mote_n).abs() < 0.02 && (a.light - b.light).length() < 0.01);
    }
}
