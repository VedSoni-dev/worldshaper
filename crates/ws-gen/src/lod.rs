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
    let mut t = LodTile { pos, height: [0; 256], top: [BlockId::AIR; 256], canopy: [0; 256], water: [0; 8] };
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
        else { t.height[k] = y.clamp(0, 255) as u8; t.top[k] = gr.top; t.canopy[k] = trees::canopy(g, ox + i as i32 * 2, oz + j as i32 * 2, &gr); }
    } }
    t
}
