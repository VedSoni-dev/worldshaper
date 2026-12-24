//! A small built-in registry with the canonical terrain blocks and biomes. The frozen-output tests and the map
//! example use it so they do not move when shipped content is edited. The game itself always uses ws-content.
use std::sync::Arc;
use ws_types::*;

fn block(r: &mut Registry, key: &str, base: u32, tags: &[&str], props: &[(Prop, u8)], shape: Shape) {
    let d = BlockDef { key: Sym::new(key), name: key.replace('_', " "), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), look: Look { base, accent: base, ..Look::default() }, shape, ..Default::default() };
    r.insert(Creation::Block(d), false);
}

pub fn registry() -> Registry {
    let mut r = Registry::default();
    r.insert_block_at(BlockId::AIR, BlockDef { key: Sym::new("air"), name: "Air".into(), ..Default::default() });
    let solid = [(Prop::Solid, 100), (Prop::Opaque, 100)];
    for (key, base, tag) in [
        ("meadow_turf", 0x7E9A5B, "soil"), ("loam", 0x7A6248, "soil"), ("peat", 0x4A3F33, "soil"), ("clay", 0x9C8F86, "soil"), ("sand", 0xD9CCA0, "sand"), ("gravel", 0x9B9890, "sand"),
        ("stone", 0x8D8B86, "stone"), ("deepstone", 0x56555C, "stone"), ("rootstone", 0x7B6E5E, "stone"), ("chalk", 0xD8D5C8, "stone"), ("snow", 0xEEF1F2, "soil"), ("ice", 0xB5D3E0, "ice"),
        ("mud", 0x5E5140, "soil"), ("silt", 0xA79A7C, "soil"), ("salt_crystal", 0xE8E2DA, "crystal"), ("dry_turf", 0xB3A76A, "soil"), ("pine_floor", 0x5F7350, "soil"), ("leaf_floor", 0x6E9460, "soil"),
        ("paleleaf_log", 0xB9AE98, "trunk"), ("paleleaf_leaves", 0x9DBB7A, "leaf"), ("pine_log", 0x5B4636, "trunk"), ("pine_leaves", 0x3F5E46, "leaf"), ("willow_log", 0x6B5A44, "trunk"), ("willow_leaves", 0x86A35C, "leaf"),
    ] { block(&mut r, key, base, &[tag, "natural"], &solid, Shape::Cube); }
    block(&mut r, "water", 0x4F86A8, &["liquid"], &[(Prop::Fluid, 100), (Prop::Wet, 100)], Shape::Liquid);
    for (key, base, props) in [
        ("tall_grass", 0x8FAE62, &[][..]), ("fern", 0x5E8A4E, &[]), ("daisy", 0xF2EFD8, &[]), ("bluebell", 0x7C8FD6, &[]), ("poppy", 0xD2553F, &[]), ("moss", 0x6C8B4A, &[]),
        ("reed", 0xA9B06B, &[(Prop::Thirsty, 80)]), ("lily", 0x5FA06C, &[(Prop::Buoyant, 90)]), ("bramble", 0x556B3C, &[]),
    ] { let mut p = vec![(Prop::Alive, 40)]; p.extend_from_slice(props); block(&mut r, key, base, &["plant", "natural"], &p, Shape::Cross); }

    let s = Sym::new;
    for (key, shape, trunk, leaf, h_min, h_max, crown) in [("paleleaf", TreeShape::Round, "paleleaf_log", "paleleaf_leaves", 5, 9, 3), ("pine", TreeShape::Cone, "pine_log", "pine_leaves", 8, 15, 3), ("willow", TreeShape::Weeping, "willow_log", "willow_leaves", 5, 8, 4)] {
        r.tree_ix.insert(s(key), r.trees.len() as u16);
        r.trees.push(TreeDef { key: s(key), name: key.into(), shape, trunk: s(trunk), leaf: s(leaf), h_min, h_max, crown, ..Default::default() });
    }
    type B<'a> = (&'a str, [u8; 6], [&'a str; 4], u8, &'a [(&'a str, u8)], &'a [(&'a str, u8)], u32);
    // Same conventions as the shipped biomes (height 50 = sea level, plant weight = chance per 1000).
    // key, [heat, wet, height, rough, weird, rarity], [surface, under, shore, stone], tree density, trees, plants, grass tint
    let biomes: [B; 10] = [
        ("meadow", [56, 46, 56, 10, 0, 0], ["meadow_turf", "loam", "sand", "stone"], 6, &[("paleleaf", 10)], &[("tall_grass", 160), ("daisy", 14), ("bluebell", 8), ("poppy", 6), ("reed", 30), ("lily", 20)], 0x86A85C),
        ("paleleaf_wood", [50, 64, 57, 30, 0, 8], ["leaf_floor", "loam", "gravel", "stone"], 55, &[("paleleaf", 10), ("willow", 1)], &[("fern", 70), ("tall_grass", 60), ("bluebell", 24), ("moss", 8), ("reed", 20)], 0x6F9A58),
        ("pinehold", [28, 52, 66, 50, 0, 15], ["pine_floor", "loam", "gravel", "stone"], 60, &[("pine", 10)], &[("fern", 60), ("bramble", 10), ("moss", 16)], 0x5F7D54),
        ("fen", [50, 92, 49, 6, 0, 20], ["peat", "mud", "mud", "stone"], 12, &[("willow", 10)], &[("reed", 140), ("lily", 30), ("tall_grass", 20), ("moss", 24)], 0x70895A),
        ("dry_steppe", [76, 20, 58, 16, 0, 15], ["dry_turf", "loam", "sand", "chalk"], 2, &[("paleleaf", 1)], &[("tall_grass", 220), ("bramble", 8), ("poppy", 10)], 0xB4A968),
        ("saltflat", [84, 8, 51, 4, 0, 40], ["salt_crystal", "silt", "silt", "chalk"], 0, &[], &[], 0xC9C29A),
        ("highcrag", [35, 30, 86, 92, 0, 30], ["stone", "stone", "gravel", "stone"], 3, &[("pine", 1)], &[("moss", 16)], 0x7F8E6A),
        ("snowfell", [6, 45, 72, 55, 0, 30], ["snow", "loam", "gravel", "stone"], 10, &[("pine", 1)], &[], 0xDDE6E2),
        ("shore", [60, 60, 50, 8, 0, 10], ["sand", "sand", "sand", "stone"], 1, &[], &[("reed", 16), ("tall_grass", 10)], 0xA8B070),
        ("open_sea", [50, 100, 22, 25, 0, 10], ["sand", "gravel", "sand", "stone"], 0, &[], &[], 0x7FA090),
    ];
    for (key, c, b, tree_density, trees, plants, grass_tint) in biomes {
        r.biome_ix.insert(s(key), r.biomes.len() as u16);
        r.biomes.push(BiomeDef { key: s(key), name: key.replace('_', " "), heat: c[0], wet: c[1], height: c[2], rough: c[3], weird: c[4], rarity: c[5], surface: s(b[0]), under: s(b[1]), shore: s(b[2]), stone: s(b[3]), tree_density,
            trees: trees.iter().map(|(k, w)| (s(k), *w)).collect(), plants: plants.iter().map(|(k, w)| (s(k), *w)).collect(), grass_tint, ..Default::default() });
    }
    r.rebuild(&[]);
    r
}

/// Shipped content when it has blocks and biomes, otherwise the fixture.
pub fn best_registry() -> Arc<Registry> {
    let c = &ws_content::content().registry;
    Arc::new(if c.biomes.is_empty() || c.blocks.len() < 8 { registry() } else { c.clone() })
}
