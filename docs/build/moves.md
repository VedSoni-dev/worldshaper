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
| barrowlord | 67 s, 27, 0 | 74 s, 59, 0 | 100 s, 188, 0 | 82 s, 272, 0 | 142 s, 125, 0 | Spared, 27 s |
| mistmother | 152 s, 127, 0 | 84 s, 130, 0 | 115 s, 281, 0 | 145 s, 449, 1 | 249 s, 322, 0 | Spared, 25 s |
| strawking | 103 s, 25, 0 | 98 s, 102, 0 | 109 s, 153, 0 | 123 s, 99, 0 | 97 s, 99, 0 | Spared, 25 s |
| moonmoth | 84 s, 6, 0 | 128 s, 39, 0 | 132 s, 20, 0 | 86 s, 50, 0 | 99 s, 20, 0 (Spared) | Spared, 27 s |
| thunderhoof | 74 s, 40, 0 | 76 s, 63, 0 | 78 s, 200, 0 | 85 s, 208, 0 | 137 s, 167, 0 | Spared, 28 s |
| noontyrant | 74 s, 61, 0 | 68 s, 58, 0 | 63 s, 106, 0 | 78 s, 220, 0 | 165 s, 132, 0 | Spared, 27 s |
| unmoored | 91 s, 37, 0 | 103 s, 143, 0 | 98 s, 183, 0 | 98 s, 253, 0 | 104 s, 125, 0 | Spared, 25 s |
| pilgrim | 118 s, 48, 0 | 116 s, 125, 0 | 119 s, 178, 0 | 177 s, 547, 1 | 145 s, 165, 0 | Spared, 49 s |
| pinefather | 101 s, 56, 0 | 117 s, 110, 0 | 126 s, 141, 0 | 143 s, 289, 0 | 141 s, 168, 0 | Spared, 28 s |
| hollowhorn | 98 s, 42, 0 | 82 s, 136, 0 | 83 s, 196, 0 | 93 s, 264, 0 | 187 s, 226, 0 | Spared, 23 s |
| snowsleeper | 114 s, 41, 0 | 145 s, 112, 0 | 117 s, 207, 0 | 106 s, 184, 0 | 139 s, 252, 0 | Spared, 21 s |
| shardmother | 86 s, 40, 0 | 85 s, 156, 0 | 86 s, 161, 0 | 86 s, 139, 0 | 176 s, 281, 0 | Spared, 22 s |
| slagmother | 124 s, 119, 0 | 116 s, 293, 0 | 120 s, 300, 0 | 174 s, 694, 1 | 99 s, 254, 0 | Spared, 25 s |
| capfather | 59 s, 114, 0 | 83 s, 224, 0 | 61 s, 181, 0 | 85 s, 338, 0 | 100 s, 264, 0 | Spared, 25 s |
| echo | 94 s, 35, 0 | 94 s, 92, 0 | 89 s, 109, 0 | 109 s, 129, 0 | 99 s, 86, 0 | Spared, 27 s |
| reflection | 97 s, 20, 0 | 88 s, 85, 0 | 106 s, 98, 0 | 94 s, 101, 0 | 99 s, 96, 0 | Spared, 23 s |
| weight | 92 s, 49, 0 | 102 s, 152, 0 | 112 s, 177, 0 | 107 s, 300, 0 | 109 s, 134, 0 | Spared, 25 s |
| hour | 99 s, 42, 0 | 92 s, 64, 0 | 100 s, 205, 0 | 92 s, 265, 0 | 115 s, 154, 0 | Spared, 35 s |
| tide | 100 s, 29, 0 | 86 s, 104, 0 | 102 s, 203, 0 | 95 s, 211, 0 | 86 s, 104, 0 | Spared, 25 s |
| author | 152 s, 38, 0 | 162 s, 108, 0 | 156 s, 150, 0 | 182 s, 351, 0 | 169 s, 127, 0 | Spared, 27 s |

The trick is worked by the bot with a player's means (drops the salt, places the lamp, wets it), not by walking it to the arena's lever.
`boss_content_is_whole` checks separately that each arena holds the blocks its trick needs. The Noon Tyrant without shade is hard, not hopeless (armour 80, the sun mends it by 5): it falls in 165 s on Fair, more than twice as long as with shade.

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
