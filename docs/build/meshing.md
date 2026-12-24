# Meshing (ws-voxel `mesh.rs`, `mesh_shapes.rs`, `mesh_lod.rs`)

Output bits: `docs/build/quad-format.md`. This file: how it works, what it assumes, how to tune it.

## Calls
- `mesh_section(&MeshInput, &Registry, &mut MeshScratch, &mut MeshOutput)`: one section. Keep one `MeshScratch` per worker (0.7 MB, made on first use). `out` is cleared and refilled, so hand back used `MeshOutput`s to keep their vectors: then nothing allocates after warm-up.
- `mesh_lod(&LodTile, [Option<&LodTile>; 4], &LodParams, &mut LodMesh)`: one distant tile. Neighbours in `Face::SIDES` order (+X, -X, +Z, -Z). `LodParams::new(reg, sea_level)`; set `step` 2 or 4 for far rings.
- `mesh_class(def, props)`: how a block is drawn; the renderer can use it for its material table.

## Measured (release, this Mac mini, one thread, `cargo test -p ws-voxel busy_section_speed -- --nocapture`)
- Busy terrain section (hills, caves, water, trees, plants, tufts on; 7,210 quads): **0.29 to 0.32 ms**, of which copying the 34^3 neighbourhood is 0.08 to 0.09 ms.
- Worst case (3D checkerboard, 98,304 quads): 1.1 to 1.8 ms. LOD tile (noisy, 768 quads): 4 to 6 microseconds.
- All-air sections and buried solid sections return before any copy.

## Steps
1. **Copy** the section and a one-cell shell of its 26 neighbours into padded 34^3 arrays: raw cell, class, opaque flag, light. Three row bitmasks (opaque, water, other cubes) are built on the way.
2. **Faces** by bit operations on those rows: a cube face shows when the neighbour is not an opaque cube; water never shows against water; cutout and translucent cubes not against the same block.
3. **Key** per visible face: material, cell flags, class, AO (or water heights) and the four corner lights in one `u64`. **Greedy merge** per 32 x 32 slice on equal keys. Merging is exact: touching cells share corners, so equal keys mean no gradient along the merge.
4. **Edge flags** per rectangle, then the quad goes to its stream. Opaque quads come out grouped by face.
5. **Shapes**: every non-cube block becomes detail quads (`mesh_shapes.rs`).
6. **Ground detail** when `MeshInput::detail`: grass blades on blocks tagged `grass`, pebbles on `natural` + `stone`/`sand`/`soil`, only with air above.
7. **Connectivity**: flood fill of everything that is not an opaque cube, row runs at a time.

## Rules the content and sim should know
**Class of a block** (`mesh_class`): `Fluid > 0` or shape `Liquid` -> water. Shape other than `Cube` -> detail shape. Cube with `Opaque >= 90` -> opaque. Otherwise: tag `glass` or `ice`, or `Opaque` 1..24, or tag `crystal` with `Opaque < 50` -> translucent; tag `leaf` or any other `Opaque` 1..89 -> cutout; **`Opaque` missing -> opaque** (so a block whose author forgot `Opaque` still looks solid). Only opaque cubes hide faces, cast AO and block the cave culling.

**Liquid level**: level 0 = source (surface at 7/8 m); level n lowers the surface by n/8 m, floor 1/8 m; liquid above = full cell. Corners take the highest of the four cells around them.

**Orientation is read from the cell's `level` nibble** (there is no other state):

| Shape | level |
|---|---|
| Slab | bit 0: 1 = upper half |
| Stairs | bits 0-1: side the step rises toward (0 +X, 1 -X, 2 +Z, 3 -Z); bit 2: upside down |
| Door | bits 0-1: side the closed leaf sits on; bit 2: open (leaf swung to the next side) |
| Ladder | bits 0-1: preferred wall; falls back to any solid side |
| Crop | height 4/16 + level x 12/15 sixteenths (growth stage) |
| Torch | none: stands if there is a solid cube below or no wall, else leans from the first solid side |
| Fence, Pane | none: arms toward solid cubes and blocks of the same shape (panes also toward glass and leaves) |
| Cross, Tuft, Mushroom, Crystal, Lump, Hanging | none: variant from a hash of the world position, stable across remeshes |

Because `Fuel` also writes `level` when a block ignites, burning wooden stairs or doors can turn while they burn.

**Missing neighbours**: a section that is not loaded hides faces like solid rock (no wall at the edge of the loaded world), casts no AO and continues the light of the nearest known cell. Above the world is sky (light 15), below is solid. **A section must be remeshed when a neighbour arrives or changes its border cells.**

**LOD tile**: cell index `x | z << 4`, `height` = y of the surface in metres, `canopy` = extra metres of tree top, water bit `i` = `water[i >> 5] >> (i & 31) & 1` and only counts where `height < sea_level`. Canopy cells use the first block tagged `leaf`, water the block keyed `water`.

## Tuning
- Tuft density: `h & 7 >= 3` in `emit_ground_detail` (3 of 8 grass cells, 3 blades each); pebbles 1 cell in 32.
- Shape sizes: the numbers in `mesh_shapes.rs`, all in 1/16 m.
- Skirt length at unknown LOD neighbours: `LodParams::edge_drop` (24 m).
- Water surface height: `surface()` in `mesh.rs`.

## Known gaps
- Slabs, stairs and other shapes do not hide the faces of cubes behind them and are not merged with each other: a floor of 1,024 slabs is about 5,000 detail quads.
- One light and one AO value per detail quad (taken from the block's own cell); no per-corner smoothing on shapes.
- Per-voxel light could only be tested through the mesher's internal fill, because `LightSection` was still uniform-only when this was written. The public path is covered with uniform light.
- The no-allocation check is a proxy (no buffer capacity grows across 240 runs), not the counting allocator.
- LOD has no light or AO; the canopy bump is leaf-coloured down to the ground; the sea floor is not drawn under LOD water.
- A translucent cube never shows a face against the same block, so two different tints of the same glass block (flags) merge visually.
