use super::*; use crate::LodTile;
use rustc_hash::FxHashMap;
use std::time::Instant;

const STONE: u16 = 1; const TURF: u16 = 2; const WATER_B: u16 = 3; const LEAVES: u16 = 4; const GLASS: u16 = 5; const FIRST_SHAPE: u16 = 6;
fn shapes_list() -> Vec<Shape> { Shape::ALL.iter().copied().filter(|s| !matches!(s, Shape::Cube | Shape::Liquid)).collect() }
fn shape_id(s: Shape) -> u16 { FIRST_SHAPE + shapes_list().iter().position(|x| *x == s).unwrap() as u16 }
fn reg() -> Registry {
    let mut r = Registry::default();
    let mut add = |id: u16, key: &str, tags: &[&str], props: &[(Prop, u8)], shape: Shape| r.insert_block_at(BlockId(id), BlockDef { key: Sym::new(key), tags: tags.iter().map(|t| Sym::new(t)).collect(), props: Props::of(props), shape, ..Default::default() });
    add(0, "air", &[], &[], Shape::Cube);
    add(STONE, "stone", &["stone", "natural"], &[(Prop::Solid, 100), (Prop::Opaque, 100)], Shape::Cube);
    add(TURF, "meadow_turf", &["soil", "grass", "natural"], &[(Prop::Solid, 100), (Prop::Opaque, 100)], Shape::Cube);
    add(WATER_B, "water", &["liquid"], &[(Prop::Fluid, 50), (Prop::Wet, 100)], Shape::Liquid);
    add(LEAVES, "paleleaf_leaves", &["leaf"], &[(Prop::Solid, 60), (Prop::Opaque, 40)], Shape::Cube);
    add(GLASS, "saltglass", &["glass"], &[(Prop::Solid, 100), (Prop::Opaque, 5)], Shape::Cube);
    for (i, s) in shapes_list().into_iter().enumerate() { add(FIRST_SHAPE + i as u16, &format!("shape_{i}"), &[], &[(Prop::Solid, 50)], s); }
    r.rebuild(&[]); r
}
fn cell(id: u16) -> Cell { Cell::new(BlockId(id)) }

/// World function over -32..64 on each axis -> 27 real sections. Light is uniform (the light stub cannot hold more yet).
fn input(w: impl Fn(i32, i32, i32) -> Cell, pos: SectionPos, detail: bool, with_nbrs: bool) -> MeshInput {
    let mut sections: [Option<Arc<Section>>; 27] = Default::default(); let mut light: [Option<Arc<LightSection>>; 27] = Default::default();
    let mut cells = vec![Cell::AIR; SECTION_VOLUME];
    for n in 0..27 {
        if n != 13 && !with_nbrs { continue; }
        let (dx, dz, dy) = (n as i32 % 3 - 1, n as i32 / 3 % 3 - 1, n as i32 / 9 - 1);
        for (i, c) in cells.iter_mut().enumerate() { let (x, y, z) = local_from_index(i); *c = w(x as i32 + dx * 32, y as i32 + dy * 32, z as i32 + dz * 32); }
        sections[n] = Some(Arc::new(Section::from_cells(&cells))); light[n] = Some(Arc::new(LightSection::uniform(0xF0)));
    }
    MeshInput { pos, version: 7, sections, light, detail }
}
fn run(i: &MeshInput, r: &Registry) -> MeshOutput { let mut o = MeshOutput::default(); mesh_section(i, r, &mut MeshScratch::default(), &mut o); o }

/// Fill the padded arrays straight from a function (cell, raw light), for tests that need per-voxel light.
fn fill_fn(inner: &mut Inner, f: &dyn Fn(i32, i32, i32) -> (Cell, u8)) {
    inner.clear_masks();
    for y in 0..34usize { for z in 0..34usize { for x in 0..34usize {
        let (c, l) = f(x as i32 - 1, y as i32 - 1, z as i32 - 1);
        let class = inner.put(x + z * P + y * P * P, y * P + z, x, c, l);
        if class == C_SHAPE && (1..33).contains(&x) && (1..33).contains(&y) && (1..33).contains(&z) { inner.shapes.push(local_index(x - 1, y - 1, z - 1) as u16); }
    } } }
}
fn run_fn(r: &Registry, detail: bool, f: &dyn Fn(i32, i32, i32) -> (Cell, u8)) -> MeshOutput {
    let mut inner = Inner::new(); inner.sync_registry(r); fill_fn(&mut inner, f);
    let mut o = MeshOutput::default(); mesh_filled(&mut inner, SectionPos::new(0, 3, 0), detail, &mut o); o
}

#[test] fn quad_round_trip() {
    let mut g = Rng::from_seed(11);
    for _ in 0..200_000 {
        let c = CubeQuad { x: g.below(32) as u8, y: g.below(32) as u8, z: g.below(32) as u8, w: g.below(32) as u8 + 1, h: g.below(32) as u8 + 1, face: g.below(6) as u8, flip: g.below(2) == 1,
            light: g.next_u32().to_le_bytes(), material: g.below(8192) as u16, aux: g.below(4096) as u16, flags: g.below(16) as u8 };
        let q = Quad::pack(&c); assert!(!q.is_detail()); assert_eq!(q.unpack_cube(), c); assert_eq!(q.material(), c.material);
        let i6 = |g: &mut Rng| g.range(-32, 31) as i8; let o = |g: &mut Rng| g.range(-64, 959) as i16;
        let d = DetailQuad { origin: [o(&mut g), o(&mut g), o(&mut g)], u: [i6(&mut g), i6(&mut g), i6(&mut g)], v: [i6(&mut g), i6(&mut g), i6(&mut g)], tri: g.below(2) == 1, sway: g.below(4) as u8, sky: g.below(16) as u8, block: g.below(16) as u8,
            ao: g.below(4) as u8, two_sided: g.below(2) == 1, alpha_test: g.below(2) == 1, no_shadow: g.below(2) == 1, material: g.below(8192) as u16 };
        let q = Quad::pack_detail(&d); assert!(q.is_detail()); assert_eq!(q.unpack_detail(), d); assert_eq!(q.material(), d.material);
        let l = LodQuadFields { x: g.below(17) as u8, z: g.below(17) as u8, y: g.below(512) as u16, w: g.below(16) as u8 + 1, h: g.below(16) as u8 + 1, face: g.below(6) as u8, water: g.below(2) == 1, canopy: g.below(2) == 1, material: g.below(8192) as u16, drop: g.below(512) as u16 };
        assert_eq!(LodQuad::pack(&l).unpack(), l);
    }
    assert_eq!(CubeQuad::aux_ao([3, 2, 1, 0], 0b1010), 0b1010_0001_1011);
    let c = CubeQuad { aux: CubeQuad::aux_water([7, 6, 5, 0]), ..Default::default() }; assert_eq!([c.water_code(0), c.water_code(1), c.water_code(2), c.water_code(3)], [7, 6, 5, 0]);
    // every face pair has its own bit
    let mut seen = 0u16; for a in 0..6 { for b in a + 1..6 { seen |= 1 << face_pair(a, b); assert_eq!(face_pair(a, b), face_pair(b, a)); } } assert_eq!(seen, ALL_CONNECTED);
    assert_eq!((face_pair(0, 1), face_pair(1, 2), face_pair(2, 3), face_pair(4, 5)), (0, 5, 9, 14));
}

/// Triangles wind counter-clockwise seen from outside, for every face and both diagonals.
#[test] fn winding_faces_outward() {
    for face in 0..6u8 { for flip in [false, true] {
        let q = CubeQuad { x: 3, y: 4, z: 5, w: 2, h: 3, face, flip, ..Default::default() };
        let t = tri_corners(flip, matches!(face, 0 | 2 | 5));
        for tri in t.chunks(3) {
            let p: Vec<glam::Vec3> = tri.iter().map(|c| glam::Vec3::from(q.corner_pos(*c as usize))).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
            assert!(n.dot(Face::ALL[face as usize].dir().as_vec3()) > 0.99, "face {face} flip {flip}");
        }
        let mut used = [false; 4]; for c in t { used[c as usize] = true; } assert_eq!(used, [true; 4]);
    } }
}

#[test] fn flat_floor_is_one_quad() {
    let r = reg();
    let o = run(&input(|_, y, _| if y == 0 { cell(STONE) } else { Cell::AIR }, SectionPos::new(0, 0, 0), false, false), &r);
    assert_eq!(o.quad_count(), 1);
    let q = o.opaque[0].unpack_cube();
    assert_eq!((q.x, q.y, q.z, q.w, q.h, q.face, q.material), (0, 0, 0, 32, 32, 2, STONE));
    assert_eq!(q.light, [0xF0; 4]); assert_eq!([q.ao(0), q.ao(1), q.ao(2), q.ao(3)], [3; 4]);
    assert_eq!(o.face_start, [0, 0, 0, 1, 1, 1, 1]); assert_eq!((o.aabb_min, o.aabb_max), ([0, 0, 0], [32, 1, 32]));
    assert_eq!((o.pos, o.version), (SectionPos::new(0, 0, 0), 7));
    // the open layer above the floor joins the four sides and the top, never the bottom
    for a in 0..6 { for b in a + 1..6 { assert_eq!(faces_connected(o.connectivity, a, b), a != 3 && b != 3, "{a} {b}"); } }
}

#[test] fn checkerboard_is_worst_case() {
    let r = reg();
    let o = run(&input(|x, y, z| if (0..32).contains(&x) && (0..32).contains(&y) && (0..32).contains(&z) && (x + y + z) & 1 == 0 { cell(STONE) } else { Cell::AIR }, SectionPos::new(0, 2, 0), false, true), &r);
    assert_eq!(o.opaque.len(), 98_304); assert_eq!(o.quad_count(), 98_304);
    // air cells of a checkerboard only touch at corners: nothing joins opposite faces, edge cells join adjacent ones
    assert!(!faces_connected(o.connectivity, 0, 1) && !faces_connected(o.connectivity, 2, 3) && faces_connected(o.connectivity, 0, 2));
}

#[test] fn uniform_sections_take_the_fast_path() {
    let r = reg();
    let o = run(&input(|_, _, _| Cell::AIR, SectionPos::new(0, 4, 0), true, true), &r); assert!(o.is_empty()); assert_eq!(o.connectivity, ALL_CONNECTED);
    let o = run(&input(|_, _, _| cell(STONE), SectionPos::new(0, 4, 0), true, true), &r); assert!(o.is_empty()); assert_eq!(o.connectivity, 0);
    // solid at the top of the world: the sky above is open, so the top face shows
    let o = run(&input(|_, _, _| cell(STONE), SectionPos::new(0, 7, 0), false, false), &r); assert_eq!(o.quad_count(), 1); assert_eq!(o.opaque[0].unpack_cube().face, 2); assert_eq!(o.connectivity, 0);
}

fn world(seed: u64) -> impl Fn(i32, i32, i32) -> (Cell, u8) {
    move |x, y, z| {
        let h = hash_pos(seed, x, y, z);
        let ground = 12 + ((x * 3 + z * 5) % 7) + ((x / 5 + z / 3) % 4) * 2;
        let id = if y < ground { if h.is_multiple_of(23) { 0 } else if h.is_multiple_of(11) { TURF } else { STONE } }
            else if y < 18 { WATER_B } else if h.is_multiple_of(9) { [STONE, LEAVES, LEAVES, GLASS, TURF][(h >> 8) as usize % 5] } else { 0 };
        let c = if id == WATER_B { Cell::with(BlockId(id), ((h >> 20) % 4) as u8 * (y == 17) as u8, 0) } else if id == STONE && h.is_multiple_of(97) { Cell::with(BlockId(id), 0, 2) } else { cell(id) };
        (c, (h >> 32) as u8)
    }
}

/// Every greedy quad, cut back into cells, must equal the naive face set with naive AO and light.
#[test] fn greedy_matches_naive() {
    let r = reg();
    let class = |c: Cell| mesh_class(r.block(c.block()), r.bprops(c.block()));
    for seed in 0..40u64 {
        let w = world(seed); let o = run_fn(&r, false, &w);
        let mut got: FxHashMap<(u8, u8, u8, u8), (u8, CubeQuad)> = FxHashMap::default();
        for (stream, list) in [(1u8, &o.opaque[..]), (2, &o.cutout[..o.cutout_detail_start as usize]), (3, &o.water[..]), (4, &o.translucent[..o.translucent_detail_start as usize])] {
            for (qi, q) in list.iter().enumerate() {
                assert!(!q.is_detail()); let q = q.unpack_cube(); let (_, au, av) = FACE_AXES[q.face as usize];
                if stream == 1 { assert!(qi as u32 >= o.face_start[q.face as usize] && (qi as u32) < o.face_start[q.face as usize + 1]); }
                for v in 0..q.h { for u in 0..q.w { let mut c = [q.x, q.y, q.z]; c[au] += u; c[av] += v; assert!(got.insert((c[0], c[1], c[2], q.face), (stream, q)).is_none(), "face covered twice"); } }
            }
        }
        let mut want = 0;
        for y in 0..32 { for z in 0..32 { for x in 0..32 {
            let c = w(x, y, z).0; let k = class(c);
            if !matches!(k, MeshClass::Opaque | MeshClass::Cutout | MeshClass::Water | MeshClass::Translucent) { continue; }
            for f in 0..6 {
                let d = Face::ALL[f].dir(); let q = glam::IVec3::new(x, y, z) + d;
                let nc = w(q.x, q.y, q.z).0; let nk = class(nc);
                let hidden = nk == MeshClass::Opaque || (k == MeshClass::Water && nk == MeshClass::Water) || (k != MeshClass::Opaque && nk == k && nc.block() == c.block());
                let key = (x as u8, y as u8, z as u8, f as u8);
                if hidden { assert!(!got.contains_key(&key), "extra face"); continue; }
                want += 1;
                let (stream, quad) = got.get(&key).copied().unwrap_or_else(|| panic!("missing face {key:?} seed {seed}"));
                assert_eq!(stream, k as u8); assert_eq!(quad.material, c.block().0); assert_eq!(quad.flags, c.flags());
                let (_, au, av) = FACE_AXES[f]; let axis = |a: usize| glam::IVec3::from_array(std::array::from_fn(|i| (i == a) as i32));
                for corner in 0..4 {
                    let su = axis(au) * if corner & 1 != 0 { 1 } else { -1 }; let sv = axis(av) * if corner & 2 != 0 { 1 } else { -1 };
                    let opq = |p: glam::IVec3| class(w(p.x, p.y, p.z).0) == MeshClass::Opaque;
                    let (s1, s2, sc) = (opq(q + su), opq(q + sv), opq(q + su + sv));
                    let ao = if s1 && s2 { 0 } else { 3 - s1 as u8 - s2 as u8 - sc as u8 };
                    let mut cells = vec![q]; if !(s1 && s2) { for p in [q + su, q + sv, q + su + sv] { if !opq(p) { cells.push(p); } } }
                    let n = cells.len() as u32; let (mut sky, mut blk) = (0u32, 0u32);
                    for p in &cells { let l = w(p.x, p.y, p.z).1; sky += (l >> 4) as u32; blk += (l & 15) as u32; }
                    let light = (((2 * sky + n) / (2 * n)).min(15) << 4 | ((2 * blk + n) / (2 * n)).min(15)) as u8;
                    assert_eq!(quad.light[corner], light, "light seed {seed} {key:?} corner {corner}");
                    if k != MeshClass::Water { assert_eq!(quad.ao(corner), ao, "ao seed {seed} {key:?} corner {corner}"); }
                }
                if k != MeshClass::Water { let s = |a: usize, b: usize| quad.ao(a) + quad.ao(b); if s(0, 3) != s(1, 2) { assert_eq!(quad.flip, s(0, 3) > s(1, 2)); } }
            }
        } } }
        assert_eq!(want, got.len());
        assert!(o.aabb_max.iter().all(|v| *v <= 32) && (0..3).all(|a| o.aabb_min[a] < o.aabb_max[a]));
    }
}

#[test] fn edge_flags_mark_silhouettes() {
    let r = reg();
    // a 4 x 4 plateau one block above a floor: its top has four convex edges, the floor quad touching it has none on that side
    let o = run_fn(&r, false, &|x, y, z| ((if y == 0 || (y == 1 && (8..12).contains(&x) && (8..12).contains(&z)) { cell(STONE) } else { Cell::AIR }), 0xF0));
    let top = o.opaque.iter().map(|q| q.unpack_cube()).find(|q| q.face == 2 && q.y == 1).unwrap();
    assert_eq!((top.w, top.h, top.edges()), (4, 4, 0b1111));
    for q in o.opaque.iter().map(|q| q.unpack_cube()).filter(|q| q.face == 2 && q.y == 0) {
        // floor rectangles next to the plateau wall are concave there; the section border counts as open in this test world
        if q.x + q.w == 8 && q.z < 12 && q.z + q.h > 8 { assert_eq!(q.edges() & 2, 0); }
    }
    // AO darkens the floor corners at the foot of the plateau
    assert!(o.opaque.iter().map(|q| q.unpack_cube()).any(|q| q.face == 2 && q.y == 0 && (0..4).any(|c| q.ao(c) < 3)));
}

#[test] fn connectivity_follows_caves() {
    let r = reg(); let solid = |open: bool| (if open { Cell::AIR } else { cell(STONE) }, 0xF0u8);
    let c = |f: &dyn Fn(i32, i32, i32) -> bool| run_fn(&r, false, &|x, y, z| solid(f(x, y, z))).connectivity;
    assert_eq!(c(&|_, y, z| y == 5 && z == 9), 1 << face_pair(0, 1));
    assert_eq!(c(&|x, y, z| (10..20).contains(&x) && (10..20).contains(&y) && (10..20).contains(&z)), 0);
    assert_eq!(c(&|x, y, z| (y == 5 && z == 9 && x <= 16) || (x == 16 && z == 9 && y >= 5)), 1 << face_pair(1, 2));
    // two separate tunnels do not link their faces to each other
    assert_eq!(c(&|x, y, z| (y == 5 && z == 9) || (x == 20 && y == 20)), 1 << face_pair(0, 1) | 1 << face_pair(4, 5));
    // glass and water do not block sight, stone does
    let o = run_fn(&r, false, &|x, y, z| (if y == 5 && z == 9 { if x == 12 { cell(GLASS) } else if x == 20 { cell(WATER_B) } else { Cell::AIR } } else { cell(STONE) }, 0xF0));
    assert_eq!(o.connectivity, 1 << face_pair(0, 1));
    assert_eq!(c(&|x, y, z| y == 5 && z == 9 && x != 15), 0);
}

#[test] fn streams_by_class() {
    let r = reg();
    let o = run_fn(&r, false, &|x, y, z| (match (x, y, z) { (4, 4, 4) => cell(LEAVES), (8, 4, 4) | (9, 4, 4) => cell(GLASS), (12, 4, 4) => cell(STONE), (16, 4, 4) => cell(shape_id(Shape::Slab)), _ => Cell::AIR }, 0xA3));
    assert_eq!(o.opaque.len(), 6); assert_eq!(o.cutout_detail_start, 6); assert_eq!(o.cutout.len(), 12);
    // two glass blocks side by side: the shared faces vanish, the rest merge
    assert_eq!(o.translucent.len(), 6); assert_eq!(o.translucent_detail_start, 6); assert!(o.water.is_empty());
    assert!(o.cutout[..6].iter().all(|q| !q.is_detail() && q.material() == LEAVES)); assert!(o.cutout[6..].iter().all(|q| q.is_detail() && q.material() == shape_id(Shape::Slab)));
    let d = o.cutout[6].unpack_detail(); assert_eq!((d.sky, d.block, d.ao), (0xA, 3, 3));
    assert_eq!((o.aabb_min, o.aabb_max), ([4, 4, 4], [17, 5, 5]));
}

#[test] fn every_shape_emits_outward_geometry_inside_its_cell() {
    let r = reg();
    for s in shapes_list() { for level in 0..8u8 {
        let id = shape_id(s);
        // a stone floor below and a stone wall on -X, so wall-hung shapes have something to hang on
        let o = run_fn(&r, false, &|x, y, z| (if (x, y, z) == (10, 10, 10) { Cell::with(BlockId(id), level, 0) } else if y == 9 || x == 9 { cell(STONE) } else { Cell::AIR }, 0xF0));
        let quads: Vec<DetailQuad> = o.cutout[o.cutout_detail_start as usize..].iter().map(|q| q.unpack_detail()).collect();
        assert!(!quads.is_empty(), "{s:?} emits nothing"); assert!(quads.len() <= 40, "{s:?} emits {}", quads.len());
        let mut centre = glam::Vec3::ZERO; let mut n = 0.0;
        for q in &quads { assert_eq!(q.material, id); for c in 0..4 { let p = glam::Vec3::from(q.corner_pos(c)); centre += p; n += 1.0;
            assert!(p.cmpge(glam::Vec3::splat(10.0 - 0.26)).all() && p.cmple(glam::Vec3::splat(11.0 + 0.26)).all(), "{s:?} level {level} leaves its cell: {p}"); } }
        centre /= n;
        if matches!(s, Shape::Slab | Shape::Post | Shape::Carpet | Shape::Door) {
            for q in &quads { assert!(!q.two_sided && !q.tri);
                let (u, v) = (glam::IVec3::from_array(q.u.map(|x| x as i32)).as_vec3(), glam::IVec3::from_array(q.v.map(|x| x as i32)).as_vec3());
                let mid = (glam::Vec3::from(q.corner_pos(0)) + glam::Vec3::from(q.corner_pos(3))) * 0.5;
                assert!(u.cross(v).dot(mid - centre) > 0.0, "{s:?} level {level} has an inward face"); }
        }
    } }
}

#[test] fn shapes_react_to_state_and_neighbours() {
    let r = reg();
    let one = |s: Shape, level: u8, around: &dyn Fn(i32, i32, i32) -> Cell| {
        let id = shape_id(s);
        let o = run_fn(&r, false, &|x, y, z| (if (x, y, z) == (10, 10, 10) { Cell::with(BlockId(id), level, 0) } else { around(x, y, z) }, 0xF0));
        o.cutout[o.cutout_detail_start as usize..].iter().map(|q| q.unpack_detail()).collect::<Vec<_>>()
    };
    let air = |_: i32, _: i32, _: i32| Cell::AIR;
    let top = |q: &[DetailQuad]| q.iter().flat_map(|q| (0..4).map(|c| q.corner_pos(c)[1])).fold(0.0f32, f32::max);
    // slab halves, crop growth
    assert_eq!(top(&one(Shape::Slab, 0, &air)), 10.5); assert_eq!(top(&one(Shape::Slab, 1, &air)), 11.0);
    assert!(top(&one(Shape::Crop, 0, &air)) < top(&one(Shape::Crop, 15, &air)));
    // a slab resting on stone drops its hidden bottom face
    assert_eq!(one(Shape::Slab, 0, &air).len(), 6); assert_eq!(one(Shape::Slab, 0, &|_, y, _| if y == 9 { cell(STONE) } else { Cell::AIR }).len(), 5);
    // fences reach toward fences and walls
    let fence = shape_id(Shape::Fence);
    assert_eq!(one(Shape::Fence, 0, &air).len(), 6);
    assert_eq!(one(Shape::Fence, 0, &|x, y, z| if (x, y, z) == (11, 10, 10) { cell(fence) } else if (x, y, z) == (10, 10, 9) { cell(STONE) } else { Cell::AIR }).len(), 6 + 16 + 6 + 8);
    // doors move when opened, stairs turn with the facing
    assert_ne!(one(Shape::Door, 0, &air), one(Shape::Door, 4, &air)); assert_ne!(one(Shape::Stairs, 0, &air), one(Shape::Stairs, 2, &air));
    // a torch leans when it only has a wall, stands when it has a floor
    let standing = one(Shape::Torch, 0, &|_, y, _| if y == 9 { cell(STONE) } else { Cell::AIR });
    assert_ne!(standing, one(Shape::Torch, 0, &|x, _, _| if x == 11 { cell(STONE) } else { Cell::AIR })); assert_eq!(standing.len() + 1, one(Shape::Torch, 0, &air).len());
    // ladders hang on whatever wall exists
    let l = one(Shape::Ladder, 0, &|_, _, z| if z == 9 { cell(STONE) } else { Cell::AIR });
    assert!(l.iter().all(|q| q.two_sided && (0..4).all(|c| (q.corner_pos(c)[2] - 10.0625).abs() < 1e-4)));
    // plants sway and are cut out; variants depend on the place, not on the run
    let p = one(Shape::Cross, 0, &air); assert!(p.iter().all(|q| q.sway > 0 && q.alpha_test && q.two_sided)); assert_eq!(p, one(Shape::Cross, 0, &air));
    assert!(one(Shape::Crystal, 0, &air).iter().all(|q| q.tri));
}

#[test] fn water_surface_and_levels() {
    let r = reg();
    // a pool: still water, surface at y = 10 (top cell layer 9), one low flowing cell in the middle
    let pool = |x: i32, y: i32, z: i32| if y < 6 { cell(STONE) } else if y < 10 { if (x, y, z) == (16, 9, 16) { Cell::with(BlockId(WATER_B), 5, 0) } else { cell(WATER_B) } } else { Cell::AIR };
    let o = run_fn(&r, false, &|x, y, z| (pool(x, y, z), 0xF0));
    let tops: Vec<CubeQuad> = o.water.iter().map(|q| q.unpack_cube()).filter(|q| q.face == 2).collect();
    assert!(o.water.iter().all(|q| q.unpack_cube().face == 2), "water never shows faces against water or stone");
    // corners take the highest neighbour, so the dip only shows where all four cells around a corner are low: nowhere here
    assert!(tops.iter().all(|q| (0..4).all(|c| q.water_code(c) == 6))); assert_eq!(tops.len(), 1);
    // a lone flowing cell on a floor is lower than a source, and its sides drop only at the top
    let o = run_fn(&r, false, &|x, y, z| (if y < 6 { cell(STONE) } else if (x, y, z) == (16, 6, 16) { Cell::with(BlockId(WATER_B), 4, 0) } else { Cell::AIR }, 0xF0));
    assert_eq!(o.water.len(), 5);
    for q in o.water.iter().map(|q| q.unpack_cube()) {
        let codes = [q.water_code(0), q.water_code(1), q.water_code(2), q.water_code(3)];
        if q.face == 2 { assert_eq!(codes, [2; 4]); } else { assert_eq!(codes, [7, 7, 2, 2]); }
    }
    // water under water is full height
    let o = run_fn(&r, false, &|x, y, z| (if (x, z) == (16, 16) && (6..9).contains(&y) { cell(WATER_B) } else { Cell::AIR }, 0xF0));
    let side: Vec<CubeQuad> = o.water.iter().map(|q| q.unpack_cube()).filter(|q| q.face == 0).collect();
    assert_eq!(side.len(), 2); assert!(side.iter().any(|q| q.h == 2 && q.aux == 0xFFF) && side.iter().any(|q| q.h == 1 && q.water_code(2) == 6));
}

#[test] fn ground_detail_only_on_request() {
    let r = reg(); let w = |_: i32, y: i32, _: i32| (if y < 8 { cell(TURF) } else { Cell::AIR }, 0xF0u8);
    let plain = run_fn(&r, false, &w); assert_eq!(plain.cutout.len(), 0);
    let rich = run_fn(&r, true, &w);
    assert!(rich.cutout.len() > 300 && rich.cutout.len() < 1024 * 3, "{}", rich.cutout.len());
    assert_eq!(plain.opaque, rich.opaque);
    for q in rich.cutout.iter().map(|q| q.unpack_detail()) { assert!(q.tri && q.no_shadow && q.sway > 0 && q.material == TURF && q.sky == 15); let y = q.corner_pos(0)[1]; assert_eq!(y, 8.0); }
    assert_eq!(rich.cutout, run_fn(&r, true, &w).cutout);
    assert_eq!(rich.aabb_max[1], 9);
    // nothing grows under a block
    let covered = run_fn(&r, true, &|_, y, _| (if y < 8 { cell(TURF) } else if y == 8 { cell(GLASS) } else { Cell::AIR }, 0xF0)); assert_eq!(covered.cutout.len(), 0);
    let stones = run_fn(&r, true, &|_, y, _| (if y < 8 { cell(STONE) } else { Cell::AIR }, 0xF0)); assert!(!stones.cutout.is_empty() && stones.cutout.len() < 400);
}

/// The real entry point (Section, neighbours) gives the same mesh as the direct fill.
#[test] fn section_path_equals_direct_path() {
    let r = reg(); let w = world(5);
    let a = run(&input(|x, y, z| w(x, y, z).0, SectionPos::new(0, 3, 0), true, true), &r);
    let b = run_fn(&r, true, &|x, y, z| (w(x, y, z).0, 0xF0));
    assert_eq!(a.opaque, b.opaque); assert_eq!(a.cutout, b.cutout); assert_eq!(a.water, b.water); assert_eq!(a.translucent, b.translucent); assert_eq!(a.connectivity, b.connectivity); assert_eq!(a.face_start, b.face_start);
    // missing neighbours count as solid: no wall is drawn on the section border
    let alone = run(&input(|x, y, z| w(x, y, z).0, SectionPos::new(0, 3, 0), false, false), &r);
    for q in alone.opaque.iter().map(|q| q.unpack_cube()) { let (ax, _, _) = FACE_AXES[q.face as usize]; let c = [q.x, q.y, q.z][ax]; assert!(!(q.face % 2 == 0 && c == 31) && !(q.face % 2 == 1 && c == 0)); }
}

fn tile(h: impl Fn(usize, usize) -> u8) -> LodTile {
    let mut t = LodTile { pos: ColumnPos::new(3, -2), height: [0; 256], top: [BlockId(TURF); 256], canopy: [0; 256], canopy_block: [BlockId::AIR; 256], trees: Vec::new(), water: [0; 8] };
    for z in 0..16 { for x in 0..16 { t.height[x | z << 4] = h(x, z); } } t
}
#[test] fn lod_tiles() {
    let r = reg(); let p = LodParams::new(&r, 96); assert_eq!((p.water, p.leaf), (BlockId(WATER_B), BlockId(LEAVES)));
    let mut m = LodMesh::default();
    let flat = tile(|_, _| 100);
    mesh_lod(&flat, [Some(&flat); 4], &p, &mut m);
    assert_eq!(m.quads.len(), 1); let q = m.quads[0].unpack();
    assert_eq!((q.x, q.z, q.y, q.w, q.h, q.face, q.material, q.drop, q.water, q.canopy), (0, 0, 100, 16, 16, 2, TURF, 0, false, false));
    assert_eq!((m.pos, m.water_start, m.y_min, m.y_max), (flat.pos, 1, 100, 100));
    assert_eq!(q.corner_pos(3), [32.0, 100.0, 32.0]);
    // unknown neighbours: a skirt on each side
    mesh_lod(&flat, [None; 4], &p, &mut m);
    assert_eq!(m.quads.len(), 5); assert!(m.quads[1..].iter().map(|q| q.unpack()).all(|q| q.w == 16 && q.drop == p.edge_drop && q.face != 2)); assert_eq!(m.y_min, 100 - p.edge_drop);
    let px = m.quads.iter().map(|q| q.unpack()).find(|q| q.face == 0).unwrap(); assert_eq!((px.corner_pos(0), px.corner_pos(3)), ([32.0, 76.0, 0.0], [32.0, 100.0, 32.0]));
    // a lower neighbour gets a skirt exactly down to it, a higher one none
    let low = tile(|_, _| 90); let high = tile(|_, _| 120);
    mesh_lod(&flat, [Some(&low), Some(&high), Some(&flat), Some(&flat)], &p, &mut m);
    assert_eq!(m.quads.len(), 2); let s = m.quads[1].unpack(); assert_eq!((s.face, s.x, s.drop, s.y), (0, 16, 10, 100));
    // a step inside the tile: no hole between the two levels
    let step = tile(|x, _| if x < 8 { 100 } else { 110 });
    mesh_lod(&step, [Some(&step); 4], &p, &mut m);
    assert_eq!(m.quads.len(), 4); let s = m.quads.iter().map(|q| q.unpack()).find(|q| q.face == 1).unwrap(); assert_eq!((s.face, s.x, s.z, s.w, s.y, s.drop), (1, 8, 0, 16, 110, 10));
    // every height difference between neighbouring cells is closed by a skirt of that size
    let hills = tile(|x, z| 90 + ((x * 7 + z * 13) % 11) as u8);
    mesh_lod(&hills, [Some(&hills); 4], &p, &mut m);
    let mut area = 0; for q in m.quads.iter().map(|q| q.unpack()).filter(|q| q.face == 2) { area += q.w as u32 * q.h as u32; } assert_eq!(area, 256);
    let mut wall = 0u32; for q in m.quads.iter().map(|q| q.unpack()).filter(|q| q.face != 2) { wall += q.w as u32 * q.drop as u32; }
    let hh = |x: usize, z: usize| hills.height[(x & 15) | (z & 15) << 4] as i32; let mut want = 0u32;
    for z in 0..16 { for x in 0..16 { want += (hh(x, z) - hh(x + 1, z)).unsigned_abs() + (hh(x, z) - hh(x, z + 1)).unsigned_abs(); } }
    assert_eq!(wall, want);
    // trees and sea
    let mut t = tile(|x, _| if x < 4 { 80 } else { 100 }); for z in 0..16 { for x in 0..4 { let i = x | z << 4; t.water[i >> 5] |= 1 << (i & 31); } } t.canopy[8 | 8 << 4] = 6;
    mesh_lod(&t, [Some(&t); 4], &p, &mut m);
    let all: Vec<LodQuadFields> = m.quads.iter().map(|q| q.unpack()).collect();
    assert!(all[..m.water_start as usize].iter().all(|q| !q.water)); let sea = &all[m.water_start as usize..];
    assert_eq!(sea.len(), 1); assert_eq!((sea[0].y, sea[0].w, sea[0].h, sea[0].material, sea[0].water), (96, 4, 16, WATER_B, true));
    let crown: Vec<_> = all.iter().filter(|q| q.canopy).collect(); assert_eq!(crown.len(), 5); assert!(crown.iter().all(|q| q.material == LEAVES && q.y == 106 && (q.face == 2 || q.drop == 6)));
    assert!(all.iter().any(|q| q.face == 1 && q.x == 4 && q.y == 100 && q.drop == 4), "the shore drops to the water line");
    // coarser rings keep the outline
    let far = LodParams { step: 2, ..p }; mesh_lod(&hills, [Some(&hills); 4], &far, &mut m);
    let mut area = 0; for q in m.quads.iter().map(|q| q.unpack()).filter(|q| q.face == 2) { area += q.w as u32 * q.h as u32; assert!(q.x % 2 == 0 && q.w % 2 == 0); } assert_eq!(area, 256);
}

fn terrain(x: i32, y: i32, z: i32) -> Cell {
    let (fx, fz) = (x as f32, z as f32);
    let h = 14.0 + 7.0 * (fx * 0.11).sin() * (fz * 0.09).cos() + 3.0 * (fx * 0.31 + fz * 0.23).sin();
    let h = h as i32; let k = hash_pos(9, x, y, z);
    let cave = ((fx * 0.2).sin() + (y as f32 * 0.3).sin() + (fz * 0.25).cos()).abs() < 0.25;
    if y < h { if cave { Cell::AIR } else if y == h - 1 { cell(TURF) } else { cell(STONE) } }
    else if y < 12 { cell(WATER_B) }
    else if y == h && k.is_multiple_of(5) { cell(shape_id(if k.is_multiple_of(3) { Shape::Cross } else { Shape::Tuft })) }
    else if hash_pos(9, x >> 3, 0, z >> 3).is_multiple_of(3) && (y - h - 5).abs() < 3 && ((x & 7) - 4).abs() + ((z & 7) - 4).abs() < 5 { cell(LEAVES) }
    else { Cell::AIR }
}

/// Timing and the no-allocation proxy: after warm-up, no buffer may grow. Run with --nocapture to see the numbers.
#[test] fn busy_section_speed() {
    let r = reg();
    let inputs: Vec<MeshInput> = (0..6).map(|i| { let (ox, oz) = (i * 32, i * 57); input(move |x, y, z| terrain(x + ox, y, z + oz), SectionPos::new(i, 0, i), true, true) }).collect();
    let mut s = MeshScratch::default(); let mut outs: Vec<MeshOutput> = inputs.iter().map(|_| MeshOutput::default()).collect();
    for _ in 0..3 { for (i, o) in inputs.iter().zip(&mut outs) { mesh_section(i, &r, &mut s, o); } }
    let caps = |outs: &[MeshOutput], s: &MeshScratch| { let n = s.inner.as_ref().unwrap(); (outs.iter().map(|o| (o.opaque.capacity(), o.cutout.capacity(), o.water.capacity(), o.translucent.capacity())).collect::<Vec<_>>(), n.shapes.capacity(), n.stack.capacity(), n.info.capacity()) };
    let before = caps(&outs, &s);
    let rounds = 40; let t = Instant::now();
    for _ in 0..rounds { for (i, o) in inputs.iter().zip(&mut outs) { mesh_section(i, &r, &mut s, o); } }
    let per = t.elapsed().as_secs_f64() * 1e3 / (rounds * inputs.len()) as f64;
    assert_eq!(before, caps(&outs, &s), "a buffer grew after warm-up");
    let quads: usize = outs.iter().map(|o| o.quad_count()).sum::<usize>() / outs.len();
    // the same sections with detail off, and the fill alone
    let t = Instant::now(); let inner = s.inner.as_mut().unwrap();
    for _ in 0..rounds { for i in &inputs { assert!(inner.fill(i)); } }
    let fill = t.elapsed().as_secs_f64() * 1e3 / (rounds * inputs.len()) as f64;
    // worst case
    let cb = input(|x, y, z| if (x + y + z) & 1 == 0 { cell(STONE) } else { Cell::AIR }, SectionPos::new(0, 2, 0), false, true); let mut o = MeshOutput::default();
    mesh_section(&cb, &r, &mut s, &mut o); let t = Instant::now(); mesh_section(&cb, &r, &mut s, &mut o); let worst = t.elapsed().as_secs_f64() * 1e3;
    let tl = tile(|x, z| 90 + ((x * 7 + z * 13) % 11) as u8); let p = LodParams::new(&r, 96); let mut m = LodMesh::default();
    mesh_lod(&tl, [Some(&tl); 4], &p, &mut m); let t = Instant::now(); for _ in 0..1000 { mesh_lod(&tl, [Some(&tl); 4], &p, &mut m); } let lod = t.elapsed().as_secs_f64() * 1e3;
    println!("mesh: {per:.3} ms per busy section ({quads} quads avg, of which fill {fill:.3} ms); checkerboard worst case {worst:.2} ms; lod tile {lod:.2} us ({} quads)", m.quads.len());
    assert!(quads > 1500, "the bench sections are not busy: {quads}");
    assert!(per < 4.0, "over the hard cap: {per} ms");
}
