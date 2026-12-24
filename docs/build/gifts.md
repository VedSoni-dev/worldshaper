# Gifts, Wonder and worth (docs/GIFTS.md as built)

Code: `ws-create/src/worth.rs` (pure), `ws-sim/src/gifts.rs` (the doors the sim calls), `gifts_core.rs` (state, facts, paths; reads only `WorldRead`), `gifts_words.rs` (vocabulary), `gifts_tests.rs`. Data: `ws-content/content/gifts/*.ron`.
Creative returns early from every function here (`gifts::free`): no gate, no price, no substitution, no jar, no gift list.

## Nothing from nothing (`worth.rs`)
Every thing has a `Worth { total, value, hard }`, computed from its own definition (never law-changed properties, never AI):
`total` motes = kind base (2 block or item, 30 creature, 20 spell) + Value x 10 + Hard^2 / 40 + weighted properties / 5 + rules + what it drops or places; creatures add hp / 2 + damage x 4, spells power x 2 + radius x 4. `value` = the Value part (what villagers trade by). `hard` = Hard.
A making may give out no more than went in, on three channels at once: `total` and `value` add up over the offering, `hard` is the hardest thing offered (bare hands: 10). **Wonder is the only thing that buys the difference**: 1 Wonder = 25 motes or 2 points of hardness, plus a fee for a new kind (describe 2, fuse 1, nothing for a thing that already exists).
- Enough offered: made as asked. Blocks come out 1 to 4 at a time, as many as the offering pays for.
- Not enough: the draft is shrunk to the first tier that fits (75 % "Thin", 50 % "Glass", 25 % "Paper", 0 % "Pretend"), under its own key (`sword.glass`), so the cheap one can never be re-registered into the real one. The page says what was offered and what the real one takes: "...found 1 stick. So here is a pretend diamondsword: it will fool a fenhen, not a trader. The real one would take 83 more Wonder, or an offering like 2 harrow."
- Not even the fee, or nothing for a pretend one: refused, with a line of its own for life, spells and matter.
- `tame`: free and always on. A thing that multiplies (Spread, Breeds, rules that copy itself) is marked down to Value 10 / Hard 40 and may only leave common things behind; a rule that would hand out anything finer without end is taken out, and so is one that hands out a thing the world cannot price yet.
- `settle_with`: things a sentence invents on the way ("a tree that grows gold apples") are priced with it; the part given without end is marked down to common.
- `dismantle`: at most 60 % of the parents or of one output's share of the recipe, never anything harder or finer than the thing. `transmute`: the target if it is no finer, else the closest registered thing the source can pay for. `clamp_to`: an AI may restyle a forming draft, never enrich it. `bill`: the blocks of a building; raising takes them from the pack.
- Trade is ws-mind's and goes by Value alone, which is why `value` is its own channel.

Tests (`scripts/cargo-lock.sh test --release -p ws-create worth::`, 8 pass): 1 000+ fusions over 34 things spread across all of content with 0, 5 and 40 Wonder, then two more generations of fused creations; 18 sentences x 4 offerings x 4 jars; every recipe taken apart; 1 600 turnings; and an exhaustive search over small packs (fuse, take apart, turn, describe, trade at par, five steps deep): **5 900 packs, 199 750 steps, no profit**.

## Wonder
Tenths, paid only the first time a fact is true of a subject (`Wonder(fact, kind, tag, tenths)` lines; the best matching line counts). Nothing repeats, so nothing can be farmed: the test repeats a set of deeds 1 000 times for zero gain. A new creation pays 0.5 and costs at least 1. Things the player made do not count as met. `Dial::XpWonder` scales gains. Spent by `settle` (makings), `cast_price` (power over 60: 1, over 80: 2), `write_law` (12).
Measured: 18 Wonder in the first scripted minute of a real Classic world (27 things met, 3 places, 1 biome); 426 to 648 over thirty modelled hours.

## Vocabulary (`gifts::hear`)
`met` holds every block within a few metres of the player, every creature within 14 m, everything carried, crafted or broken. A noun for stuff or a living kind that is not in `met` becomes the met thing with the closest properties; nouns for shapes (sword, house, hat) always pass. A word with no thing of its own (diamond, dragon) counts as known once something met has 60 % of its two strongest properties. Behaviours listed as `Behaviour(act, word, seen, cousins)` must be witnessed (a fact, or a met thing with a property); until then the first known cousin is used. Measured on a beginner: "a keening sword" -> "a glass sword", note "You have never seen keening. The world guesses: glass."; "a wolf that explodes" -> "a woolback that push".

## Gifts
Events and a look around once a second become **facts** (key, subject, size, place). `Counter` lines count facts (filters: subject, tag, distinct, at a found landmark, near a found structure with a tag, during a weather, minimum size). A `Path` is a list of needs (`Count`, `Has(gift, level)`, `Others(n, level)`, `AllHeld(level)`, `Hours(n)`) plus its scene: title and text for the history book, lines for villagers within 14 m, fx, sound. A gift lost (`gifts::give_up`, or any crate or rule recording `gift.lose.<gift>`) can only come back by a path not used before. A law tagged `dim_<gift>` / `lift_<gift>` takes or adds a level while it is in force. `Pace(first: 18, gap: 12)`: no gift in the first 18 minutes, 12 minutes between two.
Fact keys: met got broke placed felled ignited exploded hurt_by struck killed tamed fed spared died came_back slept ate crafted harvested planted moved found found_built entered said claimed spread crowd_believes village_believes gave helped gave_magic traded got_magic stole rang created fused imagined cast cast_clean saw_cast miscast survived_miscast omen law_born law_mine belief_law law_changed phase dawn_high storm_out weather season base recorded.
55 paths, at least two per level of every gift (the data test enforces it). Level 1: Joining = midnight among The Count / give a villager two magical things / struck by lightning in a storm. Imagining = sleep under the Founder's Oak with 25 kinds seen / two ruins and 40 kinds (the chronicler's page). Kinship = 5 species tamed / a giant spared / three beaten predators let go. Spellcraft = three casts witnessed / magic bought or stolen. Raising = 60 blocks laid in Wrenfold / 40 put back near a ruin / a 150-block home and 25 things made. Lightness = feed a skyray twice / dawn at y 150 or higher under open sky / six falls. Weathering = three storms outdoors / a storm giant's horn or pinion. Voice = a belief of yours becomes law / three sayings spread and six villagers helped. Lawspeaking = ten laws lived under / three caused and one judged. Level 3 of Lawspeaking needs every held gift at 2, four held, and 30 hours.

## Doors for the sim (all in `gifts.rs`)
`level` / `may(gift, level)`, `needs(cmd)` and `allow(cmd)` (one check for every Command, by mode and by the `powers` option), `price` (no side effect), `settle` / `settle_parts` (shrinks the draft, takes Wonder and, for a description, what is held: never a tool, weapon or armour), `offer` (all or nothing), `spend`, `refund`, `hear`, `enrich_cap`, `cast_price`, `write_law` (gift, 12 Wonder, six days' rest), `raise` (gift, size 160 / 700 / any, takes the bill), `weather_needs`, `transmute`, `dismantle`, `voice`, `law_sight`, `obeys`, `give_up`, `views`, `hint`, `wonder`, `step`.
Powers option: Earned = as above. Given = every gift at 3 from the start; worth and Wonder still apply. None = every power command refused ("This world was made without gifts").

## Thirty hours, eight playstyles
`scripts/cargo-lock.sh test --release -p ws-sim --lib gifts::tests::playstyles -- --nocapture`. This is a **model**: each style is a table of hourly rates (`styles()` in gifts_tests.rs) fed as facts into the same state machine the game runs; it is not recorded play. Storms use the measured natural rate (0.58 an hour from time.rs); laws are assumed at 1.4 an hour.

| style | first | third | at 1 h | at 5 h | at 15 h | at 30 h | Wonder left / earned |
|---|---|---|---|---|---|---|---|
| explorer | 0:36 | 5:05 | Jo1 Im1 | Jo2 Im1 | Jo3 Im3 Ra2 Li1 We1 La1 | Jo3 Im3 Ra2 Li2 We2 La1 | 488 / 648 |
| builder | 0:28 | 4:20 | Im1 Ra1 | Im2 Ra1 La1 | Im2 Ra3 La1 | Im3 Ra3 Li1 We1 La2 | 325 / 441 |
| farmer | 0:31 | 5:00 | Im1 | Im1 Ki1 Ra1 | Im2 Ki2 Ra1 Li2 La1 | Im3 Ki3 Ra1 Li2 We1 La1 | 312 / 428 |
| fighter | 0:39 | 5:13 | Ki1 | Ki1 | Ki1 Li1 We2 La1 | Ki1 Li1 We3 La1 | 532 / 532 |
| mage | 0:37 | 4:31 | Sp1 | Jo2 Im1 Sp2 | Jo2 Im3 Sp3 La1 | Jo2 Im3 Sp3 Li1 We1 La1 | 88 / 426 |
| talker | 0:37 | 3:21 | Sp1 | Jo1 Sp1 Vo1 | Jo2 Sp1 Ra1 Vo2 La2 | Jo2 Sp1 Ra1 Li1 We1 Vo3 La2 | 445 / 485 |
| miner | 0:33 | 6:01 | Im1 | Im2 Li1 | Im3 Sp1 Ra1 Li1 La1 | Im3 Sp1 Ra1 Li1 La1 | 294 / 470 |
| stormwalker | 0:36 | 5:16 | Jo1 | Jo2 Li1 | Jo2 Li2 We2 La1 | Jo2 Li2 We2 La1 | 420 / 464 |

Targets asserted by the test: first gift inside 18 to 40 minutes, third inside 2.5 to 7 hours, nobody complete at 30 hours, no written law before 30 hours, at least 4, 6 and 7 different sets of gifts among the eight at 2, 5 and 30 hours.

## Tuning
- A gift comes too early or late: change the number in its `Path` needs, or `Pace`. A style has nothing to do early: add a `Path` (and a `Counter` if nothing counts the deed yet). No code.
- Makings feel too dear or too cheap: `MOTES_PER_WONDER`, `HARD_PER_WONDER`, the two fees and `VALUE_MOTES` at the top of worth.rs. Shrink steps: `TIERS`.
- Too much or too little Wonder: the `tenths` on the `Wonder` lines. Blocks (0.3 each) and recipes (0.4 each) are the bulk.

## Known gaps
- The playstyle table is a model. Real numbers need recorded play; the first-night assumption (people read the hint and try the Oak, The Count or the magician between minute 15 and 50) carries the "first gift" row.
- Differences from the examples in GIFTS.md: Weathering 1 is three storms, not five (five takes 8.6 hours at the natural storm rate even standing in every one); "wake the altar" is keeping midnight among the stones; "a magician teaches you" is giving any villager two magical things (the sim does not say who is a magician); the chronicler's page is two ruins found plus 40 kinds seen.
- `Command::NudgeLaw` (Lawspeaking 2: 10 points of strength, 2 Wonder, never a locked law) and `Command::Dismantle` (one of a slot; Joining 1 for things made by words or fusion) are wired: `gifts::nudge_law`, `gifts::take_apart`. Voice and Kinship 2 are numbers nobody reads yet (`voice`, `obeys`). Turning has a function and tests but no spell calls it.
- Villagers gossip about a gift for twenty minutes (one bubble a minute within 10 m); ws-mind does not yet remember `GiftEarned`.
- ws-mind's prices move with belief and friendship (a believer credits up to three times Value), so buying low and selling high between villagers is possible without making anything. That is trade, not creation; worth keeps makings from adding Value to it.
- Worth reads base definitions, so a law that changes Value changes prices but not what a making costs.
- The fighter model holds one gift from 0:39 to 5:01.
