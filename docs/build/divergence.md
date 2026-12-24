# Making real worlds different (24 December)

The promise is that two people who play differently end up in different worlds. Mock tests said so; the real game did not. This is what was wrong, what decides it now, and how to measure it.

## How to measure
`WS_BIN=<copy> scripts/game-lock.sh headless --persona all --jobs 3 --minutes 60 --json shots/play/<name>.json`
- 24 people play the same valley. At the end stderr has the matrix: worst pairs, first laws, laws in most worlds, whose first two laws are about somebody else's day. The same is in the JSON under `matrix`; each run has `deeds`, `attention_s`, `lasting`, `pacing`, `distance_parts`, `death_causes`, `forming_all`.
- "In common" = laws both worlds have / laws either has, lasting laws only, `renown_loved_8` and `renown_loved_12` counted as one. `*` = about what that person mostly does.
- `--dice n`: the same person, the same valley, other small choices.

## What was wrong
1. **The bots hardly did anything.** What they were to bring along was refused (`CreativeGive` in Survival), so builders had no blocks and arsonists no striker. They could not eat from a slot they were not holding, so they starved with bread in the pack. They swept the view for a tree instead of walking to one. Fusers and dreamers had no gifts yet, so every attempt was refused.
2. **The world answered what everybody does.** Walking, finding places and leaving the village alone filled their laws as fast as an hour of felling did, and a tie went to the alphabet.
3. **The Director gave everyone the same law at 7:03**, for deer the settlers ate before the game began, and took every free slot the moment it opened.
4. **Slots were thrown away.** Herds that moved counted as distance, the world looked ahead of its curve, and the governor skipped the next law.
5. **Two dead ends in the game itself**: fires lit with a striker had no author, so no law about burning could ever form; and the striker's own rule ran out after four fires and tired for minutes.

## What decides it now
- **Attention** (`ws-law/src/attend.rs`): seconds spent at each deed, half-life 30 divergence-minutes. Walking, swimming, finding, eating, sleeping and standing about are background. The busiest deed weighs 300, the rest down to 60 by their share, the background 20, leaving things alone 15. If three quarters of somebody's time goes to nothing in particular, the background is who they are and weighs 240.
- **Rank** = ripeness x weight, with a grain of chance that comes from when the pressure began. It orders omens, slots, the first law and the Forming page.
- **At most one law in four from the background**, unless that is the person, or a slot has stood open three times its patience with nothing else in sight. Background laws do not grow up by themselves either.
- **The first law**: things done on purpose come first even half ripe; whoever leads in the afternoon gets an omen in time for the bell.
- **The Director** gets a turn every fourth slot, or when nothing of the player's own is near. What the settlers did may bring a visit, never a law. Only a belief the player started can be answered.
- **Magic** that would write a lasting law less than 25 divergence-minutes after the last one wears off in a day.
- **`content/laws/hours.ron`**: eleven laws fed by one way of spending time each (fusing, describing, fighting, burning, stealing, trading, feeding, farming, fishing), so nobody depends on having met the right creature.
- Test: `ws-law/tests/laws.rs` `background_deeds_cannot_beat_an_active_signature`.
