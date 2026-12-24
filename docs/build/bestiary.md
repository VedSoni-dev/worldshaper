# Wonders and animals
36 wonders (`creatures/fantastic.ron`), 36 animals (`creatures/beasts.ron`), 42 gifts and drops (`items/fantastic_drops.ron`, `items/beast_gifts.ron`), 9 moves and 72 move lists (`moves/d_wonders.ron`). Above every wonder and animal stands what a player would say about it, its habit, what it wants, how to befriend it and its counter.

## Looking at them
`scripts/cargo-lock.sh run --release -p ws-render --example bestiary -- <dir> --ron crates/ws-content/content/creatures/fantastic.ron [--keys a,b] [--night] [--act]` draws each creature in its own tile with a metre stick (quarter marks). It reads the file directly, so an edit shows without a rebuild. `--plans` draws the fourteen newer plans plain and dressed.

## `BodyDef::carry` (drawn by `entities/monsters.rs`, any plan may wear any)
| Where | Keys |
|---|---|
| hand; else the mouth (four legs, bird, dragon), else a crook on the back | lantern bell cage candle; anything unknown is a small parcel |
| hand | scythe umbrella |
| head | crown antler_tree nest |
| back | house flowers mushrooms lamps wind_key books sail lost_things |
| round the body | kettle teacup (dragon, tentacled), chains, music_box in front |
| makes an animal of a plain body | mane_ruff horse_crest zebra tiger_stripes whiskers eye_patches fox_brush curled_brush flippers scaly_snout log_snout monkey_face owl_disc bat_ears puffin_bill broad_wings |

Small rules of the plans: `heads` on a Dragon = more necks. `wings` on a Worm = swimmer with flippers and flukes. `ears` on a Worm = feelers. A Swarm with `eyes: 0` is seeds, `eyes: 1` is music notes. A Dragon with `mane` or a fur pattern has moth feelers. A gentle Worm (Aggressive < 45, Dread < 30) has a face, a gentle Shade has one under the hood; the others keep a maw and a void. Gentle creatures keep dark eyes with a spark at night, the rest stare back white.

## Writing rules for creatures: what bites
- **`Touched` is never raised on a creature** by ws-sim. Use `Used` (right click, `Other` = player) or `Sees` with `Near(r: 1)`. Older species that still use `Touched` on themselves (blinkhare's neighbours: hoarmoth, skyhanger, others) have dead rules.
- `Every`, `DayPhase`, `Weather` have no `Other`. Heal or move the player from `Sees`.
- `Ate(what: (kinds: 8))` = fed by hand. Tag `predator` + damage takes meat, the rest anything but meat.

## Keeping the land the same size
Nothing adds room: cells keep 12 grazers, 3 hunters, 8 dark. Weights are 1 to 7 against 8 to 30 for the staples, most live in the wild biomes, giants (riverlong, strollhill, keepwhale) are weight 1 and one cell in 48. Every rule that makes an item or a block has a budget of 1 to 8 and a density test or a day's cooldown.

## Checks
`scripts/cargo-lock.sh test --release -p ws-sim --test bestiary`: moves and rules whole, everyone lives a minute petted and fed, 24 promises kept. With `-- --ignored --nocapture`: three days in five biomes (`BIOMES="fen highcrag"` for others) and the same ground with and without the newcomers.

## Known gaps
- Fig jungle, singing mesa and saltflat were not found within 8 km of the origin of the default seed, so their animals were only tested spawned by hand.
- Carried things on two-legged and floating bodies do not follow a death pose exactly.
- Horses, cats and dogs share `body.rs`'s four-legged frame; differences come from proportions and `carry`.
- `docs/build/bestiary_gen/*.py` wrote the files first; the .ron files are the truth.
