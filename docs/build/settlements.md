# Settlements of the wild (`crates/ws-gen/src/settlements.rs`, pass 6)

One candidate per 900 m cell, placed 300 to 600 into the cell on both axes, so neighbours are 600 to 1200 m apart; 88 % of cells try, and a site needs dry,
walkable ground (16 samples in two rings) outside the valley. On the default seed: 133 settlements within 9 km of the origin, all eleven cultures present.
Everything is a pure function of (settings, registry, cell). A column stamps its own part; sites, roads and plans are cached per thread.

## API
- `Generator::settlements_near(x, z, r) -> Vec<Settlement>`: nearest first. `Settlement { id, name, culture, abandoned, center, homes: Vec<(bed, door)>, works: Vec<(job, pos)>, square, bell }`.
  `bell` is the bell block, or the shrine where a settlement has no bell. Abandoned settlements (one site in nine) have no homes and no works.
- `Generator::roads_near(x, z, r)`: road polylines (a point every 12 blocks) for maps.
- `Generator::landmarks` lists settlements (key = culture, name = settlement name). `Generator::crate_loot` answers for crates in settlement buildings
  (tables `home`, `work`, `inn`, `market`, `sacred`, or `ruin` when abandoned). Finds of `structures.rs` keep 100 blocks away from a settlement centre.
- The exact population plan for ws-sim and ws-mind is in docs/INTEGRATION.md (the `sim: people the settlements` and `mind: a ledger per settlement` lines).

## Cultures (style, trade, names)
| key | biomes | looks like | lives on |
|---|---|---|---|
| saltwright | saltflat, glass dunes, stranded reef, dry steppe | white plaster, flat brick roofs, chalk streets | salt pans |
| stiltfolk | fen, black mire, lantern marsh | willow houses on stilts, boardwalk streets, hammocks | fish racks, mire rice |
| terracer | blossom terraces, paleleaf wood, amber grove | half-timber, clay tile gables | walled fields cut into the slope, bakery |
| canopy | fig jungle, whorl wood, mistwood, inverted forest, amber grove | huts round a great trunk seven up, leaf roofs, ladders | foraging, kettleleaf |
| cloister | highcrag, sky meadow, rime spires, snowfell, pinehold, heather moor, chalk downs | dressed stone, a ring wall with a gap for each street | library, dormitories, shrine |
| delver | pinehold, heather moor, singing mesa | log cabins, shingles, gravel streets | mine shafts with head frames, forge |
| crossroads | dry steppe, flatcrown veldt, chalk downs, paleleaf wood, singing mesa | ochre plaster, mud brick, flat roofs | market stalls |
| boneholt | bone orchard, ember steppe | wool tents, rib arches over the two oldest streets | pens, racks |
| conclave | glass dunes, lantern marsh, inverted forest, ember steppe, sky meadow, and one site in sixteen anywhere | round towers two or three floors tall | library, moonmarrow |
| shorefolk | shore, palm strand | tabby cottages, thatch | fish racks |
| fellherd | snowfell, lichen barrens, heather moor, pinehold | cobble longhouses under sod roofs | pens |
Names are prefix + suffix from the culture's own lists of eight each ("Quietabbey", "Peatpool", "Deepdrift").

## How a settlement is laid out
1. **Streets** are the first 78 blocks of the roads to the east, south, west and north neighbours. Where there are fewer than two or three roads, stub streets go out in the
   driest, most level of sixteen directions.
2. **Square**: levelled and paved, radius 5 to 7, with the well in the middle and a bell frame beside it (or the shrine alone).
3. **Plots** are tried along the streets nearest first, both sides, every 12 blocks. A building is axis-aligned with its door towards the street; a plot needs no overlap,
   no street under it, dry ground (stiltfolk excepted) and a height range of at most 3 + steep/4. The floor sits at the middle height; a graded walk joins door and street.
4. **Buildings** (4 to 14) come from the culture's list: trades first, then every second one a home. Each is built as a `StructureDef` in memory and goes through
   `structures::stamp`, so doors, ladders and stairs face the right way and foundations reach the ground.
5. **Clearing**: trees go from the square and from 15 blocks either side of a street (canopy folk keep theirs).
6. **Roads** between neighbours: a straight line with a slow wander (zero at both ends), 3 wide, `path` on land, a slab deck with rails and piles over water, running bank to bank.
   No road where more than a fifth of it would be water or where it would enter the valley. A signpost 46 blocks out from each end and at the middle, a trail marker every 56.
   A find that sits on the line keeps its ground; the road stops at its edge and continues beyond.

## Seeing them
`scripts/cargo-lock.sh run --release -p ws-gen --example towns -- <out_dir> [n=6] [r=4000] [seed=N] [culture ... | abandoned]`
writes `<culture>_<name>_top.png` (isometric), `_street.png` and `_roof.png` (eye-height views, ray cast on the CPU), `road_bridge.png`, `road_mid.png`, and prints counts and costs.

## Measured (M-series, release, shared machine)
Wild column 0.81 to 0.89 ms (three runs); a column inside or beside a settlement 1.13 to 1.45 ms. Budget was 2.5 ms.
Within 9 km: 133 settlements, 1116 beds, 545 workplaces. ws-gen tests: 23 pass, among them spacing (never under 590 m), same answer twice, and every listed bed being a bed block in the generated column.

## Known gaps
- Not seen in the running game. The eye-height pictures are a CPU ray cast of the real columns, not the renderer.
- Wrenfold is joined twice: north from the end of the village path through The Gap, and east from the Glasswater path along the stream past the Sink; each goes on to the nearest settlement a road can reach (1.7 km and 0.6 km on the default seed). Inside the valley they are straight legs of `path` laid on the ground, decked where they meet water.
- Roads follow the ground; on cliffs they are a painted line, not a stair. Bridges spring from the shoulder of each bank (the highest ground within 16 blocks, at most 9 above the water) and run level between them on piles.
- A settlement with fewer than three workplaces after its plots are tried gets stalls or racks on the square, so every living settlement has at least three jobs wherever the square has room.
- Sign text is not set (signs are placed as blocks; the sim has no sign text entry yet). `roads_near` and `settlements_near` have what a sign should say.
- Buildings are axis-aligned, so on a diagonal street they stagger. Tree-top houses have no rope bridges between them.
- Workers are mapped onto the ten existing jobs (fishers are hunters, miners are builders, monks are keepers, magicians are healers).
