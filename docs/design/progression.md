# Progression: survival feel and long-term depth

Player view first: the first minute is punchy digging with no pickup fiddling; the first hour is a legible metal ladder you can *see and hear* in the rock; the long game is tuning gear with properties from things you invented. Nothing here is keyed to a content id: tools, ores, food and creatures are `Props` rows plus shared formulas, so a fused or described material slots into every table below automatically.

All sim numbers are integers (ticks, milli-units). 20 ticks = 1 s. Assumed day = 24 000 ticks (20 min), dusk at tick 13 000.

## 1. Controls (all rebindable)
| Action | Key / mouse | Notes |
|---|---|---|
| Move / jump / sprint / crouch | WASD / Space / Shift or double-tap W / C | Sprinting into a 1-block ledge auto-vaults (no jump press, costs 2 stamina) |
| Dig or attack | LMB (hold) | Target is a creature within 3 m -> attack, else block within 5 m -> dig |
| Place or use | RMB (hold = repeat every 4 ticks) | Station/creature/villager under cursor -> use/talk; else place |
| Pick block / hotbar | MMB / 1-8, scroll | Pick pulls the block from bag to hotbar if owned |
| Bag + craft list / drop | E / Q (Shift+Q stack) | |
| Fuse / describe-talk / history book / map | F / T / H / M | Owned by ws-create, ws-mind, ws-law |
| Dodge-step / offhand guard | Alt + direction / hold RMB with shield | |
Trackpad: click = dig, two-finger click = place, two-finger scroll = hotbar. No action needs a third mouse button.

## 2. Digging and placing
```
eff      = tool.prop[class of block]   // class = whichever of Diggable/Choppable/Minable/Cuttable is highest on the block; 0 if tool lacks it
speed20  = 20 + eff                    // hand: 20
ticks    = 3 + hardness * 16 / speed20 // integer
if hardness > tool.Bite: ticks *= 4, no drop, crack overlay turns grey
if hardness == 100: unbreakable
```
| Example | hardness | tool | ticks | seconds |
|---|---|---|---|---|
| Soil by hand | 10 | hand (Bite 30) | 11 | 0.55 |
| Log by hand | 25 | hand | 23 | 1.15 |
| Stone by hand | 40 | hand | 140, no drop | 7.0 |
| Stone, chert pick | 40 | Minable 30 | 15 | 0.75 |
| Stone, harrow pick | 40 | Minable 80 | 9 | 0.45 |
| Harrow ore, bellmetal pick | 68 | Minable 60 | 16 | 0.80 |

Feel rules:
- Progress is stored on the one targeted block; it decays to 0 after 40 ticks untouched. 5 crack stages; a hit pulse every 4 ticks (particles in block colour, sound pitch rises with stage).
- On break: 4 debris shards, then the drop flies to the player if within 2.5 m (magnet, 6 ticks). Farther drops rest as an item entity for 6 000 ticks.
- Holding LMB chains to the next block with no delay. Holding RMB while moving lays a row.
- Placement ghost shows where the block lands; placing inside any creature/player box is refused with a soft tick sound.
- Felling: breaking a log with a tool whose Choppable > 0 also breaks connected logs above it (max 24, 2 per tick, top-down so it visibly topples). Emits one `TreeFelled{count}` event per tree.
- Wear: 1 use per block or hit, 2 if tool class does not match. `max_uses = Endurance * 10`. At 0 uses the tool becomes Worn (eff halved, Bite -20); it is never destroyed. Bench repair: 1 unit of its material restores 50%.

## 3. Inventory
- Hotbar 8, bag 32 (4x8), armor 4 (head, chest, legs, feet), offhand 1, trinket 2. Stack 99 for blocks/materials, 20 food, 1 tools/armor.
- `ItemStack { item: ItemId(u16), count: u8, wear: u16, tune: [PropTune; 2] }`, `PropTune { prop: u8, value: u8 }`.
- Shift-click moves between bag and open container; double-click gathers. Crates hold 32. Sort button orders by (category, ItemId).
- Craft list sits beside the bag: every recipe whose inputs you hold is lit; one click crafts, Shift-click crafts max. No grid shapes.
- Discovery: a recipe appears (greyed) once you have ever held one of each input kind; holding all lights it. Rubbings (section 12) reveal special recipes outright.

## 4. Materials and tiers
The ladder is Bite vs Hardness. Rock is readable: each ore has a visible or audible tell.
| Material | Bite | Eff | Edge | Endurance | Guard (full set) | Made at | Character |
|---|---|---|---|---|---|---|---|
| Hand | 30 | 0 | - | - | - | - | soil, sand, logs, leaves |
| Hide | - | - | - | 15 | 12 | hand | first armor |
| Chert (knapped stone) | 50 | 30 | 20 | 12 | - | hand | cheap, breaks fast |
| Russet (soft red metal) | 58 | 45 | 30 | 25 | 24 | Kiln | first metal |
| Bellmetal (3 russet + 1 wen) | 70 | 60 | 42 | 50 | 40 | Kiln alloy | rings when struck; workhorse |
| Harrow (dark heavy metal) | 88 | 80 | 58 | 90 | 60 | Forge | slow to swing (+2 ticks cooldown), toughest |
| Keening (singing crystal) | 98 | 100 | 70 | 60 | 50 | Resonator | fastest, brittle, 2 tuning slots |
Any item with `Workable > 0` is a material: tool props are read from the material's own Bite/Eff/Edge/Endurance/Guard, so player-made materials work with no new recipes.

Tool templates (`{M}` = material units, cost in ingots or knapped pieces):
| Template | Cost | Class prop set to Eff | Damage | Cooldown ticks | Notes |
|---|---|---|---|---|---|
| Pick | 3 M + 2 stick | Minable | 0.6x | 12 | |
| Axe | 3 M + 2 stick | Choppable | 1.2x | 16 | fells trees |
| Spade | 1 M + 2 stick | Diggable | 0.5x | 12 | |
| Sickle | 2 M + 1 stick | Cuttable | 0.7x | 10 | harvests 3x3 crops, shears wool |
| Hoe | 2 M + 2 stick | - | 0.4x | 12 | tills soil |
| Blade | 2 M + 1 stick | - | 1.0x | 10 | reach 3 m |
| Spear | 1 M + 2 stick + 1 cord | - | 0.9x | 14 | reach 4.5 m, throwable 20 m |
| Maul | 5 M + 2 stick | Minable at half | 1.5x | 22 | staggers 20 ticks |
| Armor head/chest/legs/feet | 4 / 7 / 6 / 3 M | - | - | - | Guard split 20/35/30/15 % |

## 5. Ores by depth (sea level 96, y 0..256)
| Block | Hardness | y range (peak) | Vein size | Veins per 32x32 column | Tell |
|---|---|---|---|---|---|
| Chert nodule | 30 | surface, riverbeds | 1-3 | 6 | pale pebbles on gravel |
| Clay | 12 | 88-100 near water | 6-12 | 2 | grey bank under reeds |
| Char seam (fuel) | 40 | 60-130 (100) | 8-16 | 3 | black band in cliffs |
| Russet ore | 48 | 64-120 (90) | 4-8 | 4 | green stain on exposed faces |
| Wen ore (pale, soft) | 55 | 40-90 (60) | 3-6 | 2 | always within 6 blocks of water or wet cave |
| Salt crystal | 35 | 50-96 under steppe/saltflat | 5-10 | 2 | white crust above |
| Lumen (glow crystal) | 45 | 20-70 cave ceilings | 2-5 | 2 | emits light 9 |
| Harrow ore | 68 | 12-48 (28) | 3-6 | 2 | compass needle swings toward it within 10 m |
| Quicksilt (liquid metal pool) | - | 8-32 cave floors | pool 4-12 | 0.5 | mirror surface, slow ripples |
| Keening shard | 85 | 4-20 (10) | 1-3 | 0.5 | hum audible within 12 m, louder closer |
| Rootstone | 100 | 0-3 | floor | - | unbreakable |
Plain stone hardness 40, deep slate (y < 48) 52. Vein placement is seeded per column: `rng(seed, col_x, col_z, ore_salt, i)`.

## 6. Stations and recipes
`Recipe { id, inputs: [(ItemOrTag, u8); <=4], station: StationKind, ticks: u16, fuel: u8, output: (ItemId, u8), known_by_default: bool }`
`StationKind = Hand | Bench | Hearth | Kiln | Forge | Loom | Resonator`. A station is a block with prop `Station = kind`; any block gaining that prop works.
Fuel units: plank 1, log 2, peat 4, char 8. Forge only accepts fuel with Heat >= 60 (char).
| Station | Recipe -> output | Ticks | Fuel |
|---|---|---|---|
| Hand | 1 log -> 4 plank; 1 plank -> 4 stick; 3 fiber -> 1 cord; 2 chert -> 1 knapped chert | 0 | - |
| Hand | 1 stick + 1 char or resin -> 4 torch; 5 stone + 3 stick -> Hearth; 4 plank + 2 knapped chert -> Bench | 0 | - |
| Hand | chert tool templates (section 4); 3 hide + 2 cord -> bedroll; hide armor (same costs in hide) | 0 | - |
| Bench | 8 plank -> crate; 12 stone + 4 clay -> Kiln; 6 plank + 4 cord -> Loom; 2 hide + 2 plank -> bellows | 20 | - |
| Bench | 2 cord + 1 hide -> sling; 3 stick + 2 cord -> bow; 1 knapped chert + 1 stick + 1 feather -> 8 arrow | 20 | - |
| Bench | 16 brick + 4 bellmetal + 1 bellows -> Forge; 8 harrow + 4 saltglass + 1 keening shard -> Resonator | 40 | - |
| Bench | all metal tool/armor templates; 5 plank + 1 ingot -> shield; repair | 20 | - |
| Hearth | raw food -> cooked (section 8); 1 log -> 1 char; 1 gourd -> 1 bowl | 100 | 1 |
| Kiln | 1 russet ore -> 1 russet; 1 wen ore -> 1 wen; 3 russet + 1 wen -> 4 bellmetal | 160 | 1 |
| Kiln | 1 clay -> 1 brick; 1 sand -> 1 clearpane; 1 salt crystal + 1 sand -> 1 saltglass | 160 | 1 |
| Forge | 2 harrow ore + 1 char -> 1 harrow; 1 harrow + 1 lumen -> 1 lantern core | 300 | 2 |
| Loom | 3 wool or 4 fiber -> 1 cloth; 4 cloth -> pack upgrade (+8 bag slots, max 2) | 60 | - |
| Resonator | 1 keening shard + 1 quicksilt -> 1 tuned keening (the keening material unit) | 400 | - |
| Resonator | Tune: keening item + donor item -> copies one donor prop at 50% value into a free tune slot; donor consumed | 400 | - |
Stations run in the sim with a queue of 4 jobs and keep working while the player is away (catch-up by elapsed ticks on chunk load).

## 7. Farming
- Tilling soil with a hoe gives it `Tilled`; `Fertility` starts 60. Moist if water within 4 blocks horizontally or rained on in the last 6 000 ticks.
- Growth check per crop every 200 ticks (staggered by position hash): advance one stage with chance `base * Fertility/60 * (1.5 if hive within 12 m) * (0 if light < 9 or not Moist)`.
- Harvest drops Fertility by 10 (floor 10). A fallow tile regains 5 per day; compost (4 plant scraps -> 1) restores 30. Planting a different crop than last time restores 10.
| Crop | Stages | Mean time to ripe | Yield | Regrows |
|---|---|---|---|---|
| Knobroot (tuber) | 4 | 2 days | 2-3 roots | no, replant one |
| Hullgrain | 5 | 3 days | 2-4 grain + 1 straw (fiber) | no |
| Duskberry bush | 4 | 4 days | 3-5 berries | every 1.5 days |
| Reed | 3 segments | 1 day each | fiber, needs adjacent water | from base |
| Bellgourd (vine) | 5 | 4 days | 1 gourd (bowl / water flask) | every 3 days |
- Unloaded farms catch up on load: `stages += elapsed / mean_ticks_per_stage`, capped at ripe. Deterministic, no simulation needed.
- Husbandry: Woolback and Fenhen follow held grain. Fed pair -> young after 1 day, cooldown 2 days, hard cap 12 of a species per 64x64 region (budget).

## 8. Food (eat time 24 ticks)
| Food | Fill | Extra |
|---|---|---|
| Duskberries | 6 | - |
| Raw knobroot / baked knobroot | 8 / 22 | - |
| Raw meat / cooked meat | 10 / 35 | raw: 20% Queasy (stamina regen halved 600 ticks) |
| Cooked driftfish / cooked egg | 25 / 15 | - |
| Flatbread (3 grain) | 30 | - |
| Honeycomb | 12 | stamina regen x1.5 for 1 200 ticks |
| Stew (meat + root + bowl) | 60 | Well-fed: +20 max health for 6 000 ticks |
| Travel cake (grain + berries + honeycomb) | 45 | stacks 20, never spoils |
No spoilage. Fill above 100 is wasted.

## 9. Health, fill, stamina
Stored as milli-units 0..100 000; UI shows 0..100.
| Vital | Rules |
|---|---|
| Health 100 | Regen +1 per 40 ticks when Fill >= 60 and no damage for 100 ticks. Fall: `(metres - 3.5) * 8`. Breath 300 ticks, then 5 per 20 ticks. |
| Fill 100 | Drain 4 milli/tick idle (empty in about 20.8 min), +6 while sprinting, +8 while regenerating health, +30 per block broken, +50 per attack. At 0: lose 1 health per 80 ticks down to 10 (lethal only on Harsh). |
| Stamina 100 | Sprint -8/s, swim -4/s, charged attack -15, dodge -20, guard block -damage/2. Regen +20/s after 20 idle ticks (half if Fill < 20). At 0: Winded 40 ticks, no sprint. |
Movement assumed: walk 4.3 m/s, sprint 6.0, crouch 1.5, swim 2.5, jump clears 1.25 m.

## 10. Combat and armor
```
raw   = (base + Edge * 2 / 5) * template_mult     // base 6 with a weapon; bare hand raw = 5
raw  *= 1.6 if charged (held >= 12 ticks)          // costs 15 stamina
raw  *= 2   if target is unaware (not in Chase/Attack/Flee)
final = max(1, raw * 60 / (60 + target.Guard))
```
| Weapon | chert | russet | bellmetal | harrow | keening |
|---|---|---|---|---|---|
| Blade raw | 14 | 18 | 22 | 29 | 34 |
Worked example: bellmetal blade, charged, on a Stonehusk (Guard 40): `22 * 1.6 = 35`, `35 * 60 / 100 = 21`. A wolf (dmg 12) biting a player in full russet (Guard 24): `12 * 60 / 84 = 8`.
- Hit: 10 ticks of invulnerability on the target, knockback 3 m/s away (maul 6). Creatures flash and flinch 4 ticks.
- Dodge-step: 3 m dash, ticks 2-7 are invulnerable. Guard: frontal 120 degrees takes 30% damage; raising the shield within 4 ticks of impact is a parry (attacker staggered 20 ticks, no stamina cost).
- Sling: raw 8, stone ammo, 30 m, 14-tick draw. Bow: raw `10 + arrowhead Edge * 3 / 10`, 16-tick draw, 50 m, arrows recoverable 70%.
- Armor wear: each piece loses 1 use per hit taken. Guard reduction: 12 -> 17%, 24 -> 29%, 40 -> 40%, 50 -> 45%, 60 -> 50%.

## 11. Death
1. Player drops to 0 health -> `PlayerDied { cause: EntityId | Fall | Drown | Starve, pos, tick }` event (ws-law reads it; the killer may become bolder or named).
2. Hotbar, equipped armor and trinkets stay with the player (each loses 10% wear). Bag contents go into a Cairn block at the death position (or nearest air above). Cairns never expire, are unbreakable by creatures, and show on the compass. Max 5 per player; the oldest spills as item entities when a 6th is made.
3. Respawn at last bedroll if its block still exists, else the valley start. Health 100, Fill 60, stamina 100, 60 ticks of invulnerability.
Sleeping in a bedroll at night skips to dawn (crops and stations catch up by elapsed ticks) and sets respawn.

## 12. Exploration rewards
| Find | Where | Spacing | Reward |
|---|---|---|---|
| Stranger's cairn | any surface | ~200 m | 2-4 items one tier above the biome's norm; 10% rubbing |
| Waystone | hilltops | ~400 m | touch to attune; travel between attuned stones costs 10 Fill |
| Sunken hull | shore, sea floor | ~600 m | russet/bellmetal goods, map shard |
| Old kiln-works | caves y 40-80 | ~500 m | 4-8 bellmetal, Forge rubbing |
| Lumen grotto | caves y 20-70 | ~350 m | lumen, Lanternmoths |
| Hermit tower | forest edge, crag | ~900 m | magician (ws-create/ws-mind), 1 rubbing for trade |
| Standing circle | steppe, fell | ~1 200 m | emits `PlaceDiscovered`; ws-law hook |
| Keening hollow | y 4-20 | ~800 m | 6-12 keening shards, guarded by 2 Stonehusks |
Four map shards combine into a chart that marks the nearest unvisited find of a chosen type.
Rubbings (9 special recipes): grapnel (pull to block within 16 m), ray-kite (glide, 1 m drop per 6 m), lantern (portable light 12), ore compass, bellows-pump (moves water 8 blocks), saddle, keening chime (Gloamers keep 10 m away), waystone key (travel is free), Resonator plan (alternative to finding the recipe by holding inputs).

## 13. Creatures at start (16)
Stats are Props: health = `Vitality * 2`, damage = `Might / 2`, speed m/s = `Speed / 10`. Behaviour is the shared state machine `Idle -> Wander -> (Graze | Stalk -> Chase -> Attack) -> Flee -> Return`, switched by Aggression, Fear, Pack, Nocturnal, Hunger. Quirks are Rules, not code.
| Species | HP | Dmg | Speed | Guard | Group | Where / when | Temper | Quirk | Drops |
|---|---|---|---|---|---|---|---|---|---|
| Woolback | 40 | 0 | 4.0 | 5 | 4-8 | meadow, steppe | flees | herd bolts together; shear every 2 days | 1-2 meat, 1 hide, 1-3 wool |
| Fenhen | 12 | 0 | 3.5 | 0 | 2-5 | fen, meadow | flees | lays egg every day in reeds | 1 meat, 1-2 feather |
| Longear | 8 | 0 | 7.5 | 0 | 1-3 | meadow, wood | flees at 10 m | raids ripe crops at dawn | 1 meat (small), 30% hide |
| Branchdeer | 45 | 6 | 7.0 | 5 | 2-4 | woods | flees; stag fights if cornered | sheds antler (tool handle +10% Endurance) | 2 meat, 1 hide, antler |
| Tusker | 60 | 14 | 5.5 | 15 | 1-3 | wood, fen | neutral; charges if you come within 4 m while it roots | digs up knobroot, uncovers chert | 2-3 meat, 1 hide, tusk |
| Driftfish | 6 | 0 | 3.0 | 0 | 3-9 | rivers, shore | flees | schools circle dropped crumbs | 1 fish |
| Shorepincher | 20 | 6 | 2.5 | 30 | 1-4 | shore, saltflat | neutral | carries one dropped item away to its burrow | shell (Guard trinket +4), 1 meat |
| Hum-bee | 4 | 2 | 5.0 | 0 | swarm 6 | meadow, wood, day | neutral; swarm if hive hit | hive speeds crops x1.5 within 12 m | honeycomb from hive |
| Wolf | 50 | 12 | 6.5 | 5 | 3-5 | wood, fell | hunts prey; hunts player at night if Hunger > 60 | circles, attacks from behind; flees at 30% HP | 1 hide, fang |
| Cragcat | 70 | 18 | 7.5 | 10 | 1 | highcrag | ambush | pounces from above only when unobserved (not in view cone) | 1 hide (fine), claw |
| Bogmaw | 90 | 22 | 2.0 land / 5.0 water | 20 | 1 | fen water | ambush | waits submerged; eyes glint at light 6+ | 2 hide (scaled), 3 meat |
| Gloamer | 30 | 10 | 5.0 | 0 | 2-4 | anywhere light <= 3 | hostile | cannot enter light >= 8; dissolves at dawn | gloam dust (dark dye, fuse reagent) |
| Burrowjaw | 80 | 16 | 3.0 (tunnels blocks hardness <= 30) | 15 | 1 | caves, y < 70 | hostile to noise | homes on the last block broken within 24 m; standing still 60 ticks loses it | jaw plate (maul Edge +5), 2 meat |
| Lanternmoth | 10 | 0 | 4.0 | 0 | 3-6 | caves | passive | drawn to torches and eats them (10 s each); drops lumen dust where it feeds | 1 lumen dust |
| Stonehusk | 160 | 28 | 2.5 | 40 | 1 | caves y < 48 | dormant | looks like a boulder; wakes when an ore within 3 blocks is mined; returns to sleep after 600 ticks | 2-4 harrow nuggets, husk core |
| Skyray | 120 | 0 | 9.0 (air) | 10 | 1-3 | sky over steppe, sea | passive | lands to drink at dusk; tame with 5 honeycomb + saddle to ride | none while tame; 3 hide (wing) |
Spawning: caps per 64x64 region x creature-density setting: grazers 12, predators 3, dark 8. Spawn only 24-96 m from the player; dark creatures need light <= 3. Despawn beyond 128 m unless named, tamed or referenced by a Law. All spawns draw from the region budget.

## 14. Biomes (12)
| Biome | Surface | Key resources | Creatures |
|---|---|---|---|
| Home valley (authored) | meadow, river, paleleaf copses | chert, clay, reed, knobroot | Woolback, Fenhen, Longear, Hum-bee |
| Paleleaf wood | tall pale-barked trees | logs, resin, duskberry | Branchdeer, Tusker, Wolf |
| Pinehold | dark conifers, needle floor | resin, char seams exposed | Wolf, Branchdeer |
| Fen | shallow water, reed beds, peat | peat, clay, wen | Fenhen, Bogmaw, Tusker |
| Dry steppe | grass, lone trees | hullgrain (wild), salt below | Woolback, Skyray, Longear |
| Saltflat | white crust, sparse dunes | salt, sand | Shorepincher, Skyray |
| Highcrag | bare cliffs to y 200 | russet (exposed), char | Cragcat |
| Snowfell | snow, ice lakes | harrow higher (y 30-70) | Wolf (white), Branchdeer |
| Shore | beaches, tide pools | sand, bellgourd, shells | Shorepincher, Driftfish |
| Open sea | deep water, kelp | sunken hulls | Driftfish, Skyray |
| Lumen grotto (cave) | glowing ceilings | lumen, wen | Lanternmoth |
| Keening hollows (deep cave) | black crystal halls | keening, quicksilt, harrow | Stonehusk, Burrowjaw |

## 15. Goals over time
| Time | The player should have | What gates it |
|---|---|---|
| 10 min | chert pick/axe/blade, Bench, Hearth, bedroll, cooked meal, lit shelter before first dusk (tick 13 000) | chert on the riverbed 20 m from spawn; trees within 15 m |
| 1 h | Kiln, russet tools, hide then partial russet armor, 16-tile farm, first cave, first waystone, crate storage | char + russet above y 64 |
| 5 h | bellmetal then Forge and full harrow kit, shield, bow, tamed Woolbacks, 3+ biomes, 4 waystones, first Stonehusk kill, 3 rubbings | wen near water; harrow below y 48 |
| 20 h | Resonator, keening tools with tuned props (including props from the player's own creations), Skyray mount, all 9 rubbings, a keening hollow cleared | keening y 4-20; quicksilt; saddle rubbing |
The endless tail is tuning: any prop from any item, including fused and described ones, can be copied onto keening gear, so the creation system is the endgame gear system.

## 16. Modes and difficulty
| | Survival | Peaceful | Creative |
|---|---|---|---|
| Vitals | all on | health on, Fill never drains below 60 | none; no damage |
| Creatures | as designed | all exist; Aggression toward the player is clamped to 0 (wolves still hunt Woolbacks, ecology and laws still diverge) | same as Peaceful |
| Digging | formula | formula | 2 ticks any block, ignores Bite; hardness 100 breakable |
| Inventory | normal | normal | palette of every block/item incl. runtime ones; infinite stacks |
| Movement | normal | normal | double-tap Space toggles flight (10 m/s, Shift 25) |
| Death | section 11 | section 11 | cannot die |
Difficulty (Survival): Gentle / Standard / Harsh = creature damage x0.5 / 1 / 1.5, Fill drain x0.5 / 1 / 1.25, starvation lethal only on Harsh, Harsh cairn limit 2. Mode and difficulty can change mid-game via a `SetMode` command.

## Interfaces assumed
- **ws-types Props indices (26 used):** Hardness, Diggable, Choppable, Minable, Cuttable, Workable, Bite, Edge, Endurance, Guard, Station, Fuel, Heat, Nourish, Luminous, Resonant, Tilled, Moist, Fertility, Growth, Vitality, Might, Speed, Aggression, Fear, Pack (plus Nocturnal, Hunger, Trust from the creature design).
- **ws-content:** RON files `items.ron`, `recipes.ron`, `creatures.ron`, `ores.ron`, `biomes.ron`, `loot.ron`; `ItemDef { id, name, props: Props, stack: u8, template: Option<ToolTemplate>, material: Option<ItemId> }`.
- **ws-sim Commands:** `DigStart{pos}`, `DigStop`, `Place{pos, face, slot}`, `Use{target}`, `Attack{entity, charged}`, `Craft{recipe, count, station: Option<Pos>}`, `MoveStack{from, to, count}`, `Eat{slot}`, `Dodge{dir}`, `Guard{on}`, `Sleep{pos}`, `SetMode{mode, difficulty}`.
- **ws-sim Events out (to ws-law/ws-mind):** `BlockBroken{pos, block, by}`, `TreeFelled{pos, count, by}`, `CreatureKilled{species, by, pos}`, `PlayerDied{cause, pos}`, `Crafted{recipe}`, `Harvested{crop, pos}`, `Tamed{entity}`, `PlaceDiscovered{kind, pos}`.
- **ws-gen:** `OreDef { block, y_min, y_max, y_peak, vein_min, vein_max, per_column_x100, host: BlockTag, near: Option<BlockTag> }`; structure placement by spacing in metres with seeded jitter.
- **ws-create:** owns craft execution and the Resonator Tune action; fusion/describe outputs must set Workable/Bite/Edge/Endurance/Guard if they are meant as materials.
- **ws-ui:** HUD shows 3 vitals, 8-slot hotbar, crack overlay, compass with cairn/waystone markers; bag + craft list panel.

## Open conflicts
1. Hotbar of 8 and list crafting (no grid) must match the UI/HUD design.
2. Player movement constants and the creature state machine may be defined differently by the sim/creature docs; this file only needs the listed props and states.
3. Props budget: 26+ of 64 indices are claimed here; other topics may need them. Station, Tilled and Growth could become block-state bits instead.
4. Auto-felling and Longear crop raids generate many events; ws-law must count `TreeFelled` once per tree, not per log.
5. Peaceful keeps predators alive (only player-targeting is off). If another doc removes hostile creatures in Peaceful, laws about wolves would not fire there.
6. Day length (24 000 ticks) and "sleep skips night" need agreement with weather/time and villager schedules.
7. Tuning copies arbitrary props onto gear; `limits` must cap tuned values (proposed: 50 max, 2 slots) and forbid spawn/spread props on items.
8. Station catch-up and crop catch-up need a per-section `last_simulated_tick` in the save format.

## Tests
1. Dig formula: for every (block, tool) pair in content, `ticks` matches the table in section 2 (stone/hand = 140 no drop, stone/chert pick = 15, harrow ore/bellmetal pick = 16).
2. Ladder is completable: a bot using only Bite-permitted blocks can reach each tier in order (chert -> russet -> bellmetal -> harrow -> keening); no recipe needs an item gated behind itself (graph is acyclic).
3. Ore reachability on the Classic seed: within 150 m of spawn there is chert on the surface, char and russet above y 64, and wen within 300 m; assert counts > 0 per ore in a 512x512 scan and y ranges are respected.
4. Ten-minute bot: scripted bot from spawn has chert pick, Bench, Hearth, bedroll and one cooked food before tick 12 000.
5. Vitals: an idle player goes from Fill 100 to 0 in 25 000 +/- 1 ticks; a 10 m fall deals 52 health; Fill 0 never reduces health below 10 on Standard.
6. Combat: the two worked examples in section 10 return 21 and 8; damage is never below 1; a second hit inside 10 ticks deals 0.
7. Death: after dying with a full inventory, hotbar + armor are retained, the cairn holds exactly the 32 bag stacks, and item count before = after.
8. Farming determinism: the same seed and command log gives identical crop stages at tick 100 000; unloading and reloading a farm for 48 000 ticks gives the same stages as keeping it loaded (within the catch-up rule).
9. Spawn caps: after 200 000 ticks of headless sim in one region, no species exceeds its cap and total creatures <= 23 x density.
10. Modes: in Peaceful a wolf within 5 m at night never enters Chase on the player for 2 000 ticks but still kills a Woolback; in Creative every block breaks in 2 ticks and vitals never change.
