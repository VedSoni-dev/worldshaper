# Echoes (`ws-law/src/echo*.rs`, `content/echoes`; glue `ws-sim/src/story.rs`)

Design: docs/ECHOES.md. `World::echo: EchoState`, stepped after the story, saved as blob `echo`.
| file | what |
|---|---|
| `echo.rs` | state, registers of people / pets / made things, what counts as a weighty deed (`observe`, `sense`), `quest()` for the Errands ribbon |
| `echo_run.rs` | growth, blooming, ways out, the thread written back into the book |
| `echo_graph.rs` | who fills a slot, and the words for it |
| `echo_defs.rs` | content structs, loader, craft checks |
| `content/echoes/steps.ron` | growth steps and signs; first fitting step per event wins, so particular before general; `note` may hold variants split by ` \| ` |
| `content/echoes/lines*.ron` | more lines for a step, by deed: `(step, deeds, notes, says)`; one written for the deed comes before one for any |
| `content/echoes/remarks*.ron` | what neighbours say to your face: pools `<deed>.kind`, `<deed>.hard` (deed in small letters), and those ws-sim names (`boss_felled`, `saved_life`, `errand_done`, `thing_kept`...) |
| `content/echoes/blooms_*.ron` | bloom shapes; `laws.ron` law bodies |

## How it runs (beats of 100 ticks)
- `sense`: positions, time, weather, promises, abandoned animals, lost things. `MindView::graves` and `beasts` bring in what ws-mind and the creatures already decided (seen or not, blamed, heir, successor, the spared, the orphaned), so an echo never contradicts the village.
- `grow`: this beat's events against each growing seed. At most 5 signs, a minute apart.
- `bloom_beat`: one bloom at a time. Large: seed 2 days old, 125 min apart; small: 1 day old, 18 min apart (`BIG_GAP`, `SMALL_GAP`, `FIRST`). Good and bad take turns when both are ripe. A shape is not reused until 48 others have been. Blooms among people wait for daylight unless they ask for the night.
- A bloom automatically requires every slot its ways out and its words name (`needs`), so a missing person means another shape, never a broken sentence. `fierce: true` = only for hunters.
- While it is open, the Errands ribbon lists the ways out. The history gets the whole thread only after the answer. An answered seed may plant another, which says how it began.
- At most 3 growing seeds per kind of deed (people killed, giants and gifts of power excepted): more of the same only adds weight.
- Creative: made things echo only if `EchoState::creative` is set.

- **No line twice in a life**: `told` holds a hash of every template used. A step with nothing new to say grows the seed and leaves no note, so the thread skips empty days; a sign that is speech does not happen without an unused line. The loader refuses a line written twice.
- **Remarks**: after an answered echo, a boss, a rescue, a tamed predator, a Leaf given or an errand, up to two lines wait for a grown neighbour within 7 blocks, 75 s apart at least, never the one it is about.
- **Power has gravity**: a bloom may carry `force:` Want, Copy, Adapt, Cost or Wake. A made thing is pulled to the forces it has not felt (`ItemRow::felt`), harder the better known it is. Every 40 uses is a new deed. A lent thing can be asked for ("give it back"): at once on the first two days, then only on the second or third asking.
- The heaviest deeds (weight 90 and up) wait four days for a large bloom before they settle for a small one.

## Proof
`echo_lives` fails if a line is told twice, if saving changes anything, if the `sword` life misses one of the five forces, a loan or the lake, or if in the `healer` life nobody is blamed and brought to your door.

## Ready for Descendants (v1.1, not built)
`EchoState::stories()` keeps every deed, its people and how it ended; `MindState::about(id).ties` the families (settlers too), `MindState::graves()` the dead, their heirs and who was blamed. All are saved and keyed by villager key, not entity id.

## Signals
`echo_bloom`, `echo_out` (for sound), `echo_nemesis` (crowns the creature if there is no Nemesis), `echo_grudge` (two people begin to call you dangerous).

## Known gaps
- Made things are tracked per kind, not per stack.
- `Tale`s are spoken by whoever stands nearest; ws-mind has no topic for free text, so they do not spread as beliefs.
