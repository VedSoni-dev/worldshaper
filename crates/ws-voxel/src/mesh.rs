//! Greedy meshing on worker threads. Every bit of the output is documented in docs/build/quad-format.md
//! (the renderer's WGSL decodes exactly that). How the mesher works and how to tune it: docs/build/meshing.md.
use crate::{LightSection, Section}; use std::sync::Arc; use ws_types::{rng::hash_pos, *};

#[path = "mesh_lod.rs"] mod lod;
#[path = "mesh_shapes.rs"] mod shapes;
#[cfg(test)] #[path = "mesh_tests.rs"] mod tests;
pub use lod::*;

/// Section plus its 26 neighbours (index (dx+1) + (dz+1)*3 + (dy+1)*9), None = not loaded.
pub struct MeshInput { pub pos: SectionPos, pub version: u32, pub sections: [Option<Arc<Section>>; 27], pub light: [Option<Arc<LightSection>>; 27], /** Small detail geometry; only near the camera. */ pub detail: bool }

/// 12 bytes, pulled by the vertex shader. Bit layout is documented on `Quad::pack` and in docs/build/quad-format.md.
#[repr(C)] #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)] pub struct Quad(pub [u32; 3]);

/// Unpacked greedy face. `aux` is the 12 raw bits 13..=24 of word 2: AO + edge flags, or water height codes in the water stream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CubeQuad {
    /// Min cell of the rectangle, 0..=31.
    pub x: u8, pub y: u8, pub z: u8,
    /// Extent along U and V in cells, 1..=32.
    pub w: u8, pub h: u8,
    /// 0 +X, 1 -X, 2 +Y, 3 -Y, 4 +Z, 5 -Z.
    pub face: u8, pub flip: bool,
    /// Per corner (index cu | cv << 1): sky in the high nibble, block light in the low nibble.
    pub light: [u8; 4],
    /// BlockId.
    pub material: u16, pub aux: u16,
    /// `ws_types::Flag` bits of the cell.
    pub flags: u8,
}
impl CubeQuad {
    pub fn aux_ao(ao: [u8; 4], edges: u8) -> u16 { (ao[0] as u16 & 3) | (ao[1] as u16 & 3) << 2 | (ao[2] as u16 & 3) << 4 | (ao[3] as u16 & 3) << 6 | (edges as u16 & 15) << 8 }
    pub fn aux_water(code: [u8; 4]) -> u16 { (code[0] as u16 & 7) | (code[1] as u16 & 7) << 3 | (code[2] as u16 & 7) << 6 | (code[3] as u16 & 7) << 9 }
    /// 0 = darkest .. 3 = open. Not valid in the water stream.
    #[inline] pub fn ao(&self, c: usize) -> u8 { ((self.aux >> (2 * c)) & 3) as u8 }
    /// Bit 0 U-, 1 U+, 2 V-, 3 V+. Not valid in the water stream.
    #[inline] pub fn edges(&self) -> u8 { ((self.aux >> 8) & 15) as u8 }
    /// Water stream only: the corner sits (7 - code) / 8 m lower.
    #[inline] pub fn water_code(&self, c: usize) -> u8 { ((self.aux >> (3 * c)) & 7) as u8 }
    /// Position of corner `c` in metres from the section origin (before the water drop).
    pub fn corner_pos(&self, c: usize) -> [f32; 3] {
        let (ax, au, av) = FACE_AXES[self.face as usize % 6];
        let mut p = [self.x as f32, self.y as f32, self.z as f32];
        p[au] += (c & 1) as f32 * self.w as f32; p[av] += (c >> 1 & 1) as f32 * self.h as f32;
        if matches!(self.face, 0 | 2 | 4) { p[ax] += 1.0; }
        p
    }
}
/// (normal axis, U axis, V axis) per face; 0 = x, 1 = y, 2 = z.
pub const FACE_AXES: [(usize, usize, usize); 6] = [(0, 2, 1), (0, 2, 1), (1, 0, 2), (1, 0, 2), (2, 0, 1), (2, 0, 1)];
/// Corner index of each of the 6 vertices. `rev` is true for cube faces 0, 2 and 5 (and never for detail quads).
pub const fn tri_corners(flip: bool, rev: bool) -> [u8; 6] {
    match (flip, rev) { (false, false) => [0, 1, 2, 2, 1, 3], (true, false) => [0, 1, 3, 0, 3, 2], (false, true) => [0, 2, 1, 2, 3, 1], (true, true) => [0, 3, 1, 0, 2, 3] }
}

/// Unpacked parallelogram or triangle of a non-cube shape. Lengths are 1/16 m.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailQuad {
    /// From the section origin, -64..=959.
    pub origin: [i16; 3],
    /// Edge vectors, each component -32..=31.
    pub u: [i8; 3], pub v: [i8; 3],
    /// Corner 3 collapses onto corner 2 (apex at origin + v).
    pub tri: bool,
    pub sway: u8, pub sky: u8, pub block: u8, pub ao: u8, pub two_sided: bool, pub alpha_test: bool, pub no_shadow: bool, pub material: u16,
}
impl DetailQuad {
    pub fn corner_pos(&self, c: usize) -> [f32; 3] {
        let cv = (c >> 1) as f32; let cu = if self.tri && c & 2 != 0 { 0.0 } else { (c & 1) as f32 };
        std::array::from_fn(|i| (self.origin[i] as f32 + self.u[i] as f32 * cu + self.v[i] as f32 * cv) / 16.0)
    }
}

impl Quad {
    /// Cube quad. w0: x 0-4, y 5-9, z 10-14, w-1 15-19, h-1 20-24, face 25-27, flip 28, kind 31 = 0.
    /// w1: corner light bytes (corner c at bits 8c). w2: material 0-12, aux 13-24 (AO 2 bits x 4 then edges U-,U+,V-,V+; or 4 x 3-bit water codes), cell flags 25-28.
    #[inline] pub fn pack(q: &CubeQuad) -> Quad {
        Quad([
            (q.x as u32 & 31) | (q.y as u32 & 31) << 5 | (q.z as u32 & 31) << 10 | ((q.w as u32).wrapping_sub(1) & 31) << 15 | ((q.h as u32).wrapping_sub(1) & 31) << 20 | (q.face as u32 & 7) << 25 | (q.flip as u32) << 28,
            u32::from_le_bytes(q.light),
            (q.material as u32 & 0x1FFF) | (q.aux as u32 & 0xFFF) << 13 | (q.flags as u32 & 15) << 25,
        ])
    }
    /// Detail quad. w0: origin + 64 as 3 x 10 bits, tri 30, kind 31 = 1. w1: U 3 x i6, sway 18-19, sky 20-23, block 24-27, two-sided 28, alpha-test 29, AO 30-31.
    /// w2: V 3 x i6, material 18-30, no-shadow 31.
    #[inline] pub fn pack_detail(q: &DetailQuad) -> Quad {
        let o = |v: i16| (v as i32 + 64).clamp(0, 1023) as u32; let s = |v: i8| (v as i32).clamp(-32, 31) as u32 & 63;
        Quad([
            o(q.origin[0]) | o(q.origin[1]) << 10 | o(q.origin[2]) << 20 | (q.tri as u32) << 30 | 1 << 31,
            s(q.u[0]) | s(q.u[1]) << 6 | s(q.u[2]) << 12 | (q.sway as u32 & 3) << 18 | (q.sky as u32 & 15) << 20 | (q.block as u32 & 15) << 24 | (q.two_sided as u32) << 28 | (q.alpha_test as u32) << 29 | (q.ao as u32 & 3) << 30,
            s(q.v[0]) | s(q.v[1]) << 6 | s(q.v[2]) << 12 | (q.material as u32 & 0x1FFF) << 18 | (q.no_shadow as u32) << 31,
        ])
    }
    #[inline] pub fn is_detail(self) -> bool { self.0[0] >> 31 != 0 }
    #[inline] pub fn material(self) -> u16 { if self.is_detail() { ((self.0[2] >> 18) & 0x1FFF) as u16 } else { (self.0[2] & 0x1FFF) as u16 } }
    pub fn unpack_cube(self) -> CubeQuad {
        let [a, b, c] = self.0;
        CubeQuad { x: (a & 31) as u8, y: ((a >> 5) & 31) as u8, z: ((a >> 10) & 31) as u8, w: ((a >> 15) & 31) as u8 + 1, h: ((a >> 20) & 31) as u8 + 1, face: ((a >> 25) & 7) as u8, flip: (a >> 28) & 1 != 0,
            light: b.to_le_bytes(), material: (c & 0x1FFF) as u16, aux: ((c >> 13) & 0xFFF) as u16, flags: ((c >> 25) & 15) as u8 }
    }
    pub fn unpack_detail(self) -> DetailQuad {
        let [a, b, c] = self.0;
        let o = |v: u32| (v & 1023) as i16 - 64; let s = |v: u32| (((v & 63) << 26) as i32 >> 26) as i8;
        DetailQuad { origin: [o(a), o(a >> 10), o(a >> 20)], u: [s(b), s(b >> 6), s(b >> 12)], v: [s(c), s(c >> 6), s(c >> 12)], tri: (a >> 30) & 1 != 0,
            sway: ((b >> 18) & 3) as u8, sky: ((b >> 20) & 15) as u8, block: ((b >> 24) & 15) as u8, two_sided: (b >> 28) & 1 != 0, alpha_test: (b >> 29) & 1 != 0, ao: (b >> 30) as u8,
            material: ((c >> 18) & 0x1FFF) as u16, no_shadow: c >> 31 != 0 }
    }
}

/// Streams: see docs/build/quad-format.md section 3.
#[derive(Default)] pub struct MeshOutput {
    pub pos: SectionPos, pub version: u32,
    /// Cube quads grouped by face: face f is `opaque[face_start[f]..face_start[f + 1]]`.
    pub opaque: Vec<Quad>, pub face_start: [u32; 7],
    /// Cube quads of cutout cubes, then detail quads from `cutout_detail_start`.
    pub cutout: Vec<Quad>, pub water: Vec<Quad>,
    /// Cube quads, then detail quads from `translucent_detail_start`.
    pub translucent: Vec<Quad>,
    /// Bit `face_pair(a, b)`: faces a and b of this section see each other through non-opaque cells. For occlusion culling.
    pub connectivity: u16,
    pub cutout_detail_start: u32, pub translucent_detail_start: u32,
    /// Bounds of all geometry in blocks, max exclusive. `aabb_max == [0; 3]` = no geometry.
    pub aabb_min: [u8; 3], pub aabb_max: [u8; 3],
}
impl MeshOutput {
    pub fn quad_count(&self) -> usize { self.opaque.len() + self.cutout.len() + self.water.len() + self.translucent.len() }
    pub fn is_empty(&self) -> bool { self.quad_count() == 0 }
    fn reset(&mut self, i: &MeshInput) {
        self.pos = i.pos; self.version = i.version; self.opaque.clear(); self.cutout.clear(); self.water.clear(); self.translucent.clear();
        self.face_start = [0; 7]; self.connectivity = ALL_CONNECTED; self.cutout_detail_start = 0; self.translucent_detail_start = 0; self.aabb_min = [0; 3]; self.aabb_max = [0; 3];
    }
}
pub const ALL_CONNECTED: u16 = 0x7FFF;
/// Bit index of an unordered pair of different faces (0..15).
#[inline] pub const fn face_pair(a: usize, b: usize) -> u32 { let (a, b) = if a < b { (a, b) } else { (b, a) }; (a * (11 - a) / 2 + b - a - 1) as u32 }
#[inline] pub const fn faces_connected(conn: u16, a: usize, b: usize) -> bool { a == b || conn >> face_pair(a, b) & 1 != 0 }

/// How a block is drawn. Derived from its definition; the renderer may use the same function for its material table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] #[repr(u8)]
pub enum MeshClass { /** nothing */ Empty = 0, /** full cube that hides what is behind it */ Opaque = 1, /** full cube with holes (leaves) */ Cutout = 2, /** liquid */ Water = 3, /** see-through full cube (glass, ice) */ Translucent = 4, /** anything that is not a full cube */ Shape = 5 }
/// `props` are the effective properties (`Registry::bprops`).
pub fn mesh_class(def: &BlockDef, props: &Props) -> MeshClass {
    if def.key.is_none() || def.key == sym!("air") { return MeshClass::Empty; }
    if def.shape == Shape::Liquid || props.get(Prop::Fluid) > 0 { return MeshClass::Water; }
    if def.shape != Shape::Cube { return MeshClass::Shape; }
    let o = props.get(Prop::Opaque);
    if o >= 90 { MeshClass::Opaque } else if see_through(def, props) { MeshClass::Translucent } else if def.tags.contains(&sym!("leaf")) || o > 0 { MeshClass::Cutout } else { MeshClass::Opaque }
}
/// Goes to the translucent stream instead of opaque/cutout.
fn see_through(def: &BlockDef, props: &Props) -> bool {
    let o = props.get(Prop::Opaque);
    o < 90 && (def.tags.contains(&sym!("glass")) || def.tags.contains(&sym!("ice")) || (o > 0 && o < 25) || (def.tags.contains(&sym!("crystal")) && o < 50))
}

const C_EMPTY: u8 = 0; const C_OPAQUE: u8 = 1; const C_CUTOUT: u8 = 2; const C_WATER: u8 = 3; const C_TRANS: u8 = 4; const C_SHAPE: u8 = 5;
const B_TRANS: u8 = 1; const B_TUFT: u8 = 2; const B_PEBBLE: u8 = 4;
#[derive(Clone, Copy)] struct BlockInfo { class: u8, bits: u8, shape: Shape }
const NO_INFO: BlockInfo = BlockInfo { class: C_EMPTY, bits: 0, shape: Shape::Cube };

const P: usize = 34; const PV: usize = P * P * P;
const DX: isize = 1; const DZ: isize = P as isize; const DY: isize = (P * P) as isize;
const N_OFF: [isize; 6] = [DX, -DX, DY, -DY, DZ, -DZ];
const U_OFF: [isize; 6] = [DZ, DZ, DX, DX, DX, DX];
const V_OFF: [isize; 6] = [DY, DY, DZ, DZ, DY, DY];
#[inline] fn pidx(x: usize, y: usize, z: usize) -> usize { (x + 1) + (z + 1) * P + (y + 1) * P * P }
#[inline] fn at(p: usize, d: isize) -> usize { (p as isize + d) as usize }
/// Light is kept as sky << 8 | block so four cells can be summed in one add.
#[inline] fn spread(raw: u8) -> u16 { (raw as u16 >> 4) << 8 | (raw as u16 & 15) }
/// MEAN[n][sum] = sum / n rounded, n = 1..=4.
const MEAN: [[u8; 64]; 5] = { let mut t = [[0u8; 64]; 5]; let mut n = 1; while n < 5 { let mut s = 0; while s < 64 { let v = (2 * s + n) / (2 * n); t[n][s] = if v > 15 { 15 } else { v as u8 }; s += 1; } n += 1; } t };
/// Seed of every cosmetic hash (variants, tufts): a function of world position only, so remeshing never changes them.
const LOOK_SEED: u64 = 0x5EED_10C4;

/// Per-worker scratch (about 0.7 MB). Allocated on first use, then reused: meshing allocates nothing once the output vectors have grown.
#[derive(Default)] pub struct MeshScratch { inner: Option<Box<Inner>> }
struct Inner {
    reg_key: (usize, u32, usize), info: Vec<BlockInfo>,
    cells: Vec<Cell>,
    /// 34^3 padded copies: raw cell, class, 1 if opaque cube, spread light (0 inside opaque cubes).
    pc: Vec<u32>, cls: Vec<u8>, oc: Vec<u8>, lt: Vec<u16>,
    /// Row masks indexed y * 34 + z (padded), bit = padded x: opaque cubes, water, other cubes (cutout, translucent).
    m_opq: Vec<u64>, m_wat: Vec<u64>, m_oth: Vec<u64>,
    /// Visible faces per direction, indexed y * 32 + z, bit x.
    faces: Vec<u32>, /** X faces regrouped: x * 32 + y, bit z */ xp: Vec<u32>,
    keys: Vec<u64>, shapes: Vec<u16>, open: Vec<u32>, stack: Vec<(u16, u32)>,
}
impl Inner {
    fn new() -> Box<Inner> {
        Box::new(Inner { reg_key: (0, 0, 0), info: Vec::new(), cells: vec![Cell::AIR; SECTION_VOLUME], pc: vec![0; PV], cls: vec![0; PV], oc: vec![0; PV], lt: vec![0; PV],
            m_opq: vec![0; P * P], m_wat: vec![0; P * P], m_oth: vec![0; P * P], faces: vec![0; 6 * 1024], xp: vec![0; 1024], keys: vec![0; 1024],
            shapes: Vec::with_capacity(SECTION_VOLUME), open: vec![0; 1024], stack: Vec::with_capacity(8192) })
    }
    fn sync_registry(&mut self, reg: &Registry) {
        let key = (reg.blocks.as_ptr() as usize, reg.version, reg.blocks.len());
        if key == self.reg_key && !self.info.is_empty() { return; }
        self.reg_key = key; self.info.clear();
        let (grass, stone, sand, soil, natural) = (sym!("grass"), sym!("stone"), sym!("sand"), sym!("soil"), sym!("natural"));
        for (i, d) in reg.blocks.iter().enumerate() {
            let p = reg.eff_blocks.get(i).unwrap_or(&d.props);
            let class = mesh_class(d, p) as u8; let mut bits = 0;
            if class == C_SHAPE && see_through(d, p) { bits |= B_TRANS; }
            if class == C_OPAQUE {
                if d.tags.contains(&grass) { bits |= B_TUFT; }
                else if d.tags.contains(&natural) && (d.tags.contains(&stone) || d.tags.contains(&sand) || d.tags.contains(&soil)) { bits |= B_PEBBLE; }
            }
            self.info.push(BlockInfo { class, bits, shape: d.shape });
        }
    }
    #[inline] fn info(&self, raw: u32) -> BlockInfo { self.info.get((raw & 0xFFFF) as usize).copied().unwrap_or(NO_INFO) }
    #[inline(always)] fn put(&mut self, p: usize, row: usize, x: usize, cell: Cell, light: u8) -> u8 {
        let class = self.info(cell.0).class;
        self.put_class(p, row, x, class, cell.0, light); class
    }
    #[inline(always)] fn put_class(&mut self, p: usize, row: usize, x: usize, class: u8, raw: u32, light: u8) {
        self.pc[p] = raw; self.cls[p] = class;
        if class == C_OPAQUE { self.oc[p] = 1; self.lt[p] = 0; self.m_opq[row] |= 1 << x; }
        else { self.oc[p] = 0; self.lt[p] = spread(light); if class == C_WATER { self.m_wat[row] |= 1 << x; } else if class == C_CUTOUT || class == C_TRANS { self.m_oth[row] |= 1 << x; } }
    }
    fn clear_masks(&mut self) { self.m_opq.fill(0); self.m_wat.fill(0); self.m_oth.fill(0); self.shapes.clear(); }
    /// Copy the section and the one-cell shell around it into the padded arrays. Returns false when the centre has nothing to draw.
    fn fill(&mut self, input: &MeshInput) -> bool {
        self.clear_masks();
        let Some(centre) = input.sections[13].as_deref() else { return false };
        let full = LightSection::uniform(0xF0);
        let cl = input.light[13].as_deref().unwrap_or(&full);
        let mut cells = std::mem::take(&mut self.cells);
        centre.unpack(&mut cells);
        let mut any = false;
        for y in 0..32 { for z in 0..32 {
            let row = (y + 1) * P + z + 1; let p0 = pidx(0, y, z); let i0 = local_index(0, y, z);
            for x in 0..32 {
                let class = self.put(p0 + x, row, x + 1, cells[i0 + x], cl.raw(i0 + x));
                if class != C_EMPTY { any = true; if class == C_SHAPE { self.shapes.push((i0 + x) as u16); } }
            }
        } }
        self.cells = cells;
        if !any { return false; }
        // (padded start, source start, length) for an offset of -1, 0, +1
        const R: [(usize, usize, usize); 3] = [(0, 31, 1), (1, 0, 32), (33, 0, 1)];
        for n in 0..27 {
            if n == 13 { continue; }
            let (rx, rz, ry) = (R[n % 3], R[n / 3 % 3], R[n / 9]);
            let sec = input.sections[n].as_deref(); let li = input.light[n].as_deref().unwrap_or(&full);
            // Outside the world: sky above, bedrock below. Not loaded: treated as solid, so no wall is built against the unknown.
            let ny = input.pos.y + n as i32 / 9 - 1; let above = ny >= COLUMN_SECTIONS;
            let uni = sec.and_then(|s| s.is_uniform());
            for y in 0..ry.2 { for z in 0..rz.2 {
                let (py, pz, sy, sz) = (ry.0 + y, rz.0 + z, ry.1 + y, rz.1 + z); let row = py * P + pz;
                for x in 0..rx.2 {
                    let (px, sx) = (rx.0 + x, rx.1 + x); let p = px + pz * P + py * P * P; let i = local_index(sx, sy, sz);
                    match sec {
                        Some(s) => { self.put(p, row, px, uni.unwrap_or_else(|| s.get(i)), li.raw(i)); }
                        None if above => self.put_class(p, row, px, C_EMPTY, 0, 0xF0),
                        None => {
                            // hides faces like a solid, but casts no AO and continues the light of the nearest known cell
                            let near = px.clamp(1, 32) + pz.clamp(1, 32) * P + py.clamp(1, 32) * P * P;
                            self.pc[p] = u32::MAX; self.cls[p] = C_OPAQUE; self.oc[p] = 0; self.lt[p] = self.lt[near]; self.m_opq[row] |= 1 << px;
                        }
                    }
                }
            } }
        }
        true
    }
}

/// Mesh one section. `out` is cleared and refilled (its vectors keep their capacity).
pub fn mesh_section(i: &MeshInput, reg: &Registry, s: &mut MeshScratch, out: &mut MeshOutput) {
    out.reset(i);
    let inner = s.inner.get_or_insert_with(Inner::new);
    inner.sync_registry(reg);
    let Some(centre) = i.sections[13].as_deref() else { return };
    if let Some(c) = centre.is_uniform() {
        let class = inner.info(c.0).class;
        if class == C_EMPTY { return; }
        // Buried: a solid section whose six face neighbours are solid too has no visible face.
        if class == C_OPAQUE && [14usize, 12, 22, 4, 16, 10].iter().all(|&n| match i.sections[n].as_deref() {
            Some(s) => s.is_uniform().is_some_and(|c| inner.info(c.0).class == C_OPAQUE),
            None => i.pos.y + n as i32 / 9 - 1 < COLUMN_SECTIONS,
        }) { out.connectivity = 0; return; }
    }
    if !inner.fill(i) { return; }
    mesh_filled(inner, i.pos, i.detail, out);
}

struct Bounds { min: [u8; 3], max: [u8; 3] }
impl Bounds {
    #[inline] fn add(&mut self, lo: [usize; 3], hi: [usize; 3]) { for a in 0..3 { self.min[a] = self.min[a].min(lo[a] as u8); self.max[a] = self.max[a].max(hi[a].min(32) as u8); } }
}

/// Everything after the padded arrays are filled.
fn mesh_filled(inner: &mut Inner, pos: SectionPos, detail: bool, out: &mut MeshOutput) {
    let mut bb = Bounds { min: [32; 3], max: [0; 3] };
    build_faces(inner);
    for f in 0..6 {
        out.face_start[f] = out.opaque.len() as u32;
        let (ax, _, _) = FACE_AXES[f];
        if ax == 0 {
            inner.xp.fill(0);
            for y in 0..32 { for z in 0..32 { let mut m = inner.faces[f * 1024 + y * 32 + z]; while m != 0 { let x = m.trailing_zeros() as usize; m &= m - 1; inner.xp[x * 32 + y] |= 1 << z; } } }
        }
        for s in 0..32 {
            let mut rows = [0u32; 32]; let mut any = 0;
            for (v, r) in rows.iter_mut().enumerate() { *r = match ax { 0 => inner.xp[s * 32 + v], 1 => inner.faces[f * 1024 + s * 32 + v], _ => inner.faces[f * 1024 + v * 32 + s] }; any |= *r; }
            if any == 0 { continue; }
            // cell of (u, v) in this slice
            let cell = |u: usize, v: usize| match ax { 0 => [s, v, u], 1 => [u, s, v], _ => [u, v, s] };
            let base = { let c = cell(0, 0); pidx(c[0], c[1], c[2]) };
            let (uo, vo) = (U_OFF[f], V_OFF[f]);
            for v in 0..32 { let mut m = rows[v]; while m != 0 { let u = m.trailing_zeros() as usize; m &= m - 1; let k = face_key(inner, at(base, u as isize * uo + v as isize * vo), f); inner.keys[v * 32 + u] = k; } }
            for v in 0..32 {
                while rows[v] != 0 {
                    let u = rows[v].trailing_zeros() as usize; let k = inner.keys[v * 32 + u];
                    let mut w = 1; while u + w < 32 && rows[v] >> (u + w) & 1 != 0 && inner.keys[v * 32 + u + w] == k { w += 1; }
                    let wm = (u32::MAX >> (32 - w)) << u;
                    let mut h = 1;
                    while v + h < 32 && rows[v + h] & wm == wm && inner.keys[(v + h) * 32 + u..(v + h) * 32 + u + w].iter().all(|x| *x == k) { h += 1; }
                    for r in &mut rows[v..v + h] { *r &= !wm; }
                    emit_rect(inner, out, &mut bb, f, at(base, u as isize * uo + v as isize * vo), cell(u, v), w, h, k);
                }
            }
        }
    }
    out.face_start[6] = out.opaque.len() as u32;
    out.cutout_detail_start = out.cutout.len() as u32; out.translucent_detail_start = out.translucent.len() as u32;
    emit_shapes(inner, pos, out, &mut bb);
    if detail { emit_ground_detail(inner, pos, out, &mut bb); }
    if bb.max != [0; 3] { out.aabb_min = bb.min; out.aabb_max = bb.max; }
    out.connectivity = connectivity(inner);
}

/// Which cube faces are visible: neighbour is not an opaque cube, water does not show against water, other cubes not against the same block.
fn build_faces(inner: &mut Inner) {
    const M: u64 = 0x1_FFFF_FFFE;
    for y in 0..32 { for z in 0..32 {
        let r = (y + 1) * P + z + 1;
        let (o, w, t) = (inner.m_opq[r] & M, inner.m_wat[r] & M, inner.m_oth[r] & M);
        if o | w | t == 0 { for f in 0..6 { inner.faces[f * 1024 + y * 32 + z] = 0; } continue; }
        for f in 0..6 {
            let (no, nw) = match f { 0 => (inner.m_opq[r] >> 1, inner.m_wat[r] >> 1), 1 => (inner.m_opq[r] << 1, inner.m_wat[r] << 1), _ => { let q = at(r, N_OFF[f] / P as isize); (inner.m_opq[q], inner.m_wat[q]) } };
            let mut bits = (o & !no) | (w & !no & !nw);
            let mut cand = t & !no;
            while cand != 0 {
                let x = cand.trailing_zeros() as usize; cand &= cand - 1;
                let p = x + (z + 1) * P + (y + 1) * P * P;
                if inner.pc[at(p, N_OFF[f])] & 0xFFFF != inner.pc[p] & 0xFFFF { bits |= 1 << x; }
            }
            inner.faces[f * 1024 + y * 32 + z] = (bits >> 1) as u32;
        }
    } }
}

/// Merge key of one face: material 0-12, cell flags 13-16, class 17-19, aux 20-31, corner light 32-63.
#[inline] fn face_key(a: &Inner, p: usize, f: usize) -> u64 {
    let q = at(p, N_OFF[f]); let (uo, vo) = (U_OFF[f], V_OFF[f]);
    let lq = a.lt[q] as u32; let (mut light, mut ao) = (0u32, 0u32);
    for c in 0..4 {
        let su = if c & 1 != 0 { uo } else { -uo }; let sv = if c & 2 != 0 { vo } else { -vo };
        let (ia, ib, id) = (at(q, su), at(q, sv), at(q, su + sv));
        let (s1, s2, sc) = (a.oc[ia] as u32, a.oc[ib] as u32, a.oc[id] as u32);
        let (sum, n, o) = if s1 & s2 != 0 { (lq, 1, 0) } else { (lq + a.lt[ia] as u32 + a.lt[ib] as u32 + a.lt[id] as u32, 4 - s1 - s2 - sc, 3 - s1 - s2 - sc) };
        let m = &MEAN[n as usize];
        light |= ((m[(sum >> 8) as usize & 63] as u32) << 4 | m[sum as usize & 63] as u32) << (8 * c); ao |= o << (2 * c);
    }
    let (raw, class) = (a.pc[p], a.cls[p]);
    let aux = if class == C_WATER { water_codes(a, p, f) } else { ao };
    (raw & 0x1FFF) as u64 | (((raw >> 20) & 15) as u64) << 13 | (class as u64) << 17 | (aux as u64) << 20 | (light as u64) << 32
}

/// Surface height code of a liquid cell: 7 = full (liquid above), else 6 - level (level 0 = source, higher = further from it).
#[inline] fn surface(a: &Inner, c: usize) -> u32 { if a.cls[c] != C_WATER { 0 } else if a.cls[at(c, DY)] == C_WATER { 7 } else { 6 - ((a.pc[c] >> 16) & 15).min(6) } }
/// A corner takes the highest surface of the four cells around it, so neighbouring cells meet without steps.
fn corner_code(a: &Inner, p: usize, cx: isize, cz: isize) -> u32 {
    let mut m = 0;
    for oz in [cz - 1, cz] { for ox in [cx - 1, cx] { m = m.max(surface(a, at(p, ox * DX + oz * DZ))); } }
    m
}
fn water_codes(a: &Inner, p: usize, f: usize) -> u32 {
    if f == 3 || a.cls[at(p, DY)] == C_WATER { return 0xFFF; }
    let c = |cx, cz| corner_code(a, p, cx, cz);
    match f {
        2 => c(0, 0) | c(1, 0) << 3 | c(0, 1) << 6 | c(1, 1) << 9,
        0 | 1 => { let x = (f == 0) as isize; 0o77 | c(x, 0) << 6 | c(x, 1) << 9 }
        _ => { let z = (f == 4) as isize; 0o77 | c(0, z) << 6 | c(1, z) << 9 }
    }
}

fn emit_rect(a: &Inner, out: &mut MeshOutput, bb: &mut Bounds, f: usize, p0: usize, c: [usize; 3], w: usize, h: usize, key: u64) {
    let class = ((key >> 17) & 7) as u8; let mut aux = ((key >> 20) & 0xFFF) as u32; let light = ((key >> 32) as u32).to_le_bytes();
    let l = |c: usize| (light[c] >> 4) as u32 + (light[c] & 15) as u32;
    let (l03, l12) = (l(0) + l(3), l(1) + l(2));
    let flip = if class == C_WATER { l03 > l12 } else {
        let o = |c: u32| (aux >> (2 * c)) & 3; let (a03, a12) = (o(0) + o(3), o(1) + o(2));
        // Convex edges: nothing beside the rim cell in the face plane and nothing in front of that neighbour.
        let (uo, vo, no) = (U_OFF[f], V_OFF[f], N_OFF[f]);
        let open = |i: usize| a.cls[i] != C_OPAQUE && a.cls[at(i, no)] != C_OPAQUE;
        let (w1, h1) = (w as isize - 1, h as isize - 1);
        if (0..h as isize).all(|j| open(at(p0, j * vo - uo))) { aux |= 1 << 8; }
        if (0..h as isize).all(|j| open(at(p0, j * vo + (w1 + 1) * uo))) { aux |= 2 << 8; }
        if (0..w as isize).all(|i| open(at(p0, i * uo - vo))) { aux |= 4 << 8; }
        if (0..w as isize).all(|i| open(at(p0, i * uo + (h1 + 1) * vo))) { aux |= 8 << 8; }
        a03 > a12 || (a03 == a12 && l03 > l12)
    };
    let q = Quad::pack(&CubeQuad { x: c[0] as u8, y: c[1] as u8, z: c[2] as u8, w: w as u8, h: h as u8, face: f as u8, flip, light, material: (key & 0x1FFF) as u16, aux: aux as u16, flags: ((key >> 13) & 15) as u8 });
    match class { C_OPAQUE => out.opaque.push(q), C_CUTOUT => out.cutout.push(q), C_WATER => out.water.push(q), _ => out.translucent.push(q) }
    let (ax, au, av) = FACE_AXES[f]; let mut hi = c; hi[ax] += 1; hi[au] += w; hi[av] += h;
    bb.add(c, hi);
}

/// Non-cube blocks, resolved into detail quads.
fn emit_shapes(inner: &Inner, pos: SectionPos, out: &mut MeshOutput, bb: &mut Bounds) {
    let o = pos.origin();
    for &li in &inner.shapes {
        let (x, y, z) = local_from_index(li as usize); let p = pidx(x, y, z);
        let raw = inner.pc[p]; let info = inner.info(raw);
        let (mut nb_opq, mut conn) = (0u8, 0u8);
        for f in 0..6 {
            let q = at(p, N_OFF[f]); let c = inner.cls[q];
            if c == C_OPAQUE { nb_opq |= 1 << f; }
            if c == C_OPAQUE || (c == C_SHAPE && inner.info(inner.pc[q]).shape == info.shape) || (info.shape == Shape::Pane && (c == C_TRANS || c == C_CUTOUT)) { conn |= 1 << f; }
        }
        let lt = inner.lt[p]; let sides = (nb_opq & 0b110011).count_ones() as u8;
        let dst = if info.bits & B_TRANS != 0 { &mut out.translucent } else { &mut out.cutout };
        let mut e = shapes::Emit::new(dst, [x, y, z], (raw & 0x1FFF) as u16, (lt >> 8) as u8, (lt & 15) as u8, 3 - sides.min(3), nb_opq);
        shapes::emit_shape(&mut e, info.shape, Cell(raw), conn, hash_pos(LOOK_SEED, o.x + x as i32, o.y + y as i32, o.z + z as i32));
        bb.add([x, y, z], [x + 1, y + 1, z + 1]);
    }
}

/// Tufts on grass and pebbles on bare ground, on top faces that have air above. Only when the request asks for detail.
fn emit_ground_detail(inner: &Inner, pos: SectionPos, out: &mut MeshOutput, bb: &mut Bounds) {
    let o = pos.origin();
    for y in 0..32 { for z in 0..32 {
        let mut m = inner.faces[2 * 1024 + y * 32 + z];
        while m != 0 {
            let x = m.trailing_zeros() as usize; m &= m - 1;
            let p = pidx(x, y, z); let bits = inner.info(inner.pc[p]).bits;
            if bits & (B_TUFT | B_PEBBLE) == 0 || inner.cls[at(p, DY)] != C_EMPTY { continue; }
            let h = hash_pos(LOOK_SEED, o.x + x as i32, o.y + y as i32 + 1, o.z + z as i32);
            let tuft = bits & B_TUFT != 0;
            if (tuft && h & 7 >= 3) || (!tuft && h & 31 != 0) { continue; }
            let lt = inner.lt[at(p, DY)];
            let mut e = shapes::Emit::new(&mut out.cutout, [x, y + 1, z], (inner.pc[p] & 0x1FFF) as u16, (lt >> 8) as u8, (lt & 15) as u8, 3, 0);
            if tuft { shapes::tuft(&mut e, h >> 8, 3); } else { shapes::pebbles(&mut e, h >> 8); }
            bb.add([x, y, z], [x + 1, y + 2, z + 1]);
        }
    } }
}

/// Fill a run of open cells from `seed` in both directions (Kogge-Stone, no loop over bits).
#[inline] fn fill_row(seed: u32, open: u32) -> u32 {
    let (mut l, mut pl) = (seed, open); let (mut r, mut pr) = (seed, open);
    for s in [1, 2, 4, 8, 16] { l |= pl & (l << s); pl &= pl << s; r |= pr & (r >> s); pr &= pr >> s; }
    l | r
}
/// Flood fill of everything that is not an opaque cube; each region links the section faces it touches.
fn connectivity(inner: &mut Inner) -> u16 {
    let mut any_solid = false;
    for y in 0..32 { for z in 0..32 { let o = !((inner.m_opq[(y + 1) * P + z + 1] >> 1) as u32); inner.open[y * 32 + z] = o; any_solid |= o != u32::MAX; } }
    if !any_solid { return ALL_CONNECTED; }
    let mut conn = 0u16;
    for i in 0..1024 {
        while inner.open[i] != 0 {
            let seed = inner.open[i] & inner.open[i].wrapping_neg();
            let mut set = 0u32;
            inner.stack.clear(); inner.stack.push((i as u16, seed));
            while let Some((r, m)) = inner.stack.pop() {
                let r = r as usize; let m = m & inner.open[r]; if m == 0 { continue; }
                let fill = fill_row(m, inner.open[r]); inner.open[r] &= !fill;
                let (y, z) = (r >> 5, r & 31);
                set |= (fill >> 31) | (fill & 1) << 1 | ((y == 31) as u32) << 2 | ((y == 0) as u32) << 3 | ((z == 31) as u32) << 4 | ((z == 0) as u32) << 5;
                if y > 0 && inner.open[r - 32] & fill != 0 { inner.stack.push(((r - 32) as u16, fill)); }
                if y < 31 && inner.open[r + 32] & fill != 0 { inner.stack.push(((r + 32) as u16, fill)); }
                if z > 0 && inner.open[r - 1] & fill != 0 { inner.stack.push(((r - 1) as u16, fill)); }
                if z < 31 && inner.open[r + 1] & fill != 0 { inner.stack.push(((r + 1) as u16, fill)); }
            }
            for a in 0..6 { for b in a + 1..6 { if set >> a & 1 != 0 && set >> b & 1 != 0 { conn |= 1 << face_pair(a, b); } } }
            if conn == ALL_CONNECTED { return conn; }
        }
    }
    conn
}
