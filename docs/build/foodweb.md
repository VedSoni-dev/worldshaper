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
| Biome | Residents |
|---|---|
| Home valley | woolback, fenhen, longear, hum-bee, driftfish, dawnwren, wickfly (night), stiltwader |
| Paleleaf wood | branchdeer, tusker, wolf, longear, hum-bee, dawnwren, duskowl, needlehog, wickfly, mossback (rare), paleking (rare) |
| Pinehold | wolf, branchdeer, needlehog, duskowl, dawnwren |
| Fen | fenhen, tusker, bogmaw, driftfish, stiltwader, wickfly, mossback (rare) |
| Dry steppe | woolback, longear, hum-bee, dustrunner, talonkite, skyray |
| Saltflat | shorepincher, dustrunner, talonkite, tidegull, skyray |
| Highcrag | cragbuck, cragcat, talonkite |
| Snowfell | frostox, cragbuck, branchdeer, wolf, paleking (rare) |
| Shore | shorepincher, driftfish, tidegull, stiltwader, spinefin |
| Open sea | driftfish, spinefin, tidegull, skyray, deepsinger (rare) |
| Lumen grotto | lanternmoth, lumensnail, flitterbat |
| Keening hollows | burrowjaw, stonehusk, lanternmoth, flitterbat |
| Any dark place | gloamer (light <= 3), flitterbat (caves) |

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
