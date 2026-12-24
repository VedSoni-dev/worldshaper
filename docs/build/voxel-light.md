# ws-voxel: sections, columns, light

Files: `section.rs`, `light.rs`, `column.rs` (mesh is separate: `quad-format.md`).

## Section
- Index width 0 (uniform) / 4 / 8 / 16 bits, palette with a use count per entry. `get` masks the index, so any `usize` is safe.
- `set` reuses free palette slots, widens when full, and collapses to uniform by itself when one cell fills the section. It never narrows; call `compact()` when a section goes quiet (before save, on unload). `Column::compact()` does all eight.
- `palette()` order depends on edit history. Sort it before it can reach sim state. `content_hash()` and `==` ignore layout.
- `map_into(out, f)` runs `f` once per palette entry: use it for bulk reads (mesher, light), not 32768 `get`s.
- `encode` is canonical (same cells = same bytes): `u8 version=1, u16 palette_len, u8 bits (0/4/8/16), palette_len x u24 cell ascending, 32768 indices`. `decode` accepts only exactly that (length, minimal width, sorted palette, every index in range, every entry used), never panics. **It does not know the registry**: ws-save must check block ids with `palette()`.
- This differs from world-format.md section 4 (u16 ids, variable bits, block data): cells are 24 bit and the stub has no block data. Worst case is `Section::MAX_ENCODED` = 163,844 bytes (above the 80,000 `raw_len` cap in world-format.md; only reachable with > 4,800 distinct cells in one section).

## Light rules
One byte per cell, sky high nibble, block low nibble. `LightTable::new(&registry)` gives per block id: attenuation `att` (`Opaque >= 90` -> 15 = opaque, else `15*Opaque/100` rounded) and emission (`15*Glow/100` rounded).
- entering a cell costs `max(1, att)`; sky 15 going straight down into `att == 0` stays 15; above y 255 is sky 15;
- a cell holds at least its own emission (opaque lamps light their neighbours);
- unloaded columns are walls.
`effective_light(raw, sky_loss)` = what rules should read (`sky_loss` 0 at noon .. 15 at night; the sim picks the curve).

## How the sim drives it
```rust
let table = LightTable::new(&reg);            // rebuild when reg.version changes
column.light_alone(&reg);                      // worker, pure (or light_with(&table, &mut scratch))
world.insert(column); engine.column_added(pos);
let old = column.set(p, new); engine.edit(p, old, new);   // every write; level/flag-only changes are ignored
engine.run(&mut world, &table, limits::LIGHT_NODES_PER_TICK);  // once per tick, in the light step
```
`trait LightWorld { blocks(SectionPos) -> Option<&Arc<Section>>; light(SectionPos) -> Option<&Arc<LightSection>>; set_light(SectionPos, Arc<LightSection>, remesh: u32) }`.
`set_light` is called for each section whose light changed. `remesh` bit `(dx+1)+(dz+1)*3+(dy+1)*9` (same index as `MeshInput`) marks the section and the neighbours that bake its border cells. `BTreeMap<ColumnPos, Column>` implements the trait (tools, tests).

- Budget: one op per queued cell visited. Edits are always taken in (1 op each), the rest stops at the budget and continues next tick. `pending()` / `is_idle()` tell if light is settled.
- Order inside `run`: edits -> take light away -> stitch borders -> spread. Spreading waits until all removal is done, so a big darkening shows as dark first, then fills back.
- Deterministic: result depends only on the order of calls. Queue state is not saved; after loading, relight columns and call `column_added` (same as fresh).
- Registry light props changed (a law altered Opaque/Glow): rebuild the table, `light_alone` every loaded column, `engine.clear()`, `column_added` for each.
- Unloading a column needs no call. Neighbours keep the light it gave them.

## Measured (M6, release, `cargo test --release -p ws-voxel -- --ignored bench_ --nocapture`)
- `Section::get`: 0.3-1.0 ns (random index, all widths). `set`: 6-22 ns. `from_cells`: 40-110 us (random cells, the worst case). encode+decode: 20-40 us.
- `light_alone`: 0.30 ms median, 0.49 ms worst (hills, caves, lake, trees, lamps); 0.12 ms flat ground.
- Stitching: about 0.25 ms per arriving column. Surface edit (lamp or block, place or remove): 36 us average.
- 64x64 roof at y 200: 1.46 M ops spread over 25 ticks, worst tick 2.7 ms at the 60k budget (15-70 ns per op).

## Known gaps
- Light near an unloaded neighbour can stay too dark after a removal there until that neighbour loads again and is stitched.
- No dynamic (entity/held item) light here; that is render-side.
- `from_cells` on noisy input with 3-32 kinds is the slow path (linear palette search).
