# ws-gen features: valley, caves, ores, trees, structures

Files: `crates/ws-gen/src/{valley,valley_tables,caves,ores,trees,structures,feature_tests}.rs`, `examples/features.rs`,
`ws-content/content/structures/valley.ron`, `content/structure_spawns/base.ron`, generator `docs/build/gen_structs.py`.
Every pass is a pure function of (settings, registry, world position). Anything that crosses a column border is redrawn
from its own origin by each column it touches.

## Check images
`scripts/cargo-lock.sh run --release -p ws-gen --example features -- <out_dir> [valley village ground sections caves trees wild]`
Top views, vertical cuts (village, Yawn, hut, knoll-to-Gap), cave slices, all 12 tree shapes. Prints ms per column.

## Valley (`valley.rs`)
- Height is the formula of first-ten-minutes.md 2.1 (exp replaced by a rational bell so all machines agree), plus `PADS`
  (level ground under buildings). There is no rectangle: `Valley::weight` is 1 within 190 blocks of the knoll and fades to 0
  between about 236 and 340 blocks along an outline bent by slow noise (`OUTER` = 384 is only a cheap bound). The south cliff is
  sheer at The Yawn and bends north into a bowl while losing height; the north ridge varies 25-40 high around The Gap; rolling
  hills rise towards the rim. Forced biomes end in tongues (`w > 0.5 + noise`), and towards the rim each tree root picks the
  valley rule or the wild rule by `w`, so woods feather. The river rises at Wren Spring (-176,-88) and leaves Glasswater east
  through a gap to The Sink (292,-8), a pool in a hollow; the stream keeps its own corridor of authored ground.
  All y values below are for sea level 96 and shift with `sea_level`.
- Tune: `RIVER`, `BUMPS`, `PADS`, `PATHS`, `NATURAL` tables at the top of the file. Buildings: edit `gen_structs.py`
  (recipes + placement list `P`), then `python3 docs/build/gen_structs.py crates/ws-content/content/structures/valley.ron crates/ws-gen/src/valley_tables.rs`.
- API: `Valley::place("home_tull_bed") -> Option<BlockPos>`, `places()`, `landmarks()`, `sight_lines()`, `tree_rule()`, `top(x, z)`.
  Through the generator: `g.valley.as_ref()?.place(key)`.
- Differences from the design doc: village is Wrenfold (SPEC); First Alder stands at (5,-3), not (3,-4), because (3,-4)
  is on the sight line to The Count; 7 stepping stones, not 5 (touching, so walking works); lake is about 60 x 42.
- Water: river top cell y96 west of the weir at x=2, y95 east of it and in Glasswater.

### Places (feet position; `_door` = the free cell outside the door, `_bed` = the bedroll cell)
| key | x | y | z |
|---|---|---|---|
| `home_venn` (Venn house) | -19 | 101 | -96 |
| `home_venn_bed` | -21 | 101 | -93 |
| `home_venn_bed2` | -21 | 101 | -99 |
| `home_venn_door` | -15 | 101 | -96 |
| `home_venn_in` | -19 | 101 | -96 |
| `home_tull` (Tull house) | -19 | 101 | -82 |
| `home_tull_bed` | -21 | 101 | -79 |
| `home_tull_bed2` | -21 | 101 | -85 |
| `home_tull_door` | -15 | 101 | -82 |
| `home_tull_in` | -19 | 101 | -82 |
| `home_karsh` (Karsh house) | -19 | 101 | -69 |
| `home_karsh_bed` | -21 | 101 | -67 |
| `home_karsh_door` | -15 | 101 | -69 |
| `home_karsh_in` | -19 | 101 | -69 |
| `home_quill` (Quill house) | -33 | 101 | -87 |
| `home_quill_bed` | -35 | 101 | -85 |
| `home_quill_door` | -29 | 101 | -87 |
| `home_quill_in` | -33 | 101 | -87 |
| `forge` (Forge) | -20 | 101 | -57 |
| `forge_door` | -20 | 101 | -61 |
| `forge_work` | -20 | 101 | -56 |
| `forge_pile` | -18 | 101 | -58 |
| `forge_in` | -20 | 101 | -57 |
| `home_orrel` (Orrel house) | 19 | 101 | -97 |
| `home_orrel_bed` | 21 | 101 | -99 |
| `home_orrel_door` | 15 | 101 | -97 |
| `home_orrel_in` | 19 | 101 | -97 |
| `home_hesk` (Hesk Marrow's house) | 19 | 101 | -85 |
| `home_hesk_bed` | 21 | 101 | -87 |
| `home_hesk_door` | 15 | 101 | -85 |
| `home_hesk_in` | 19 | 101 | -85 |
| `home_ilka` (Ilka Marrow's house) | 19 | 101 | -73 |
| `home_ilka_bed` | 21 | 101 | -75 |
| `home_ilka_door` | 15 | 101 | -73 |
| `home_ilka_in` | 19 | 101 | -73 |
| `home_dell` (Dell house) | -33 | 101 | -68 |
| `home_dell_bed` | -35 | 101 | -65 |
| `home_dell_bed2` | -35 | 101 | -71 |
| `home_dell_door` | -29 | 101 | -68 |
| `home_dell_in` | -33 | 101 | -68 |
| `home_dell_cellar` | -33 | 97 | -68 |
| `bakery` (Bakery) | 20 | 101 | -57 |
| `bakery_door` | 20 | 101 | -61 |
| `bakery_in` | 20 | 101 | -57 |
| `bakery_cellar` | 20 | 97 | -57 |
| `bakery_work` | 18 | 101 | -56 |
| `home_fennick` (Fennick house) | -13 | 101 | -107 |
| `home_fennick_bed` | -15 | 101 | -109 |
| `home_fennick_door` | -13 | 101 | -103 |
| `home_fennick_in` | -13 | 101 | -107 |
| `shrine` (Shrine) | 0 | 101 | -105 |
| `shrine_door` | 0 | 101 | -101 |
| `shrine_shrine` | 0 | 102 | -108 |
| `shrine_kneel` | 0 | 101 | -106 |
| `shrine_roof` | 2 | 105 | -103 |
| `bell` (Bell tower) | 0 | 101 | -90 |
| `bell_bell` | 0 | 113 | -90 |
| `bell_ringer` | 0 | 112 | -89 |
| `bell_door` | 0 | 101 | -87 |
| `bell_top` | 0 | 116 | -90 |
| `well` (Well) | 0 | 101 | -78 |
| `stall` (Wessa's stall) | 7 | 101 | -72 |
| `stall_work` | 8 | 101 | -72 |
| `stall_customer` | 6 | 101 | -72 |
| `stall_weight` | 8 | 99 | -72 |
| `barn` (Barn) | -44 | 101 | -28 |
| `barn_door` | -40 | 101 | -28 |
| `barn_in` | -44 | 101 | -28 |
| `barn_work` | -44 | 101 | -28 |
| `hut` (Magician's hut) | -62 | 126 | -116 |
| `hut_door` | -63 | 126 | -113 |
| `hut_bed` | -65 | 126 | -119 |
| `hut_work` | -62 | 126 | -116 |
| `hut_rock` | -63 | 140 | -117 |
| `hut_in` | -63 | 126 | -117 |

Natural landmarks (y = ground + 1, ask `place(key)`): `knoll` (0,0) spawn 0,109,0 facing north; `first_alder` (7,-6); `copse` (14,10);
`pen` (-14,-10), gate on its east side; `farm` (-24,-24) field x -34..-15, z -31..-18, scarecrow at the centre; `fisher_rock` (8,-32) stand at y98;
`bridge` (0,-36) deck y98, x -1..0, z -43..-29; `village` (0,-78); `green` (0,-70), green is x -12..12, z -99..-63; `oak` Founder's Oak (-9,-71), in the green;
`grove` old grove (-82,-86), 5 elders; `boundary` 4 boundary stones at z -15, x -40/-35/-30/-25 (field to the north, pasture to the south);
`stones` The Count (70,-110) y129, 7 stones + altar; `old_arch` (58,-20) deck y98 with a 2 block gap at z -20..-19; `lake` (120,36), islet (128,40);
`wolf_wood` (-130,30) r55 (biome pinehold); `wolf_den` (-146,41); `cave` The Yawn mouth (18,79) y104; `yawn_chamber` (18,91,154);
`stepping` (-60,-48), stones x -61..-60, z -55..-41; `gap` (10,-200); `spring` (-176,-88); `sink` (292,-8); `falls` Glasswater Falls (117,64): a brook on the cliff top drops 32 blocks into a cove of the lake.
Who lives where: Venn = Odra + Pip, Tull = Brannoc + Sela, Karsh = Dov, Quill = Wessa, Orrel = Tam, Hesk, Ilka, Dell = Maro + Kessa (cellar), Fennick = Jun.
The bakery has the root cellar (`bakery_cellar`); Dov's log pile is `forge_pile`; the stall's hidden weight crate is `stall_weight`; Tam's roof is `shrine_roof`.


## Round 3: the look
- Chert: the valley removes the nodules the biome scatters and keeps or adds them only on scree and at the feet of cliffs (1 block in 13 there) and on the river's gravel (1 in 40). Outside the valley the biome files still decide (`content/biomes`, weight of `chert`).
- Hills: The Count and the crag are sums of lobes (`HILLS`: summit, foot, shoulder, spur, knob) plus ridged noise, ragged contours and rock steps; boulders of stone and cobble sit on their flanks. Everything eases off near paths, so the ways up stay walkable.
- South cliff: gullies notch its line, a ledge of changing width splits the face, pines root on the ledges. Glasswater Falls: a brook pond on the cliff top at (117,84), a two-block channel to the lip at z 71, and a column of flowing water (level 1) down to a cove of the lake. The pond and channel are source water at y 127.
- Wrenfold: every house has its own recipe in `gen_structs.py` (footprint, wall height, ridge direction, thatch / reed / shingles / tile, plaster colours, chimneys, porches, lean-tos, flower boxes). Roof courses are stair blocks turned by the stamper. Three market stalls with coloured awnings, a roofed well, gardens, washing line, cart, lamp posts, Founder's Oak in the green, a bell hanging in an open belfry.
- Paths have their own widths (`PATHS`) and worn, uneven edges (`on_path`).
- The magician's hut leans east floor by floor, its hat bends back west and droops, the chimney changes its mind twice, a door opens on thin air, a bay hangs off one beam, and three rocks float over it.

## Round 3: what moved (for ws-mind and anyone holding coordinates)
No door, bed, cellar or workplace of Wrenfold moved. Changed:
- `bell_bell` is now y 113 (was 114) and `bell_ringer` is (0,112,-89) (was (0,112,-90)): the ringer stands beside the bell, which hangs in an open belfry.
- `oak` Founder's Oak moved from (16,-114) into the green at (-9,-71). Odra waters it there.
- `grove` (Jun's old grove) moved from (-43,-104) to (-82,-86), west of the fork, so it no longer hides the hut from the knoll.
- `first_alder` moved from (5,-3) to (7,-6). The fingerpost is one `signpost` block at (-3,-2).
- `hut_rock` is (-63,140,-117). The hut keeps its door, bed and work spots.
- Beds are `bed` blocks (role Bed) except Hesk's, which is a `bedroll`. Doors are `pine_door`, `elder_door`, `willow_door`, `paleleaf_door` (all role Door).
- New: two more market stalls on the green (6..9,-68..-64 and -11..-8,-92..-88), Ilka's herb garden (25..30,-76..-70), the Tull kitchen garden (-31..-26,-100..-94), a washing line, a cart, lamp posts at the green's corners.

## Biomes inside the valley (`Column::biomes`)
Real biome ids, each border bent by noise, all inside the authored ground:
| biome | where | size |
|---|---|---|
| `pinehold` | Wolf Wood: within about 55 m of (-130,30), ragged edge; nearest edge to the knoll about (-78,18) | about 9,500 m2, wolves' habitat from the first day |
| `pinehold` | the top behind the south cliff (z beyond about 104 at x 18, bending north to the sides) and the piney parts of the north ridge | large |
| `highcrag` | the south cliff band and the mouth of The Yawn (about z 76..104), the magician's crag within about 17 m of (-64,-118) and its north-west ridge | |
| `fen` | the reedy ring around Glasswater, Wren Spring within 13 m of (-176,-88), The Sink within 15 m of (292,-8) | |
| `paleleaf_wood` | Knoll Copse within 11 m of (14,10), the old grove within 16 m of (-82,-86), leafy parts of the north ridge | |
| `home_valley` | everything else | |

## Caves (`caves.rs`)
Tunnels (worms, 0-3 per column, radius 1.9-4, up to 110 blocks, one in ten is a shaft), caverns on a 96 m grid (65%; a third are
aquifers with a pool and wen ore under it), lumen grottoes on a 352 m grid (y 28-60), keening hollows on an 800 m grid (y 6-19, quicksilt).
Nothing may open a cell in or beside a pool except the pool's own room, and liquid ore pockets only replace enclosed rock, so no liquid stands against air.
`cap` keeps a roof under water, near the shore and under the valley (12 blocks). Tune `GRIDS`, the worm count table and radii.
`caves::cave_biome(g, x, y, z)` gives `lumen_grotto` / `keening_hollows`; ore rules with those biomes use it. Column biomes are not changed.
Grottoes and hollows are returned by `Generator::landmarks`.

## Ores (`ores.rs`)
`OreDef` as written in content; depth is triangular around `y_peak`; `vein_max >= 12` makes a flat seam. Surface-biome filters
are tested at the middle of the vein's home column (cheap, slightly coarse).

## Trees (`trees.rs`)
`trees::grow(reg, def, base, seed) -> Grown { trunk, leaves }` is the one grower (sim: `tree_of_sapling(reg, sapling_key)`, write leaves only
into air, then the trunk). Planting: 3 x 3 cells, one hashed root each, chance from `Generator::tree_density` (per 1000 blocks) or, inside
the valley, `Valley::tree_rule`. Shapes wider than 6 (Giant) root only on every 4th cell both ways, so they are about 16 times rarer than their weight says.

## Structures (`structures.rs`)
`stamp(reg, def, origin, rot, buf, foundation)`: rot = quarter turns clockwise, unrotated doors face south. Layer `sink` replaces the top
ground block. Spawn rules: one candidate per `spacing` square; needs level dry ground (or water for defs tagged `water`); `underground`
uses y_min..y_max as floor depth.
Facing (level nibble, meshing.md) is set while stamping, from the layout itself: ladders hang on the solid block beside them, door leaves sit on the
outer face of their wall, stairs rise towards the higher neighbour, a slab under a ceiling is an upper slab; all turned with the rotation. Nothing spawns within 328 blocks of the origin when the valley exists.

## Measured (M-series, release)
Whole column, all passes: 0.70 ms wild, 0.91 ms valley. Caves open 3.8% of the rock in a 64 column sample.
Within 160 m of the knoll: char 1847, russet 1694, wen 934, harrow 821, keening 191 blocks.

## Known gaps
- The valley's stream starts at a spring and ends in The Sink; it does not join the wild rivers.
- Village roofs are tall for their walls (stepped thatch, five layers over three).
- Buildings are simple (plank or stone walls, stepped thatch gables); the hut's "crooked" lean is one block.
- Cave biomes do not set `Column::biomes` (it is 2D), so music/fog for grottoes must come from `cave_biome` or landmarks.
