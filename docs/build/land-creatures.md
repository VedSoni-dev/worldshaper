# Surface animals (creatures/land.ron, items/land_drops.ron)

45 species and 17 drop items. Same conventions as `base.ron` and `foodweb.md`: prey `Edible >= 30`, predators `<= 15`, `Speed = m/s x 12.5`, `hp`/`damage` are the real numbers. Nothing is code.

## What each one is for
| Role | Species | The thing a player tells a friend |
|---|---|---|
| Grazers | tuftbounder, boughreacher, snowpuff, bellram, bloomhind, sapgnawer | Bounders pop straight up when a hunter shows. Boughreachers warn the deer and shake saplings loose. Snowpuffs vanish in snow and teleport when hit. Bellrams butt you (and cragcats) off ledges. A bloomhind in a flower bed makes dye. Sapgnawers leave resin. |
| Predators | grassprowl, honeypaw, marshadder, slipfang, screemonitor, rimewalker, gnawling | Grassprowl only attacks from tall grass: mow or burn it. Honeypaw attacks whoever holds meat, opens doors (Smart 50), naps if fed. Adder hisses first. Slipfang freezes hens at night; a goose or a lantern stops it. Monitor follows the wounded and is harmless after dusk. Rimewalker is shy until it snows. Five gnawlings in the dark attack; torchlight scatters them. |
| Burrowers | pitmaw, loamturner, whistlepup, swapvole, rainworm | Pitmaw drags you in on sand. A tame loamturner tills bare loam. Whistlepups give your stalk away to woolbacks and warn you of prowls. Swapvoles take valuables and leave a sling stone. Rainworms grow crops in the rain. |
| Livestock | mirefoot, briarcropper, sparkfleece, wardgoose, loomgrub | Mirefoot has `Wet 40`: it waters tilled soil within 4 cells and smothers fire. Cropper clears bramble, gives milk when hand-fed, eats dropped cord. Sparkfleece sheared in a storm gives static fleece and a shock. Wardgoose attacks small thieves, honks at anything with Dread, lays without reeds. Loomgrubs spin fiber from leaves and turn into silkwings. |
| Insects | silkwing, dungroller, skeinfloater, stalkblade, huskweevil, popbeetle, snarewidow | Silkwings lay the next grubs. Dungrollers make fertiliser near herds. Skeinfloaters fall upward unless it rains. Weevils set crops back; stalkblades, skinks and mockerhens eat weevils. Popbeetles explode in fire. Snarewidows keep three webs. |
| Scavengers | heckler, wrackpicker, mournstork | Hecklers steal dropped meat and attack anything under 40% health. Wrackpickers find shells and map shards at dawn. Mournstorks follow armed players and turn scraps into compost. |
| Mounts | galehorn, scarpstrider, fenskimmer, duskloper | Galehorns stampede in thunder. Scarpstrider: Jump 100, Bouncy 80, tamed with salt. Fenskimmer walks on water, crawls on land. Duskloper exists only at night, glows, wants duskberries. |
| Pets | driftfox, rootnose, pocketglider, mockerhen, cinderskink (and loamturner) | Fox brings meat at dawn. Rootnose finds truffles and smells dark things. Glider's alarm speeds its owner up. Mockerhen imitates a wolf (Dread 45 for 10 s). A tame skink glows all night. |
| Pack | plodder, dunehauler, drifthauler | Plodder carries the lamp at night and will not move in storms. Dunehauler needs no water, kicks hunters, heals its owner slowly. Drifthauler finds knobroot under snow and speeds its owner in snowfall. |

## Food web
- New prey base: whistlepup (Breeds 45), snowpuff 45, gnawling 50, tuftbounder 30. Hunters above them breed at 3 to 10.
- Native hunting (`predator` tag) covers grassprowl, honeypaw, marshadder, slipfang, screemonitor, rimewalker, pitmaw, snarewidow, heckler, driftfox. Each takes prey up to twice its own Size.
- Too big for anything but the player: boughreacher 60, dunehauler 52, drifthauler 50.
- Insects have `Edible < 30`, so only rules hunt them: stalkblade, mockerhen, cinderskink (and the base flitterbat).
- Cross-species signals raised here on purpose: `herd_panic` (whistlepup), `deer_bolt` (boughreacher), `crag_alarm` (bellram). New local signals: `bounder_scatter tail_slap pup_whistle ward_honk horn_call`. None chain.
- Counter written: `c_mournstork_slain` (hook for a law).

## Why it stays bounded after 100 hours
- Every rule that makes an item or block has budget cap 1 to 3, regen 1 per minute, and a condition on the world (leaves, trunks, flowers, snow, grazers, sand).
- Rules that destroy are paired with something that grows back by itself: flowers (bloomhind), bramble (cropper). Weevils lower a crop's stage and never remove it.
- Snarewidow spins only under 3 webs within 8 blocks and eats one at 4 or more. Loamturner tills only when tame and stops at 12 tilled blocks within 3.
- Loomgrubs have no Breeds. A silkwing lays 2 only with fewer than 3 grubs within 8 blocks, once (its budget holds one use), and lives one night.
- No creature has native `Heat`. The skink is hot for 5 s after losing its tail; `ember_gland` has no Heat, it only ignites on use.

## Items
Food: `bounder_haunch` (Jump +30 for 2 min), `skink_tail`, `sweet_milk` (heals 6), `truffle` (Value 45).
Materials: `chitin_plate` (Hard 52, Armor 34: armour between russet and bellmetal, poor tools), `rime_pelt` (Armor 20, not flammable), `tallow` (Fuel 60), `static_fleece` (Conductive 90, Charged 20), `drift_silk` (Levity 40), `iris_scale` (tag `dye`), `lyre_plume`.
Used and spent: `dung_cake` (+3 growth stages on a plant, also fuel), `ember_gland` (ignites the target), `venom_sac` (8 poison, slows), `musk_pod` (holder gets Dread 60 for a minute), `gut_acid` (removes one block with Hard <= 35).
Kept: `spiral_horn` emits `horn_call` r 16: every tamed mount and pack animal comes to its owner.
Base bonus items now dropped: `claw` (grassprowl, honeypaw, rimewalker), `jaw_plate` (pitmaw), `antler` (galehorn, scarpstrider), `tusk` (drifthauler), `shell` and `map_shard` (wrackpicker), `map_shard` and `harrow_nugget` (swapvole).

## Tuning
- Rarity: `habitat.weight`. Danger: `Aggressive` in the rule's `ModProp`, then the rule cooldown.
- Produce rates: `chance` on the `Every` rule (per 10 000 per interval). Milk: the 12 000 tick cooldown.
- Taming speed: `Tameable` (trust per feed is a fifth of it) and the permanent `Tameable Add` on galehorn, duskloper, scarpstrider.

## Assumptions and gaps
- **`Used` on a creature**: nothing in ws-sim fires it today (`creatures::use_on` returns false and the click falls through to blocks). Sparkfleece shearing needs it, like the base woolback and frostox. Everything else here uses `Ate(what: (kinds: 8))` (hand-fed), which the engine does raise.
- **Pack animals** have no saddlebags: the engine has no creature inventory. They carry the tag `pack` and earn their keep by rules. Request: a tame `pack` animal within 8 m adds bag slots.
- Assumed, not verified: `Is(who: Owner, ...)` fails for an unowned animal; `ModProp` on the player changes Jump, Speed and Dread; creature `Wet`, `Explosive`, `Charged` and `Cold` run their natives; `Push Toward` moves the target toward the rule's host; `Transform` keeps the entity in place.
- `docs/build/economy_check.py` lists these 17 items as unreachable because its drop table is written in the script, not read from the creature files.
