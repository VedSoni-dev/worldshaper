# Contraptions: charge, springs and parts

Files: `crates/ws-content/content/blocks/machines.ron` (66 blocks), `items/machines.ron` (3 items), `recipes/machines.ron` (48 recipes).
Proof: `python3 docs/build/machines_check.py` steps every machine below tick by tick against the shipped RON and exits 1 if one misbehaves. Last run: `ALL MACHINES WORK`. `scripts/cargo-lock.sh test --release -p ws-content`: 18 of 18 pass, no content errors.

**What the proof is and is not.** The check script is my own 300-line model of `natives.rs::step_charge`, `engine.rs::on_change / apply_edits / charge` and `eval.rs::cond / effect`, written from the source as it stood on 2026-12-23. It parses the real block files, so the rules it runs are the shipped ones. It is not the engine: nothing here has run inside `ws-sim` (I may not add tests there). Section 9 asks the rule-engine owner to port three scenarios.

There is no machine code anywhere. Every block is properties plus rules; the engine does not know what a lever is.

## 1. The engine facts everything rests on

Tick rate: 20 ticks = 1 s. Each tick runs the rule phase (last tick's events, `Every`, then all edits at once), then the charge natives.

| # | Fact | Where |
|---|---|---|
| F1 | A cell takes the Charged flag three ways. `SetFlag(Charged)` from a rule (cost 1): range = Conductive/5, at most 15. A hop from a charged neighbour whose range is 2 or more: range = min(neighbour - 1, own Conductive/5). A neighbour with the `Charged` property, every 10 ticks, only if the cell has Conductive >= 5: range = min(15, Conductive/5). | `apply_op`, `step_charge` |
| F2 | Charge hops one cell per tick. A cell with range 1 or 0 is charged but passes nothing on. | `step_charge` hop |
| F3 | Support check 10 ticks after charging, then every 6. The cell stays charged if a neighbour has the `Charged` property (whatever the cell's own Conductive) or a charged neighbour has a strictly greater range. Otherwise the flag and the range clear. | `step_charge` chk |
| F4 | So a charge with nothing behind it is a pulse exactly 10 ticks wide that walks down the wire; a charge with a source behind it is a level. | F2 + F3 |
| F5 | A charged cell never hops a second time. Charge moves only on a rising edge. | `on_change`: `hop.push` only on gaining the flag |
| F6 | `FlagSet` / `FlagCleared` reach the cell's rules one tick after the flag changes. `NeighborChanged` fires only when a neighbour becomes a different block, and carries that neighbour as `Other`. | `on_change`, `deliver` |
| F7 | Changing a block clears its flags and level (`Cell::new`). State that must last is block identity. | `apply_op` |
| F8 | Conditions can read their own cell's flag and level, and a neighbour's block, tags and properties, never a neighbour's flag. | `cond` |
| F9 | Standing in or on a charged cell hurts: 4 HP per second for creatures, 2 for the player. A block with `Charged` >= 10 hurts the same way and pathfinding walks round it. | `physics::contact`, `entity.rs` |
| F10 | `Touched` on a cell is raised only for the player. Creatures must be polled with `Every` + `Near`. | `player.rs` |
| F11 | Costed effects draw on the rule's own bucket (one per rule, shared by every cell of that block in the loaded world), on 48 units per 32^3 section per minute, and on a global bucket. A refused effect is lost, not queued. | `Engine::charge` |
| F12 | A cooldown on a cell rule with no creature involved is shared by every cell in the section. `Every{t}` fires when `(tick + cell_key % t) % t == 0`, so the period is exact and the phase depends on where the block stands. | `eval::one`, `run_every` |

Free: hops, source feeding, support checks, `Fx` (so every sound), `Push`, conditions. Costed: `SetBlock` 1, `SetFlag` 1 (Burning 2), `SetLevel` 1, `Emit` 1, `Break` 2, `Spread` 2 per cell, `Spawn` 8, `Weather` 50.
**Charge is free, change is dear.** A good machine moves charge a lot and edits blocks rarely.

## 2. The grammar

1. **Conductors and terminals.** `spark_wire` (Conductive 100) and anything else with Conductive >= 5 (saltglass, the base bell, ores) carry charge on. Every spring and doer has Conductive 4: a live conductor beside it charges it at range 0, nothing leaves it, and sources do not feed it directly. So: a source wakes wire, wire wakes springs. One wire cell between them is enough.
2. **Sources** are blocks with the `Charged` property. Every sensor is a pair: a resting block that polls a condition and swaps itself for an awake block that carries `Charged: 5` and polls for the condition to end. Cost: 1 unit per change of state, nothing while steady.
3. **Springs and parts.** A part is a pair of blocks tagged `slack` and `taut`; the slack one's `Grown` form is the taut one, the taut one's `Withered` form is the slack one. A spring holds the charge and does `SetBlock(Above, Form(Grown))` or `Form(Withered)` on the part above it. A part copies the part it stands on, so one spring drives a whole column (1 unit per part, one tick per part).
4. **Seats.** Several blocks read the tags of the block they stand on (`Adjacent(tag, dirs: 8)`): one tone pipe plays eight sounds, one fork has three channels, one drill sows three crops.
5. **Valves.** A beat post, spark riser or echo coil does nothing while a slack part touches its side. A bar grate on a twitch spring beside a clock is the clock's stop lever.

## 3. The blocks

Pairs are shown as rest / awake. "Unit" = one unit of rule budget.

| Carriers | |
|---|---|
| `spark_wire` | Conductive 100. A pulse started on it reaches 14 more cells; a source feeds 15. Non-solid, Hard 4: water washes it away. |
| `pulse_riser` | Terminal. On a rising edge it charges the block above (1 unit): repeater, one-way valve, and level-to-pulse converter. |
| `echo_coil` | Terminal. On the falling edge it charges the block two above (1 unit). A pulse leaves 12 ticks after it arrived; a level gives one pulse when it drops. Refuses to fire through a conductor directly above. |
| `fuse_cord` | Flammable 100, Fuel 8. Fire runs along it at about one cell a second. The slow, one-shot carrier. |

| Sources | Wakes when | Cost |
|---|---|---|
| `hand_lever` / `_on` | used | 1 per throw |
| `tread_plate` / `_down` | anything living within 1 m (player at once through `Touched`, others within 20 ticks) | 1 per change |
| `trip_cord` | touched or stood in. Conductive 80: the cord is its own wire and the whole run pulses | 1 per trip, at most one per 100 ticks per section |
| `knock_stone` | used (a push button), or it gains the Hexed or Wet flag (a spell, a splash) | 1 to 2 |
| `light_eye` / `_open` | light >= 10 at its cell; sleeps again at <= 7 | 1 per change |
| `day_stone` / `_awake` | by day on a plain seat; glass seat: noon; wood: dusk; metal: midnight (polls `Phase` every 200 ticks) | 2 per day |
| `rain_cup` / `_full` | weather is Rain or Storm | 2 per shower |
| `fang_ward` / `_roused` | a creature with Aggressive >= 50 within 8 m (polled every 20 ticks) | 1 per change |
| `folk_knocker` / `_up` | a villager or the player within 3 m | 1 per change |
| `tally_tray` / `_laden` | a dropped item of the taught kind lies in it. The block beside it teaches: soil = food, wood = fuel, metal = metal, cloth = fiber, sand = seed, glass = treasure | 1 per change |
| `listening_shell` | hears `bell_rung` or `chime`; on a soil seat also `herd_panic`, `deer_bolt`, `crag_alarm`, `ox_ring` | 1 per sound |
| `keening_fork` | sparked: emits a signal 16 m. Hears the same signal: pulses. Channel by seat: stone, wood, glass | 1 to send, 1 per receiver |
| `beat_post` | every 100 ticks; metal seat 40, wood seat 200, glass seat 600 | 1 per beat |

| Power | Wakes when | Cost |
|---|---|---|
| `storm_spire` | storm, y >= 100, nothing above it: one chance in ten every 100 ticks (about one strike per 1000 ticks per spire, at most one per 100 ticks per section) | 1 per strike |
| `mill_wheel` / `_turning` | water (Fluid >= 50) on a side and nothing solid below | 1 per change |
| `tread_wheel` / `_turning` | a creature with Mass >= 20 within 2 m | 1 per change |
| `heat_vane` / `_spinning` | a block with Heat >= 40 beside it (emberflow, a lit ember pan) | 1 per change |
| `storm_funnel` | charged during a storm: turns one empty crock within 2 cells into a full one | 1 per strike |
| `strike_crock` / `_full` / `_live` | full keeps for ever. Uncorked (used, or a neighbour becomes an empty crock or a closed spark gap) it is a source for 3000 to 3200 ticks, counting its level down from 15 every 200 ticks, then it is empty | 18 per crock |

There is no power bookkeeping: a source is a source. "Power" means where charge comes from without a hand on a lever.

| Springs (all terminals) | On a rising edge | On a falling edge |
|---|---|---|
| `twitch_spring` | wakes the part above | rests it. Re-checks every 100 ticks that an unpowered spring's part is at rest |
| `sulk_spring` | rests the part above | wakes it. Re-checks both ways every 100 ticks. NOT |
| `flip_spring` | toggles the part above | nothing. Divide by two |
| `latch_pin` | wakes the part above it and rests the part below it | nothing |
| `dawdle_spring` | wakes the part above | rests it 100 to 200 ticks later (counts its own level 2, 1, 0 on its `Every{100}`) |

| Parts (slack / taut) | Taut it is |
|---|---|
| `spark_gap` / `_closed` | a source (`Charged: 5`). With a spring this is the relay, the inverter and the memory cell |
| `glim_lamp` / `_lit` | Glow 100 |
| `bar_grate` / `_drawn` | not solid. Slack it is Solid 100, Hard 50: gate, hatch, dropper, valve |
| `ember_pan` / `_lit` | Heat 60: thaws snow and ice, dries mud, turns a heat vane, burns what is dropped on it. It lights one neighbouring plank in about an hour (one face in six per random tick, then 15 %), a plank box round it in about 11 minutes |
| `frost_coil` / `_cold` | Cold 50: puts out fires beside it, slows feet, and every 200 ticks freezes whatever freezable block rests on it (water to ice, emberflow to glasstone; 1 unit) |
| `well_spout` / `_running` | puts a water source on its own top if water stands beside it and the cell above is empty. Slack, it removes the water on its top |
| `kick_plate` / `_cocked` | Bouncy 80, and `Touched -> Push Up 100` |
| `gust_vent` / `_blowing` | walk-through; `Touched -> Push Away 70` hands you back out |

| Doers (terminals, act on a rising edge) | Does | Cost |
|---|---|---|
| `clapper_bell` | `Emit bell_rung` 16 m and the bell sound; also rings when hit | 1 |
| `tone_pipe` | one sound by seat: stone `voice_low`, wood `voice_mid`, glass `voice_high`, metal `bell`, cloth `thunk`, soil `pop`, sand `drip`, crystal `chirp` | 0 |
| `drover_horn` | `Emit herd_panic` 12 m: every creature with that rule flees from the horn | 1 |
| `seed_drill` | sows up to 4 side cells that are air over tilled soil. Soil seat: hullgrain; sand: knobroot; wood: gourd. One chance in four per spark | 2 per crop |
| `reaper_arm` | breaks up to 4 blocks tagged `ripe` with Solid < 10 within 2 cells, with drops | 2 per crop |
| `bait_stake` | half the time spawns one creature within 6 m: grass seat longear, sand shorepincher, stone in the dark lanternmoth. One per 600 ticks per section, census caps apply | 8 |
| `rain_drum` | calls rain for 6000 ticks; on a metal seat a storm for 3600. Once per 6000 ticks | 50 (empties the section's lane) |
| `flint_snapper` | sets the block above burning if it can burn | 2 |
| `thunder_keg` | no rule: `Explosive 72` goes off natively when it gains Burning or Charged (radius 6, power 72: stone to 2 cells, soil to 5) | native lane 216 |

Items: `wen_spring` (the component in most recipes), `spark_prod` (`Used -> SetFlag Target Charged`: a pulse by hand, for testing), `wind_key` (`Used` wakes or rests the part you aim at).

## 4. Budgets

Limits: 48 units per section per minute (burst 48), plus each rule's bucket. Spring rules have cap 64 and regen 60 a minute, part-copy rules 32 / 30, sensors 16 / 12.

| Machine below | Steady | Busiest minute | Limit |
|---|---|---|---|
| Clock, beat post on stone | 12 | 12 | 48 |
| Clock with a divide-by-two | 36 | 38 | 48 |
| Memory cell | 0 | 1 per write | 48 |
| Farm (twelve crops) | 2 | 14 | 48 |
| Gate (two columns of two bars) | 0 | 7 per change | 48 |
| Music (eight notes every 5 s) | 24 | 24 | 48 |
| Battery (per live crock) | 6.9 | 6.9 | 48 |

Put two busy machines in different sections and each gets its own 48. The rule buckets are shared across the loaded world: all twitch springs together can wake 60 parts a minute.

## 5. Worked machines

Coordinates are (x, y, z), y up. Tick numbers come from the check script.

### 5.1 Clock

**Build:** a `beat_post` on any plain block, sparkwire leading away.

**Why it ticks:** the post's rule is `on Every{100} -> SetFlag(Here, Charged)`. `run_every` fires it at tick N whenever `(N + key % 100) % 100 == 0` (F12). `apply_op` gives the post range 100/5 capped at 15 (F1). On tick N+1 `step_charge` hops to the first wire cell at range 14, and so on, one cell a tick. At N+10 the post's first support check finds no source and no stronger neighbour and clears it (F3); wire cell k was charged at N+k and clears at N+k+10.

```
N+ 1  ##...............      # = charged; column 0 is the post
N+ 9  ##########.......
N+10  .##########......      the post has gone out, the pulse walks on
N+14  .....##########..      cell 14 has range 1: charged, hops no further
N+21  ............###..
```
A terminal beside wire cell k is charged at N+k+1 and its rule runs at N+k+2, for k = 0 to 13. Cost: 1 unit per beat. On metal the post beats every 40 ticks (30 units a minute), on wood every 200 (6), on glass every 600 (2).

**Stop lever:** put a `bar_grate` on a `twitch_spring` beside the post and run a lever's wire to the spring. Lever up: grate slack, the post's `not Adjacent(slack, sides)` condition fails, no beats. Lever down: grate drawn, beats at 500, 600, 700. Checked.

**Slower clocks:** post, wire, `flip_spring`, `glim_lamp`, `spark_gap` stacked. Each beat toggles the lamp (flip spring, 1 unit); the gap copies the lamp one tick later (1 unit); the gap feeds its wire 10 ticks after closing. Output goes live at 515, 715, 915: period 200. Each further stage doubles it and costs 2 units per input edge.

**The loop nobody should build:** a `sulk_spring` with a `spark_gap` on it and a wire from the gap back to the spring oscillates with a 23-tick period at 2 units a cycle, about 104 units a minute. It runs for 50 seconds on the section's burst, then is refused and limps at the refill rate, and every other machine in that section starves with it (the engine then adds fatigue and the "valley pushes back" line). Use the post.

### 5.2 Memory cell

**Build:** `twitch_spring` (0,0,0), `spark_gap` on it (0,1,0), `latch_pin` on that (0,2,0). Set wire to the spring at y = 0, reset wire to the pin at y = 2, output wire from the gap at y = 1. The three wires must not touch.

**Set** (a pulse lands on the set wire at S):
```
S+ 1  set wire live beside the spring
S+ 2  spring charged at range 0 (hop, F2)
S+ 3  FlagSet rule ran (F6): Adjacent(slack above) holds, SetBlock(Above, Form(Grown)). Gap closed. 1 unit.
S+11  set pulse has passed. The spring's check at S+12: the gap above has the Charged property, so it stays charged (F3).
S+13  the gap's first feed (10 ticks after it appeared) charges the output wire
```
The spring is now held by the very gap it closed. Nothing else is evaluated; a minute later the gap is still closed, the output still live, total cost 1.

**Reset** (a pulse lands on the reset wire at R):
```
R+ 2  pin charged
R+ 3  pin's rule: Adjacent(taut below) holds, SetBlock(Below, Form(Withered)). Gap open. 1 unit.
R+ 8  the spring's next check (at most 6 ticks later) finds no source: cleared. Its FlagCleared rule asks for a taut part above, finds a slack one, does nothing.
R+ 9  output wire dead
```
Setting twice is harmless (no rising edge on an already charged spring). The pin is not fed by the closed gap under it because sources skip Conductive 4 (F1). Set and reset in the same tick: set wins, because both rules read the world before either edit lands.

**The same blocks, one part apart:** twitch spring, `glim_lamp`, spark gap is a relay: the gap no longer touches the spring, so the output follows the input (on 25 ticks after the lever, off 11 ticks after) and gets a fresh range of 15. `sulk_spring` + gap is NOT. `flip_spring` + any part + gap is a toggle cell. OR is two wires arriving at two different faces of one spring. AND is NOT(NOT a OR NOT b): three sulk springs. All checked.

### 5.3 Automatic farm

**Build:** a 5 x 5 square of tilled soil at y = 0 with water within 4 cells (a `well_spout` on a `sulk_spring` runs unpowered). At y = 1: `seed_drill` at (1,1), (3,1), (1,3), (3,3); `reaper_arm` at (2,2); `beat_post` at (2,0) on a clearpane seat (600-tick beat). Sparkwire at y = 2 over the post, the reaper and each drill, joined in an H. Twelve cells stay free for crops: the four side neighbours of each drill.

**One beat.** The pulse leaves the post at N and reaches every terminal within 6 ticks at range 10 or more.
- Reaper: `Break(Ring{r 2, tag ripe, Solid < 10, max 4}, drop: true)`. `targets` scans the 5 x 5 x 5 cube from a random start and takes the first four matches; each costs 2 units, `apply_edits` calls `drop_loot` and the grain, seed and fibre fall where the plant stood.
- Drills: `Spread(to: hullgrain_crop, into: tilled_soil, dirs: sides, count 4)` with chance 2500 and cooldown 20. The cooldown is per section (F12), so one drill wins each beat; the chance roll is per cell, so they take turns. A non-solid spreader takes an air cell resting on a block the `into` selector matches. 2 units per crop.

Checked: a bare plot is fully sown after six beats (0, 4, 8, 10, 10, 12). With all twelve ripe: three beats cut them (8, 4, 0 left), three more re-sow. That episode costs 56 units in four minutes, 14 a minute. Between harvests the farm costs the clock's 2 units a minute. Hullgrain ripens in 3.1 days, so the machine idles 99 % of the time.

Seats: the drill on tilled soil sows hullgrain, on sand knobroot, on a plank gourds. The reaper leaves bushes and gourds alone (Solid 30); those regrow from their own `Used` rule.

### 5.4 Wolf-proof gate

Beasts cannot open doors, so a plain door already keeps wolves out. The problem is the pen gate that must open by itself. Target: bars drawn if and only if a person is at the gate and no predator is near, and shut whenever anything fails.

**Build:**
```
folk_knocker (0,2,0) - wire (1..2,2,0) - sulk_spring A (3,2,0) with spark_gap A on it (3,3,0)        gap A = NOT folk
gap A's wire: (4,3,0) (4,3,1) (4,2,1) (4,2,2)                                   arrives at the west face of spring B
fang_ward (2,2,4) - wire (3..5,2,4) (5,2,3)                                    arrives at the north face of spring B
sulk_spring B (5,2,2) with spark_gap B on it (5,3,2)                           gap B = NOT (NOT folk OR wolf)
gap B's wire (6..8,3,2); twitch_spring at (7,4,2) and (8,4,2), two bar_grates on each
```
Spring B is charged when either wire beside it is live (F2, F3: a terminal is supported by any charged neighbour of greater range), so it computes the OR without the two wires ever touching. Its gap is closed only when neither is live: folk AND NOT wolf. The bars are slack, so solid, whenever the last wire is dead: a cut wire, a starved budget or a broken ward all leave the gate shut.

Checked through ten arrivals and departures in every order, including a wolf arriving while the gate is open and a person arriving while a wolf waits:

| folk | wolf | bars | settles after |
|---|---|---|---|
| 1 | 0 | open | 39 to 59 ticks |
| 1 | 1 | shut | 33 ticks |
| 0 | 1 | shut | already shut |
| 0 | 0 | shut | 43 to 47 ticks |

Worst case from a wolf crossing the ward's 8 m radius to all four bars shut, over every polling phase: **43 ticks** (20 poll, 10 source feed, wire hops, two spring events, one tick per stacked bar). A wolf at a dead run (Speed 81, 6.5 m/s) covers 14 m in that time. So stand the ward 8 m outside the gate (it then sees 16 m out) and the bars close with the wolf 2 m short. For a wider margin add a second ward 16 m out on its own wire to a third face of spring B; a `pulse_riser` will not do for the long run because it turns the level into a pulse, use a relay (twitch, lamp, gap). Cost: about 7 units per change of state, nothing while steady.

### 5.5 Music machine

**Build:** `beat_post` on stone at (0,1,0); sparkwire x = 1 to 13 (the comb). `tone_pipe`s beside comb cells 0, 4, 8, 12 on stone, plank, clearpane, plank (low, mid, high, mid). Two more pipes on wool beside cells 0 and 8 on the other side (thump). A `pulse_riser` beside cell 13; a second comb starts on its head, with pipes beside its cells 1, 5, 9, 13 seated on stone, clearpane, clearpane and any metal block (low, high, high, bell).

**Why it plays in time:** a pipe beside comb cell k sounds at N + k + 2 (5.1). The riser beside cell 13 is charged at N+14, its rule runs at N+15 and charges the wire on its head with a fresh range of 15: the second comb is a new pulse that started at N+15, so its pipe beside cell k' sounds at N + 17 + k'. Cells 1, 5, 9, 13 continue the four-tick step exactly.

Checked, ticks after the post nods: `2 low + thump, 6 mid, 10 high + thump, 14 mid, 18 low, 22 high, 26 high, 30 bell`. Eight notes at five a second for **2 units** (the beat and the riser); the notes themselves are `Fx`, which is free. Every 5 s that is 24 units a minute. Each further comb adds 14 slots, 0.75 s and 1 unit; a stop lever (5.1) silences it. Pipes at the same distance sound together, so chords cost nothing.

Limits, honestly: `Fx` carries no pitch, so the instrument has eight timbres, three of them one voice at three pitches. A real scale needs request 3 in section 9.

### 5.6 Lightning battery

**Build:** a `storm_spire` on a hill (y >= 100, open sky), sparkwire down to a `storm_funnel`, four `strike_crock`s in a row within 2 cells of the funnel. A bus wire runs beside the row and on to the load. The load end must be the end of the row that empties last.

**Filling.** In a storm the spire's rule (`Every{100}`, chance 1000) sets itself Charged; the pulse runs down the wire into the funnel. The funnel's rule needs `Weather(Storm)`, so a lever's spark fills nothing; it does `SetBlock(RandomNear{r 2, id strike_crock}, strike_crock_full)`: one crock per strike, 2 units per strike with the spire's. A full crock has no rules that fire by themselves and keeps for ever.

**Draining.** Use the crock farthest from the load (or close a spark gap against it).
```
T+    0  crock 1: SetBlock(Here, strike_crock_live) then SetLevel(Here, +15): both edits of one firing land on the cell in order. 2 units.
T+   17  the live crock's first feed has charged the bus; the wave runs down it once, ranges 15, 14, 13, ...
T+   19  a lamp on a twitch spring at the far end is lit
T+ 3192  crock 1's Every{200} has counted 15 down to 0 (1 unit each) and the 16th beat turns it into an empty strike_crock
T+ 3193  crock 2's NeighborChanged rule sees Is(Other, tag uncorks): the empty crock beside it. It uncorks.
T+ 6393, T+ 9593  crocks 3 and 4 follow
T+12792  crock 4 is empty.  T+12801  bus dead.  T+12803  lamp dark.
```
**Why the lamp never flickers at a handover:** the bus cell beside crock 2 was charged by crock 1's wave at range 14. When crock 1 dies, the cell beside it (range 15) fails its check; the cell beside crock 2 checks one tick later (it was charged one tick later, F3), and by then crock 2 has been live for a tick, so it has a neighbour with the Charged property and stays. Every cell further along has a stronger neighbour behind it and stays too. Starting from the wrong end breaks this: the stronger cells would be on the dying side.

Four strikes give 12 800 ticks, 10 minutes 40 seconds of steady charge, for 74 units: 6.9 a minute. A `rain_drum` on a metal seat, fired from the battery, calls the next storm: once per 6000 ticks, 50 units, and it empties its section's lane, so stand it in a section of its own.

## 6. Rules for building, learned the hard way

1. **Rising edges only (F5).** Wire laid against a live wire stays dead until the source next comes on.
2. **One source per wire.** If source A takes over a wire that source B charged, A's end stays live but the far end goes dead and stays dead (the pen gate did exactly this in my first layout). Bring each source to its own face of the spring instead.
3. **A closed gap feeds every conductor that touches it**, including the wire you meant as its input. Keep a spring's inputs off its gap. This is also how the bare loop in 5.1 happens by accident.
4. **A gap straight on a twitch spring is a memory cell.** On a flip or dawdle spring it is a mistake: the spring holds itself charged and never sees another edge. Put a part between.
5. **Mind your ankles (F9).** Do not run live wire through or directly under where feet go. The farm's overhead wire is head height: mind that too.
6. **Water washes away** the soft non-solid pieces: sparkwire, slow match, lever, tread plate, trip cord, bait stake.
7. **A refused edit is a lost edge (F11).** Followers heal themselves (the 100 and 200 tick re-checks); a flip spring that is refused has simply missed a count.
8. **Seats are tags.** Sparkwire and every spring are tagged `metal`; gravel is both `sand` and `stone` and plays two notes.
9. Slab, stairs, door and ladder shapes keep their orientation in the level nibble and never hold a charge range. None of these blocks uses those shapes.

## 7. After 100 hours

- Nothing here spreads or breeds. The only things that multiply are crops (ordinary crowding and the drill's 0.05 per tick ceiling) and bait creatures (8 units, 600-tick section cooldown, regen 2 a minute, species and section census).
- Every loop a player can close is edge-driven and costed, so the worst machine possible costs its section 48 units a minute and then stalls.
- No counters are used, so nothing leaks into the 8192-entry counter table when a machine is dug up.
- Each part and sensor cell sits on the `Every` wheel: 1 000 parts cost about 10 evaluations a tick out of 8 000.
- The signal graph has no cycle: no rule that listens for a signal emits one.
- Hot and cold: `ember_pan_lit` (Heat 60) is deliberately not tagged `built`, which is what lets it pass `nothing_runs_away`; `frost_coil_cold` is Cold 50, under the 55 that would freeze water natively.

## 8. Tuning

- Beat periods: the four `Every` rules on `beat_post`. Wolf reaction: `fang_ward` polls every 20 ticks; the other 23 ticks of the gate's worst case are engine time.
- Crock life: `Every{200}` x 16 on `strike_crock_live`. Dawdle hold: `Every{100}` and the `+2` on `dawdle_spring`.
- Strike rate: `chance` and `cooldown` on `storm_spire`. Explosion: `Explosive` on `thunder_keg` (radius = v/12, cost radius^3 from the native lane of 240).
- After any change: `python3 docs/build/machines_check.py`, then the ws-content test.

## 9. Known gaps and requests

1. **ws-sim rule engine: re-hop.** When a supported cell passes its check and has an uncharged conductive neighbour, queue a hop. That removes building rules 1 and 2 and makes switches possible. Nothing here breaks if it lands.
2. **ws-sim creatures or lead: `Touched` on cells for creatures and dropped items.** Until then `kick_plate` and `gust_vent` move only the player, and there is no way to carry a dropped item sideways: the tally tray can sense items and the grate can drop them, but a real sorter needs a conveyor.
3. **ws-audio or ws-types: pitch on `Fx`** (for example a `sound` key suffix in semitones). The music machine would get a scale.
4. **ws-types: a `Where` on `Push`** for a fan that works at a distance.
5. **ws-sim rule engine: cooldowns of cell rules per cell, not per section.** The seed drill's one-in-four chance exists only to let drills take turns.
6. **ws-sim rule engine: please port three scenarios as engine tests**: the memory cell (5.2), the inverter, and the battery handover (5.6). The script prints the expected ticks.
7. Villagers do not know these blocks exist. The clapper bell does emit the village's own `bell_rung`.
8. The seed drill names the three base field crops. A crop added later needs a rule added here.
9. A rule-set charge on a door (a riser under it) rewrites nothing now that door shapes are exempt, but it still stings whoever stands in the doorway.
