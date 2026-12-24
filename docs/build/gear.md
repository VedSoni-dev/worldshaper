# Gear: `items/gear.ron` (109 items) and `recipes/gear.ron` (109 recipes)

One record per line. Every item has exactly one recipe; nothing depends on the bonus drops. `python3 docs/build/economy_check.py` reports no error for any gear key.

## How gear acts (only rules and props, no engine code)
| Kind | Trigger | Who is who |
|---|---|---|
| Held tool, trinket, instrument, throwable | `Used` | `Owner`/`Other` = you, `Target` = what you aim at (reach up to 6 m). Area effects (`Ring`, `Explode`, `Spawn`) centre on **you**, so throwables are single-target |
| Weapon, ammo | `Strikes` | `Other` = what was hit |
| Worn piece, carried staff, coracle, storm jar | `Every` | `Owner` = you. Timed `ModProp` with `op: Max`/`Set` and `dur = ticks - 1`, so it never overlaps itself (overlap would leave the value stuck, see `player::mod_prop`) |
| Trap, lure | `Touched` on the **dropped** item | `Me` = the item entity, `Other` = who stepped on it. Lies for the normal 6 000 ticks |
| Blast gourd | `FlagSet(Burning)` on the dropped item | explodes where it lies (r 3, power 60) |

Six templates take a material (`material_units`): dagger 1, harpoon 1, billhook 2, hand_plough 2, scythe 3, threshing_flail 3. Clothing carries its own small `Armor`: wearing it means giving up a metal piece in that slot.

## Tiers (progression.md 15)
- **10 min, Hand**: resin tap, watering gourd, crook, torch club, dagger, crag staff, vault pole, blowpipe and darts, snowshoes, moss slippers, thatch cloak, fen mask, gourd floats, daisy wreath, pipe, horn, calls, bolas, spore puff, snare, decoy, bait, salt lick, hobble.
- **1 h, Bench/Kiln/Loom, russet**: prospector's hammer, chisel, rammer, burning glass, sluice pan, bee smoker, fire blanket, drag hook, jaw trap, caltrops, miner's cap, coats and boots, skates, saltglass edge, special arrows, mirror, spirit bottle, lyre, drum, coracle.
- **5 h, bellmetal/Forge/harrow**: frost brand, pry bar, thaw stone, storm helm + storm pike + storm jar, spring greaves, sabatons, lantern belt, gust bag, storm glider, bell shield, censer, barding, collars, thunder sheet, gloam hood and nail.
- **20 h, Resonator**: tremor hammer, singing bow, slip pebble, last-breath locket, deep-song harp, spark snare, charged jar by recipe, quicksilt splash.

## Bounds worth knowing
- Free resources are slow on purpose: resin tap 25 % per 3 s on a budget of 2/min; bee smoker at most one comb per 6 000 ticks; sluice pan 2 % harrow nugget per gravel block washed (about 200 gravel per bar, still needs the Forge).
- Permanent `ModProp` (comb, mote, collars, barding, daub, censer, harp, salt lick, nail) is capped by the engine at 25 per use and 60 drift per prop; each rule also stops itself with a `Prop ... Lt` condition where it could be repeated.
- Thunder sheet: once per 36 000 ticks, only under cloud. Fire tools all carry budgets.
- Signals reused, none added: `herd_panic` (woolbacks), `swarm` (bees), and the law-only `herald`, `look_at_this`.

## Tuning
Change the number in the rule: `v` is the strength, `dur` the length, `cooldown` the pace, `budget` the long-run rate. Keep `dur` under the `Every` interval on worn rules.

## Known gaps (need the sim, not content)
1. The sim fires only `Used`, `Strikes` and `Eaten` for items today. Worn and carried `Every` rules and `Touched`/`FlagSet` on dropped items are written to properties.md but will do nothing until the sim fires them. 21 worn or carried items and 8 traps depend on this.
2. The player reads `Speed`, `Jump`, `Levity`, `Flying`, `Armor`, `Stealth` and `Dread`. `Swimming`, `Buoyant`, `Mass`, `Charged`, `Glow` and `Charm` on the player are not read yet (fen mask, floats, coracle lift, sabatons, storm helm, cap and belt light, wreath).
3. Bows taking any `Ammo` item, and running the ammo's `Strikes` rules on a hit, is assumed (fire, whistling and marking arrows, darts, salt shot).
4. New icon keys: rod tap hammer rammer lens bar fork chisel pan scythe plough dagger billhook flail harpoon torch crook pipe dart staff whip cap mask crown wreath hood coat cloak apron floats belt snowshoe skate mirror locket jar nail pouch bottle censer goad collar boat flute horn whistle drum lyre bell harp gong bolas net flask puff snare trap caltrop bomb decoy.
5. Six gear keys were dropped or renamed because other agents had them: fishing pole, rain rattle, fish trap, featherfall cape (sea.ron has the same ideas); `slipstone` -> `slip_pebble`, `wet_blanket` -> `fire_blanket`.

# Trophies: `items/trophies.ron` (48 items) and `recipes/trophies.ron` (61 recipes)
Made from creature drops, same conventions as above. No new signals, blocks or creatures.
- **14 signature rewards, one per giant in `creatures/giants.ron`**, each consuming that giant's own trophy (keep the relic or make the thing) and echoing its weakness: barrow helm (Barrowlord), mistcaller (Mistmother), harvest crown (Straw King), moonwing cloak (Moonmoth), thunder treads (Thunderhoof), noon lantern (Noontyrant), lofting rod (Unmoored), pilgrim staff (Pilgrim), greenwarden shield (Pinefather), ram maul (Hollowhorn), sleeper coat (Snowsleeper), choir bell (Shardmother), slag carapace (Slagmother), capfather cap (Capfather). All `known: false`.
- **34 others**: 8 worn, 8 tools and weapons, 4 kinds of ammunition, 7 consumables and charms, 6 traps, plus the sliver whistle.
- **13 building recipes** turn trophies into blocks that already exist (candle, brazier, paper lantern, lantern x2, hide rug, hammock, bed, wind chime, tapestry, chandelier, forge) and drift silk into cloth. I own no block file, so there is no new trophy block; a wall mount for giant relics would need one.
- The same sim gaps apply: 17 of the 48 depend on worn or carried `Every`, 6 on `Touched`.
- New icon keys: ladle dibber rake claws mitts candle.

# Icon keys added by gear and trophies (silhouettes for the icon renderer)
Every other item file uses only the base keys listed in economy.md. These 65 are new; each should read at 32 px as one shape. Tools and material-template pieces are tinted by the material's `look.base`, everything else by the item's own look.

| Key | Silhouette |
|---|---|
| `apron` | bib apron with neck loop |
| `bar` | flat bar bent at one end |
| `bell` | hand bell with handle |
| `belt` | belt with a round buckle |
| `billhook` | pole with a hooked blade |
| `boat` | round basket boat seen from the side |
| `bolas` | three stones on joined cords |
| `bomb` | round gourd with a fuse |
| `bottle` | narrow-necked bottle with a cord |
| `caltrop` | four-point spike |
| `candle` | short candle with flame |
| `cap` | brimless cap |
| `censer` | cup hanging from three chains |
| `chisel` | short chisel, blade down |
| `claws` | knuckle bar with three hooks |
| `cloak` | hooded cloak, open front |
| `coat` | long coat with sleeves |
| `collar` | open strap with buckle |
| `crook` | staff with a curled top |
| `crown` | ring of upright points |
| `dagger` | short blade with crossguard |
| `dart` | thin dart with fletching |
| `decoy` | straw bird on a peg |
| `dibber` | pointed peg with a T handle |
| `drum` | shallow drum with lacing |
| `flail` | handle, short chain, swingle |
| `flask` | round-bottomed flask, stoppered |
| `floats` | three gourds on a cord |
| `flute` | straight pipe with holes |
| `fork` | Y-shaped rod |
| `goad` | stick with a lump on a string |
| `gong` | plate hanging from two cords |
| `hammer` | square-headed hammer |
| `harp` | triangular frame with strings |
| `harpoon` | barbed head on a shaft with a line |
| `hood` | hood with shoulder cape |
| `jar` | wide jar with a lid |
| `ladle` | deep cup on a long handle |
| `lens` | lens in a ring with a handle |
| `locket` | oval locket on a chain |
| `lyre` | U-shaped frame with strings |
| `mask` | face mask with a breathing tube |
| `mirror` | round hand mirror |
| `mitts` | pair of clawed mittens |
| `nail` | single large nail |
| `net` | round weighted net |
| `pan` | shallow pan, tilted |
| `pipe` | long straight tube |
| `plough` | blade on a T frame |
| `pouch` | drawstring pouch |
| `puff` | mushroom bursting into dots |
| `rake` | pole with a row of tines |
| `rammer` | post with a block on the end |
| `scythe` | curved blade on a long snath |
| `skate` | blade strapped under a sole |
| `snare` | wire loop on a peg |
| `snowshoe` | teardrop frame with webbing |
| `staff` | tall plain staff |
| `tap` | spout over a small bowl |
| `torch` | stick with a flame |
| `trap` | open toothed jaws |
| `wand` | short rod with a knob |
| `whip` | coiled lash with handle |
| `whistle` | small tube with a notch |
| `wreath` | ring of leaves and flowers |
