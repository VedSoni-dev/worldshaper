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

## Measured (Apple M6, release, `examples/headless.rs 10`, Classic valley, scripted player, 12 000 ticks)
- tick median 0.05 ms, p95 0.15 to 0.21 ms, p99 0.23 to 0.36 ms (whole crate: rule engine, creatures, minds as they are today). Two runs give the same state hash.
- worst tick 13 to 15 ms: the first one, which activates 169 columns and settles their light. Flying at 25 m/s in Creative, the tick after a column border costs 0.6 to 1.6 ms.
- 518 columns generated in 1.0 s outside the tick (1.9 ms each, single thread).
- `scripts/cargo-lock.sh test --release -p ws-sim --test sim`: 15 tests, about 20 s.

## Round two
- **Shapes** (`physics.rs`): boxes in sixteenths copied from ws-voxel `mesh_shapes.rs`; `w.ids.shape` holds per block id whether it collides, is a plain cube, a fluid, an opaque wall. Plain cubes take the fast path. Fences are 1.5 m to a body and 1 m to the crosshair. The crosshair picks shaped blocks by their drawn boxes; a ray that passes beside a torch goes on to what is behind it.
- **First tick and jumps** (`stream.rs`): while `booting` (new world, loaded save, the tick after a respawn or teleport) `provide` puts a column straight into the world and joins its light (one budget slice per column), outside any tick. The next tick only runs the `on_column` hooks in sorted order. Measured: first tick 3.6 ms (was 13 to 15), worst tick with four deaths and respawns in an hour 5.2 ms.
- **Keeping every tick small** (found with the soak run): column arrival hooks are announced 48 columns per tick after a boot or jump (all at once for a loaded save, which must continue exactly); light of newly active columns is joined 3 columns per tick (`light::JOIN_PER_TICK`; joining one column's borders costs about 0.3 ms whatever its operation count); the in-tick light budget is `light::TICK_BUDGET` = 20 000 operations (the 60 000 of `limits` cost 4 to 5 ms when used up); edited sections parked for a column are put into it, and the column relit, at `provide` time instead of at activation; unloading no longer compacts sections.
- **Phase timing**: `world.set_profile(true)`, then `world.phase_times()` gives microseconds per phase of the last tick (telemetry only; off by default, then the sim reads no clock).
- **Settlements of the wild** (`ops::settle_step`, every 200 ticks): each living settlement from `Generator::settlements_near` within 320 m is peopled once, when its square is loaded (`World::settled`), with `MindState::invent(hash2(seed, id), i, bed)`, job and workplace from the settlement, bodies at the doors. Beyond 480 m its people are taken out of the world whole (`Settled::stored`, ids kept, so ws-mind's records stay valid) and put back within 400 m. The dead are not replaced.
- **Trade** uses `MindState::offer_worth` for what the player gives and `asking` for what they want. Taking from a crate of a generated building with a villager within 24 m emits `Stole`.
- **Morning**: a new world starts 4.5 % into the day (54 s after sunrise at the default day), with full sky light.
- **Gifts**: see `sim-internals.md`. Creative: forming takes 2 ticks and never waits for AI, every registry spell is in the HUD book, flight, `SetTime`, `SetWeather` and `WriteLaw` are always allowed. Survival: each gated command asks `gifts::level` and refuses with a toast (at most one per 5 s) and the HUD hint.
- **`WriteLaw { words }`**: `ws_create::truth_to_law`, cause kind Words, actor "you", line "Your word: ...", then the ordinary `Op::ProposeLaw` path (ws-law may queue it for a slot).
- **Lessons and hiring**: `Command::Trade` with a spell as the thing wanted (see docs/INTEGRATION.md).
- **Signs**: `World::set_sign(at, text)` stores up to 120 cleaned characters per Sign-role block (saved, removed with the block, shown as the target note). No command reaches it yet. Proposed smallest ws-types addition: `Command::Write { at: BlockPos, text: String }`, and `RenderEvent::Sign { at: BlockPos, text: String }` (empty = wiped) if the renderer is to draw the words.
- **Pack animals**: 16 slots per tame `pack`-tagged animal, addressed by the UI as a crate at `inventory::pack_addr(id)` (y = -4096), so `CrateMove` and `HudView::crate_open` work unchanged.
- **Long run**: `scripts/cargo-lock.sh run --release -p ws-sim --example longrun -- 5` (hours; `--log-minutes N`, `--no-save`, `--single`). Two identical worlds run in lockstep: the faster tick of the pair is the one reported (this machine is shared, single measurements spike at random), each slow tick names its heaviest phase, and the pair is compared every tick for determinism. `script::wander` keeps a heading for minutes, goes round or digs through what stops it, towers out of pits, eats, digs, builds, talks, casts, describes, fuses, dies and respawns.

## Known gaps
- Collision boxes are axis-aligned copies of the drawn boxes; a leaning torch and crystal spikes are one box each. Body-against-body collision does not exist.
- Scoped law PropMods never reach block physics (see `sim-internals.md`).
- If a save is taken within a tick or two of a column border crossing, the loaded world has its light already settled while the original was still stitching; a rule reading light at that border could differ for those ticks.
- Sleeping speeds up the clock and stations, not random ticks (the rule engine can read `time.lapse`).
- A mount is steered by Seek goals 8 m ahead of the look direction; there is no saddle item check.
- Trading gives one of the wanted thing per command at the villager's price (`MindState::price`) x TradePrice dial.
- `PlayerView` has no light value, so a glowing hat cannot light the scene from the snapshot alone; the renderer can read `Glow` of the held and worn stacks from `HudView::slots`.
- Law rules of kind `Every` attached to items by a law (not by the item's own definition) do not run for worn items.
