# Sea, shore and sky content

Files: `creatures/water_sky.ron` (35 species), `blocks/sea.ron` (22), `items/sea.ron` (26), `recipes/sea.ron` (24).
No code. `all_content_is_valid` reports nothing from these files; the 8 block tests of `base_world.rs` that look at every block pass.

## Engine facts this content is built on (read from ws-sim, not assumed)
- **Rules cannot replace water.** `SetBlock`, `Spread` and `Break` skip cells with Hard 100, and a non-solid spreader only takes air. So nothing here grows *into* water: corals and sponges replace sand, vents replace stone, barnacles and glasswort spread in air beside water. Non-solid sea plants (bubblewort, sea fan, anemone, oyster) reach the world by worldgen, drops or the player's hand.
- **Breath**: the player loses breath only while the eye cell has `Fluid`. `bubblewort` is a non-fluid plant, so a head inside it breathes. Two stacked make a breathing post.
- **Player props start at 0**, and `Speed`/`Jump` scale by v/54 and v/31. Gear therefore uses `Set`: Speed 76 = 1.4x, Levity 42 = gravity x 0.16, any Flying lets `SetFly` work. (`honeycomb` in base uses `Speed Add 10`, which gives the player 10/54 speed. Lead: probably wants `Set 64`.)
- **Item rules**: `Other` = holder, `Consume` takes one from the stack. `Ate(what: (kinds: 8))` on a creature = fed by the player.
- `known: false` recipes appear once every ingredient has been held, so sea gear is discovered by exploring.

## Loops
| Loop | Parts | Bound |
|---|---|---|
| Reef | `reefwright` lays coral on sand (4 kinds) and mends `coral_bone`; `furrow_coral` creeps; `coralbeak` turns coral to sand | builds under 8 corals in r4, grazes from 10 in r4, furrow stops at 5 in r3; budgets 1-2, regen 1/min |
| Bleaching | living coral is Thirsty 80: out of water it withers to `coral_bone` (building stone, shell grit) | native |
| Sponge | `spongeback` plants `sodden_sponge` beside coral (max 3 in r6). Dry `sponge` (Bouncy 45) soaks when it touches water; sodden it is Wet 60: waters crops in 4 cells, stops fire, dries in about 28 min of daylight | one block each way |
| Vents | `ventwyrm` makes one `smoker_vent` (Heat 60) per 8 blocks of lair below y 64 and guards it; a vent bakes up to 3 `vent_scale` in r2, one per ~34 min; 2 `vent_nodule` -> 1 bellmetal | about 0.5 bellmetal a day per vent |
| Pearls | `oyster_bed` Growth 20 -> `oyster_ripe` in ~6.4 days, Use gives a pearl and resets it; needs water in 4 cells | native growth |
| Oysters | fed `raftpaw` gifts one (50 %), fishing rod below y 100 (1.5 %), worldgen | cooldowns 1200 / 600, cap 1-2 |
| Fishing | `fishing_rod` 12 % a cast, 3 stored, 1 a minute. `fish_trap` 2 fish per ~25 min, twice as fast with a `lure_lamp` in r4. `fish_bait` calls fish (and widemaws, reedlurks) with signal `chum` | budgets |
| Docks age | `barnacle_crust` takes the top of `wood` blocks within 2 of water, max 4 in r3; first crust comes from scraping a `ferryback` or `trenchback` with a blade | |
| Sky | `cloudhull` wets up to 8 crops under it per pass, sheds `cloudwax`, gives `skypod` to a blade; `skypod` is Loose + Levity 70 (rises) and Explosive 14 when lit | budgets 8/4, 1/1, 2/1 |

## Gear
| Item | Effect | Limit |
|---|---|---|
| `fin_wraps` | Speed 1.4x for 60 s, must be started in water | cd 1200 |
| `bubblewort` (kelp + swim bladder -> 2) | breathing post | |
| `lure_lamp` | Glow 80 under water, Charm 40, keeps `bone_shoal` off (they flee light >= 8) | |
| `angler_lure` | held light | |
| `gust_bladder` | one upward shove + 8 s light fall, consumed | |
| `down_mantle` | 20 s feather fall | cd 1000 |
| `storm_harness` | 60 s of flight | cd 4800 |
| `skein_pipe` | signal `sky_call` r16: flocks and owned fliers come | cd 200 |
| `rain_rattle` | 2 min of rain | cd 12000, budget 50 |
| `wyrm_scale`, `ray_barb` | workable: 64/20/55/58 and 48/62/6/0. Both under Hard 68, so no tier is skipped | |
Mounts: `ferryback` (river raft, Tameable 50), `kelpox` (sea, 60), `cragsail` (glider, 34, fish), `cloudhull` (10 = 50 feeds). Companions: `fisherjay` (brings its catch), `leafglider` (squeaks at Aggressive >= 50), `raftpaw`.

## Food web additions
Prey Edible >= 30, hunters <= 15, as in foodweb.md. New small prey for the existing waders, gulls, owls, kites and spinefin: glassminnow (Breeds 55), skipfin 45, bankhopper 45, surfrunner 40, duskwheel 35, anemone_darter 30. New hunters, all rule-driven with cooldowns 700-1500: reedlurk, raftpaw, rockloller, fisherjay, cragsail, inkwhirl, tanglehand. Deep hunters attack the player natively (Aggressive 78-80): lurelight, widemaw, bone_shoal (Aging 70, no Breeds, gone at dawn in light). Ageless and never breeding: ventwyrm, trenchback, cloudhull. Counters: `c_ventwyrm_slain`, `c_cloudhull_slain`, `c_farwing_slain` (killing a farwing also calls a 5 minute storm).

## Requests
1. **ws-gen / biome and ore owners** (I may not edit those files). Everything has a non-worldgen source, but the sea is only pretty from the first minute with these:
   - `open_sea` plants: `("sea_fan", 12), ("wave_anemone", 8), ("bubblewort", 10), ("oyster_bed", 6)`; `shore` plants: `("glasswort", 14), ("oyster_bed", 3)`.
   - ores: `(block: "furrow_coral", y_min: 70, y_max: 93, y_peak: 86, vein_min: 3, vein_max: 7, per_column_x100: 30, hosts: ["sand", "gravel"], biomes: ["open_sea", "shore"])`, the same at 8 for `lantern_coral`, `ember_coral`, `spire_coral`, `sodden_sponge`; `(block: "smoker_vent", y_min: 24, y_max: 58, y_peak: 40, vein_min: 1, vein_max: 1, per_column_x100: 3, hosts: ["stone", "deepstone"], biomes: ["open_sea"])`.
   - a wreck structure of `drowned_timber` + `barnacle_crust` + a crate, spawned in `open_sea`.
2. **ws-sim**: `Push(who: Me, dir: Toward)` measures from the host's own cell, so it pushes nowhere (base talonkite and tidegull use it); I used a short `Speed Add` for lunges instead. Fish plan creatures stay in water, so `skipfin` leaps only as high as `Push Up 80` carries it.
3. `docs/build/economy_check.py` now lists every swarm item that comes from a creature it does not know as unreachable. It needs the new drop tables or to be limited to `base.ron`.
4. Biomes added by others in `biomes/wild.ron` are not in these habitats; add keys to `habitat.biomes` when they settle.

## Tuning
- Reef density: the two `Near(coral)` numbers (8 on reefwright, 10 on coralbeak). Keep the builder's below the grazer's.
- Catch rates: `chance` on the rod, `delta` on the trap rules (levels per random tick, 15 = full).
- Flight time: `dur` and `cooldown` on `storm_harness`.
- Rarity: `habitat.weight` (cloudhull, ventwyrm, trenchback, stormcoil are 1).

## Known gaps
- Migration is a daily passage (dusk roost, dawn `skein_rise`), not a seasonal one: there are no seasons.
- Fin wraps keep their speed for the rest of the minute on land.
- `bone_shoal` reacts to block light where it swims; a lamp only in the hand may not count.
- Not run in the live game: the game binary was not started for this job, so behaviour is checked against the sim source and the content tests only.
