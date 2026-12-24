//! Non-cube shapes resolved into detail quads. Coordinates are 1/16 m inside the cell (0..=16 on every axis).
//! Orientation lives in the cell's `level` nibble (see docs/build/meshing.md): bits 0-1 = facing in `Face::SIDES` order, bit 2 = flipped / open.
use super::{DetailQuad, Quad}; use ws_types::*;
type V3 = [i32; 3];
/// Face number of each side in `Face::SIDES` order.
const SIDE: [u8; 4] = [0, 1, 4, 5];

pub(super) struct Emit<'a> { out: &'a mut Vec<Quad>, org: V3, mat: u16, sky: u8, blk: u8, ao: u8, /** opaque cube neighbours, one bit per face */ nb_opq: u8, sway: u8, two_sided: bool, alpha: bool, no_shadow: bool }
impl<'a> Emit<'a> {
    pub fn new(out: &'a mut Vec<Quad>, cell: [usize; 3], mat: u16, sky: u8, blk: u8, ao: u8, nb_opq: u8) -> Self {
        Emit { out, org: [cell[0] as i32 * 16, cell[1] as i32 * 16, cell[2] as i32 * 16], mat, sky, blk, ao, nb_opq, sway: 0, two_sided: false, alpha: false, no_shadow: false }
    }
    fn push(&mut self, o: V3, u: V3, v: V3, tri: bool) {
        self.out.push(Quad::pack_detail(&DetailQuad { origin: std::array::from_fn(|i| (o[i] + self.org[i]) as i16), u: u.map(|x| x as i8), v: v.map(|x| x as i8), tri,
            sway: self.sway, sky: self.sky, block: self.blk, ao: self.ao, two_sided: self.two_sided, alpha_test: self.alpha, no_shadow: self.no_shadow, material: self.mat }));
    }
    fn quad(&mut self, o: V3, u: V3, v: V3) { self.push(o, u, v, false) }
    fn tri(&mut self, o: V3, u: V3, v: V3) { self.push(o, u, v, true) }
    /// Parallelepiped with right-handed edges a, b, c. Faces in `Face` order (+a, -a, +b, -b, +c, -c), all facing outward; `skip` drops faces.
    fn prism(&mut self, o: V3, a: V3, b: V3, c: V3, skip: u8) {
        let add = |p: V3, q: V3| [p[0] + q[0], p[1] + q[1], p[2] + q[2]];
        if skip & 1 == 0 { self.quad(add(o, a), b, c); } if skip & 2 == 0 { self.quad(o, c, b); }
        if skip & 4 == 0 { self.quad(add(o, b), c, a); } if skip & 8 == 0 { self.quad(o, a, c); }
        if skip & 16 == 0 { self.quad(add(o, c), a, b); } if skip & 32 == 0 { self.quad(o, b, a); }
    }
    /// Axis-aligned box. Faces lying on the cell boundary against an opaque cube are dropped.
    fn bx(&mut self, lo: V3, hi: V3, mut skip: u8) {
        for a in 0..3 { if hi[a] >= 16 { skip |= self.nb_opq & (1 << (2 * a)); } if lo[a] <= 0 { skip |= self.nb_opq & (2 << (2 * a)); } }
        self.prism(lo, [hi[0] - lo[0], 0, 0], [0, hi[1] - lo[1], 0], [0, 0, hi[2] - lo[2]], skip);
    }
    /// Box given for facing +X, turned to side `f`. `skip` may only name the Y faces or be symmetric.
    fn rbx(&mut self, f: usize, lo: V3, hi: V3, skip: u8) {
        let (a, b) = (rot_p(f, lo), rot_p(f, hi));
        self.bx(std::array::from_fn(|i| a[i].min(b[i])), std::array::from_fn(|i| a[i].max(b[i])), skip);
    }
}
/// Turn a point given for facing +X about the cell's vertical axis to side `f` (0 +X, 1 -X, 2 +Z, 3 -Z).
fn rot_p(f: usize, p: V3) -> V3 { match f & 3 { 0 => p, 1 => [16 - p[0], p[1], 16 - p[2]], 2 => [16 - p[2], p[1], p[0]], _ => [p[2], p[1], 16 - p[0]] } }
fn rot_v(f: usize, v: V3) -> V3 { match f & 3 { 0 => v, 1 => [-v[0], v[1], -v[2]], 2 => [-v[2], v[1], v[0]], _ => [v[2], v[1], -v[0]] } }

/// `conn`: per face, the neighbour is an opaque cube or the same shape (fences, panes join toward those). `h`: position hash for variants.
pub(super) fn emit_shape(e: &mut Emit, shape: Shape, cell: Cell, conn: u8, h: u64) {
    let lv = cell.level() as i32; let f = (lv & 3) as usize;
    let joins = |i: usize| conn >> SIDE[i] & 1 != 0;
    let nb = e.nb_opq; let wall = move |i: usize| nb >> SIDE[i] & 1 != 0;
    match shape {
        Shape::Cube | Shape::Liquid => e.bx([0, 0, 0], [16, 16, 16], 0),
        Shape::Slab => if lv & 1 != 0 { e.bx([0, 8, 0], [16, 16, 16], 0) } else { e.bx([0, 0, 0], [16, 8, 16], 0) },
        Shape::Stairs => {
            // level bit 2 = upside down; the step rises toward the facing side
            if lv & 4 != 0 { e.bx([0, 8, 0], [16, 16, 16], 0); e.rbx(f, [8, 0, 0], [16, 8, 16], 4); }
            else { e.bx([0, 0, 0], [16, 8, 16], 0); e.rbx(f, [8, 8, 0], [16, 16, 16], 8); }
        }
        Shape::Post => e.bx([5, 0, 5], [11, 16, 11], 0),
        Shape::Fence => {
            e.bx([6, 0, 6], [10, 16, 10], 0);
            for i in 0..4 { if joins(i) { let ends = if i < 2 { 0b000011 } else { 0b110000 }; e.rbx(i, [10, 6, 7], [16, 9, 9], ends); e.rbx(i, [10, 12, 7], [16, 15, 9], ends); } }
        }
        Shape::Pane => {
            let c = [joins(0), joins(1), joins(2), joins(3)]; let none = !c.contains(&true);
            e.two_sided = true;
            if none || c[0] || c[1] { let (x0, x1) = (if none || c[1] { 0 } else { 8 }, if none || c[0] { 16 } else { 8 }); e.quad([x0, 0, 8], [x1 - x0, 0, 0], [0, 16, 0]); }
            if none || c[2] || c[3] { let (z0, z1) = (if none || c[3] { 0 } else { 8 }, if none || c[2] { 16 } else { 8 }); e.quad([8, 0, z0], [0, 0, z1 - z0], [0, 16, 0]); }
        }
        Shape::Carpet => e.bx([0, 0, 0], [16, 1, 16], 8),
        Shape::Ladder => {
            // hangs on the wall named by the level, else on any wall there is
            let i = if wall(f) { f } else { (0..4).find(|&i| wall(i)).unwrap_or(f) };
            e.two_sided = true;
            for z in [2, 12] { e.quad(rot_p(i, [15, 0, z]), rot_v(i, [0, 0, 2]), [0, 16, 0]); }
            for y in [2, 6, 10, 14] { e.quad(rot_p(i, [15, y, 4]), rot_v(i, [0, 0, 8]), [0, 2, 0]); }
        }
        // closed: a leaf on the facing side; level bit 2 = open, swung onto the next side
        Shape::Door => if lv & 4 != 0 { e.rbx(f, [0, 0, 13], [16, 16, 16], 0) } else { e.rbx(f, [13, 0, 0], [16, 16, 16], 0) },
        Shape::Torch => match (0..4).find(|&i| wall(i)) {
            Some(i) if e.nb_opq & 8 == 0 => {
                // leaning out of the wall
                e.prism(rot_p(i, [14, 3, 7]), rot_v(i, [2, 0, 0]), rot_v(i, [-4, 9, 0]), rot_v(i, [0, 0, 2]), 0);
                e.rbx(i, [9, 12, 6], [13, 16, 10], 0);
            }
            _ => { e.bx([7, 0, 7], [9, 10, 9], 4); e.bx([6, 10, 6], [10, 14, 10], 0); }
        },
        Shape::Cross => {
            e.two_sided = true; e.alpha = true; e.sway = 2;
            let (hgt, jx, jz) = (12 + (h % 5) as i32, ((h >> 8) % 5) as i32, ((h >> 12) % 5) as i32);
            e.quad([jx, 0, jz], [12, 0, 12], [0, hgt, 0]); e.quad([jx, 0, jz + 12], [12, 0, -12], [0, hgt, 0]);
        }
        Shape::Crop => {
            // rows grow with the level (growth stage)
            e.two_sided = true; e.alpha = true; e.sway = 1;
            let hgt = 4 + lv * 12 / 15;
            for a in [4, 12] { e.quad([a, 0, 0], [0, 0, 16], [0, hgt, 0]); e.quad([0, 0, a], [16, 0, 0], [0, hgt, 0]); }
        }
        Shape::Tuft => tuft(e, h, 5),
        Shape::Hanging => {
            e.two_sided = true; e.alpha = true; e.sway = 2;
            let hgt = 10 + (h % 7) as i32;
            e.quad([2, 16, 2], [12, 0, 12], [0, -hgt, 0]); e.quad([2, 16, 14], [12, 0, -12], [0, -hgt, 0]);
        }
        Shape::Mushroom => {
            let (jx, jz, small) = ((h % 5) as i32 - 2, ((h >> 8) % 5) as i32 - 2, h >> 16 & 1 != 0);
            let (stem, r, cap) = if small { (4, 3, 3) } else { (7, 5, 4) };
            e.bx([7 + jx, 0, 7 + jz], [9 + jx, stem, 9 + jz], 4);
            e.bx([8 + jx - r, stem, 8 + jz - r], [8 + jx + r, stem + cap, 8 + jz + r], 0);
        }
        Shape::Crystal => {
            // three or four leaning spikes, each four triangles
            e.two_sided = true;
            for i in 0..3 + (h & 1) {
                let k = h >> (8 + i * 12);
                let (cx, cz, r) = (3 + (k % 11) as i32, 3 + ((k >> 4) % 11) as i32, 1 + (k >> 8 & 1) as i32);
                let apex = [cx + ((k >> 13) % 5) as i32 - 2, 6 + ((k >> 9) % 10) as i32, cz + ((k >> 16) % 5) as i32 - 2];
                let ring = [[cx + r, 0, cz - r], [cx - r, 0, cz - r], [cx - r, 0, cz + r], [cx + r, 0, cz + r]];
                for j in 0..4 { let (a, b) = (ring[j], ring[(j + 1) % 4]); e.tri(a, [b[0] - a[0], 0, b[2] - a[2]], [apex[0] - a[0], apex[1], apex[2] - a[2]]); }
            }
        }
        Shape::Lump => {
            let j = (h % 3) as i32;
            e.bx([1, 0, 1], [15, 9 + j, 15], 0); e.bx([3, 9 + j, 3], [13, 13 + j, 13], 8);
        }
    }
}

/// `n` paper-cut blades (triangles) standing on the cell floor.
pub(super) fn tuft(e: &mut Emit, h: u64, n: u64) {
    e.two_sided = true; e.sway = 2; e.no_shadow = true;
    const DIR: [[i32; 2]; 4] = [[1, 0], [0, 1], [1, 1], [1, -1]];
    for i in 0..n.min(5) {
        let k = h >> (i * 11);
        let (bx, bz, d) = (2 + (k % 13) as i32, 2 + ((k >> 4) % 13) as i32, DIR[(k >> 8 & 3) as usize]);
        let (hgt, lx, lz) = (5 + ((k >> 10) % 6) as i32, ((k >> 13) % 5) as i32 - 2, ((k >> 16) % 5) as i32 - 2);
        e.tri([bx - d[0], 0, bz - d[1]], [2 * d[0], 0, 2 * d[1]], [d[0] + lx, hgt, d[1] + lz]);
    }
}
/// One or two small stones on the cell floor.
pub(super) fn pebbles(e: &mut Emit, h: u64) {
    e.no_shadow = true;
    for i in 0..1 + (h & 1) {
        let k = h >> (4 + i * 12);
        let (px, pz, s, ht) = (2 + (k % 11) as i32, 2 + ((k >> 4) % 11) as i32, 2 + (k >> 8 & 1) as i32, 1 + (k >> 9 & 1) as i32);
        e.bx([px, 0, pz], [px + s, ht, pz + s], 8);
    }
}
