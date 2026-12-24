# ws-sim internals (shared by the three ws-sim agents)

Lead owns `lib.rs world.rs player.rs inventory.rs physics.rs ops.rs commands.rs snapshot.rs time.rs save.rs light.rs stream.rs script.rs`.
Rule engine agent owns `rules.rs natives.rs fluids.rs fire.rs growth.rs`. Creatures agent owns `entity.rs creatures.rs path.rs spawn.rs combat.rs villager_body.rs`.
The lead created one-screen skeletons of your files so the crate compiles. They are yours: replace the bodies, add anything, add `mod` lines to `lib.rs` for new files. **Keep the signatures marked "called by the lead"** (ask in your report if one must change). Everything in `World` is `pub`: read anything, but only write state you own or through the methods below.

## Tick order (`World::tick` in lib.rs)
```
tick += 1; stream (activate/unload columns)  lead; calls on_column hooks
events rotate
commands                                     lead (player.rs, inventory.rs)
player physics, survival, dig progress       lead
ents.rebuild_grid(player.pos)                lead
creatures::step(w)                           creatures agent: every Creature, Villager, Projectile
items (dropped stacks: fall, magnet, pickup) lead
rules::step(w)                               rule agent: last tick's events, timers, active cells, random ticks
fluids::step(w); fire::step(w); natives::step(w) /*falling*/; growth::step(w)
light::step(w)                               lead (ws_voxel::LightEngine), <= LIGHT_NODES_PER_TICK
crafting, forming, stamps, chests            lead
mind.step, magic.step, law.step, director.step   (read w as &dyn WorldRead + w.events, push Ops)
apply Ops in order                           lead (ops.rs)
laws changed? -> registry rebuild -> rules::rebuild(w), creatures::rebuild(w)
spawn::step(w)                               creatures agent
ents.sweep()                                 lead: dead entities leave, slots compact
time/weather/season, bases, landmarks, HUD   lead
```

## Cells
| Call | Meaning |
|---|---|
| `w.get_cell(p) -> Cell` | AIR when not loaded / out of height. Window lookup, no hashing. |
| `w.block(p)`, `w.bprops(p) -> &Props`, `w.def_at(p)`, `w.solid(p)`, `w.replaceable(p)` | effective props come from `w.reg` |
| `w.set_cell(p, cell) -> Option<Cell>` | **the only way to write a voxel.** Returns the old cell if something changed. Copy-on-write, marks save + remesh, keeps the height map, queues light, appends `CellChange { pos, old, new }` to `w.changes`. |
| `w.set_cell_urgent` | same, for the player's hand (remeshed first) |
| `w.set_block(p, id)` | `set_cell(p, Cell::new(id))` |
| `w.light_raw(p)` / `w.light_at(p)` | raw byte (sky << 4 or block) / 0..=15 combined for the time of day. This is what `Cond::Light` must use. |
| `w.height_at(x, z)`, `w.stand_y(x, z)`, `w.sees_sky(p)`, `w.biome_at(x, z)`, `w.is_loaded(p)` | |
| `w.cols.order` | sorted list of active `ColumnPos`: iterate this, never the slots |
| `w.column(c) -> Option<&Loaded>` | `.col.sections[y]` (`Arc<Section>`, use `.palette()`/`.count()`), `.col.height`, `.col.biomes`, `.since` |

- `w.changes: Vec<CellChange>` is **drained by the rule engine** at the start of `rules::step` (neighbour triggers, waking fluids/fire, census). It then holds edits made later in the tick (ops, player) until the next `rules::step`. Nobody else clears it.
- `w.edits_this_tick` counts `set_cell` calls; rule edits should stop at `limits::EDITS_PER_TICK`. Player edits are never refused.
- Columns are active only within `R_BLOCK` (+ hysteresis to `R_UNLOAD`) of the player; block ticks only within `R_TICK`: use `w.tick_columns()` (sorted) for random ticks / fluids / fire.
- `on_column(w, c, true)` is also called for every column of a loaded save while `w.restoring` is true: rebuild derived data for it, but nothing was away, so no catch-up and no repopulating.

## Entities
`w.ents.list: Vec<Entity>` in id order. Slots are stable during a tick. Fields: see `world.rs::Entity` (pos = feet centre, `prev` for interpolation, `props` = instance props, `flags` = `Flag` bits, `goal/target/goal_at/goal_ticks/speed_pct`, `cool`, `stack`, `brain: entity::Brain`).
| Call | Meaning |
|---|---|
| `w.ents.spawn(Entity::new(kind, pos)) -> Option<EntityId>` | None at `limits::ENTITIES`. Appended; not in the grid until next tick. |
| `w.ents.remove(id)` | marks `alive = false`; gone after `sweep`. Never `list.remove`. |
| `w.ents.get(id)`, `get_mut(id)`, `slot(id)` | FxHashMap lookup (never iterated) |
| `w.ents.for_near(pos, r, \|slot, e\| ..)` | 16 m counting-sort grid, fixed order, rebuilt once per tick before `creatures::step` |
| `w.ents.census[def]` | live creatures per species index |
| `w.near_infos(pos, r, max, &mut out)`, `w.player_info()`, `w.pos_of(id)` | includes the player (`EntityId::PLAYER`), who is **not** in `ents` but in `w.player` |
| `w.drop_item(at, stack, vel)` | dropped stack entity; the lead moves and collects `EntKind::Item` |
| `w.hurt(who, amount, kind, by) -> u16` | routes to the player or to `combat::hurt`. Use it for all damage. |
| `w.heal(who, amount)`, `w.give(who, thing, count)` | player or entity |
At the start of `creatures::step`, set `e.prev = e.pos; e.yaw_prev = e.yaw` for everything you move (the snapshot interpolates prev -> pos). The lead does it for items and falling blocks.

## Physics helpers (physics.rs)
- `Body { pos, vel, half_w, height, on_ground, in_fluid, hit_wall, hit_ceiling, fluid_depth, climbing, ground: BlockId, fall: f32 }`
- `physics::move_body(w, &mut body, step_up)`: swept AABB vs solid cells with auto step-up (`step_up` = 0.0 none, 0.6 creatures, 1.05 vault). Updates all flags.
- `physics::raycast(w, from, dir, max, stop_fluid) -> Option<Hit { pos, face, t }>`, `physics::ray_entity(w, from, dir, max, skip) -> Option<(EntityId, f32)>`, `physics::box_free(w, pos, half_w, height)`, `physics::gravity(w) -> f32` (m/s^2 after settings and the Gravity dial).

## Facts and effects
- `w.emit(pos, actor, EventKind)` records a fact (cap `EVENTS_PER_TICK`). `w.last_events()` = everything emitted during the previous tick, each exactly once: the rule engine's input. Mind, magic, law and Director read this tick's `w.events`.
- `w.fx(at, fx, color, n)`, `w.sound(at, sound, gain, pitch)`, `w.toast(..)`, or push any `RenderEvent` on `w.render`.
- `w.ops.push(Op::..)` from inside the tick is allowed: ops are applied in order after the thinking crates.
- `w.rng(entity, salt) -> Rng` = `Rng::new(seed, tick, entity, salt)`. No other randomness, no clock, no HashMap iteration.
- `w.dial(Dial) -> u32` (100 = unchanged), `w.time` (`day_tick`, `phase`, `sky_light`, `weather`, `season`, `wetness`, `warmth`), `w.settings`, `w.reg`.

## Hooks the lead calls
`rules::{rebuild, step, fire, run, on_column}`, `natives::{step, ignite, explode}`, `fluids::step`, `fire::step`, `growth::step`,
`creatures::{step, rebuild, set_goal, use_on, mount}`, `spawn::{step, spawn_creature, on_column}`, `combat::{hurt, kill}`, `villager_body::spawn_villager`.
The lead raises these triggers through `rules::fire(w, Fire::new(&Trigger::X, host, at).by(other).aim(target, at))`:
`Placed`, `Broken{by}`, `Hit{by}` (dig hit on a block), `Used` (block, held item, spell), `Eaten`, `Strikes` (player's weapon hits an entity; `combat` should raise `Hit`/`Hurt`/`Died` itself), `Touched{by PLAYER}` (cells the player stands in or on, every 4 ticks). Spell casts call `rules::run(w, &plan.rules, fire, power)`.

## State and saving
`w.rules: RuleState` and `w.creatures: CreatureState` are yours; the lead serialises them with postcard into save blobs `"rules"` and `"creatures"`, entities (with `Brain`) into `"entities"`, and hashes the same bytes for `state_hash`. So: `Vec`/`BTreeMap` only, no `HashMap`, no NaN. After a load the lead calls `rules::rebuild` and `creatures::rebuild`; rebuild anything derived there.
Light is derived state (recomputed and settled on load) and is not hashed. `Entity::anim` is not saved either: set it every time you step an entity.
A save keeps the list of active columns; after a load they are all put back before the first tick, so the loaded world continues exactly like the one that was saved (test `save_and_load_continue_identically`). Fields you mark `#[serde(skip)]` must be pure caches.

## Determinism rules the lead relies on
Same commands -> same `state_hash`. Budgets count operations. Unloaded cells read as AIR: check `w.is_loaded(p)` before acting on "air" near the edge.

## Laws that hold only in a place (update, read this)
`Law::scope` is `World`, `Region(RegionId)` or `Sphere { center, r }` (magic bends, Director regions). Split of work:
- **Registry** (`w.reg.eff_*`, what `w.bprops(p)` returns): World-scope laws only. The lead rebuilds it when the law set changes and then calls `rules::rebuild` and `creatures::rebuild`.
- **Rule engine**: a `LawRule` of a scoped law fires only for hosts inside the scope: test `law.scope.contains(host_pos)` when the rule is about to run (cells: the cell; entities: `e.block_pos()`). Laws are in `w.laws_view` (all statuses; use Active and Locked).
- **PropMods of scoped laws** are not in the registry (blocks have no per-cell props). Use `w.scoped_mods(at, kind, key, tags, &mut props)`: it applies every scoped law covering `at` to a copy of the effective props. `w.has_scoped` is false when no such law exists (then skip the call); `w.in_scoped_law(at)` is the cheap pre-check.
  - Creatures agent: instance props of an entity = effective species props, then `scoped_mods` at its position (refresh every 40 ticks and in `creatures::rebuild`).
  - Rule agent: `Cond::Prop` / `Cond::Is` on a block and block natives may call it when `w.has_scoped`; the known gap is that physics and the mesher never see scoped block props.
- Strength < 100 scales `Add`/`Sub` mods (`v * strength / 100`), in the registry and in `scoped_mods` alike.

## Other things added since the first version
- **Light** is `ws_voxel::LightEngine` driven by the lead (`light.rs`); `set_cell` reports every write to it. Nothing for you to do. `w.light_at(p)` = `effective_light(raw, 15 - w.time.sky_light)`; for Sunfed use sky exposure: `w.light_raw(p) >> 4`.
- **Orientation** lives in the cell level (docs/build/meshing.md): slab bit 0 = upper half, stairs/ladder bits 0-1 = side, door bits 0-1 side + bit 2 open. The player's placement sets it; a door collides only while bit 2 is clear. Do not use `level` as a growth stage on those shapes.
- **Fluid level**: 0 = source, higher = further from it (mesher contract).
- `w.time.lapse`: world ticks per sim tick (60 while the player sleeps). Growth and other slow natives should multiply their chance by it.
- `w.ticks_at(p)` / `w.tick_columns()`: inside the `R_TICK` ring.
- `w.settings.rules.{water_flows, plants_grow}` already gate the calls to `fluids::step` and `growth::step`; `fire_spreads`, `creatures_grief`, `creations_spread`, `villagers_can_die` are yours to honour.
- `ws_sim::script::scripted(&world, &mut cmds)`: the deterministic bot used by the tests and `examples/headless.rs`.
- `w.state_hash_parts()` names the blob that differs when a determinism test fails.

## Gear and the player's properties (update)
- `w.player.props` = what a person is (`player::base_props()`: Speed 54, Jump 31, Swimming 40, Alive 100...) plus what rules changed. The rule engine writes it (`set_ent_prop`) and keeps the ledger. `ModProp Speed Add 10` therefore means 10 on top of 54.
- **`w.player.eff` = `props` + the passive properties of the four worn pieces and the selected item** (Swimming, Buoyant, Mass, Charged, Glow, Charm, Stealth, Speed, Jump, Levity, Slick, Burrow, Flying, Dread). Refreshed at the start of every player step. Anyone who asks what the player *is* should read `eff`: `w.player_info()`, `WorldRead::entity(PLAYER)` and `near` already do. Creatures agent: `entity::player_view` still copies `p.props`; switch it to `p.eff` so stealth cloaks, wreaths and dread masks reach perception.
- The lead runs the `Every` rules of worn and selected items with `rules::run` (host `Host::Item { holder: PLAYER, item }`, `other` = the player), at the rule's own period.
- Dropped item entities: the lead fires `Touched` (host = the item entity, `other` = who stands on it; checked every 4 ticks once the item has lain 2 s, only for items where `w.rules.wants_ent(Kinds::ITEM, def, Touched)`), sets `Flag::Burning` on a flammable or explosive item lying in or on a burning or Heat >= 60 cell and fires `FlagSet(Burning)`. A burning item is gone after 3 s unless a rule consumed it. Items with a `Touched` rule are only picked up while the player crouches.
- Bows (`ItemRole::Bow`) loose the first `ItemRole::Ammo` stack of the pack through `combat::shoot(w, PLAYER, from, vel, ammo x1, bow damage + ammo damage)`. **Creatures agent: on a projectile hit, also fire `Strikes` on `Host::Item { holder: e.owner, item: e.stack.thing.key }` with `other` = who was hit**, so fire arrows, darts and salt shot run their own rules. Today `combat` fires `Strikes` on the shooter only.

## Round two (lead): what changed for you
- **Collision and aiming follow the drawn shapes** (`physics::shape_boxes`, table `w.ids.shape` with `physics::L_*` bits): slabs, stairs, fences (1.5 m to a body), panes, doors (closed and open leaf), carpets, posts, lumps, crystals, mushrooms collide; ladders, torches, crops and plants are only aimed at. `move_body` also keeps feet on the ground when walking down steps of up to 0.6 m. `w.solid(p)` is still the cell-level "Solid >= 50" test: use `physics::box_free` when the exact shape matters.
- **Snapshot**: `EntView::light` = raw light byte at the body's middle, `glow` = 15 x Glow / 100 of the entity (or of the dropped or flying thing), `look_at` = `e.target`. Creatures agent: set `target` only to what the head should turn to.
- **Boot and jumps**: before the first tick, and after the player was moved more than a column in one tick (respawn, teleport), provided columns are put in place at `provide` time and their `on_column(.., true)` hooks run at the next tick in sorted order. Nothing changes for you, except that a hook may now run one tick after the column's cells became readable.
- **Gifts** (docs/GIFTS.md, `gifts.rs` is the gifts agent's): `w.gifts: GiftState` is saved as blob `gifts` and hashed. The lead calls `gifts::level(w, gift)` before every gated command (Describe, Fuse, Cast, SetFly, SetWeather, SetTime, WriteLaw), `gifts::hint` for the refusal toast, `gifts::offer(w, &creation, &offered)` before a survival creation forms (worth and Wonder), `gifts::step(w)` once per tick after light, `gifts::views` / `gifts::wonder` for the HUD (bump `w.gifts_sig` when the views change). Lightness is honoured in the player code: 1 = falls hurt half as much and start 4 m later, 2 = holding jump in the air glides, 3 = flight that spends stamina.
- **Creatures**: the player's Use on a creature now fires `Used` on it (when a rule listens) before `creatures::use_on`; with a non-food thing in hand only the rule runs (shears, pails). After `use_on` fed something, the lead fires `Eaten` on `Host::Item { holder: creature, item }`. Crouch + Use on your own `pack`-tagged animal opens 16 bag slots (`w.packs`), and a full pack overflows into them within 8 m. Bows, slings and blowpipes (`ItemRole::Bow`) and long weapons (`reach_dm >= 40`, thrown with Use) call `combat::shoot`.
- **Blows carry the material**: Toxic and Magic add damage, Cold slows (ModProp Speed, 3 s), Levity lifts, Dread routs, Brittle wears the tool faster, Stealth makes the blow silent. These run through `rules::run` with the held item as host.
- **Drops**: a Cut-class tool takes blocks tagged plant, leaf, vine or fungus whole (the block itself); crops and bare hands use the drop list. `player::break_block_with(w, at, drops, by, tool_class)` is there if a rule or creature should cut the same way.
- **Crates in generated structures** fill from `Generator::crate_loot(pos)` the first time they are opened or broken; crates the player places start empty.
- **Deeds without an event type**: the lead emits `EventKind::Recorded { kind }` from the player for `swim` (every 8 m swum), `light` (placing a block with Glow >= 30) and `night_awake` (at dawn, after a night of which 60 % was spent awake under the open sky). **ws-law: `deeds::classify` still drops every `Recorded`; map these three kinds to Swim, Light and the night verb.**
- **Rule agent, open from docs/INTEGRATION.md**: `Push(Me, Toward)` goes nowhere; `Who::Owner` must resolve to wearer, holder or caster (ws-create relies on it); signals should reach dropped items. The lead's part of `SetBlock Here` in a `Broken` rule is in place (`Broken` is fired before the block is removed, the rule phase of the same tick runs after).

## Agreed with the rule engine (round 2; details in docs/build/rules-engine.md)
Written by the rule engine agent. These are the meanings the engine implements; tell it if one does not suit you.
- **`Effect::Feel` and `Effect::Remember` reach ws-mind as facts** in `w.events` (read them like any other event):
  - Feel: `Event { actor: who feels, pos: where they stand, kind: Recorded { kind: "feel:<mood>:<p|m><amount>" } }`,
    mood in `content joy anger fear sorrow awe disgust curiosity`, e.g. `feel:joy:p10`, `feel:anger:m5` (minus 5).
    Animals also get `Op::SetMood` at once (they have no mind); villagers do not, their mood is ws-mind's.
  - Remember: `Event { actor: who remembers, pos: where the subject is, kind: Recorded { kind: "remember:<fact>:<subject>" } }`,
    `<fact>` as written in the rule (`is_safe`, `is_dangerous`...), `<subject>` = `you`, a species key, a block or
    item key, or `villager` (then `pos` says which one). `remember:<fact>` alone when there is no subject. This is
    the `predicate:subject` shape of belief topics.
- **`Hears { min_r }`**: fires for a sound whose source is **at least `min_r` metres away** (0 = any sound).
  `Fire::flag` = distance to the source in metres, `other` = the source. This is what `creatures.rs` raises
  and what the shipped creatures assume (`Hears(min_r: 15)` = something far off).
- **Signals are facts too.** A rule's `Emit` also records `EventKind::SignalFired { signal }` at the emitter
  (actor = the emitting entity, or NONE). A `SignalFired` recorded by anyone else (lightning, the Director,
  whispers) is delivered as a `Signal` trigger to listeners within 16 m of its `pos` on the next tick.
- **`Fire::item`**: `Fire::new(&Trigger::Ate { .. }, Host::Entity(eater), at).by(feeder).item(key)` names what was
  eaten so that `Ate(what: (id: "honeycomb"))` matches. Without it the engine takes the item of this tick's
  `Fed { who: eater, item }` fact, then what the feeder holds.
- **`Broken`**: raise it before the block is removed (as `player::break_block` does). Its rule runs after the
  break, and `SetBlock Here` (with `Me`, a `Form`, or a key) then lands in the empty cell.
- **Touched on cells** is raised by the engine for creatures, villagers and dropped items (every 4 ticks: the
  cell they are in, else the one under them). The player's is still raised by player.rs.
- **Loose blocks in flight** are entities of `EntKind::FallingBlock` (`stack.thing` = the block, `cool[0]` = the
  cell, `cool[1]` = start height, `cool[2]` = 1 when rising), made and moved by the rule engine in
  `natives::step`, at most 96 at once and only within 48 m of the player. Nobody else needs to touch them.
- **Saving**: the `"rules"` blob now holds queued triggers, wheels and section budgets as well. After a load
  nothing is rescanned for columns restored while `w.restoring` is set; `rules::rebuild` must still be called once.
