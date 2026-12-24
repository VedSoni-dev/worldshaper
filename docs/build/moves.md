# Moves, bosses, the Nemesis, strangers and companies

Code: `crates/ws-sim/src/{moves,moves_run,moves_player,bosses,nemesis}.rs`; the scripted fighter `bosses_bot.rs`, tests `bosses_tests.rs`.
Data: `content/moves` (a library, b shipped species, c bosses, d_strangers, e_weapons), `content/bosses` (giants, story),
`content/creatures/{horrors,folk,story_bosses}.ron`, `content/items/{horror_drops,folk_drops,story_relics}.ron`.

## A boss is one record (`BossDef`)
| Field | Meaning |
|---|---|
| `phases` (3) | `title`, `moves`, `gap` (ticks between moves), `arena` ops when the phase opens. 66 % and 33 % of health |
| `trick` | any of `when` makes it helpless for `window` ticks, `bonus` % extra damage, then `cd`. `hint` the first time it works, `clue` after a minute without it |
| `peace` | all of `when`, `need` checks (one a second), no blow for 10 s. `keep: true` = a deed that is not forgotten (a bell, a rush faced). While it works, everybody it called stands still too |
| `finish` | it kneels (`cue`); hit it within 5 s = the ending; do not = it is spared |
| `tough`, `bite` | percent of its endurance and bite. Healing from its own rules is slowed by `tough` too. **Tune length with `tough`** |
| `music` | `boss`, `grief`, `wonder`: becomes the title style `boss`, `boss_grief`, ... `boss_grief_felled` |
| `hours`, `returns`, `gentle`, `story`, `leaf`, `author` | when it is there, days before it is back, never starts it, once per world, whose Leaf, borrows moves from your own history |

Rules of the controller: a blow cannot skip a phase; a reeling boss takes a quarter; it uses each move of a phase before repeating;
its own content rules cannot send it wandering during a fight; more than 14 m outside its arena, or in a pit it dug, it is put back.
Story bosses are species `echo`, `reflection`, `weight`, `hour`, `tide`, `author` (weight 0: they only stand in `arena_<key>`).

## The table (`bosses_report`)
`scripts/cargo-lock.sh test --release -p ws-sim --lib bosses_report -- --ignored --nocapture` (about 2 s; `BOSS=<key>` for one, `TRACE=1` for a log).
The bot wears harrow, carries 6 salves, reacts after 5 ticks, guesses at a move it has not seen, still slips 14 % of the time.
Each cell: seconds to the last blow, health lost (of 100, healing included), deaths. Every fight reaches phase 3.

| Boss | Gentle | Fair | Hard | Brutal | Fair, trick not worked on purpose | Without a blow |
|---|---|---|---|---|---|---|
| barrowlord | 88 s, 49, 0 | 56 s, 85, 0 | 103 s, 171, 0 | 63 s, 239, 0 | 101 s, 168, 0 | Spared, 27 s |
| mistmother | 134 s, 73, 0 | 80 s, 145, 0 | 118 s, 246, 0 | 149 s, 545, 1 | 158 s, 196, 0 | Spared, 25 s |
| strawking | 100 s, 40, 0 | 109 s, 86, 0 | 107 s, 121, 0 | 123 s, 246, 0 | 126 s, 105, 0 | Spared, 25 s |
| moonmoth | 125 s, 7, 0 | 101 s, 20, 0 | 107 s, 48, 0 | 92 s, 49, 0 | 91 s, 24, 0 | Spared, 27 s |
| thunderhoof | 77 s, 27, 0 | 77 s, 103, 0 | 86 s, 278, 0 | 96 s, 244, 0 | 119 s, 142, 0 | Spared, 28 s |
| noontyrant | 93 s, 32, 0 | 77 s, 87, 0 | 90 s, 226, 0 | 96 s, 137, 0 | 226 s, 147, 0 | Spared, 27 s |
| unmoored | 99 s, 48, 0 | 98 s, 152, 0 | 104 s, 197, 0 | 196 s, 286, 1 | 117 s, 106, 0 | Spared, 25 s |
| pilgrim | 106 s, 62, 0 | 123 s, 113, 0 | 119 s, 127, 0 | 174 s, 516, 1 | 139 s, 188, 0 | Spared, 49 s |
| pinefather | 97 s, 60, 0 | 117 s, 107, 0 | 117 s, 163, 0 | 124 s, 246, 0 | 133 s, 124, 0 | Spared, 28 s |
| hollowhorn | 80 s, 41, 0 | 83 s, 130, 0 | 85 s, 223, 0 | 86 s, 234, 0 | 177 s, 240, 0 | Spared, 23 s |
| snowsleeper | 107 s, 59, 0 | 103 s, 129, 0 | 135 s, 236, 0 | 154 s, 305, 0 | 183 s, 117, 0 | Spared, 21 s |
| shardmother | 84 s, 53, 0 | 84 s, 117, 0 | 85 s, 158, 0 | 94 s, 308, 0 | 170 s, 207, 0 | Spared, 22 s |
| slagmother | 104 s, 72, 0 | 87 s, 183, 0 | 98 s, 316, 0 | 115 s, 384, 0 | 87 s, 183, 0 | Spared, 25 s |
| capfather | 47 s, 50, 0 | 55 s, 131, 0 | 64 s, 240, 0 | 73 s, 290, 0 | 118 s, 329, 0 | Spared, 25 s |
| echo | 109 s, 41, 0 | 92 s, 91, 0 | 100 s, 172, 0 | 118 s, 99, 0 | 143 s, 157, 0 | Spared, 27 s |
| reflection | 81 s, 31, 0 | 85 s, 68, 0 | 96 s, 90, 0 | 102 s, 151, 0 | 91 s, 65, 0 | Spared, 23 s |
| weight | 98 s, 68, 0 | 106 s, 98, 0 | 121 s, 205, 0 | 89 s, 203, 0 | 113 s, 136, 0 | Spared, 25 s |
| hour | 109 s, 47, 0 | 92 s, 32, 0 | 123 s, 169, 0 | 97 s, 207, 0 | 148 s, 33, 0 | Spared, 35 s |
| tide | 87 s, 47, 0 | 85 s, 108, 0 | 88 s, 183, 0 | 102 s, 245, 0 | 85 s, 108, 0 | Spared, 25 s |
| author | 145 s, 38, 0 | 142 s, 102, 0 | 140 s, 217, 0 | 151 s, 327, 0 | 200 s, 197, 0 | Spared, 27 s |

The trick is worked by the bot with a player's means (drops the salt, places the lamp, wets it), not by walking it to the arena's lever.
`boss_content_is_whole` checks separately that each arena holds the blocks its trick needs. The Noon Tyrant without shade is hard, not hopeless (armour 80, the sun mends it by 5): it falls in 226 s on Fair, three times as long as with shade.

Giants that only walk stop at 0.62 of their scale from the player (`creatures::room`), so there is something to see besides the belly; their moves still go through.

## Habits
`Unwatched` (new): cannot move or finish a tell while the player looks at it with nothing solid between (tallwait, nearer tree, caryatid).

## Companies (folk.ron)
Leaders bring the others with a `Born` rule; members have weight 0. Roles are rules on signals: `toll_drum`, `toll_charge`, `toll_paid`,
`toll_rout`, `barrow_drum`, `barrow_rout`, `keeper_wake`. Pay the captain with anything worth 10, or hold a toll token.

## Weapon strings
Three blows, chosen by the held item's icon, then by its handling. The third counts as heavy: it breaks a raised shield.

## Bugs found on the way (fixed)
- `rules.rs::ent_ref`: dropped items had no properties and creatures never "held" anything, so every rule about salt on the ground, a paid toll
  or `Holding(who: Me)` was dead for all shipped creatures.
- `creatures.rs::think`: the player pushed the one noticed item out of a full list.
- A fleeing herd re-alarmed itself for ever and left the country; only the one that saw the danger calls now.
- `spawn.rs::range_room`: at 0 % creatures there was no room for young.
- Ringing a bell by hand did not send `bell_rung`; `moves::facts` does now.
- `Status::Lift` and the Unmoored's blow threw people high enough to die of the fall.

## Known gaps
- Not seen in the running game; all numbers are headless.
- Horrors and guardians spawn by biome and depth. Nothing ties a guardian to a particular ruin.
- The horrors' dread comes from sound and timing; volumes and the look of each body want a pass in the real renderer.
