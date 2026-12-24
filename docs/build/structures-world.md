# Finds of the wild: structures, their loot, and how the sim asks about them

Content: `structures/world.ron` (64 surface finds), `structures/dungeons.ron` (21 places with a way down), `structure_spawns/world.ron` (85 rules),
`loot/world.ron` (96 tables), `items/relics.ron` (22 relics). Code: `crates/ws-gen/src/structures.rs`, `crates/ws-gen/examples/finds.rs`.
Every structure has a `lore` line (240 characters at most) saying what happened there; the layout is meant to say the same thing without it.

## How to change one
Recipes are Python, one function per structure, in `docs/build/gen_world_structs/part_a..f.py`; the decorator holds the spawn rule. Loot is `loot.py`, long lore is `lore.py`.
`python3 docs/build/gen_world_structs/build.py . check` (problems), `write` (regenerates structures, spawns and loot), `density` (finds per km2 per biome),
`text <key> [layers]`, `xsec <key> <x>`, `zsec <key> <z>` (layouts as text), `sheet <part or key,key> ["" | cut | yN] [px] [cols]` (isometric PNG of the layout alone).
`check` refuses: unknown blocks, hanging things with nothing above, standing things with nothing below, ladders with no wall, leaves more than 5 from a trunk,
loose blocks over air, liquids that can leak, loot keys that do not exist, a dungeon with no relic or no crate, and lists every sealed air pocket.
Layouts are hand-placed plans; the only dice are a seeded `Random(key)` for weathering, so output is stable.

## Seeing them in the world
`scripts/cargo-lock.sh run --release -p ws-gen --example finds -- <out_dir> [px=5] [seed=N] [key ...]`
finds the site of each rule nearest the origin, generates the ground round it and writes `<key>.png`: the whole site, and the same with the south half cut away.
It also prints where each site is and what its first three crates hold. All 92 rules have a site within 12 km of the origin on the default seed.
Sea-floor finds are hidden by the water in these pictures; look at the cut half.

## What the placement pass does (structures.rs)
- **A find makes its own clearing.** Trunks on the footprint (and one block outside it) and leaves within 4 blocks are removed before stamping. Before this, half the forest finds were under canopy.
- **Two finds never share ground.** Where footprints plus 6 blocks of two surface sites, or of two underground sites, meet, the rule that comes first in `structure_spawns` keeps the place.
- **Liquids are stamped as sources** (level 15), so a pool stays a pool and an opened pocket keeps pouring.
- Biome lists written for the 10 base biomes are widened in `build.py` (`KIN`) to the swarm biomes by likeness; part F names its biomes directly.
- Density before terrain rejects: 7 to 18 surface finds per km2 by biome, 3 in open sea, 6.5 per km2 underground. Any one structure repeats about every 1 to 2 km.
- Cost: wild column 0.79 to 0.96 ms over two runs with 92 rules (0.89 ms before round two; the machine was shared).

## Loot (for the sim: one call)
`Generator::crate_loot(pos) -> Vec<ItemStack>`: what the crate at `pos` holds the first time it is opened. Pure, same answer every time, empty outside structures.
- The crate rolls the table named like its structure, else the table named like one of the structure's tags, **last tag first** (`["find", "camp"]` tries `camp`, then `find`).
- `<structure>_relic` is given whole, once, to the structure's **chief crate**: its strongbox if the layout has one, else its lowest crate. Every dungeon has one, placed past the risk.
- A stack whose thing is a `Spell` is a page: learn it when taken, do not store it. 88 different spells are spread over the tables by theme.
- Wrenfold: houses use `home`, and the bakery, barn, forge, stall, cellar and magician's hut have their own modest tables. They belong to somebody; the sim may want to treat taking as theft.
- Fill each position once and never for a crate the player placed. `Generator::structure_at(pos) -> Option<Sym>` gives the structure key for the book.
- Shelves count as crates. The library has 138 bookshelves, so its table rolls 0 to 1 and is mostly cord and cloth, with about 5 pages in the whole building; the market's 23 counters and baskets roll 0 to 2.

## Relics (`items/relics.ron`)
One per dungeon, all through `Used`, all bounded by cooldowns and budgets: crown (armour for half a minute), twin wick (heals two), queen's veil (bees follow),
sleeper's breath (freezes water near you), winder's watch (stops one creature 5 s), shutter (stealth), well's voice (an animal follows), prisoner's spoon (digs soft stone),
auditor's bell (finds valuables), tide bell (rain, once a day), unreturned book (curiosity), burial mask (dread), first hammer (ore to metal in place), dry cup (removes water),
thirty-first cup (mead twice a day), canary lamp (finds loose roof), night trowel (soil to peat), choir fork (hurts deep things), clew (glowcap breadcrumbs),
tomb brush (paints plaster), miser's key (lifts furniture whole), ice saw (ice as blocks).

## Traps and hazards (native block behaviour only)
| Where | What | Bound |
|---|---|---|
| `kings_barrow` | plank shoring holds a 4-block gravel chimney; the lumen in the niche is the stopper of a 2-block emberflow pocket (glasstone frame and ash warn) | 4 gravel; emberflow reach 2 |
| `sunken_library`, `ember_crypt`, `singing_vault` | a saltglass plank or floor (Brittle 60): walking is safe, landing from a jump breaks it | one plank each |
| `frost_tomb` | ice floor with two pits, 3 deep, a ladder in each | fall of 3 |
| `painted_tomb` | tread plate before the strongbox, wire, sulk spring: the grate shuts while you stand there and opens when you step off | harmless |
| `lever_vault` | bar grate on a twitch spring, lever behind a curtain | puzzle |
| `launch_tower` | lever cocks a kick plate that throws you to the landing 12 up; no stairs | fall if you miss |
| `chalk_chapel`, `careful_camp` | tread plate or trip cord wired to a clapper bell | noise |
| `honey_barrow`, `beekeeper_cottage`, `tower_mill_ruin`, `walled_orchard` | hives by the prize | hive cooldown 600 |
| `sky_stair`, `storm_lectern`, `storm_mill` | saltglass or a storm spire charges in storms; metal conducts it | storm only |
| `smuggler_cellar`, `last_gallery`, `robbed_tomb`, `sunken_library` | rubble or gravel stacked over a blocked passage | 5 to 12 blocks |
| `cistern` | the wen ore in the keeper's ceiling is the drain plug; the tank is now a source | floods the keeper's rooms |
| `loft_quarry` | loft blocks and skypods held down by the roof: open it and they leave | the stockpile |
| `hedge_maze`, `stone_labyrinth`, `mushroom_ring` | bramble in dead ends, puffcaps in the ring | plants' own caps |

Sealed on purpose: the barrow behind its shoring, the cellar and the mine camp behind their falls, the library pit, the crypt under the wooden paving stone of `robbed_tomb`.

## One-of-a-kind places (round 4)
A spawn rule with `spacing: 0` is placed exactly once per world: `chance_pct` is then the distance from the origin in hundreds of blocks, the direction comes from the key,
and the spot is the nearest ground that will hold it (right biome within 2.4 km of the wished-for point, else any; level; outside the valley; not on a settlement).
The list is found on first use (11 to 15 ms) and shared by all threads. Random finds keep clear of these places; these places keep clear of settlements. They stand in a 14 block clearing.
- `part_g.py`: nine Leaf sites, each breaking one rule where you can see it (gravity: a hall hanging in pieces; light: shadows laid toward the lamp; scale: a table for a giant with a cottage under it;
  time: a tower mid-fall and a tree in two seasons; water: basins that spill uphill; sound: seats facing away from a muffled stage; space: a house with its rooms outside; heat: a fire of ice in a scorched ring;
  direction: four flights that only climb), the final place `the_struck_page` (a book the size of a barn with one line struck in red), and 25 clue spots.
- `part_h.py`: 20 boss arenas, one per giant and per story boss, each with the thing the fight turns on built into the ground.
- API: `Generator::story_places()`, `story_place(key)`, `story_block(key, block)`. Keys and what each is for: docs/INTEGRATION.md (`story:` and `bosses:` lines).
- Seen from the ground with `towns ... story=leaf_` (or `arena_`, `clue_`, `the_`): `<key>_top.png` and `<key>_walk.png`.
- On the default seed all 55 are placed. A place whose biome is more than 2.4 km from its wished-for point falls back to any ground that will hold it; `towns story=all` prints each with the biome it landed in.

## Known gaps
- Not seen in the running game, only in `finds` pictures and layout renders. Machines (plates, springs, grates, kick plate) are wired from the block rules as written; `docs/build/machines.md` is referenced by machines.ron but is not on disk, so none of them has been run.
- With liquids as sources, `kings_barrow` leaves a permanent emberflow puddle (reach 2) and the cistern floods its lower rooms for good. Intended, but worth a look in play.
- Creatures cannot be placed by a structure. The careful camp's bait stakes and the moth lamp attract them through block rules; nothing guarantees an inhabitant.
- Loot uses items as they are today; 22 relics are new and have no recipe by design. `economy_check.py` has not been run over them.
- `feature_tests::sight_lines_are_clear` fails on sight line 2 at the magician's rock: valley.rs is being edited by someone else. The other 20 ws-gen tests pass.
- Large footprints (hamlet, hedge maze, the Long Sleeper) need level corners and stay rare in rough biomes.
