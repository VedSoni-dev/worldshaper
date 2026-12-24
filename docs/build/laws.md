# Base laws (`crates/ws-content/content/laws/base.ron`)

80 `LawTemplate`s: the 40 of divergence.md 9, the 10 opening ladder laws of first-ten-minutes.md 6, and 30 more.
Check: `scripts/cargo-lock.sh test --release -p ws-content` (`tests/laws_base.rs`, 8 tests). A draft file can be checked before it is installed: `WS_LAWS_FILE=/path/draft.ron <test binary>`.
`docs/build/laws_gen.py <out.ron>` wrote the first version and is handy for bulk retuning. The RON is the source of truth: if someone edits it by hand, port the edit to the script before running it again.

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

57 Minor, 20 Major, 3 Epochal. Wild 1: 41, wild 2: 27, wild 3: 9, wild 4: 3. 25 bind a thing, 55 are about the whole world. 323 rules, 161 prop mods, 74 dial changes (29 of the 30 dials; `MusicMood` has no documented values).
`Law.tags` names who a law is for: hunter lumberjack miner builder farmer prophet liar arsonist explorer hermit wizard tamer idler (plus trader, brute, tinkerer). Each of the 13 has 3 to 11 laws, a wild-1 Minor one to start with, and no two share more than a third (worst pair: hermit and idler, 2 of 13).

## How a template is meant to be read (what ws-law and ws-sim must do)
- `"bind"` is replaced by the key of what fed the law, **everywhere a `Sym` can stand**: `Sel::id` (hosts, mods, triggers, conditions), `Drop.item`, `SpawnRef`. `guild_of_copies` uses `Drop(item: "bind")`. A template with no `"bind"` has no binding: conflict key = (none, aspect).
- A belief's subject may be something with no definition (the moon). Selectors on it then match nothing; the Faith laws still work through villager rules and dials.
- `next` replaces the law in place. Each successor repeats the mods and rules it keeps and lists every ancestor in `law.replaces`, so the engine can simply remove what `replaces` names. One deliberate reversal: `burnt_land_remembers` slows fire, `fire_follows` speeds it up.
- Numbers are for strength 60. Scaling chance and mod size by strength is fine. **Do not scale `budget.cap` below a rule's cost**: `sky_keeps_smoke` needs cap 50 for one `Weather`.
- Feed `pts_pct` assumes the base points of divergence.md 3 with this verb map: Kill 60, Hurt 40, Fell/Harvest 12, Dig 2, Place 2, Plant 15, Burn 5, Craft 25, Fuse 150, Describe 250, Cast 40, Talk/Claim 120, Give 80, Trade 30, Feed 20, Tame 100, Sleep 100, Walk 10 per 64 m, Die 200, Idle 20 per 30 s. Not in that table, so pick similar sizes: Steal ~150, Miscast ~60, Eat ~10, Swim ~10 per 16 m, Discover ~100, Light ~5, Build ~50.
- Ladder laws ripen at the counts of first-ten-minutes.md 6 (Fell x400 %: 21 logs; Dig soil x400 %: 125 blocks; Place x800 %: 63 blocks; Hurt x400 %: 7 hits; Kill prey x250 %: 7; Idle x400 %: 6 min).
- Feed selectors filter the deed's thing, or the belief's subject: `Belief("is_wise")` with `kinds: 8` = "the player is wise" (crowned), `kinds: 19` = a block, creature or item (village_oracle). This keeps Wrenfold's starting belief "Odra is wise" from feeding either.

## Semantics the rules rely on
| Used | Assumed meaning |
|---|---|
| `Sees(what: (kinds: 8))` on a creature or villager | fires on the perception pass while the player is seen; `Other` = the player |
| `Touched(by: (kinds: 8))` on a block | the cell the player stands in or on (sim-internals.md); `Other` = the player |
| `Hit(by: (kinds: 8))`, `Broken(by:)`, `Used`, `Placed` on a block | `Other` = who did it. `Broken`: an edit at `Here` lands in the emptied cell |
| `Signal(x)` | `Other` = the emitter, entity or cell (foodweb.md assumes the same). Blocks and dropped items in range receive it |
| `Goal` | Guard = stand and face, Follow = trail at a distance, Seek = walk to, Return = go home, Gather = go to the square, Work/Talk/Worship/Take as named. `toward: Target` on a villager = whatever they worship (as in properties.md example 24) |
| `Spread(to: Me, into: sel, dirs: 51)` on a plant | same as the base plants: `into` is the ground it may stand on. With `SetBlock(Here, Air)` first it is a one-cell move |
| `Is(who: Owner, sel: (kinds: 8))` | the creature is tamed by the player |
| `Holding(who, what: (id: "torch"))` | a held block counts |
| `Phase(Day)` / `Phase(Night)` | true for the whole half of the day; the other phases are moments |

**Signals** (answered inside the same law): pack_call herd_alarm herd_stare pet_cry carcass wood_flinch tree_alarm fresh_earth scare alarm_bell lock_up feast thief_alarm herald look_at_this sacrilege come_home.
**Hooks for ws-mind** (nothing in this file answers them; a law is still visible without them): `build_like_player` (villagers build with the player's palette), `post_watch` (assign a guard), `village_project` (start a build).
**Speech keys** (`Say`, need lines; the keys read as the sentence): blessings_of_the_faith care_to_trade do_i_know_you dreamt_of_you got_something_for_you heard_what_you_said i_will_buy_that is_it_true measuring_your_wall my_liege night_owl oh_its_you prove_it put_that_away still_up supper that_is_not_what_you_said two_moons what_does_it_say what_is_its_name who_are_you.
**History kinds** (`Record`): ashfall butchery dream_gift herd_grief oathstone pack_grudge sacrilege shade shrine_raised village_project. **Memory fact**: dangerous.
**Counters** (world scope, written only here): `c_shrines` (max 3), `c_oathstones` (max 4), `c_village_lamps` (max 16, then 24). They never reset, so the caps are per world.
**New aspect keys** beside the 27 of SPEC: soil pollination harvest timber ore rain travel air moon luck wisdom gravity stillness water appetite. Laws that share (binding, aspect) are opposites or stages on purpose, e.g. trust: bolted_doors / doors_close / gift_circle; daynight: long_nights / sun_lingers; light: dark_thickens / stars_come_out.

## Why nothing runs away (enforced by `every_rule_stays_bounded`)
1. Every costed rule's budget holds its full cost and refills at most 12 units a minute (30 for signal-only rules). Sum over the 24 heaviest laws: 249 units a minute, about 1 % of the global bucket. At strength 100 and Unhinged it is still under 4 %.
2. A budget alone is never the limit. Every rule that makes or moves matter also has one of: a player-paced trigger (Broken, Placed, Used, Hit, Died, Ate, Hurt, Touched by the player), a `Near .. Lt n` density test, a `c_` counter cap, or it uses up its own cell (`SetBlock`/`Break` at `Here`).
3. Every `Spawn` tests the numbers of the very species it spawns (at most 6 within 8 m), on top of the census caps.
4. Every `Spread` either has a density test or is a move (clears its own cell first, so a failed budget loses a block rather than copying one).
5. Item sources give at most 1 unit a minute unless the player's own deed triggers them. Ignitions: at most 1 a minute per rule. Weather: one rule, cap 50, regen 1, cooldown 6000.
6. Permanent `ModProp` only on `Born`, at most 25 (the engine's drift cap of 60 still applies). Everything else is timed.
7. Signal rules never emit, so there are no chains. Block changes form no loop (`block_changes_have_no_cycles`): crop > tall grass > flower, tilled soil > turf > path, stone > rubble, ore > stone are all one way.
8. No Explode, Teach, Teleport or Transform. Mods only Add or Sub (at most 80), so laws stack and revert exactly; dials stay in 50..300 (gravity 70).

## Tuning
- Too slow or fast to arrive: `pts_pct` on the feed, then `gates`. Too weak in play: the mod `v` or the dial first, rule `chance` second. Too noisy: `cooldown`. Never raise `regen` past 12.
- Villager reactions use `chance` per sighting plus a long `cooldown` (2400 to 6000 ticks) so 12 villagers do not all speak at once.
- `Height` thresholds assume sea level 96: fish spawn only below y 93 (waters_empty), ceilings fall below y 80 and the deep wakes below y 64, towers count from y 140.

## Known gaps (closest available effect used)
- No per-actor or radius scope on mods: "near you" laws use a player-hosted `Every` pulse plus a signal (flinching_wood) or act world-wide (trunk hardness).
- No deed for naming, promises or staying awake: names_bind is fed by Tame, oathstones by Steal, long_nights by killing night creatures and lighting.
- No selector for "player-made": fusion_bleeds acts at the fusing altar and through tints; village_copies_you relies on the `BuildCopy` dial and the `build_like_player` hook.
- `sky_notices_towers` cannot be fed by height, only by building; its rules only bite above y 140, below that it is just more storms.
- Villagers set shrines, lanterns and boundary stones down in place of soft wild ground cover within 3 m (never crops or saplings). On bare paving nothing is placed.
- `home_reclaimed` cannot tell whose bed it is: any bed with nobody within 8 m gathers moss, including villagers' while they are out.
- Flora and crop laws use tags, not `bind`, because felling may report the tree or the log and harvests report the ripe form. They cover all trees or all crops.

## Contract requests
1. ws-law: substitute `"bind"` in `Drop.item` (and `Transform.into`) as well as in selectors; never scale a budget cap below the rule's cost; treat `replaces` as "remove these when I am enacted".
2. ws-sim rules: `Other` in a `Signal` rule = the emitter; deliver signals to blocks and dropped items; `Touched` on a block for creatures and villagers too (paths_form wears turf under any feet, today only the player raises it).
3. ws-mind: lines for the speech keys above; act on the three hook signals.
4. SPEC: list the engine-owned counters. None are used here because none are named.
