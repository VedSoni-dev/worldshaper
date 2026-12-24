# ws-gen: terrain, biomes, LOD (lead)

Files: `lib.rs` (contract, pipeline), `noise.rs`, `terrain.rs`, `biome.rs`, `lod.rs`, `fixture.rs` (test registry), `tests.rs`, `examples/map.rs`.
Caves, ores, trees, structures and the valley belong to the features agent and have their own notes.

## How it works
- `Terrain::sample(x, z)` is the whole terrain at one position: ground height, water level, climate, bed kind and (two styles) an open gap below the ground. It is pure and costs about 0.4 us. `Generator::ground`, `surface`, `lod_tile` and the column all read it, so they agree exactly.
- Height = continents (coast curve over slow noise) + mountain mask x ridged noise with gullies + hills + detail, then terraces, sea cliffs, rivers, fens, lakes, and last the authored valley (`lerp(procedural, valley.h, valley.w)`).
- Water. Sea water tops out at `sea_level - 1` (surface plane at `sea_level`). Rivers follow the zero line of a slow noise; their bed is 3 below the sea in lowland and climbs into dry passes in the mountains, so open water needs no flow. Lakes are the exception: one candidate per 1024 m cell, own water level, bowl plus a raised lip on the low side. `Ground::water` / `ColumnBuf::water` give the top water cell (-1 = dry). A test checks no water cell stands beside air.
- `terrain::fill` samples 44 x 44 positions (6 past each edge) and writes: biome stone, deepstone below y 44..50, rootstone at y 0..3, soil, top block, water, ice where heat < 13, snow where heat < 11, small plants, and undercut ledges on cliffs.
- Overhangs never change the ground height: the top 3 blocks of a position are kept and only the cliff face under them is pushed in.
- Biomes: nearest `BiomeDef` to (heat, wet, height, rough, weird) + `rarity x 3`; `rarity >= 100` and `cave` biomes are never picked. Height: 50 = sea, 53.5 at +1.5 blocks, 56 at +3, 58.5 at +12, 70 at +40, 100 at +104 (so `shore` is a thin band), under water `50 + 0.8 x depth`. Heat drops 0.36 per block above the sea. The ground shape never depends on the biome, so borders have no steps; the edge is dithered over about 5 blocks.
- Plants: weight = chance per 1000 positions. `Buoyant >= 80` floats on still water up to 2 deep, `Thirsty >= 50` stands on dry ground beside water (4x the weight), `Wet >= 60` grows 1 to 3 cells tall on beds 3 or more deep, the rest grow on the biome's own surface block.
- LOD: `LodTile` cell (i, j) = world (origin + 2i, origin + 2j), water bit `i | j << 4`. `height` is the top visible block: ground on land, top water cell on water. On land it equals the real ground at that position (cave mouths and buildings aside).
- `LodTile::trees` lists the trees rooted in the tile (place, height, radius, shape, leaf, trunk), from the same `trees::roots` that plants them; `canopy` follows from it. A test compares 120 of them with the grown columns.
- `trees::Clearings` (`structures::clearings`, `settlements::clearings`): no tree takes root where its crown would reach a story place or arena, so none is cut in half and no bare trunk is left. The hand-placed trees of the valley are `valley::hand_trees`.
- `Generator::column` = all passes + sections + `light_alone`. `Generator::fill` gives the raw cells (`ColumnBuf`).
- Options: every `TerrainStyle` is a row of multipliers in `terrain::params`; Floating and Hollow add a gap below the ground (`void_lo..void_hi`). `BiomeMix` shifts the climate (Single forces `single_biome`). Finite `WorldSize`s sink into sea before their half extent. High sea levels squeeze the land so peaks stay under y 250.
- With the Classic valley the procedural land rings the authored rect with highland and leaves a pass north of the Gap; no lake centre within 520 m of the origin.

## Measured (release, M-series, one thread)
terrain pass 0.87 ms per column; `Generator::column` 2.5 ms with shipped content, valley, light; LOD tile 0.23 ms (0.07 before it carried real trees), column 3.1 ms on a busy machine; `surface()` 1.1 us.

## Tuning
`scripts/cargo-lock.sh run --release -p ws-gen --example map -- <dir> style=jagged mix=lush size=small seed=7 x=0 z=0 scale=4 px=768 valley=1`
writes `top.png`, `climate.png`, `section.png` and prints the biome shares and timings. Look at the pictures after every change.
`scripts/cargo-lock.sh test --release -p ws-gen -- --ignored --nocapture find_places` prints cliffs and caverns worth a look.
Most numbers live in `Params` / `CLASSIC` and the `COAST`, `LAND_HEIGHT` curves at the top of `terrain.rs`.
Any change to pass 1 output: bump `GEN_VERSION` and paste the table that `tests::frozen` prints.

## Rules for the code
Only + - * / sqrt floor in anything that decides a block (no sin, exp, powf: libm differs between machines). No state between positions except pure memo caches.

## Known gaps
- No waterfalls or flowing mountain streams: high river valleys are dry.
- Mountains come as massifs 300 to 800 m across, not long ranges.
- Hollow caverns are unlit by design; `surface()` there reports the crust, not the cavern floor.
- Floating isles have no ponds.
- The valley's biome edge and rim still read as a rectangle from high above.
- Water cells are written with level 0. If the fluid sim wants another value for a full cell, change `water_c` in `terrain::fill`.
