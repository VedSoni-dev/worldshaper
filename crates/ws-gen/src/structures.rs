//! Structures: stamping a `StructureDef` (any rotation, across column borders) and pass 5, which places
//! `Registry::structure_spawns` in the wild.
//!
//! A spawn rule owns a square grid of `spacing` blocks. Each grid cell holds at most one site at a hashed position;
//! the site (anchor, height, rotation) is a pure function of the cell, so every column the building touches stamps
//! its own part and `landmarks` can list sites without generating anything.
use crate::{noise::{hash2, seed32}, valley, ColumnBuf, Generator, Landmark};
use ws_types::*;

/// Footprint (x, z) of a structure after rotation. `rot` counts quarter turns clockwise seen from above:
/// an unrotated door faces south (+z), rot 1 west, rot 2 north, rot 3 east.
#[inline] pub fn rot_size(def: &StructureDef, rot: u8) -> (i32, i32) { let (x, z) = (def.size.0 as i32, def.size.2 as i32); if rot & 1 == 0 { (x, z) } else { (z, x) } }
/// Where local (lx, lz) of the unrotated layout lands inside the rotated footprint.
#[inline] pub fn rot_point(def: &StructureDef, rot: u8, lx: i32, lz: i32) -> (i32, i32) {
    let (sx, sz) = (def.size.0 as i32, def.size.2 as i32);
    match rot & 3 { 0 => (lx, lz), 1 => (sz - 1 - lz, lx), 2 => (sx - 1 - lx, sz - 1 - lz), _ => (lz, sx - 1 - lx) }
}

/// Stamp the part of `def` that lies inside `buf`. `origin` is the world position of the rotated footprint's
/// north-west corner on layer 0. With `foundation`, solid blocks of the bottom layer are extended downwards through
/// air, plants and water until they rest on something (at most 12 blocks).
pub fn stamp(reg: &Registry, def: &StructureDef, origin: BlockPos, rot: u8, buf: &mut ColumnBuf, foundation: bool) {
    let (fx, fz) = rot_size(def, rot);
    let (ox, oz) = buf.origin();
    if origin.x + fx <= ox || origin.x >= ox + 32 || origin.z + fz <= oz || origin.z >= oz + 32 { return; }
    // Palette slot -> cell; None leaves the world alone (unknown block).
    let mut pal = [None; 64];
    let air = sym!("air");
    for (i, k) in def.palette.iter().enumerate().take(64).skip(1) { pal[i] = if *k == air { Some(Cell::AIR) } else { let b = reg.block_id(*k); (!b.is_air()).then_some(Cell::new(b)) }; }
    let under = { let b = reg.block_id(sym!("stonework")); if b.is_air() { reg.block_id(sym!("stone")) } else { b } };
    // What the layout holds at a local position: 0 outside or left alone, 1 cleared, 2 a solid block, 3 anything else.
    let solid = |c: Cell| reg.bprops(c.block()).get(Prop::Solid) > 0 && matches!(reg.block(c.block()).shape, Shape::Cube | Shape::Slab | Shape::Stairs);
    let what = |lx: i32, ly: i32, lz: i32| -> u8 {
        if lx < 0 || ly < 0 || lz < 0 { return 0; }
        let Some(ch) = def.layers.get(ly as usize).and_then(|l| l.get(lz as usize)).and_then(|r| r.as_bytes().get(lx as usize)) else { return 0 };
        match validate::palette_index(*ch).and_then(|i| pal.get(i).copied().flatten()) { None => 0, Some(c) if c.is_air() => 1, Some(c) if solid(c) => 2, _ => 3 }
    };
    // Unrotated side offsets in `Face::SIDES` order (+X, -X, +Z, -Z), and where each side points after rotation.
    const SIDE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let turned = |side: usize| -> u8 {
        let (dx, dz) = SIDE[side];
        let (rx, rz) = match rot & 3 { 0 => (dx, dz), 1 => (-dz, dx), 2 => (-dx, -dz), _ => (dz, -dx) };
        if rx > 0 { 0 } else if rx < 0 { 1 } else if rz > 0 { 2 } else { 3 }
    };
    // Orientation lives in the level nibble (docs/build/meshing.md) and is read off the layout itself, never the world,
    // so every column agrees: ladders hang on the wall behind them, door leaves sit on the outer face of their wall,
    // stairs rise towards the higher neighbour.
    let facing = |shape: Shape, lx: i32, ly: i32, lz: i32| -> u8 {
        match shape {
            Shape::Ladder => (0..4).find(|s| what(lx + SIDE[*s].0, ly, lz + SIDE[*s].1) == 2).map_or(0, turned),
            Shape::Door => {
                let along_x = what(lx - 1, ly, lz) >= 2 || what(lx + 1, ly, lz) >= 2;
                let (a, b) = if along_x { (2, 3) } else { (0, 1) };
                // The outside is the side the layout leaves alone; inside it is cleared.
                let out = if what(lx + SIDE[a].0, ly, lz + SIDE[a].1) <= what(lx + SIDE[b].0, ly, lz + SIDE[b].1) { a } else { b };
                turned(out)
            }
            Shape::Stairs => (0..4).find(|s| what(lx + SIDE[*s].0, ly + 1, lz + SIDE[*s].1) >= 2).or_else(|| (0..4).find(|s| what(lx + SIDE[*s].0, ly, lz + SIDE[*s].1) == 2)).map_or(0, turned),
            // A slab under a ceiling with nothing below it is the upper half.
            Shape::Slab => (what(lx, ly - 1, lz) == 1 && what(lx, ly + 1, lz) == 2) as u8,
            _ => 0,
        }
    };
    for (ly, layer) in def.layers.iter().enumerate().take(def.size.1 as usize) {
        let y = origin.y + ly as i32;
        for (lz, row) in layer.iter().enumerate().take(def.size.2 as usize) {
            for (lx, ch) in row.bytes().enumerate().take(def.size.0 as usize) {
                let Some(mut cell) = validate::palette_index(ch).and_then(|i| pal.get(i).copied().flatten()) else { continue };
                let (rx, rz) = rot_point(def, rot, lx as i32, lz as i32);
                let (x, z) = (origin.x + rx, origin.z + rz);
                if buf.index(x, y, z).is_none() { continue; }
                if !cell.is_air() {
                    let shape = reg.block(cell.block()).shape;
                    if matches!(shape, Shape::Ladder | Shape::Door | Shape::Stairs | Shape::Slab) { cell = cell.set_level(facing(shape, lx as i32, ly as i32, lz as i32)); }
                }
                buf.set(x, y, z, cell);
                if foundation && ly == 0 && !cell.is_air() && reg.bprops(cell.block()).get(Prop::Solid) > 0 {
                    for d in 1..=12 {
                        let c = buf.get(x, y - d, z);
                        if y - d < 1 || (!c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0) { break; }
                        buf.set(x, y - d, z, Cell::new(under));
                    }
                }
            }
        }
    }
}

/// One placed structure of a spawn rule.
#[derive(Clone, Copy, Debug)]
pub struct Site { pub def: u16, /** Centre of the footprint, on the floor layer. */ pub anchor: BlockPos, /** Corner of the rotated footprint on layer 0. */ pub origin: BlockPos, pub rot: u8, pub underground: bool }

/// Largest distance from a site's anchor to any of its blocks, horizontally.
const HALF_MAX: i32 = 24;

/// The site of spawn rule `si` in grid cell (gx, gz), if one exists. Pure; costs a few ground samples when the dice pass.
pub fn site(g: &Generator, si: usize, gx: i32, gz: i32) -> Option<Site> {
    let sp = g.reg.structure_spawns.get(si)?;
    let di = *g.reg.structure_ix.get(&sp.structure)?;
    let def = &g.reg.structures[di as usize];
    let spacing = (sp.spacing as i32).max(48);
    let h = hash2(seed32(g.settings.seed, 0x57A0 + si as u32), gx, gz);
    if h % 100 >= sp.chance_pct as u32 { return None; }
    let h2 = hash2(h, gz, gx);
    let (ax, az) = (gx.wrapping_mul(spacing) + (h2 % spacing as u32) as i32, gz.wrapping_mul(spacing) + (h2 / 7919 % spacing as u32) as i32);
    let lim = g.settings.size.half_extent().min(WORLD_LIMIT) - 64;
    if ax.abs() > lim || az.abs() > lim { return None; }
    // The authored valley keeps its own buildings.
    if g.valley.is_some() && ax.abs() < valley::HALF + valley::BLEND + HALF_MAX && az.abs() < valley::HALF + valley::BLEND + HALF_MAX { return None; }
    let rot = (h >> 20 & 3) as u8;
    let (fx, fz) = rot_size(def, rot);
    let gr = g.ground(ax, az);
    if !sp.biomes.is_empty() {
        let surface = g.reg.biomes.get(gr.biome as usize).map(|b| b.key).unwrap_or(Sym::NONE);
        if !sp.biomes.contains(&surface) { return None; }
    }
    let (sink, sy) = (def.sink as i32, def.size.1 as i32);
    let y0 = if sp.underground {
        let (lo, hi) = (sp.y_min.max(6) as i32, (sp.y_max as i32).max(sp.y_min as i32 + 1).max(7));
        let floor = lo + (h >> 8) as i32 % (hi - lo + 1);
        // Stay inside the rock, well below the ground and any water.
        if floor + sy - sink > gr.y - 6 { return None; }
        floor - sink
    } else {
        let wet = def.tags.contains(&sym!("water"));
        if wet != (gr.water > gr.y) { return None; }
        if wet { if gr.water - gr.y < 3 { return None; } } else if gr.steep > 2 { return None; }
        if (sp.y_min > 0 && gr.y < sp.y_min as i32) || (sp.y_max > 0 && gr.y > sp.y_max as i32) { return None; }
        // Reasonably level ground under the whole footprint.
        let (hx, hz) = (fx / 2, fz / 2);
        for (dx, dz) in [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
            let c = g.ground(ax + dx, az + dz);
            if (c.y - gr.y).abs() > 2 || (c.water > c.y) != wet { return None; }
        }
        // Layer `sink` replaces the top ground block; in water the hull rests on the bed.
        gr.y + if wet { 1 } else { 0 } - sink
    };
    if y0 < 2 || y0 + sy >= WORLD_HEIGHT { return None; }
    Some(Site { def: di, anchor: BlockPos::new(ax, y0 + sink, az), origin: BlockPos::new(ax - fx / 2, y0, az - fz / 2), rot, underground: sp.underground })
}

/// Calls `f` for every site whose anchor lies in the box (inclusive).
fn sites_in(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, f: &mut dyn FnMut(usize, Site)) {
    for (si, sp) in g.reg.structure_spawns.iter().enumerate() {
        let spacing = (sp.spacing as i32).max(48);
        for gz in z0.div_euclid(spacing)..=z1.div_euclid(spacing) { for gx in x0.div_euclid(spacing)..=x1.div_euclid(spacing) {
            // Cheap reject before any terrain is sampled: the anchor must fall inside the box.
            let h = hash2(seed32(g.settings.seed, 0x57A0 + si as u32), gx, gz);
            if h % 100 >= sp.chance_pct as u32 { continue; }
            let h2 = hash2(h, gz, gx);
            let (ax, az) = (gx.wrapping_mul(spacing) + (h2 % spacing as u32) as i32, gz.wrapping_mul(spacing) + (h2 / 7919 % spacing as u32) as i32);
            if ax < x0 || ax > x1 || az < z0 || az > z1 { continue; }
            if let Some(s) = site(g, si, gx, gz) { f(si, s); }
        } }
    }
}

/// Pass 5: stamp `Registry::structure_spawns`.
pub fn place(g: &Generator, buf: &mut ColumnBuf) {
    if g.reg.structure_spawns.is_empty() { return; }
    let (ox, oz) = buf.origin();
    let reg = &g.reg;
    sites_in(g, ox - HALF_MAX, oz - HALF_MAX, ox + 31 + HALF_MAX, oz + 31 + HALF_MAX, &mut |_, s| {
        stamp(reg, &reg.structures[s.def as usize], s.origin, s.rot, buf, !s.underground);
    });
}

/// Append generated structures whose anchor may lie within r blocks of (x, z). The caller filters by exact distance.
pub fn landmarks(g: &Generator, x: i32, z: i32, r: i32, out: &mut Vec<Landmark>) {
    let r = r.clamp(0, 2048);
    sites_in(g, x - r, z - r, x + r, z + r, &mut |_, s| {
        let def = &g.reg.structures[s.def as usize];
        out.push(Landmark { key: def.key, name: def.name.clone(), at: s.anchor, r: (def.size.0.max(def.size.2) as u16).div_ceil(2) });
    });
    crate::caves::landmarks(g, x, z, r, out);
}
