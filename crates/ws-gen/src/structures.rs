//! Structures: stamping a `StructureDef` (any rotation, across column borders) and pass 5, which places
//! `Registry::structure_spawns` in the wild. Also answers "which structure is this block part of" (`Generator::structure_at`)
//! and rolls what a crate of a structure holds (`Generator::crate_loot`), both without generating anything.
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
    // What the layout holds at a local position: 0 outside or left alone, 1 cleared, 2 a solid cube, 3 anything else, 4 a slab or stairs.
    let kind = |c: Cell| { let d = reg.block(c.block()); if reg.bprops(c.block()).get(Prop::Solid) == 0 { 3 } else { match d.shape { Shape::Cube => 2, Shape::Slab | Shape::Stairs => 4, _ => 3 } } };
    let what = |lx: i32, ly: i32, lz: i32| -> u8 {
        if lx < 0 || ly < 0 || lz < 0 { return 0; }
        let Some(ch) = def.layers.get(ly as usize).and_then(|l| l.get(lz as usize)).and_then(|r| r.as_bytes().get(lx as usize)) else { return 0 };
        match validate::palette_index(*ch).and_then(|i| pal.get(i).copied().flatten()) { None => 0, Some(c) if c.is_air() => 1, Some(c) => kind(c) }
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
                let along_x = matches!(what(lx - 1, ly, lz), 2 | 4) || matches!(what(lx + 1, ly, lz), 2 | 4);
                let (a, b) = if along_x { (2, 3) } else { (0, 1) };
                // The outside is the side the layout leaves alone; inside it is cleared.
                let out = if what(lx + SIDE[a].0, ly, lz + SIDE[a].1) == 0 || what(lx + SIDE[b].0, ly, lz + SIDE[b].1) != 0 { a } else { b };
                turned(out)
            }
            Shape::Stairs => (0..4).find(|s| matches!(what(lx + SIDE[*s].0, ly + 1, lz + SIDE[*s].1), 2 | 4)).or_else(|| (0..4).find(|s| what(lx + SIDE[*s].0, ly, lz + SIDE[*s].1) == 2)).map_or(0, turned),
            // A slab with no footing that hangs off a wall (a flower box, a shelf, an awning on a wall) is the upper half.
            Shape::Slab => (!matches!(what(lx, ly - 1, lz), 2 | 4) && ly > 0 && (0..4).any(|s| what(lx + SIDE[s].0, ly, lz + SIDE[s].1) == 2)) as u8,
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
                    // Liquids are stamped as sources (level 15): a pool stays a pool, and a pocket that is opened keeps pouring.
                    if shape == Shape::Liquid { cell = cell.set_level(15); }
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

/// Free ground kept between two finds.
const GAP: i32 = 6;
/// The site of spawn rule `si` in grid cell (gx, gz), if one exists. Pure; costs a few ground samples when the dice pass.
/// Two finds never share ground: where footprints (plus `GAP`) of two surface sites or of two underground sites meet, the rule
/// that comes first in `Registry::structure_spawns` keeps the place.
pub fn site(g: &Generator, si: usize, gx: i32, gz: i32) -> Option<Site> {
    let s = site_alone(g, si, gx, gz)?;
    let (fx, fz) = rot_size(&g.reg.structures[s.def as usize], s.rot);
    let (x0, z0, x1, z1) = (s.origin.x - GAP, s.origin.z - GAP, s.origin.x + fx - 1 + GAP, s.origin.z + fz - 1 + GAP);
    // The one-of-a-kind places were chosen first and keep theirs.
    if uniques(g).iter().any(|u| u.site.underground == s.underground && { let (ufx, ufz) = rot_size(&g.reg.structures[u.site.def as usize], u.site.rot); u.site.origin.x <= x1 + 6 && u.site.origin.x + ufx > x0 - 6 && u.site.origin.z <= z1 + 6 && u.site.origin.z + ufz > z0 - 6 }) { return None; }
    // Villages keep their ground; what lies deep under them is nobody's business.
    if !s.underground && crate::settlements::claims(g, x0, z0, x1, z1) { return None; }
    for (sj, sp) in g.reg.structure_spawns.iter().enumerate().take(si) {
        if sp.underground != s.underground { continue; }
        let spacing = (sp.spacing as i32).max(48);
        for cz in (z0 - HALF_MAX).div_euclid(spacing)..=(z1 + HALF_MAX).div_euclid(spacing) { for cx in (x0 - HALF_MAX).div_euclid(spacing)..=(x1 + HALF_MAX).div_euclid(spacing) {
            // Hash only: where that cell's candidate would stand.
            let h = hash2(seed32(g.settings.seed, 0x57A0 + sj as u32), cx, cz);
            if h % 100 >= sp.chance_pct as u32 { continue; }
            let h2 = hash2(h, cz, cx);
            let (ax, az) = (cx.wrapping_mul(spacing) + (h2 % spacing as u32) as i32, cz.wrapping_mul(spacing) + (h2 / 7919 % spacing as u32) as i32);
            if ax < x0 - HALF_MAX || ax > x1 + HALF_MAX || az < z0 - HALF_MAX || az > z1 + HALF_MAX { continue; }
            let Some(o) = site_alone(g, sj, cx, cz) else { continue };
            let (ofx, ofz) = rot_size(&g.reg.structures[o.def as usize], o.rot);
            if o.origin.x <= x1 && o.origin.x + ofx > x0 && o.origin.z <= z1 && o.origin.z + ofz > z0 { return None; }
        } }
    }
    Some(s)
}
/// `site` without the neighbour test.
fn site_alone(g: &Generator, si: usize, gx: i32, gz: i32) -> Option<Site> {
    let sp = g.reg.structure_spawns.get(si)?;
    if sp.spacing == 0 { return None; }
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

/// A place the world has exactly one of: a spawn rule with `spacing: 0`. `chance_pct` is then its distance from the origin in
/// hundreds of blocks; the direction comes from the structure's key. Story sites, clue spots and boss arenas are placed this way.
#[derive(Clone, Copy, Debug)]
pub struct Unique { pub rule: u16, pub site: Site }

/// The unique places of this world, in rule order. Found once per generator (a search over real ground, some tens of milliseconds)
/// and then shared by every thread.
pub fn uniques(g: &Generator) -> &[Unique] { g.story.get_or_init(|| uniques_new(g)) }

fn uniques_new(g: &Generator) -> Vec<Unique> {
    let mut out: Vec<Unique> = Vec::new();
    let lim = g.settings.size.half_extent().min(WORLD_LIMIT) - 96;
    for (si, sp) in g.reg.structure_spawns.iter().enumerate() {
        if sp.spacing != 0 { continue; }
        let Some(&di) = g.reg.structure_ix.get(&sp.structure) else { continue };
        let def = &g.reg.structures[di as usize];
        let h = hash2(seed32(g.settings.seed, 0x0E1F), (rng::hash_str(def.key.as_str()) & 0x7FFF_FFFF) as i32, 7);
        let a0 = (h % 6283) as f32 / 1000.0;
        let dist = (sp.chance_pct as f32 * 100.0).min(lim as f32 - 200.0).max(420.0);
        let (tx, tz) = (a0.cos() * dist, a0.sin() * dist);
        let rot = (h >> 20 & 3) as u8;
        let (fx, fz) = rot_size(def, rot);
        let (sink, sy) = (def.sink as i32, def.size.1 as i32);
        let wet = def.tags.contains(&sym!("water"));
        let slack = if def.tags.contains(&sym!("arena")) { 5 } else { 3 };
        // Outward from the wished-for spot in rings 56 blocks apart; first the right biome, then anywhere that will hold it.
        let mut found = None;
        'search: for any_biome in [false, true] { for k in 0..=if any_biome { 20 } else { 44 } {
            let m = (k * 6).max(1);
            for j in 0..m {
                let a = a0 * 1.7 + j as f32 * std::f32::consts::TAU / m as f32;
                let (ax, az) = ((tx + a.cos() * k as f32 * 56.0) as i32, (tz + a.sin() * k as f32 * 56.0) as i32);
                if ax.abs() > lim || az.abs() > lim { continue; }
                if g.valley.is_some() && ax.abs() < valley::HALF + valley::BLEND + HALF_MAX && az.abs() < valley::HALF + valley::BLEND + HALF_MAX { continue; }
                let gr = g.ground(ax, az);
                if !any_biome && !sp.biomes.is_empty() && !g.reg.biomes.get(gr.biome as usize).is_some_and(|b| sp.biomes.contains(&b.key)) { continue; }
                let y0 = if sp.underground {
                    let (lo, hi) = (sp.y_min.max(6) as i32, (sp.y_max as i32).max(sp.y_min as i32 + 1).max(7));
                    let floor = lo + (h >> 8) as i32 % (hi - lo + 1);
                    if floor + sy - sink > gr.y - 6 || gr.water > gr.y { continue; }
                    floor - sink
                } else {
                    if wet != (gr.water > gr.y) || (wet && gr.water - gr.y < 3) { continue; }
                    if !wet && sp.y_min > 0 && gr.y < sp.y_min as i32 { continue; }
                    let (hx, hz) = (fx / 2, fz / 2);
                    let mut ok = true;
                    for (dx, dz) in [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz), (0, -hz), (0, hz), (-hx, 0), (hx, 0)] { let c = g.ground(ax + dx, az + dz); if (c.y - gr.y).abs() > slack || (c.water > c.y) != wet { ok = false; break; } }
                    if !ok { continue; }
                    gr.y + if wet { 1 } else { 0 } - sink
                };
                if y0 < 2 || y0 + sy >= WORLD_HEIGHT { continue; }
                let origin = BlockPos::new(ax - fx / 2, y0, az - fz / 2);
                let (x0, z0, x1, z1) = (origin.x - 12, origin.z - 12, origin.x + fx + 11, origin.z + fz + 11);
                if !sp.underground && crate::settlements::claims(g, x0, z0, x1, z1) { continue; }
                if out.iter().any(|u| u.site.underground == sp.underground && { let (ufx, ufz) = rot_size(&g.reg.structures[u.site.def as usize], u.site.rot); u.site.origin.x <= x1 && u.site.origin.x + ufx > x0 && u.site.origin.z <= z1 && u.site.origin.z + ufz > z0 }) { continue; }
                found = Some(Site { def: di, anchor: BlockPos::new(ax, y0 + sink, az), origin, rot, underground: sp.underground });
                break 'search;
            }
        } }
        if let Some(site) = found { out.push(Unique { rule: si as u16, site }); }
    }
    out
}

/// Calls `f` for every site whose anchor lies in the box (inclusive).
fn sites_in(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, f: &mut dyn FnMut(usize, Site)) {
    for u in uniques(g) { if u.site.anchor.x >= x0 && u.site.anchor.x <= x1 && u.site.anchor.z >= z0 && u.site.anchor.z <= z1 { f(u.rule as usize, u.site); } }
    for (si, sp) in g.reg.structure_spawns.iter().enumerate() {
        if sp.spacing == 0 { continue; }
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

/// No tree takes root this close to a footprint: finds, and the wide open ground round story places and arenas. (`clear_box`
/// still uses `CLEAR` for leaves over the buildings of a village.)
const CLEAR: i32 = 4;
const CLEAR_WIDE: i32 = 14;
fn clear_width(def: &StructureDef) -> i32 { if def.tags.contains(&sym!("story")) || def.tags.contains(&sym!("arena")) { CLEAR_WIDE } else { CLEAR } }
/// Boxes (x0, z0, x1, z1) round the surface finds near a box of ground in which no tree takes root.
pub(crate) fn clearings(g: &Generator, x0: i32, z0: i32, x1: i32, z1: i32, out: &mut Vec<(i32, i32, i32, i32)>) {
    let m = HALF_MAX + CLEAR_WIDE;
    sites_in(g, x0 - m, z0 - m, x1 + m, z1 + m, &mut |_, s| {
        let def = &g.reg.structures[s.def as usize];
        if s.underground || def.tags.contains(&sym!("water")) { return; }
        let ((fx, fz), p) = (rot_size(def, s.rot), clear_width(def));
        out.push((s.origin.x - p, s.origin.z - p, s.origin.x + fx - 1 + p, s.origin.z + fz - 1 + p));
    });
}
/// The trees round a find were never planted (`clearings`); what is left to do is to cut back the crown of a giant that reaches over it.
/// Works per column like everything else, from the site alone.
fn clear_trees(def: &StructureDef, s: &Site, buf: &mut ColumnBuf, woody: &[u8]) {
    let (fx, fz) = rot_size(def, s.rot);
    let (ox, oz) = buf.origin();
    let pad = 1;
    let (x0, x1) = ((s.origin.x - pad).max(ox), (s.origin.x + fx - 1 + pad).min(ox + 31));
    let (z0, z1) = ((s.origin.z - pad).max(oz), (s.origin.z + fz - 1 + pad).min(oz + 31));
    let (y0, y1) = ((s.anchor.y - 3).max(1), (s.anchor.y + 56).min(WORLD_HEIGHT - 1));
    for z in z0..=z1 { for x in x0..=x1 {
        for y in y0..=y1 {
            let c = buf.get(x, y, z);
            if c.is_air() { continue; }
            match woody.get(c.block().0 as usize) { Some(1) => { buf.set(x, y, z, Cell::AIR); } Some(2) => { buf.set(x, y, z, Cell::AIR); } _ => {} }
        }
    } }
}

/// Clear trees from a box of ground (trunks one block outside it, leaves `CLEAR` outside). `soft`: 1 trunk, 2 leaves, per block id.
pub(crate) fn clear_box(buf: &mut ColumnBuf, bx: i32, bz: i32, fx: i32, fz: i32, y0: i32, soft: &[u8]) {
    let (ox, oz) = buf.origin();
    let (x0, x1) = ((bx - CLEAR).max(ox), (bx + fx - 1 + CLEAR).min(ox + 31));
    let (z0, z1) = ((bz - CLEAR).max(oz), (bz + fz - 1 + CLEAR).min(oz + 31));
    for z in z0..=z1 { for x in x0..=x1 {
        let out = (bx - x).max(x - (bx + fx - 1)).max(bz - z).max(z - (bz + fz - 1)).max(0);
        for y in y0.max(1)..=(y0 + 58).min(WORLD_HEIGHT - 1) {
            let c = buf.get(x, y, z);
            if c.is_air() { continue; }
            match soft.get(c.block().0 as usize) { Some(1) if out <= 1 => { buf.set(x, y, z, Cell::AIR); } Some(2) => { buf.set(x, y, z, Cell::AIR); } _ => {} }
        }
    } }
}
/// Footprints (x0, z0, x1, z1, two blocks wider than the layout) of the surface finds that touch this column.
pub(crate) fn footprints(g: &Generator, ox: i32, oz: i32, out: &mut Vec<(i32, i32, i32, i32)>) {
    sites_in(g, ox - HALF_MAX, oz - HALF_MAX, ox + 31 + HALF_MAX, oz + 31 + HALF_MAX, &mut |_, s| {
        if s.underground { return; }
        let (fx, fz) = rot_size(&g.reg.structures[s.def as usize], s.rot);
        out.push((s.origin.x - 2, s.origin.z - 2, s.origin.x + fx + 1, s.origin.z + fz + 1));
    });
}

/// Pass 5: stamp `Registry::structure_spawns`.
pub fn place(g: &Generator, buf: &mut ColumnBuf) {
    if g.reg.structure_spawns.is_empty() { return; }
    let (ox, oz) = buf.origin();
    let reg = &g.reg;
    // Tree pass output a structure pushes aside: 1 trunk, 2 leaves and what hangs from them. Built on the first site only.
    let mut woody: Vec<u8> = Vec::new();
    sites_in(g, ox - HALF_MAX - CLEAR_WIDE, oz - HALF_MAX - CLEAR_WIDE, ox + 31 + HALF_MAX + CLEAR_WIDE, oz + 31 + HALF_MAX + CLEAR_WIDE, &mut |_, s| {
        let def = &reg.structures[s.def as usize];
        if !s.underground && !def.tags.contains(&sym!("water")) {
            if woody.is_empty() {
                let (trunk, leaf, plant) = (sym!("trunk"), sym!("leaf"), sym!("plant"));
                woody = reg.blocks.iter().map(|b| if b.tags.contains(&trunk) { 1 } else if b.tags.contains(&leaf) || (b.shape == Shape::Hanging && (b.tags.contains(&plant) || b.tags.contains(&sym!("natural")))) { 2 } else { 0 }).collect();
            }
            clear_trees(def, &s, buf, &woody);
        }
        stamp(reg, def, s.origin, s.rot, buf, !s.underground);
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

/// A block that belongs to a placed structure.
#[derive(Clone, Copy, Debug)]
pub struct Hit { pub def: u16, /** Corner of the rotated footprint on layer 0. */ pub origin: BlockPos, pub rot: u8, /** Position in the unrotated layout (x, layer, z). */ pub local: (u8, u8, u8) }

/// Layout position of world `pos` for a structure stamped at `origin` with `rot`; None outside its box. Inverse of `rot_point`.
pub fn local_of(def: &StructureDef, origin: BlockPos, rot: u8, pos: BlockPos) -> Option<(u8, u8, u8)> {
    let (fx, fz) = rot_size(def, rot);
    let (rx, ly, rz) = (pos.x - origin.x, pos.y - origin.y, pos.z - origin.z);
    if rx < 0 || rz < 0 || ly < 0 || rx >= fx || rz >= fz || ly >= def.size.1 as i32 { return None; }
    let (sx, sz) = (def.size.0 as i32, def.size.2 as i32);
    let (lx, lz) = match rot & 3 { 0 => (rx, rz), 1 => (rz, sz - 1 - rx), 2 => (sx - 1 - rx, sz - 1 - rz), _ => (sx - 1 - rz, rx) };
    Some((lx as u8, ly as u8, lz as u8))
}
/// Palette slot the layout writes at a local position; None where it leaves the world alone.
fn slot(def: &StructureDef, l: (u8, u8, u8)) -> Option<usize> {
    let ch = *def.layers.get(l.1 as usize)?.get(l.2 as usize)?.as_bytes().get(l.0 as usize)?;
    validate::palette_index(ch).filter(|i| *i < def.palette.len())
}

/// The structure that wrote the block at `pos`: valley buildings first, then wild sites. Where two boxes overlap, the one whose
/// layout really sets this cell wins. Costs a few hashes per spawn rule; no terrain is generated.
pub fn hit(g: &Generator, pos: BlockPos) -> Option<Hit> {
    let reg = &g.reg;
    let mut loose: Option<Hit> = None;
    if let Some(v) = &g.valley && pos.x.abs() < valley::HALF + valley::BLEND && pos.z.abs() < valley::HALF + valley::BLEND {
        let dy = g.settings.sea_level as i32 - 96;
        for &(key, x, y, z, rot) in valley::STAMPS {
            if (pos.x - x).unsigned_abs() > 64 || (pos.z - z).unsigned_abs() > 64 { continue; }
            let Some(&di) = reg.structure_ix.get(&Sym::new(key)) else { continue };
            let def = &reg.structures[di as usize];
            let origin = BlockPos::new(x, if y == 0 { v.top(x + 1, z + 1) + 1 } else { y + dy }, z);
            if let Some(local) = local_of(def, origin, rot, pos) {
                let h = Hit { def: di, origin, rot, local };
                if slot(def, local).is_some() { return Some(h); }
                loose.get_or_insert(h);
            }
        }
    }
    let mut exact: Option<Hit> = None;
    sites_in(g, pos.x - HALF_MAX, pos.z - HALF_MAX, pos.x + HALF_MAX, pos.z + HALF_MAX, &mut |_, s| {
        if exact.is_some() { return; }
        let def = &reg.structures[s.def as usize];
        if let Some(local) = local_of(def, s.origin, s.rot, pos) {
            let h = Hit { def: s.def, origin: s.origin, rot: s.rot, local };
            if slot(def, local).is_some() { exact = Some(h); } else { loose.get_or_insert(h); }
        }
    });
    exact.or(loose)
}

/// The loot table of a structure: the table named like the structure, else the table named like one of its tags (last tag first,
/// so `["find", "camp"]` tries `camp` before `find`).
pub fn table<'a>(reg: &'a Registry, def: &StructureDef) -> Option<&'a LootDef> {
    let by = |k: Sym| reg.loot.iter().find(|l| l.key == k);
    by(def.key).or_else(|| def.tags.iter().rev().find_map(|t| by(*t)))
}
/// The one crate of a layout that also gets the `<structure>_relic` table: a strongbox if the layout has one, else its lowest crate.
pub fn chief_crate(reg: &Registry, def: &StructureDef) -> Option<(u8, u8, u8)> {
    let strong = sym!("strongbox");
    let mut first = None;
    for (ly, layer) in def.layers.iter().enumerate().take(def.size.1 as usize) {
        for (lz, row) in layer.iter().enumerate().take(def.size.2 as usize) {
            for (lx, ch) in row.bytes().enumerate().take(def.size.0 as usize) {
                let Some(k) = validate::palette_index(ch).and_then(|i| def.palette.get(i)) else { continue };
                if *k == strong { return Some((lx as u8, ly as u8, lz as u8)); }
                if first.is_none() && reg.block_by_key(*k).is_some_and(|b| b.role == BlockRole::Crate) { first = Some((lx as u8, ly as u8, lz as u8)); }
            }
        }
    }
    first
}
fn roll(t: &LootDef, rng: &mut Rng, all: bool, out: &mut Vec<ItemStack>) {
    let mut add = |p: &LootPick, rng: &mut Rng| {
        let n = rng.range(p.min.max(1) as i32, p.max.max(p.min).max(1) as i32) as u16;
        // A spell is a page: one is enough. Everything else stacks.
        if let Some(s) = out.iter_mut().find(|s| s.thing == p.thing && s.material == p.material) { if p.thing.kind != ThingKind::Spell { s.count = s.count.saturating_add(n); } return; }
        let mut s = ItemStack::new(p.thing, if p.thing.kind == ThingKind::Spell { 1 } else { n }); s.material = p.material; out.push(s);
    };
    if all { for p in &t.picks { add(p, rng); } return; }
    let w: Vec<u32> = t.picks.iter().map(|p| p.weight as u32).collect();
    for _ in 0..rng.range(t.rolls_min as i32, t.rolls_max.max(t.rolls_min) as i32) { if let Some(i) = rng.weighted(&w) { add(&t.picks[i], rng); } }
}

impl Generator {
    /// Every one-of-a-kind place of this world: (structure key, centre of its footprint on the floor layer). Story sites (`leaf_*`,
    /// `the_struck_page`), clue spots (`clue_*`) and boss arenas (`arena_*`). The same world always gives the same list.
    pub fn story_places(&self) -> Vec<(Sym, BlockPos)> { uniques(self).iter().map(|u| (self.reg.structures[u.site.def as usize].key, u.site.anchor)).collect() }
    /// Where one of them is.
    pub fn story_place(&self, key: Sym) -> Option<BlockPos> { uniques(self).iter().find(|u| self.reg.structures[u.site.def as usize].key == key).map(|u| u.site.anchor) }
    /// World position of a marked block of a unique place: the first cell of its layout that holds `block` (the strongbox of a Leaf
    /// site, the altar of an arena, the bell to ring). None if the place or the block is not there.
    pub fn story_block(&self, key: Sym, block: Sym) -> Option<BlockPos> {
        let u = uniques(self).iter().find(|u| self.reg.structures[u.site.def as usize].key == key)?;
        let def = &self.reg.structures[u.site.def as usize];
        for ly in 0..def.size.1 { for lz in 0..def.size.2 { for lx in 0..def.size.0 {
            if slot(def, (lx, ly, lz)).is_some_and(|i| def.palette[i] == block) { let (rx, rz) = rot_point(def, u.site.rot, lx as i32, lz as i32); return Some(BlockPos::new(u.site.origin.x + rx, u.site.origin.y + ly as i32, u.site.origin.z + rz)); }
        } } }
        None
    }
    /// Key of the structure that the block at `pos` belongs to (a Wrenfold building or a find of the wild), or None.
    /// Pure and cheap (microseconds): nothing is generated, so the sim may call it whenever a crate is first opened.
    pub fn structure_at(&self, pos: BlockPos) -> Option<Sym> { hit(self, pos).map(|h| self.reg.structures[h.def as usize].key) }
    /// What the crate at `pos` holds the first time it is opened: rolls of the structure's loot table (`structures::table`), plus,
    /// in the structure's chief crate only, every pick of `<structure>_relic`. Empty outside structures and where no table fits.
    /// The same world and position always give the same stacks. A stack whose thing is a Spell is a page: learn it, do not store it.
    pub fn crate_loot(&self, pos: BlockPos) -> Vec<ItemStack> {
        let mut out = Vec::new();
        let Some(h) = hit(self, pos) else {
            // A crate in a village of the wild: the table of the kind of building, or `ruin` where nobody lives.
            if let Some((kind, abandoned)) = crate::settlements::building_at(self, pos) {
                let key = Sym::new(if abandoned { "ruin" } else { kind.loot() });
                let at = (pos.x as u32 as u64) | (pos.z as u32 as u64) << 32;
                let mut rng = Rng::new(self.settings.seed, pos.y as u64, at, 0x1008);
                if let Some(t) = self.reg.loot.iter().find(|l| l.key == key) { roll(t, &mut rng, false, &mut out); }
            }
            return out;
        };
        let def = &self.reg.structures[h.def as usize];
        let at = (pos.x as u32 as u64) | (pos.z as u32 as u64) << 32;
        let mut rng = Rng::new(self.settings.seed, pos.y as u64, at, 0x1007);
        if let Some(t) = table(&self.reg, def) { roll(t, &mut rng, false, &mut out); }
        if chief_crate(&self.reg, def) == Some(h.local) {
            let relic = Sym::try_new(&format!("{}_relic", def.key));
            if let Some(t) = relic.and_then(|k| self.reg.loot.iter().find(|l| l.key == k)) { roll(t, &mut rng, true, &mut out); }
        }
        out
    }
}

/// A placed structure as the simulation needs it: which one, where its floor's middle is, and the box it fills (inclusive corners).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place { pub key: Sym, pub anchor: BlockPos, pub lo: BlockPos, pub hi: BlockPos, pub underground: bool }
impl Generator {
    /// Every find of the wild (story places and arenas too) whose anchor lies within `r` blocks of (x, z), nearest first. Pure.
    pub fn places_near(&self, x: i32, z: i32, r: i32) -> Vec<Place> {
        let r = r.clamp(0, 512); let mut out: Vec<Place> = Vec::new();
        sites_in(self, x - r, z - r, x + r, z + r, &mut |_, s| {
            let def = &self.reg.structures[s.def as usize]; let (fx, fz) = rot_size(def, s.rot);
            out.push(Place { key: def.key, anchor: s.anchor, lo: s.origin, hi: BlockPos::new(s.origin.x + fx - 1, s.origin.y + def.size.1 as i32 - 1, s.origin.z + fz - 1), underground: s.underground });
        });
        out.sort_by_key(|p| { let (dx, dz) = ((p.anchor.x - x) as i64, (p.anchor.z - z) as i64); (dx * dx + dz * dz, p.anchor.x, p.anchor.y, p.anchor.z) });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn world() -> Generator { Generator::new(&WorldSettings::default(), Arc::new(ws_content::content().registry.clone())) }
    #[test]
    fn every_unique_place_is_found_once_and_marked() {
        let g = world();
        let want = g.reg.structure_spawns.iter().filter(|s| s.spacing == 0).count();
        let places = g.story_places();
        assert!(want >= 50 && places.len() == want, "{} of {want} unique places found", places.len());
        assert_eq!(places, world().story_places());
        let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
        for (i, (key, at)) in places.iter().enumerate() {
            assert!(places[i + 1..].iter().all(|o| o.0 != *key), "{key} twice");
            assert!(at.x.abs().max(at.z.abs()) > valley::HALF + valley::BLEND, "{key} in the valley");
            assert!(g.reg.structure(*key).is_some());
            if key.as_str().starts_with("leaf_") {
                let p = g.story_block(*key, Sym::new("strongbox")).unwrap_or_else(|| panic!("{key} has no strongbox"));
                g.fill(ColumnPos::new(p.x >> 5, p.z >> 5), &mut buf);
                assert_eq!(g.reg.block(buf.get(p.x, p.y, p.z).block()).key.as_str(), "strongbox", "{key} at {p:?}");
                assert_eq!(g.structure_at(p), Some(*key));
            }
        }
        assert_eq!(g.reg.structure(Sym::new("the_struck_page")).map(|d| d.palette.iter().filter(|k| k.as_str() == "tally_tray").count()), Some(1));
    }
    #[test]
    fn local_of_inverts_rot_point() {
        let g = world();
        let def = g.reg.structure(Sym::new("wren_longhouse")).expect("longhouse");
        let o = BlockPos::new(-7, 60, 13);
        for rot in 0..4u8 { for lz in 0..def.size.2 as i32 { for lx in 0..def.size.0 as i32 {
            let (rx, rz) = rot_point(def, rot, lx, lz);
            assert_eq!(local_of(def, o, rot, BlockPos::new(o.x + rx, o.y + 2, o.z + rz)), Some((lx as u8, 2, lz as u8)), "rot {rot}");
        } } }
        assert_eq!(local_of(def, o, 0, BlockPos::new(o.x - 1, o.y, o.z)), None);
    }
    #[test]
    fn village_crates_know_their_house_and_hold_something() {
        let g = world();
        let v = g.valley.as_ref().expect("valley");
        let cellar = v.place("bakery_cellar").expect("bakery cellar");
        assert_eq!(g.structure_at(cellar).map(|k| k.as_str()), Some("wren_bakery"));
        assert_eq!(g.structure_at(BlockPos::new(0, 109, 0)), None, "the knoll is nobody's house");
        // Every crate cell of every valley building resolves to that building and gives the same loot twice.
        let (mut crates, mut filled) = (0, 0);
        let dy = g.settings.sea_level as i32 - 96;
        for &(key, x, y, z, rot) in valley::STAMPS {
            let def = g.reg.structure(Sym::new(key)).expect(key);
            let origin = BlockPos::new(x, if y == 0 { v.top(x + 1, z + 1) + 1 } else { y + dy }, z);
            for ly in 0..def.size.1 { for lz in 0..def.size.2 { for lx in 0..def.size.0 {
                let Some(k) = slot(def, (lx, ly, lz)).map(|i| def.palette[i]) else { continue };
                if !g.reg.block_by_key(k).is_some_and(|b| b.role == BlockRole::Crate) { continue; }
                let (rx, rz) = rot_point(def, rot, lx as i32, lz as i32);
                let p = BlockPos::new(origin.x + rx, origin.y + ly as i32, origin.z + rz);
                assert_eq!(g.structure_at(p), Some(def.key), "{key} crate at {p:?}");
                let a = g.crate_loot(p);
                assert_eq!(a, g.crate_loot(p));
                crates += 1; if !a.is_empty() { filled += 1; }
            } } }
        }
        assert!(crates >= 10 && filled * 10 >= crates * 8, "{filled} of {crates} village crates hold something");
    }
    #[test]
    fn wild_sites_answer_structure_at_and_liquids_are_sources() {
        let g = world();
        let mut out = Vec::new();
        sites_in(&g, 400, 400, 3400, 3400, &mut |_, s| out.push(s));
        assert!(out.len() > 20, "{} sites", out.len());
        let (mut relics, mut with_table, mut liquid) = (0, 0, 0);
        let mut buf = ColumnBuf::new(ColumnPos::new(0, 0));
        for s in &out {
            let def = &g.reg.structures[s.def as usize];
            if table(&g.reg, def).is_some() { with_table += 1; }
            // Any cell the layout sets must resolve to this structure.
            let cell = (0..def.size.1).flat_map(|ly| (0..def.size.2).flat_map(move |lz| (0..def.size.0).map(move |lx| (lx, ly, lz)))).find(|l| slot(def, *l).is_some()).expect("a layout sets something");
            let (rx, rz) = rot_point(def, s.rot, cell.0 as i32, cell.2 as i32);
            let p = BlockPos::new(s.origin.x + rx, s.origin.y + cell.1 as i32, s.origin.z + rz);
            let h = hit(&g, p).expect("hit");
            assert!(local_of(&g.reg.structures[h.def as usize], h.origin, h.rot, p).is_some());
            if let Some(c) = chief_crate(&g.reg, def) {
                let (rx, rz) = rot_point(def, s.rot, c.0 as i32, c.2 as i32);
                let p = BlockPos::new(s.origin.x + rx, s.origin.y + c.1 as i32, s.origin.z + rz);
                if g.structure_at(p) == Some(def.key) && g.reg.loot.iter().any(|l| l.key.as_str() == format!("{}_relic", def.key)) { assert!(!g.crate_loot(p).is_empty(), "{} relic crate is empty", def.key); relics += 1; }
            }
            // Stamped liquids are sources.
            if liquid < 3 && def.palette.iter().any(|k| g.reg.block_by_key(*k).is_some_and(|b| b.shape == Shape::Liquid)) {
                buf.reset(ColumnPos::new(s.anchor.x >> 5, s.anchor.z >> 5));
                stamp(&g.reg, def, s.origin, s.rot, &mut buf, false);
                let found = buf.cells.iter().filter(|c| !c.is_air() && g.reg.block(c.block()).shape == Shape::Liquid).inspect(|c| assert_eq!(c.level(), 15)).count();
                if found > 0 { liquid += 1; }
            }
        }
        assert!(with_table * 10 >= out.len() * 9, "{with_table} of {} sites have a loot table", out.len());
        assert!(relics > 0 && liquid > 0, "relic crates {relics}, liquid stamps {liquid}");
    }
}
