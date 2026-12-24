//! Distant terrain: one `LodTile` (16 x 16 cells of 2 m) becomes top quads, skirts down to lower neighbours, a canopy bump and a water sheet.
//! Format: docs/build/quad-format.md section 4.
use crate::LodTile; use ws_types::*;

/// 8 bytes, vertex-pulled like `Quad`.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)] pub struct LodQuad(pub [u32; 2]);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LodQuadFields {
    /// Cells of 2 m, 0..=16.
    pub x: u8, pub z: u8,
    /// Metres, 0..=511: top edge.
    pub y: u16,
    /// Cells along U (1..=16) and, for top quads, along V.
    pub w: u8, pub h: u8,
    /// 2 = top, 0 / 1 / 4 / 5 = skirt facing that way.
    pub face: u8, pub water: bool, pub canopy: bool,
    /// BlockId.
    pub material: u16,
    /// Skirts hang this many metres below `y`.
    pub drop: u16,
}
impl LodQuad {
    /// w0: x 0-4, z 5-9, y 10-18, w-1 19-22, h-1 23-26, face 27-29, water 30, canopy 31. w1: material 0-12, drop 13-21.
    pub fn pack(q: &LodQuadFields) -> LodQuad {
        LodQuad([(q.x as u32 & 31) | (q.z as u32 & 31) << 5 | (q.y as u32).min(511) << 10 | ((q.w as u32).wrapping_sub(1) & 15) << 19 | ((q.h as u32).wrapping_sub(1) & 15) << 23 | (q.face as u32 & 7) << 27 | (q.water as u32) << 30 | (q.canopy as u32) << 31,
            (q.material as u32 & 0x1FFF) | (q.drop as u32).min(511) << 13])
    }
    pub fn unpack(self) -> LodQuadFields {
        let [a, b] = self.0;
        LodQuadFields { x: (a & 31) as u8, z: ((a >> 5) & 31) as u8, y: ((a >> 10) & 511) as u16, w: ((a >> 19) & 15) as u8 + 1, h: ((a >> 23) & 15) as u8 + 1, face: ((a >> 27) & 7) as u8, water: (a >> 30) & 1 != 0, canopy: a >> 31 != 0,
            material: (b & 0x1FFF) as u16, drop: ((b >> 13) & 511) as u16 }
    }
}
impl LodQuadFields {
    /// Corner `c` (cu | cv << 1) in metres from the column origin.
    pub fn corner_pos(&self, c: usize) -> [f32; 3] {
        let (cu, cv) = ((c & 1) as f32, (c >> 1) as f32); let (x, y, z, w, h) = (self.x as f32, self.y as f32, self.z as f32, self.w as f32, self.h as f32);
        match self.face { 2 => [2.0 * (x + cu * w), y, 2.0 * (z + cv * h)], 0 | 1 => [2.0 * x, y - (1.0 - cv) * self.drop as f32, 2.0 * (z + cu * w)], _ => [2.0 * (x + cu * w), y - (1.0 - cv) * self.drop as f32, 2.0 * z] }
    }
}

#[derive(Default)] pub struct LodMesh {
    pub pos: ColumnPos,
    /// Land and canopy first, water surface from `water_start`.
    pub quads: Vec<LodQuad>, pub water_start: u32,
    /// Vertical bounds in metres.
    pub y_min: u16, pub y_max: u16,
}
#[derive(Clone, Copy, Debug)]
pub struct LodParams {
    pub sea_level: i32,
    /// Material of water sheets and canopy bumps.
    pub water: BlockId, pub leaf: BlockId,
    /// 1 = 2 m cells, 2 = 4 m, 4 = 8 m (far rings).
    pub step: u8,
    /// How far skirts hang where the neighbour tile is unknown, metres.
    pub edge_drop: u16,
}
impl LodParams {
    /// Water = the block keyed `water`; leaf = the first block tagged `leaf`.
    pub fn new(reg: &Registry, sea_level: i32) -> LodParams {
        let leaf = reg.blocks.iter().position(|d| d.tags.contains(&sym!("leaf"))).map(|i| BlockId(i as u16)).unwrap_or(BlockId::AIR);
        LodParams { sea_level, water: reg.block_id(sym!("water")), leaf, step: 1, edge_drop: 24 }
    }
}

const UNKNOWN: i32 = i32::MIN;
#[derive(Clone, Copy, PartialEq, Eq, Default)] struct LodCell { y: i32, mat: u16, kind: u8 }
const LAND: u8 = 0; const CANOPY: u8 = 1; const WATER: u8 = 2;

/// Cell index in a tile: x | z << 4 (x, z in 2 m cells). Water bit i: `water[i >> 5] >> (i & 31) & 1`.
fn fine(t: &LodTile, p: &LodParams, x: usize, z: usize) -> LodCell {
    let i = x | z << 4;
    if t.water[i >> 5] >> (i & 31) & 1 != 0 && (t.height[i] as i32) < p.sea_level { LodCell { y: p.sea_level, mat: p.water.0, kind: WATER } }
    else if t.canopy[i] > 0 { LodCell { y: t.height[i] as i32 + t.canopy[i] as i32, mat: if t.canopy_block[i].is_air() { p.leaf.0 } else { t.canopy_block[i].0 }, kind: CANOPY } }
    else { LodCell { y: t.height[i] as i32, mat: t.top[i].0, kind: LAND } }
}
/// The tallest fine cell of a coarse cell stands for it.
fn coarse(t: &LodTile, p: &LodParams, step: usize, cx: usize, cz: usize) -> LodCell {
    let mut best = fine(t, p, cx * step, cz * step);
    for z in 0..step { for x in 0..step { let c = fine(t, p, cx * step + x, cz * step + z); if c.y > best.y { best = c; } } }
    best
}

/// Mesh one tile. `nbr` in `Face::SIDES` order (+X, -X, +Z, -Z); a missing neighbour gets a fixed skirt so no gap shows.
/// `out` is cleared and refilled; nothing else is allocated.
pub fn mesh_lod(tile: &LodTile, nbr: [Option<&LodTile>; 4], p: &LodParams, out: &mut LodMesh) {
    out.pos = tile.pos; out.quads.clear(); out.water_start = 0;
    let step = match p.step { 0 | 1 => 1usize, 2 | 3 => 2, _ => 4 }; let n = 16 / step;
    // grid with a one-cell border holding the neighbours' edge heights
    let mut g = [[LodCell { y: UNKNOWN, mat: 0, kind: LAND }; 18]; 18];
    for z in 0..n { for x in 0..n { g[z + 1][x + 1] = coarse(tile, p, step, x, z); } }
    for i in 0..n {
        if let Some(t) = nbr[0] { g[i + 1][n + 1] = coarse(t, p, step, 0, i); }
        if let Some(t) = nbr[1] { g[i + 1][0] = coarse(t, p, step, n - 1, i); }
        if let Some(t) = nbr[2] { g[n + 1][i + 1] = coarse(t, p, step, i, 0); }
        if let Some(t) = nbr[3] { g[0][i + 1] = coarse(t, p, step, i, n - 1); }
    }
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    let s = step as u8;
    for pass in 0..2 {
        let water = pass == 1;
        if water { out.water_start = out.quads.len() as u32; }
        // top quads, greedy over equal cells
        let mut used = [0u16; 16];
        for z in 0..n { for x in 0..n {
            let c = g[z + 1][x + 1];
            if used[z] >> x & 1 != 0 || (c.kind == WATER) != water { continue; }
            let mut w = 1; while x + w < n && used[z] >> (x + w) & 1 == 0 && g[z + 1][x + 1 + w] == c { w += 1; }
            let mut h = 1; while z + h < n && (0..w).all(|i| used[z + h] >> (x + i) & 1 == 0 && g[z + 1 + h][x + 1 + i] == c) { h += 1; }
            for r in &mut used[z..z + h] { *r |= (((1u32 << w) - 1) << x) as u16; }
            lo = lo.min(c.y); hi = hi.max(c.y);
            out.quads.push(LodQuad::pack(&LodQuadFields { x: x as u8 * s, z: z as u8 * s, y: c.y.clamp(0, 511) as u16, w: w as u8 * s, h: h as u8 * s, face: 2, water, canopy: c.kind == CANOPY, material: c.mat, drop: 0 }));
        } }
        if water { break; }
        // skirts: wherever the neighbour is lower (or unknown), runs of equal cells along the edge merge
        for (face, dx, dz) in [(0u8, 1i32, 0i32), (1, -1, 0), (4, 0, 1), (5, 0, -1)] {
            for line in 0..n {
                let mut run: Option<(usize, usize, LodCell, i32)> = None;
                for i in 0..=n {
                    let cur = if i < n {
                        let (x, z) = if dx != 0 { (line, i) } else { (i, line) };
                        let c = g[z + 1][x + 1]; let o = g[(z as i32 + 1 + dz) as usize][(x as i32 + 1 + dx) as usize];
                        let edge = (dx != 0 && (x as i32 + dx < 0 || x as i32 + dx >= n as i32)) || (dz != 0 && (z as i32 + dz < 0 || z as i32 + dz >= n as i32));
                        let drop = if c.kind == WATER { 0 } else if o.y == UNKNOWN { if edge { p.edge_drop as i32 } else { 0 } } else { c.y - o.y };
                        if drop > 0 { Some((c, drop.min(c.y).min(511))) } else { None }
                    } else { None };
                    match (&mut run, cur) {
                        (Some((_, len, rc, rd)), Some((c, d))) if *rc == c && *rd == d => *len += 1,
                        _ => {
                            if let Some((start, len, c, d)) = run.take() {
                                let (x, z) = if dx != 0 { (line + (dx > 0) as usize, start) } else { (start, line + (dz > 0) as usize) };
                                lo = lo.min(c.y - d);
                                out.quads.push(LodQuad::pack(&LodQuadFields { x: x as u8 * s, z: z as u8 * s, y: c.y.clamp(0, 511) as u16, w: len as u8 * s, h: 1, face, water: false, canopy: c.kind == CANOPY, material: c.mat, drop: d as u16 }));
                            }
                            run = cur.map(|(c, d)| (i, 1, c, d));
                        }
                    }
                }
            }
        }
    }
    if lo > hi { lo = 0; hi = 0; }
    out.y_min = lo.clamp(0, 511) as u16; out.y_max = hi.clamp(0, 511) as u16;
}
