# Economy: items and recipes

Files: `crates/ws-content/content/items/base.ron` (98 items), `recipes/base.ron` (121 recipes). One record per line, hand-editable.
Proof: `python3 docs/build/economy_check.py` (add `--order` for the full bot log). The check now covers all content; see "Whole-content check" at the end.

## How it works
- **Blocks are not items.** A recipe that makes or eats a block uses `(kind: Block, key: ...)`. Only canonical SPEC block keys are used (the check enforces it), so nothing here waits on a block that may not exist.
- **Tools and armour are templates x material.** `pick`, `axe`, `spade`, `sickle`, `hoe`, `blade`, `spear`, `maul`, `shield`, `arrow`, `helm`, `vest`, `leggings`, `boots` are one item and one recipe each. The recipe lists only the handle (sticks, cord, planks) and has `material_units: N`: the crafter adds N of any one item with `workable: true` and stamps `ItemStack.material`. Stats come from the material's props through `ws_create::tool_stats`.
- **Materials** (bite=Hard, speed=Sharp, endurance=Mass, guard=Armor):

| Material | Hard | Sharp | Mass | Armor | From |
|---|---|---|---|---|---|
| hide | 10 | 0 | 15 | 12 | hunting |
| knapped_chert | 50 | 30 | 12 | 0 | 2 chert, hand |
| russet | 58 | 45 | 25 | 24 | Kiln |
| bellmetal | 70 | 60 | 50 | 40 | Kiln, 3 russet + 1 wen -> 4 |
| harrow | 88 | 80 | 90 | 60 | Forge, 2 ore + 1 char |
| keening | 98 | 100 | 60 | 50 | Resonator, 4 shard + 1 quicksilt bucket -> 4 |
| side materials | | | | | bone 40/22/10/8, wen 40/20/20/14, fang 45/40/8, antler 42/15/30, tusk 50/30/14, claw 55/60/6, shell 60/10/20/30, jaw_plate 66/55/30/20 |

  Sharp carries the design's Eff column (SPEC ruling 1 folds Eff and Edge into Sharp), so the dig table holds: stone with a chert pick = 3 + 40*16/50 = 15 ticks, harrow ore with a bellmetal pick = 16. No side material has Hard >= 68, so none skips a tier past bellmetal.
- **Unit costs** (progression.md 4): pick 3, axe 3, spade 1, sickle 2, hoe 2, blade 2, spear 1, maul 5, shield 1, arrow 1 (makes 8), helm 4, vest 7, leggings 6, boots 3.
- **Stations**: Hand 0 ticks; Bench 20 (40 for stations and special makes); Hearth 100, fuel 1; Kiln 160, fuel 1; Forge 300, fuel 2; Loom 60; Resonator 400.
- **Buckets**: `bucket` is empty. A filled bucket is the Bucket-role item whose `places` is that liquid: `water_bucket`, `quicksilt_bucket`, `emberflow_bucket`. Using an empty bucket on a liquid gives the item whose `places` matches; using a filled one places the block and gives `bucket` back.
- **Seeds**: `places` names the crop block. `duskberry` is both food and seed (`places: duskberry_bush`).
- **Rules on items**: striker (lights any Target with Flammable >= 1), raw meat and raw fish (20% / 10% poison), honeycomb (Speed +10 for 1 200 ticks), stew (Alive +20 for 6 000 ticks = Well-fed), fen chowder (Swimming +30), poultice (heals 20), keening chime (`Emit "chime"` r 10 for creatures to listen to).
- **Lore** is one line in a Wrenfold voice. **Icon keys** in use: stick tuft cord shard bone lump drop ingot crystal feather hide fang horn shell orb dust cloth bellows wisp scroll pot egg meat fish grain loaf root berry gourd bowl comb skewer seed pick axe spade sickle hoe blade spear maul bow sling arrow pebble shield helm vest leggings boots bucket striker gem book pack hook kite lantern compass saddle chime key. Tools and armour should be tinted by the material's `look.base`.

## Walkthrough (what the check plays)
Bite 30 is the bare hand. A block only drops when its hardness <= bite.

1. **Hands.** Logs (25), chert (30), clay, sand, gravel, plants. `1 log -> 4 plank`, `1 plank -> 4 stick`, `2 chert -> 1 knapped chert`, `tall grass -> fiber`, `3 fiber -> 1 cord`. Pick = 3 knapped chert + 2 stick (6 chert). Bench = 4 plank + 2 knapped chert. Striker = 2 knapped chert + 1 cord. Ten-minute kit (pick, axe, blade, Bench, Hearth, bedroll, one cooked meal) costs 3 logs, 20 chert, 5 stone, 3 hide, 6 fiber, 1 raw meat.
2. **Chert pick, bite 50.** Stone (40), char seam (40), russet ore (48), salt (35), lumen (45). Hearth = 5 stone + 3 stick. `char seam -> 2 char`. Kiln = 12 stone + 4 clay at the Bench. `russet ore -> russet`, `clay -> brick`, `sand -> clearpane`, `salt crystal + sand -> saltglass`. Bucket = 3 russet (or 4 plank + resin + cord before metal).
3. **Russet pick, bite 58.** Deepstone (52), wen ore (55). `3 russet + 1 wen -> 4 bellmetal`. Forge = 16 brick + 4 bellmetal + bellows (2 hide + 2 plank).
4. **Bellmetal pick, bite 70.** Harrow ore (68). Forge: `2 harrow ore + 1 char -> 1 harrow`. Resonator = 8 harrow (16 ore) + 4 saltglass + 1 keening shard.
5. **Harrow pick, bite 88.** Keening shard (85). Bucket on quicksilt. Resonator: `4 keening shard + 1 quicksilt bucket -> 4 keening` (the bucket is used up). Keening pick, bite 98.

A full keening kit (8 tools, shield, arrows, 4 armour pieces) is 41 units: 44 shards and 11 quicksilt buckets, about four keening hollows. That is the 20-hour goal.

Every item and every recipe output is reached by the bot from blocks, the creature table in progression.md 13 and bucket fills. The ladder never depends on the bonus drops (antler, tusk, claw, shell, jaw_plate, husk_core, harrow_nugget, map_shard). The recipe graph has no loops.

## What else is in
- **Cooking** (Hearth): cooked meat 35, cooked fish 25, baked egg 15, baked knobroot 22, roast gourd 20, mushroom skewer 18, flatbread 30, stew 60, fen chowder 50; `gourd -> 2 bowl`; `log -> char`; `pine log -> resin`. Hand: salt jerky 25, travel cake 45 (makes 2), moss poultice.
- **Dyes**: red (poppy), blue (bluebell), yellow (daisy), green (fern, moss), white (chalk, lily), black (char, gloam dust). All tagged `dye`; `Tag("dye")` feeds dyed cloth, boundary stones and the ray-kite.
- **Building**: plank, stonework, brick, clearpane, saltglass, thatch, path, stairs, slab, fence, door, ladder, wool, torch, lantern (two recipes), bell, shrine, altar, boundary stone.
- **Farming**: hoe, three seed recipes, compost (4 leaves, 4 plants or 4 fiber), scarecrow, hive, bucket.
- **Storage and travel**: crate, pack (Loom, 4 cloth + 2 cord), boots, ladder, path, and the special makes.
- **Ranged**: bow, arrows (material = arrowhead), sling, sling stones (chert or gravel), spear.
- **Magic**: focus_stone (lumen + wen + cord, `Magic 60`), keening_focus (`Magic 100`), essence (drop only), lumen and gloam dust.
- **Special makes** (`known: false`, the nine rubbings): grapnel, ray_kite, hand_lantern, ore_compass, bellows_pump, saddle, keening_chime, waystone_key; the Resonator plan is the ordinary `resonator` recipe.

## Choices that differ from progression.md
1. **Light tools are Hand recipes for every material**, not chert at Hand and metal at the Bench. One recipe cannot name a station per material. Maul, shield, arrows, bow, sling and all armour (hide too) are Bench.
2. **Keening is 4 shards + 1 quicksilt bucket -> 4** because a recipe cannot return the bucket.
3. **Lantern** has a Bench recipe from raw lumen so lamps arrive before the Forge; the lantern core gives 4.

## What other crates must do for this to play as written
- **Blocks**: logs tagged `trunk`, leaves `leaf`, tall_grass/reed/fern/moss `plant`. Ores, chert, clay, sand, salt_crystal, lumen, keening_shard, flowers, reed, tall_grass, kelp, moss, mushroom, glowcap, cobweb, chalk, rubble drop themselves (or the matching item here). Hardness as in progression.md 5.
- **Fuel** units = `Fuel / 10` of the thing burned: plank 10, log 20, peat 40, char 80 (char also has `Heat 70` for the Forge's Heat >= 60 rule). Stick is 5.
- **Food**: Fill restored = `Edible` (the table in progression.md 8), not `Edible / 5`.
- **Crafting**: honour `material_units` with any `workable` item; arrows carry their material.
- **Engine roles**: pack (+8 bag slots, max 2), chart, the special makes and the hoe act by item key or role; they have no rules of their own except the chime.

## Tuning
- A tier feels wrong: change `Hard`/`Sharp`/`Mass`/`Armor` on the material line. Keep `Hard` rising along chert < russet < bellmetal < harrow < keening and at or above the ore it must cut (48, 55, 68, 85); the check fails otherwise.
- A thing is too cheap: change counts in its recipe line; outputs are the number after the Thing.
- Food: `Edible` is Fill.

## Known gaps
- No coloured building blocks exist in the canonical set, so dyes only colour cloth, the kite and boundary stones.
- `glasstone`, `ash`, `mud`, `silt`, `peat`, `snow`, `ice`, `bramble`, saplings have no recipe; they are placed or burned as they are.
- `map_shard`, `antler`, `tusk`, `claw`, `shell`, `jaw_plate`, `husk_core`, `harrow_nugget` exist but nothing drops them yet. They are ready as creature drops or cairn loot.
- The content test cannot pass until the canonical blocks and biomes are written by their owners.

## Whole-content check (round 2)
`python3 docs/build/economy_check.py [--order] [--owners] [--quiet]` now reads every content file, not a fixed list: all items and recipes, block drops and forms, creature drops, rule `Drop`/`SetBlock`/`Spawn`, biome surfaces and plants, the trees of those biomes, ores, structure palettes with a spawn, bucket fills. It plays the same bot (a block gives its drops only when its `Hard` <= the best material held; hand = 30) and reports, grouped by owning file:
- **ERR**: broken references, more than 4 inputs, a ladder rung that cannot cut the next ore, a base station nobody can build, a recipe loop with no way in or one that multiplies goods.
- **UNREACHABLE**: items, recipe outputs and craftable blocks nothing hands over.
- **DEAD-END**: obtainable items that no recipe, rule, role, material use, fuel or engine key gives a purpose.
- **DROPS NO RECIPE USES**: drops that act by themselves but cannot be made into anything (food and seeds are not listed).
Exit code 1 while any ERR or UNREACHABLE remains. The engine hands over two things the content cannot show (`ENGINE_GIVES`: essence, egg) and acts on a few items by key (`ENGINE_USES`); edit those two lists at the top when that changes.

One finding changes how recipes must be written: **a block with a `drops` list never gives itself** (`ws-sim/player.rs`). Reed, fern, tall grass, bramble and every leaf drop fiber, sticks or seeds, so a recipe that asks for the block (`Exact((kind: Block, key: "reed"))`, `Tag("leaf")`) can never be made. Use the dropped item, or give the block a self-drop.

**Sickle rule (final round).** The sim now drops the block itself when a block tagged `plant`, `leaf`, `vine` or `fungus` is broken with a Cut-class tool. The check knows it (`CUT_TAGS`): once the bot holds any item with `tool: Cut`, those blocks are held whole. That alone made every reed, fern, tall grass, bramble and leaf recipe reachable, so those recipes were left as written.

Last run: `458 items, 750 recipes, 625 blocks, 170 creatures, 6 stations, final bite 98: 0 errors, 0 unreachable, 0 dead-end items, 0 drops no recipe uses`, exit 0.

Fixed in recipe files (now all mine except machines.ron):
- `flower_box` and `storm_harness` had five inputs; each lost one (bluebell, cord).
- `vent_nodule` only dropped from vent blocks nothing places in the world; `vent_nodule_from_wyrm_scale` (Forge, 1 scale -> 4) makes it reachable. The vents still want an ore or structure entry (blocks/sea.ron, ores).
- Round 2: five gear recipes moved off block `reed`; every drop feeds at least one recipe (recipes/trophies.ron).

## Progression by tier
The check plays four bots, each inside what progression.md 15 allows by then, and counts the distinct useful things some recipe gives (`--tier` lists them):

| Tier | Stations | Bite | Map | Creatures |
|---|---|---|---|---|
| 10 min | Hand, Bench, Hearth | 50 (chert) | home valley, its structures, ores reaching y 90 | harmless, hp <= 60, living in the valley |
| 1 h | + Kiln, Loom | 58 (russet) | ordinary biomes (`weird` < 30), surface structures, ores reaching y 91 | no deep or giant, hp <= 90 |
| 5 h | + Forge | 88 (harrow) | every surface biome, the lumen grotto, dungeons | all but the 14 bosses, hp <= 300 |
| 20 h | + Resonator | 98 | everything | everything |

| Tier | Total | New | Share | Tools | Weapons | Worn | Food | Building | Other |
|---|---|---|---|---|---|---|---|---|---|
| 10 min | 235 | 235 | 35 % | 12 | 24 | 13 | 23 | 108 | 51 |
| 1 h | 529 | 294 | 44 % | +19 | +4 | +11 | +56 | +153 | +50 |
| 5 h | 633 | 104 | 15 % | +5 | +3 | +6 | +12 | +48 | +29 |
| 20 h | 674 | 41 | 6 % | +4 | +5 | +8 | +4 | +3 | +17 |

The check fails on pacing when a tier's share leaves 10-35 / 25-45 / 15-35 / 5-20 %, when a tier adds nothing to tools, weapons, worn, food or building, or when a later tier loses something.

Before the fixes the split was 38 / 50 / 6 / 5 %: nearly everything was makeable inside the first hour and the Forge opened almost nothing. What moved:
- **Out of the first ten minutes (needs russet or the Loom):** carved stone and chalk, pillars, tiles, statue, well, birdbath, market counter, bookshelf, and the panel and shingle of each wood now take 1 russet; the six dyed wools are Loom work.
- **To the Forge (5 h):** stained panes, glazed tiles, lumen, leaded and smoked glass, glass block, bullseye pane, saltglass pane; chain, grille, sealed and verdigris plate, wen tile, gilt trim, clock, chandelier, weathervane, lamp post, storm and shuttered lanterns, mirror, scales, sconce, brazier, high seat, sundial, wind chime; bell, grapnel, saddle, hand lantern, lanterns from a core; the bellmetal gear (frost brand, gust bag, bell shield, crier's bell, censer, storm jar, storm glider, barding, tripwire chime, bell collar, hush lyre, rain rattle, keepsake brooch, pearl focus); eleven draughts (bitter, ember, featherfall, gill, ironbark, stride, thunder cordial, springheel jelly, mendwort salve, moon milk, starwort tisane).
- **To the Resonator (20 h):** blink tonic, giant tonic, shade elixir.

Still uneven, and not fixable from recipe files:
- Building is 108 of the 235 things at ten minutes, because the valley's own cottages hand over clearpane, brick and four woods.
- Wen drops from the tidewalker (hp 50, shore), so bellmetal is reachable in the first hour without finding wen ore. The Forge moves above keep bellmetal *work* at 5 h; the metal itself arrives early.
- The 5 h tier adds only 5 tools and 3 weapons.

## Notes for recipes/machines.ron (its author still edits it)
- No errors and nothing unreachable in it today. `gust_vent` and `tone_pipe` ask for block `reed`; that works only through the sickle rule, so the player needs a sickle before either.
- About 37 machine blocks become makeable in the 1 h tier at the Bench and almost none later. Moving the powered pieces (anything taking bellmetal, wen, a lantern core or quicksilt) to `station: Forge` would lift the thin 5 h tier and take pressure off the first hour.
- `keening_fork`, `rain_drum` and `keening_lamp` are its only 20 h pieces.
