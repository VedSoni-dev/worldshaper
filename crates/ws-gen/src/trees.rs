//! Trees. Owned by the features agent; this is the day-one placeholder with the agreed signatures.
//! Small plants (`BiomeDef::plants`) are already placed by pass 1 (biome.rs); trees may overwrite them.
use crate::{ColumnBuf, Generator, Ground};
/// Pass 4: trees of `BiomeDef::trees`, following `Generator::tree_density`. A tree rooted in a neighbour column
/// must still draw the part of its crown that reaches into `buf` (use `g.ground(x, z)` for its root).
pub fn plant(_g: &Generator, _buf: &mut ColumnBuf) {}
/// Height of the leaf cover above the ground at (x, z), 0 = none. Cheap (no column generation): used by
/// `Generator::surface` and LOD tiles, so it only has to look right from far away.
pub fn canopy(g: &Generator, x: i32, z: i32, at: &Ground) -> u8 {
    if at.water > at.y || at.steep >= 3 { return 0; }
    let d = g.tree_density(x, z, at.biome) as u64;
    let h = ws_types::rng::hash_pos(g.salt("canopy"), x >> 1, 0, z >> 1);
    if h % 100 < (d * 6).min(92) { 5 + (h >> 8) as u8 % 4 } else { 0 }
}
