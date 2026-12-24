//! Ore veins, pass 3. `OreDef::per_column_x100` veins start in every column; a vein is a short random walk that may
//! cross the border, so each column also replays the veins of its eight neighbours and keeps the cells that fall inside.
//! A vein's path never depends on what it meets: only the writes are filtered by `hosts`.
//! Depths in content are for sea level 96 and shift with the world's sea level.
use crate::{caves, ColumnBuf, Generator};
use ws_types::*;

/// Furthest a vein strays from its start.
const STRAY: i32 = 6;

/// Pass 3: `Registry::ores` into their host blocks.
pub fn place(g: &Generator, buf: &mut ColumnBuf) {
    let reg = &*g.reg;
    if reg.ores.is_empty() { return; }
    let (ox, oz) = buf.origin();
    let dy = g.settings.sea_level as i32 - DEFAULT_SEA_LEVEL;
    let salt = g.salt("ores");
    let stone_tag = sym!("stone");
    // Surface biome of each of the nine columns, sampled at its middle and only when an ore asks.
    let mut col_biome = [Sym::NONE; 9];
    let mut known = [false; 9];
    for (oi, ore) in reg.ores.iter().enumerate() {
        let block = reg.block_id(ore.block);
        if block.is_air() || ore.per_column_x100 == 0 { continue; }
        let mut hosts = ArrayVec::<BlockId, 8>::new();
        for h in &ore.hosts { let b = reg.block_id(*h); if !b.is_air() { let _ = hosts.try_push(b); } }
        let any_stone = ore.hosts.is_empty();
        let (lo, hi) = ((ore.y_min as i32 + dy).clamp(1, 250), (ore.y_max as i32 + dy).clamp(1, 250));
        if hi < lo { continue; }
        let peak = if ore.y_peak == 0 { (lo + hi) / 2 } else { (ore.y_peak as i32 + dy).clamp(lo, hi) };
        let span = (hi - lo) as f32;
        let mode = if span > 0.0 { (peak - lo) as f32 / span } else { 0.5 };
        let (vmin, vmax) = (ore.vein_min.max(1) as i32, ore.vein_max.max(ore.vein_min).max(1) as i32);
        let seam = vmax >= 12;
        let liquid = reg.bprops(block).get(Prop::Fluid) > 0;
        for nz in -1..=1 { for nx in -1..=1 {
            let (hx, hz) = (buf.pos.x + nx, buf.pos.z + nz);
            let mut r = Rng::from_seed(rng::hash_pos(salt ^ (oi as u64).wrapping_mul(0x9E37_79B9), hx, 0, hz));
            let n = ore.per_column_x100 as u32 / 100 + (r.below(100) < ore.per_column_x100 as u32 % 100) as u32;
            for _ in 0..n {
                let (x, z) = (hx * 32 + r.below(32) as i32, hz * 32 + r.below(32) as i32);
                // Triangular spread around the peak depth.
                let u = r.f32();
                let t = if u < mode { (u * mode).sqrt() } else { 1.0 - ((1.0 - u) * (1.0 - mode)).sqrt() };
                let y = lo + (t * span) as i32;
                let size = r.range(vmin, vmax);
                let mut walk = Rng::from_seed(r.next_u64());
                if x + STRAY < ox || x - STRAY >= ox + 32 || z + STRAY < oz || z - STRAY >= oz + 32 { continue; }
                if !ore.biomes.is_empty() {
                    let k = ((nx + 1) + (nz + 1) * 3) as usize;
                    if !known[k] { known[k] = true; let b = g.ground(hx * 32 + 16, hz * 32 + 16).biome; col_biome[k] = reg.biomes.get(b as usize).map_or(Sym::NONE, |b| b.key); }
                    if !ore.biomes.contains(&col_biome[k]) && !caves::cave_biome(g, x, y, z).is_some_and(|b| ore.biomes.contains(&b)) { continue; }
                }
                let (mut px, mut py, mut pz) = (x, y, z);
                for _ in 0..size {
                    if let Some(i) = buf.index(px, py, pz) {
                        let b = buf.cells[i].block();
                        if (hosts.contains(&b) || (any_stone && !b.is_air() && reg.block(b).tags.contains(&stone_tag))) && (!liquid || enclosed(buf, px, py, pz)) { buf.cells[i] = Cell::new(block); }
                    }
                    // Seams lie flat; other veins clump.
                    let step = walk.below(if seam { 14 } else { 6 });
                    match step { 0 => px += 1, 1 => px -= 1, 2 => pz += 1, 3 => pz -= 1, 4 => py += 1, 5 => py -= 1, _ => if step & 1 == 0 { px += if step & 2 == 0 { 1 } else { -1 } } else { pz += if step & 2 == 0 { 1 } else { -1 } } }
                    if (px - x).abs() > STRAY || (pz - z).abs() > STRAY || (py - y).abs() > STRAY { (px, py, pz) = (x, y, z); }
                }
            }
        } }
    }
}

/// A liquid pocket may only replace rock that has no open cell beside or under it, and never on the column's rim,
/// where the neighbour cannot be seen.
fn enclosed(buf: &ColumnBuf, x: i32, y: i32, z: i32) -> bool {
    [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)].iter().all(|d| buf.index(x + d.0, y + d.1, z + d.2).is_some_and(|i| !buf.cells[i].is_air()))
}
