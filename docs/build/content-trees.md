# Wild trees and biomes

Files: `content/trees/wild.ron` (25 trees), `blocks/trees.ron` (89 blocks), `items/trees.ron` (12), `recipes/trees.ron` (18), `biomes/wild.ron` (20 biomes), and now `biomes/base.ron`.
Check: `scripts/cargo-lock.sh test --release -p ws-content` (all pass, 0 content errors). No code.

## Trees
Every `TreeShape` is used at least twice. Each species is a log, leaves and a sapling (leaves drop it at 2 to 20 %); Dead shapes have no leaves, so their log drops the sapling.

| Tree | Shape | Home | What it does |
|---|---|---|---|
| blushbough | Round | blossom terraces | blossom Charm 30; blushplums |
| heather, wardberry | Shrub | heather moor | heather is passable (Solid 20 to 30), hides you (Stealth 25), thatches; wardberry leaves are Sacred 12 and drop berries (red dye) |
| cloudcedar | Giant | mistwood | needles are Wet 55: nothing under them burns, moss spreads, Thirsty plants live; hangs ropevine |
| mossbeard | Weeping | mistwood, jungle | beards are Climbable 50, give fiber and cord; hangs beardmoss |
| flatcrown | Umbrella | veldt, mesa | thorns prick (1 damage, 1 s); log Fuel 100, 3 char per log |
| waterbole | Columnar | veldt | trunk is Wet 60: waters crops within 4, will not burn |
| lanternfig | Giant | fig jungle | glowfigs (light 6 on the tree, Glow for 2 min when eaten, lumen dust) |
| fanpalm, coirpalm | Palm | jungle, palm strand | fronds give fiber and thatch; milknut (food, 2 bowls); fanpalm hangs glowdrop vine |
| hoarfir | Cone | lichen barrens, rime spires | needles Cold 20: put out fire beside them |
| goldlarch | Cone | black mire, amber grove | resin from log and needles; carries sapvine |
| needlespire | Columnar | sky meadow, chalk downs | dense dark column (Opaque 30): hedges and windbreaks |
| silverbeech | Tall | chalk downs, amber grove | beech mast (roast it); carries shelfconk |
| bogblack | Dead | black mire | Hard 45 (chert axe), fireproof, sinks, Value 25, black dye; sapling needs water within 4 |
| ribtree, marrowpear | Dead, Round | bone orchard | bonewood drops bone 12 %; marrowpears heal (Healing 30), broth gives Armor +10 |
| prismthorn | Coral | glass dunes | glasswood (see-through, Brittle); blooms glow and drop prism slivers: a workable material, Sharp 75, Hard 35, gone fast |
| rootcrown | Tall | inverted forest | leafy trunk, root crown (Levity 30); skytuber: Levity +30 and Jump +20 for 30 s |
| reefhorn | Coral | stranded reef | chalky coral wood, fireproof, kiln to chalk; polyps drop salt |
| lampwillow | Weeping | lantern marsh | fronds Glow 25 (light 3) |
| rimespire | Spiral | rime spires | log Cold 25 and Slick 30, needles Cold 30 and Brittle: a fireproof, slippery wood |
| coilwood | Spiral | whorl wood | log Magic 12 (restores sway nearby); springleaf Bouncy 70 |
| cinderbark | Umbrella | ember steppe | fireproof; emberleaf Glow 30 and clears snow within 3; emberpod = fuel and 6 torches |
| flutewood | Columnar | singing mesa | hollow: Loud 80 (heard 20 m), rings when hit, floats (Buoyant 85) |

- **Fruit** is two blocks, `x_bud` (Growth 30 to 45, about 3 to 4 days under leaves) and `x_ripe`. Use a ripe one: it drops the fruit and goes back to bud. Both fall if neither a leaf above nor a trunk beside them is left. A bud drops itself, so fruit can be moved to any leafy branch.
- Tree `fruit` also hangs five swarm plants that cannot stand on the ground: ropevine, beardmoss, glowdrop vine, sapvine, shelfconk. One tree in twelve carries one.
- Ground blocks: `glass_sand` (Slick 35, Loud 36, kilns to 2 clearpane), `cinder_soil`, `humstone` (Loud 70, rings underfoot), `bonedust` (3 % bone, white dye). All Fertile 15 so turf does not creep over them.
- No block here has Heat. Cold stays at 30 or less, so nothing freezes water.

## How biomes are placed (measured, not assumed)
The generator picks the nearest biome in (heat, wet, 6 x height, 0.3 x rough, 0.6 x weird) + 3 x rarity. Measured with a lattice of probe biomes on two seeds:
- A Balanced world has heat 25 to 65 and wet 30 to 70 (centre 45, 50). Heat above 70, wet below 20 are under 1 %. Arid adds +14 / -28, Lush +4 / +22, Frozen -34 heat.
- Flat land has rough 0. Weird is 0 on 87 % of land, above 37 on about 3 %. Strange worlds start at weird 35.
- The Classic valley's ring is ordinary upland (height 60+, rough 0, heat 27 to 55, wet 25 to 85, weird up to 37) that pinehold and highcrag win from far away. Any new biome near that climate at that height takes the ring.

So the wild biomes follow three rules (also in the file header):
1. Gentle lowland biomes sit at height 50 to 53 with a handicap (rough 25 to 50, rarity). They stop about 12 blocks above the sea.
2. Upland biomes need a climate the ring lacks: `singing_mesa` hot and dry, `sky_meadow` rough 100 (real crags, warm).
3. Strange biomes need weird 60 to 76.

`open_sea` moved to the climate centre at depth 17 (was wet 100, depth 35): water deeper than about 7 blocks is open sea whatever the coast biome is. Without it the lowland biomes took the sea off their coasts and the sea fish with it.

## Result (% of a 30 km square, seed 7; base value before in brackets)
| | Balanced | Strange | Lush | Arid | Frozen |
|---|---|---|---|---|---|
| paleleaf_wood | 35.7 (40.2) | 22.2 (45.5) | 31.5 (37.3) | 3.6 (4.4) | 3.8 (13.3) |
| pinehold | 12.2 (14.5) | 7.8 (12.8) | 7.2 (8.6) | 3.3 (5.7) | 21.5 (44.9) |
| dry_steppe | 2.2 (3.1) | 0.3 (4.0) | 0 | 46.9 (56.0) | 0 |
| shore + open_sea | 30.3 (33.7) | 15.1 (21.1) | 23.2 (25.3) | 14.2 (12.7) | 13.6 (21.8) |
| all 20 wild biomes | 12.5 | 45.9 | 18.7 | 22.2 | 46.2 |

Largest wild ones. Balanced: heather moor 2.4, sky meadow 1.6, chalk downs 1.3, amber grove 1.3, mistwood 1.3, palm strand 1.0. Strange: amber grove 10.1, bone orchard 8.6, stranded reef 7.7, inverted forest 3.7, ember steppe 3.2, rime spires 3.1. Lush: black mire 5.5, blossom terraces 2.8, fig jungle 2.5. Arid: chalk downs 8.4, sky meadow 3.8, singing mesa 3.6. Frozen: mistwood 18.3, heather moor 11.6, lichen barrens 10.8.

**Classic valley**: the 1536 m map around spawn (`valley=1 scale=2 px=768`) is identical before and after, 0 of 589 824 pixels in both `climate.png` and `top.png`. The first wild biomes stand about 1 km out (rime spires and sky meadow in the crags to the north-west, heather to the south-west).

## Flora
Every plant of `blocks/plants.ron` that can stand in the wild is in at least one biome; each biome has kinds found nowhere else or nearly so (heather moor: heather, honeywort; glass dunes: glassgrass, saltrose; ember steppe: ashbloom, slagfern, cinderpod; lantern marsh: marshwick, moonlotus, floating candlesquash; whorl wood: blinkbloom, strideroot, moonmarrow; inverted forest: balloonvine, loftbean, flingbloom ...). Base biomes got the weights asked for in garden.md and sea-sky.md, appended after the old entries so plants that stood in the valley before stand in the same place.
Not placed anywhere: wallrose (needs a wall), unripe crop stages, driftpod, closed shyfold, raftleaf (grows from its bud).

## Tuning
1. Edit numbers in `biomes/wild.ron`. Rarity 10 = 30 units of distance; 5 units of heat or wet = 25; 2 of height = 24.
2. `scripts/cargo-lock.sh build --release -p ws-gen --example map`, then `target/release/examples/map <dir> valley=1 scale=2 px=768 full=0` (ring) and `... valley=0 seed=7 scale=40 mix=lush` (shares are printed).
3. `python3 docs/build/biome_diff.py <before>/climate.png <after>/climate.png` must print 0 for the ring. "Before" = the same render with `wild.ron` emptied to `[]`.
A biome that leaks into the ring: lower its height, raise its rarity, or move its climate away from heat 27..55 / wet 25..85.

## Known gaps and requests
1. **Creatures**: no habitat lists a wild biome, so only `biomes: []` species live there. Creature owners: add the 20 keys (sea-sky.md request 4 says the same).
2. **Ores**: `humstone` is the mesa's stone and no vein lists it as a host, so the mesa has ore only below y 48 (deepstone).
3. Blossom terraces, fig jungle and flatcrown veldt are nearly absent from Balanced worlds (under 0.1 %): their climates touch a warm wet pocket and a steppe strip inside the ring map. They are Lush and Arid biomes.
4. Sky meadow cannot be gentle upland: it lives on warm crags only. Singing mesa needs heat 70+, so it is an Arid and Canyon biome.
5. `sea_fan`, `wave_anemone`, `bubblewort`, `oyster_bed` are listed in `open_sea` as asked, but the generator only roots plants with Wet >= 60 on a sea bed; these are Thirsty or Buoyant, so they will not appear under water until they carry Wet >= 60 or ws-gen learns a bed class.
6. Deep lakes (more than about 7 blocks) now count as `open_sea`.
7. Two ws-gen tests fail today for a reason outside these files (`structures::tests`: "0 of 190 sites have a loot table"); the other 19 pass.
8. Not run in the game binary: checked by content tests, the map example (biome maps and full column sections with trees) and the sums above.
