# Echoes (`ws-law/src/echo*.rs`, `content/echoes`; glue `ws-sim/src/story.rs`)

Design: docs/ECHOES.md. `World::echo: EchoState`, stepped after the story, saved as blob `echo`.
| file | what |
|---|---|
| `echo.rs` | state, registers of people / pets / made things, what counts as a weighty deed (`observe`, `sense`), `quest()` for the Errands ribbon |
| `echo_run.rs` | growth, blooming, ways out, the thread written back into the book |
| `echo_graph.rs` | who fills a slot, and the words for it |
| `echo_defs.rs` | content structs, loader, craft checks |
| `content/echoes/steps.ron` | growth steps and signs; first fitting step per event wins, so particular before general; `note` may hold variants split by ` \| ` |
| `content/echoes/blooms_*.ron` | bloom shapes; `laws.ron` law bodies |

## How it runs (beats of 100 ticks)
- `sense`: positions, time, weather, promises, abandoned animals, lost things. `MindView::graves` and `beasts` bring in what ws-mind and the creatures already decided (seen or not, blamed, heir, successor, the spared, the orphaned), so an echo never contradicts the village.
- `grow`: this beat's events against each growing seed. At most 5 signs, a minute apart.
- `bloom_beat`: one bloom at a time. Large: seed 2 days old, 125 min apart; small: 1 day old, 18 min apart (`BIG_GAP`, `SMALL_GAP`, `FIRST`). Good and bad take turns when both are ripe. A shape is not reused until 48 others have been. Blooms among people wait for daylight unless they ask for the night.
- A bloom automatically requires every slot its ways out and its words name (`needs`), so a missing person means another shape, never a broken sentence. `fierce: true` = only for hunters.
- While it is open, the Errands ribbon lists the ways out. The history gets the whole thread only after the answer. An answered seed may plant another, which says how it began.
- At most 3 growing seeds per kind of deed (people killed, giants and gifts of power excepted): more of the same only adds weight.
- Creative: made things echo only if `EchoState::creative` is set.

## Signals
`echo_bloom`, `echo_out` (for sound), `echo_nemesis` (crowns the creature if there is no Nemesis), `echo_grudge` (two people begin to call you dangerous).

## Known gaps
- Made things are tracked per kind, not per stack.
- Kin, friends and rivals come from the authored villagers; settlers of the wild have only heirs, witnesses and successors.
- `Tale`s are spoken by whoever stands nearest; ws-mind has no topic for free text, so they do not spread as beliefs.
