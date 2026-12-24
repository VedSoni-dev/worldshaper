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
- **Attention** (`ws-law/src/attend.rs`): seconds spent at each deed, half-life 30 divergence-minutes. Walking, swimming, finding, eating, sleeping and standing about are background. The busiest deed weighs 300, the rest down to 60 by their share, the background 20, leaving things alone 15. If three quarters of somebody's time goes to nothing in particular, the background is who they are and weighs 240, or 100 if they do have a trade that takes a twentieth of it. A deed whose verb already has a law counts for less, so a trader who also gives and talks hears about all three.
- **Rank** = ripeness x weight, with a grain of chance that comes from when the pressure began. It orders omens, slots, the first law and the Forming page.
- **At most one law in four from the background**, unless that is the person, or a slot has stood open three times its patience with nothing else in sight. Background laws do not grow up by themselves either.
- **The first law**: things done on purpose come first even half ripe; whoever leads in the afternoon gets an omen in time for the bell.
- **The Director** gets a turn every fourth slot, or when nothing of the player's own is near. What the settlers did may bring a visit, never a law. Only a belief the player started can be answered.
- **Magic** that would write a lasting law less than 25 divergence-minutes after the last one wears off in a day.
- **`content/laws/hours.ron`**: thirteen laws fed by one way of spending time each (fusing, describing, fighting, burning, stealing, trading, feeding, farming, fishing, talking), so nobody depends on having met the right creature.
- Test: `ws-law/tests/laws.rs` `background_deeds_cannot_beat_an_active_signature`.

## Before and after
24 people, one valley. Before: `shots/play/all60.json`. After: `m10`, `h10`, `h10d` (second dice), `l10` (5 h). Before is not quite like for like: the bots did little then, and temporary laws are counted in it.

| 1 hour | Target | Before | After | Second dice |
|---|---|---|---|---|
| Worlds sharing the commonest law | 6 or fewer | 24 | **8** | **7** |
| Different first laws | 14 | 3 | 19 | 20 |
| Laws in common, mean | under 8 % | 24 % | 3.7 % | 3.7 % |
| Worst pair | under 35 % | 80 % | **60 %** (liar, prophet) | **57 %** |
| Pairs at 35 % or more, of 276 | 0 | not counted | **9** | **8** |
| Active people 45+ from the start, of 21 | 21 | 1 | **6** | **7** |
| Distance from the start, mean (range) | | 33 (24-46) | 43 (30-55) | 41 (30-54) |
| No law of their own in the first two | 0 | not counted | **3** (thief, trader, warrior) | **2** (fisher, trader) |
| Lasting laws | 3-7 | not counted | **4-8** | **4-9** |
| Bot deaths, all 24 together | | 159 | 38 | 56 |

Bold = target missed. 10 minutes: 19 different first laws, 21 of 24 their own. 5 hours: distance 59-78, mean 69 (target 60+; one world at 59), 13-27 laws (promise 14-22), 5.9 % in common. The same person with other dice shares 53 % of their laws.

**About the ruler.** Two things changed in how worlds are measured, not in the worlds. Placed and dug blocks used to count for almost nothing because of a wrong scale (`sig.rs`, K 200 000 -> 1500); without that part the lowest world is 27 instead of 30 at one hour, and 56 instead of 59 at five. The matrix leaves out laws whose cause is the world itself (`story.noon_oak`).

## Still weak
- People who talk share the talking laws. Liar and prophet even preach the same sentences.
- At one hour the distance is mostly laws and herds. Herds give every world the same 9 points, so 45 needs four or five laws with real reach.
- Fishing with a rod raises no event, so only fish that are killed count. The plain hoe does nothing when used; only the breast plough tills.
- Deaths at 5 h: 264 for 24 people, 48 of them the miner's. Bots neither shelter at night nor choose their fights, so this does not say whether the game is too hard.
