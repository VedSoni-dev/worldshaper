# Rule engine and natives (ws-sim: rules.rs, rules/, natives.rs, fluids.rs, fire.rs, growth.rs)

One engine runs every `Rule` (blocks, creatures, villagers, the player, items, spells, laws) and every native
property behaviour of blocks. Design: `docs/design/properties.md`, `performance.md` section 10.

## Layout
| File | What |
|---|---|
| `rules.rs` | What the rest of ws-sim calls (`rebuild, step, fire, run, on_column`, `RuleState`) and `impl Sim for World` |
| `rules/engine.rs` | `Sim` trait, state, budgets, counters, sections, event queue, deferred edits, the rule phase |
| `rules/index.rs` | compile: definitions + laws -> per definition, per trigger rule lists and masks |
| `rules/eval.rs` | one rule: trigger payload, chance, cooldown, conditions, `Where`, effects |
| `natives.rs` | random-tick dispatcher, heat, cold, porous, corrosive, loose/floating blocks, charge, explosions |
| `fire.rs` `fluids.rs` `growth.rs` | fire step, fluid flow, growth/spread/decay/wither/saplings/catch-up |
| `rules/testworld.rs`, `rules/tests.rs` | a 250-line world implementing `Sim`, and the tests |
| `rules/world_tests.rs` | the same engine inside the real `World` (generated terrain, shipped content) |

The engine only knows the `Sim` trait. `World` implements it at the bottom of `rules.rs`; that adapter is the
only place that touches lead or creature code.

## What other code must do
- **Every voxel write goes through `World::set_cell`.** The engine drains `w.changes` (at the start of each of
  its phases) and that is how it learns of census, neighbour triggers, flag triggers, and what to wake (fluids,
  loose blocks, fire, charge). Nothing else is needed after an edit.
- **Raise triggers with `rules::fire`.** They run in the next `rules::step` (the same tick if raised before
  it). The engine itself raises: `RandomTick`, `Every`, `NeighborChanged`, `FlagSet/FlagCleared`, `LevelMax`,
  `Signal`, `Counter`, `Placed` and `Broken` for blocks its own effects place or break. From `w.last_events()`
  it takes only `DayPhase`, `WeatherStarted` (-> `Weather`), `ClaimMade` (-> `Spoken`, to listeners within
  12 m), and for the player `Hurt` and `PlayerDied` (-> `Hurt`, `Died` on the player host). It raises
  `Touched{by}` itself for creatures and villagers (every 4 ticks: the cell they stand in, else the one under
  their feet), and `FlagSet/FlagCleared` on entities whose flag it changed. Everything else must be fired by
  whoever knows: `Placed`, `Broken{by}` (**before** the block is removed), `Hit`, `Used`, `Eaten`, `Ate`,
  `Strikes`, `Touched` by the player, `Born`, `Hurt`, `Died`, `Killed`, `Sees` of other beings by creatures,
  `Hears` (`Fire::flag` = distance to the sound's source in metres; a rule's `min_r` is the least distance). `Born` and `Died` run at most once per entity
  however often they are reported. A host that is gone when its trigger runs (broken block, dead creature)
  is still found: `fire` remembers what it was.
- Before raising a frequent trigger, ask `w.rules.wants_block(block, Trigger::X.index())` /
  `wants_ent(kind, def, ix)`: one mask test, saves the queue.
- **Fluids: level 0 is a source**, 1..=15 is flow, deeper = lower (the mesher's convention).
  `Cell::new(water)` is a source. Flow deepens by 15 / reach per cell, reach = 1 + Fluid/14 (water 84: 7 cells).
- Level nibble: fluids = depth, `Growth` blocks = stage, burning blocks = fuel left, charged conductors =
  range left. Slab, stairs, door and ladder keep their facing: they burn out by chance instead of counting
  fuel, never grow and never carry a charge range.
- A fresh `World` at tick 0 is fine; the global bucket starts full on the first charge.
- Creatures: `w.rules.charge_native(at, cost)` for budgeted natives (Breeds 8, Burrow 2), and
  `w.rules.0.spawn_room(w, def, at)` is the census test `Effect::Spawn` uses before it pays.
- `Effect::ModProp` writes `e.props` directly and keeps its own ledger (drift per property, timed changes) in
  the saved state. After recomputing instance props from scratch call `w.rules.apply_mods(id, &mut props)`.
  (`creatures::rebuild` keeps deltas already, so it does not need to.)

## Tick
`rules::step`: sync changes -> expire timed `ModProp` -> scan newly active sections (4 per tick) -> last
tick's triggers in order (<= 4096) -> `Every` cells due -> world-wide sweeps (4 sections per tick) -> random
ticks (16 cells in each ticking section of `tick_columns()`; natives first, then `RandomTick` rules) -> entity
ticks (`RandomTick` 1 tick in 64, `Every`) -> **all voxel edits of the phase at once**, sorted by (section
Morton key, cell, order); when several rule firings want one cell, the first owns it.
Then `fluids::step`, `fire::step`, `natives::step` (loose blocks, charge, explosions), `growth::step`
(matured cells, one section of catch-up). These write directly.

## Budgets (all in operations, never time)
| Bucket | Size | Refill |
|---|---|---|
| per rule | `budget.cap` | `budget.regen` per minute, halved per step of fatigue |
| per section, rules lane | 48 | fully per 1200 ticks |
| per section, natives lane | 240 | fully per 1200 ticks |
| global | 400 | 20 per tick |
- A cost above a bucket's size needs that bucket full and empties it (so `Explode r=8` or `Weather` can run).
- Fatigue +1 each time a rule's bucket runs dry (max 4). A refused charge keeps it from fading; 6000 ticks
  with neither removes a step. Fatigue 4 for 12 000 ticks = runaway: chance / 4 and one history line, once
  per rule ("The valley pushes back against X").
- Natives: fire ignition 2, spread 2, corrosion 2 from the natives lane + global. **Explosions of explosive
  blocks and `Op::Explode` pay the global bucket only (min(r^3, 100))** and go first while they wait: a
  section lane refills too slowly for something that must go off now. `Effect::Explode` pays r^3 like any effect.
- Spread crowding: chance x (cap - n)^2 / cap^2 with n = copies in the target section, cap 16 384 (4096 for
  blocks created in the world, which also stop at 150 000 cells). At a cap it fails before paying.
- Per tick: 8000 rule evaluations. Queued triggers may use 6000 of them (and stop ~64 short so no trigger
  is cut half way); the rest is for `Every`, random-tick rules and entity ticks. When the cap is reached,
  random-tick **rules** are skipped (next tick starts at the section that was cut) but **natives always
  run**: growth, fire and water never stall because rules are busy. 4096 triggers taken per tick (8192
  kept, `NeighborChanged`, `Touched`, `Sees` dropped first), 2048 voxel edits, 40 000 cell reads for `Near`/`Ring`/`RandomNear`/signal
  scans. A `Near` that runs out of reads does not know: its rule does not fire this time (so a felled tree
  sheds its leaves over a few seconds, not in one tick).
- `w.rules.stats()` has the counters of the last tick and running totals (`denied_*`, `dropped_events`...).

## Semantics worth knowing when writing content
- `Who::Other` = trigger counterpart, `Who::Target` = what was aimed at (or the host creature's target),
  `Who::Owner` = owner / holder / caster. A dead `Other` is still described by its species.
- Cooldowns: entity hosts per entity; cell hosts per visitor when `Other` is an entity, else per section.
- `Near` counts the host out, stops as soon as the comparison is decided (at most 16), scans shell by shell
  from the host outwards, and for a selector with `id` asks the palettes first. Cheap when the answer is
  near, 1331 reads when nothing is within r = 5: prefer `>= 1` tests and small radii on common blocks.
  Kinds decide the domain: a block key or `kinds: 1` scans cells, living kinds query entities.
- `Spread { into }`: a solid block replaces neighbour cells matching `into`; a non-solid one takes air cells
  whose cell below matches `into`. Native `Spread` uses 4 sides x (down, level, up).
- World-wide triggers on **block** hosts (`DayPhase`, `Weather`, `Counter`) sweep 4 sections per tick and
  fire on at most 64 hosts per section: use chance and budgets as if "some of them" hear it.
- `Signal` reaches entities within r and at most 64 listening cells; never the emitter. Chain depth 4, one
  tick per level. Rules on a signal cycle are dropped at compile time (`RuleIndex::rejected`).
- Wet = `Flag::Wet` or any `Wet` property. Burning cells beside wet or `Cold >= 30` go out; rain puts out
  what sees the sky. `Heat` dries a wet cell before it can light it. A burning creature burns out by itself
  (about 3 s with no `Fuel`, 48 s at 100); damage while it burns is the creature code's.
- Charge: a `Charged`-property block feeds conductive neighbours every 10 ticks; range = Conductive / 5
  cells; a charge with nothing stronger beside it fades after 6 ticks (a one-off charge is a pulse).
- Laws: compiled from `LawState::engine_laws()` (already scaled). A law `strength` of 0 counts as 100.
  A recompile costs one palette read per active section in the next tick; cells are rescanned only when the
  set of blocks with `Every` rules or the `Charged` property changed.
  Region/Sphere laws: rules run only on hosts inside; their PropMods are applied through
  `World::scoped_mods` wherever natives and conditions read block props.

## Tuning
Constants at the top of `rules/engine.rs` (`PROBES_PER_TICK`, `SWEEP_SECTIONS_PER_TICK`,
`HOSTS_PER_DELIVERY`, `FIRE_*`, `WATER_ACTIVE_CAP`), `ws_types::limits`, fire cadence in
`Engine::fire_delay` (10..30 ticks / FireSpeed dial), water cadence in `Engine::water_delay`
(12 - Fluid/10, at least 5; doubles while more than 16 384 cells are active), charge in `natives.rs`.
Growth speed is only ever tuned through properties: a cell gets a random tick about once per 2048 ticks.

## Tests
`scripts/cargo-lock.sh test --release -p ws-sim --lib rules::` runs the ten tests of properties.md section 10
(`t01`..`t10`), one test per native, the round-two tests, and four in the real world (`real_world_*`: full
load timing; fire, water and a sapling on generated terrain; sand as bodies; save equals never saved).
`--test machines` is the machines agent's suite on the real engine. Numbers print with `-- --nocapture`.

## Measured (release, M-series Mac mini, other builds running)
| | |
|---|---|
| Test world, 648 ticking sections, 600 creatures, 256 laws / 2048 rules, 80 triggers per tick | rule phase p50 0.73 ms, p99 1.12 ms, max 1.43 ms; 8000 evaluations (the cap), 331 rules fired per tick |
| Real `World` (Classic terrain, shipped content, 300 of 648 sections ticking), same laws and creatures | rule phase p50 0.42 ms, p99 0.73 ms, max 1.15 ms; 8000 evaluations, 1227 rules fired per tick |
| 32^3 of Flammable 100 / Fuel 100, one cell lit | at most 239 ignitions per section per 1200 ticks, slowest whole tick 0.09 ms |
| Spread 100 on fertile ground, 200 000 ticks | stock block 13 222 of 16 384 in its fullest section; created block 3272 of 4096 per section, exactly 150 000 in all |
| Shipped content (626 blocks, 160 species, 80 law templates as laws) | 1652 rules compile, none rejected, busiest tick 424 evaluations |
| Fuzz, 100 000 mutated definitions | 8406 accepted, 775 looping signal rules dropped at compile, no panic |
| Saved rule state | under 4 KB in the tests |

## Round two: what changed
- **Charge re-hops.** A charged cell that is fed (a source or a stronger charged neighbour) hops again whenever
  an uncharged conductor stands beside it, so a wire joined to a live wire goes live and a cut wire can be
  closed again. A one-off charge is still a pulse: nothing unfed ever re-hops.
- **Cooldowns of cell rules are per cell** (per visitor when a creature or thing is the `Other`), no longer
  per section. Up to 65 536 run at once.
- **`Touched` on cells** is raised for creatures, villagers and dropped things (also dropped blocks), so
  plates, vents and trays work for everything that stands or lies on them. `Push` moves all of them.
- **`Push(Me, ...)`**: when the host pushes itself, `Toward` and `Away` mean toward and away from `Other`
  (else from its target).
- **A `Broken` rule runs after the break** with the broken block still standing in for `Me`, its forms and
  its properties: `SetBlock(Here, Form(Withered))`, `SetBlock(Here, Me)` and `SetBlock(Here, Id(..))` land in
  the empty cell.
- **`Ate(what: ..)`** also tests the item a feeder handed over (`Fire::item`, or this tick's `Fed` fact).
- **`Sees`** beyond what creatures.rs reports (other beings): a host whose rule names blocks looks at 24
  cells around it twice a second and sees the first match as `Other` (a cell: `Break(at: Other)`,
  `Goal(toward: Other)` work); villagers and the player see up to four beings or things within 10 m; a
  **block** with a `Sees` rule sees beings within 5 m (8 sampled cells per being per half second, 32 for the
  player: a lone watching block notices the player within a few seconds, a bed of them at once).
  `ws_types::validate::rule` still refuses `Sees` on block hosts: see the contract requests.
- **Villagers and the player as hosts.** A law's host selector is matched against them with key and tag
  `villager` / `player` and their real properties (`villager_body::base_props()`, the player's current ones),
  whatever its `kinds` (4, 8, 14 or none). `DayPhase`, `Weather`, `Counter`, `Signal`, `Every`, `RandomTick`
  reach them like any creature.
- **Air** matches a selector that names it: `Adjacent(what: (id: "air"), dirs: 8)` = nothing underneath.
- **Signals are facts** (`EventKind::SignalFired`), and `SignalFired` from outside the rules is heard as a
  `Signal` trigger within 16 m. `signal_loops(rules)` is the pub cycle check (`ws_sim::rules::signal_loops`,
  it only needs `ws_types::Rule`, so it can be lifted into ws-types as it is).
- **Water looks for the nearest drop** within four cells before it spreads (a breadth-first walk over at
  most 81 floor cells) and goes only that way: along a dug channel, down a stair, over an edge. With no drop
  in sight it spreads every way. Pools close over a hole (two sources beside a resting cell make a third).
  The search is skipped while more than 16 384 cells are waiting.
- **Loose blocks fall as bodies** (`EntKind::FallingBlock`) when they start to fall within 48 m of the
  player, at most 96 at once; gravity, then a block again in the first open cell where they stop, with the
  same landing rules (damage Mass / 5, brittle things shatter). Everything else still falls cell by cell.
- **Laws that hold in one place** (Region / Sphere PropMods) are honoured by every native and every
  condition: properties are read through `Engine::props(ix, w, at, block)`, which asks `World::scoped_mods`
  only for positions inside one of the (at most 32) local scopes. Masks follow (`Engine::mask`), so stone
  made loose in a sphere falls there and wire made dead carries nothing there.
- **Everything under way is saved**: queued triggers, sweeps, the six wheels with their tags, `Every`
  cells, pending explosions, matured cells, scan and catch-up queues, each section's budget lanes and tick
  flags, cooldowns. `real_world_load_equals_never_having_saved` saves four times with logs burning, water
  running and sand in flight and compares every saved blob and every voxel with a twin that was never saved.
  (That test found a real leak: burning cells that became air were never taken off the burning count.)
- **Random-tick natives never starve**, triggers get 6000 of the 8000 evaluations.

## Law audit
`scripts/cargo-lock.sh test --release -p ws-sim --lib law_audit -- --ignored --nocapture` enacts every law
template of `content/laws` (bound to the thing under which most of its rules find a host) and every
Director law body alone in a fresh real World, puts its hosts in front of it (patches of every host block,
pairs of every host species, the player, held items), raises its triggers every 7 ticks, lets the hour and
the weather go round, and counts per rule: triggers that matched, firings, effects that did something.
`LAW=<part of a key>` audits only matching laws. Results of the last run: see the end of this file.

## Known gaps
- A source displaced by a sinking block stays a source.
- Per-region fire cap (4096) is checked against the count at the start of the fire step.
- `Hears` and beings seen by creatures come from creatures.rs; villagers and the player do not hear.
- Worn and held items have no `Every`, `Touched` or flags (they are not entities); dropped ones do.
- A falling body that leaves the loaded world waits at the edge; one in a column that is dropped is lost.
