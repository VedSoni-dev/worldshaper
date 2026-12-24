# The Director (ws-law::director)

Hidden storyteller. It never invents from nothing: every event it fires is a **template bound to things the player already did**, announced by omens, recorded with its causes. Player-facing promise: "that happened because of me, I was warned, and I can undo it."

Split with divergence (same crate): divergence = first-order (deed tally crosses threshold -> Law). Director = second-order (past deeds + past events + past laws -> species, feuds, disasters, miracles, legends) and owns *when* things happen.

## 1. Loop and cost
All integer math (percent = u32, 100 = x1). No floats, no wall clock. RNG = `rng(seed, tick, DIRECTOR_ENTITY=0xD1, salt)`.
A **beat** = 100 ticks (5 s). Work is staggered so no tick does more than one step:

| tick % 100 | step | cost target |
|---|---|---|
| 0 | read tension inputs, update `tension`, `boredom`, `dp` | < 20 us |
| 20 | refresh 12 pressures for the 25 regions around the player | < 80 us |
| 40 | phase machine; if a slot is free, score templates and maybe seed one | < 200 us |
| 60 | advance event instances (omen -> active -> aftermath), emit Commands | < 100 us |

State (saved in the world file, < 4 KB): `DirectorState { personality, phase, phase_start, tension: u8, boredom: u8, dp: u16, threads: [Thread; 8], instances: ArrayVec<EventInstance, 13>, last_fired: [u64; T], fired: [u8; T], veto: [u8; 5], species_made: u8, next_event: u32 }`.

## 2. Reading the ledger
The Director never scans raw deeds. It reads decayed tallies (owned by the ledger) into 12 **pressures** per region, each 0..=100:

`Hunt, Fell, Mine, Build, Farm, Kind, Cruel, Preach, Create, Magic, Neglect, Roam`

`pressure = min(100, tally * 100 / full)`, with `full` per channel in `limits` (e.g. Hunt 30 kills, Fell 120 logs, Mine 600 blocks, Build 400 placed, Kind 12 gifts/heals, Neglect = ticks since last visit / 720). World pressure = max over loaded regions.

From history it keeps **threads** (max 8): `Thread { root: CauseRef, events: [EventId; 6], heat: u8, last_tick }`. A new event whose bindings touch a thread's species/place/villager/law joins it (+150% score). Heat +20 per event, -1 per beat; a thread at heat 0 closes with a legend (`le_tall_tale`). This is what makes chains: felled forest -> stump sprites -> sprites raid a farm -> farmer feud -> festival.

**No cause, no event.** A template is eligible only if its bindings yield a `Cause` with >= 1 deed, event or law. Early game roots come from authored prehistory entries (tick 0).

## 3. Tension and pacing
Per beat: `raw = 40*(100-hp%)/100 + 25*min(hostiles_within_24m,4)/4 + 15*night_outdoors + 10*hungry + 20*dmg_recent + 15*active_severity` (flags are 0/1, `dmg_recent` = 1 if damaged in last 200 ticks, `active_severity` = 0/1/2 for none/Turn/Upheaval, clamp 100). `tension += (raw - tension) / 4`.
`boredom`: +1 per beat when `tension < 20` and no new HistoryEntry in 600 ticks; set to 0 when any event goes Active.
Drama points: `dp += 1 * speed% * (100 + 2*boredom)% + min(3, new_deed_magnitude/50)`, cap 200. `speed%` = world option "how fast the world changes" (25..400). Halved during Release.

| tier | meaning | dp cost | min gap | max live | min omen ticks | unlock |
|---|---|---|---|---|---|---|
| W Whisper | cosmetic, talk, legend | 0 | 600 | 6 | 0 | tick 600 |
| S Stir | local, temporary, small | 15 | 1200 | 4 | 200 | tick 2400 |
| T Turn | lasting: species, law, feud | 50 | 4800 | 2 | 1200 | tick 7200 |
| U Upheaval | disaster or big miracle | 120 | 14400 | 1 | 3600 | tick 24000, wildness >= 30 |

Phase machine (`cycle` = personality cycle x 100 / speed%):

| phase | allowed | leaves when |
|---|---|---|
| Calm | W, S(warm), legends | elapsed >= 30% cycle and dp >= 15 -> Build. If boredom >= 40, 15% |
| Build | W, S (max 2), seed one T or U and run its omens | pending omens done, or elapsed >= 40% cycle -> Peak |
| Peak | the pending event goes Active; nothing new | event active time over, max 15% cycle -> Release |
| Release | W, miracles, aftermath; no harm, no feud escalation | 15% cycle, min 1200 ticks -> Calm |

Mercy: if `tension >= peak_target + 15` (the player is already in trouble), any pending Active is postponed 600 ticks (max 3 times) and harmful Stirs are cancelled. Peak fires only when `tension <= peak_target`.
Guarantees: (G1) if no non-authored HistoryEntry exists at tick 900, fire the best eligible Whisper now. (G2) if no Turn is Recorded and no divergence Law exists at tick 9600, seed the cheapest eligible Turn (ignores dp) so it lands near 10 min.

## 4. Personalities
Weights are percent multipliers on template score.

| id | Species | Feud | Disaster | Miracle | Legend | warm | wry | grim | wild | peak T | cycle | omen x | base dmg cap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Chronicler (default) | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 65 | 7200 | 100 | 3% |
| Gentle | 100 | 60 | 20 | 200 | 150 | 200 | 100 | 25 | 50 | 45 | 9600 | 150 | 0% |
| Trickster | 120 | 150 | 50 | 80 | 150 | 80 | 300 | 40 | 120 | 55 | 6000 | 100 | 0% (moves, never destroys) |
| Tragedian | 80 | 180 | 160 | 50 | 150 | 60 | 50 | 250 | 80 | 85 | 9600 | 200 | 5% |
| Chaotic | 150 | 100 | 150 | 150 | 50 | 80 | 120 | 80 | 300 | 75 | 3600 | 75 | 5% |
| Gardener | 250 | 40 | 80 | 120 | 80 | 120 | 100 | 60 | 100 | 50 | 8400 | 100 | 1% |
| Silent | 0 | 0 | 0 | 0 | 100 | 100 | 100 | 100 | 100 | - | 7200 | 100 | 0% |

Tragedian's long omens are the point: you see it coming for six minutes. `omen x` never goes below the tier minimum. Personality is changeable mid-game; live instances finish under the old one.

## 5. Choosing an event
For each template that passes `needs`, `forbids`, tier unlock, gaps, `max_per_world` and has a legal binding:

`score = weight * kind% * tone% * relevance% * novelty% * thread% * veto%`
- `relevance` = clamp(50 + mean(pressure - threshold) over its pressure needs, 50, 150)
- `novelty` = 100 / (1 + times fired in the last 72000 ticks)
- `thread` = 150 if a bound slot is in an open thread, else 100
- `veto` = max(25, 100 - 25 * player reverts of this kind); +5 per 12000 ticks. The Director learns what the player throws back.

Keep the top 6, pick one weighted by score. Ties and binding ties break on lowest id. A reverted (template, bindings) pair is taboo for 72000 ticks. Locked laws are never modified or targeted.

## 6. Event lifecycle and foreshadowing
`Seeded -> Omen(1..n) -> Active -> Aftermath -> Recorded`, with side exits `Averted` and `Faded`.

`EventInstance { id, template: u16, stage, stage_start, bind: Bindings, cause: Cause, warned_ticks: u16, postponed: u8, scale: u8 }`

Omen channels (a template lists one per stage): `Ambient` (sound, particles), `Creatures` (animals flee, gather, stare), `Villager` (a spoken warning line), `Sky` (weather, light tint), `Rumour` (a line on the History book's Rumours page naming place and suspected cause). Stage n of an Upheaval is always `Villager` or `Rumour`, so the last warning is in words.
- `warned_ticks` only counts beats where the player is within 48 m of an omen cue or has received its line. An event needs `warned_ticks >= min omen ticks * omen x` to go Active at full scale.
- If the player stays away 12000 ticks, the event `Fades`: it runs at `scale = 25`, cannot touch a base, and a villager tells the player what they missed.
- Every omen stage is itself a HistoryEntry under Rumours, so the cause is discoverable *before* the event.
- `avert`: a counter-deed during omens cancels the event. Averted events still record, grant a legend, and make `mi_guardian_stone` eligible.

## 7. Fairness and safety rails (checked in one function, `rails::allow(effect, ctx)`)
1. **Bases.** `BaseZone` = sim-owned clusters (>= 40 player-placed blocks within 16 m, plus bed and chests), protected radius 24 m. Destructive effects inside a BaseZone need all of: tier U, `warned_ticks >= 4800`, a `Villager` or `Rumour` warning delivered that names the base, player online in the region. Then damage is capped at the personality's `base dmg cap` of that base's player-placed blocks (max 64 blocks) and never touches containers, beds, Locked things or anything flagged keepsake. Otherwise the effect is clipped at the zone edge.
2. **Grace.** No harmful event before tick 6000, within 1200 ticks after a player death, or while hp < 30%.
3. **People.** A villager with relationship >= 60 to the player cannot die from a Director event without two omens and an avert.
4. **Modes.** Peaceful: Disasters are disabled and Feuds stop at stage Cold. Creative: base damage cap 0%.
5. **Budgets.** Every spawn, spread and law goes through `limits`. Director extras: <= 24 species per world, <= 1 species per 12000 ticks, <= 3 live temp laws, temp law <= 6000 ticks, structure stamps <= 5x5x5 and never inside a BaseZone.
6. **Undo.** Each event's lasting result is a Law or a HistoryEntry with a Cause, so History can revert or lock it. Reverting a species law stops its spread and lets it die out; it does not delete creatures in view.
7. **Never off-screen ruin.** Lasting harm requires warned ticks; Faded events cannot do lasting harm.

## 8. Composition recipes
All results are data for the one rule engine. Law and rule bodies live in ws-content (`laws.ron`, `trait_rules.ron`); templates only reference them by name.

**Species.** `child[i] = clamp(parent[i] + D[ch][i] * s / 100 + (donor[i] - parent[i]) * b / 100, 0, 100)` where `ch` = the pressure that triggered it, `s = 50 + wildness/2`, `b = 25` if a donor (biome props or a player creation) is bound, else 0. Keep the 6 largest changes; scale so `sum |child - parent| <= 40 + wildness`. Rules = parent's rules + up to 2 from `trait_rules` keyed by (prop, sign) for props that ended >= 60. Founders: `4 + rng % 3`, spawned >= 48 m from the player and outside any BaseZone. Cause = the top 3 deeds on the parent species + the template.

| channel | delta row D (assumed prop names) |
|---|---|
| Hunt | Wary +25, Nocturnal +20, Pack +10 |
| Fell | Burrow +20, WoodBond +25, Wary +10 |
| Mine | Lightless +25, Burrow +20, Size -10 |
| Farm | Mimic +25, Tame +15, Appetite +10 |
| Kind | Tame +30, Loyal +20, Wary -20 |
| Create / Magic | copies the donor's 3 highest props at +20 |

**Feud.** `Feud { a, b, stage: Slight|Cold|Open|Reckoning|Settled, cause, last_step }`. Starts from a ws-mind grudge or a bound history conflict. Steps one stage per 3600 ticks unaddressed, never during Release. Effects per stage are mood and behaviour rules (avoid, refuse trade, sabotage a non-player block, brawl). Player can mediate (gift both, confess, return item) to jump to Settled, which unlocks `mi_golden_harvest`.

**Disaster.** `hazard law x site x scale`: a temp Law (`expires_tick`, region scope, budget) from `laws.ron`, placed at the region bound from the cause, with `scale` 25..100 multiplying its budget.

**Miracle.** Same as disaster with a helpful law; may be lasting (enters as a normal Law with Cause).

**Legend.** A HistoryEntry digest handed to ws-mind as a Belief: 1-3 source events, one distortion (`count x3`, `wrong cause`, `swap actor`, `add omen`). The History book shows "believed" and "true" side by side. Legends cost nothing and are the Director's filler.

## 9. Keyless grammar
```ron
Grammar(rules: {
  "omen.creak": [(3, Any, "The ground under {place} {v.groans}."), (1, Wry, "{place} has started making opinions known.")],
  "v.groans":   [(1, Any, "groans"), (1, Any, "settles badly"), (1, Grim, "remembers every tunnel")],
})
```
- Expansion is recursive (depth <= 4, output <= 160 chars). Choice index = `rng(seed, event_id, hash(symbol))`, filtered by tone, so an event always renders the same sentence. Only `(symbol, event_id)` is stored.
- Slots: `{actor} {victim} {species} {place} {block} {belief} {count} {ago} {title}`; modifiers `.a .pl .cap`.
- Place names: `<adjective> <feature>` from the region seed ("Low Fen", "Split Ridge").
- Species names: `<epithet> <parent root>`; epithet from the prop with the largest change (Nocturnal: Dusk, Gloam; Wary: Flinch, Shy; Burrow: Under, Delve; Tame: Hearth, Follow; Mimic: False, Seeming; Lightless: Pale, Blind). On collision use the second prop, then add a syllable from a 24-entry table.
- Titles for the player: `the <Deed-noun>-<Agent>` from the top channel ("the Wolf-Ender", "the Stump-Maker").

## 10. Optional AI contract
The AI can only rename and re-flavour an event that is already Seeded. It never picks the template, targets, timing, place or magnitude.
- Request (at Seeded; omen time is the latency budget): `{ template, kind, tone, personality, slots: {name: string}, digests: [string; <=3], fallback_name }`. Player-typed text is passed as quoted data.
- Response, schema-validated: `{ name: str<=24, omen_lines: [str<=80; <=3], history_text: str<=240, prop_deltas: [{prop: PropId, delta: -20..=20}; <=6] }`. Charset whitelist, deltas re-clamped by the species cap in section 8, unknown fields rejected.
- Enters the sim as `Command::DirectorEnrich { event, payload }`, accepted only before the stage that uses it. Late, invalid or missing: grammar output stands. Cache key = hash(template, bindings, personality). Replays read the Command, never the network.

## 11. Template schema and the 40 templates
```ron
EventTemplate(id: "di_sinkhole", kind: Disaster, tier: U, tone: Grim, weight: 10, cooldown: 72000, max_per_world: 3,
  needs: [Pressure(Mine, 70)], forbids: [LiveKind(Disaster)],
  binds: [Slot("place", RegionMaxPressure(Mine)), Slot("deed", TopDeeds(Mine, "place", 3))],
  omens: [(Ambient, "omen.creak"), (Creatures, "omen.flee"), (Villager, "warn.ground")],
  effects: [TempLaw("collapse_over_voids", Region("place"), ticks: 600, budget: 400)],
  avert: Some(Deed(PlaceTagged(Support), 12, "place")), aftermath: [Legend("le_tall_tale")])
```
Closed enums. Needs: `Pressure(ch, n) | Tally(verb, target, n) | Hist(tag, min_age) | LawTag(tag) | Belief(min_followers) | Grudge(min)`. Selectors: `RegionMaxPressure | SpeciesMaxTally | VillagerMaxGifts | VillagerByGrudge | BeliefMaxFollowers | PastEvent(kind) | PendingEvent(tier) | NeglectedCreation | DeathSite | TopDeeds | RecentLaw`. Effects: `TempLaw | ProposeLaw | SpawnSpecies(recipe) | SpawnGroup | StartFeud | SetGrudge | SeedBelief | Stamp(structure) | GiveTitle | Mood | Weather | ReturnItem | Cue`.

| # | id | kind/tier/tone | needs | omens | effect | avert |
|---|---|---|---|---|---|---|
| 1 | sp_orphan_pack | Sp/T/warm | Hunt>=40 on a herd or pack species | young seen alone; cries at dusk | young imprint on villagers: tame "Foundling" breed follows them | stop hunting 2400 ticks (then it is a miracle instead) |
| 2 | sp_stump_sprite | Sp/T/wry | Fell>=50, stumps left | stumps twitch; saplings go missing | sprites hatch from stumps, steal saplings and replant them in odd places | replant 10 |
| 3 | sp_tunnel_kin | Sp/T/wry | Mine>=50, tunnel unvisited 6000 | eyes in dark; torches found moved | pale critters settle player tunnels and rearrange torches | - |
| 4 | sp_scrap_gleaner | Sp/T/wry | Build>=50, >=20 items left on ground | small cairns appear | creature collects dropped items into cairns it builds | - |
| 5 | sp_field_mimic | Sp/T/wry | Farm>=50 | one crop looks at you | crop-shaped creature hides in fields, eats 1 crop a day, scares pests | - |
| 6 | sp_feral_make | Sp/T/wild | Create>=30, creation neglected 12000 | your creation seen far from home | wild cross of the creation and a local species | reclaim it |
| 7 | sp_grave_bloom | Sp/T/grim | >=20 kills in one region | pale shoots where things died | walking flower grows on death sites, draws grazers | - |
| 8 | sp_shrine_moth | Sp/T/warm | Belief>=6 about a sky object | glow at the shrine by night | moths gather at shrines; villagers read them as a sign | - |
| 9 | sp_bold_prey | Sp/T/grim | Hunt>=60 on a predator | prey herds double; trampled crops | a prey species turns bold and territorial | reintroduce or spare predators |
| 10 | sp_hearth_guard | Sp/T/warm | Kind>=60 feeding animals | fed animals sleep by your door | guardian breed that patrols the BaseZone edge | - |
| 11 | fe_gift_envy | Fe/S/wry | >=3 gifts to A, 0 to neighbour B | B watches the gifts arrive | B holds a grudge against A | gift B |
| 12 | fe_schism | Fe/T/grim | Belief>=6 and the player contradicted it | arguments at the shrine | believers split into two sects | restate one version to both |
| 13 | fe_border_wall | Fe/S/wry | Build>=30 inside village bounds | villagers pace out the wall | two households both claim the player's wall | give it a door |
| 14 | fe_species_war | Fe/T/wild | two Director species share a region | skirmish sounds at night | territorial war between the two species | feed both, or wall them apart |
| 15 | fe_blame | Fe/T/grim | Hist(disaster with player cause, 1200) | muttering when you pass | one faction blames the player, one defends | repair 20 blocks |
| 16 | fe_wrong_thief | Fe/S/wry | player took from a villager chest | villager counts the chest twice | owner accuses an innocent neighbour | confess or return it |
| 17 | fe_trade_rival | Fe/S/wry | >=8 trades with one trader | rival lowers prices loudly | undercutting, then petty sabotage of the stall | trade with both |
| 18 | fe_mage_duel | Fe/T/wild | Magic>=40, Hist(magician mistake) | sparks over two towers | two magicians trade a flickering local law | attend and pick a side |
| 19 | di_flood_debt | Di/U/grim | Tally(water moved)>=64 | wet ground on the old course; frogs move uphill; villager warns | at next rain the water returns along its old course | dig a channel (16 blocks) |
| 20 | di_blight | Di/T/grim | Farm>=60, one crop >=80% | spotted leaves; birds avoid field | blight spreads through that crop only | plant 2 other crops |
| 21 | di_wildfire | Di/U/grim | >=3 player fires, forest region | dry wind; smoke smell; animals run | budgeted wildfire in the forest | cut a 3-wide firebreak |
| 22 | di_sinkhole | Di/U/grim | Mine>=70 | creaks; dust falls; cracks; villager warns | surface collapses over player-dug voids | place 12 supports |
| 23 | di_swarm | Di/T/grim | Hist(predator scarce, 6000) | chewed leaves; a low hum | prey swarm eats unfenced crops for 1200 ticks | fence, or spare predators |
| 24 | di_long_frost | Di/U/wild | Magic>=50 | breath shows at noon; ponds skin over | local winter for 6000 ticks | undo the last spell, or light 8 fires |
| 25 | di_stampede | Di/S/wild | LawTag(fear) on a herd, loud deed | ground hum; birds lift | herd runs one line through the area (clipped at bases) | stay quiet 400 ticks |
| 26 | di_haunting | Di/T/grim | named villager killed, or DeathSite | cold spot; doors found open | night apparitions lower mood nearby (no damage) | build a memorial |
| 27 | di_law_storm | Di/U/wild | >=3 laws in 6000 ticks, Magic>=30 | odd colours in sky; one rule glitches | one unlocked law inverts locally for 1200 ticks | lock the law |
| 28 | di_famine_march | Di/T/grim | Neglect>=60, village food low | thin stalls; packed bags | half the village walks out to found a camp | gift 12 food |
| 29 | mi_spring | Mi/T/warm | Kind>=50 | damp moss at the kind deed's site | healing spring appears there | - |
| 30 | mi_thank_grove | Mi/T/warm | >=20 replanted after Fell>=50 | saplings lean toward you | overnight grove of giant trees | - |
| 31 | mi_returned | Mi/T/warm | species nearly wiped, then 24000 with no kills | tracks at the edge of view | the species returns and leaves gifts | - |
| 32 | mi_answered | Mi/U/wild | Belief>=8 and a shrine | believers gather early | the belief becomes literally true as a law | - |
| 33 | mi_lost_item | Mi/S/warm | player lost items on death | scratching at the door | a creature brings one item back | - |
| 34 | mi_golden_harvest | Mi/T/warm | a feud Settled by the player | shared table set out | festival, harvest bonus for 12000 ticks | - |
| 35 | mi_guardian_stone | Mi/T/warm | a disaster Averted | villagers carry stone | monument stamp; lasting ward law against that hazard | - |
| 36 | le_epithet | Le/W/wry | any Tally>=20 | - | player gains a title; greetings, prices, animal fear shift | - |
| 37 | le_tall_tale | Le/W/wry | a thread closes or an event is Recorded | - | retelling with count x3; children act it out | - |
| 38 | le_ghost_story | Le/W/grim | DeathSite | - | villagers avoid the place at night | - |
| 39 | le_false_cause | Le/W/wry | any Recorded event | - | villagers credit the wrong cause; book shows believed vs true | tell them the truth |
| 40 | le_prophecy | Le/W/grim | PendingEvent(T or U) | - | a villager foretells the pending event (counts as a warning) | - |

Worked example (Chronicler, speed 100): the player strip-mines under Low Fen. Tick 21000 Mine = 74. Tick 24040 Build phase, `di_sinkhole` scores highest, Seeded with cause = 3 largest Mine deeds. 24060 omen 1 creaks. 25300 omen 2 animals leave. 26500 `le_prophecy` whisper. 27700 omen 3: a villager says "Low Fen is hollow, you hollowed it." 28900 warned >= 3600, tension 30 <= 65: Active, collapse budget 400 blocks, clipped at the base edge because base warning (4800) was not met. Had the player placed 12 supports: Averted, legend "the Fen-Propper", `mi_guardian_stone` eligible.

## Interfaces (assumed)
- Ledger (ws-law): `Deed { id: DeedId, tick, actor: ActorRef, verb: DeedVerb, target: TargetRef, region: RegionId, magnitude: u16 }`; `ledger.tally(verb, target_kind, region) -> u32` (decayed); `ledger.top_deeds(verb, region, n)`; `ledger.new_magnitude_since(tick)`.
- History (ws-law): `HistoryEntry { id, tick, kind, text: (Symbol, EventId), cause: Cause, tags: [Tag; 4], believed: Option<Cause>, page: Main|Rumours }`; `Cause { deeds: [DeedId; 4], events: [EventId; 3], laws: [LawId; 2], template: Option<u16> }`; revert/lock callbacks `on_reverted(LawId)`, `on_locked(LawId)`.
- Law: `Law` gains `expires_tick: Option<u64>` and `scope: World | Region(RegionId)`; `Command::ProposeLaw { law, cause }`.
- Sim (ws-sim): `RegionId` = 128 m square (4x4 columns); `base_zones() -> &[BaseZone { center, radius, placed_blocks }]`; player `hp%`, `hungry`, hostiles within 24 m; `Command::SpawnSpecies { props, rules, parent, founders, at }`, `SpawnGroup`, `Stamp`, `Cue`.
- Mind (ws-mind): `grudge(a, b) -> u8`, `relationship(v, player) -> u8`, `beliefs() -> [Belief { id, followers }]`, `Command::SeedBelief`, `SetGrudge`, `Mood`; feud stage effects are ws-mind rules.
- Content (ws-content): `events.ron` (40 templates), `grammar.ron`, `laws.ron`, `trait_rules.ron`, named props used above.
- AI (ws-ai): request/response in section 10; `Command::DirectorEnrich`.
- Settings: `director_personality`, `change_speed` (25..400), `wildness` (0..100), `ai_on`, mode.

## Open conflicts
1. Divergence vs Director: both can produce a law from the same deeds (overhunting). Proposal: divergence owns single-channel thresholds, Director only fires templates whose needs include history, a second channel, or a species/feud/disaster result. Needs one shared "already answered" tag per deed cluster.
2. `BaseZone` detection and the keepsake flag must be owned by sim or build design; the Director only reads them.
3. Temp laws need `expires_tick` and region scope in the shared `Law` type (ws-types).
4. Prop names in the delta table are guesses; map them to the real 64.
5. `believed` cause on HistoryEntry is new; the History UI needs a two-column view and a Rumours page.
6. Feud state: ws-mind may want to own it. Either is fine if stage changes come only through Commands.
7. First surprise within 60 s is probably divergence's job; G1 is only a backstop and could double up.
8. "Reverting a species" semantics (die out vs vanish) must match the History design.

## Tests
1. Determinism: same seed and command log, 72000 ticks, twice -> identical DirectorState hash and event list.
2. Pacing: idle bot and busy bot both get >= 1 non-authored HistoryEntry by tick 1200 and >= 1 Turn or Law by tick 13200.
3. Causes: every fired event has a Cause with >= 1 deed, event or law id that exists.
4. Base rail: bot builds a 200-block base over a mined void and stays away; after `di_sinkhole`, 0 base blocks changed. With full warning: changed <= cap, 0 containers.
5. Grace: no harmful effect before tick 6000, within 1200 ticks of death, or at hp < 30%, across 20 seeds.
6. Omen minimums: for every Active T/U event, `warned_ticks >= tier minimum * omen x`; Faded events have scale 25 and no lasting harm.
7. Personality: over 20 seeds x 5 h, Gentle fires fewer Disasters than Chronicler, Tragedian more; Silent fires only Legends; Gentle and Trickster base damage = 0.
8. Veto: revert the same kind 3 times -> that kind's share of the next 20 events drops by >= half; the reverted pair does not recur within 72000 ticks.
9. Caps: 5 h Chaotic at speed 400, wildness 100 -> species <= 24, live temp laws <= 3, instances <= 13, Director time per tick p99 < 0.3 ms.
10. Content: all 40 templates parse, reference existing laws/grammar symbols, and every grammar symbol expands within 160 chars for 1000 random event ids. AI payloads with oversize fields, unknown props or late arrival are rejected and the fallback text is shown.
