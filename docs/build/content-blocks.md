# Base blocks, biomes, trees, ores

Files: `crates/ws-content/content/{blocks,biomes,trees,ores}/base.ron`. Checks: `crates/ws-content/tests/base_world.rs` (9 tests; they fail if a number drifts out of the ranges below).
94 blocks: the 90 canonical keys plus `hullgrain_ripe`, `knobroot_ripe`, `duskberry_bush_ripe`, `gourd_ripe`.

## How the numbers were chosen (properties.md natives)
A cell gets one random tick (RT) per 2048 ticks (16 of 32 768 per section per tick). A day is 24 000 ticks, so about 11.7 RT per cell per day.

| Thing | Props | Result |
|---|---|---|
| Fire | step = 20 ticks, burn steps = 1 + 14 x Fuel / 100, neighbour catches with Flammable % per step | log 18/72: burns 11 s, lights the next log 89 %, lights leaves 99.6 %. Plank 25/45: 7 s, 87 % plank to plank. Leaves 40/8: 2 s, 64 %. Turf 15/8: 28 % per neighbour (creeps, often dies). Thatch 60/14: 84 %. Peat 10/100: 15 s smoulder, 79 %. |
| Burnt forms | logs and peat leave `ash`; ash is Loose, Fertile 60, becomes loam when wet (Porous 50) or after about 85 min (Decay 20), then turf returns | a burn scar heals by itself |
| Growth | chance per RT = Growth % x (1 + soil Fertile / 50); 15 levels to `forms[Grown]` | knobroot 2.0 days, hullgrain 3.1, gourd 3.9 on tilled soil (Fertile 60). Duskberry 4.0 days on loam or turf. Paleleaf sapling 2.0, willow 2.4, pine 2.7, elder 8 days. Hive refills in 2.1 days. |
| Regrow | ripe bush and ripe gourd have a `Used` rule: back to the unripe block, `SetLevel` +9 / +4, drop the fruit | duskberry again in 1.6 days, gourd in 2.9 |
| Turf | Spread 30 x 1.6 on loam = 48 % per RT; Sunfed 40 = light 6 | bare loam greens over at about one block per 3.5 min per edge; dies under a roof, lives by torchlight |
| Water | Fluid 84 | 7 cells sideways, a step every 4 ticks. Emberflow 2 cells / 10 ticks. Quicksilt 3 cells / 8 ticks. |
| Light | Glow x 15 / 100 | torch 14, lantern 15, emberflow 12, hearth 11, lumen 9, glowcap 5. Leaves take 1 light per cell, water 2. |
| Digging | Hard = progression.md hardness | every row of the progression table reproduces (stone by hand 140 ticks no drop, chert pick 15, harrow ore with bellmetal 16) |
| Sound | Loud / 4 m when stepped on or broken | gravel 10 m, planks 6 m, stone 4 m, turf, thatch and wool silent |

## Deliberate choices
- **No Heat on torch, lantern, hearth, kiln, forge.** Heat lights a neighbour with `Heat x Flammable / 100` % per RT. A hearth with Heat 40 on a plank floor would burn the house in about 35 minutes, and Wrenfold with it. Only emberflow (Heat 90) and burning cells start fires. The hearth instead heals 1 HP/s to whoever sits against it.
- **No runaway chains.** Ice is Cold 40 and water needs Cold 55 to freeze, so lakes never freeze by themselves; a spell or law that raises Cold does it. Mud is Wet 40 but loam's Porous is 20 (below the 50 that soaks), so mud cannot creep. Nothing with native Spread lacks Sunfed or Thirsty.
- **Sparse plants use a rule, not native Spread.** Tall grass, fern, moss, mushrooms, glowcap, flowers and bramble spread only while fewer than 4 to 6 of their kind are within 3 to 4 blocks, so they dot the ground and never carpet it. Bramble differs from the properties.md example (native Spread 10 doubles about every 17 minutes).
- **Leaves fall** when no `trunk` block is within 5 (elder 7): 25 % per RT, or 60 % when a neighbour changes, which chains through a felled crown. Leaves placed by hand far from a log also fall.
- **Turf only takes loam and ash.** Peat, mud, silt, clay, sand, gravel and path are under Fertile 20. Tilled soil carries Alive 4 so turf cannot cover a farm; it dries back to loam in about 14 min with no water within 4 cells (Thirsty 12).
- **Crops have no Sunfed**, so they neither die at night nor in a cellar.
- **Palette:** dusty sage, ochre, slate-lavender stone, peach sand, teal-grey water. Every colour outside the `light`, `crystal` and `magic` tags has saturation at most 0.55.
- Extra tags in use: `fuel`, `deep`, `ripe`, `stable`, `scarecrow`.

## Field meanings I assumed (ws-gen, please follow or tell me)
- Biome `heat, wet, height, rough, weird`: 0..=100 climate position, height 50 = sea level. `rarity` 0 = common, 100 = never chosen by climate (home_valley is authored only). `tree_density` = trees per 1000 surface blocks. Plant weight = chance per 1000 surface blocks. `shore` = block under and beside water. `cave: true` biomes are picked underground only.
- Below y 48 use `deepstone` whatever the biome's `stone` says; y 0..3 is `rootstone`.
- Tree `crown` = leaf radius, `fruit` = a block hung under the crown on about one tree in twelve (paleleaf carries `hive`).
- Ore `per_column_x100` = veins per 32x32 column x 100, densest at `y_peak`; `hosts` = blocks a vein may replace; empty `biomes` = everywhere. Entries with biomes add to the general one. Quicksilt and emberflow veins are sealed pockets that pour out when opened.
- Chert is a surface plant entry (`Lump` shape) and a 12 % drop from gravel, not a vein.

## Requests to ws-sim
1. `Sunfed` must read sky exposure (the sky light level of the cell), not the time of day, or all turf withers every night.
2. Native Spread should refuse a target with a Fluid cell above it; today only low Fertile on river and lake beds stops turf growing under water.
3. A `Used` rule that does `SetBlock` then `SetLevel` on the same cell needs both applied (bush and gourd regrow). If only the first lands, regrow takes the full 4 days.
4. A sapling reaching `forms[Grown]` should grow the whole tree whose `TreeDef.sapling` matches; the form itself points at the bare log as a fallback.
5. Level should stay at 15 when a block has Growth and no Grown form (the hive's `Used` rule reads `Level >= 15`).
6. `Effect::Spread { into }` is written as in the properties.md Bouncecap example: `into` selects the ground the new plant stands on.

## Tuning
Change one prop and run `scripts/cargo-lock.sh test --release -p ws-content`. Growth: days = 15 / (Growth % x soil factor) x 2048 / 24 000. Fire: chance to pass on = 1 - (1 - Flammable %)^steps.

## Known gaps
- Wen ore is not tied to water (OreDef has no `near`); fen gets extra clay and peat instead.
- Hive only boosts crops beside it (Fertile 25), not within 12 m.
- Farming has no moisture pause: dry tilled soil reverts to loam instead of slowing growth.
