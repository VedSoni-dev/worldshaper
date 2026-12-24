# Gardening and cooking

Files: `crates/ws-content/content/blocks/plants.ron` (93 blocks), `items/food.ron` (97 items), `recipes/food.ron` (158 recipes). One record per entry, hand-editable. No code.
Check: `scripts/cargo-lock.sh test --release -p ws-content`. These three files add 0 content errors and pass the 8 block tests of `tests/base_world.rs` that look at blocks (complete, rules unclamped and within budget, palette, nothing runs away).

## How plants spread, and why it holds for 100 hours
Read from `ws-sim/src/rules/eval.rs`: a `Spread` rule puts one copy in a side cell (same level), and its `Near(own kind, r) < n` test counts around the **parent**. The child sits one cell away and sees almost the same neighbours, so a planting grows into **a stand of n and stops**. It does not walk across the map. Pick from a stand and it refills.

Measured with a Monte-Carlo of that rule on a flat field, 300 days (100 hours, 3 516 random ticks per cell), budgets and crowding left out because they only slow things:

| Plant model | After 300 days |
|---|---|
| meadow flower (3 %, fewer than 4 `flower` within 4) | 4 plants, 40 of 40 stands alive, never more than 4 |
| clovermat / brookmint / pondmeal / orebloom | 5 / 6 / 13 / 4 plants, flat from day 10 |
| inkcap (20 %, dies 1 % per tick, only beside Fertile >= 50) | 57 of 60 stands alive, mean 8, largest ever 24 |
| strideroot (20 %, dies 1 %, fewer than 3 within 8) | 47 of 60 alive from a single plant, never more than 3 |

- All flowers share the base `flower` count, so 15 new kinds add no density. A bed of 4 or more never seeds itself.
- Nothing here has native `Spread`. Every rule spread has cooldown 20 and a budget of 4 to 8 with regen 2 to 4 a minute.
- Night outdoors is light 3 (`time.rs`), so "dark" rules use `Light <= 2`: true caves and unlit cellars only. Woodland kinds test for a trunk within 4 instead of light.
- Things that make something: mothorchid (one lanternmoth at dusk, 3 %, only while fewer than 2 are within 8, cooldown 1200), sapvine (resin about every 4.3 days), glowdrop vine (a glowdrop about every 4.6 days), gulpbloom (a bone per three kills), saltrose (35 % salt, only beside a salt seam), gloamthorn (12 % gloam dust). All level-gated or budgeted.
- Balloonvine launches one `driftpod` per ripening (about 4 days); the pod rises (Loose 80, Levity 70) and rots at 10 % per tick, about 17 minutes.
- Fire: ripe cinderpod has Heat 5, so a ripe hullgrain neighbour (Flammable 60) catches at 3 % per tick, about once in 3 days. Ripe rimekale (Cold 30) puts neighbours out. Blastpod is Explosive 40: radius 3, breaks loam, not stone.

## Crops
Days from seed, from `Growth % x soil factor` at 11.7 random ticks a day (tilled soil x 2.2, beside sweetvetch, Fertile 90, x 2.8):

| Crop | Tilled | With its habit | Beside sweetvetch | Habit (a `SetLevel` rule) |
|---|---|---|---|---|
| threadflax | 2.3 | | 1.8 | drops fiber and flaxseed |
| stormradish | 2.0 | | 1.6 | +2 levels per tick in a storm; ripe ones charge in storms |
| rimekale | 2.4 | 1.8 | 1.5 | snow, ice or frostlace within 2 |
| sweetvetch | 2.6 | | 2.1 | Fertile 90: speeds its neighbours |
| saltwort | 2.9 | 2.0 | 1.7 | sand beside it; 3 saltwort cook to a pinch of salt |
| loftbean | 2.9 | | 2.3 | climbs to 3 high if no other bean is within 2; regrows in 1.6 |
| wardbulb | 3.2 | | 2.5 | ripe: Dread 20, grazers keep 2.5 m away |
| cinderpod | 3.9 | | 3.0 | ripe is hot, see fire above |
| candlesquash | 4.5 | | 3.5 | ripe glows (light 7); regrows in 3.0 |
| mirerice | 4.8 | 2.8 | 2.4 | water in a side cell; dies without water within 4 |
| tanglegrape | 5.8 | 3.5 | 3.0 | a `wood` block beside it (fence, trellis); regrows in 1.6 |
| kettleleaf (on loam) | 6.7 | | 3.8 | bush; regrows in 2.7 |
| palecomb | 7.3 | 3.0 | 2.7 | light <= 5; loses a level at light >= 11 |
| moonmarrow | 9.7 | 5.0 | 4.4 | grows at night |

## Other plants, by what they are for
- **Farm helpers**: honeywort (+1 hive level at 15 % per tick, four of them about halve the refill), clovermat (Fertile 70), dewcup (Wet 55: waters within 4, stops emberflow), rustpetal (kills bramble within 2), mendwort (Healing 8 to whoever stands in it).
- **Fences and traps**: sorrowcup (poison), tanglefoot and mirecatch (Sticky), drowsebell (sleep), chimebloom (alarm, emits `chime`), reekhorn (Dread 30), gulpbloom and snagweed (bite small creatures), stormthistle (charges in storms), flingbloom, blinkbloom.
- **Climbing and crossing**: ropevine, wallrose, sapvine, loftbean, shelfconk (a solid step on trunks, Fuel 100), raftleaf (a solid pad on water), springmoss, bouncecap.
- **Reading the rock**: orebloom rings when placed with ore within 8 and only spreads there; lumenmoss needs lumen within 5, saltrose a salt seam, mirrorweed quicksilt, slagfern Heat >= 50, spiritcap something Sacred >= 20.
- **Light**: marshwick, lampkelp, glowdrop vine, moonlotus, starwort, mothorchid.

## Cooking
`Edible` is Fill. Effects are `Eaten` rules on the eater; 1200 ticks is one minute.
- Each crop has one plain dish that carries its trait (cinderpod Strength, rimekale fireproof, stormradish Speed, candlesquash Glow, loftbean Jump, palecomb Stealth, wardbulb Dread, moonmarrow Magic), then bowls (Fill 32 to 65), Kiln bakes, preserves, 11 drinks and 12 potions.
- Pantry chain: flaxseed -> flax oil; grain + honey -> barm; grapes + barm -> vinegar; breadrush -> rush flour; kettleleaf -> dried leaf. `harvest_board` (Fill 85) needs a loaf, a pickle, potted meat and jam, and adds 1 to `c_harvest_boards`.
- Six beast feeds only act on creatures: tamer's biscuit (Tameable +25 for good), calming cake, brood mash, growing gruel, racing oats (Speed +5 for good), sorrow bait.
- Every plant has a Bench graft from base stock, every crop a Hand recipe for its first seed, so nothing depends on world generation.

## Tuning
- Stand size: the `n` in a plant's `Near(.., cmp: Lt, n)`. Speed to fill: `chance`.
- Crop days = `128 / (Growth x factor)`; a habit rule adds `chance / 10000` levels per tick.
- Food: `Edible`, and `v`, `dur` in the item's rule.

## Known gaps
- No biome lists these plants (I do not own `biomes/`). Until someone adds them they exist only through grafts. Suggested weights, all Solid < 50: home_valley honeywort 6, puffclock 8, clovermat 10, larkspire 4, brookmint 10; paleleaf_wood sorrowcup 6, drowsebell 5, tanglefoot 5, puffcap 6, mothorchid 3, kettleleaf_bush_ripe 3; fen breadrush 40, pondmeal 30, marshwick 8, mirecatch 6, ringlily 4, raftleaf_bud 6, mirerice_ripe 6; dry_steppe whisperrye 80, chimebloom 4, lurefennel 4, threadflax_ripe 4; saltflat glassgrass 20, saltstar 8, saltwort_ripe 6; highcrag starwort 6, stormthistle 8; snowfell frostlace 10; shore sandbind 30; open_sea lampkelp 10, snagweed 4; lumen_grotto lumenmoss 30, springmoss 12, blindoat 10, bouncecap 10, loafcap 6; keening_hollows gloamthorn 8, shadecap 4, slagfern 3, mirrorweed 2, blinkbloom 1.
- Not run in the game: I checked data and maths only. Whether the player honours every modified prop (Size, Levity, Charged, Flammable 0) and whether fed creatures fire `Eaten` on items is up to ws-sim.
- Hanging vines and stacked loftbeans carry their own "fall when support goes" rule; the engine has no such native.
- Bouncecap is not solid (a solid block cannot rule-spread into air), so its bounce is a `Push Up` on touch.
- Drinks use up a gourd bowl; recipes cannot return a vessel.
