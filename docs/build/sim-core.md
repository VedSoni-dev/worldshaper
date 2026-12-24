# ws-sim core (lead): world, tick, player, streaming, save

Shared internals for the other ws-sim agents are in `sim-internals.md`. This file is how the lead's part works and how to tune it.

## API notes for ws-app
- `World::new(settings, &profile)` / `World::load(parts)`, then every tick: `if world.ready() { world.advance(&cmds) }`, `snapshot`, `voxel_events`, `render_events`.
  **`world.tick(&cmds)` does not compile when `ws_types::WorldRead` is in scope** (the trait has `tick() -> u64`); use `world.advance(&cmds)` or `World::tick(&mut world, &cmds)`.
- Not ready: `world.wanted(&mut v)` lists columns nearest first (everything needed before the next tick, then the prefetch ring R_PREFETCH and one row ahead of the velocity). Generate with `Generator::new(world.settings(), world.registry().clone())`, apply the store's saved sections, `provide`. A tick without `ready()` does nothing and does not consume its commands.
- Headless: `world.pump_sync()` generates what is wanted with the world's own generator; `world.restore_sections(sections)` before the first `provide` puts back the edited sections of a save.
- `take_dirty()` hands out edited sections once. Sections of columns that unloaded meanwhile are included (the sim parks them until a minute after they were handed out, and applies them itself if the column comes back first).
- `voxel_events` sends at most 64 sections per call (512 while a whole area arrives), hand edits and nearest first. A column that becomes active also marks its 8 neighbours for remeshing.
- `RenderEvent::Ai(request)` is how AI requests leave the sim (only when `settings.ai_enabled`); answers come back as `Command::Ai`. `RenderEvent::Registry` follows every registry rebuild, `People` every change of the villager look table.
- `state_hash()` walks all loaded cells (tens of ms): tests and benches only. `state_hash_parts()` names the part that differs.

## Tick (lib.rs `step`)
Order as in SPEC; `sim-internals.md` has the exact list. Events of a tick are seen by the rule engine next tick (`last_events`) and by mind, magic, law, Director in the same tick; events raised by ops reach the thinkers the next tick, never twice.
`Command::SkipTicks(n)` runs up to 100 extra input-less steps per `tick` call until `n` are done.

## Columns (stream.rs)
- A column is visible to the sim from the tick the player comes within `R_BLOCK` (6) and until it is farther than `R_UNLOAD` (9). Provided columns outside `R_BLOCK` wait in `cols.staged`, invisible. So what is loaded depends only on where the player has been, never on worker timing.
- Storage: 32x32 wrap-around window of boxed columns, no hashing per voxel. `cols.order` is the sorted active list.
- First tick of a new or loaded world settles light completely (about 10 to 16 ms once); afterwards light is budgeted.

## Player feel (player.rs constants)
| What | Value |
|---|---|
| walk / sprint / crouch / swim / fly / fly fast | 4.3 / 6.0 / 1.5 / 2.5 / 10 / 25 m/s |
| ground acceleration | 55 % of the missing speed per tick (full speed in 4 ticks, stop in 4); air control 9 %; Slick cuts both by up to 90 % |
| gravity / jump | 28 m/s^2 x gravity option x Gravity dial; jump 8.4 m/s (clears 1.25 m), 3 ticks of coyote time, 3 ticks of jump buffer, hold to keep hopping |
| step / vault | walks up 0.6 m (slabs) and stairs; sprinting vaults a full block for 2 stamina |
| crouch | never walks off an edge, 1.5 m tall |
| swim | body 45 % under: sinks 0.7 m/s, jump rises 3.4 m/s, crouch dives; holding jump in the shallows lifts you onto the bank |
| climb | any cell with Climbable: up at 3 x v / 100 m/s with forward or jump, crouch holds, else slides at 2 m/s |
| reach | blocks 4.5 m (6 Creative), creatures 3 m or the held item's reach |
Dig time and drops follow progression.md 2 through `ws_create::tool_stats`; fall damage `(metres - 3.5) x 8` from the highest point since leaving the ground; vitals as progression.md 9 in milli-units (`FULL` = 100 000).
Hunger x HungerRate dial x difficulty (50 / 100 / 125 / 150 %); creature damage x 50 / 100 / 150 / 200 %; starvation kills only on Hard and Brutal.

## Time (time.rs)
`TimeState::clock` counts ticks since sunrise; day half and night half are `ticks_per_day / 2` x DayLength / NightLength dials. Phase events at 0 (Dawn), 5 % (Day), 25 % (Noon), 50 % (Dusk), 55 % (Night), 58 % (Moonrise), 75 % (Midnight). Sky light 15 by day, 4 by night, linear over 10 % of the cycle, minus up to 3 in bad weather.
Weather picks a new kind when the old one runs out (weights per `WeatherMode`, x RainRate / StormRate dials; snow instead of rain when warmth < 30). The first morning of a world never rains. Seasons change every `season_days`; warmth = 55 / 75 / 45 / 20 x Warmth dial. Storms strike within 72 m about every 13 s (35 % ignite when fire spreads).
Sleeping (bed, at dusk or night, nothing hunting you) runs the clock 60x until dawn; station jobs speed up with it.

## Creations
Fuse / Describe start a `FormingJob`: 51 ticks (17 when the result already exists). With AI on, the draft goes out as `AiRequest::Enrich` and the job waits up to 155 ticks for `AiReply::Enriched` (same kind and key only) or `Failed`. Walking 4 m away or being hurt before the last 27 ticks cancels and refunds. A finished block gives 4, an item 1, a creature spawns, a spell is learned, a building goes to the Creations list.
Runtime definitions live in `World::creations` (with their block ids) and are saved. Shipped content can never be replaced. Retiring zeroes Spread, Growth, Breeds, habitat weight and removes spawn/spread rules; what exists stays.

## Save
Blobs in `SimParts::state`: `sim` (player, inventory, time, chests, jobs, events in flight, active columns), `entities`, `rules`, `creatures`, `mind`, `law`, `magic`, `director`. Everything is clamped on load; a broken blob falls back to a fresh state for that part only (test `hostile_save_data_never_panics`).

## Gear
`Player::eff` = personal props + passive props of worn and held items (list in `player.rs::GEAR`); it drives walk speed (`Speed / 54`), jump height (`Jump / 31`), swim speed and breathing (`Swimming / 40`, 60 = no drowning), floating (`Buoyant`, 50 holds you up), fall damage and knockback (`Mass`), gravity (`Levity`), sliding (`Slick`), hand digging (`Burrow` as bite), flight in Survival (`Flying`), shocking attackers (`Charged / 10`). Guard = sum of `tool_stats(piece).guard` of the four worn pieces + half a held shield + personal Armor.
Worn and selected items run their `Every` rules; dropped items react to being stepped on and to fire; bows shoot any Ammo item (see `sim-internals.md`).

## Measured (Apple M6, release; the machine was shared with other builds, so single runs spike at random)
- `examples/headless.rs 10` (Classic valley, scripted player, 12 000 ticks): tick median 0.06 ms, p95 0.14 ms, p99 0.24 ms, worst 4.3 ms (the first tick). 518 columns generated in 1.3 s outside the tick.
- `examples/longrun.rs 5` (5 hours of play, 360 000 ticks, two worlds in lockstep): the two worlds stayed identical to the last tick (same state hash); memory flat between 140 and 215 MB for both worlds together with no trend that survives a rerun; p99 0.3 to 0.5 ms; median 0.08 to 0.1 ms; 36 km walked, 32 deaths and respawns, about 20 000 columns streamed, 41 000 edited sections handed to the save. Saved state after 5 h: about 230 KB (law 81 KB, rules 44 KB, mind 29 KB, entities 24 KB, creatures 21 KB).
- Ticks that are slow in each of three separate 5-hour runs (the only ones that are the sim's own doing): 7, the worst 4.8 ms (tick 1, mind 2.3 ms of it), the rest 3.1 to 3.7 ms. Every tick over 8 ms seen in single runs (up to 62 ms) was absent from the other runs.
- `scripts/cargo-lock.sh test --release -p ws-sim --test sim`: 19 tests, about 30 s.

## Known gaps
- Collision boxes are axis-aligned copies of the drawn boxes; a leaning torch and crystal spikes are one box each. Body-against-body collision does not exist.
- Scoped law PropMods never reach block physics (see `sim-internals.md`).
- If a save is taken within a tick or two of a column border crossing, the loaded world has its light already settled while the original was still stitching; a rule reading light at that border could differ for those ticks.
- Sleeping speeds up the clock and stations, not random ticks (the rule engine can read `time.lapse`).
- A mount is steered by Seek goals 8 m ahead of the look direction; there is no saddle item check.
- Trading gives one of the wanted thing per command at the villager's price (`MindState::price`) x TradePrice dial.
- `PlayerView` has no light value, so a glowing hat cannot light the scene from the snapshot alone; the renderer can read `Glow` of the held and worn stacks from `HudView::slots`.
- Law rules of kind `Every` attached to items by a law (not by the item's own definition) do not run for worn items.
