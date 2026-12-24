# Villagers (ws-mind)

Player promise: villagers notice what you do, repeat what you say, and get it slightly wrong. A sentence typed to one person can be a custom by nightfall and a law by morning, and the History book can always show the chain of who told whom.

All numbers are u8 0..=100 unless noted. `H` = one game hour = `day_len_ticks / 24` (default 1000 ticks; a default day is 20 min). All randomness is `rng(seed, tick, villager_id, salt)`.

## 1. Data

```rust
struct Villager {            // ~600 bytes, max 256 per world (limits::VILLAGERS)
  id: VillagerId(u16), name: NameId, age: u8, settlement: SettlementId(u8),
  home: BlockPos, work: BlockPos, job: Job, voice: VoiceId, tic: TicId,
  traits: [u8; 6],           // Bold, Kind, Curious, Devout, Greedy, Talkative
  needs:  [u8; 6],           // Hunger, Rest, Safety, Company, Purpose, Wonder (100 = satisfied)
  mood: Mood, mood_val: i8,  // derived, cached
  mem: [Memory; 24],         // ring, weighted eviction
  rel: [Relation; 16],       // sorted by `other`, empty slots at the end
  beliefs: [Belief; 12],
  faction: [FactionId; 2],   // 0 = none
  inv: [ItemStack; 8], secret: SecretId, // 0 = none
  activity: Activity, goal: Goal, tier: Tier, last_lines: [u16; 4],
}
struct Memory   { tick: u32, kind: MemKind, who: EntityRef, what: ClaimId, valence: i8, weight: u8, src: Src } // 12 B
struct Relation { other: EntityRef, affinity: i8, trust: u8, fear: u8, debt: i16, flags: u8 } // Kin|Spouse|Friend|Rival|Grudge
struct Belief   { claim: ClaimId, conf: u8, src: EntityRef, since: u32, told: u8 }
struct Claim    { subj: Term, pred: Pred, obj: Term, neg: bool }  // interned in ClaimTable, max 512 per world
enum Term { None, Kind(KindId), Entity(EntityRef), Player, Settlement, Tag(TagId), Place(PlaceId) }
enum Src  { Witnessed, Told(EntityRef), Authored }
```
`MemKind`: Harmed, Helped, Gifted, Robbed, Insulted, Praised, SawKill, SawTheft, SawMiracle, SawBuild, SawDestroy, Told, Lied, Traded, Death, Feast.
`Job`: Elder, Farmer, Baker, Hunter, Healer, Smith, Keeper, Trader, Woodcutter, Herder, Builder, Child.
`Activity`: Sleep, Eat, Work, Haul, Gather, Socialize, Worship, Trade, Wander, Flee, Hide, Mourn, Confront, Follow, Secret.

## 2. Needs and mood

| Need | Decay per H | Restored by | Urgent below | Urgent activity |
|---|---|---|---|---|
| Hunger | 4 | Eat +40 (consumes 1 food) | 30 | Eat (if no food: beg, then steal if Kind < 40) |
| Rest | 3 awake | Sleep +12/H | 20 | Sleep where they stand if < 8 |
| Safety | recovers +5/H | drops: hostile within 16 m −30, saw kill −40, night outdoors −2/H | 25 | Flee to home, then Hide |
| Company | 3 alone | conversation +8, Gather +15 | 25 | Socialize with highest-affinity near villager |
| Purpose | 2 off work | Work +6/H, praised +10 | 20 | Work regardless of schedule |
| Wonder | 1 | SawMiracle +25, new law +15, new creation seen +10 | none | drives curiosity barks only |

- `mood_val = clamp(Σ w_i·(need_i − 50)/50 + mem_term, −100, 100) · emotion_intensity`, weights `[30, 20, 30, 15, 15, 10]`; `mem_term = clamp(Σ valence_k · 2^(−age_H/24), −40, 40)`.
- `Mood`: Afraid if Safety < 25; else Grieving if a Death memory < 48 H old with affinity ≥ 40; else Angry if top memory is Harmed/Robbed/Insulted and weight ≥ 60; else Awed if SawMiracle < 6 H; else Joyful ≥ 50, Content ≥ 15, Uneasy ≥ −15, Low ≥ −50, Miserable below.
- Decision each think: if any need is urgent, do the urgent activity with the highest `(threshold − need)·w`; otherwise follow the schedule. Mood ≤ Low for 3 days: stops working, complains at Gather (spreads `IsCursed(Settlement)` at conf 30).

## 3. Jobs and schedules

Default day (hour → activity). Job rows override the Work block location and the listed hours.

| Hours | Default | Overrides |
|---|---|---|
| 21–05 | Sleep (home) | Baker wakes 03. Hunter works 04–08 and 16–20. |
| 05–06 | Eat | |
| 06–12 | Work | Elder: walks the square, Socialize. Child: Wander + Socialize. Keeper: tends shrine. |
| 12–13 | Gather at the square | everyone; this is a gossip round (section 6) |
| 13–17 | Work | Trader: stall open 08–17 |
| 17–18 | Trade / Haul | |
| 18–19 | Gather at the square | second gossip round |
| 19–21 | Socialize or home | faction rites insert here or later (section 7) |

Work produces stock into a per-settlement ledger: Farmer 2 grain/H, Baker 1 bread per 2 grain, Hunter 1 meat/H (0 if `IsFriend` law covers prey), Woodcutter 2 logs/H, Herder 1 wool/H, Smith 1 tool per 3 logs + 1 ore, Healer 1 remedy/2H. Each villager eats 2 food/day from the ledger. Stock below 1 day of food sets Hunger decay ×1.5 and triggers a "lean times" bark.

The **square bell** (block with prop `Summons`): on use, every villager within 48 m drops to Gather for 60 s. Cooldown 4 H. This is the player's megaphone.

## 4. Memory, relationships, grudges

- New memory replaces the slot with lowest `weight · 2^(−age_H/72)`. Weight ≥ 80 is a **core memory**: never decays, never evicted while another non-core slot exists.
- Event to relation deltas (toward the actor; witnesses get half, kin of the victim get full):

| Event | affinity | trust | fear | memory weight |
|---|---|---|---|---|
| Gift (value v) | +min(20, v/2) | +3 | | 30 |
| Fair trade | +2 | +1 | | 10 |
| Helped / healed / saved | +25 | +15 | −10 | 70 (saved life: 90) |
| Praised / Thanked | +4 | | | 10 |
| Insulted | −8 | | | 30 |
| Threatened | −15 | −10 | +25 | 60 |
| Hit | −30 | −20 | +30 | 80 |
| Robbed (witnessed or proven) | −35 | −30 | | 85 |
| Killed kin or friend | −80 | −60 | +40 | 100 |
| Claim confirmed by evidence | +5 | +10 | | 40 |
| Caught lying | −15 | −25 | | 70 |
| Destroyed their work block / home | −25 | −10 | +5 | 80 |

- **Grudge** flag sets when affinity ≤ −50 and a core memory names the target. While set: refuses trade, will not accept that person's claims (`T = 0`), tells the grudge story at every Gather, and if Bold ≥ 60 runs Confront once per day (walk up, accuse line, affinity −5 both ways; if both Bold ≥ 80, a shove fight: 1 damage, Safety −20 to witnesses).
- Kin inherit a grudge at half affinity. A grudge between members of two factions sets faction relation −20.
- Clearing: Apologize intent (+10, once per 3 days), gift worth ≥ 2× the loss, or a saved-life event. Flag clears at affinity > −20; the core memory stays, so the next offence re-triggers at −35.
- Player starts at affinity 0, trust 40, fear 0 with everyone. Villager-to-villager trust starts at `60 + affinity/4` (+10 toward the Elder and Keeper) unless the authored table says otherwise.

## 5. Beliefs

`Pred` (20): IsGod, IsSacred, IsCursed, IsLucky, IsFriend, IsEnemy, IsDangerous, IsSafe, IsFood, IsPoison, IsValuable, IsForbidden, IsWise, Causes(obj), Stole(obj = victim), Killed(obj), Lied, Helped(obj), Owns(obj), Loves(obj).

Hearing claim `c` from speaker `s`:
```
Δ = 40 · T/100 · P/50 · F/100 · R · C · S  −  opp/2
T = listener's trust in s (0 if Grudge)          P = plausibility of c (table below)
F = trait fit (table)                             R = 0.5^(times s already told listener c in the last 24 H)
C = 1.5 if subject is visible / within 8 m of a shrine for IsGod, IsSacred / speaker is Elder or Keeper at Gather; else 1
S = min(1.5, 1 + fraction of settlement holding c)    opp = conf of the contradicting belief, if held
conf' = clamp(conf + Δ, 0, 100).  Δ ≤ 0 → speaker trust −3.
```
| Pred | P (plausibility) | F (fit) |
|---|---|---|
| IsGod, IsSacred | 20 + Glow/2 + Size/4 + 20 if tag Sky or Ancient, cap 95 | 50 + Devout |
| IsCursed, IsLucky | 50, +20 if a matching-valence memory involves subj | 50 + Devout |
| IsFriend, IsSafe | 70 − Aggression/2, −30 if Harmed memory from that kind, +20 if Helped | 50 + Bold |
| IsEnemy, IsDangerous | 30 + Aggression/2, +30 if Harmed memory | 150 − Bold |
| IsFood / IsPoison | 30 + Edible/2 / 30 + Toxic/2 | 50 + Curious |
| IsValuable | 30 + Rarity/2 | 50 + Greedy |
| Stole, Killed, Lied | 90 if a matching `Fact` exists; 10 if listener is the named victim and lost nothing in 72 H; else clamp(50 − affinity_to_accused/2, 10, 90) | 100 |
| others | 50 | 100 |

Children: F ×1.3. Status by conf: < 30 forgotten (slot freed), 30–69 **held**, ≥ 70 **conviction** (acts on it, preaches it). Held beliefs lose 1/day unless re-heard; convictions do not decay.

**Evidence** (witnessed `WorldEvent` matched against held claims by a 20-row table, e.g. wolf attacks villager contradicts `IsFriend(wolf)`): confirm +25, contradict −40. On contradiction the listener's trust in `src` drops 25, they gain the claim `Lied(src)`, and bark it. On confirmation trust in `src` +10. Lying to villagers is profitable until it is seen to fail.

Acting on convictions (generic, by Pred, no content ids): IsFriend → stop fleeing/attacking that kind, leave food; IsDangerous → flee at 24 m, warn others; IsFood → Curious ≥ 60 eats it when hungry (if Toxic > 50: sick, contradiction); IsForbidden → refuses the action, scolds the player if seen; IsValuable → price ×(1 + conf/50); IsGod/IsSacred → Worship visits, refuses to harm subj.

## 6. Gossip

- **Pair talk**: two Near/Mid villagers both in Socialize/Gather/Work within 4 m, at most once per pair per 600 ticks. Speaker picks the claim maximising `conf · salience · novelty · (50 + Talkative)/100`; novelty = 2 if the listener lacks it, 0.5 otherwise. Salience: Killed 100, Stole 90, IsGod 80, Lied 75, IsDangerous 70, IsCursed 65, IsForbidden 60, IsFriend 55, others 40. Claims about the listener themselves are never gossiped to them (they hear it last, which is the point).
- **Gather round** (12:00, 18:00, bell): every attendee with a conviction asserts their top-salience one to all present; listeners apply Δ once per distinct claim, using the highest-T speaker.
- **Mutation**: 6% per hop (child 15%). One of: swap subject to another Kind sharing a tag (wolf → fox), exaggerate (Stole → Killed is not allowed; Stole gains quantifier "everything", salience +10), or attribute to the wrong speaker. Never flips `neg`. The mutated claim is a new ClaimId with `parent` set, so History shows the drift.
- Every transfer appends `(tick, speaker, listener, claim, Δ)` to a ring of 2048 entries: the History book's "who told whom".

Worked example: at night under the moon the player tells Tam (Keeper, Devout 90) "the moon is a god". T 40, P 95, F 140, C 1.5 → Δ = 40·0.4·1.9·1.4·1.5 = 64, held. Said again: R 0.5 → +32, conf 96, conviction. Player rings the bell: Tam (T ≈ 70 to most, C 1.5) gives a villager 40·0.7·1.9·F·1.5 ≈ 56 at Devout 20, 120 at Devout 100. Second round (bell again after 4 H, or the next Gather): R 0.5, S 1.5 → everyone at Devout ≥ 15 passes 60. Custom forms within half a day of the first sentence. Brannoc (Devout 10, trust in Tam 30) gets 21 then 15, sits at 36 and becomes the dissenter.

## 7. Customs, laws, religions, factions

Per settlement, recomputed each H for every claim with ≥ 2 holders:

| Stage | Condition | Result |
|---|---|---|
| Rumor | ≥ 2 holders | appears in AskRumor answers |
| Custom | ≥ 50% hold at conf ≥ 60, min 4 | emit `LawProposal`; villagers act on it as a group |
| Dogma | ≥ 80% at conf ≥ 80 for 3 days | `LawProposal.strength = 2`; ws-law may add world effects |
| Faded | holders < 25% for 2 days | `LawRetract` (ws-law marks Reverted, cause "belief faded") unless Locked |

`LawProposal { claim, settlement, strength, holders, origin: EntityRef, chain: [GossipRef; 8], template: LawTemplate }`. Social templates (rules are data in ws-content, instantiated with the claim's terms):

| Pred | LawTemplate | Rules instantiated (trigger → effect, budget) |
|---|---|---|
| IsGod | Worship | Builder raises a shrine to subj (once); rite inserted in schedule; `OnHarm(subj)` → all affinity −30; offerings: 1 item/villager/day at shrine |
| IsSacred | Taboo | `OnPlayerHarm(subj)` → scold, affinity −10; villagers never harvest subj |
| IsFriend | Truce | no flee/attack; `DuskStart` → place 1 food at village edge (2/day); subj kind gains Tameness +2 per feed (cap via ws-law) |
| IsEnemy / IsDangerous | Ward | Hunter + Bold ≥ 60 patrol at dusk; attack subj on sight within 24 m; torches placed at edge (4/day, cap 24) |
| IsFood / IsPoison | Diet | subj added to / removed from the food ledger |
| IsValuable | Coin | subj accepted at ×(1 + avg conf/50) by all; Trader hoards it |
| IsForbidden | Ban | villagers refuse the action; player seen doing it: affinity −10 each witness |
| Stole / Killed / Lied (≥ 50% vs one person) | Outcast | accused loses trade, sleeps outside; if accused is Player: prices ×2, doors closed at night |
| IsCursed | Shun | villagers path around subj/place at 12 m; Safety −10 when near |
| Causes | Ritual | when obj is wanted (rain in drought), villagers perform the subj action at Gather |

**Faction** `{ id, kind: Religion|Clan|Guild|Feud, name, tenets: [ClaimId; 4], founder, shrine: BlockPos, rite: Rite, fervor: u8, relations: [i8; 6] }`, max 6 per settlement.
- Religion forms when ≥ 3 villagers hold conviction on the same IsGod/IsSacred claim. Name = `"The {Adj} {Noun}"` from subject tag tables (moon → "The Pale Watch"). Founder = first believer; founder's later convictions with Devout-fit preds become tenets (max 4).
- Rite chosen by subject tag: Sky → Vigil (Worship 21–23, Rest decay +1/H: sleepy believers), Flora → Tending (no cutting, watering), Fauna → Feeding, Object → Procession at 18:00, Player → Tribute (gifts to the player daily, and requests: section 8).
- Schism: a contradicting claim (`neg` or mutually exclusive IsGod subjects) reaching 3 convictions makes a second faction; relation −20, −5 per Confront. Relation ≤ −60 = Feud: members refuse trade across it and Gather on opposite sides of the square.
- Fervor = mean conf of the first tenet among members. Fervor < 30 for 3 days dissolves the faction.

## 8. Trading

Barter, no built-in currency (a `Coin` law creates one). `value(item)` comes from ws-content; a villager's price multiplier:
```
m = (1.5 − stock_days/4 clamped 0.5..1.5) · (1 − affinity/400) · belief_mult · (1 + Greedy/400)
belief_mult: IsValuable/IsLucky ×(1 + conf/50); IsSacred: will not sell; IsCursed/IsForbidden: will not buy; IsPoison: ×0.1
accept if Σ value(offered) ≥ Σ value(asked)·m.  Grudge or Outcast(player): refuse.
```
Each job sells its product and buys its inputs plus food; Trader buys anything at 0.6× and sells at 1.3×. Villagers also ask: once per day a villager with an urgent need or a rite may request an item (`Request { item, qty, reward, expires }`); fulfilling = Helped.

## 9. Free-text dialogue with no key

`PlayerSay { target, text }` is a Command; parsing is a pure function in the sim, so replays match.

1. Normalise: lowercase, strip punctuation, expand contractions, cap 160 chars / 24 tokens.
2. Lexicon lookup (longest match, up to 3 tokens; plural stripping; edit distance ≤ 1 for length ≥ 5). Lexicon = every content kind name + `synonyms` from RON, villager and place names, runtime creation names, and ~300 fixed words tagged Pred, Intent, Neg, Quant, Pronoun, Stop.
3. Pronouns: i/me/my → Player; you/your → listener; we/us/our → Settlement; he/she/they/it → last entity or kind mentioned in this conversation.
4. Intent, first match wins:

| Intent | Cue |
|---|---|
| Greet / Farewell | hello, hi, good morning / bye, farewell |
| Apologize / Thank / Praise / Insult / Threat | sorry / thanks / word lists of 20 each / "or else", "i will kill" |
| Command(Follow, Stop, Come, GoTo(Term), Give(Term), Wait) | imperative verb first: follow, stop, come, go to X, give me X |
| TradeOpen | trade, buy, sell, barter |
| AskAbout(Term) | who/what is X, tell me about X, do you know X |
| AskWhere(Term) | where is/are X |
| AskFeeling / AskRumor / AskJob / AskBelief(Term) | how are you / any news, what's new / what do you do / what do you think of X |
| Claim(Claim) | patterns below |
| Unknown | none of the above |

5. Claim patterns (`S`, `O` are Terms; Neg = not/never/no/isn't):
   - `S (is|are) [Neg] [a|an|the|our|my|your]? PREDWORD` → `{S, pred, None, neg}`
   - `S PREDVERB [from]? O` → `{S, pred, O}` (stole, killed, lied to, helped, owns, loves, hates → Loves+neg)
   - `S (causes|brings|makes) O` → Causes
   - `(never|do not|must not|nobody may) VERB S` → `IsForbidden(Tag(verb), S)`
   - `(worship|pray to|fear|trust|eat) S` → IsGod / IsGod / IsDangerous / IsFriend / IsFood
   
   PREDWORD table (about 90 words): god, goddess, divine, deity → IsGod; holy, sacred, blessed → IsSacred; cursed, unlucky, haunted → IsCursed; lucky → IsLucky; friend(s), ally, kind, good → IsFriend; enemy, evil, wicked, bad → IsEnemy; dangerous, deadly → IsDangerous; safe, harmless → IsSafe; food, tasty, edible → IsFood; poison, toxic → IsPoison; valuable, precious, treasure, money → IsValuable; forbidden, banned, taboo → IsForbidden; wise, clever → IsWise; liar → Lied; thief → Stole.

| Input | Parse |
|---|---|
| "the moon is a god" | `Claim{Kind(moon), IsGod, None}` |
| "wolves are our friends" | `Claim{Kind(wolf), IsFriend, Settlement}` |
| "Jun stole from you" | `Claim{Entity(Jun), Stole, Entity(listener)}` |
| "hesk isnt a liar" | `Claim{Entity(Hesk), Lied, None, neg}` |
| "never cut the old oak" | `Claim{Entity(old_oak), IsForbidden, Tag(cut)}` |
| "rain is caused by dancing" | passive form swaps S/O → `Claim{Tag(dance), Causes, Kind(rain)}` |
| "flibber the glonk" | Unknown; reply echoes nothing, shows chips |

6. Reply act from the result: Δ ≥ 25 Believe; 10–24 Consider; 0–9 Doubt (names the reason: low trust → "I hardly know you"; low P → cites the contradicting memory; `opp` → cites their own belief); < 0 Reject; claim accuses the listener → Deny, or Confess if it matches their secret and affinity ≥ 40 or fear ≥ 60; already conviction → Agree. Unknown → Confused, echoing any recognised Term ("Wolves? What of them?").
7. Legibility: the talk box shows 3 suggestion chips built from context (nearest notable kind, the listener's top rumor, one question) and, after each claim, a one-line effect readout: "Tam believes this (64). 1 of 12 in Wrenfold."

## 10. Voices

- 24 `SpeechAct`s (Greet, Farewell, Believe, Consider, Doubt, Reject, Agree, Deny, Confess, Confused, Rumor, AnswerAbout, AnswerWhere, Feeling, Thank, Scold, Threaten, Beg, Refuse, Offer, Accuse, Preach, Mourn, Bark). 6 neutral templates each = 144 lines in RON, slots `{you} {subj} {obj} {who} {mem} {need} {belief} {time} {place}`.
- 8 `VoiceId`s (Gruff, Warm, Nervous, Grand, Dry, Dreamy, Blunt, Sly) each supply 12 openers, 12 closers and a 20-pair word swap table ("yes" → "aye"). A line = `opener? + template + closer?`, opener/closer each 35% chance. Each authored villager adds a `tic` and 3 signature lines for Greet, Doubt and Bark.
- Life comes from callbacks: 30% of lines append a clause from live state, picked by salience: urgent need ("…and I've not eaten since dawn"), strongest memory < 24 H ("…not after what you did to the fence"), mood, weather, or a conviction ("…moon keep you").
- No repeats: template ids in `last_lines` are excluded. Pick = `rng(seed, tick, id, salt) % candidates`.
- **Barks**: Near villagers emit overhead one-liners on triggers (need urgent, mood change, witnessed event, player within 6 m after an act that created a memory). At most 1 bark per 4 s within 24 m. First-minute surprise: breaking any villager-owned block makes the owner name it and you ("That's my fence, stranger."), and Pip repeats it to the next person met.

## 11. AI enrichment contract

Fallback result is computed and applied first; AI can only decorate or fill gaps.
- Request (background thread): `{ card: {name, voice, tic, traits, mood, top 3 memories, top 3 beliefs, relation_to_player}, player_text, fallback: {intent, act, line}, terms: [{id, name}] ≤ 64, preds: [names] }`. Never includes keys, paths or other players' data.
- Response schema: `{ say: string ≤ 200 chars, intent?: Intent, claims?: [Claim] ≤ 2, emotion?: Mood }`. Every Term must be an id from `terms`, every pred from `preds`; unknown fields, control characters, or any failure → discard whole response.
- `say` replaces the fallback line only if it arrives within 1200 ms (the bubble shows thinking dots for 400 ms first). Text is cosmetic and never enters sim state.
- `intent`/`claims` are used only when the fallback parse was Unknown; they enter as `Command::AiHeard { villager, utterance_id, intent, claims }` on a later tick and then run the same Δ formula. AI never sets conf, relations or laws directly.
- Cache key: hash(voice, act, slot values, normalised text). 4096 entries, saved with the world.

## 12. Near vs distant simulation

| Tier | Who | Update | Cost target |
|---|---|---|---|
| Near | ≤ 48 m of the player, max 24 | every tick: steering, animation, barks; think (needs, activity choice) every 10 ticks, staggered by `id % 10`; 1 A* request per tick globally, 2000-node cap, else straight steering | ≤ 0.6 ms/tick |
| Mid | in loaded columns, max 64 | think every 20 ticks staggered; moves along settlement waypoint graph at fixed speed, no physics, no barks; pair talk and Gather resolved as instant events | ≤ 0.3 ms/tick |
| Far | unloaded | no position. Once per H per settlement: needs from closed form of the schedule, ledger production/consumption, one gossip step per claim (each holder tells `1 + Talkative/50` deterministic picks with the Δ formula, C = S = 1), stage check | ≤ 0.1 ms amortised, spread over ticks |

Promotion Far → Mid places each villager at their schedule location for the current hour. Demotion drops path and animation state only. Total ws-mind budget: 1.0 ms/tick average, 1.5 ms p99. No heap allocation in think; all arrays fixed.

Generated villagers (count > 12, other settlements): name from two syllable tables, traits `rng % 101`, job by settlement quota, 2–3 kin links, one grudge per 8 villagers, secret from a 16-entry template pool.

## 13. The 12 of Wrenfold (Classic valley)

Traits are Bold/Kind/Curious/Devout/Greedy/Talkative. Every secret is a true `Fact` with a visible schedule deviation, so it can be discovered by watching as well as by friendship (Confess at affinity ≥ 60 via AskRumor, or when confronted).

| # | Name | Job, age | Voice, tic | Traits | Relations (affinity) | Secret (Activity::Secret window) |
|---|---|---|---|---|---|---|
| 1 | Odra Venn | Elder, 67 | Grand, "mark me" | 60/55/40/70/30/75 | Pip grandchild (+80); Dov old friend (+50); Wessa (−20) | Planted the "ancient" Founder's Oak herself 40 years ago. Waters it 04:00. Revealing it collapses `IsSacred(oak)` |
| 2 | Brannoc Tull | Farmer, 44 | Gruff, "hm" | 70/35/20/10/60/30 | Sela spouse (+60); Hesk rival (−45); Kessa (+20); Tam (−10, trust 30) | Moves the boundary stones into Maro's pasture at 02:00, one block a night |
| 3 | Sela Tull | Baker, 41 | Warm, "love" | 45/80/65/50/20/70 | Brannoc (+60); Tam (+40); Ilka friend (+55) | Writes the "prophecies" pinned to the shrine door at 03:00, mostly about bread |
| 4 | Hesk Marrow | Hunter, 38 | Blunt, spits | 85/30/35/20/45/40 | Ilka sister (+70); Brannoc (−45); Maro (+30) | Afraid of the dark since a wolf bit him. Buys meat from Wessa at 17:30 and calls it his kill |
| 5 | Ilka Marrow | Healer, 35 | Dry, "obviously" | 50/60/85/15/35/45 | Hesk (+70); Sela (+55); Tam (−15) | Her remedies are mint tea. Knows the one truly poisonous mushroom and where it grows |
| 6 | Dov Karsh | Smith, 52 | Gruff, hums | 65/60/30/40/40/35 | Odra (+50); Jun apprentice-ish (+25); Wessa in debt (−10, debt 40) | Melted the old shrine idol into plough blades. The shrine has been empty since |
| 7 | Tam Orrel | Keeper, 29 | Dreamy, trails off | 25/70/75/90/10/55 | Sela (+40); Ilka (−15); Odra mentor (+45) | Lost faith in the empty shrine; talks to the moon from the roof 22:00–23:00 (P +20 for sky claims) |
| 8 | Wessa Quill | Trader, 47 | Sly, "between us" | 55/25/60/15/85/80 | holds debts on Dov, Jun, Maro; Odra (−20) | Uses a hollowed weight stone: every trade is 10% short. The real weight is under her stall |
| 9 | Jun Fennick | Woodcutter, 23 | Nervous, "sorry" | 20/65/55/60/30/50 | Dov (+25); Pip friend (+50); Wessa (debt 25) | Hears the old grove creak back, will not cut it, and takes logs from Dov's pile at 20:30 to make quota |
| 10 | Pip Venn | Child, 9 | Blunt, "guess what" | 75/60/95/45/15/95 | Odra (+80); Jun (+50); everyone (+15) | Keeps a wolf pup in the root cellar behind the bakery; steals bread for it at 05:30 |
| 11 | Maro Dell | Herder, 33 | Warm, sighs | 35/75/30/55/25/40 | Kessa sibling (+65); Hesk (+30); Brannoc (0, will fall) | Lost three of the herd to wolves and told no one; the count he reports is false |
| 12 | Kessa Dell | Builder, 31 | Blunt, "right" | 85/45/70/20/55/35 | Maro (+65); Brannoc (+20); Wessa (+10) | Digging a tunnel under the square from her cellar, 23:00–01:00, looking for the Founder's hoard |

Starting beliefs (all): `IsDangerous(wolf)` 70 (Maro 90, Pip 20), `IsSacred(Founder's Oak)` 60 (Odra 100, Brannoc 30), `IsDangerous(Tag(night))` 50 (Hesk 85), `IsWise(Odra)` 60. Nobody holds any `IsGod` claim at the start.

Built-in fuses: Jun's theft makes "X stole from Dov" plausible about anyone Dov dislikes; Pip's pup is live evidence for "wolves are our friends" against Maro's dead sheep; the empty shrine means the first god the player names has no rival; Brannoc's stones start a Tull–Dell feud on about day 4 with no player input (neglect changes things too).

## Interfaces

- **ws-types**: `EntityRef`, `KindId`, `TagId`, `Command::{PlayerSay, PlayerGive, PlayerTradeAccept, RingBell, AiHeard}`. Props I read by name: `Glow, Size, Aggression, Edible, Toxic, Rarity, Tameness, Summons`; tags `Sky, Ancient, Flora, Fauna`. The moon, sun, rain and night must exist as Kinds or Tags with names in the lexicon.
- **ws-sim**: villager bodies are ordinary creature entities; ws-mind writes `Goal { pos, speed, anim, interact: Option<Interact> }` and reads `WorldEvent { tick, kind, actor, target, pos, value }` (ring, 256/tick cap), `spatial.query(pos, r)`, `nav.path(a, b, cap)`, `time.hour()`, block ownership (`owner: Option<VillagerId>` per authored structure region).
- **ws-law**: receives `LawProposal` / `LawRetract`; owns Law status, budgets, history entry, and any world-physics escalation. ws-mind reads `law.active(settlement) -> &[LawTemplateInstance]` to drive group behaviour.
- **ws-content**: RON for `voices`, `speech_templates`, `pred_words`, `law_templates`, `villagers_classic`, `synonyms` field on every kind; `value` on every item.
- **ws-ai**: `enrich_dialogue(req) -> Option<resp>` per section 11. **ws-ui**: talk box with chips and effect readout, speech bubbles, relation/belief inspector. **ws-save**: `MindState` (villagers, ClaimTable, factions, gossip ring, ledger) via postcard.
- **ws-gen**: Wrenfold layout must provide square + bell, empty shrine, 9 homes, stall, forge, bakery + root cellar, boundary stones, Founder's Oak, old grove, forest edge.

## Open conflicts

1. Law templates for beliefs are specified here but stored and budgeted by ws-law; one owner must be chosen for `law_templates.ron`.
2. Ticks per hour and whether day length is changeable mid-game (all "per H" rates assume it scales).
3. Prop names and tag names above are assumed, not confirmed; the moon as a Kind with Props may not fit the sky design.
4. Villager body physics and pathfinding cost sit in ws-sim's budget, thinking in ws-mind's 1.0 ms; the split needs agreement.
5. Tameness gain from the Truce law overlaps the divergence design's "wolves change because of the player".
6. The parser needs runtime-created kinds to register a name and synonyms at creation time (ws-create).
7. Villager-owned blocks need an ownership map; no other design is known to provide one.
8. The bell and shrine are new blocks with behaviour implemented as Rules (`Summons` prop), which needs a rule effect that targets villagers.

## Tests

1. Parser table: 60 fixed sentences (including the 7 above, typos, negations, passives) map to the exact expected `Intent`/`Claim`; 20 nonsense strings map to Unknown; none panic, all under 50 µs.
2. Moon run (headless bot): tell Tam the claim twice at night, ring the bell twice (4 H apart); assert `LawProposal{IsGod(moon)}` within 8000 ticks, a Religion faction exists, and Brannoc's conf < 60.
3. Wolves run: say "wolves are our friends" to Maro → reply act is Doubt citing a Harmed memory; reveal Pip's pup to 4 witnesses → their conf rises ≥ 25 each.
4. False accusation: tell Dov "Hesk stole from you" (logs missing because of Jun) → Dov conf ≥ 30; then let Dov witness Jun's 20:30 theft → the evidence contradiction fires, Dov's trust in the player drops exactly 25 and Dov holds `Lied(Player)`.
5. Determinism: run 3 game days twice with the same command log; hash of `MindState` is identical each H. Repeat with AI stub returning random valid responses: hashes equal when the same `AiHeard` commands are logged.
6. Budget: 24 Near + 64 Mid + 168 Far villagers for 24000 ticks; mean ws-mind time ≤ 1.0 ms, p99 ≤ 1.5 ms, zero allocations in think (counting allocator).
7. Tier equivalence: one day with the player absent (all Far) vs present but idle (Near/Mid); holder counts per claim differ by ≤ 2 of 12 and ledger stock by ≤ 15%.
8. Grudge lifecycle: hit Hesk once → Grudge set, trade refused, Ilka at half; give a gift worth 2× → flag clears; hit again → flag returns on a single blow.
9. AI validation fuzz: 1000 malformed responses (unknown ids, oversize strings, extra fields, control chars) → all rejected, fallback line shown, sim hash unchanged.
10. Neglect: 6 days with no player input → Tull–Dell feud exists, at least one secret-driven memory is core, and no villager has Hunger 0.
