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
| a whole animal frame (`beasts.rs`, four legs only) | cat big_cat lion tiger dog fox horse zebra bear panda |
| makes an animal of a plain body | whiskers curled_brush flippers scaly_snout log_snout monkey_face owl_disc bat_ears puffin_bill broad_wings |

Small rules of the plans: `heads` on a Dragon = more necks. `wings` on a Worm = swimmer with flippers and flukes. `ears` on a Worm = feelers. A Swarm with `eyes: 0` is seeds, `eyes: 1` is music notes. A Dragon with `mane` or a fur pattern has moth feelers. A gentle Worm (Aggressive < 45, Dread < 30) has a face, a gentle Shade has one under the hood; the others keep a maw and a void. Gentle creatures keep dark eyes with a spark at night, the rest stare back white.

## Animal frames (`entities/beasts.rs`)
Own legs with a hock, chest and loins that bend, muzzle, neck, ears and gait per kind. Poses: cats and dogs sit on their haunches, curl up asleep nose to tail; big cats and bears lie flat; bears sit upright; horses sleep standing with one leg resting. Tails and ears speak: cat tail up = glad, lashing = angry, bottle brush and arched back = afraid; dog wags fast and bows = glad, stiff and high = angry, tucked = afraid, head tilt = curious; ears go flat for anger and fear. `--poses` on the bestiary example draws all ten.

## The frightening ones (`entities/horror.rs`)
`body::grim` decides: bones, a mouth of 3 or more or no eyes at all always; else Dread >= 30 or Aggressive >= 45 on the stranger plans, Dread >= 30 on two-legged and wisp spirits, Dread >= 35 with glowing, single or no eyes on anything. Such a body never blushes or smiles, holds still and then has moved (`held`; `twitch` makes it do so more often), and gets its own model: folded-over stalker, crooked skeleton with a loose jaw, hooded shroud, bare white face in hair, hand-walking centipede, high-kneed spider, leafless tree, a crowd in the shape of a person, a bell of singers.
Eyes by number: 0 = skin where eyes should be, 1 = one hole, 2 = one of four wrongnesses (fixed per species), more = scattered pinpricks. Mouths: 0 none, 1 a small hole, 2 a slit too long, 3 a grin round the head, 4 the face splits, 5 on the belly.
Judge them where they are met: `scripts/cargo-lock.sh run --release -p ws-render --example dread -- <dir> --ron <file> --keys a,b` renders 20, 10 and 5 m at night in fog with a lantern, through the real renderer.
The lantern in the player's hand now lights creatures too (`Entities::build`).

## Writing rules for creatures: what bites
- `Touched` on a creature = somebody stands against it (the player, a person, another animal), noticed twice a second near the player; give the rule a cooldown. `Used` = the player's right click (`Other` = player), the word for petting, winding, scratching.
- `Every`, `DayPhase`, `Weather` have no `Other`. Heal or move the player from `Sees`.
- `Ate(what: (kinds: 8))` = fed by hand. Tag `predator` + damage takes meat, the rest anything but meat.

## Keeping the land the same size
Nothing adds room: cells keep 12 grazers, 3 hunters, 8 dark. Weights are 1 to 7 against 8 to 30 for the staples, most live in the wild biomes, giants are rare: a fighting one can hold one cell in 48, a gentle one (Aggressive < 40, no boss record: riverlong, strollhill, keepwhale) has exactly one home in every 512 m square that has ground for it, from the first day. `ws_sim::spawn::nearest_homes` reads from the seed where the nearest of anything lives; test `how_far_to_each` prints it. Every rule that makes an item or a block has a budget of 1 to 8 and a density test or a day's cooldown.

## Checks
`scripts/cargo-lock.sh test --release -p ws-sim --test bestiary`: moves and rules whole, everyone lives a minute petted and fed, 24 promises kept. With `-- --ignored --nocapture`: three days in five biomes (`BIOMES="fen highcrag"` for others) and the same ground with and without the newcomers.

## Read at 20 m, stand on the ground
- `carry` also takes `deer`, `ox` and `deer_<thing>` (a deer that carries something); frames now draw horns, spikes and manes. The older animals in base, land, deep, giants and wild use the frames.
- `horror::glim`: pale parts give back a little light from 7 m outward, so skeletons, spiders, the centipede and the drowned choir keep their shape in dark and fog. It is zero up close and by day.
- `body::settle` puts bugs, crabs, snakes, worms, spiders and centipedes on the ground by their lowest part, unless they fly, swim or hover.
- `--example bestiary` stands a 1.75 m villager beside each species (`--solo`: not) and names whatever floats or sinks more than a few centimetres. Tails of spirits, trailing threads and digging claws still show there; they are meant to.

## Known gaps
- Fig jungle, singing mesa and saltflat were not found within 8 km of the origin of the default seed, so their animals were only tested spawned by hand.
- Carried things on two-legged and floating bodies do not follow a death pose exactly.
- Fish and small gentle spirits all share one build each; they are clean but not very different from one another.
- `docs/build/bestiary_gen/*.py` wrote the files first; the .ron files are the truth.
