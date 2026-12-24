//! Distant terrain: 16 x 16 cells of 2 m per column, straight from `Terrain::sample` (no blocks are generated).
//! Cell (i, j) describes world position (origin + 2i, origin + 2j), bit `i | j << 4` of `water`.
//! `height` is the y of the top visible block: the ground on land, the top water cell on water.
//! On land it is exactly the ground of the real column at that position (cave mouths and structures aside).
use crate::{terrain, trees, Generator};
use ws_types::*;
use ws_voxel::LodTile;

pub fn tile(g: &Generator, pos: ColumnPos) -> LodTile {
    let (ox, oz) = (pos.x << SECTION_BITS, pos.z << SECTION_BITS);
    let v = g.valley.as_ref();
    let mut t = LodTile { pos, height: [0; 256], top: [BlockId::AIR; 256], canopy: [0; 256], canopy_block: [BlockId::AIR; 256], water: [0; 8] };
    // leaf blocks of the last biome looked at, with their weights: biomes change slowly, so this is nearly always a hit
    let mut kinds: (u16, Vec<(BlockId, u32)>) = (u16::MAX, Vec::new());
    // 17 x 17 so every cell has a +x and +z neighbour for its slope.
    let mut smp = Vec::with_capacity(17 * 17);
    for j in 0..17 { for i in 0..17 { smp.push(g.terrain.sample(v, ox + i * 2, oz + j * 2)); } }
    for j in 0..16usize { for i in 0..16usize {
        let c = j * 17 + i;
        let s = &smp[c];
        let y = s.y();
        // Slope over 2 m, halved to compare with the per-block steepness of the real column.
        let steep = ((smp[c + 1].y() - y).abs().max((smp[c + 17].y() - y).abs()) + 1) / 2;
        let gr = terrain::classify(g, ox + i as i32 * 2, oz + j as i32 * 2, s, steep);
        let k = i | j << 4;
        if gr.water > y { t.water[k >> 5] |= 1 << (k & 31); t.height[k] = gr.water.clamp(0, 255) as u8; t.top[k] = g.ids.water; }
        else {
            let (x, z) = (ox + i as i32 * 2, oz + j as i32 * 2);
            t.height[k] = y.clamp(0, 255) as u8; t.top[k] = gr.top; t.canopy[k] = trees::canopy(g, x, z, &gr);
            if t.canopy[k] > 0 { t.canopy_block[k] = canopy_block(g, x, z, gr.biome, &mut kinds); }
        }
    } }
    t
}

/// Leaf block of the tree most likely to stand at (x, z), so far woods keep their own colour: the valley's planting rule
/// first, else a pick from the biome's trees by weight. Crowns are a few cells wide, so the pick is shared over 4 x 4 blocks.
fn canopy_block(g: &Generator, x: i32, z: i32, biome: u8, kinds: &mut (u16, Vec<(BlockId, u32)>)) -> BlockId {
    let leaf_of = |t: &TreeDef| g.reg.block_id(t.leaf);
    if let Some((_, Some(t))) = g.valley.as_ref().and_then(|v| v.tree_rule(x, z)) && let Some(t) = g.reg.trees.get(t as usize) { return leaf_of(t); }
    if kinds.0 != biome as u16 {
        kinds.0 = biome as u16;
        kinds.1.clear();
        if let Some(b) = g.reg.biomes.get(biome as usize) {
            for (key, w) in &b.trees { if let Some(t) = g.reg.tree(*key) { let id = leaf_of(t); if !id.is_air() && *w > 0 { kinds.1.push((id, *w as u32)); } } }
        }
    }
    let total: u32 = kinds.1.iter().map(|k| k.1).sum();
    if total == 0 { return BlockId::AIR; }
    let mut pick = crate::noise::hash2(crate::noise::seed32(g.settings.seed, 0xCA91), x >> 2, z >> 2) % total;
    for (id, w) in &kinds.1 { if pick < *w { return *id; } pick -= *w; }
    BlockId::AIR
}
