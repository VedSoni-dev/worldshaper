# Creatures, combat, spawning, villager bodies (ws-sim)

Files: `entity.rs` (Brain, per-species cache, helpers), `creatures.rs` (state machine, movement, hooks), `path.rs` (A*),
`spawn.rs` (populations), `combat.rs` (damage, death, drops, projectiles), `villager_body.rs`.
Nothing is keyed to a species: behaviour comes from the entity's own `props`, the species tags and its habitat.

## How one creature runs
`creatures::step` takes each Creature / Villager / Projectile out of `ents.list` (a dead stand-in keeps the slot), updates
it with the whole `World` at hand, puts it back, then lands queued blows and delivers queued rule triggers.
So during an update the entity itself is invisible in `w.ents`; everything that touches others is deferred.

| Every | What |
|---|---|
| tick (tier 0) / 4 ticks (tier 1) / 20 ticks (tier 2) | `act`: run the state, steer, move |
| 10 ticks (20 in tiers 1-2), staggered by id | `think`: one grid query, choose the state, raise `Sees` / `Hears` |
| 20 ticks, staggered | `needs`: hunger, regen, growing up, old age, burning, touch damage, breath, and 1 in 3 the breeding roll |

Tiers: Chebyshev distance to the player, 0 up to 48 m, 1 up to 128 m, 2 beyond, 8 m hysteresis; caps 128 / 384, overflow
demoted farthest first. Pinned to tier 0: within 16 m, aimed at by the player, targeting the player, the mount, projectiles.
Tier 0 uses `physics::move_body`; tiers 1-2 glide on the ground (`snap_move`) and coast between updates so the
renderer still gets smooth `prev -> pos`. Entities in an unloaded column are frozen.

## What the properties do (native, no rules needed)
| Prop / tag | Effect |
|---|---|
| Speed | 8v/100 m/s at a run; wandering and grazing use 40 %. 0 = cannot move. |
| Jump | v/25 blocks, at least one block for anything that is not a pure burrower (Jump 0 + Burrow). |
| Flying >= 15 | flies while it travels at `ground + 1 + v/5`, lands to idle, sleep and graze. Below 15 only lighter gravity. |
| Swimming | speed in fluid x v/50. >= 60 breathes water. `fish` tag or Fish body with >= 60: stays in water, chokes in air. `habitat.in_water`: stays in water. |
| Burrow | chasing and blocked: breaks blocks with Hard <= v, one per 20 ticks, 4 a second world-wide, only with `creatures_grief`. |
| Senses | sight radius v/4 m (3..25), halved asleep or in the off phase. Others' Stealth shrinks it by v/125. |
| Fearful > Aggressive | flees anything that hunts its kind, chases it, hurt it, or has Dread within Dread/8 m. A fleeing herd mate spreads the alarm with chance Social %. |
| Aggressive >= Fearful | hits back at whoever hurt it (if it can do damage). |
| Aggressive >= 75 | attacks the player and villagers on sight while HP% > 100 - v. Below 75 only prey and attackers. |
| `predator` tag (or Aggressive >= 50 with Hunger), damage > 0 | hunter: under 30 % food it hunts creatures with Edible >= 30, Size <= 2x its own and Dread < its Aggressive; stalks if it has Stealth, packs (Social >= 50) circle first. The kill feeds it Edible/5, pack mates within 8 m half. A wild hunter's kill leaves no drops. |
| Hunger | food bar 100; drains v/100 per minute x `HungerRate` dial. At 0: 1 HP per ~10 s. |
| not a hunter, Hunger | grazes below 60 % until 90 %: eats living blocks (plants, `grass` tagged turf, anything Alive + Edible). 15 % of bites remove a plant, 2 % turn turf into its Withered form. |
| Breeds | two adults with food >= 50 % within 4 m: v/10 % per ~64 ticks; both rest half a day. Young grow up in (101 - Growth) x 240 ticks. |
| Aging | dies after (101 - v) x 2400 ticks. Wild spawns start at a random age. |
| Nocturnal >= 50 | sleeps by day (else by night), unless hungry, hurt or threatened. Speed halved in its off phase. |
| Social | walks back when farther than 16 - v/10 m from the centre of its kind in sight. |
| Curious | now and then walks up to the player and watches from 3 m. |
| Tameable | follows food in the player's hand (meat for hunters, anything else for the rest). Each feed adds v/5 trust; at 100 it is owned: follows, fights what the player fights or what hurts it, never despawns. |
| `mount` tag or Size >= 40, tame | right click with no food in hand mounts it (sets `player.mounted`). |
| Mass, Bouncy, Levity | knockback / (1 + Mass/25); fall damage; gravity. |
| Armor | `max(1, raw x 60 / (60 + Armor))` for Blunt, Pierce, Fire, Cold, Shock, Magic. |
| Toxic >= 10 on the attacker | each bite adds v/10 Poison. |

All of it is read from the instance props, so `ModProp` and laws change behaviour at once.
`creatures::rebuild` keeps personal differences when a law moves the species' effective props.

## Combat
- Creature attack: `Chase` until in reach, then `Attack`: `WINDUP` 8 ticks shown (`Anim::Attack`, a voice sound) while it keeps closing in, the blow
  lands only if the target is still in reach and in front, then `RECOVER` 12 ticks. A hit during the wind-up cancels it.
- `combat::hurt` (via `World::hurt`): 10 ticks without a second melee hit, x2 from the player on an animal that is not in a
  fight, armour, knockback away from the attacker, remembers the attacker for 600 ticks, `Hurt` + `Hit` triggers,
  `EventKind::Hurt`. Villagers stop at 1 HP unless `villagers_can_die`.
- Death: `State::Dead` for 20 ticks (`Anim::Dead`), then the entity leaves. `EventKind::Killed`, `Died` / `Killed` / `Ate`
  triggers, drops x `DropRate` dial (none for young, starved, old, or eaten by a wild hunter).
- Peaceful and Creative: nothing natively targets or damages the player; the ecology goes on.
- `combat::shoot(w, by, from, vel, stack, dmg)` makes a projectile (gravity, hits blocks, creatures, the player). Stuck in
  a block it becomes a dropped item 70 % of the time. **Nobody calls it yet**: bows and thrown spears need the lead.

## Spawning (`spawn.rs`)
64 m cells. First visit fills a `CellPop` table from the habitats that fit the biome (weight, group size), up to
`CELL_CAPS` 12 grazers / 3 predators / 8 dark x `creature_pct` x the Creature/Predator/Dark dials. Two attempts every
10 ticks pick a spot 24..96 m from the player and draw a group from that cell's table if the habitat fits there (biome,
y range, light range, water, caves). Animals farther than 128 m, or in a column being dropped, are folded back into the
table. Every 600 ticks unloaded rows breed back toward their cap; dark rows refill at night. Hard caps on top:
48 loaded per species, 600 creatures, 6 of a species per section (12 per cell for births).
A species registered later joins existing tables now and then; `habitat.weight: 0` means "never spawns by itself".

## Villager bodies
`Op::Goal` fills `goal / target / goal_at / goal_ticks / speed_pct`; the body walks there and takes the pose.
`ticks: 0` = until the next goal (for creatures 0 means 200).
| Goal | Body |
|---|---|
| Idle | stays (walks to `at` first if given); sits if on a slab or stairs |
| Wander | strolls within 7 m of `at` or home |
| Seek, Return, Gather | walk to `at` (Return: home). Gather faces the place and sits after 5 s |
| Work / Worship / Graze | walk next to `at`, `Anim::Work` / `Worship` / `Eat`, facing it |
| Sleep | walk to `at`, lie down (`Anim::Sleep`; centred on a bed block) |
| Talk, Follow | go to `target`, keep 2.2 / 2.4 m, face it (`Anim::Talk`) |
| Flee | run from `target` or `at` |
| Attack, Guard | telegraphed blows (5 damage) at `target`; Guard picks anything attacking people within 10 m |
| Take | walk to the item entity `target` and pick it up into `stack` |
Paths: A* (`Caps::PERSON`: 2 high, 1 up, 3 down, doors, ladders, swimming), 600 nodes per search, 4000 per tick shared,
8 searches per tick; a straight walkable line skips the search. Doors on the route are opened (level bit 4) and closed
again 40 ticks later when nobody stands in them. In an unloaded column a villager has no body: it is put at `goal_at`.
Villagers have `def = u16::MAX` unless the content has a `villager` species.

## For the rule engine
- Triggers I raise through `rules::fire` with `Host::Entity`: `Born`, `Hurt` (other = attacker), `Hit` (other = attacker),
  `Died` (other = killer), `Killed` (host = killer, other = victim), `Ate` (other = prey entity, the eaten item entity, or
  the feeder), `Strikes` (other = victim), `Sees` (other = up to 4 beings of other species, 1 item, the player; only for
  species or laws that have a `Sees` rule), `Hears` (other = PLAYER, `flag` = distance in metres, when the player moves
  within earshot without crouching). `Eaten` on `Host::Cell` when a grazer eats a block.
- Not raised by me: entity `RandomTick`, `Every`, `Touched`, `FlagSet`, `DayPhase`, `Weather`, `Signal`.
- `Effect::Goal` -> `creatures::set_goal`. Flee/Attack/Follow/Take use `target`, the rest `at`. A forced goal overrides
  natural behaviour until its ticks run out.
- `e.flags & Burning` costs 1 HP per second natively and goes out in water.
- `e.cool` is untouched. `e.brain` is mine.

## Tuning
`creatures.rs`: `WINDUP`, `RECOVER`, `T0_MAX`, `T1_MAX`, hunting thresholds in `think` (30 % seek, 50 % opportunist),
graze thresholds (60 / 90). `spawn.rs`: `CELL_CAPS`, `SPAWN_MIN/MAX`, `DESPAWN`, regrowth chance in `regrow`.
`combat.rs`: `IFRAMES`, knockback base (7 m/s). `path.rs`: `Caps::PERSON / BEAST`, `ROUTE_LEN`.

## Known gaps
- Routes hold 20 waypoints; longer trips re-plan on the way. A search that runs out of nodes walks toward the closest
  point found.
- Tiers 1-2 ignore walls between two ground cells one step apart (they only check the cell they land in).
- No entity-to-entity collision; herds can overlap.
- Flyers under a roof take the ceiling as their cruise height only straight above them.
- Unloaded populations do not hunt each other; only breeding back is modelled.
- A mounted flyer cruises at its own height; the rider cannot steer up or down.

## Round 2 (real terrain, full roster)
- **Harness**: `crates/ws-sim/tests/ecology.rs` (ignored tests). `scripts/cargo-lock.sh test --release -p ws-sim --test ecology -- --ignored --nocapture`
  runs the whole tick for 10 days in the valley, wood, pines, fen, steppe, crag and shore and prints `loaded+unloaded` per
  species per day, plus `first_night_in_wrenfold` (Survival, who comes near, who gets hurt) and a 300 % density run.
- **Population tuning**: one group of a kind per cell; predators hold territories (1 cell in 4 has any); births stop at
  the cell's category cap, at 8 of a kind per cell and at 30 loaded (10 for predators); a giant can live in 1 cell in 48,
  alone, and not before day 3. Hungry hunters leave their range to look for prey.
- **Fair spawns**: anything predatory, dark, giant or with Aggressive >= 50 never appears within 32 m, in the player's
  view (within 80 m with a clear line), or within 40 m of a villager. Groups never land inside 24 m.
- **Separation**: near-tier bodies that overlap push apart (checked every 4 ticks). Mid and far tiers now walk their
  step a metre at a time, so walls, cliffs over 3 blocks, harm and (for non-swimmers) water stop them.
- **Giants** (`giant` tag or Size >= 70): step up 2 blocks, never ask for routes (no squeezing through lanes), footfalls
  send `RenderEvent::Shake` + `step_stone` + dust every 14 ticks while walking, wind-up 20 ticks standing still with a
  dust mark on the target and a shake, long recovery.
- **Noticing**: idle animals watch a near player (`brain.look_at`, head pitch); sniff dropped food; flee burning or very
  hot cells within 4 m; bolt at lightning (Fearful >= 50); in rain, snow and storms land animals look for cover within
  10 m and wait there; herds walk together before sleeping; young follow the nearest adult of their kind; wanderers
  prefer `path` blocks; idle ones sit (`Anim::Sit`) or preen/nibble (`Anim::Eat`).
- **For the lead**: `e.brain.look_at` is the value for `EntView::look_at`. Projectile hits now raise `Strikes` on
  `Host::Item { holder: shooter, item: ammo }`. Player props are read from `player.eff`.
- Touch damage from sharp blocks now starts at Sharp 20 (the same line steering avoids); heavy animals no longer sink.

## Round 3
- **Tick spikes**: none are real. `crates/ws-sim/src/tick_trace.rs` (`trace_tick_spikes`, ignored) times every phase of the tick
  single-threaded; numbers are in docs/INTEGRATION.md.
- **Packs** (`spawn::Pack`, `CreatureState::packs`): at world start every landmark `<species>_den` becomes a pack of that species
  (4..7), with `<species>_wood` as its territory if there is one. Members exist from tick 0, are never folded by distance, hunt and
  wander inside the territory, gather at the village-side edge at dusk, and breed back one per day (slower by one day per member the
  player killed). Prey is kept stocked in the territory from its cells' tables.
- **Village**: centre and radius of villager homes, refreshed every 200 ticks. Wild hunters do not wander, chase or follow curiosity
  into it.
- **Start of the world**: five woolbacks on grass ahead of the player, three fenhens beside the nearest water, two branchdeer under
  the nearest treeline. Skipped where the species or the place does not exist, and at 0 % creature density.
- **Limits by food and territory**: a pair breeds only when both are fed (55 %, hunters 70 %) and fewer than `group_max + 2` of
  their kind are within 26 m (hunters 56 m; packs: their `want`). A kind holds `4 / (4 + group_max)` of the cells that suit it; a
  group never materialises within 56 m (hunters 96 m) of another of its kind; hunters hold one cell in three.
- **Overhunting** (`combat::mourn`): when the player kills one of a social kind, the others near (the whole pack) gain Fearful, from
  the second loss run from people, from the third turn nocturnal, stealthier and darker (`tint`), and remember the player.

## Echoes (docs/ECHOES.md): what animals carry forward
| Mechanic | How it works | Where |
|---|---|---|
| Inheritance | Young get each of `creatures::INHERITED` as the mean of both parents +-3, within +-25 of the species. | `creatures::breed` |
| Survived harm | An animal that took half its health from the player in one kind of damage and lived resists that kind (x 3/4) and fears the item that did it (`brain.fear_item`: it runs from whoever holds one). Each passes to young 2 times in 3. | `combat::hurt_ent`, `breed` |
| Memory of individuals | `brain.memo`: up to 4 of (who, hurt / fed / spared / killed kin, when). Hurt: flees or resents on sight. Fed or spared later than hurt: trusts (no flight, no attack, more curious). | `Brain::remember / trusts / resents` |
| Spared | Beaten under 35 % and then left alone for 20 s: it remembers who let it live. If its own kind later goes for that one, it stands between (`bit::SHIELD`), and each attacker that sees it gives up with chance Social % (at least 40). | `creatures::update`, `think` |
| Orphans | Young within 20 m of a killed adult of their kind stay by that place (`home`), remember the killer for good, and grow up bolder (hunters) or warier (the hunted). | `combat::die`, `needs` |
| Pets | Owner out of reach: waits where it was left (`PET_WAITS`), after a day searches around that place (`PET_SEARCHES`), and if the owner is dead or gone lies where they fell or at their door and mourns (`PET_MOURNS`, mood Sorrow). Back within 40 m: joy. `e.owner` may be a villager too. | `think` |
| Things | The curious (Curious >= 50) carry off dropped things worth noticing (Value + Magic + Sharp + Glow + Charm >= 20). With Smart >= 30 they use them: Sharp/10 + Strength/5 more damage, its Armor, and its own `Strikes` rules. It drops when they die. | `think`, `strike`, `combat` |
| Empty niche | A kind with none left in a cell for two days is replaced in that cell's table by another that fits: of hunters the fiercest (Aggressive + Dread + damage). Wiped-out kinds walk back in only rarely before that. | `spawn::regrow`, `CreatureState::niches` |

**Moments** arrive as `EventKind::Recorded { kind }` with `actor` = the creature and `pos` = where:
`animal_spared`, `animal_shielded`, `animal_orphaned`, `orphan_grown`, `born_marked` (born with an inherited resistance or fear),
`pet_waits`, `pet_searches`, `pet_mourns`, `pet_reunited`, `animal_took_item`, `niche_filled` (actor NONE, pos = cell centre).

**Queries** (`ws_sim::creature_echo`, all read-only; ws-law cannot call ws-sim, so the lead has to pass results or the world through):
`remembering(w, about, &mut out)`, `spared_by(w, about)`, `orphans_of(w, about)`, `pets(w, away_only, &mut out)`,
`holders(w)`, `holder_of(w, thing)`, `lineage(w, species) -> Line` (alive, resistant per damage kind, feared item, generations,
drift of Fearful / Aggressive), `niches(w)`, `packs(w)`.
