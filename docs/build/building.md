# Building and decoration blocks

Files: `crates/ws-content/content/blocks/building.ron` (175 blocks), `recipes/building.ron` (177 recipes).
Both are written by `python3 docs/build/building_gen.py <repo root>`. Edit the script and rerun, or edit the RON by hand and stop using the script; do not mix.
The script refuses to write a block with lore outside 20..240 characters, a colour over 0.55 saturation (unless tagged `light` or `magic`), `Opaque >= 90` on a shape, `Flammable` without `Fuel`, `Fertile >= 20` without `Alive`, or no recipe.

## What is in it
| Group | Blocks | Made from |
|---|---|---|
| Wood x4 (paleleaf, pine, willow, elder) | `<w>_plank _beam _slab _stairs _fence _door _panel _shingles` | that tree's log; planks by hand, the rest at the Bench |
| Stone | cobble, mossy cobble, mossy / cracked stonework, dressed, carved, tiles, column, slab, stairs, dry wall | stone, gravel, rubble, base `stonework` |
| Deepstone, chalk, glasstone | dressed, carved, tiles, column (+ deepstone slab and stairs), glasstone tiles | the raw block |
| Brick, clay | mud brick, pale brick, clinker, paving, slab, stairs, roof tiles, ridge tiles, 3 glazed tiles | clay; Kiln except mud brick |
| Plaster | lime + ochre, rose, sage, sky, soot; wattle and daub; half-timber | chalk + sand + fiber, then one dye |
| Roofs | thatch slope, thatch eave, reed thatch, sod roof | thatch, reed, loam |
| Glass | clearglass, bullseye, leaded, smoked, lumen glass, saltglass pane, 6 stained panes | sand, clearpane, saltglass |
| Metal | russet plate, verdigris, sealed plate, grille, chain, pressed wen, bellmetal banding, harrow cladding, harrow bars | russet, wen, bellmetal, harrow |
| Cloth | 6 dyed wools, curtain, tapestry, 7 rugs, 6 banners, bunting | wool, cloth, dyes; mostly the Loom |
| Lamps | candle, sconce, chandelier, glowcap jar, cloth lantern, moth lamp, gloam lamp, keening lamp, lamp post, brazier, gourd lantern, storm lamp, shuttered lantern | see below |
| Furniture | table, chair, high seat, cushion, shelf, bookshelf, bed, hammock, clay pot, urn, barrel, strongbox, mirror, clock, sundial | planks and the above |
| Market | counter, awning, striped awning, basket, grain sack, scales | |
| Garden | hedge, trellis, gate, planter, flower box, compost heap, hay bale, well, birdbath, bird table, stepping stones, figure, wind chime, weathervane | |
| Signs | board sign, signpost, hanging sign, notice board, trail marker | role `Sign` |

## Behaviour worth knowing (all through properties.md natives unless a rule is named)
- **Woods differ.** Plank to plank fire pass-on (`1 - (1 - Flammable)^(1 + 14 Fuel / 100)`): pine 97 %, paleleaf 82 %, willow 53 %, elder 69 % but elder burns 11 steps. Willow is quiet (Loud 10) and springy (Bouncy 15), paleleaf and willow float best, elder has Armor 12 and Hard 30 (still breaks by hand). Beams burn longer and catch less than their planks. Paleleaf panels pass light (Opaque 20); willow doors are Solid 60.
- **Moss creeps** (rule on `mossy_cobble` and `mossy_stonework`): on a random tick, with a Wet >= 50 block within 2 and fewer than 6 of its own kind within 3, it turns one touching `cobble` / `stonework` mossy. 4 %, cooldown 200, budget 4/2. A damp wall dots with moss; a dry one never changes.
- **Neglect** (the Reclaiming law uses `forms[Rotted]`): cobble -> mossy cobble -> rubble; other masonry and plaster -> rubble; mud brick -> clay; daub -> loam. Dressed stone, tiles and metal are not Porous >= 20, so they stand.
- **Mud brick** is Porous 50: touching water it soaks back to clay. It is the only hand-made wall, on purpose.
- **Russet plate** has Decay 12: 1.2 % per random tick, about 7 days to `verdigris_plate`. `sealed_russet_plate` (resin) never changes. Salt makes verdigris at once.
- **Pressed wen** is Meltable 20: it runs off next to emberflow (Heat 90), nothing else.
- **Charge**: russet plate, grille, chain (85) and saltglass panes (90) are Conductive. `storm_lamp` has `on FlagSet(Charged) -> storm_lamp_lit`; the lit one goes dark on a random tick without charge (25 %, about 7 minutes of afterglow). Run chain from roof saltglass to the lamp.
- **Shuttered lantern**: `Used` swaps it with `shuttered_lantern_dark` (cooldown 10). Both drop the open one.
- **Light levels** (`15 x Glow / 100`): chandelier, lamp post, shuttered lantern, lit storm lamp 15; brazier 13; sconce 12; gourd and cloth lantern, keening lamp 10; candle 9; moth lamp 8; glowcap jar and lumen glass 6; gloam lamp 3; trail marker 2.
- **Animals**: Dread keeps Fearful creatures away (gloam lamp 5 m, warning banner 2.75 m, brazier 2.5 m, hide rug and gourd lantern 2 m; the gourd also carries the `scarecrow` tag and rots away in about 17 days). Charm draws Curious ones (moth lamp 7.5 m, bird table 7 m, birdbath 5.5 m). Hay bale is Edible 30.
- **Farming**: `well` is Wet 100, so tilled soil within 4 cells stays watered and fire beside it goes out. `planter` (Fertile 60) and `compost_heap` (Fertile 80) multiply growth of crops beside them by 2.2 and 2.6. Both, and the sod roof, carry a little Alive so meadow turf cannot grow over them.
- **Soft landings**: awning Bouncy 70, cushion and hay 60, hammock 50, bed 40.
- **Storage** (`role: Crate`): shelf, bookshelf, clay pot, barrel, basket, market counter, strongbox (Hard 70, Armor 80).
- **Sounds**: the long clock strikes at Dawn, Noon, Dusk, Midnight; the sundial ticks at Noon in light >= 12; the weathervane squeaks when weather changes; the wind chime sounds in rain and storm and when a creature touches it (then it also emits `chime`, the signal of the keening chime item). All free effects.
- **Glass**: smoked glass is Opaque 50 (7 light lost per block), so a glowcap cellar can have a window. Stained panes carry Charm 18.
- No block has Heat. Nothing spreads natively. No rule spawns anything.

## Shapes used for furniture (there is no furniture mesh)
Table, shelf, bed, hammock, awnings, flower box = `Slab`. Chair, high seat, shingles, roof tiles = `Stairs`. Pots, basket, sack, cushion, brazier, sundial, storm lamp, trail marker = `Lump`. Columns, clock, scales, birdbath, bird table, figure, weathervane, signpost, lamp post = `Post`. Panels, curtain, tapestry, mirror, trellis, board sign, grille, bars = `Pane`. Banners, bunting, chain, hanging lamps and sign = `Hanging`. Rugs and stepping stones = `Carpet`. Candle, sconce, glowcap jar = `Torch`.

## Tuning
Wood numbers are the `WOODS` table at the top of the script; one edit changes the whole set. Dye colours are `DYES`. Recipes are the `R(...)` lines beside each block: `R(output, count, "b:block*n i:item*n t:tag*n", station, ticks, fuel)`.
Check with `scripts/cargo-lock.sh test --release -p ws-content`.

## Known gaps
- Signs have role `Sign` but the engine has no text entry yet; they are blank boards.
- A table is a half-height slab and a clock is a plain post. Real shapes need new `Shape` values and mesher work.
- Furniture recipes take base `plank` only (except `high_seat`, `clock`: elder; `basket`: willow). A recipe cannot say "any plank" because base `plank` has no tag of its own.
- `hedge` has a second recipe from fern because leaf blocks do not drop themselves in the base set.
- Dread, Charm and block Edible are properties.md natives; I did not verify that ws-sim reads them from blocks yet.
- `tests/base_world.rs::canonical_keys_exist` fails on `biomes.len() == 12` (32 now, another agent's file). Not caused by these files.
