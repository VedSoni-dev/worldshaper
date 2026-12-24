# Geology: rocks, soils, sands, ices, crystals, ores

Files: `crates/ws-content/content/{blocks,ores,items,recipes}/geology.ron`.
86 blocks (60 natural, 21 ore blocks, 5 built), 88 vein entries, 27 items, 33 recipes. Zero errors of its own in `scripts/cargo-lock.sh test --release -p ws-content`; all 18 ws-gen tests still pass with the veins in.

## How it is placed
Everything natural arrives through `ores/geology.ron` (I own no biome file). A vein is a clump of at most 13 blocks across, so "rocks" are pockets and seams, not layers. Non-solid crystals (larkspar, wellspar, needlespar, brine bloom, cinder rose, hoar bloom) replace a host cell and sit in a little pocket. Water is a legal host: driftstone rafts, old ice and candle ice are written into the top water cell (y 95).
Hazards (blastrock, hangrock, sinksand, needlespar, sparkpyre, clatter scree, gall ore) never list `home_valley`. Many entries list biomes from `biomes/wild.ron`; if one of those keys is renamed the ore test fails with the name.

## What each thing is for
| Thing | Tell | Behaviour (props or rule) |
|---|---|---|
| driftstone | pored grey | Loose 60 + Buoyant 90: floats on water, makes rafts and causeways |
| organ basalt | hexagon tiles | rings when struck, Armor 50, Loud 70 floor |
| kilnrock / warm kilnrock | red veins, glows when warm | Flammable 4: a striker or a fire warms it; warm form has Heat 38 for about 11 minutes (15 % per random tick), melts snow and frostloam, burns planks beside it, no touch damage. Heat cannot keep itself going: warm lights cold with 1.5 % against 15 % cooling |
| soaprock | pale green | Slick 70 that never melts, hand-carved |
| weepstone | dark streaks, drips | Wet 60: waters crops within 4, puts out fire, freezes emberflow, feeds moss |
| gripstone | rough cracks | Climbable 60 |
| springstone | rings | Bouncy 85 |
| stormvein | copper thread | Conductive 95: a 19-cell wire, lies in flat seams |
| wakestone | lights underfoot | a touched block glows about 7 minutes: a trail of where things walked |
| lickstone | pink strata | Charm 40 + Edible: herds gather; 3 salt |
| bonebed | bone speckle | bone, and the only world source of fang, tusk, claw, jaw plate, map shard without a kill |
| sparkpyre | brassy facets | 35 % per hit to light a flammable neighbour |
| mutestone | flat, silent | tags `null` and `stable`: magic fails on it, safer casting above it |
| crispshale / fatshale | strata | Brittle 75 breaks under a jump; fatshale is fuel rock that burns into crispshale |
| hangrock | heavy cracks | Loose 90, Mass 85: drops when undermined (17 damage) |
| flutestone | wind holes | whistles in rain, howls in storm |
| ventstone | steam puffs | launches whatever steps on it (Push Up 80, 3 s cooldown) |
| noonstone | pale by day | underground clock: switches at dusk and dawn |
| marl, hardpan, ochre, frostloam, pitchseep, white clay, barrow earth, bog russet | | Fertile 80 neighbour boost; kills adjacent plants; 4 dye; needs a pick until thawed; sticky fuel that drops pitch; porcelain; bones and Dread; 3 make a russet bar |
| singing sand, sinksand, ironsand, starsand | hum, too smooth, black, glow | Loud 80; Solid 30 + Sticky 55; 4 % harrow nugget; Glow 20 |
| old ice, candle ice, firn, fogice, aurora ice | | never melts by a hearth, Slick 95; breaks under a jump; soft landing; Cold 50 puts out fire and vanishes near heat; Glow 45 |
| moonpearl, larkspar, gloomeye, wellspar | | Sacred 40 + Glow + Cold (fits moon laws); Charm 70; Dread 60; Magic 75 (3.75 sway per second) |
| rain geode | sloshes | use it: 3000 ticks of rain, consumed |
| stingspar | sparks | Charged 30: a permanent charge source for wires |
| skyroot | glass root | Conductive 90, takes lightning above y 100 |
| brine bloom, cinder rose, hoar bloom | | living crystals: spread sparsely near water / near Heat 60 / on ice at night; give salt, forge fuel, hoar dust |
| balmwater | pale green spring | liquid, Healing 10 (1 HP per second), bucketable |

## Ores and tiers
Ore Hard decides the pick; the refined material never passes the ladder metal of the next tier, so nothing skips a tier.
| Ore (Hard) | Gives | Use |
|---|---|---|
| blastrock 42 | blast charge | Explosive 72 raw (2-block stone crater), 84 as a charge (3 blocks). Goes off the moment it burns or is charged: set it off by wire |
| wardsalt 34 | wardsalt pinch -> line | `dark` and `undead` creatures that touch it are hurt, pushed back and flee. The line washes away when wet |
| rill ore 46 | rillsilver 54/50/18/20 | hums within 8 of water; light metal that floats; alternative dowsing rod |
| sunsoak 38 | block | charges in daylight, glows 12 all night, dark by morning |
| hush ore 44 | hushlead 44/8/100/36 | silent, endurance 100, slow tools |
| bitterspar 36 | etching salt | Corrosive 30 eats soft neighbours; the salt dissolves one block of Hard <= 50 with its drop, and is needed for shearglass and skip shards |
| candlerock 30 | rockwax | fuel, candles without bees |
| fawngold ore 50 | fawngold 30/5/70/10 | Value 80 trade metal |
| marrowstone 48 | marrow, tonic | heals; leaves a root that regrows the ore in about 1.4 hours unless broken |
| gall ore 40 | gall | Toxic 60; green dye, 8 fen darts |
| lull ore 40 | lull dust | creatures that walk on it fall asleep; the dust does it on demand |
| brimstone crust 26 | brimstone | burns, blast charges |
| stormhold 56 | block | banks 5 charge per strike in a storm (15 max), use it to pulse Conductive neighbours once per charge |
| rime ore 54 | rime 64/55/40/34, rime plate | Cold 50; the plate freezes water beside it into ice |
| drawstone 57 | draw hook | tugs your pick, pulls dropped items; the hook pulls what you aim at |
| shearglass seam 54 | shearglass 62/95/6/0 | fastest digger, Brittle 60 |
| loft ore 62 | loftmetal 60/55/2/10, lofting block, loft plume | Levity 70: rises when freed; plume gives 15 s of one-fifth gravity |
| starfall ore 68 | starmetal 84/75/70/55 | mountain route to the harrow tier, Magic 40 |
| skip ore 64 | skip shard | 25 % to blink whoever steps on it; the shard blinks a creature or item 16 away |
| murk ore 74 | murksteel 90/85/50/45 | Stealth 50 |

## Tuning
- Rarity: `per_column_x100` and vein sizes in `ores/geology.ron`. Material feel: the `Hard/Sharp/Mass/Armor` numbers on the item line.
- Kilnrock warmth: `chance` on `kilnrock_hot` (1500 = about 11 min). Keep it above 10x the relight chance (Heat x Flammable / 100).
- Cold must stay under 55 on every block or water freezes by itself (base test).

## Requests and known gaps
1. `ws_create::tool_stats` only reads Hard, Sharp, Mass, Armor. Tools and armour should also carry the material's Levity, Cold, Stealth, Buoyant, Brittle, Dread, Magic and Toxic, or loftmetal, rime, hushlead and murksteel differ only in numbers.
2. Marrowstone regrowth needs a `Broken` rule's `SetBlock Here` to land after the break clears the cell.
3. Noonstone and sunsoak use `DayPhase` on blocks, with a random-tick rule as the fallback if those events do not reach cells.
4. `docs/build/economy_check.py` reports every non-canonical block as an error, so it now fails on all swarm content; it found no recipe loop and the ladder order is unchanged.
5. Removed after finding them in other agents' files: sponge rock, candle, storm lamp, poison dart, dowsing rod. Rockwax makes the building candle, gall makes fen darts, stormhold powers the building storm lamp.
6. Lickstone and the gear `salt_lick` overlap in purpose; the rock is the wild source.
