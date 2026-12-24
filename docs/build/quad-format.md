# Quad format (ws-voxel -> ws-render)

Source of truth: `crates/ws-voxel/src/mesh.rs` (`Quad`, `CubeQuad`, `DetailQuad`, `LodQuad`). This file is what the WGSL decodes.
Where this differs from renderer.md section 3, this file wins (it is what the mesher emits).

Every section quad is 12 bytes = 3 little-endian `u32` (`Quad([w0, w1, w2])`), vertex-pulled: 6 vertices per quad,
`q = vertex_index / 6`, `i = vertex_index % 6`. **`w0` bit 31 selects the kind: 0 = cube quad, 1 = detail quad.**
Positions are metres relative to the section's min corner (section = 32 m).
`material` is the **`BlockId`** (0..8191), 13 bits; the renderer keeps a material table indexed by block id.

## 1. Cube quad (kind 0): greedy faces of full cubes and liquids

| Word | Bits | Field |
|---|---|---|
| w0 | 0-4 | `x` (0..31) min cell of the rectangle |
| w0 | 5-9 | `y` |
| w0 | 10-14 | `z` |
| w0 | 15-19 | `w - 1` (extent along U, 1..32 cells) |
| w0 | 20-24 | `h - 1` (extent along V) |
| w0 | 25-27 | `face`: 0 +X, 1 -X, 2 +Y, 3 -Y, 4 +Z, 5 -Z (= `ws_types::Face`) |
| w0 | 28 | `flip` (triangle diagonal, see below) |
| w0 | 29-30 | 0 |
| w0 | 31 | 0 = cube |
| w1 | 8 bits x 4 | light of corner `c` in bits `8c..8c+7`: **sky in the high nibble, block light in the low nibble** (same byte as `LightSection::raw`) |
| w2 | 0-12 | `material` (BlockId) |
| w2 | 13-20 | AO, 2 bits per corner `c` at `13 + 2c`: 3 = open, 0 = darkest. **Not in the water stream.** |
| w2 | 21-24 | convex edge flags: bit 21 U-, 22 U+, 23 V-, 24 V+ (chipped rim). **Not in the water stream.** |
| w2 | 13-24 | **water stream only**: surface height code, 3 bits per corner `c` at `13 + 3c` |
| w2 | 25-28 | cell flags of the block: 25 Burning, 26 Wet, 27 Charged, 28 Hexed (= `ws_types::Flag`) |
| w2 | 29-31 | 0 |

Axes (always the positive world axes):

| face | N | U | V |
|---|---|---|---|
| 0 +X, 1 -X | X | +Z | +Y |
| 2 +Y, 3 -Y | Y | +X | +Z |
| 4 +Z, 5 -Z | Z | +X | +Y |

Corner index `c = cu | (cv << 1)` with `cu, cv` in {0, 1}:

```
pos(c) = vec3(x, y, z) + U * (cu * w) + V * (cv * h) + N * (1 if face is 0, 2 or 4 else 0)
```

Triangles (counter-clockwise seen from outside; `rev` = face is 0, 2 or 5):

| flip | rev | corner of vertex 0..5 |
|---|---|---|
| 0 | 0 | 0 1 2, 2 1 3 |
| 1 | 0 | 0 1 3, 0 3 2 |
| 0 | 1 | 0 2 1, 2 3 1 |
| 1 | 1 | 0 3 1, 0 2 3 |

Rust reference: `mesh::tri_corners(flip, rev) -> [u8; 6]` and `CubeQuad::corner_pos(c)`.
`flip` is set when `ao0 + ao3 > ao1 + ao2` (ties broken by light), so the diagonal joins the brighter pair.

AO to brightness: renderer.md table `[0.55, 0.72, 0.86, 1.0]` indexed by the 2-bit value.
Corner light is the rounded mean of the non-opaque cells touching that corner in the layer in front of the face.

**Water stream** (`MeshOutput::water`, any block of class Water): same layout, but bits 13-24 hold four 3-bit height codes and there is
no AO and no edge flags. After computing `pos(c)`:

```
pos.y -= f32(7 - code(c)) / 8.0
```

Code 7 = no drop. Top faces of a liquid surface use codes 0..6 (surface at 1/8 .. 7/8 m of the cell); side faces lower only
their two top corners; submerged faces are all 7. Waves are the renderer's (apply them only where `code < 7` or `face == 2`).

## 2. Detail quad (kind 1): every non-cube shape, tufts, pebbles

A parallelogram (or triangle) with origin and two edge vectors in 1/16 m.

| Word | Bits | Field |
|---|---|---|
| w0 | 0-9 | `ox`: origin x = `(ox - 64) / 16` m (range -4 .. 59.94 m) |
| w0 | 10-19 | `oy` same |
| w0 | 20-29 | `oz` same |
| w0 | 30 | `tri`: 1 = triangle (corner 3 collapses onto corner 2) |
| w0 | 31 | 1 = detail |
| w1 | 0-5, 6-11, 12-17 | edge `U` = (ux, uy, uz), each a two's complement **i6** in 1/16 m (-32..31) |
| w1 | 18-19 | `sway` 0..3 (wind amplitude class; 0 = rigid) |
| w1 | 20-23 | sky light (one value for the whole quad) |
| w1 | 24-27 | block light |
| w1 | 28 | `two_sided` (do not cull; flip the normal for back faces) |
| w1 | 29 | `alpha_test` (cut the silhouette with the material's procedural mask; uv = (cu, cv)) |
| w1 | 30-31 | AO 0..3 for the whole quad (3 = open) |
| w2 | 0-5, 6-11, 12-17 | edge `V`, i6 x 3 |
| w2 | 18-30 | `material` (BlockId) |
| w2 | 31 | `no_shadow` (skip in the shadow pass) |

```
i6(v)   = (i32(v << 26u)) >> 26          // sign extend
cu'     = cu * (1 - tri * cv)            // triangle: top edge collapses to the apex O + V
pos(c)  = (O + U * cu' + V * cv) / 16
normal  = normalize(cross(U, V))         // one-sided quads always have cross(U, V) pointing outward
```

Vertex order is always `0 1 2, 2 1 3` (counter-clockwise for the normal above; with `tri` the second triangle is degenerate).
**Sway**: displacement weight = `cv` (the mesher guarantees V runs from the anchored edge to the free edge: up for plants,
down for hanging things). Suggested amplitude `sway * 0.03 m`, phase from the world cell.
Uv for patterns and the alpha mask: `(cu, cv)`, v = 0 at the anchored edge.

Shapes are fully resolved by the mesher (facing, variants, neighbour connections, growth height): the shader needs no shape table.

## 3. Streams in `MeshOutput`

| Field | Contents | Pass |
|---|---|---|
| `opaque` | cube quads of opaque cubes, **grouped by face**: face `f` is `opaque[face_start[f] .. face_start[f + 1]]` | opaque, per-face back-face skip |
| `cutout` | `[0 .. cutout_detail_start]` cube quads of cutout cubes (leaves); `[cutout_detail_start ..]` detail quads (plants, slabs, stairs, fences, torches, ...) | opaque pass, drawn last; alpha-test only where the detail flag says so (cube quads here: always) |
| `water` | cube quads, water layout | water pass |
| `translucent` | `[0 .. translucent_detail_start]` cube quads (glass, ice); rest detail quads (panes, translucent crystals) | WBOIT |

One shader can decode any stream by branching on `w0 >> 31`; the split points exist for two-pipeline renderers.
Only `opaque` is face-sorted. `aabb_min` / `aabb_max` (blocks, max exclusive) bound all geometry; `aabb_max == [0; 3]` means empty.

`connectivity: u16`: bit `pair(a, b)` set = a non-opaque path joins faces `a` and `b` of this section (faces numbered as above).
`pair(a, b)` for `a < b`: (0,1)=0 (0,2)=1 (0,3)=2 (0,4)=3 (0,5)=4 (1,2)=5 (1,3)=6 (1,4)=7 (1,5)=8 (2,3)=9 (2,4)=10 (2,5)=11 (3,4)=12 (3,5)=13 (4,5)=14.
Use `mesh::faces_connected(conn, a, b)`. All air = `0x7FFF`, solid = 0. Bit 15 is 0.

## 4. LOD quad (8 bytes = 2 x u32), `mesh_lod`

One `LodTile` (32 m column, 16 x 16 cells of 2 m) becomes axis-aligned quads, vertex-pulled the same way. Units: cells (2 m) in x/z, metres in y.

| Word | Bits | Field |
|---|---|---|
| w0 | 0-4 | `x` 0..16 (cells) |
| w0 | 5-9 | `z` 0..16 |
| w0 | 10-18 | `y` 0..511 m: height of the top edge |
| w0 | 19-22 | `w - 1` (1..16 cells along U) |
| w0 | 23-26 | `h - 1` (top quads: cells along V; skirts: unused, 0) |
| w0 | 27-29 | `face` (2 = top, 0 / 1 / 4 / 5 = skirt facing that way) |
| w0 | 30 | `water` (water surface: draw in the LOD water pass or tint) |
| w0 | 31 | `canopy` (tree-top bump: leaf shading, optional sway) |
| w1 | 0-12 | `material` (BlockId) |
| w1 | 13-21 | `drop` 0..511 m: skirts hang from `y` down to `y - drop`; 0 for top quads |
| w1 | 22-31 | 0 |

```
top (face 2):  U = +X, V = +Z;  pos(c) = (2 * (x + cu * w), y, 2 * (z + cv * h))
skirt 0 / 1:   plane x = 2 * x, U = +Z;  pos(c) = (2 * x, y - (1 - cv) * drop, 2 * (z + cu * w))
skirt 4 / 5:   plane z = 2 * z, U = +X;  pos(c) = (2 * (x + cu * w), y - (1 - cv) * drop, 2 * z)
```

Winding: same `tri_corners(0, rev)` table as cube quads with the same `rev` rule (faces 0, 2, 5).
`LodMesh::quads[.. water_start]` is land and canopy, `[water_start ..]` water surface.
