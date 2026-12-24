# Contraptions: charge, springs and parts

Files: `crates/ws-content/content/blocks/machines.ron` (72 blocks), `items/machines.ron` (4 items), `recipes/machines.ron` (53 recipes).

Two proofs, both pass today:
- **In the real engine:** `scripts/cargo-lock.sh test --release -p ws-sim --test machines -- --nocapture`. 19 tests build every machine of sections 6 and 7 inside the real `World` (generated Classic valley, shipped content, real rule engine) and step it. Numbers marked *engine* below are what they print.
- **In a model:** `python3 docs/build/machines_check.py` is my own model of the charge, edit and budget code, run against the shipped RON. It is faster to read, counts budget units exactly and counts every scenario's cost. It reports `ALL MACHINES WORK`.

`scripts/cargo-lock.sh test --release -p ws-content`: no content errors from these files (one law test fails for a missing `is_poison` law, not mine). `economy_check.py`: 0 errors and nothing unreachable in machines; it exits 1 only for the 22 relics of `items/relics.ron`.

There is no machine code anywhere. Every block is properties plus rules; the engine does not know what a lever is.

## 1. The engine facts everything rests on

20 ticks = 1 s. Each tick: the rule phase (last tick's triggers, `Every`, then all edits at once), then the charge natives.

| # | Fact | Where |
|---|---|---|
| F1 | A cell takes the Charged flag three ways. `SetFlag(Charged)` from a rule (1 unit): range = Conductive/5, at most 15. A hop from a charged neighbour of range 2 or more: range = min(neighbour - 1, own Conductive/5). A neighbour with the `Charged` property, every 10 ticks, only if the cell has Conductive >= 5: range = min(15, Conductive/5). | `apply_op`, `step_charge` |
| F2 | Charge hops one cell per tick. A cell of range 1 or 0 is charged but passes nothing on. | `step_charge` |
| F3 | Support check 6 ticks after charging and every 6 after. The cell stays if a neighbour has the `Charged` property or a charged neighbour has a strictly greater range. Otherwise flag and range clear. | `step_charge` |
| F4 | So a charge with nothing behind it is a pulse 6 ticks wide walking down the wire; a charge with a source behind it is a level. | F2 + F3 |
| F5 | A supported cell of range 2 or more that finds an uncharged conductor beside it at its check hops again. Wire laid against a live wire goes live within 6 ticks, and two sources may share a wire. | `step_charge`, `can_feed` |
| F6 | `FlagSet` / `FlagCleared` reach a cell's rules the tick after the flag changes. `NeighborChanged` fires only when a neighbour becomes a different block, and carries it as `Other`. | `on_change` |
| F7 | Changing a block clears its flags and level. State that must last is block identity. | `apply_op` |
| F8 | Conditions read their own cell's flag and level and a neighbour's block, tags and properties, never a neighbour's flag. | `eval::cond` |
| F9 | Standing in or on a charged cell hurts (4 HP/s creatures, 2 the player). A block with `Charged` >= 10 hurts too and pathfinding walks round it. | `physics::contact` |
| F10 | `Touched` on a cell is raised for the player, creatures and villagers every 4 ticks. Not for dropped items. | `rules.rs`, `player.rs` |
| F11 | Costed effects draw on the rule's own bucket (one per rule for the whole loaded world), on 48 units per 32^3 section per minute, and on a global bucket. A refused effect is lost, not queued. | `Engine::charge` |
| F12 | A cooldown on a cell rule with no creature involved is shared by the section. `Every{t}` fires when `(tick + cell_key % t) % t == 0`: exact period, phase by position. | `eval::one`, `run_every` |
| F13 | `Push` gives `0.12 * force / (1 + Mass/25)` m/s; gravity is 28 m/s2. The player has Mass 0 today, a villager 30. | `rules.rs` |

Free: hops, feeding, checks, `Fx` (every sound), `Push`, conditions. Costed: `SetBlock` 1, `SetFlag` 1 (Burning 2), `SetLevel` 1, `Emit` 1, `Break` 2, `Spread` 2 per cell, `Spawn` 8, `Weather` 50.
**Charge is free, change is dear.**

## 2. The grammar

1. **Conductors and terminals.** `spark_wire` (Conductive 100) and anything with Conductive >= 5 carry charge on. Every spring and doer has Conductive 4: a live conductor beside it charges it at range 0, nothing leaves it, and sources do not feed it. A source wakes wire, wire wakes springs.
2. **Sources** carry the `Charged` property. Every sensor is a pair: a resting block that polls and swaps itself for an awake block with `Charged: 5`. 1 unit per change, nothing while steady.
3. **Springs and parts.** A part is a pair tagged `slack` and `taut` (the slack one's `Grown` form is the taut one, and back through `Withered`). A spring does `SetBlock(Above, Form(Grown))` or `Form(Withered)`. A part copies the part it stands on, so one spring drives a column (1 unit and one tick per part).
4. **Seats.** Several blocks read the tags of the block under them: one tone pipe plays eight sounds, one fork has three channels, one drill sows three crops, one drum calls two weathers.
5. **Valves.** A beat post, spark riser, toss coil or echo coil does nothing while a slack part touches its side.

## 3. The blocks

Pairs are rest / awake. "Unit" = one unit of rule budget.

| Carriers | |
|---|---|
| `spark_wire` | Conductive 100. A pulse started on it reaches 14 more cells; a source feeds 15. Non-solid, Hard 4: water washes it away. |
| `pulse_riser` | On a rising edge charges the block above (1 unit): repeater, one-way valve, level-to-pulse. |
| `echo_coil` | On the falling edge charges the block two above (1 unit). A pulse leaves 8 ticks after it arrived; a level gives one pulse when it drops. |
| `toss_coil` | A riser that fires half the time (`chance: 5000`). The only dice in the box: lotteries, fair turns, unfair turns. *Engine: 48 of 100.* |
| `fuse_cord` | Flammable 100, Fuel 8. Fire runs along it: *engine 24.8 ticks a cell.* One-shot. |

| Sources | Wakes when | Cost |
|---|---|---|
| `hand_lever` / `_on` | used | 1 per throw |
| `tread_plate` / `_down` | anything living on it | 1 per change |
| `trip_cord` | touched. Conductive 80: the cord is its own wire and the whole run pulses | 1, at most one per 100 ticks per section |
| `knock_stone` | used (a push button), or gains the Hexed or Wet flag | 1 to 2 |
| `light_eye` / `_open` | light >= 10 at its cell; sleeps at <= 7 | 1 per change |
| `day_stone` / `_awake` | by day on a plain seat; glass: noon; wood: dusk; metal: midnight | 2 per day |
| `rain_cup` / `_full` | weather is Rain or Storm | 2 per shower |
| `fang_ward` / `_roused` | a creature with Aggressive >= 50 within 8 m (polled every 20 ticks) | 1 per change |
| `folk_knocker` / `_up` | a villager or the player within 3 m | 1 per change |
| `tally_tray` / `_laden` | a dropped item of the taught kind lies in it. The block beside it teaches: soil = food, wood = fuel, metal = metal, cloth = fiber, sand = seed, glass = treasure | 1 per change |
| `listening_shell` | hears `bell_rung` or `chime`; on soil also `herd_panic`, `deer_bolt`, `crag_alarm`, `ox_ring`; on wood only `lied` (a villager knowingly lying, from ws-mind) | 1 per sound |
| `keening_fork` | sparked: signal 16 m. Hears it: pulses. Channel by seat: stone, wood, glass | 1 to send, 1 per receiver |
| `beat_post` | every 100 ticks; metal seat 40, wood 200, glass 600 | 1 per beat |

| Power | Wakes when | Cost |
|---|---|---|
| `storm_spire` | storm, y >= 100, nothing above: one chance in ten every 100 ticks, one strike per 100 ticks per section at most | 1 per strike |
| `mill_wheel` / `_turning` | water on a side, nothing solid below | 1 per change |
| `tread_wheel` / `_turning` | a creature with Mass >= 20 within 2 m | 1 per change |
| `heat_vane` / `_spinning` | Heat >= 40 beside it | 1 per change |
| `storm_funnel` | charged in a storm: fills one empty crock within 2 cells | 1 per strike |
| `strike_crock` / `_full` / `_live` | full keeps for ever; uncorked it is a source for about 3200 ticks, then empty | 18 per crock |

| Springs (terminals) | Rising edge | Falling edge |
|---|---|---|
| `twitch_spring` | wakes the part above | rests it; re-checks every 100 ticks |
| `sulk_spring` | rests the part above | wakes it; re-checks both ways. NOT. An idle sulk spring is also the cheapest "always on" |
| `flip_spring` | toggles the part above | nothing |
| `latch_pin` | wakes the part above it, rests the part below it | nothing |
| `dawdle_spring` | wakes the part above | rests it 100 to 200 ticks later |

| Parts (slack / taut) | Taut it is |
|---|---|
| `spark_gap` / `_closed` | a source. Relay, inverter, memory |
| `glim_lamp` / `_lit` | Glow 100 |
| `bar_grate` / `_drawn` | not solid (slack: Solid 100, Hard 50). Gate, hatch, valve |
| `ember_pan` / `_lit` | Heat 60: thaws, dries, turns a heat vane, burns what is dropped on it |
| `frost_coil` / `_cold` | Cold 50: puts out fires beside it and freezes what rests on it every 200 ticks |
| `well_spout` / `_running` | a water source on its own top while water stands beside it |
| `mist_head` / `_wet` | Wet 60: waters thirsty soil within 4 cells, puts out fires beside it, and never floods |
| `hot_bed` / `_warm` | Fertile 100 (tilled soil is 60): crops beside it grow 36 % faster. Alive 4 so turf leaves it alone |
| `kick_plate` / `_cocked` | `Touched -> Push Up`: *engine: the player goes 3.1 m up*, no fall damage, again every second |
| `gust_vent` / `_blowing` | walk-in updraft, `Touched -> Push Up` every 4 ticks. Stack them: a lift |

| Doers (terminals, rising edge) | Does | Cost |
|---|---|---|
| `clapper_bell` | `Emit bell_rung` 16 m and the bell sound | 1 |
| `tone_pipe` | one sound by seat: stone `voice_low`, wood `voice_mid`, glass `voice_high`, metal `bell`, cloth `thunk`, soil `pop`, sand `drip`, crystal `chirp` | 0 |
| `drover_horn` | `Emit herd_panic` 12 m. *Engine: a woolback 4 m away ran to 19 m* | 1 |
| `seed_drill` | sows up to 4 side cells of air over tilled soil. Soil seat: hullgrain; sand: knobroot; wood: gourd. One chance in four | 2 per crop |
| `reaper_arm` | breaks up to 4 `ripe` blocks with Solid < 10 within 2 cells, with drops | 2 per crop |
| `fling_arm` | calls `fling_call` 2 m; each `siege_loaf` that answers is pushed up and directly away from the arm. *Engine: 19.2 m, apex 2.3 m* | 2 |
| `bait_stake` | half the time spawns one creature within 6 m by seat (grass longear, sand shorepincher, dark stone lanternmoth) | 8 |
| `rain_drum` | rain for 6000 ticks; on metal a storm for 3600. Once per 6000 ticks. *Engine: storm 4 ticks after the spark* | 50, empties the section's lane |
| `flint_snapper` | sets the block above burning | 2 |
| `thunder_keg` | `Explosive 72`, no rule: goes off on Burning or Charged (radius 6: stone to 2 cells, soil to 5) | global bucket 100 |

Items: `wen_spring` (the component), `spark_prod` (a pulse by hand), `wind_key` (wakes or rests a part by hand), `siege_loaf` (Hearth: flatbread + salt -> 2. Edible 25, Hard 60; answers the fling arm; 2 damage to whoever treads on one).

## 4. Budgets and pacing

48 units per section per minute, plus each rule's bucket (springs 64 / 60 a minute, part-copy rules 32 / 30, sensors 16 / 12). Every engine test ends by running the same world again without the machine and subtracting what the valley itself was refused: all report **refused 0** and no tired bucket.

| Machine | Steady | Busiest minute |
|---|---|---|
| Clock on stone | 12 | 12 |
| Clock with divide-by-two | 36 | 38 |
| Memory cell | 0 | 1 per write |
| Farm, twelve crops | 2 | 14 |
| Gate, two columns of two bars | 0 | 7 per change |
| Music, eight notes every 5 s | 24 | 24 |
| Battery, per live crock | 6.9 | 6.9 |

**When you can make them.** Bench, first hour: sparkwire, lever, tread plate, twitch spring, glim lamp, knock stone, wen spring, spark prod, slow match, bait stake: enough to light a room from the door. Forge, about five hours: the other 40 recipes. Resonator, about twenty: keening fork and rain drum. `economy_check.py` pacing with this split: 34 / 39 / 21 / 6 %.

## 5. Rules for building

1. **A closed gap feeds every conductor that touches it,** including the wire you meant as its input. Keep a spring's inputs off its own gap.
2. **A gap straight on a twitch spring is a memory cell.** On a flip or dawdle spring it is a mistake (the spring holds itself and never sees another edge): put any part between.
3. **Mind your ankles (F9).** No live wire through or directly under where feet go. A live spring under a walkway counts.
4. **Water washes away** the soft non-solid pieces: sparkwire, slow match, lever, tread plate, trip cord, bait stake.
5. **A refused edit is a lost edge.** Followers heal themselves (their 100 and 200 tick re-checks). A flip spring that is refused has missed a count.
6. **One busy machine per section.** A rain drum takes the whole lane for a minute.
7. **Seats are tags.** Sparkwire and springs are `metal`; gravel is `sand` and `stone` and plays two notes.

## 6. The six proofs

Coordinates are (x, y, z), y up, relative to any corner you like.

### 6.1 Clock
**Build:** `beat_post` on a plain block, sparkwire leading off.
**Why:** `on Every{100} -> SetFlag(Here, Charged)` gives the post range 15 (F1). It hops a cell a tick (F2) and each cell clears 6 ticks after it lit (F3):
```
N+ 1  ##...............     column 0 is the post
N+ 9  ....######.......     six cells wide, walking
N+14  .........######..     cell 14 has range 1 and hops no further
```
A terminal beside wire cell k runs its rule at N+k+2, k = 0..13.
**Stop lever:** a `bar_grate` on a `twitch_spring` beside the post, a lever wired to the spring (valve rule).
**Slower:** post, wire, `flip_spring`, `glim_lamp`, `spark_gap` stacked: the gap closes on every other beat.
*Engine:* no beat in 300 ticks with the lever up; period exactly 100; pulse width 6; divided output rises 200 apart; silent again after the lever goes up; refused 0.
**Do not build** a sulk spring whose gap's wire runs back to it: 2 units every 10 ticks, the section's lane is empty in 15 s and everything in it starves.

### 6.2 Memory cell
**Build:** `twitch_spring` (0,0,0), `spark_gap` (0,1,0), `latch_pin` (0,2,0). Set wire to the spring, reset wire to the pin, output wire from the gap; the three must not touch.
```
S+ 2  set pulse charges the spring (range 0)
S+ 3  its FlagSet rule closes the gap: 1 unit
S+ 8  the spring's first check: the gap above has the Charged property, so it stays (F3). The cell is now holding itself.
S+13  the gap's first feed lights the output wire
R+ 3  a pulse on the pin: SetBlock(Below, Form(Withered)) opens the gap: 1 unit
R+ 4..9  the spring's next check finds nothing feeding it and clears; output dead
```
The pin is not fed by the gap under it because sources skip Conductive 4 (F1).
*Engine:* gap closed 4 ticks after the prod, output live 12 later, held 1200 ticks; reset in 4; held 0 for 1200; sets again; refused 0.
**Same blocks, one part apart:** twitch, lamp, gap is a relay (*engine: on 26 ticks after the lever, off 12*, no latch). `sulk_spring` + gap is NOT (*engine: stays on for 300 ticks with its input low*). `flip_spring` + part + gap is a toggle. OR is two wires on one spring; AND is three sulk springs.

### 6.3 Automatic farm
**Build:** 5 x 5 tilled soil with water within 4 cells. One level up: `seed_drill` at (1,1), (3,1), (1,3), (3,3); `reaper_arm` at (2,2); `beat_post` at (2,0) on clearpane (a beat every 30 s). Sparkwire one level higher over the post, the reaper and each drill, joined in an H. The four side cells of each drill are the twelve crop cells.
**Why:** each beat the reaper does `Break(Ring r 2, tag ripe, Solid < 10, max 4, drop)` and one drill wins the section's cooldown and does `Spread(hullgrain_crop into tilled_soil, sides, 4)`.
*Engine:* bare plot fully sown in 5332 ticks; twelve ripe heads cut in three beats with 35 hullgrain on the ground; re-sown 4802 ticks later; refused 0. Steady cost: the clock's 2 units a minute.

### 6.4 Wolf-proof gate
Bars drawn if and only if a person is at the gate and no predator is near; shut whenever anything fails.
```
folk_knocker (0,2,0) - wire (1..2,2,0) - sulk_spring A (3,2,0), spark_gap A (3,3,0)       gap A = NOT folk
gap A's wire (4,3,0) (4,3,1) (4,2,1) (4,2,2)                     to the west face of spring B
fang_ward (2,2,4) - wire (3..5,2,4) (5,2,3)                      to the north face of spring B
sulk_spring B (5,2,2), spark_gap B (5,3,2)                       gap B = NOT (NOT folk OR wolf)
gap B's wire (6..8,3,2); twitch_spring at (7,4,2) and (8,4,2) with two bar_grates on each
```
*Engine,* with the player as folk and a caged wolf 4 m from the ward, ten arrivals and departures in every order: the bars always settle on folk AND NOT wolf and hold it for 160 ticks; slowest opening 50 ticks, **slowest shutting 44 ticks**; refused 0. A wolf at a dead run covers 14 m in 44 ticks, so stand the ward 8 m out (it sees 16 m).

### 6.5 Music machine
**Build:** `beat_post` on stone at (0,1,0), wire x = 1..13. `tone_pipe`s beside wire cells 0, 4, 8, 12 on stone, plank, clearpane, plank; two more on wool beside cells 0 and 8. A `pulse_riser` beside cell 13, a second wire starting on its head, pipes beside its cells 1, 5, 9, 13 on stone, clearpane, clearpane, any metal block.
**Why:** pipe beside cell k sounds at N+k+2. The riser fires at N+15 and starts a fresh pulse, so the second row sounds at N+17+k'.
*Engine,* ticks after the post nods: `2 low + thump, 6 mid, 10 high + thump, 14 mid, 18 low, 22 high, 26 high, 30 bell`. Eight notes four ticks apart for 2 units; refused 0.

### 6.6 Lightning battery
**Build:** a row of `storm_spire`s on a hill (y >= 100, open sky), a `storm_funnel` straight under the row, four `strike_crock`s within 2 cells of the funnel, a bus wire beside the crocks running on to the load. Keep the funnel close: a strike is a pulse of range 15, and a funnel more than 13 conductor cells from the struck spire never hears it.
**Why:** a strike is a pulse into the funnel, which in a storm turns one empty crock full (2 units a strike). Rap the first crock: `SetBlock(Here, strike_crock_live)` + `SetLevel(+15)`; its `Every{200}` counts down and the 16th beat empties it; the next full crock sees `NeighborChanged` with `Is(Other, tag uncorks)` and uncorks. The bus never drops: the cell beside the next crock checks after that crock is already live.
*Engine,* six spires: crocks filled at storm ticks 123, 323, 519, 919, never two per strike, none in clear weather. Lamp lit 20 ticks after uncorking, handovers at 3168, 6367, 9566, **dark at 12 770**: ten minutes thirty-eight seconds from four strikes; refused 0. (With the funnel 12 wire cells below the spires only the three middle spires reached it and the same four fills took 4333 ticks.)

## 7. The book of contraptions

Ten more, written so the in-game book can show them: what it is, what you need, how to build it, what to expect. "Engine" means the real-engine test measured it; "model" means only the check script did.

### 7.1 The bread catapult
*Wrenfold was never besieged. The loaves had to go somewhere.*
**Needs:** 1 fling arm, 2 sparkwire, 1 knock stone, siege loaves (flatbread and salt at the hearth).
**Build:** 1. Stand the fling arm where you want to throw from. 2. Two cells of sparkwire to a knock stone. 3. Drop a siege loaf in the cell beside the arm, on the side you want it to fly towards. 4. Rap the stone.
**Expect:** the loaf leaves directly away from the arm. *Engine: 19.2 m, 2.3 m high, 0.8 s in the air, dead straight.* A whole stack flies as one. Grazers eat siege loaves, so this feeds a flock across a fence; anyone who treads on a landed loaf takes 2 damage. 2 units a shot.
**Why it works:** the arm emits `fling_call`; the loaf's own rule answers `loaf_here`; the arm's rule on that signal does `Push(Other, Up)` and `Push(Other, Away)` twice, and `Other` is the loaf.

### 7.2 The wolf doorbell
*So you know who is calling before you open.*
**Needs:** 1 fang ward, 5 sparkwire, 1 clapper bell, 2 tone pipes, 1 clearpane, 1 stone.
**Build:** 1. Fang ward 8 m outside the door. 2. Five cells of wire from it. 3. Clapper bell on top of the first wire cell. 4. A tone pipe on clearpane beside the second cell and one on stone beside the fifth.
**Expect:** a wolf within 8 m: one bell stroke, then ding, dong. *Engine: exactly one ring per wolf arrival, none when it leaves.* 3 units a wolf. Put a folk knocker on a second wire with different seats and guests get their own tune.
**To toll until it leaves:** a beat post beside a bar grate on a twitch spring fed by the ward; wire the post to the bell.

### 7.3 The self-tending garden
*Waters itself, warms itself, cuts itself, sows itself and tells the tuskers to go away.*
**Needs:** the farm of 6.3, plus 1 mist head, 5 sulk springs, 4 hot beds, 4 tread plates, 1 drover horn, sparkwire.
**Build:** 1. Build the farm. 2. Swap each corner's soil for a sulk spring and stand a hot bed on it. 3. Somewhere within 4 cells of every soil cell, a sulk spring with a mist head on it. 4. Tread plates on the paths in, wired to a drover horn beside the plot.
**Expect:** idle sulk springs wake their parts by themselves, so the mist and the beds need no wire. Soil within 4 cells of the mist never dries and the crops beside a hot bed ripen a third sooner (Fertile 100 against 60). Anything that steps on a plate sets off the horn, and every grazer in 12 m leaves. Steady cost 2 units a minute for the clock.
*Engine, twenty plants each way:* hullgrain beside a hot bed ripened in 1.45 days, without one in 2.13; all misted soil still tilled after 3 days while a dry plot lost 25 of 25 cells to loam; a woolback put on the border plate set off the horn and ran.

### 7.4 The lift
*Wrenfold's first way up that is not a ladder, and its best way to lose a hat.*
**Needs:** 1 sulk spring, 1 gust vent per metre, and to stop it 1 lever and 2 sparkwire.
**Build:** 1. Sulk spring at the foot of the shaft. 2. Stack gust vents on it up to the floor you want. Within ten seconds they start blowing, bottom first. 3. Step in. 4. Walk off at the top. 5. Optional: lever and wire to the spring; lever down stops the lift.
**Expect:** *engine: eight vents carry the player 8 m in 1.5 s, leaving the top at 8 m/s (you bob a metre above the last vent), no damage.* Villagers get a second, stronger rule (Mass 20 and over); that one is not engine-tested. One unit per vent each time it starts or stops; riding is free.
**Why a sulk spring:** a twitch spring would be live while the lift runs, and you would be standing on it (rule 3).

### 7.5 The truth seat
*Wrenfold's lie detector. It used to toss a coin. Now it listens.*
**Needs:** 1 plank, 1 listening shell, 1 dawdle spring, 1 kick plate, 1 clapper bell.
**Build:** 1. Listening shell on a plank: on wood it hears nothing but a lie. 2. Dawdle spring beside the shell, kick plate on the spring: that is the seat. 3. Clapper bell on top of the shell.
**Expect:** when a villager within 16 m says something they know is not so, ws-mind fires the signal `lied`; the shell sparks, the bell rings once and the seat cocks for 5 to 10 seconds, throwing whoever is on it 3 m up about once a second. Bells, chimes and frightened herds do not set it off. *Engine: cocked 3 ticks after the lie, one ring, sitter thrown 3.0 m, seat cocked 136 ticks, refused 0; `bell_rung`, `herd_panic` and `feud_open` did nothing.* 7 units a lie.
**Mind:** it throws whoever is sitting, not whoever lied. Wrenfold considers this a fair hearing. The engine test fires the signal itself; ws-mind raising it is on the integration list.

### 7.6 The storm harvester
*Calls the storm at midnight, bottles it, and runs the village on it all next day.*
**Needs:** the battery of 6.6 with 6 spires and 8 crocks; 1 rain drum on any metal block; 1 day stone on a metal block; sparkwire.
**Build:** 1. The battery on a hill. 2. Well away, in ground of its own (another section: 32 m is always enough), the day stone on a metal seat wired to the rain drum on a metal seat. 3. In the morning rap the first crock, or let a second day stone on a plain seat close a spark gap against it.
**Expect:** at midnight the drum calls a 3-minute storm (*engine: storm 4 ticks after the spark; a second drum in the same section is refused*). Six spires over the funnel catch a strike about every 230 ticks (*engine: four crocks in 919 ticks*), so one storm fills eight crocks with time to spare, and eight crocks give 25 600 ticks: more than a whole day. 50 units a night for the drum, 2 per strike, 7 a minute while draining.

### 7.7 The knock-knock door
*Two stones, in the right order. The third stone is for people who guess.*
**Needs:** 3 knock stones, 4 twitch springs, 2 spark gaps, 2 latch pins, 1 pulse riser, 3 bar grates, 20 sparkwire.
**Build:**
```
stone A (0,0,0) - wire (1,0,0) - twitch (2,0,0), gap (2,1,0), pin (2,2,0)        cell 1: "A was knocked"
gap 1's wire (3,1,0) (4,1,0) - twitch (5,1,0) with a bar grate on it (5,2,0)     the valve
pulse riser (5,2,1) beside the grate - wire (6,2,1) - stone B (7,2,1)
riser's wire (5,3,1) (5,3,2) (5,3,3) - twitch (5,3,4), gap (5,4,4), pin (5,5,4)  cell 2: the door
gap 2's wire (6,4,4) (7,4,4) - twitch (8,4,4) with two bar grates on it          the door itself
stone D (0,2,2) - wire (1,2,0..4) (1,3..5,4) (2..4,5,4)                          touches both pins
```
**Expect:** A then B opens. B alone does nothing: its riser is shut by the slack grate. D forgets everything and shuts the door. *Engine, thirteen knocks in a row:* B shut, A shut, B open, D shut, B shut, A shut, D shut, B shut, A shut, A shut, B open, B open, D shut; refused 0. Wait a second and a half between knocks. About 8 units to open. Each further stone in the code is one more cell, valve and riser.

### 7.8 The shepherd's bedtime
*Every dusk the horn says the one thing a woolback fears and the pen happens to be the other way.*
**Needs:** 1 day stone on a plank, 2 keening forks on stone, 1 drover horn, 1 beat post on a plank, 2 twitch springs, bar grates for the pen gate and 1 for a valve, sparkwire.
**Build:** 1. Day stone on wood by the pen: it wakes for dusk, about a minute and a half. 2. Its wire to a twitch spring under the gate's bars: the gate stands open through dusk. 3. The same wire to a second twitch spring with a bar grate beside a beat post on wood. 4. The post's wire to a keening fork on stone. 5. On the far side of the pasture, a second fork on stone with a wire to the drover horn.
**Expect:** through dusk the post beats every 10 s, the forks carry each beat up to 16 m, the horn sounds, and every woolback within 12 m runs from it for 6 s (*engine: 4 m to 19 m in one blast*). When dusk ends the gate shuts on whoever is inside. About 4 units a blast, 36 an evening.
**Not engine-tested as a whole:** how many of the flock end up inside depends on where they were standing. Most nights, most of them.

### 7.9 The short shift
*One lever, three kegs, three bangs a few seconds apart, and the quarry is a room.*
**Needs:** 1 lever, 2 sparkwire, 1 flint snapper, slow match, thunder kegs.
**Build:** 1. Lever, wire, flint snapper. 2. Lay slow match from the top of the snapper to each keg: a cell of match is about 1.2 s. 3. Kegs 4 cells apart in the rock. 4. Throw the lever and walk away: 8 m is enough.
**Expect:** *engine: match alight 15 ticks after the lever, a keg ten cells away went 248 ticks later and cleared all 58 blocks of loam round it.* Each keg opens stone to 2 cells and soil to 5; a quarter of what it breaks drops.

### 7.10 The pantry alarm
*Rings once when the pie goes. It cannot say who.*
**Needs:** 1 tally tray, 1 block of loam, 4 sparkwire, 1 sulk spring, 1 spark gap, 1 clapper bell.
**Build:** 1. Tally tray on the shelf with loam beside it (soil teaches it food). 2. Two cells of wire to a sulk spring with a spark gap on it. 3. Two cells of wire from the gap to the clapper bell. 4. Put the pie in the tray.
**Expect:** while food lies in the tray the wire is live, the sulk spring holds its gap open and the bell is quiet. Take the food and the gap closes. *Engine: bell 42 ticks after the bread went, one ring.* It also rings once when you first build it, to show willing. Change the block beside the tray to guard fuel, metal, cloth, seed or treasure instead.

## 8. After 100 hours

- Nothing here spreads or breeds. Crops obey ordinary crowding and the drill's 0.05 per tick ceiling; bait creatures cost 8 units with a 600-tick section cooldown and the census.
- Every loop a player can close is edge-driven and costed: the worst machine possible costs its section 48 units a minute and then stalls.
- No counters are used, so nothing leaks into the counter table when a machine is dug up.
- 1 000 parts on the `Every` wheel cost about 10 evaluations a tick out of 8 000.
- No rule that listens for a signal emits one, except the siege loaf (`fling_call` -> `loaf_here`), which ends there: the signal graph has no cycle.
- `ember_pan_lit` (Heat 60) is deliberately not tagged `built` so that it passes `nothing_runs_away`; `frost_coil_cold` is Cold 50, under the 55 that would freeze water natively; `hot_bed_warm` carries Alive 4 so turf cannot take it.

## 9. Known gaps and requests (also in docs/INTEGRATION.md)

1. **An untouched valley tires its own plants.** Not machines, found by the control runs: 30 000 quiet ticks give 2727 refused effects and 5 runaways (`tall_grass`, `fern`, `glowcap`, `bramble`). Test `background_refusals_of_a_quiet_valley` prints it.
2. **The player has Mass 0** (F13), so kick plate and gust vent carry two rules split at Mass 20.
3. **`Touched` on cells for dropped items** would let kick plates, vents and a real conveyor move items; today only the fling arm can, and only siege loaves.
4. **Pitch on `Fx`** would give the music machine a scale.
5. **Cooldowns of cell rules per cell** would let seed drills drop their one-in-four chance.
6. **A per-section refused counter** would spare the tests their second world.
7. **Lies:** the truth seat listens for `SignalFired { signal: "lied" }`; ws-mind still has to raise it when a villager knowingly lies.
8. The seed drill names the three base field crops; a new crop needs a rule here.
9. Villagers do not know these blocks exist. The clapper bell does emit the village's own `bell_rung`.

## 10. Tuning

Beat periods: the four `Every` rules on `beat_post`. Crock life: `Every{200}` x 16. Dawdle hold: `Every{100}` and the `+2`. Strike rate: `chance` and `cooldown` on `storm_spire`. Throws: force is `Push` effects added up; with F13, 116 for a massless player is 3.1 m. After any change run the model, the ws-content test and the engine tests named at the top.
