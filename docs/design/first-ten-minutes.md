# First ten minutes: the Classic valley and opening

Scope: the authored Classic valley, second 0, hints, the <60 s surprise per first action, the ladder to the first law at 10:00, legibility, and rescue for bored or confused players.
Everything here is data (`classic_valley.ron`, `classic_opening.ron`); nothing is keyed to a content id in code (Decision 1). Works with no AI key.

## 1. Three rules the opening obeys
1. **Input is live at tick 0.** No cutscene, title card, modal, or locked camera. Ever.
2. **Omen → Echo → Law.** Every countable action feeds a `Pressure`. Pressure crosses three thresholds: an Omen (under 60 s, temporary), an Echo (3-6 min, a visible temporary pattern), a Law (lasting).
3. **The first law lands at first dusk.** Classic starts at sunrise; with the default 24000-tick day the sun sets at tick 12000 (10:00). That moment is "the Turning". Exactly one law ratifies there, chosen from what the player did. No law ratifies before it.

## 2. The valley map
Axes: +x east, +z south, north is -z, y up. Sea level 96. Walk 4.3 m/s, sprint 5.6 m/s, reach 4.5 m (assumed, see Interfaces).
Authored rect: x,z in [-256, 256) = 16x16 columns. A 48-block band outside it lerps height into procedural terrain. LOD beyond shows mountains through the Gap.

### 2.1 Height function (deterministic, no stored heightmap)
```
d      = distance from (x,z) to the river polyline
bank   = d < 2.5 ? -5 : lerp(-5, 0, smoothstep(2.5, 7, d))          // bed y94
rise   = min(50, 0.00045 * max(0, d-7)^2)
bumps  = sum over BUMPS of amp * exp(-r^2 / (2*sigma^2))
cliffS = 36 * smoothstep(80, 92, z)
ridgeN = 40 * smoothstep(-150, -200, z) * (1 - gap(x))               // gap(x) = exp(-(x-10)^2 / 400)
h(x,z) = floor(99 + bank + rise + bumps + cliffS + ridgeN + 1.5 * fbm2(x/24, z/24, CLASSIC_SEED))
```
River polyline (x,z): (-200,-96) (-120,-70) (-60,-48) (0,-36) (40,-30) (80,-6) (92,20). Width 7. Water surface y97 for x < 2, y96 for x >= 2 (a one-block weir at x=2: constant sound source).
BUMPS (x, z, amp, sigma): knoll (0,0,8.6,7); stones hill (70,-110,26,26); crag (-64,-118,24,13); wood rise (-130,30,4,40); lake basin (120,36,-9,24).

### 2.2 Landmarks
| id | Name | Anchor (x,z) | Ground y | Contents | Dist | Bearing from north | In frame at s0 |
|---|---|---|---|---|---|---|---|
| `knoll` | Waking Knoll | (0,0) | 108 | bare grass top r9; fingerpost at (-3,-2) with 3 carved arms (house, tree, ring of dots) | 0 | - | yes |
| `first_alder` | First Alder | (3,-4) | 107 | one 6-log tree, the only tree inside 12 m | 5 | 37° E | yes, right of centre |
| `copse` | Knoll Copse | (14,10) | 104 | 11 trees r8, 3 saplings, berry bush | 17 | behind right | no |
| `pen` | Grazer pen | (-14,-12) | 103 | 5 grazers, low fence with open gate | 18 | 49° W | edge |
| `farm` | Low Field | (-24,-24) | 100 | 20x14 crop field, scarecrow at centre, barn at (-38,-28), farmer | 34 | 45° W | yes, left |
| `fisher_rock` | Fisher's rock | (8,-32) | 98 | villager with tag `Greeter`, rod, basket | 33 | 14° E | yes |
| `bridge` | Plank bridge | (0,-36) | 99 | 2 wide, spans z -32..-40; weir just downstream | 36 | 0° | yes, centre |
| `village` | Brindle | (0,-78) | 100 | green + well; 9 houses in ring r18; bell tower at (0,-90), top y116; 12 villagers | 78 | 0° | yes, centre |
| `stones` | The Count | (70,-110) | 128 | 7 standing stones, ring r6, each 4 tall; flat altar slab | 130 | 32° E | yes, right skyline |
| `hut` | Magician's hut | (-64,-118) | 125 | crooked hut on crag, one rock floating 3 m above the roof, coloured smoke plume to y160 | 134 | 28° W | yes, left skyline |
| `old_arch` | Old arch | (58,-22) | 99 | ruined stone bridge, 2-block gap (jumpable) | 62 | 69° E | no |
| `lake` | Glasswater | (120,36) | 96 | ellipse 42x30; islet at (128,40) with one dead tree; reeds; fish | 85 to shore | ESE | no |
| `wolf_wood` | Wolf Wood | (-130,30) | 103 | dark conifers r55, nearest edge (-78,18); den at (-150,40); 2 packs of 3 | 80 to edge | W | no (heard) |
| `cave` | The Yawn | (18,88) | 102 | mouth 5 wide x 4 high in the south cliff, facing north; 60 m tunnel to a glow-fungus chamber with the first ore | 90 | S | no (behind) |
| `stepping` | Stepping stones | (-60,-48) | 97 | 5 stones across the river: the route to the hut | 77 | NW | no |
| `gap` | The Gap | (10,-200) | 110 | notch in the north ridge; the way out of the valley | 200 | 3° E | yes, far |

Every heading from spawn reaches a landmark in under 45 s of walking. Paths (trodden-earth blocks, 2 wide): knoll → bridge → village green; green → stones; green → stepping → hut; knoll → farm; knoll → cave.

### 2.3 Sight lines (enforced by test)
`SightLine { from: eye(0,110.6,0), to, }` must be voxel-clear at generation: bell tower top (0,116,-90); stone tops (70,132,-110); floating rock (-64,137,-118); Greeter head (8,100,-32); First Alder trunk (3,109,-4). Generation rule: no tree, roof or bump above y106 inside a 10° wedge around each line.

## 3. Second 0
Spawn: feet at (0.5, 109.0, 0.5), yaw facing north, pitch -6°. World time = sunrise. Sun low in the east (right of frame): warm rake light, long shadows pointing left, stones rim-lit.

Frame, front to back: grass knoll edge, First Alder close right, two fowl pecking at (-5,-9) and (7,-11), river and bridge, the Greeter fishing, Brindle with its bell tower dead centre, hut and plume on the left skyline, stones on the right skyline, the Gap far behind.

HUD: centre dot, 9-slot hotbar. No health bar until first damage, no text. Hotbar (Classic default): 1 empty hand, 2 plank x16, 3 torch x4, 4 bread x3, 5 seedling x2, 9 History book. History page 1 already reads: "Day 1, dawn. You woke on the knoll. Nothing has changed yet."

Opening script (rules with trigger `WorldAge(tick)`, budget 1 each):
| Tick | Time | Event | Why |
|---|---|---|---|
| 0-24 | 0-1.2 s | eyelid-style fade from black; river, weir and dawn birds audible | world feels alive before it is visible |
| 30 | 1.5 s | one bell stroke from the tower (positional) | ear points at the village |
| 40 | 2 s | Greeter casts his line | motion in centre frame |
| 100 | 5 s | Greeter turns, waves once | "that one can be talked to" |
| 160 | 8 s | wolf howl from the west; both fowl and all grazers look west for 1 s | announces the wood without showing it |
| 240 | 12 s | hut puffs one violet smoke ring; the floating rock bobs | announces magic |
| 400 | 20 s | if the player has moved < 2 m: Greeter walks to the knoll (arrives about tick 560) | the world comes to you |

## 4. Teaching controls
No tutorial screen. Three layers:
1. **The world asks.** Tree in reach, villager waving, bridge ahead, fingerpost arms.
2. **Ghost hints.** One line above the hotbar, 60% opacity, a key glyph plus at most 3 words, 0.3 s fade. Never pauses, never modal.
3. **The book.** Last page "Things you have done" lists verbs as they are first used; undiscovered verbs show as blank lines (count visible, names hidden).

```
Hint { id, glyph, text, when: HintCond, after_ticks: u16, done_when: InputEvent, done_count: 2, max_shows: 2, priority: u8 }
```
At most 1 hint on screen; 100-tick gap between hints; a hint is retired per **profile** (not per world) once `done_count` is met, so returning players see none. Hints are UI state, not sim state. Setting: Hints on / minimal (first three only) / off.

| id | Glyph + text | Shown when | Retired by |
|---|---|---|---|
| `move` | W A S D | 60 ticks with no move input | 2 s of movement |
| `jump` | Space | pushing into a 1-block step for 10 ticks | 2 jumps |
| `dig` | hold left click | crosshair on a block in reach for 30 ticks, never dug | 2 blocks broken |
| `place` | right click | placeable in hand, crosshair on a block for 40 ticks | 2 blocks placed |
| `talk` | T talk | villager within 4 m and facing the player | 2 conversations opened |
| `slots` | 1-9 | first item picked up | 2 slot changes |
| `craft` | E | inventory holds >= 4 logs or >= 8 of any block | inventory opened twice |
| `book` | B | first Omen recorded (slot 9 glows too) | book opened twice |
| `fuse` | F fuse | holding a block while a different block type is in the other hand slot or in reach | 1 fusion |
| `describe` | G describe | first Echo recorded, or standing within 8 m of the hut | 1 description |
| `sprint` | Shift | 200 m walked without sprinting | 3 s sprinting |

## 5. First surprise under 60 s
Each row is a one-shot rule (`budget: 1`, condition `WorldAge < 3600`). Each Omen writes a "Sign" line in the book, which triggers the `book` hint.

| First action | Omen trigger | What happens (within 3 s unless noted) | Latest tick |
|---|---|---|---|
| Punch a tree | first hit on a `Woody` block | trunk shudders, leaves fall, 3 birds burst out | hit 1 |
| Chop a log | first log broken | a rustle travels outward through every tree within 24 m as a visible wave; leaves on the nearest 3 trees pale one shade for 60 s | ~100 |
| Dig ground | 4th soil block broken | the hole exhales warm motes; pale rootlings on the hole walls twitch toward the light; one grub pops out and a fowl runs over and eats it | ~80 |
| Talk | first utterance to any villager | the villager repeats one word of it aloud to the next villager; a speech glyph visibly hops between heads; the player gets an epithet from their first act ("Tree-Striker", "the Quiet One") | talk + 200 |
| Kill a creature | first kill | every member of that species within 24 m freezes and stares; one "witness" follows at 12 m for 60 s; any villager in sight gasps | kill 1 |
| Hit a villager | first hit | villager yelps, bell rings 3 fast strokes, every door in Brindle shuts audibly, shutters close | hit 1 |
| Wander | cross the 28 m ring around spawn | sector encounter (table below); also grass walked 3 times becomes `Trodden` | ~140 |
| Stand still | 400 ticks without input | a moth lands on the held hand; at 700 a ring of small flowers opens r2 around the feet; at ~560 the Greeter arrives and asks "Are you a statue?" | 400 |
| Place a block | first block placed | the nearest villager (Greeter if < 60 m) walks over, studies it, and places one matching block beside it | place + 300 |
| Place a torch | first light placed | moths gather; nearby flowers turn to face it | place + 60 |
| Eat bread | first eat | crumbs fall; both fowl sprint over and follow the player for 30 s | eat 1 |
| Drop an item | first drop | a fowl picks it up and carries it to the Greeter, who examines it | drop + 200 |
| Swim | first 2 s in water | fish scatter in a ring, then school up and trail the player | 40 in water |
| Open the book | first open | page 1 ink is still wet and finishes writing itself as the player reads | open 1 |
| Fuse / describe | first use | the "forming" animation; the result's first instance appears where the player stands and the nearest creature reacts to it | per ws-create |

Sector encounters at the 28 m ring (heading from spawn, first sector crossed wins):
| Sector | Encounter |
|---|---|
| N | the Greeter hooks something that pulls back, drags him 2 blocks, and the rod swims off upstream |
| NE | a stone drops off the Old arch side of the bank, revealing a nest with a glowing egg |
| E | reed birds lift off and fly as a line toward the lake |
| SE | one copse tree drops all its fruit at once as the player passes under |
| S | the Yawn breathes cold fog; the player's footsteps echo back with one extra step |
| SW | a boulder slowly rotates to keep facing the player |
| W | eyes glint at the wood edge; the penned grazers bunch against the far fence |
| NW | the scarecrow turns its head to follow; the farmer says "It never did that before." |

## 6. The ladder to the first law
```
OpeningLadder { pressure: Pressure, omen_at: u32, echo_at: u32, law_at: u32, law: LawId, priority: u8 }
score = pressure_value / law_at
```
| Pressure | Counts | Omen | Echo | Law | Echo (temporary, 5 min) | Law ratified at the Turning |
|---|---|---|---|---|---|---|
| `TreesFelled` | logs broken | 1 | 8 | 20 | saplings within 5 m duck into the ground as the player nears | `flinching_wood`: `Woody` blocks within 10 m of the player gain +40 hardness and shed leaves; saplings spread only where player traffic is low |
| `EarthDug` | soil/stone broken | 4 | 40 | 120 | grubs surface from fresh holes; 2 birds start following | `stirred_earth`: dug soil spawns grubs (budgeted); a flock follows the digger; soil within 3 m of holes gains fertility |
| `WordsSpoken` | utterances; a claim believed by a villager counts 3 | 1 | 6 | 15 | a villager the player never met greets them by epithet and repeats a claim | belief law generated from the strongest claim; with no claim, `word_travels`: gossip reaches all of Brindle in 60 s |
| `Kills` | creatures killed; a wolf counts 3 | 1 | 4 | 9 | that species' flee radius doubles; carcasses draw wolves out by day | wolves >= 3 killed: `night_hunters`; otherwise `prey_remembers` |
| `VillagerHarm` | hits; a death counts 6 | 1 | 3 | 6 | children run on sight; a watcher stands on the bell tower | `bolted_doors`: villagers flee and lock up on sight, trade refused, a watch is posted |
| `Wander` | metres walked / 100 + 3 per landmark reached | 1 | 9 | 20 | grazers and one villager start using the player's trodden trail | `desire_paths`: trodden trails harden into paths, attract traffic, and extend themselves |
| `BlocksPlaced` | blocks placed | 1 | 24 | 64 | villagers place copies of the player's most-used block around the green | `builders_fashion`: villagers build with the player's most-placed block and copy their tallest column height |
| `Creations` | fusions + descriptions; a creation with >= 16 live instances counts 3 | 1 | 2 | 4 | the creation's second instance appears without the player | `it_spreads`: the creation gets its own spawn rule and a place in the food web |
| `Idle` | ticks without input / 400 | 1 | 6 | 18 | moss creeps over blocks next to the player; a villager leaves bread at their feet | `unwatched_grows`: growth x2 wherever the player has not been for 5 min; villagers start one project on their own; wolves range 30 m wider each night |

Thresholds scale by `1 / change_speed` (world option). Creative mode multiplies `EarthDug` and `BlocksPlaced` thresholds by 4. Peaceful mode removes `Kills` and `VillagerHarm` rows.

### 6.1 State machine
```
Quiet --pressure>=omen_at--> Omen --pressure>=echo_at--> Echo --pressure>=law_at--> Gathering --tick==12000--> Law
Echo --no increase for 2400 ticks--> Omen   (the echo effect is withdrawn; a book line says it faded)
```
`Gathering` (law threshold reached early): the Echo effect doubles in radius, villagers talk about it unprompted, and the book shows the forming page. Nothing lasting yet.

### 6.2 The Turning (tick 12000)
| Tick | Event |
|---|---|
| 9600 | book adds a "Forming" page for the leading pressure: its title and an ink drawing that fills in with `score` |
| 11400 | sun touches the west ridge; sky warms |
| 11900 | all bird audio ducks out for 1 s |
| 12000 | one low bell stroke. Selection: highest `score`, ties by `priority`. `score >= 1` → law at strength 100; `0.4 <= score < 1` → same law at strength 50 ("faint"); all scores < 0.4 → `unwatched_grows` |
| 12000-12200 | a ring ripple starts at the **cause centroid** (mean position of the counted actions) and crosses the terrain at 40 m/s; things the law affects change as the ring passes them |
| 12040 | book slot glows; one-line toast for 4 s: "A law has settled: <name>. (B)" |

Other pressures with `score >= 1` stay queued for ws-law's normal ratification after the first Turning.

## 7. Eight players, beat by beat
| Player | 0:00-1:00 | 1:00-3:00 | 3:00-6:00 | 6:00-9:30 | 10:00 |
|---|---|---|---|---|---|
| Chopper | hits First Alder at 0:04 (shudder, birds); first log 0:10 (rustle wave); `dig` hint retired | fells the alder, moves to the copse; log 8 at about 1:40: saplings duck. `craft` hint | Greeter: "The copse has gone quiet since you came." Makes planks; trees near the player look paler | log 20 about 6:30: Gathering; leaves fall when the player walks by; Forming page at 8:00 | ripple from the copse; `flinching_wood` |
| Digger | digs at feet; 4th block 0:06: breathing hole, grub, fowl | tunnels down; block 40 at about 1:30: grubs everywhere, 2 birds follow overhead | if stuck in the pit, rootstair rescue; finds stone; birds wait at the hole mouth | block 120 about 5:00: Gathering; flock of 6; crops near holes are visibly taller | ripple from the pit; `stirred_earth` |
| Talker | runs to the Greeter 0:08; first line 0:15; word hops to the farmer; gets an epithet | crosses to Brindle; tells 3 villagers the moon is a god; claim hops head to head | a stranger greets them by epithet and repeats the claim (Echo); villagers argue on the green | 5 believers; two walk to the stones and leave an offering; Forming page | as the moon rises, believers stand at the stones; belief law |
| Hunter | kills a fowl 0:06: the other stares and follows; Greeter gasps | kills grazers in the pen; kill 4: herd bolts through the gate; farmer shouts | carcasses pull 2 wolves out of the wood by day; kills one (counts 3) | kill score passes 9; survivors watch from the wood edge; no grazer lets the player within 20 m | `prey_remembers`, or `night_hunters` if 3 wolves died; first night starts now |
| Wanderer | walks off; sector encounter by 0:07; reaches Brindle 0:20 | stones 1:10, lake 2:00; trodden trail visible behind them | score 9 at about 3:30: grazers walk the trail; cave, wood edge (eyes) | hut at 7:00: magician mishap up close; `describe` hint; score 20 at about 7:30 | ripple runs along their whole route; `desire_paths` |
| Watcher | does nothing; moth 0:20; Greeter arrives 0:28; flowers 0:35 | Greeter sits and fishes beside them; bread left at their feet; moss on the fingerpost | villagers pass and nod; the grass around is knee high; nudges N1-N3 fire (section 9) | a child copies the pose; score passes 18 at 6:00 if fully idle | ripple from the knoll; `unwatched_grows`; village starts a bridge to the lake |
| Builder | places a plank 0:05; Greeter adds one beside it 0:20 | chops for more (minor tree pressure); builds a tower | block 24 at about 3:00: plank stacks appear around the green | block 64 about 6:00: a villager measures the tower with outstretched arms; Forming page | `builders_fashion`; by morning one house has a plank tower |
| Tinkerer | presses F or G early; first creation forms by 0:30; a fowl inspects it | second creation; one copy appears without them (Echo) | walks to the hut; the magician renames their creation wrongly and it sticks | creation 4, or 16 instances alive: Gathering; grazers eat or avoid it | `it_spreads`; the thing is in the food web |

Mixed play: only the top `score` ratifies at 10:00; a player who did a little of everything gets a faint law for their strongest habit.

## 8. Making cause and effect legible
1. **Same place, same second.** Every counted action emits a small spark and a soft tone at the action position. Pitch = `220 Hz * 2^(min(score,1))`: the player hears pressure rise an octave on the way to a law.
2. **Witnesses.** Each Omen/Echo has at least one creature or villager that turns its head to the player first, then reacts. The reaction always follows the look by 10-20 ticks.
3. **The ripple.** Echoes and Laws always start as a ring from the cause centroid. If the centroid is off screen, a 1.5 s line of motes runs from the player toward it.
4. **Villagers say it.** After any Echo, the next villager spoken to opens with a line built from the cause record: "You have cut {count} of the alders. They lean away now."
5. **The book.** One entry per stage:
```
HistoryEntry { tick, stage: Sign|Pattern|Forming|Law, title, what_changed, because: Cause, strength: u8, status }
Cause { actor: ActorId, pressure: Pressure, count: u32, centroid: IVec3, first_tick, last_tick }
```
   Rendered as: "Dusk, Day 1. **The Flinching Wood.** Trees near you harden and shed. Because you felled 23 trees by the knoll between dawn and dusk." Buttons on Law pages: Revert, Lock. Sign and Pattern entries are greyed when they fade.
6. **One stage vocabulary** used in book, toasts and villager lines: a sign, a pattern, a law.
7. **Nothing lasting without a book entry**, and no entry without a `Cause`. Enforced by test.

## 9. Bored or confused players
All detectors run in the sim from player state (deterministic). Responses are rules with budgets.

Boredom: `ticks_since_novelty` resets on any Omen, Echo, new landmark, new verb, or conversation. Nudges fire in order, at most one per 1500 ticks, max 4 in the first 10 minutes:
| Nudge | At `ticks_since_novelty` | Event |
|---|---|---|
| N1 | 1500 | directional sound from the nearest unvisited landmark (howl, bell, cave moan), and nearby creatures look that way |
| N2 | 3000 | the Greeter (or nearest villager) walks up and hands over an item that suggests a verb: an axe head, a seed, a strange fused block |
| N3 | 4500 | magician mishap: the hut's plume turns the wrong colour and it rains petals or small fish on a spot 40 m ahead of the player's facing |
| N4 | 6000 | a fowl drops a glowing egg at the player's feet; fusing or placing it is the obvious next act |

Confusion:
| Signal | Threshold | Response |
|---|---|---|
| inventory opened and closed with no action | 3 times in 400 ticks | `craft` hint re-shown once with one craftable recipe outlined |
| clicking at nothing in reach | 10 clicks in 200 ticks | crosshair shows a reach ring for 5 s |
| pushing into a wall | 60 ticks | `jump` hint; if the wall is > 1 high, `dig` hint |
| stuck in a pit: feet below entry height by >= 3, 5 jumps, no gain | 400 ticks | rule `rootstair`: roots grow a 1-block stair up the nearest wall over 3 s (budget 3 per day) |
| in water without reaching land | 300 ticks | current pushes toward the nearest bank; fish school toward it |
| lost: > 150 m from every landmark, or night and > 60 m from light | 1200 ticks | bell rings; the tower lights a lamp; the fingerpost arm motif appears as motes pointing home |
| death | - | wake on the knoll at the next tick, items kept in the first 10 minutes; book: "You fell at {place}. The valley went on." |
| no input at all | 400 ticks | this is the Watcher path, not an error |

## 10. Cost
Opening script: 7 timed rules. Ladder: 9 integer counters updated on events, compared on change. Detectors: 6 counters per tick. Target < 0.05 ms per tick total. Ripple is a shader ring (centre, radius uniform) plus at most 8 section remeshes per second as it passes. Leaf paling is a palette tint, not a remesh.

## Interfaces (assumed)
- **ws-gen**: `ValleySpec { rect, river: Vec<IVec2>, bumps: Vec<Bump>, landmarks: Vec<Landmark { id, anchor: IVec3, stamp: StructureId }>, sight_lines: Vec<SightLine>, paths }` loaded from `classic_valley.ron`; `fn height(x, z) -> i32` as in 2.1.
- **ws-sim**: triggers `WorldAge(tick)`, `PlayerIdle(ticks)`, `PlayerEnterRing { centre, radius }`, `PressureReached { pressure, value }`; props `Woody`, `Soil`, `Trodden`, `Placeable`; constants walk 4.3, sprint 5.6, reach 4.5, hand dig times log 1.6 s and soil 0.5 s; world time starts at sunrise, sunset at +12000 ticks with the default day.
- **ws-law**: `Pressure` enum and per-actor counters with `centroid`; `OpeningLadder`; `ratify(LawId, strength, Cause)`; `HistoryEntry`, `Cause` as in section 8; statuses Active/Locked/Reverted. Laws named in section 6 are defined there as Rule sets.
- **ws-mind**: villager tag `Greeter`; `say(villager, LineTemplate, Cause)`; `gossip_hop(from, to, token)` event the renderer can draw; `epithet(player)`; claims with a believer count.
- **ws-create**: fusion and describe each emit `CreationMade { id, pos }`; live instance count per creation.
- **ws-ui**: `Hint` table, hotbar, book pages (Sign, Pattern, Forming, Law, "Things you have done"), 4 s toast, profile store for retired hints.
- **ws-audio**: positional one-shots (bell, howl, weir loop), action tone with pitch parameter, 1 s bird duck.
- **ws-render**: ring ripple uniform, mote line, palette tint per block prop.

## Open conflicts
1. **First law only at dusk** may clash with ws-law ratifying continuously. Proposal: ws-law holds all ratification until tick 12000 in Classic, then runs normally.
2. **Day length option.** The Turning is on the tick clock. If day length is not 24000, dusk and the Turning drift apart; then the ripple and bell play without the sunset.
3. **Starting items** (planks, torches, bread, seedlings, book) versus the player-customization design. The Builder path needs at least one placeable at spawn.
4. **Talk input.** I assume `T` opens dialogue with typed text plus fallback chips; claims must be parseable with no AI key.
5. **Authored one-shots versus Decision 1.** The Greeter, scarecrow and boulder are targeted by tags and props in rules, not by ids in code; ws-sim needs a `Tag` condition.
6. **Creature names** (`fowl`, `grazer`, `grub`, `moth`) are placeholders for the creature roster.
7. **Items kept on death** in the first 10 minutes may conflict with survival difficulty rules.
8. **Epithets and villager lines** need a template system from ws-mind that works without AI.

## Tests
1. **Valley hash.** Generate the authored rect twice and on two threads; column hashes match each other and a pinned constant.
2. **Landmarks.** For each row in 2.2 the anchor block has the expected tag; spawn block is solid with 2 air blocks above.
3. **Sight lines.** Voxel raymarch from the spawn eye to each `SightLine.to` hits nothing.
4. **Reachability.** A walk-only pathfind (step <= 1, no swimming) from spawn reaches every landmark; path length / 4.3 is under 60 s for all but `gap`.
5. **Omens.** For each row in section 5, a bot that performs only that action records a Sign entry by tick 1200.
6. **Personas.** Eight scripted bots (section 7): zero laws at tick 11999; exactly one Active law at tick 12040, with the expected `LawId` and a `Cause` whose pressure matches.
7. **Null input.** A bot that sends nothing gets a Sign by tick 400 and `unwatched_grows` at 12000.
8. **Hints.** UI test: `move` shows after 60 idle ticks; never more than one hint visible; a retired hint never shows again in a new world on the same profile.
9. **Rescue.** A bot placed in a 3-deep pit that jumps repeatedly is out within 600 ticks.
10. **Replay.** Replaying any persona's command log gives the same state hash at tick 12040; opening systems cost < 0.05 ms per tick averaged over the run.
