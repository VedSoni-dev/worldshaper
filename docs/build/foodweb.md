# Creatures and the food web
File: `crates/ws-content/content/creatures/base.ron`. 32 species: the 16 canonical ones plus 16 more. Nothing here is code; every behaviour is props plus 2-4 rules.

## Conventions used in the file
- `Speed = m/s x 12.5` (properties.md: walk speed is 8v/100 m/s). `hp` and `damage` carry the exact numbers of progression.md 13; `Alive`, `Strength`, `Armor` (= Guard) mirror them so laws that edit props still bite.
- **Prey have `Edible >= 30`, predators `Edible <= 15`.** Every hunting selector is `Edible >= 30`, so predators never hunt each other and a player-made creature with Edible 30+ joins the web with no edits.
- Small-prey hunters also test `Size <= 8`; the wolf tests `Size <= 40`. Big grazers (frostox 50, mossback 55, paleking 65) are safe from everything but the player.
- Ageless species have no `Aging` prop (bogmaw, burrowjaw, stonehusk, skyray, mossback, paleking, deepsinger).
- Only true monsters carry `Aggressive` natively (wolf, cragcat, bogmaw, gloamer, burrowjaw, spinefin). Neutral animals (tusker, hum-bee, shorepincher, frostox, branchdeer) have none and gain it for a few seconds from a `Hurt` rule. Birds of prey have none at all: they hunt by rule and never touch the player.
- Signals used (all local, none chained): `herd_panic deer_bolt school_scatter swarm runner_bolt crag_alarm ox_ring frenzy bat_burst`. Counters written: `c_paleking_slain`, `c_deepsinger_slain` (hooks for laws).

## Who eats whom
| Eater | Food | Where | How it is limited |
|---|---|---|---|
| Woolback, longear, branchdeer, tusker, cragbuck, frostox, dustrunner, mossback, paleking | plants (Alive blocks) | surface | Hunger 10-40, section census |
| Fenhen, dawnwren, needlehog, shorepincher | seeds, small forage, dropped food | surface | Hunger 20-25 |
| Hum-bee | nothing (pollinates: +1 growth stage to a plant within 3 m) | meadow, wood, steppe | budget 4/2 per bee |
| Driftfish, lumensnail, lanternmoth | forage, glowing caps, torches | water, grotto | rule budgets |
| Wolf (pack 3-5) | branchdeer, longear, needlehog (pays in quills), cragbuck, woolback if they meet | wood, pinehold, snowfell | Hunger 60, flees under 30% HP |
| Cragcat (solitary) | cragbuck | highcrag | Hunger 45, pounce cooldown 240-400 |
| Bogmaw (solitary) | anything within 5 m that is not a swimmer | fen water | Hunger 25, lunge cooldown 300, returns to its pool |
| Duskowl (night) | longear, fenhen, dawnwren, flitterbat, needlehog (Size <= 8) | wood, pinehold | one stoop per 1200 ticks |
| Talonkite (day) | longear, fenhen, tidegull (Size <= 8) | steppe, crag, saltflat | one stoop per 1200 ticks |
| Stiltwader, tidegull | driftfish | fen, shore, sea | one strike per 1200 / 1800 ticks |
| Spinefin | driftfish, swimmers | sea, shore | one strike per 900 ticks, Hunger 40 |
| Flitterbat | lanternmoth, wickfly, hum-bee (tag `insect`) | caves | one strike per 600 ticks |
| Gloamer, burrowjaw, stonehusk | nothing; they attack the player and villagers | dark, deep | light, noise, dormancy |
| Skyray, deepsinger | nothing modelled | sky, sea | weight 1-3, ageless, Breeds 0-3 |

## Why it holds
Formulas from properties.md, at 20 TPS and a 20 minute day:
- Birth: a fed adult pair within 4 m makes one young every `64 000 / Breeds` ticks on average (entity random tick every 64 ticks, chance Breeds/10 %).
- Death of age: `(101 - Aging) x 2` minutes. Young grow up in `(101 - Growth) x 12` s.
- A predator with Hunger H eating prey of Edible E needs `3H / E` kills per hour (drain H/100 per minute, a meal restores E/5; this assumes a 100 unit food bar, see gaps).

| Species | Breeds | Minutes per birth, per pair | Life in days | Role |
|---|---|---|---|---|
| Longear | 55 | 1.0 | 5.6 | fast base prey |
| Driftfish | 50 | 1.1 | 5.1 | fast base prey |
| Fenhen, dawnwren | 40 | 1.3 | 6.6 / 4.6 | small prey |
| Woolback, tidegull, flitterbat | 30 | 1.8 | 8.1 / 6.1 / 5.6 | herd prey |
| Cragbuck, shorepincher | 25 | 2.1 | 8.1 / 7.6 | prey |
| Branchdeer | 22 | 2.4 | 8.6 | prey |
| Needlehog, lanternmoth | 20 | 2.7 | 7.1 / 4.6 | prey |
| Dustrunner | 18 | 3.0 | 7.6 | prey |
| Tusker | 15 | 3.6 | 8.6 | armed prey |
| Frostox | 12 | 4.4 | 8.9 | armed prey |
| Wolf, lumensnail | 10 | 5.3 | 8.1 / 9.1 | predator / slow gardener |
| Stiltwader | 8 | 6.7 | 8.1 | predator |
| Duskowl, spinefin | 6 | 8.9 | 8.1 | predator |
| Cragcat, talonkite | 5 | 10.7 | 8.6 / 8.1 | predator |
| Bogmaw, skyray, burrowjaw | 3-4 | 13-18 | ageless | apex, rare |

1. **Prey outbreed every predator by 3x to 10x.** Worst case is the wood: a pack of 4 wolves needs `4 x 3 x 60 / 55 = 13` branchdeer an hour, about 4.4 a day. Two branchdeer pairs can make 16 young a day, and longears in the same wood add more. So wolves cannot empty a wood; they hold the herd under its cap.
2. **Prey cannot explode.** Births stop at the census caps (6 of a species per section, 48 loaded, the region caps of progression.md 13), and Breeds needs both parents fed, so an overgrazed patch stops breeding before it stops living.
3. **Predators are bounded three ways:** satiation (they only seek food under 30% fill), per-rule cooldowns on every scripted strike, and low Breeds with small groups, so a pair is rarely within 4 m. Cragcat and bogmaw are solitary: their numbers come from spawning, not breeding.
4. **Every prey has an escape that is not speed alone:** herd signals (woolback, branchdeer, driftfish, dustrunner, cragbuck), the frostox ring, quills, shells, height, burrowing dusk returns. A predator's success rate is well under 100%, which is the real margin behind point 1.
5. **No loops that create matter.** The only rules that make blocks or items are budgeted at cap 1-4 with regen 1-2 per minute: fenhen and dustrunner eggs, tusker rooting, antler and owl-pellet bones, mossback and paleking flowers (stop at 3-4 flowers nearby), lumensnail (eats a cap only when 6+ are near, plants one only when under 3 are near, so it steers cap density toward the middle).
6. **Dark things do not breed.** Gloamers and wickflies are removed at dawn where daylight reaches and live 32 / 22 minutes otherwise; they exist only through spawning.

## Per biome
Generated from the `habitat` fields of `creatures/*.ron` (170 species). "Night" = tagged `dark` or spawning only at light 7 or less.

### Base biomes
| Biome | Grazers, prey, insects | Hunters | Night and rare |
|---|---|---|---|
| Home valley | woolback, fenhen, longear, driftfish, hum_bee, dawnwren, bloomhind, loamturner, swapvole, rainworm, mirefoot, briarcropper, wardgoose, loomgrub, dungroller, skeinfloater, stalkblade, huskweevil, fenskimmer, rootnose, mockerhen, plodder, glassminnow, rainleaper, bankhopper, ferryback, fisherjay, longskein, duskwheel | stiltwader, slipfang, reedlurk, raftpaw | wickfly, boneherd, weeper, tallowman, duskmare, silkwing; rare: strawking, moonmoth, cloudhull |
| Paleleaf wood | longear, branchdeer, tusker, hum_bee, dawnwren, needlehog, dousewisp, bloomhind, loamturner, swapvole, rainworm, briarcropper, loomgrub, skeinfloater, stalkblade, mournstork, rootnose, pocketglider, mockerhen, plodder, glassminnow, fisherjay, duskwheel, leafglider | wolf, slipfang, snarewidow, reedlurk | duskowl, wickfly, barrowwight, boneherd, weeper, fogstrider, tallowman, dirgecaller, glyphmoth, gnawling, silkwing, duskloper; rare: mossback, paleking, barrowlord, strawking, moonmoth, pinefather, boughreacher, honeypaw |
| Pinehold | branchdeer, dawnwren, needlehog, dousewisp, sapgnawer, swapvole, rootnose, pocketglider, glassminnow, rainleaper, leafglider | wolf, slipfang, snarewidow, driftfox | duskowl, barrowwight, rimeghast, weeper, knellghast, fogstrider, tallowman, dirgecaller, glyphmoth, gnawling, duskloper; rare: moonmoth, pinefather, honeypaw, drifthauler |
| Fen | fenhen, tusker, driftfish, dousewisp, sapgnawer, loamturner, rainworm, mirefoot, wardgoose, skeinfloater, mournstork, fenskimmer, mockerhen, glassminnow, rainleaper, bankhopper, ferryback, fisherjay, longskein, duskwheel | bogmaw, stiltwader, marshadder, reedlurk, raftpaw | wickfly, bogcandle, weeper, fogstrider, gnawling, drownlight; rare: mossback, mistmother, cloudhull |
| Dry steppe | woolback, longear, hum_bee, dustrunner, stormwick, tuftbounder, whistlepup, sparkfleece, dungroller, stalkblade, huskweevil, popbeetle, mournstork, galehorn, cinderskink, plodder, dunehauler, longskein, duskwheel, sunmote | talonkite, grassprowl, marshadder, screemonitor, pitmaw, heckler | barrowwight, boneherd, fellwing, duskmare, dirgecaller; rare: skyray, barrowlord, strawking, thunderhoof, noontyrant, unmoored, cloudhull |
| Saltflat | shorepincher, dustrunner, tidegull, drywight, stormwick, tuftbounder, popbeetle, wrackpicker, cinderskink, dunehauler, surfrunner, sunmote | talonkite, screemonitor, pitmaw, heckler | fellwing, duskmare; rare: skyray, noontyrant, unmoored, cloudhull |
| Highcrag | cragbuck, stormwick, bellram, whistlepup, swapvole, briarcropper, sparkfleece, popbeetle, scarpstrider, cinderskink, squallwing, sunmote | cragcat, talonkite, screemonitor, cragsail | fellwing, knellghast, glyphmoth; rare: unmoored, hollowhorn, snowsleeper, stormcoil |
| Snowfell | branchdeer, cragbuck, frostox, snowpuff, bellram, scarpstrider, rockloller, longskein | wolf, driftfox | rimeghast, knellghast; rare: paleking, snowsleeper, honeypaw, rimewalker, drifthauler, stormcoil |
| Shore | driftfish, shorepincher, tidegull, wardgoose, wrackpicker, fenskimmer, rainleaper, bankhopper, ferryback, reefwright, coralbeak, anemone_darter, bloatfish, inkwhirl, sandskate, spongeback, driftbell, kelpox, rockloller, surfrunner, fisherjay, longskein, squallwing | stiltwader, spinefin, pitmaw, raftpaw, tanglehand, cragsail | tidewalker, bone_shoal, drownlight |
| Open sea | driftfish, tidegull, reefwright, coralbeak, anemone_darter, bloatfish, inkwhirl, sandskate, spongeback, driftbell, skipfin, kelpox, rockloller, farwing, squallwing, sunmote | spinefin, tanglehand | lurelight, widemaw, bone_shoal, drownlight; rare: skyray, deepsinger, trenchback, ventwyrm, cloudhull, stormcoil |
| Lumen grotto | lanternmoth, lumensnail, nullmite, mossgrim | - | -; rare: capfather |
| Keening hollows | lanternmoth, choirling, shardling, nullmite | - | burrowjaw; rare: stonehusk, shardmother |

### Wild biomes (5 to 9 species each)
| Biome | Grazers, prey, insects | Hunters | Night and rare |
|---|---|---|---|
| Blossom terraces | longear, hum_bee, dawnwren, bloomhind, loomgrub, skeinfloater, mockerhen | stiltwader, slipfang | - |
| Heather moor | woolback, longear, hum_bee, briarcropper, longskein | wolf, talonkite, marshadder | barrowwight |
| Mistwood | branchdeer, needlehog, pocketglider | wolf, snarewidow | duskowl, fogstrider, gnawling; rare: mossback |
| Flatcrown veldt | tuftbounder, whistlepup, dungroller, mournstork, galehorn | grassprowl, heckler | -; rare: thunderhoof, boughreacher |
| Fig jungle | tusker, pocketglider, mockerhen, leafglider, figsnatcher | marshadder, snarewidow | duskowl, wickfly |
| Palm strand | driftfish, shorepincher, tidegull, wrackpicker, rockloller, surfrunner | pitmaw, raftpaw | tidewalker |
| Lichen barrens | frostox, snowpuff, longskein | wolf, driftfox | rimeghast; rare: drifthauler |
| Sky meadow | hum_bee, cragbuck, bellram, whistlepup, sparkfleece, scarpstrider | cragcat, talonkite, cragsail | - |
| Chalk downs | woolback, longear, stalkblade, huskweevil, plodder, duskwheel | grassprowl, slipfang | boneherd |
| Black mire | tusker, mirefoot, mournstork, glassminnow | bogmaw, marshadder | wickfly, bogcandle, gnawling |
| Amber grove | branchdeer, dawnwren, needlehog, sapgnawer, rootnose | slipfang | glyphmoth, duskloper; rare: honeypaw |
| Glass dunes | drywight, tuftbounder, popbeetle, cinderskink, dunehauler, sunmote, shardstrider | screemonitor, pitmaw | - |
| Inverted forest | dousewisp, swapvole, skeinfloater, pocketglider, leafglider, skyhanger | snarewidow | duskowl, duskloper |
| Bone orchard | longear, briarcropper, mournstork, boneshell | wolf | barrowwight, boneherd, dirgecaller, gnawling |
| Singing mesa | dustrunner, stormwick, whistlepup, sparkfleece, popbeetle, cinderskink | talonkite, screemonitor, ringstalker | - |
| Ember steppe | dustrunner, whistlepup, dungroller, popbeetle, cinderskink, emberhart | screemonitor, heckler | fellwing |
| Lantern marsh | fenhen, mirefoot, fenskimmer, glassminnow, lanterntoad | bogmaw, stiltwader | wickfly, bogcandle |
| Rime spires | branchdeer, frostox, snowpuff | driftfox | rimeghast, knellghast, hoarmoth; rare: rimewalker |
| Whorl wood | branchdeer, hum_bee, bloomhind, rootnose, blinkhare | slipfang | duskowl, glyphmoth; rare: paleking |
| Stranded reef | shorepincher, tidegull, popbeetle, wrackpicker, surfrunner, airshoal | stiltwader, pitmaw | tidewalker |

Anywhere (`biomes: []`), limited by light, depth or caves: gloamer, flitterbat, telltale, waylost, dimwalker, hushling, wickhound, gloomstalker, clatterbones, slagling, droplurk, stonegrub, orewhisker, mirelick, delver, harrowback, pilgrim, slagmother.

### How the wild webs work
Each wild biome has a fast-breeding prey base, a larger grazer, at least one hunter that can take them (a native hunter takes prey up to twice its own Size), and something for the night.
| Biome | Prey base -> hunter | Signature animal (`creatures/wild.ron`) |
|---|---|---|
| Blossom terraces | longear, dawnwren, mockerhen -> slipfang; stiltwader fishes the pools | bloomhind (dye from the flower fields) |
| Heather moor | longear, woolback, briarcropper -> wolf; talonkite and marshadder take the small | - |
| Mistwood | branchdeer, needlehog, pocketglider -> wolf, duskowl, snarewidow | fogstrider at night |
| Flatcrown veldt | whistlepup, tuftbounder, galehorn -> grassprowl; heckler and mournstork clean up | boughreacher browses the flatcrowns |
| Fig jungle | figsnatcher, leafglider, mockerhen -> snarewidow, marshadder, duskowl | **figsnatcher** |
| Palm strand | surfrunner, shorepincher, driftfish -> pitmaw, raftpaw | - |
| Lichen barrens | snowpuff, longskein, frostox -> driftfox, wolf | - |
| Sky meadow | whistlepup, cragbuck, sparkfleece -> cragcat, talonkite, cragsail | bellram guards the ledges |
| Chalk downs | longear, woolback, duskwheel -> grassprowl, slipfang; weevils -> stalkblade | - |
| Black mire | glassminnow, mirefoot, tusker -> bogmaw, marshadder; gnawlings after dark | - |
| Amber grove | needlehog, rootnose, branchdeer -> slipfang, honeypaw | sapgnawer (resin from the goldlarch) |
| Glass dunes | tuftbounder, cinderskink, shardstrider -> screemonitor, pitmaw | **shardstrider** |
| Inverted forest | leafglider, pocketglider, swapvole, skyhanger -> snarewidow, duskowl | **skyhanger** |
| Bone orchard | longear, boneshell, briarcropper -> wolf; mournstork and gnawlings scavenge | **boneshell** |
| Singing mesa | whistlepup, dustrunner, sparkfleece -> ringstalker, screemonitor, talonkite | **ringstalker** |
| Ember steppe | whistlepup, dustrunner, emberhart -> heckler, screemonitor; fellwing at night | **emberhart** |
| Lantern marsh | wickfly -> lanterntoad -> stiltwader; glassminnow, fenhen, mirefoot -> bogmaw | **lanterntoad** |
| Rime spires | snowpuff, branchdeer, frostox -> driftfox, rimewalker | **hoarmoth** |
| Whorl wood | blinkhare, rootnose, bloomhind, branchdeer -> slipfang, duskowl | **blinkhare** |
| Stranded reef | airshoal -> tidegull, stiltwader (their `fish` rules); shorepincher, surfrunner -> pitmaw | **airshoal** |

- The ten new species breed like their role: prey 18 to 40, ringstalker 4. Hoarmoth has no Breeds and lives by spawning.
- New local signals: `lamp_out`, `air_scatter`, `fig_alarm`. None chain.
- Habitat `y_max` was raised for hum_bee and whistlepup (230), dustrunner (200), and shorepincher, wrackpicker, surfrunner, tidewalker, stiltwader (120) so they fit the higher or inland biomes they were given.
- No species is without a home: every one lists a biome or has `biomes: []`, which means anywhere its light, depth and cave limits allow.
- Not placed in wild biomes on purpose: sea fish (water deeper than about 7 blocks is `open_sea` on every coast), cave species (they use `in_caves` under any biome), and the boss giants of `giants.ron` except thunderhoof (veldt). They keep their base biomes.

## Tuning
- More or fewer of a species: `habitat.weight` (1 = once-a-world rare, 30 = everywhere).
- Predator pressure: the predator's `Hunger` first, then the cooldown on its `Sees` rule.
- Prey recovery: `Breeds`. Keep prey at 3x the Breeds of what hunts it.
- Fear distance is `Senses / 4` m; a braver animal needs lower `Fearful`, not lower Senses.

## Known gaps and assumptions
- Drops use canonical items only. Antler, tusk, shell, claw, jaw plate, husk core and harrow nuggets of progression.md 13 are stood in for by `bone`, `fang`, `harrow` and `essence`. If those items get added, change the drop lines only.
- The cragcat's "only when unobserved" needs a view-cone condition the rule language lacks. It pounces from high ground (y >= 120) instead and hides at low health.
- Stonehusk wakes on `Hears` next to an ore with the player within 6 m, not on the exact ore being mined (creatures cannot hear `Broken`).
- The snowfell wolf is the same grey wolf; a white coat needs a per-biome look or a second species.
- Assumed and not verified against ws-sim: the food bar is 100 units; native hunting picks prey by `Edible` and the `grazer` / `predator` tags; `Other` in a `Signal` rule is the emitter; `Here` for a creature is the cell it stands in; a habitat with `biomes: []` spawns anywhere.
- `habitat.y_max` and `light_max` are always written out, because their defaults are 0.
- Bees do not breed (no Breeds): hives are expected to spawn them.
