# ws-law: the Director (`director*.rs`, `content/events`, `content/grammar`)

Second-order storyteller: past deeds + past events + laws -> species, feuds, disasters, miracles, legends. Every event is a
template bound to something the player did, announced by omens, written to the book with a Cause, and undoable.
Design: `docs/design/director.md`. Everything below is what was built and measured.

## Files
| file | what |
|---|---|
| `director.rs` | state (`Director`), `step`, tension / boredom / drama points, phase machine, scoring and seeding |
| `director_defs.rs` | content structs (`EventTemplate`, `Need`, `Selector`, `EffectDef`, `Avert`, `Grammar`, `SpeciesRecipe`...), personalities, tier table, loader + reference check (`library()`) |
| `director_deeds.rs` | own deed summary from Events: decayed tallies per region x 12 channels, species / people / belief rows, dated milestones ("marks") |
| `director_bind.rs` | needs, forbids, selectors -> `Bindings`, the `Cause`, grammar slots |
| `director_run.rs` | lifecycle (Seeded -> Omen -> Active -> Aftermath, Averted, Faded), every effect, feuds, counter-deeds |
| `director_rails.rs` | `rails::allow(intent, ctx)`: bases, grace, people, modes, budgets |
| `director_compose.rs` | species composition, `bind` / `bind2` substitution in laws, law inversion |
| `director_grammar.rs` | keyless grammar, place / species names, plural, "ago" |
| `director_tests.rs` | mock world, scripted player, 21 tests + `stories` |

## Contract with ws-sim (nothing new; `Director::step` keeps its signature)
- Call `director.step(&world, &law, &events, &mut ops)` every tick after `law.step`. It only pushes Ops:
  `Record`, `ProposeLaw`, `Register` (species, stamps) then `Spawn` / `Stamp`, `SetBlock`, `Speech`, `SetMood`, `Goal`, `Weather`, `Fx`, `Forming`, `GiveItem`, `Emit` (`Omen`, `ClaimMade` for retold beliefs, `SignalFired` `feud_slight` / `feud_open` / `feud_reckoning` / `feud_settled`). It never emits `Kill`, `Hurt`, `Explode`, `Ignite`.
- It needs `LawBorn { law, key }` after `enact` (it matches its own keys, also when ws-law queued the law and enacted it later) and `LawChanged`.
- **Request:** a `LawChanged { status: Reverted }` caused by the player's command must carry `actor = EntityId::PLAYER`. Only those count as a veto; a law that merely "gave way" marks its species as dying out but teaches nothing.
- **Request:** `WorldRead::entity(id).species` of a villager should be the `AuthoredVillager.key`, so texts can use real names (else "a neighbour").
- `EntityInfo.hunger_pct` of the player is read as food level (hungry below 30), as ws-sim fills it today.
- Save: `Director` is plain serde; call `sanitize()` after loading. About 4 KB typical, 12 KB after five hours at speed 400.
- Extras for UI / debug: `tension()`, `phase()`, `player_title()`, `feuds()`, `live()`, `state_hash()`.

## How it works
- **Beat** = 100 ticks. tick%100: 0 sense (tension, boredom, drama points, book scan), 20 pressures + thread heat, 40 phase machine + seeding, 60 advance events, 80 feuds. Other ticks only fold the tick's Events into the deed summary.
- **Deed summary** (the "ledger" it reads): 12 channels per 128 m region, tallies decay 1.7 % per 600 ticks (half-life about a day); `FULL` in `director_deeds.rs` is the tally that reads as pressure 100. Neglect = ticks since the last visit / 720 for regions the player built, farmed or gave in. World pressure = max over the 25 regions around the player.
- **Pacing**: tension formula, boredom and drama points as designed. Tier table (cost, gap, live cap, minimum warned ticks, unlock) in `director_defs.rs`. Phases Calm -> Build -> Peak -> Release per personality cycle x 100 / speed. Turns and Upheavals that are not miracles wait for a Peak with `tension <= peak`; one may be pending at a time and carries over if its omens outlast the Build. Mercy postpones 600 ticks up to 3 times, then halves the scale.
- **Guarantees**: G1 a Whisper by tick 900 if the book has nothing the player caused (ws-law's own whisper normally lands first); G2 a harmless Turn seeded at tick 9600 if no Turn and no law exists. Prehistory (`content/events/prehistory.ron`, four entries written at tick 0) gives both something true to bind to.
- **Choosing**: `score = weight x kind% x tone% x relevance% x novelty% x thread% x veto%`, top six, weighted draw, ties to the lower index. No cause, no event: a binding needs a counted deed, an earlier entry or a law.
- **Omens**: each stage is an entry (Omen or Rumour) with the event's cause, so the cause is readable before the event. A cue counts for each beat the player is within 48 m of it; a line in words (spoken by a villager within 24 m, or a rumour after 1200 ticks without one) is credited once for its whole stage. Harmful events keep their cues at the place; harmless ones bring them to the edge of the player's view. Not enough warning and 12 000 ticks away -> Faded: scale 25, never a base, nothing lasting, a villager tells the player later (`x.missed`).
- **Averting**: counter-deeds counted from Events during the omens (`Avert::Deed(kind, word, n, slot)`). Averted events are recorded, earn a tale, and averted disasters make `mi_guardian_stone` eligible. Averts that are only "keep still" (`Quiet`, `Attend`) earn neither.
- **Rails**: harmful area effects are always sphere-scoped laws clipped at every base edge (24 m guard); damage inside a base only through `BaseDamage`, which needs tier U, warned >= 4800, a warning in words that named the base, the player in that region, and is capped at the personality's percentage (max 64 blocks), never a block with a role, a station, or plain ground. Grace: no harm before tick 6000, within 1200 ticks of a death, or under 30 % health.
- **Species**: `child = parent + D[channel] x (50 + wild/2) % + 25 % of a donor`, six largest changes, total change <= 40 + wild; up to two trait rules; named `<epithet> <root>`. Registered with `habitat.weight = 0` and `Breeds = 0`: its law (`kind_*`) grants breeding, so reverting the law lets the kind die out. Founders 4-6, at least 48 m from the player, outside bases. Caps: 24 per world, one per 12 000 ticks.
- **Feuds**: Slight -> Cold -> Open -> Reckoning -> burnt out, one stage per 3600 ticks, never during Release, Cold at most in Peaceful, two at once. A gift to both sides (or feeding both kinds), or an apology spoken to either, settles it and leaves the mark `feud_settled` (-> `mi_golden_harvest`).
- **Legends**: an entry with the true text and `believed` beside it, plus `Emit(ClaimMade)` so ws-mind can turn it into a belief. They are told about the Director's own events and about entries ws-law wrote (laws, births), each event once per template.
- **Laws**: bodies are plain `Law` records in `content/events/laws.ron`; `strength = scale x 60 / 100` (ws-law reads 60 as "as authored"); temporary ones carry `expires` (<= 6000 ticks, <= 3 at once) and the tags `director`, `temp`; lasting ones get a unique key (`<key>_<species>` or `<key>_<event id>`). Group tags (`fauna`, `folk`...) keep them out of ws-law's Earth group cap.

## Where it departs from the design, and why
- `DirectorKind` has Storyteller (= Chronicler), Naturalist (= Gardener) and **Warden** (new row: few disasters, many miracles, omens x 1.75, base damage 0).
- **Appetite.** With an active player nearly every eligible template fired under every personality (first measurement: Gentle 64 disasters against Storyteller 82 in 30 h). Now `appetite = kind% x tone% x veto%` also scales a template's cooldown and world cap, and below 100 % each opportunity is a dice roll that sleeps on a miss. Harmful Turns rest `gap x 300 / appetite` after one fires.
- **Veto** also rests the whole kind 9600 ticks on a missed roll (`veto%` squared), or the share would not drop.
- Whisper gap 1800 instead of 600; tales at most twice per template per hour: at 600 the book filled with tales.
- "No new cause, no repeat": the same template on the same subject needs half again as many deeds behind it.
- Texts: lines and titles <= 160 characters, history texts (`x.`, `av.`, `lore.`, `*.x`) <= 240 (the book's limit).
- `di_stampede` needs Hunt >= 30 and a recent loud deed (no law is tagged `fear`). `mi_golden_harvest` lasts 6000 ticks (temp-law rail), not 12 000. `le_false_cause` has no avert (no omen stage to avert in).
- AI (section 10): there is no `Command::DirectorEnrich` in ws-types, so nothing is requested. Entries are ordinary `HistoryEntry`s; `AiRequest::Flavor` on them works without the Director knowing.

## Tuning
| what | where |
|---|---|
| personalities (kind, tone, peak, cycle, omen x, base damage) | `persona()` in `director_defs.rs` |
| tier cost / gap / live cap / omen minimum / unlock | `TIER_*` in `director_defs.rs` |
| what counts as full pressure, decay | `FULL`, `upkeep` in `director_deeds.rs` |
| rails | constants at the top of `director_rails.rs` |
| a template's weight, cooldown, cap, needs, omens, avert | `content/events/templates.ron` |
| every sentence | `content/grammar/*.ron` (`t.` title, `x.` text, `o.<id>.<n>` omens, `av.` averted, `ta.` name of what was averted, `b.` retelling, `c.` / `n.` cause line and count label) |
| species deltas | `delta_row` + `content/events/recipes.ron`, `traits.ron` |
Adding an event = one record in `templates.ron` plus its grammar symbols; the loader reports any missing reference in `library().errors` (test `content_parses_and_resolves`).

## Measured (mock world, release, `scripts/cargo-lock.sh test --release -p ws-law --lib director -- --nocapture`)
- 21 tests pass; clippy clean for all `director*.rs`.
- Pacing: idle and busy player both get the first entry at tick 660 and the first Turn at 8460 / 10 360.
- 20 seeds x 5 h, events per run: Storyteller 11 species, 14 feuds, 11 disasters, 13 miracles, 42 legends; Gentle 0.3 disasters, 18 miracles; Tragedian 15 disasters, 6 species; Trickster 15 feuds, 3 disasters; Naturalist 15 species; Silent 7 legends and nothing else. Base blocks changed by the regular game: 0 for every personality.
- Base rail: forced sinkhole next to a 200-block base. Owner away -> Faded, scale 25, 0 base blocks, hazard sphere stops short of the base. Owner present and fully warned under Tragedian -> 10 blocks (cap 10), planks only; under Warden 0.
- Grace and omens: 28 harmful events and 176 Turns/Upheavals over 20 seeds x 1 h, none inside grace, none under-warned, 5 faded.
- Veto: species were 4 of the next 20 events untouched, 2 after three reverts; a reverted pair did not recur.
- Caps at speed 400 / wildness 200, 5 h Chaotic: 13 species, at most 2 temp laws and 4 live events at once.
- Cost per tick: p50 below the timer's resolution (most ticks do nothing), p99 250 ns, beat steps p99 4 us, worst single step 143 us.
- Grammar: 356 symbols, each rendered for 1000 event ids in three tones without truncation.

## The stories, read critically (`DIRECTOR_SEED=1 ... director::tests::stories -- --ignored --nocapture`)
What works: chains read as chains (15 wolves killed -> "Too many fenhens" -> "Who brought it on us" -> the tale of it); causes carry real numbers; omens precede every Turn; the eight storytellers are told apart by a glance at the totals.
What is weak:
1. The scripted player never mediates, so every feud runs to "let it lie"; with a real player this branch needs watching, and an unmediated feud still writes four entries.
2. Legends are 45 % of events. They are varied in subject but only `le_tall_tale` and `le_false_cause` carry most of them, with six and three phrasings.
3. Feud lines are shared by all eight feud templates; a schism and a price war escalate in the same words.
4. Rule bodies of the laws (collapse, blight, swarm...) validate against the registry and are accepted by `LawState::enact`, but were never run in the real rule engine: their feel is untested.
5. Place names come from one biome in the mock ("Narrow Bank", "Far Bank", "Far Bend"), which reads confusingly; real biomes give each region its own feature list.
6. Silent has little to tell without ws-law running beside it (the mock has no divergence laws); one test covers tales about a ws-law entry.

## Known gaps
- "Player-placed", "keepsake" and "Locked thing" are not visible through `WorldRead`; base damage skips blocks with a role, stations and natural ground instead.
- Relationship values (rail 3) are not readable; the Director simply never kills or hurts a villager.
- Grudges, gifts, trades and beliefs are its own counts from Events, not ws-mind's state. Feud effects are moods, speech and goals; ws-mind can react to the `feud_*` signals.
- `mi_lost_item` gives one copy of the last tool the player crafted (the Events do not say what was lost); the cairn keeps the original.
- `sp_scrap_gleaner` counts items within 32 m of the player (>= 12), since dropped items produce no Event.
- `fe_mage_duel` binds the two nearest villagers; it cannot tell who is a magician.

# Round two: content, variety, the real World

Where this differs from the text above, this section is current.

## What changed
- **119 templates** (was 40), in `content/events/`: `festivals.ron` 7, `strangers.ron` 10, `migrations.ron` 8, `prophecies.ron` 6, `mysteries.ron` 13, `giants.ron` 8, `more.ron` 27. `family` on a template is a looser grouping than `kind` for reports. 59 law bodies, 16 species recipes, 6 stamps.
- **New data vocabulary.** Needs `Biome(key)`, `After(tick)`, facts `Strangers`, `Day`, `BuildNearFolk`, `Lost`. Selectors `Kind(tag)` (a shipped species with that tag, of the local biome if one lives there), `Species(key)`, `Tallied(verb, word)`, `SpeciesMaxFed`, `OldMark(tag)`, `TopChannel`. Effects `Stranger(role, job)`, `Gift(item, count)`, `Clear(tag)`. Counter-deeds `Trade`, `Steal`, `Kill`.
- **Tag tallies.** Every deed is also counted against the watched tags of its target (`WATCH` in `director_deeds.rs`: `Tally(Kill, "bird", 8)`, `Tally(Place, "machine", 6)`, `Tally(Cast, "curse", 5)`...). A discovered structure leaves marks `found_<tag>` (`found_bones`, `found_tomb`...).
- **Mysteries** are two templates: the first leaves a mark, the second needs `Hist(mark, 24000..36000)` and binds `PastEvent(tag)`, so the book links the answer to the question.
- **Strangers** arrive through `Op::SpawnVillager` with a name from the grammar and a bio from `stranger.<role>.bio`; at most 8 per world.
- **Feuds.** All 14 feud templates have `feud: (mend, worsen, profit, reward)` and their own texts `<id>.<stage>.<t|x|say>`, `<id>.mended.*`, `<id>.worse.x`, `<id>.profit.*` (`grammar/feuds.ron`). Mend settles it and leaves `feud_settled`; worsen brings the next stage at once (at Reckoning it only lasts longer); profit runs `reward` once and leaves the mark `profiteer`.
- **Legends** are three templates (`le_tall_tale`, `le_ghost_story`, `le_false_cause`); titles and prophecies are now Miracle-kind Whispers. At most one event in eight may be a tale (`LEGEND_SHARE`), each event is told once, only events with a count of 10 or more are worth a tall tale, and the telling is chosen by subject: `b.le_tall_tale.<template>`, else `.<kind>` (`grammar/tales.ron`).
- **Names.** Places: a compound (`place.root` + `place.suffix[.<biome>]`, "Thornwick") or adjective + feature; `place.root` and `place.adj` hold exactly 31 words and are indexed by `x + 6z`, so no two regions within four steps share one. People: `person.name` from syllables in the key of the authored villagers. Gods: `{god}`, one per belief. Storms: `{storm.name}`, one per event. Slots added: `{god}`, `{s}` (plural ending of `{count}`).
- **Authored villagers are named by birth order** (`first_villager`): ws-sim gives every villager the species `villager`. The example checks this against each villager's home.
- **New kinds carry their own breeding and habits** in the species definition (the parts of their law that are about themselves). The law is still proposed as the handle History can revert; a revert sends `Op::Retire`.
- **Lasting, harmless laws also get a passing copy** (6000 ticks) when the event happens, because the lasting one has to wait for a slot.
- Pacing: Whisper gap 3000, Stir gap 2400; veto forgiveness 5 points per 36 000 ticks (was 12 000), kind rest 12 000.

## Against the real World
`scripts/cargo-lock.sh run --release -p ws-sim --example director_story -- [settler|delver|sage|all] [hours] [--kind Gentle] [--seed N] [--quiet]` plays a scripted style through Commands (Teleport for travel, the pack refilled like a kit, `powers: Given`) and prints the book. `-- --laws` enacts every Director law body in a real World and compares the rule engine's counters with and without it.

Measured, Storyteller, 5 simulated hours each (360 000 ticks in 51 to 91 s):
| style | Director events | species / feuds / disasters / miracles / legends | legends | distinct templates |
|---|---|---|---|---|
| Settler | 69 | 8 / 9 / 6 / 38 / 8 | 11 % | 38 |
| Delver | 75 | 8 / 5 / 21 / 32 / 9 | 12 % | 39 |
| Sage | 73 | 6 / 15 / 5 / 38 / 9 | 12 % | 39 |
Villager names by birth order matched 11 of 11, 12 of 12 and 11 of 11.

Law bodies in the real rule engine (`--laws`, 1200 ticks with a night and rain): all 59 enacted. 21 changed the engine's firing or edit counters (collapse 260 -> 662 firings, wildfire 395 -> 7386 edits, stampede 260 -> 1188, giant tread, healing spring, lantern night, blood scent, bad air, drought, ashfall...). 18 are dials or property changes only. **20 showed no firing in that world**: mostly rules triggered by `Sees` on a block or another kind (swarm, insect plague, most `kind_*` habits), `DayPhase` on villagers, and blight, which needs a planted field. They are unproven, not known broken.

## Found by reading the real stories, and fixed
- The script's player died 65 to 91 times in five hours (arriving on tree canopies, mining into water); the story was mostly about that. Fixed in the script; deaths are now 22 to 28, from creatures.
- Haunting and the wake spoke of "someone who died" when it was the player. Those now need a villager's death.
- Refugees and blame bound to harmless "disasters" (scavengers gathering). They now need an event tagged `ruin`.
- One theft or one favourite produced the same feud again and again with a new neighbour. The repeat rule now ignores who is involved.
- "You killed 1 of the things that eat woolbacks": the count came from a mark, not the tally.
- Generic cause lines ("It grew out of what happened at...") where a template bound through a tally.
- A feud's "you made it worse" text repeated at every stage. It is said once.
- 33 Director events in the first hour. Gaps raised.

## Still weak
1. **Lasting Director laws do not land.** ws-law queues outside proposals at a fixed 110 % and ready divergence records took every slot in all three runs (0 lasting Director laws live after five hours). Kinds, titles and stamps survive without them; springs, wards and answered beliefs are felt only through the 6000-tick copy. Request: a lane for Director laws, or no pacing for laws tagged `species`.
2. **Every law-bearing event is in the book three times**: ws-law's Law entry, the Director's entry, and "wore off". Request: no separate entries for laws tagged `director`.
3. 20 rule bodies unproven (above). If `Sees` is not raised for blocks, those habits need rewriting as `Every` + `Near`.
4. The scripted player never mends a feud; the levers are covered by mock tests only.
5. The Sage run fills ws-law's 256 laws from miscasts (793 LawBorn); the Director's part of that book is small.
6. `fe_mage_duel` and `st_magician` cannot tell who is a magician.
