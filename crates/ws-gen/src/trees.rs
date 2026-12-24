//! Trees: one grower for every `TreeShape` (shared with the sim for saplings) and pass 4, which plants them.
//! Small plants (`BiomeDef::plants`) are already placed by pass 1 (biome.rs); trees may overwrite them.
//!
//! Planting is column-local: the world is cut into 3 x 3 block cells, each cell holds at most one root at a hashed
//! position, and every column redraws all trees whose crown could reach it. Shapes wider than `NEAR` blocks (giants)
//! only root on every fourth cell in both directions, so the wide search stays cheap.
use crate::{noise::{hash2, seed32, unit}, ColumnBuf, Generator, Ground};
use ws_types::*;

/// Blocks of one grown tree in world coordinates. Write `leaves` only into air, then `trunk` over anything soft.
#[derive(Clone, Debug, Default)]
pub struct Grown { pub trunk: Vec<(BlockPos, BlockId)>, pub leaves: Vec<(BlockPos, BlockId)> }

/// Widest crown of ordinary trees, and of giants.
pub const NEAR: i32 = 6;
pub const FAR: i32 = 14;
const CELL: i32 = 3;

struct B { base: BlockPos, log: BlockId, leaf: BlockId, out: Grown, seed: u32 }
impl B {
    fn log(&mut self, x: i32, y: i32, z: i32) { if !self.log.is_air() { self.out.trunk.push((self.base.offset(x, y, z), self.log)); } }
    fn leaf(&mut self, x: i32, y: i32, z: i32) { if !self.leaf.is_air() && y >= 1 { self.out.leaves.push((self.base.offset(x, y, z), self.leaf)); } }
    /// Ragged ellipsoid of leaves.
    fn blob(&mut self, cx: i32, cy: i32, cz: i32, rx: f32, ry: f32) {
        let (ix, iy) = (rx.ceil() as i32, ry.ceil() as i32);
        let (ax, ay) = (1.0 / ((rx + 0.5) * (rx + 0.5)), 1.0 / ((ry + 0.5) * (ry + 0.5)));
        for dy in -iy..=iy { for dz in -ix..=ix { for dx in -ix..=ix {
            let d = (dx * dx + dz * dz) as f32 * ax + (dy * dy) as f32 * ay;
            if d < 0.72 || (d < 1.0 && hash2(self.seed, cx + dx + (cy + dy) * 57, cz + dz) & 3 != 0) { self.leaf(cx + dx, cy + dy, cz + dz); }
        } } }
    }
    /// Flat disc of leaves; the rim is ragged.
    fn disc(&mut self, cx: i32, y: i32, cz: i32, r: f32) {
        let i = r.ceil() as i32; let r2 = (r + 0.3) * (r + 0.3);
        for dz in -i..=i { for dx in -i..=i {
            let d = (dx * dx + dz * dz) as f32;
            if d <= r2 && (d < r2 - 2.0 * r || hash2(self.seed ^ 0x77, cx + dx + y * 31, cz + dz) & 3 != 0) { self.leaf(cx + dx, y, cz + dz); }
        } }
    }
    /// A limb of logs from a point outwards; returns its end.
    fn limb(&mut self, from: (i32, i32, i32), dir: (i32, i32), len: i32, rise_every: i32) -> (i32, i32, i32) {
        let (mut x, mut y, mut z) = from;
        for k in 1..=len { x += dir.0; z += dir.1; if rise_every > 0 && k % rise_every == 0 { y += 1; } self.log(x, y, z); }
        (x, y, z)
    }
}
const DIRS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

/// Largest horizontal distance from the root that `grow` can reach for this definition.
pub fn reach(def: &TreeDef) -> i32 {
    let c = def.crown.max(1) as i32;
    match def.shape { TreeShape::Giant => ((c.min(11) / 2 + 2).clamp(2, FAR - 5) + 5).min(FAR), TreeShape::Umbrella => (c + 1).min(NEAR), TreeShape::Palm => (c + 1).clamp(2, NEAR - 2) + 2, TreeShape::Shrub | TreeShape::Columnar => 2, TreeShape::Dead | TreeShape::Coral => 5, TreeShape::Tall | TreeShape::Spiral => c.clamp(4, NEAR), _ => c.min(NEAR) }
}

/// How far a grown tree stands above its lowest trunk block, and its crown's radius in half metres, without growing it.
/// `h` is the trunk height `grow` draws first from the same seed.
pub fn extent(def: &TreeDef, seed: u64) -> (u8, u8) {
    let (lo, hi) = (def.h_min.clamp(1, 48) as i32, def.h_max.clamp(1, 48) as i32);
    let h = Rng::from_seed(seed).range(lo, hi.max(lo)) as f32;
    let c = def.crown.clamp(1, 12) as f32; let cf = c.min(NEAR as f32);
    let (top, r) = match def.shape {
        TreeShape::Round => (h + cf * 0.8 + 0.5, cf + 0.5), TreeShape::Cone => (h + 2.0, cf + 0.6), TreeShape::Tall => (h + (cf - 1.0).max(1.5) + 0.5, cf + 0.8), TreeShape::Umbrella => (h + 2.0, cf + 1.3),
        TreeShape::Weeping => (h + (cf * 0.6).max(1.5) + 0.5, cf + 0.8), TreeShape::Dead => (h, 2.5), TreeShape::Giant => { let cr = c.min(FAR as f32 - 3.0); (h + 1.5 + (cr * 0.5).max(2.5), (cr * 0.5).max(2.0) + 4.0) }
        TreeShape::Palm => (h + 1.0, (c + 1.0).clamp(2.0, NEAR as f32 - 2.0) + 0.5), TreeShape::Spiral => (h + (cf - 1.0).clamp(1.5, 3.0) + 0.5, 3.0), TreeShape::Shrub => (2.5, cf.min(2.0) + 0.5), TreeShape::Columnar => (h + 2.0, cf.min(2.0) * 0.75 + 0.9), TreeShape::Coral => (h + 1.0, 3.5),
    };
    (top.round() as u8, (r * 2.0).round() as u8)
}

/// Grow one tree with its lowest trunk block at `base`. Deterministic in (def, base, seed); never reads the world.
pub fn grow(reg: &Registry, def: &TreeDef, base: BlockPos, seed: u64) -> Grown {
    let mut r = Rng::from_seed(seed);
    let (lo, hi) = (def.h_min.clamp(1, 48) as i32, def.h_max.clamp(1, 48) as i32);
    let h = r.range(lo, hi.max(lo));
    let c = def.crown.clamp(1, 12) as i32;
    let cf = c.min(NEAR) as f32;
    let mut b = B { base, log: reg.block_id(def.trunk), leaf: reg.block_id(def.leaf), out: Grown::default(), seed: (seed ^ seed >> 32) as u32 };
    match def.shape {
        TreeShape::Round => {
            for y in 0..h { b.log(0, y, 0); }
            b.blob(0, h, 0, cf, (cf * 0.8).max(1.0));
        }
        TreeShape::Cone => {
            for y in 0..h { b.log(0, y, 0); }
            let s = (h / 4).max(2); let span = (h + 1 - s).max(1) as f32;
            for y in s..=h { let t = (y - s) as f32 / span; let rad = cf * (1.0 - t) + 0.6 - if (y - s) % 2 == 1 { 0.9 } else { 0.0 }; b.disc(0, y, 0, rad.max(0.5)); }
            b.leaf(0, h, 0); b.leaf(0, h + 1, 0);
        }
        TreeShape::Tall => {
            for y in 0..h { b.log(0, y, 0); }
            b.blob(0, h, 0, (cf - 1.0).max(1.5), (cf - 1.0).max(1.5));
            for k in 0..2 + r.below(2) as i32 {
                let d = DIRS[r.below(8) as usize]; let y = h / 2 + r.range(0, (h / 3).max(1)) + k;
                let e = b.limb((0, y.min(h - 1), 0), d, 2, 2); b.blob(e.0, e.1 + 1, e.2, 1.4, 1.0);
            }
        }
        TreeShape::Umbrella => {
            for y in 0..h { b.log(0, y, 0); }
            for d in [DIRS[0], DIRS[2], DIRS[4], DIRS[6]] { b.limb((0, h - 1, 0), d, (c - 1).clamp(1, 4), 0); }
            b.disc(0, h, 0, cf + 1.0); b.disc(0, h + 1, 0, (cf - 1.0).max(1.0));
        }
        TreeShape::Weeping => {
            for y in 0..h { b.log(0, y, 0); }
            let ry = (cf * 0.6).max(1.5); b.blob(0, h, 0, cf, ry);
            let rim = (cf as i32 - 1).max(1);
            for dz in -c.min(NEAR)..=c.min(NEAR) { for dx in -c.min(NEAR)..=c.min(NEAR) {
                let d2 = dx * dx + dz * dz;
                if d2 >= rim * rim && d2 <= (c.min(NEAR) + 1) * (c.min(NEAR) + 1) && r.below(5) < 3 { let n = 1 + r.below(4) as i32; for k in 0..n { b.leaf(dx, h - 1 - k, dz); } }
            } }
        }
        TreeShape::Dead => {
            for y in 0..h { b.log(0, y, 0); }
            for _ in 0..3 + r.below(2) { let d = DIRS[r.below(8) as usize]; let y = r.range(h / 2, h - 1); b.limb((0, y, 0), d, 1 + r.below(3) as i32, 1); }
        }
        TreeShape::Giant => {
            for y in 0..h { for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] { b.log(x, y, z); } }
            for (x, z) in [(-1, 0), (-1, 1), (2, 0), (2, 1), (0, -1), (1, -1), (0, 2), (1, 2)] { for y in 0..r.below(3) as i32 { b.log(x, y, z); } }
            let cr = (c as f32).min(FAR as f32 - 3.0);
            b.blob(0, h + 1, 0, (cr * 0.75).max(3.0), (cr * 0.5).max(2.5));
            for k in 0..5 + r.below(3) as i32 {
                let d = DIRS[((k * 3 + r.below(2) as i32) & 7) as usize];
                let y = h * 11 / 20 + r.range(0, (h * 2 / 5).max(1));
                let len = ((cr * 0.5) as i32 + r.below(3) as i32).clamp(2, FAR - 5);
                let e = b.limb(((d.0 > 0) as i32, y.min(h - 1), (d.1 > 0) as i32), d, len, 2);
                b.blob(e.0, e.1 + 1, e.2, 3.0, 2.0);
                if len >= 4 { b.blob(e.0 - d.0 * len / 2, e.1 + 1, e.2 - d.1 * len / 2, 2.0, 1.5); }
            }
        }
        TreeShape::Palm => {
            let d = DIRS[(r.below(4) * 2) as usize]; let (mut x, mut z, mut lean) = (0, 0, 0);
            for y in 0..h { if y > 0 && y % 3 == 0 && lean < 2 && r.below(2) == 0 { x += d.0; z += d.1; lean += 1; } b.log(x, y, z); }
            b.leaf(x, h, z);
            let len = (c + 1).clamp(2, NEAR - 2);
            for (i, dd) in DIRS.iter().enumerate() {
                let l = if i % 2 == 0 { len } else { (len * 2 / 3).max(1) };
                for k in 1..=l { let drop = if k * 3 > l * 2 { 1 } else { 0 }; b.leaf(x + dd.0 * k, h - drop, z + dd.1 * k); }
            }
        }
        TreeShape::Spiral => {
            const TURN: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
            let start = r.below(4) as usize;
            let at = |y: i32| { let (a, o) = (TURN[(y as usize / 2 + start) & 3], TURN[start]); (a.0 - o.0, a.1 - o.1) };
            for y in 0..h { let (x, z) = at(y); b.log(x, y, z); if y >= 3 && y % 3 == 0 { b.blob(x * 2, y, z * 2, 1.3, 1.0); } }
            let (x, z) = at(h - 1); b.blob(x, h, z, (cf - 1.0).clamp(1.5, 3.0), (cf - 1.0).clamp(1.5, 3.0));
        }
        TreeShape::Shrub => {
            b.log(0, 0, 0); if h > 3 { b.log(0, 1, 0); }
            b.blob(0, 1, 0, cf.min(2.0), 1.0);
        }
        TreeShape::Columnar => {
            for y in 0..h { b.log(0, y, 0); }
            let rad = cf.min(2.0) * 0.75 + 0.3;
            for y in 2.min(h - 1).max(1)..=h { b.disc(0, y, 0, if y >= h - 1 { 0.8 } else { rad }); }
            b.leaf(0, h + 1, 0);
        }
        TreeShape::Coral => {
            let stem = (h / 3).max(1);
            for y in 0..stem { b.log(0, y, 0); }
            let mut tips = [(0, stem - 1, 0, 0usize); 8]; let mut n = 1;
            for depth in 0..3 {
                let m = n; let len = ((h - stem) / 3).max(1);
                for t in 0..m {
                    let (x, y, z, _) = tips[t];
                    let forks = if depth == 0 { 3 } else { 2 };
                    for f in 0..forks {
                        let d = DIRS[r.below(8) as usize]; let (mut px, mut py, mut pz) = (x, y, z);
                        for k in 0..len { py += 1; if k % 2 == 0 { px += d.0; pz += d.1; } b.log(px, py, pz); }
                        let slot = if f == 0 { t } else if n < 8 { n += 1; n - 1 } else { t };
                        tips[slot] = (px, py, pz, 0);
                    }
                }
            }
            for t in tips.iter().take(n) { b.leaf(t.0, t.1 + 1, t.2); }
        }
    }
    // Fruit hangs under the crown on about one tree in twelve.
    let fruit = reg.block_id(def.fruit);
    if !fruit.is_air() && r.below(12) == 0 && h >= 4 {
        let d = DIRS[(r.below(4) * 2) as usize];
        let y = b.out.leaves.iter().filter(|l| l.0.x == base.x + d.0 && l.0.z == base.z + d.1).map(|l| l.0.y).min().unwrap_or(base.y + h - 1) - 1;
        if y > base.y { b.out.leaves.push((BlockPos::new(base.x + d.0, y, base.z + d.1), fruit)); }
    }
    b.out
}

/// The tree a sapling block grows into, for the sim: `grow(reg, def, pos_of_sapling, seed)`.
pub fn tree_of_sapling(reg: &Registry, sapling: Sym) -> Option<&TreeDef> { if sapling.is_none() { None } else { reg.trees.iter().find(|t| t.sapling == sapling) } }

/// Can a trunk or leaf replace this cell? Air, plants and other soft things, never ground or water.
#[inline] fn soft(reg: &Registry, c: Cell) -> bool { c.is_air() || { let p = reg.bprops(c.block()); p.get(Prop::Solid) == 0 && p.get(Prop::Fluid) == 0 } }

/// Draw the part of a grown tree that lies inside `buf`.
pub fn write(buf: &mut ColumnBuf, reg: &Registry, t: &Grown) {
    for (p, b) in &t.leaves { buf.set_if_air(p.x, p.y, p.z, Cell::new(*b)); }
    for (p, b) in &t.trunk { if let Some(i) = buf.index(p.x, p.y, p.z) { let c = buf.cells[i]; if soft(reg, c) || t.leaves.first().is_some_and(|l| l.1 == c.block()) { buf.cells[i] = Cell::new(*b); } } }
}

/// What may root at (x, z): chance per 3 x 3 cell in 0..1 and the tree. `biome` is the biome there when the caller
/// already knows it (inside the column being built).
fn rule(g: &Generator, x: i32, z: i32, h: u32, biome: Option<u8>) -> Option<(f32, u16, Option<Ground>)> {
    if let Some(v) = &g.valley && let Some((per100, tree)) = v.tree_rule(x, z) {
        return if per100 > 0.0 { Some((per100 * 0.09, tree?, None)) } else { None };
    }
    let (biome, gr) = match biome { Some(b) => (b, None), None => { let gr = g.ground(x, z); (gr.biome, Some(gr)) } };
    let def = g.reg.biomes.get(biome as usize)?;
    if def.trees.is_empty() { return None; }
    // `tree_density` is trees per 1000 blocks of ground.
    let p = g.tree_density(x, z, biome) as f32 * 0.009;
    if p <= 0.0 { return None; }
    let total: u32 = def.trees.iter().map(|t| t.1 as u32).sum();
    if total == 0 { return None; }
    let mut pick = (h >> 12) % total;
    for (key, w) in &def.trees { if pick < *w as u32 { return Some((p, *g.reg.tree_ix.get(key)?, gr)); } pick -= *w as u32; }
    None
}

/// The root in cell (cx, cz), if a tree stands there: position of its lowest trunk block, definition and seed.
fn root(g: &Generator, salt: u32, cx: i32, cz: i32, biome_of: &dyn Fn(i32, i32) -> Option<u8>, near: bool) -> Option<(BlockPos, u16, u64)> {
    let h = hash2(salt, cx, cz);
    let (x, z) = (cx * CELL + (h % 3) as i32, cz * CELL + (h >> 2 & 3).min(2) as i32);
    let lattice = cx & 3 == 0 && cz & 3 == 0;
    if !near && !lattice { return None; }
    let (p, tree, gr) = rule(g, x, z, h, biome_of(x, z))?;
    if unit(h.rotate_left(11)) >= p.min(0.9) { return None; }
    let def = g.reg.trees.get(tree as usize)?;
    let wide = reach(def) > NEAR;
    if wide && !lattice || !wide && !near { return None; }
    let gr = gr.unwrap_or_else(|| g.ground(x, z));
    if gr.water >= 0 || gr.steep >= 3 || gr.y + 2 >= WORLD_HEIGHT { return None; }
    Some((BlockPos::new(x, gr.y + 1, z), tree, rng::hash2(g.settings.seed, h as u64 | (cx as u32 as u64) << 32) ^ cz as u32 as u64))
}

/// The trees rooted in a column, for its distant tile: the same roots, sizes and seeds `plant` uses.
pub fn roots(g: &Generator, pos: ColumnPos, out: &mut Vec<ws_voxel::LodTree>) {
    if g.reg.trees.is_empty() { return; }
    let salt = seed32(g.settings.seed, 0x7EE5);
    let (ox, oz) = (pos.x << SECTION_BITS, pos.z << SECTION_BITS);
    let mut open = Clearings::default();
    open.gather(g, ox, oz, 0);
    let mut add = |base: BlockPos, def: &TreeDef, seed: u64| {
        if (base.x - ox) as u32 >= 32 || (base.z - oz) as u32 >= 32 { return; }
        let (height, radius) = extent(def, seed);
        out.push(ws_voxel::LodTree { x: (base.x - ox) as u8, z: (base.z - oz) as u8, y: base.y.clamp(0, 255) as u8, height, radius, shape: def.shape, leaf: g.reg.block_id(def.leaf), trunk: g.reg.block_id(def.trunk), seed: (seed ^ seed >> 17) as u8 });
    };
    for cz in oz.div_euclid(CELL)..=(oz + 31).div_euclid(CELL) { for cx in ox.div_euclid(CELL)..=(ox + 31).div_euclid(CELL) {
        // cheap first: outside the column, or in a clearing
        let h = hash2(salt, cx, cz);
        let (x, z) = (cx * CELL + (h % 3) as i32, cz * CELL + (h >> 2 & 3).min(2) as i32);
        if (x - ox) as u32 >= 32 || (z - oz) as u32 >= 32 || open.holds(x, z) { continue; }
        if let Some((base, tree, seed)) = root(g, salt, cx, cz, &|_, _| None, true) { add(base, &g.reg.trees[tree as usize], seed); }
    } }
    if let Some(v) = &g.valley { v.hand_trees(&g.reg, &mut |x, z, y, def, seed| add(BlockPos::new(x, y, z), def, seed)); }
}

/// Ground where no tree takes root: round finds, story places and arenas, and in villages. Whole trees stay away, so nothing is
/// left standing as a bare pole or a cut crown.
#[derive(Default)]
struct Clearings { boxes: Vec<(i32, i32, i32, i32)>, villages: Vec<std::sync::Arc<crate::settlements::Plan>> }
impl Clearings {
    /// Everything that may matter to roots within `reach` of the column at (ox, oz).
    fn gather(&mut self, g: &Generator, ox: i32, oz: i32, reach: i32) {
        crate::structures::clearings(g, ox - reach, oz - reach, ox + 31 + reach, oz + 31 + reach, &mut self.boxes);
        crate::settlements::clearings(g, ox - reach, oz - reach, ox + 31 + reach, oz + 31 + reach, &mut self.villages);
    }
    fn holds(&self, x: i32, z: i32) -> bool { self.boxes.iter().any(|b| x >= b.0 && z >= b.1 && x <= b.2 && z <= b.3) || self.villages.iter().any(|p| p.no_tree(x, z)) }
}

/// Pass 4: trees of `BiomeDef::trees`, following `Generator::tree_density`; inside the authored valley the valley decides.
pub fn plant(g: &Generator, buf: &mut ColumnBuf) {
    if g.reg.trees.is_empty() { return; }
    let salt = seed32(g.settings.seed, 0x7EE5);
    let (ox, oz) = buf.origin();
    let biomes = buf.biomes;
    let biome_of = |x: i32, z: i32| { let (lx, lz) = (x - ox, z - oz); if (lx | lz) as u32 >= 32 { None } else { Some(biomes[lx as usize | (lz as usize) << 5]) } };
    let (c0x, c1x) = ((ox - FAR).div_euclid(CELL), (ox + 31 + FAR).div_euclid(CELL));
    let (c0z, c1z) = ((oz - FAR).div_euclid(CELL), (oz + 31 + FAR).div_euclid(CELL));
    let (n0x, n1x, n0z, n1z) = ((ox - NEAR).div_euclid(CELL), (ox + 31 + NEAR).div_euclid(CELL), (oz - NEAR).div_euclid(CELL), (oz + 31 + NEAR).div_euclid(CELL));
    let mut open = Clearings::default();
    open.gather(g, ox, oz, FAR);
    for cz in c0z..=c1z { for cx in c0x..=c1x {
        let near = cx >= n0x && cx <= n1x && cz >= n0z && cz <= n1z;
        if let Some((base, tree, seed)) = root(g, salt, cx, cz, &biome_of, near) && !open.holds(base.x, base.z) {
            let t = grow(&g.reg, &g.reg.trees[tree as usize], base, seed);
            write(buf, &g.reg, &t);
        }
    } }
}

/// Height of the leaf cover above the ground at (x, z), 0 = none. Cheap (no column generation): used by
/// `Generator::surface` and LOD tiles, so it only has to look right from far away.
pub fn canopy(g: &Generator, x: i32, z: i32, at: &Ground) -> u8 {
    if at.water > at.y || at.steep >= 3 { return 0; }
    let h = hash2(seed32(g.settings.seed, 0xCA90), x >> 1, z >> 1);
    let (per100, tall) = match g.valley.as_ref().and_then(|v| v.tree_rule(x, z)) {
        Some((d, t)) => (d, t.and_then(|t| g.reg.trees.get(t as usize)).map_or(8, |t| t.h_min as u32 + t.crown as u32)),
        None => (g.tree_density(x, z, at.biome) as f32 * 0.1, 7),
    };
    // A crown covers roughly 20 blocks of ground.
    if unit(h) < (per100 * 0.2).min(0.92) { (tall.min(24) as u8).saturating_sub(2) + (h >> 8) as u8 % 4 } else { 0 }
}
