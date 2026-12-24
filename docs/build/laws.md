# Base laws (`crates/ws-content/content/laws/base.ron`)

80 `LawTemplate`s: the 40 of divergence.md 9, the 10 opening ladder laws of first-ten-minutes.md 6, and 30 more. Written against ws-law as described in `docs/build/law.md`.
Check: `scripts/cargo-lock.sh test --release -p ws-content --test laws_base` (8 tests). A draft can be checked before it is installed: `WS_LAWS_FILE=/path/draft.ron <test binary>`.
`python3 docs/build/laws_gen.py <out.ron>` reproduces the file byte for byte and is the easy way to retune many laws at once. The RON is the source of truth: port any hand edit to the script before running it again.

## What is in it
| Group | n | Laws (`a > b` = a grows into b) |
|---|---|---|
| Fauna | 14 | night_hunters > hunted_go_nocturnal > pack_remembers · prey_remembers > prey_grows_wary > herd_posts_sentries · waters_empty · butchers_shadow · gentle_hand > you_have_a_following · names_bind · pets_give_up · unwatched_multiply · carrion_calls |
| Flora | 9 | flinching_wood > trees_fear_axe > forest_walks · tended_woods · tired_soil · weeds_win · bees_move_in · scarecrows_work_nights · planks_remember |
| Earth | 13 | stirred_earth · stone_resents > deep_wakes · ore_hides · holes_fill · desire_paths > paths_form > roads_glow · waystones_wake · edges_go_strange · burnt_land_remembers > fire_follows · home_reclaimed |
| Sky | 7 | long_nights · sun_lingers · dark_thickens · stars_come_out · sky_notices_towers · sky_keeps_smoke · second_moon |
| Folk | 13 | bolted_doors > doors_close · gift_circle · market_day · oathstones · word_travels > rumour_mill · proof_demanded · crowned · village_carries_on > village_forgets_you · builders_fashion > village_copies_you |
| Faith | 10 | shrine_to > church_of · taboo · dinner_by_decree · feared_into_fangs · truce_by_rumour · coin_of_the_realm · lucky_charm · village_oracle · said_until_true |
| Craft | 8 | things_want_owners · guild_of_copies · it_spreads > finds_a_niche > goes_feral · fusion_bleeds · spell_scars · gravity_lets_go |
| Self | 6 | dreams_leak · shades_of_you · unwatched_grows > still_as_a_stone · water_knows_you · you_are_what_you_eat |

57 Minor, 20 Major, 3 Epochal. Wild 1: 41, wild 2: 27, wild 3: 9, wild 4: 3. 28 bind a thing, 52 are about the whole world. 323 rules, 161 prop mods, 74 dial changes (29 of the 30 dials; `MusicMood` has no documented values).
`Law.tags` says who a law is for: hunter lumberjack miner builder farmer prophet liar arsonist explorer hermit wizard tamer idler (plus trader, brute, tinkerer). Each of the 13 has 3 to 11 laws and a wild-1 Minor one to start with; no two share more than a third (worst pair: hermit and idler, 2 of 13).

## Conventions
- `"bind"` = the fed thing; `"bind.leaf"`, `"bind.sapling"` = parts of a bound tree trunk (selectors only). The three tree laws bind the felled trunk, so they read "The Paleleaf Trees Fear the Axe" and pine is a separate matter.
- `{s}` / `{ss}` inside a sentence (ws-law lower-cases them), `{S}` / `{Ss}` at the start of one. Faith laws say "the {s}" so the moon, a wolf and a made thing all read right.
- Gates count *recent* units (half-life 5 dc-min) and bound laws gate on the bound thing: `(verb: Kill, sel: (id: "bind"), min: 4)`. They are sized for someone still doing the deed (about 7 x the per-minute rate). Deeds that happen once a day (Sleep, Die) or once per thing (Fuse) have no gate: their recent count is 0 by the next step.
- **Ladder timing.** ws-law multiplies deed points by 4 before the first law, which is exactly the ladder of first-ten-minutes.md at `pts_pct` 100: 21 logs, 125 blocks dug, 13 sentences, 7 blows, 6 minutes idle. Kills are weighted to match (prey 50 %: 9 kills; predators 150 %: 3). The ladder law's next stage is fed at 40 % plus `LawActive`, so it cannot tie with the ladder law at the Turning (ties break alphabetically, which would pick `hunted_go_nocturnal` over `night_hunters`).
- A `next` law replaces its parent in place, so it repeats the mods and rules it keeps (`chains_escalate` checks the mods). A bound law and its next stage share one aspect: ws-law keys a bound law `template.thing`, so `replaces` cannot name it and the stages must meet on (thing, aspect). `replaces` still works for world-wide laws. One deliberate reversal: `burnt_land_remembers` slows fire, `fire_follows` speeds it up.
- Creations are only ever fed once by Fuse/Describe (a head start to the first omen), then by `Neglect("creation")`: a made thing left alone for 15 minutes starts to spread. There is no way to select "player-made" in a deed feed.
- Belief feeds carry a selector for the subject: `(id: "you")` = the player (ws-mind's topic key, `is_wise:you`), `kinds: 2` = a creature, `kinds: 19` = block, creature or item. **ws-law does not apply it yet** (request 1).

## Semantics the rules rely on
| Used | Assumed meaning |
|---|---|
| `Sees(what: (kinds: 8))` on a creature or villager | fires on the perception pass while the player is seen; `Other` = the player |
| `Touched(by: (kinds: 8))` on a block | the cell the player stands in or on (sim-internals.md); `Other` = the player |
| `Hit(by: (kinds: 8))`, `Broken(by:)`, `Used`, `Placed` on a block | `Other` = who did it. `Broken`: an edit at `Here` lands in the emptied cell |
| `Signal(x)` | `Other` = the emitter, entity or cell (foodweb.md assumes the same). Blocks and dropped items in range receive it |
| `Goal` | Guard = stand and face, Follow = trail at a distance, Seek = walk to, Return = go home, Gather = go to the square, Work/Talk/Worship/Take as named. `toward: Target` on a villager = whatever they worship (properties.md example 24) |
| `Spread(to: Me, into: sel, dirs: 51)` on a plant | as in the base plants: `into` is the ground it may stand on. After `SetBlock(Here, Air)` it is a one-cell move |
| `Is(who: Owner, sel: (kinds: 8))` | the creature is tamed by the player |
| `Holding(who, what: (id: "torch"))` | a held block counts |
| `Phase(Day)` / `Phase(Night)` | true for the whole half of the day; the other phases are moments |

**Signals** (answered inside the same law): pack_call herd_alarm herd_stare pet_cry carcass wood_flinch tree_alarm fresh_earth scare alarm_bell lock_up feast thief_alarm herald look_at_this sacrilege come_home.
**Hooks for ws-mind** (nothing here answers them; each law is visible without them): `build_like_player`, `post_watch`, `village_project`.
**Speech keys** (`Say`; they read as the sentence): blessings_of_the_faith care_to_trade do_i_know_you dreamt_of_you got_something_for_you heard_what_you_said i_will_buy_that is_it_true measuring_your_wall my_liege night_owl oh_its_you prove_it put_that_away still_up supper that_is_not_what_you_said two_moons what_does_it_say what_is_its_name who_are_you.
**History kinds** (`Record`): ashfall butchery dream_gift herd_grief oathstone pack_grudge sacrilege shade shrine_raised village_project. **Memory fact**: dangerous.
**Counters** (world scope, written only here, never reset): `c_shrines` (max 3), `c_oathstones` (max 4), `c_village_lamps` (max 16, then 24).
**New aspect keys** beside SPEC's: soil pollination harvest timber ore rain travel air moon luck wisdom gravity stillness water appetite. Laws sharing (thing, aspect) are stages or opposites on purpose: trust = bolted_doors / doors_close / gift_circle; daynight = long_nights / sun_lingers; light = dark_thickens / stars_come_out; temperament on one species = the prey chain / feared_into_fangs / truce_by_rumour.

## Why nothing runs away (enforced by `every_rule_stays_bounded`)
1. Every costed rule's budget holds its whole cost and refills at most 12 units a minute (30 for signal-only rules). The 24 heaviest laws together: 249 units a minute, about 1 % of the global bucket; under 4 % at strength 100 in an Unhinged world.
2. A budget is never the only limit. Every rule that makes or moves matter also has a player-paced trigger (Broken, Placed, Used, Hit, Died, Ate, Hurt, Touched by the player), a `Near .. Lt n` density test, a `c_` counter cap, or it uses up its own cell (`SetBlock`/`Break` at `Here`).
3. Every `Spawn` tests the numbers of the species it spawns (at most 6 within 8 m), on top of the census caps. Spawn budgets hold two (cap 16) so a faint law at strength 45 can still afford one.
4. Every `Spread` has a density test or is a move (clears its own cell first, so a failed budget loses a block rather than copying one).
5. Item sources give at most 1 a minute unless the player's own deed triggers them. Ignitions: at most 1 a minute per rule. Weather: one rule, cap 64, regen 1, cooldown 6000.
6. Permanent `ModProp` only on `Born`, at most 25 (the engine's drift cap of 60 still applies). Everything else is timed.
7. Signal rules never emit, so there are no chains. Block changes form no loop (`block_changes_have_no_cycles`): crop > tall grass > flower, tilled soil > turf > path, stone > rubble, ore > stone all run one way.
8. No Explode, Teach, Teleport or Transform. Mods only Add or Sub (at most 80), so laws stack and revert exactly; dials stay within 50..300 (gravity 70).
The checks were proven live by breaking a draft nine ways (radius over the limit, missing density test, unknown block, budget below cost, misspelt tag, fast item source, block loop, unanswered signal, cooldown under the minimum): each failed the right test.

## Tuning
- Arrives too slowly or fast: `pts_pct` on the feed, then `gates`. Too weak in play: the mod `v` or the dial first, rule `chance` second. Too noisy: `cooldown`. Never raise `regen` past 12.
- Villager reactions use a `chance` per sighting plus a long `cooldown` (2400 to 6000 ticks) so 12 villagers do not all speak at once.
- `Height` thresholds assume sea level 96: fish spawn only below y 93 (waters_empty), ceilings fall below y 80, the deep wakes below y 64, towers count from y 140.

## Known gaps (closest available effect used)
- **Not yet run through the live engine.** ws-law's tests use their own `tests/templates.ron`; nothing has enacted these 80 in a bot run. Timings above are arithmetic from `deeds.rs::base_pts` and `law.md`.
- Verbs with no event yet: Swim, Light. `water_knows_you` is therefore fed by cutting reed, kelp and lily until a swim event exists; `long_nights` by killing night creatures.
- No per-actor or radius scope on mods: "near you" laws use a player-hosted `Every` pulse plus a signal (flinching_wood) or act world-wide (trunk hardness).
- No deed for naming or promises: names_bind is fed by Tame, oathstones by Steal.
- `sky_notices_towers` cannot be fed by height, only by building; its rules bite above y 140, below that it is just more storms.
- `fusion_bleeds` cannot find fused blocks; it acts at the fusing altar and through grass and water tints.
- Villagers set shrines, lanterns and boundary stones down in place of soft wild ground cover within 3 m (never crops or saplings). On bare paving nothing is placed.
- `home_reclaimed` cannot tell whose bed it is: any bed with nobody within 8 m gathers moss, villagers' too while they are out.
- tended_woods, tired_soil and weeds_win use tags, not `bind`: a planted sapling is not a trunk, and harvests report the ripe form of a crop.

## Contract requests
1. **ws-law**: apply `Feed.sel` to belief subjects (as `feed_rate` already does for named neglect), treating subject `you` as itself. Until then `crowned` and `proof_demanded` are fed by any villager-spread `is_wise` / `is_god` / `is_friend` / `lied` / `stole` belief, and `truce_by_rumour` can bind a non-creature.
2. **ws-law**: do not scale `budget.cap` below the rule's cost (`inst::scaled`). At strength 30 in a Tame world every spawn and the ash weather stop firing.
3. **ws-law / ws-mind**: ws-mind also proposes its own law for a custom (`belief.rs`, `PROPOSE_LAWS`) while these Faith templates listen to the same `ConvictionSpread`. One belief would get two laws; SPEC ruling 7 says templates. Pick one.
4. **ws-sim rules**: `Other` in a `Signal` rule = the emitter; deliver signals to blocks and dropped items; raise `Touched` on blocks for creatures and villagers too (paths_form wears turf under any feet, today only the player raises it).
5. **ws-sim**: a Swim event (and Light) so the two verbs can feed.
6. **ws-mind**: lines for the speech keys; act on the three hook signals.
7. **ws-law tests**: point one bot run (`twenty_four_styles_five_hours`) at `content().laws`.

## Changed after the 24-style run (by ws-law, see docs/build/law.md)
All 80 laws were run through `LawState` with 24 scripted play styles for five simulated hours each (`crates/ws-law/tests/pacing.rs`, `shipped_laws_five_hours`). Two hand edits to `base.ron`, both ported to `laws_gen.py` (it still reproduces the file byte for byte):
- `proof_demanded`: aspect `speech` -> `belief`. It shared ground with `rumour_mill` (Major) and could never enact once the mill ran.
- `second_moon`: wild 4 -> 2. No Epochal law was reachable below Unhinged. Counts are now wild 1: 41, wild 2: 28, wild 3: 9, wild 4: 2.
Requests 1 to 3 above are done in ws-law: belief feeds apply their selector (a belief about you only feeds a feed that asks for you), `budget.cap` is never scaled below a rule's cost, and ws-mind proposes no laws (beliefs no template covers become built-in customs, `crates/ws-law/src/customs.rs`). Request 7 is done. Also now true: no omen shows while a gate is unmet; a law and its `next` no longer take ground from each other; a missed night is worth 900 points.
