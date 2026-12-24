# Finds of the wild: structures/world.ron, structures/dungeons.ron, structure_spawns/world.ron

64 structures built only from base blocks: 45 on the surface (`world.ron`), 19 with a way down (`dungeons.ron`), one spawn rule each.
Every structure has a `//` line above it in the RON saying what happened there; the layout is meant to say the same thing without it.

## How to change one
Recipes are Python, one function per structure, in `docs/build/gen_world_structs/part_a..e.py`. The decorator holds the spawn rule.
`python3 docs/build/gen_world_structs/build.py . check` (problems), `write` (regenerates the three RON files), `density` (finds per km2 per biome),
`text <key> [layers]`, `xsec <key> <x>`, `zsec <key> <z>` (layouts as text), `sheet <part or key,key> ["" | cut | yN] [px] [cols]` (isometric PNG).
`check` refuses: unknown blocks, lamps/bells/hives with nothing above, ladders with no wall, leaves more than 5 from a trunk, loose blocks over air,
liquids that can leak, and lists every sealed air pocket so an unreachable room shows up. The sealed pockets left are all meant (listed below).
Layouts are hand-placed plans; the only dice are a seeded `Random(key)` for weathering, so output is stable.

## Placement
- Biome lists are written for the 10 base biomes and widened in `build.py` (`KIN`) to the 20 swarm biomes by likeness (fig_jungle gets paleleaf finds, black_mire gets fen finds, and so on).
- Density before terrain rejects: 6 to 14 surface finds per km2 depending on biome, 2 in open sea, plus 6.5 per km2 underground anywhere. Any one structure repeats about every 1 to 2 km.
- Surface dungeons carry their own depth with `sink` (3 to 31 layers below ground), so they always have an entrance. Sealed ones use `underground: true` with a floor range:
  crypt of the smiths y10-30, the Choir y6-20, the mine gallery y12-40, the rest y30-84. Each has a stub passage to its edge for a cave or a pick to find.
- `sky_stair`, `signal_beacon`, `anchorite_cell`, `star_observatory`, `inland_ark`, `terrace_house` need high ground (`y_min` 104 to 114).
- Cost: wild column 0.89 ms with these rules and 0.89 ms with the file emptied (same run, M-series, release).

## Traps and hazards (all from native block behaviour, none can spread)
| Where | What | Bound |
|---|---|---|
| `kings_barrow` | plank shoring holds a 4-block gravel chimney in the passage; the lumen in the niche is the stopper of a 2-block emberflow pocket (glasstone frame and ash are the warning) | 4 gravel; 2 emberflow cells, reach 2 |
| `sunken_library`, `ember_crypt`, `singing_vault` | a saltglass plank or floor (Brittle 60): walking is safe, landing on it from a jump breaks it. Drop: 4 blocks with a ladder out / emberflow 1 deep, 3 wide / quicksilt (Toxic 30) | one plank each |
| `frost_tomb` | ice floor (Slick 85) with two pits, 3 deep, ladder in each | fall of 3 |
| `honey_barrow`, `beekeeper_cottage`, `tower_mill_ruin`, `walled_orchard` | hives over or beside the prize; hit one and 3 hum-bees come | the hive's own cooldown 600 |
| `sky_stair`, `storm_lectern` | saltglass above y110 charges in storms; russet floor and the bell conduct it | storm only, saltglass rule cooldown |
| `smuggler_cellar`, `last_gallery`, `robbed_tomb` | rubble or gravel stacked in a chimney over a blocked passage: digging the bottom brings the rest down | 5 to 12 blocks |
| `cistern` | the wen ore block in the keeper's ceiling is the drain plug of the tank above | the tank, into one room |
| `hedge_maze`, `stone_labyrinth` | bramble in dead ends (2 damage on touch) | bramble's own spread cap |

Sealed on purpose: the barrow behind its shoring, the cellar behind the fall, the mine camp behind the fall, the library pit, the crypt under the false floor of `robbed_tomb` (one wooden slab in a stone floor).

## Reasons to go in
Waystones: `drowned_causeway`, `floating_shrine`, `stone_labyrinth`. Resonators: `storm_lectern`, `sunken_library`, `singing_vault`. Altars: `giant_hand`.
Bells: `toppled_watchtower`, `sky_stair`, `beached_cog`, `deep_wreck`, `buried_clock`, `kings_barrow`, `drowned_hall`, `feast_hall`.
Keening shards (Hard 85, so a prize for late tools): `giant_ribs`, `whisper_well`, `frost_tomb`, `robbed_tomb`, `sunken_library`, `last_gallery`, `singing_vault`.
Forges, kilns, looms, hives, elder saplings, ripe crops, lumen, harrow, wen, russet, saltglass and salt in the rest.

## Known gaps
- Not seen in the running game. Checked: content test `all_content_is_valid`, ws-gen tests (18 pass), my own layout checks and renders. The one 512 x 512 wild preview held none of them.
- Crates are empty: nothing fills a stamped crate, so every prize here is a block. A loot table per structure tag would make the crates worth opening.
- `stamp` writes liquids with level 0. The flow code treats that as unfed flow, so a stamped pool that gets disturbed drains instead of flowing. For the traps this gives a short surge, which suits them; pools (salt pans, the drowned hall, the cistern) would be better as sources (level 15).
- A structure has no lore field, so the story lines live in RON comments and in the names.
- Blocks from the swarm files (building.ron, sea.ron and the rest) are not used; these were built while those were still moving.
- Large footprints (hamlet 33 x 31, hedge maze 31 x 31, the Long Sleeper 17 x 43) need level corners and will be rare in rough biomes.
- `canonical_keys_exist` in ws-content fails on the biome count (32, expects 12). Not from these files.
