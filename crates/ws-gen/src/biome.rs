//! Biomes by climate. A biome is the `BiomeDef` nearest to the sample's (heat, wet, height, rough, weird); the ground
//! shape never depends on the biome, so borders have no steps and only the surface blocks change, dithered over a few blocks.
use crate::{noise::*, terrain::{Bed, Sample}, Ground, Ids};
use ws_types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlantKind { /** on the biome's own surface block */ Land, /** on dry ground beside water (Thirsty >= 60) */ Waterside, /** on still shallow water (Buoyant >= 50) */ Floating }
#[derive(Clone, Copy, Debug)] pub struct Plant { pub block: BlockId, pub weight: u8, pub kind: PlantKind }

#[derive(Clone, Debug)]
pub struct BiomeInfo {
    pub key: Sym, pub heat: f32, pub wet: f32, pub height: f32, pub rough: f32, pub weird: f32, pub rarity: f32,
    pub surface: BlockId, pub under: BlockId, pub shore: BlockId, pub stone: BlockId,
    pub tree_density: u8, pub plants: Vec<Plant>, /** sum of land plant weights */ pub cover: u32, pub cave: bool,
}
pub struct Biomes { pub list: Vec<BiomeInfo>, /** forced biome (BiomeMix::Single) */ pub single: Option<u8>, salt: u32, any_surface: bool }

/// Resolve the block ids generation needs; a missing key falls back along the chain, in the end to air.
pub fn resolve_ids(reg: &Registry) -> Ids {
    let id = |keys: &[&str]| keys.iter().map(|k| reg.block_id(Sym::new(k))).find(|b| !b.is_air()).unwrap_or(BlockId::AIR);
    Ids {
        stone: id(&["stone", "deepstone"]), deepstone: id(&["deepstone", "stone"]), water: id(&["water"]),
        sand: id(&["sand", "gravel", "loam"]), gravel: id(&["gravel", "sand", "stone"]), clay: id(&["clay", "mud", "sand"]), silt: id(&["silt", "sand", "clay"]),
        mud: id(&["mud", "peat", "clay", "loam"]), loam: id(&["loam", "stone"]), turf: id(&["meadow_turf", "loam", "stone"]), snow: id(&["snow"]), ice: id(&["ice"]),
        chalk: id(&["chalk", "stone"]), rootstone: id(&["rootstone", "stone"]), peat: id(&["peat", "mud", "loam"]),
    }
}

impl Biomes {
    pub fn new(st: &WorldSettings, reg: &Registry, ids: &Ids) -> Self {
        let or = |k: Sym, d: BlockId| { let b = reg.block_id(k); if b.is_air() { d } else { b } };
        let mut list: Vec<BiomeInfo> = reg.biomes.iter().take(255).map(|d| {
            let plants: Vec<Plant> = d.plants.iter().filter_map(|(k, w)| {
                let block = reg.block_id(*k); if block.is_air() || *w == 0 { return None; }
                let p = reg.bprops(block);
                let kind = if p.get(Prop::Buoyant) >= 50 { PlantKind::Floating } else if p.get(Prop::Thirsty) >= 60 { PlantKind::Waterside } else { PlantKind::Land };
                Some(Plant { block, weight: *w, kind })
            }).collect();
            let surface = or(d.surface, ids.turf);
            BiomeInfo {
                key: d.key, heat: d.heat as f32, wet: d.wet as f32, height: d.height as f32, rough: d.rough as f32, weird: d.weird as f32, rarity: d.rarity as f32,
                surface, under: or(d.under, if surface == ids.turf { ids.loam } else { surface }), shore: or(d.shore, ids.sand), stone: or(d.stone, ids.stone),
                tree_density: d.tree_density, cover: plants.iter().filter(|p| p.kind == PlantKind::Land).map(|p| p.weight as u32).sum(), plants, cave: d.cave,
            }
        }).collect();
        if list.is_empty() {
            list.push(BiomeInfo { key: Sym::NONE, heat: 50.0, wet: 50.0, height: 45.0, rough: 20.0, weird: 0.0, rarity: 0.0, surface: ids.turf, under: ids.loam, shore: ids.sand, stone: ids.stone, tree_density: 0, plants: vec![], cover: 0, cave: false });
        }
        let any_surface = list.iter().any(|b| !b.cave);
        let single = (st.biomes == BiomeMix::Single).then(|| (st.single_biome as usize).min(list.len() - 1) as u8);
        Biomes { list, single, salt: seed32(st.seed, 0xB10E), any_surface }
    }

    /// Nearest surface biome in climate space. `h` is a per-position hash used to dither the border.
    pub fn pick(&self, s: &Sample, x: i32, z: i32, h: u32) -> u8 {
        if s.force_biome != 255 && (s.force_biome as usize) < self.list.len() { return s.force_biome; }
        if let Some(b) = self.single { return b; }
        if self.list.len() == 1 { return 0; }
        let j = noise2(self.salt, x as f64 / 9.0, z as f64 / 9.0) * 3.0 + (unit(h) - 0.5) * 2.4;
        let k = noise2(self.salt ^ 0x55, x as f64 / 9.0 + 40.0, z as f64 / 9.0) * 3.0 + (unit(h.rotate_left(11)) - 0.5) * 2.4;
        let (heat, wet, rough) = (s.heat + j, s.wet + k, s.rough * 100.0);
        // Open water matches by depth far more than by climate, so seas stay seas.
        let hw = if s.bed == Bed::Sea { 5.0 } else { 2.4 };
        let (mut best, mut best_d) = (0u8, f32::MAX);
        for (i, b) in self.list.iter().enumerate() {
            if b.cave && self.any_surface { continue; }
            let (dh, dw, de, dr, dq) = (heat - b.heat, wet - b.wet, s.height + j * 0.3 - b.height, rough - b.rough, s.weird - b.weird);
            let d = dh * dh + dw * dw + hw * de * de + 0.3 * dr * dr + 1.5 * dq * dq + b.rarity * 6.0;
            if d < best_d { best_d = d; best = i as u8; }
        }
        best
    }

    /// Same unit as `BiomeDef::tree_density`, shaped into groves and clearings.
    pub fn tree_density(&self, seed: u64, x: i32, z: i32, biome: u8) -> u8 {
        let Some(b) = self.list.get(biome as usize) else { return 0 };
        if b.tree_density == 0 { return 0; }
        let s = seed32(seed, 0x7EE5);
        let grove = fbm2(s, x as f64 / 95.0, z as f64 / 95.0, 2) * 1.3;
        (b.tree_density as f32 * smoothstep(-0.42, 0.2, grove) * (0.75 + 0.5 * clamp01(grove + 0.5))).min(100.0) as u8
    }

    /// The small plant growing at this position, if any, and the y it occupies. Weights are relative; together the land
    /// plants of a biome cover up to about half the ground, in drifts.
    pub fn plant(&self, g: &Ground, s: &Sample, x: i32, z: i32, waterside: bool) -> Option<(BlockId, i32)> {
        let b = &self.list[g.biome as usize];
        if b.plants.is_empty() { return None; }
        let h = hash2(self.salt ^ 0x9A17, x, z);
        let roll = h % 1000;
        if g.water > g.y {
            if s.bed == Bed::Sea || s.bed == Bed::River || g.water - g.y > 3 || roll >= 60 { return None; }
            return b.plants.iter().find(|p| p.kind == PlantKind::Floating && (h >> 12) % 100 < p.weight as u32 * 3).map(|p| (p.block, g.water + 1));
        }
        if g.steep >= 3 { return None; }
        if waterside && let Some(p) = b.plants.iter().find(|p| p.kind == PlantKind::Waterside && roll < p.weight as u32 * 14) { return Some((p.block, g.y + 1)); }
        if g.top != b.surface || b.cover == 0 { return None; }
        let drift = 0.35 + 1.3 * clamp01(0.5 + noise2(self.salt ^ 0x33, x as f64 / 14.0, z as f64 / 14.0));
        let cover = ((b.cover as f32 * 5.0).min(520.0) * drift) as u32;
        if roll >= cover { return None; }
        let mut pickw = (h >> 12) % b.cover;
        for p in &b.plants { if p.kind == PlantKind::Land { if pickw < p.weight as u32 { return Some((p.block, g.y + 1)); } pickw -= p.weight as u32; } }
        None
    }
}
