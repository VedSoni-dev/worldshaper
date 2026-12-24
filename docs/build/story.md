# The mystery and the errands (`ws-law/src/story*.rs`, `quests*.rs`; glue `ws-sim/src/story.rs`)

`World::story: ws_law::story::Story` holds cards, threads, act, Hearing, ending and `errands: quests::Errands`. The sim calls `ws_sim::story::step` after the Director each tick; it runs `Story::step(w, law, events, ops)`, then the echoes, then drains `story.out` (titles across the sky, lines for the talk box, claims for `MindState::seed_belief`). Saved as blob `story`; `places` (from `Generator::story_places`) is derived, set once Act I opens.

## Content
| file | struct |
|---|---|
| `content/clues/*.ron` | `ClueDef` (72+ cards; any one `Find` is enough; `classic: true` = needs Wrenfold), the nine have a `leaf` |
| `content/story/threads, truths, acts, endings, voice` | `ThreadDef`, `TruthDef` (`needs`, `min`, `leaves` = leaves that must be found first), `ActDef`, `EndingDef`, line pools |
| `content/quests/wrenfold.ron` | authored `ErrandDef` |
| `content/quests/gen.ron` | `GenDef`: a fact (`Src`) and an errand with `{who} {thing} {things} {what} {place}`; its coordinates are relative to the place of the fact |
| `content/quests/favours.ron` | temporary laws given as thanks |
`ws-law` tests `story::tests` check every reference, text length, and that all truths can be reached without the Classic valley.

## How it runs
- **Cards**: one per 8 s at most, the rest wait. `Landmark`, `Said`, `Gave`... come from events; `Opened`/`Box` from `Recorded { opened.<structure> }`, which the glue emits when the player opens a crate there. Leaves come from their own strongbox at any time, from beasts and people only from Act II.
- **Acts**: I = 2 cards and 5 minutes; II = a leaf, or an hour with 14 cards (or 6 cards and 2 threads); III = every leaf that exists in this world.
- **Never lost**: the act's thread in Errands names the nearest unfound place by bearing and walking time. Three wrong threads in a row earn a hint. No map marker until the great book itself.
- **Leaves** raise a gift (`gift.raise.*`), go into the history, and are later contradicted by their denier when the two meet.
- **The Hearing**: within 26 m of `the_struck_page` in Act III: nine candles, three witnesses built from the world (worst law, person given most, strangest creature), the question. Endings take two strokes on the page (tear red / set a block) so a dropped torch decides nothing; `share` = give the history book to somebody, or say it ("take the pen"). Each leaves a law under "Your choice", blocks, and lines for the days after.
- **Errands**: open by being said, found or caused; end by facts. Goals of a way count in order; an `At` before another goal must still hold. Pacing constants on top of `quests.rs` (5 open, 3 asked a day, 4 min between, a generated one per 12 min). Authored ones happen once; generated ones may return after four hours.

## The nine Leaves as things (`story_pages.rs`, items in `content/items/story_pages.ron`)
- `leaf_heat` is the card, `page_heat` the item. Opening the strongbox puts the page in it (`Story::issue`, once ever); taking it is what finds the card. The glue looks for each page every 20 ticks in the pack, every 100 elsewhere, and calls `set_page`; the book comments (pools `page_*` in `story/voice.ron`).
- `Where`: Out, Pack, Ground, Crate, Beast, With (a person), Tray, Lost. Somebody given a page keeps it, has something to say a day later (`Leaf.given`) and hands it back when asked. A page that cannot be found any more comes ashore after a day: Glasswater's islet in the Classic valley, its first place elsewhere. No page can be lost for good.
- The Hearing takes the pages you bring, one candle each. With fewer than nine it waits about 45 s, says so, and begins anyway.

## Read it as a player
`scripts/cargo-lock.sh run --release -p ws-sim --example echo_lives -- [friend|killer|maker|finale|sword|healer|all] [hours] [--seed N] [--cards]`

## Known gaps
- Mind's own affinity does not move with an errand's `regard`; gifts already move it.
- `Src::Hungry` has no template: villagers' `hunger_pct` is always 100 in the sim.
