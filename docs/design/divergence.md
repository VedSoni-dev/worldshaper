# Divergence: how deeds become laws (crate `ws-law`)

## 1. What the player feels
- 0–60 s: a **whisper**. You fell your first tree and the next one's leaves shiver. Nothing lasting, but the world visibly noticed *you*.
- 2–10 min: **omens**. "Leaves shiver when you hold an axe." A villager says it out loud. The History book pencils it in. You can still back off.
- ~10 min: the first **law** is inked in, named, with your deeds listed as the cause. Revert / Lock buttons sit beside it.
- 5 h: ~19 laws across fauna, flora, folk, faith, sky, earth. Distance from the First Valley ≥ 60/100.
- Rule of legibility: every law is preceded by an omen the player could have seen, and names at most 4 concrete deeds with percentages.

## 2. Units, options, constants
All sim math is integer. 20 TPS, 1 min = 1200 ticks. The **divergence clock** `dc: u64 += speed_pct` every tick; `dc_min = dc / 120_000`. Everything paced "in dc-min" speeds up or slows with the option, and changing the option mid-game is continuous.

| "How fast" | speed_pct | first whisper by | first law | D ≥ 60 | | "How wild" | wild | max tier | template `wild` ≤ | mag_pct | active cap | chain depth |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Frozen | 0 | never | never | never | | Tame | 1 | Major | 1 | 60 | 16 | 1 |
| Slow | 50 | 55 s | ~20 min | ~10 h | | Normal | 2 | Epochal | 2 | 100 | 24 | 2 |
| Normal | 100 | 45 s | ~10 min | ~5 h | | Wild | 3 | Epochal | 3 | 140 | 32 | 3 |
| Fast | 200 | 22 s | ~5 min | ~2.5 h | | Unhinged | 4 | Epochal | 4 | 200 | 40 | 4 |
| Frantic | 400 | 20 s | ~2.5 min | ~75 min | | | | | | | | |

`speed_pct = WorldSettings.change_speed_pct` (any integer 0–400; the names are UI presets). `wild` from `change_wildness_pct`: < 60 → 1, 60–139 → 2, 140–199 → 3, ≥ 200 → 4; `mag_pct = clamp(change_wildness_pct, 60, 200)`.
The 5 h / D ≥ 60 promise holds for wild ≥ 2; Tame targets D ≈ 45. Tiers: `Minor` θ=1000 pts, weight 1 · `Major` θ=2500, weight 3, unlocks at slot 3 · `Epochal` θ=6000, weight 8, unlocks at slot 8.

## 3. Deed ledger
`ws-sim`/`ws-mind`/`ws-create` push `DeedEvent`s; `ws-law` coalesces them per tick by `(actor, kind, family)`.
```rust
struct DeedEvent { tick: u32, actor: ActorId, kind: DeedKind, family: FamilyId, tags: TagSet, n: u16, pos: IVec3, witnesses: u8, claim: Option<ClaimId> }
enum ActorId { Player(u8), Villager(EntityId), Magician(EntityId), Director, World }   // villager deeds count at 25 %
struct DeedCell { total: u32, recent_q8: u32, first_tick: u32, last_tick: u32 }           // recent = decayed count, Q8
struct Ledger { cells: BTreeMap<(ActorId, DeedKind, FamilyId), DeedCell>,                 // cap 512, evict smallest recent
                regions: BTreeMap<RegionId, [u16; 24]>,                                   // recent per kind, 128 m regions, cap 256 LRU
                neglect: [NeglectCell; 8], named: BTreeMap<FamilyId, NeglectCell> }       // cap 64
```
Decay runs each **law step** (every 200 dc-ticks = 10 s at Normal): `recent = recent * 977 / 1000` (half-life 5 dc-min). `total` never decays.

| DeedKind | one unit = | family is | base pts | touches neglect subject |
|---|---|---|---|---|
| Kill | creature killed by actor | creature | 60 | Wild(family) |
| Harm | hit on a villager / villager killed | villager | 40 / 400 | Folk |
| Harvest | yielding block broken (log, crop, ore, fish) | block | 12 | Crops if crop |
| Dig | non-yielding terrain removed | block | 2 | – |
| Place | block placed (also item stored: 1 per 10) | block | 2 | Home if ≤ 32 m of bed |
| Plant | seed or sapling placed | plant | 15 | Crops |
| Burn | block consumed by fire carrying actor's `igniter` id | block | 5 | – |
| Craft / Fuse / Describe | item made / new family made | item / new family | 25 / 150 / 250 | Creation(family) |
| Cast | spell cast | spell | 40 | – |
| Say | claim told to a villager (new listener ×1.5) | claim subject | 120 | Folk |
| Gift / Trade | item given / trade closed | item | 80 / 30 | Folk |
| Feed / Tame | creature fed / tamed | creature | 20 / 100 | Tamed, Wild(family) |
| Name | thing named | family | 50 | Wild(family) |
| Promise / BreakPromise | promise kept / broken | villager | 60 / 150 | Folk |
| Sleep / Wake | night slept / night spent awake outdoors | – | 100 | Home / Night |
| Travel | 64 m of new ground, or a 16 m cell re-crossed | region | 10 | Far |
| Die | actor died | killer | 200 | – |
| Idle | 30 s without input | – | 20 | – |

Credited points per event: `pts = base * n * scarcity * witness * novelty / 1_000_000` with percent multipliers
`scarcity = clamp(100 + 200*(baseline_pop - pop)/baseline_pop, 100, 300)` (Kill/Harvest only), `witness = 150 if witnesses > 0 else 100`, `novelty = 200` for the first 3 units of a `(kind, family)` ever, else 100.
Anti-grind: one pressure record accepts at most **300 pts per real minute** and holds at most 200 % of θ.

### Neglect
`NeglectCell { last_touch: u32, exists_since: u32 }`. A subject only counts while it exists (you own a bed, crops are planted, the species lives within 256 m). Once `now - last_touch > grace`, it feeds matching templates each law step at the listed rate.

| Subject | touched by | grace (dc-min) | rate |
|---|---|---|---|
| Folk | Say, Gift, Trade, within 6 m of a villager for 5 s | 5 | 150 pts/min |
| Crops | Harvest, Plant, water | 8 | 150 |
| Tamed | Feed, within 8 m | 10 | 120 |
| Home | Place or Sleep within 32 m of bed | 20 | 150 |
| Night | a night with ≥ 2 min outdoors | per night | 150 per missed night |
| Far | entering a region not visited for 60 min | 60 | 60 |
| Creation(family) | Place, Fuse, Feed, within 8 m of it | 15 | 120 |
| Wild(family) | Kill, Feed, Name, within 16 m | 30 | 100 |

## 4. Pressure → omen → law
A `LawTemplate` is content (RON). Templates are **parametric**: `$S` binds to the family (or claim) that fed it, so one template covers wolves, oaks and a creature the player described five minutes ago. No template names a content id.
```rust
struct LawTemplate { id: TemplateId, tier: Tier, wild: u8, group: Group, feed: Vec<Feed>, gate: Vec<Cond>, omens: [Vec<Rule>; 2],
                     rules: Vec<Rule>, overlays: Vec<PropDelta>, mods: Vec<ModDelta>, claims: Vec<Claim>, next: Option<TemplateId>,
                     on_revert: Vec<Effect>, name: TextId, book: TextId }                 // ≤ 6 rules, ≤ 8 overlays, ≤ 4 mods, ≤ 3 claims
struct Feed { src: FeedSrc, sel: Sel, pts_pct: u16 }   // FeedSrc: Deed(kind) | Neglect(subject) | Belief(predicate) | LawActive(template)
enum Sel { Any, Family(FamilyId), Tag(TagId), Prop(PropId, u8 /*min*/) }
struct Pressure { key: (TemplateId, Binding), pts: u32, stage: Stage, stage_tick: u32, first_tick: u32, fed_tick: u32,
                  contrib: [Contrib; 4], blocked_until_dc: u64, reverts: u8 }             // cap 96 records, evict lowest Dormant
enum Stage { Dormant, Stirring, Looming, Ready }
```
- Ingest (every tick): `by_kind[DeedKind] -> [TemplateIdx]`; for each match with `wild ≤ option` add credited pts and update `contrib`.
- Law step: unfed records decay `pts = pts * 9943 / 10000` (half-life 20 dc-min); then stages; then the governor.
- `θ_eff = θ_tier * 100/speed_pct * g/100 * (1 << min(reverts, 2))`. `pct = pts * 100 / θ_eff`.

| Stage | enter | leave down | what happens |
|---|---|---|---|
| Stirring | pct ≥ 30 | < 20 | `omens[0]` installed: world-only, cosmetic. No book entry. Max 6 at once. |
| Looming | pct ≥ 65 | < 50 | `omens[1]` installed (≤ 20 % of the law's magnitude), one villager remarks on it, book pencil entry with the cause so far. Max 3 at once. |
| Ready | pct ≥ 100, gate true, Looming for ≥ 60 s | < 80 | waits for a slot. |
| Enacted | governor picks it | – | omen rules removed, law installed, book ink entry, `LawEnacted` event (sound + forming animation). |
Falling back a stage writes `OmenFaded` ("The trees have stopped flinching"). Averting an omen is a real, visible choice.

### Pacing governor
Slot `k` opens when `dc_min ≥ SLOT_MIN[k]` (`10 * k^1.15`, baked as a const table, no floats):
`[10, 22, 35, 49, 64, 79, 94, 109, 125, 141, 158, 174, 191, 208, 225, 243, 260, 278, 296, 314, 332, 350, 368, 387]`, then +20 each.
1. **One enactment per slot.** Pick the Ready record with highest `pct`, ties by lower `TemplateId` then lower binding. Unused slots bank (max 2); banked slots fire ≥ 2 dc-min apart.
2. **Early open:** a slot opens at `0.8 * SLOT_MIN[k]` if some record has pct ≥ 150. With the 300 pts/min cap this puts the earliest possible first law at 8:00.
3. **Catch-up:** while a slot is open and unused, `g` falls linearly from 100 at `SLOT_MIN[k]` to 25 at `1.3 * SLOT_MIN[k]`. At `1.3 *` the top record with pts > 0 and a true gate is enacted regardless. An idle player has Folk neglect at 750 pts by minute 10, so the idle case lands at ~11 min.
4. **Feedback on distance:** every 1200 ticks compute `D(now, sig0)` (§8) and compare with target `D*` (centi-points, linear between knots, dc-min → D): `0:0, 10:300, 30:1000, 60:2000, 120:3600, 180:4700, 300:6200, 600:8000`. If `D < 0.8 D*`: `g *= 85/100` and bank one bonus slot per 30 dc-min. If `D > 1.25 D*`: no new slots open.
Result at Normal: first law in [8, 13] min; 5 laws by ~1 h; 19 by 5 h.

### Whispers (the first 60 seconds)
A whisper is a transient one-shot Rule set (≤ 3 min, cosmetic or trivially mechanical), never a law, logged as `Whisper`. Each has `feed: (kind, sel, count)`.
- First whisper: allowed from tick 300; fires the moment any whisper's count is met. **Deadline** `W = clamp(900 * 100 / speed_pct, 400, 1100)` ticks: if none has fired, fire the one for the actor's largest ledger cell, or `idle_bird` if the ledger is empty.
- Afterwards: at most one per 90 dc-s, min gap 40 s real, max 2 live. Each whisper id fires once per world per family.

| id | fires on | effect |
|---|---|---|
| `leaf_shiver` | Harvest tree ×1 | trees within 12 m shiver, one drops a seed that rolls away from you |
| `herd_stare` | Kill ×1 | same-family creatures within 24 m stop and face you for 3 s, then bolt |
| `curious_builder` | Place ×10 | nearest villager walks over, looks at your work, says one line about it |
| `echo_dig` | Dig ×15 | three knocks answer from below |
| `first_word` | Say ×1 | the listener repeats your claim to the next villager within earshot, slightly wrong |
| `ember_wink` | Burn ×1 | sparks drift toward you against the wind |
| `follow_me` | Feed ×1 | the fed creature follows you for 60 s |
| `idle_bird` | Idle ×1 | a small bird lands on your head and sings until you move |

### Strength, escalation, chains
- `strength: u8` starts at 60. +1 per `θ/20` further pts fed (max 100). −1 per 15 unfed dc-min (floor 30). Locked laws never lose strength.
- Every scalable number in a law (chance, radius, prop delta, budget) is applied as `v * strength * mag_pct / 6000`, clamped by `limits`.
- Escalation: at strength 100, if `next` exists and its tier is unlocked, the law is replaced in place by `next` (same LawId lineage via `parent`, no slot used, max one escalation per 10 dc-min, entry `Escalated`).
- Chains: a template may feed from `LawActive(other)` (pts/min). Depth is capped by the wild option. The child's `Cause.kind = Chain(parent)`.

## 5. Cause and attribution
```rust
struct Contrib { actor: ActorId, kind: DeedKind, family: FamilyId, pts: u32, count: u32 }
struct Cause { kind: CauseKind, contrib: [Contrib; 4], share_pct: [u8; 4], first_tick: u32, enact_tick: u32, region: RegionId,
               pos: IVec3, quote: Option<TextRef>, witness: Option<EntityId> }
enum CauseKind { Deed, Word, Creation, Neglect, Director, Magician { mistake: bool }, Chain(LawId), Import }
```
- `contrib` keeps the top 4 `(actor, kind, family)` by pts with the space-saving rule (new key replaces the smallest and inherits its pts as error; fine for display). `share_pct` is normalised to sum 100 at enactment.
- `CauseKind` = source of the largest share. `pos` = pts-weighted centroid of contributing deeds. `quote` = the claim text for Word causes.
- Book sentence is generated from data: "Because you felled 94 oaks in the North Wood (71 %) and burned 12 (29 %). First seen day 1, became law day 2."
- In world: `Rule.source = LawId`. The first 3 times a law's rule fires within 16 m of the player, the sim emits `RuleFired { law, pos }` and the HUD shows the law's glyph; looking at an affected thing and pressing Inspect opens its book page. Chains show as a tree whose root is never `Chain`.

## 6. World History book
```rust
struct History { entries: Vec<Entry> /* cap 4096; oldest Whisper/Omen entries are dropped first */, laws: Vec<LawRecord> /* cap 256 */ }
struct Entry { id: u32, tick: u32, day: u16, kind: EntryKind, law: Option<LawId>, cause: Cause, text: TextRef, d_centi: u16 }
enum EntryKind { Whisper, OmenLooming, OmenFaded, Enacted, Escalated, Superseded, Faded, Reverted, Restored, Locked, Unlocked,
                 Sealed, DirectorEvent, MagicianBend, OptionChanged, Imported, Rejected }
struct LawRecord { id: LawId /*u16*/, template: TemplateId, binding: Binding, tier: Tier, status: LawStatus, sealed: bool, strength: u8,
                   cause: Cause, enacted_tick: u32, parent: Option<LawId>, children: SmallVec<[LawId; 4]>, reverts: u8,
                   expires_dc: Option<u64>, name: TextRef, changed_by: ActorId }
enum LawStatus { Active, Locked, Reverted }
struct TextRef { template: TextId, args: [TextArg; 4], enriched: Option<StrId> }   // procedural text always exists; AI text ≤ 240 chars is optional
```
Pages: **Timeline** (entries by day, pencil for omens, ink for laws) · **Laws** (Active / Locked / Reverted, each with cause, what it changes in plain rule sentences, Revert / Lock / Restore / Seal) · **Your deeds** (top 10 ledger cells and what they are pushing toward, as bars to the next stage) · **Distance** (D now, the six components, graph over time from `d_centi`).

## 7. Revert, lock, conflicts, caps
Laws never edit base definitions. They install three removable layers keyed by LawId: `rules`, `overlays` (`effective_prop = clamp(base + Σ deltas, 0, 100)`), `mods`. So revert is exact and instant.

| Action (Command) | Allowed when | Effect |
|---|---|---|
| Revert | any Active or Locked law, free, always | remove the 3 layers next tick; run `on_revert` cleanup (budgeted); status `Reverted`; its Pressure record set to 0 and blocked for 30 dc-min; `reverts += 1` doubles θ (cap ×4). Already-changed blocks and living creatures stay; they simply stop behaving the new way. Species a law created stop spawning and die out unobserved. |
| Revert with descendants | law has children | same, applied to the whole chain. Default revert leaves children; a child whose gate needs the parent expires in 60 s (`Faded`). |
| Lock | Active law, ≤ 12 locks | status `Locked`: cannot be superseded, faded, bent by magicians or Director, escalated, or lose strength. Does not count toward the active cap. |
| Unlock | Locked | back to `Active`. |
| Seal | Reverted law | `sealed = true`: that `(template, binding)` never gains pressure again. |
| Restore | Reverted, not sealed, no claim conflict, cap free | re-installs with the original cause and strength 60. |
All are `Command::LawSet { law, op, by }`, so they replay and will work in multiplayer. Magician bends are temporary laws with `expires_dc` and `CauseKind::Magician`.

**Conflicts.** `Claim = (Scope, Aspect)`, `Scope ∈ {Family(id), Village, Region(id), Player, Global}`, `Aspect ∈ {Activity, Temperament, Trust, Diet, Habitat, Mobility, Growth, Population, Social, Nature, Stability, Belief, Economy, Speech, Rule, Style, DayNight, Light, Fire, Lightning, Deep, Roads, Items, Names, Magic, Sleep, Death, Decay}`. Two installed laws may not hold the same claim. When a Ready record collides with a law: Locked law wins → record held at 99 %, book hint "blocked by a locked law". Otherwise higher tier wins; equal tier → the newcomer wins only if `pct ≥ 125`. The loser becomes `Reverted` with entry `Superseded` (restorable). Opposites share a claim on purpose (`butchers_shadow` vs `gentle_hand`), so the world follows who you are now.
**Mods** on the same `ModKey` multiply, then clamp to the key's range in `limits` (gravity 25–300 %, day/night length 50–400 %, growth 0–400 %, spawn 0–300 %, price 25–400 %).
**Caps** (`limits`): active unlocked laws 16/24/32/40 by wild · ≤ 6 per Group (`Fauna, Flora, Folk, Faith, Sky, Earth, Craft, Self`) · ≤ 3 claims per family · installed law rules ≤ 256 · custom templates ≤ 64 · Looming ≤ 3 · whispers live ≤ 2. At the cap, a new enactment retires the weakest unlocked Minor law (lowest strength, then oldest) as `Faded`; if none exists the record waits.

## 8. Divergence distance D(A, B) ∈ [0, 100]
Each world keeps a `WorldSignature` (≤ 16 KB, stored uncompressed in the `.world` header, so two files compare without loading chunks). `sig0` is the signature at tick 0 of the world's origin.
```rust
struct WorldSignature { laws: Vec<(u64 /*hash(template, binding)*/, u16 /*mass*/)>, props: Vec<(FamilyKey, [u8; 64])>,  // only families whose effective props differ from base, plus creations
                        eco: Vec<(FamilyKey, u16 /*population share, permille*/)>, beliefs: Vec<(u64, u8 /*adoption %*/)>,
                        mods: Vec<(ModKey, u16 /*pct*/)>, terrain: [i32; 256] /*current minus generated block count per family bucket*/ }
```
`FamilyKey` = stable id for built-ins, content hash of the definition for creations. Law `mass = tier_weight * strength` (Reverted = 0). `terrain` is maintained incrementally in `set_block` (two array adds). Missing keys count as zero. `sat(x, K) = x / (x + K)`.

| Component | x = L1 distance | K | weight |
|---|---|---|---|
| laws | Σ \|massA − massB\| / 100 | 12 | 35 |
| props | Σ families Σ 64 props \|a − b\| / 100 | 25 | 20 |
| ecology | Σ \|shareA − shareB\| in percent points (0–200) | 60 | 15 |
| beliefs | Σ \|adoptA − adoptB\| / 100 | 2 | 10 |
| mods | Σ \|pctA − pctB\| / 25 | 8 | 10 |
| terrain | Σ buckets \|ΔA − ΔB\| / 10 000 | 20 | 10 |

`D = Σ weight * sat(x, K)`, computed in u64 as centi-points 0–10000. Each `x` is an L1 metric and `sat` is concave with `sat(0) = 0`, so D is a true metric: `D(A,A) = 0`, symmetric, triangle inequality holds. "Unrecognizable" is defined as `D(world, sig0) ≥ 60`.
Worked check at 5 h Normal vs Classic: 8 Minor + 8 Major + 3 Epochal at strength ~75 → x = 42 → 0.78; props x ≈ 50 → 0.67; ecology 0.60; beliefs 0.55; mods 0.43; terrain 0.43 → **D ≈ 64**. At 10 min (one Minor law at 60): D ≈ 3. Two different 5 h worlds score ≈ 70 against each other.

## 9. Forty worked laws
Notation: `Mi/Ma/Ep` tier · group · `wN` min wild. `OV` prop overlay · `MOD` global modifier · `R:` rule as `trigger ? conditions → effects [chance, cooldown, budget]`. Numbers are at strength 60, mag 100. `$S` = bound family, `$P` = bound predicate.
The table is shorthand for `ws-types` data, expanded per binding at install: `Tick(n)` → `Trigger::Every` (≤ 54 min; daily rules use `DayPhase` + a `Counter`) · `TimeIs` → `DayPhase` · `Near/Sees/Holds/Light/y<` → `Cond::Near/Is/Holding/Light/Height` · `Stalk/Flee/Follow/Come/Attack/Pray/Wander` → `Effect::Goal` · `Transform/Grow/Move(block)` → `SetBlock`/`Spread` (a move is Air + target in one rule) · `OV` → `ModProp` PropMods on the law · `PlotUses, CellPasses, DugVolume, per-night budgets` → `Counter` keys owned by ws-law · villager verbs (`AssignJob, Build, Elect, Tithe, LockDoor, Gift, Tribute, Festival, Relation, Credulity, Grudge, AddBelief`) → `Effect::Emit { signal }` handled by ws-mind · `[chance, cd, budget]` → `Rule.chance/cooldown/budget`.

| # | id · tier/group/wild | fed by · gate | Looming omen | law | claim |
|---|---|---|---|---|---|
| 1 | `hunted_go_nocturnal` Mi/Fauna/w1 | Kill $S[Aggressive≥40] 60 · recent ≥ 6, pop < 70 % | survivors watch from the treeline at dusk | OV $S Nocturnal+60, Aggressive+25 · R: TimeIs(Night) ? Near(player,48) & PackSize≥2 → Stalk(player) [cd 60 s, 2/night] | ($S, Activity) |
| 2 | `prey_grows_wary` Mi/Fauna/w1 | Kill $S[Fearful≥40] 60 · recent ≥ 8 | the herd lifts its heads together when you draw a weapon | OV $S Fearful+40, Social+30 · R: Near(player,28) ? PlayerHolds(Weapon) → Flee(40) + Emit(alarm_call) [cd 20 s] | ($S, Temperament) |
| 3 | `pack_remembers` Ma/Fauna/w2, next of 1 | #1 at strength 100, or Kill $S total ≥ 30 | one $S follows you at a distance for a whole day | OV $S Smart+60 · R: Near(player,40) ? Night & Unseen → Call(pack,3) [cd 5 min, 2/night] · R: OnKilledBy(player) ? Witnessed → Mood(villagers 32 m, Fear+20) | ($S, Social) |
| 4 | `trees_fear_axe` Mi/Flora/w1 | Harvest $S[Tree] 12 · recent ≥ 60, planted/felled < 20 % | leaves shiver when you hold an axe | OV $S Hard+20 · R: Near(player,6) ? PlayerHolds(Axe) → Drop(sapling, 4 m away) + Emit(leaf_shiver) [15 %, cd 30 s] | ($S, Temperament) |
| 5 | `forest_walks` Ma/Flora/w3, next of 4 | #4 at strength 100 | at dawn a sapling stands one block from where you left it | R: Tick(1 min) ? Night & Sapling & Dist(bed)<64 & Unseen → Move(1, away from bed) [12 moves/region/night] | ($S, Mobility) |
| 6 | `tended_woods` Mi/Flora/w1 | Plant $S[Tree] 15 · planted ≥ 25, planted/felled > 150 % | blossom out of season near your home | OV $S Growth+40 within 96 m of bed · R: Tick(5 min) ? Mature & Dist(bed)<96 → Drop(fruit) [20 %, 6/day] | ($S, Growth) |
| 7 | `stone_resents` Mi/Earth/w2 | Dig $S[Stone] 2 · recent ≥ 400 below y 80 | pebbles trickle from fresh tunnel ceilings | OV ore Hard+15 · R: OnDug($S) ? y<80 → Transform(stone above → rubble[Loose]) [4 %, 20/region/min] | ($S, Stability) |
| 8 | `deep_wakes` Ma/Earth/w3, next of 7 | Dig total ≥ 3000 below y 64 | warm air and a hum in your oldest tunnel | MOD CaveAmbient+2 · R: Tick(2 min) ? DugAir & Light<4 → Grow(glow_lichen) [30/region] · R: Tick(10 min) ? DugVolume≥500 → Spawn(tunnel_grazer,1) [cap 6/region] | (Global, Deep) |
| 9 | `waters_empty` Mi/Fauna/w1 | Harvest $S[Fish] 12 · recent ≥ 40 | herons leave the shallows | OV $S Fearful+30, Swimming+40 · MOD Price($S)×2 · R: OnSpawn($S) ? Depth<4 → Cancel | ($S, Habitat) |
| 10 | `burnt_land_remembers` Mi/Earth/w1 | Burn Any 5 · recent ≥ 150 | grey grass sprouts in the ash | MOD FireSpread×0.6, Rain+20 % over burnt regions · R: Tick(1 min) ? AshSoil & SkyOpen → Grow(embergrass[Flammable 0]) [40/region] | (Global, Fire) |
| 11 | `fire_follows` Ma/Earth/w3, next of 10 | Burn recent ≥ 600 or 25 ignitions | your torch flames lean toward you | R: Tick(10 s) ? Fire & Near(player,8) → Spread(1, toward player) [2 %, 6/min] · R: OnPlaced(Torch) → Emit(spark) + Ignite(adjacent Flammable≥60) [3 %] | (Global, Fire) |
| 12 | `tired_soil` Mi/Flora/w1 | Harvest $S[Crop] 12 · one plot harvested ≥ 4× with no fallow day | pale leaves on your oldest plot | R: OnHarvested($S) ? PlotUses≥4 → Yield(−30 %) + Grow(weed, adjacent) [25 %] · R: Tick(1 day) ? Fallow → PlotUses(−2) | ($S, Growth) |
| 13 | `butchers_shadow` Mi/Fauna/w2 | Kill $S[Tameable≥50] 60 · recent ≥ 8 | livestock back away as you enter the pen | OV $S Tameable−40, Fearful+30 toward actor · R: TimeIs(Dusk) ? Villager(Herder) → Herd($S, pen) + LockGate | ($S, Trust) |
| 14 | `gentle_hand` Mi/Fauna/w1 | Feed $S 20, Tame $S 100 · fed ≥ 20, recent Kill $S = 0 | a $S follows you home unasked | OV $S Tameable+40, newborn Tameable+60; [Aggressive≥40] Fearful+30 within 32 m of bed · R: Near(player,12) ? Calm → Follow(player) [10 %, cd 2 min] | ($S, Trust) |
| 15 | `paths_form` Mi/Earth/w1 | Travel(re-crossed cell) 10 · a cell crossed ≥ 30× | grass thins where you walk | MOD WalkSpeed(path)×1.15 · R: OnStep(player) ? Grass & CellPasses≥30 → Transform(→ trodden path) [8/min] · MOD VillagerPathCost(path)×0.5 | (Global, Roads) |
| 16 | `long_nights` Ma/Sky/w2 | Wake 100 · 3 nights awake in a row, or 20 night kills | the moon hangs a little longer at dawn | MOD NightLength×1.2 · OV [Nocturnal≥50] Fearful−25 · R: TimeIs(Night) ? Villager & Sees(player) → Say(nickname) [1/night] | (Global, DayNight) |
| 17 | `dreams_leak` Ma/Self/w3 | Sleep 100 · ≥ 12 nights, slept > 60 % of nights | you wake holding dew that was not there | R: OnWake(player) → Spawn(item of a top-3 ledger family, at bed, Decay 60) [35 %, 1/day] | (Player, Sleep) |
| 18 | `things_want_owners` Mi/Craft/w2 | Place(stored) 2 · ≥ 2000 items in your containers | a dropped coin rolls toward your chest | R: Tick(1 s) ? DroppedItem & Near(container,6) → Move(1, toward container) + Insert [30/min] | (Global, Items) |
| 19 | `village_copies_you` Mi/Folk/w1 | Place 2 · ≥ 800 within 96 m of a village | a villager measures your wall with their hands | R: OnVillagerBuild → UsePalette(top-3 player block families) [70 %] · MOD Immigration+1/day (≤ villager-count option) | (Village, Style) |
| 20 | `sky_notices_towers` Mi/Sky/w2 | Place 2 · ≥ 100 above y 160 | static crackles at the top of your tower | R: OnWeather(Storm) → Lightning(highest player column within 128) [×3, cd 40 s] · R: TimeIs(Dawn) → Spawn(sky_nester, on top) [cap 4] | (Global, Lightning) |
| 21 | `doors_close` Ma/Folk/w1 | Harm 40/400 · recent ≥ 400 pts | children are called indoors as you approach | Relation(villagers, actor)−40 · MOD Price(actor)×1.5 · R: Near(player,16) ? Villager & Indoors → LockDoor · R: Tick(1 day) ? NoGuard → AssignJob(Guard) + AddBelief(actor, Dangerous) | (Village, Trust) |
| 22 | `gift_circle` Mi/Folk/w1 | Gift 80 · recent ≥ 12 to ≥ 4 villagers | a small parcel on your doorstep | MOD Price(actor)×0.8 · R: TimeIs(Dawn) ? Villager Relation≥60 → Gift(player, job item) [3/day] · R: Anniversary(first gift, 7 days) → Festival | (Village, Trust) |
| 23 | `shades_of_you` Ma/Self/w3 | Die 200 · total ≥ 5 | villagers leave flowers where you last fell | R: OnDeath(player) → Spawn(shade[holds 1 lost item, Aggressive 0], at pos) [cap 5] · R: TimeIs(Night) ? Shade → Wander(24) · R: Near(player,2) ? Shade → Drop(held) + Despawn | (Player, Death) |
| 24 | `guild_of_copies` Mi/Craft/w1 | Craft $S 25 · recent ≥ 30 of one item | a villager turns your $S over and over | MOD Price($S)×0.6 · R: Tick(1 day) ? Villager(Jobless) → AssignJob(Maker($S)) [cap 2] | ($S, Economy) |
| 25 | `shrine_to` Mi/Faith/w1 | Say($S is God) 120 · adoption ≥ 25 % | a villager bows slightly toward $S | R: Tick(1 day) ? Believer → Build(shrine, near $S else village centre) [cap 3] · R: TimeIs($S.hour) ? Believer → Pray(shrine) | ($S, Belief) |
| 26 | `church_of` Ma/Faith/w2, next of 25 | adoption ≥ 60 % for 2 days | someone starts wearing $S's colours | OV $S Sacred+80 · AssignJob(Priest) [cap 1] · R: OnHarmed($S) ? Witnessed → Grudge(actor,+40) · R: Tick(1 day) ? Believer → Tithe(1 item, shrine) · if $S = moon: MOD Growth(crops, moonlit)×1.5 | ($S, Belief) |
| 27 | `taboo` Mi/Faith/w2 | Say($S is Evil or Forbidden) 120 · adoption ≥ 30 % | villagers step around $S | OV $S Dread+70 · R: Sees($S creature,16) ? Villager(Guard) → Attack · R: OnTradeOffer ? Contains($S) → Refuse + Mood(−10) · R: Tick(1 day) ? $S block in village → Remove [10/day] | ($S, Belief) |
| 28 | `proof_demanded` Mi/Folk/w1 | Say(contradicts earlier claim to same listener) 150 · ≥ 4 | "That is not what you told the miller." | Credulity(villagers, actor)−30 · MOD BeliefSpread(actor)×0.5 · AssignJob(Skeptic) [cap 1] · R: OnSaid(claim) ? Skeptic within 12 → Ask(proof item) | (Village, Speech) |
| 29 | `names_bind` Mi/Fauna/w2 | Name 50 · ≥ 10 named creatures | a named animal turns when you say its name | OV Named Aging−50, Tameable+20 · R: OnSaid(name) ? Named within 32 → Come(player) · R: Tick(1 day) ? Villager → Name(own animal) [1/day] | (Global, Names) |
| 30 | `said_until_true` Ep/Faith/w4 | Belief($S is $P) adoption ≥ 80 % for 3 days | $S flickers with what they say it is | OV $S by $P: God → Sacred+80, Glow+40 · Alive → Alive+50, Speed+30, Hunger+30 · Food → Edible+80 · Evil → Dread+60 · Lucky → Charm+60 · Dead → Decay+60 · R (Alive): Tick(1 min) ? $S block & Unseen → Move(1, toward heat) [20/region] | ($S, Nature) |
| 31 | `oathstones` Mi/Folk/w1 | BreakPromise 150 · ≥ 3 broken | villagers count your coins twice | R: OnTradeOffer ? actor → RequirePrepay · R: OnPromise → Build(oathstone) + Witness(2) · R: OnPromiseBroken → Grudge(witnesses,+30) | (Village, Economy) |
| 32 | `crowned` Ma/Folk/w3 | Say(Self is King) 120, Gift 80 · adoption ≥ 50 %, mean relation ≥ 60 | someone calls you "my liege", half joking | AssignJob(Herald) [cap 1] · R: TimeIs(Noon) ? Villager → Tribute(1 job item, player chest) [4/day] · R: OnHarm(villager by actor) → PressureAdd(`doors_close`, 300) | (Village, Rule) |
| 33 | `finds_a_niche` Mi/Craft/w1 | Fuse 150, Describe 250, Place $S[Created] 2 · ≥ 8 instances alive or placed | wild animals sniff at $S | R: OnChunkPopulate ? Biome = first-placed biome → Generate($S) [1 per 4 chunks, cap 200] · OV best-matching eater Diet($S)+50 (eater chosen by highest Hunger × $S.Edible) | ($S, Habitat) |
| 34 | `goes_feral` Ma/Craft/w3, next of 33 | Neglect Creation($S) 120/min · count ≥ 40 | one $S looks slightly wrong | R: OnReproduce($S) → Mutate(3 seeded props, ±15) · R: Tick(10 min) → SpreadTo(adjacent biome) [1 biome/hour] | ($S, Nature) |
| 35 | `fusion_bleeds` Ma/Craft/w3 | Fuse 150 · total ≥ 12 | grass beside your fused block takes its colour | R: Tick(1 min) ? FusedBlock → OverlayNeighbour(r 2, its top prop +20) [0.5 %, cap 200 blocks/region] | (Global, Nature) |
| 36 | `spell_scars` Mi/Craft/w2 | Cast 40 · ≥ 25 in one region | the air shimmers where you cast most | MOD WildMagic(region)+30 · R: OnCast ? InRegion → Misfire(neighbouring effect) [5 %] · R: Tick(5 min) ? Plant & InRegion → OV Glow+30 [50/region] | (Region, Magic) |
| 37 | `village_carries_on` Mi/Folk/w1 | Neglect Folk 150/min | villagers stop looking up when you pass | MOD Price(actor)×1.2 · R: Tick(1 day) ? NoLeader → Elect(highest summed relation) · R: Tick(1 day) ? Leader → Build(wall or house) [40 blocks/day] · AddBelief(actor, TheOneWhoLeft) | (Village, Rule) |
| 38 | `home_reclaimed` Mi/Earth/w1 | Neglect Home 150/min | a vine on your doorframe | R: Tick(1 min) ? PlayerPlaced & Dist(bed)<32 & Unseen → Transform(→ mossy variant) [4/min] · R: Tick(1 day) → Spawn(nesting critter) [cap 3] · R: Tick(3 days) ? Villager(Homeless) → MoveIn | (Player, Decay) |
| 39 | `dark_thickens` Ma/Sky/w2 | Neglect Night 150/night · 3 nights never outdoors | the edge of your torchlight looks closer | MOD LightFalloff(night)+1 · OV [Nocturnal≥50] Size+20, Fearful−30 where Light<4 · R: TimeIs(Night) ? PathCell → Spawn(fireflies) [cosmetic] | (Global, Light) |
| 40 | `unwatched_multiply` Mi/Fauna/w1 | Neglect Wild($S) 100/min · pop ≥ baseline | $S tracks in your crops | MOD Spawn($S)×1.5 (regional cap) · OV $S Fearful−30 · R: TimeIs(Night) ? Near(crop,24) & NoPlayer(32) → Eat(crop) [6/night] | ($S, Population) |

Worked run (Normal, lumberjack): 0:20 first log → `leaf_shiver`. 3:10 Stirring (300 pts). 5:40 Looming, villager: "The oaks flinch at you." 8:20 Ready (1000 pts), held. 10:00 slot 1 opens → **The Oaks Fear the Axe**, cause "you felled 78 oaks (88 %), burned 9 (12 %)". 31:00 strength 100, slot 3 not yet open → waits; 35:00 Major unlocks → escalates to `forest_walks` if wild ≥ 3.

## 10. Cost and determinism
- Ingest ≤ 64 coalesced deeds/tick × ≤ 8 templates each: < 20 µs. Law step every 200 dc-ticks over ≤ 96 records: < 50 µs. Signature + D once per 1200 ticks: < 300 µs, spread over 4 ticks. Target for `ws-law`: mean < 0.1 ms/tick, max < 1 ms. No heap allocation in ingest (fixed arrays, pre-sized maps).
- Only integers, `BTreeMap` or sorted `Vec`, RNG as `rng(seed, tick, hash(template, binding), salt)`. No wall clock. Templates are iterated in id order.
- `LawState { dc, slot, banked, ledger, pressures, history, laws, custom_templates, sig0 }` is one postcard blob in the save and in `.world`.

## 11. Interfaces (assumed)
- **ws-sim → ws-law:** per-tick `&[DeedEvent]`; every 200 ticks `Census { pop: &[(FamilyId, u32)], baseline: &[(FamilyId, u32)] }`; `family_of(BlockId | SpeciesId) -> FamilyId`, `tags_of(..) -> TagSet`; fire cells carry `igniter: ActorId`; `set_block` updates `terrain[bucket]`.
- **ws-law → rule engine (as in `properties.md`):** `RuleIndex::apply_law(&Law)` / `remove_law(LawId)`, where `Law { id, rules: Vec<Rule>, prop_mods: Vec<PropDelta { sel: Sel, prop: Prop, delta: i8, scope }>, mods: Vec<ModDelta { key, mul_pct }> }` uses `ws-types` `Rule/Trigger/Cond/Effect/Prop/Sel`. ws-law owns `Counters`. Needed from the engine: PropMods as a removable layer, a `law: LawId` tag on expanded rules, and `RuleFired { law, pos }`. A per-actor or radius `scope` on PropMods is new.
- **ws-mind → ws-law:** `Say`, `Promise`, `BreakPromise` deeds with `ClaimId = (subject FamilyId, Predicate)`; every 200 ticks `BeliefStat { claim, adoption_pct }`. Its `LawProposal { claim, strength }` is taken as `PressureAdd` that makes the Faith record Ready (still needs a slot); `LawRetract` drops the record below Looming and, for an unlocked enacted law, reverts it as `Faded`. `Predicate ∈ {God, Evil, Forbidden, Food, Alive, Dead, Lucky, King, Dangerous}`.
- **ws-create → ws-law:** `FamilyCreated { family, key: FamilyKey, parents, by }`; Fuse / Describe deeds.
- **Director (`ws-law::director`) reads:** `ledger.tally(channel, family_kind, region) -> u32` (decayed), `ledger.top_deeds(channel, region, n)`, `ledger.new_magnitude_since(tick)` (credited pts). Channel map: Hunt = Kill · Fell = Harvest[tree] · Mine = Dig + Harvest[ore] · Build = Place · Farm = Plant + Harvest[crop] · Kind = Gift, Feed, Tame, Promise · Cruel = Harm, BreakPromise, Kill[Tameable≥50] · Preach = Say · Create = Craft, Fuse, Describe · Magic = Cast · Neglect = neglect cells · Roam = Travel.
- **Director and magicians write:** only `Command::PressureAdd { template, binding, pts, cause }` (its `ProposeLaw`) and `Command::LawBend { law, strength_delta, expires_dc }` (its `TempLaw`). Same slots, caps and book. `on_reverted(LawId)` / `on_locked(LawId)` callbacks go to the Director.
- **ws-ui:** reads `HistoryView` from the sim snapshot; sends `Command::LawSet { law, op: Revert | RevertChain | Lock | Unlock | Seal | Restore, by }`, `Command::SetDivergence { speed_pct, wild }`.
- **ws-ai:** optional `Command::EnrichText { entry, text }` and `Command::TemplateAdd { template }`, both schema-validated and wild-gated.
- **ws-save / import:** validate every id, clamp to §7 caps, text ≤ 240 chars; an unknown template drops its law with a `Rejected` entry. Never executes anything.

## 12. Open conflicts
1. Exact revert needs law PropMods to be a removable layer (`properties.md` agrees: "removes its expansion and PropMods"). Scoped PropMods (toward one actor, within a radius of the bed) and block moves are not in `ws-types` yet; without them rows 5, 13, 14, 30 lose detail.
2. **Two clocks.** `director.md` says the Director "owns when things happen" with drama points and its own tiers (W/S/T/U, T unlocks at tick 7200). This doc paces laws with slots. Proposal: the slot governor is the only gate for anything with a `LawId`; a Director T/U event that proposes a law spends a slot; the Director keeps full control of non-law events. Its W tier and my whispers must share one scheduler (mine guarantees the first one, the Director's takes over after tick 1200) or the player gets two whispers at once.
3. Both systems can answer the same deeds. Agreed split from `director.md`: single-channel threshold → law here; history or second channel → Director. Needs the shared "already answered" tag: a Pressure record at Looming or above marks its top deed cell as answered for 30 dc-min.
4. `change_wildness_pct`: this doc reads it as 100 = Classic (per `settings.rs`); `director.md` uses 0–100 ("wildness ≥ 30"). And `change_speed_pct` 0 (Frozen) is below the Director's 25 floor.
5. Ledger shape: the Director expects `Deed { id: DeedId, verb, target, magnitude }` and `Cause { deeds: [DeedId; 4], events, laws }`. This doc keeps aggregated cells, not a per-deed log, and puts `Contrib` in `Cause`. One `Cause` type must win; aggregated cells are the cheap one (512 cells vs an unbounded log).
6. `DECISIONS` fixes law status to Active/Locked/Reverted. I add `sealed: bool` and keep pre-law stages in `Pressure`, not in the law.
7. `FamilyId` / `FamilyKey` taxonomy and who assigns it to runtime creations is assumed, not owned here.
8. Belief adoption lives in `ws-mind`; Faith laws here only read it. Spread speed there must reach 25 % in ~8 min for a 12-villager village or word-laws miss the 10 min beat.
9. Revert does not rewind terrain or kill living creatures. The book must say so on the button.
10. Speed 0 (Frozen) breaks the 60 s promise by design; Tame misses D ≥ 60 at 5 h.
11. 256 installed law rules must fit the 8 ms tick alongside base content rules; needs a bench after the rule engine lands.
12. Villager deeds at 25 % weight need `ws-mind` to emit aggregated deeds cheaply for distant villages.

## 13. Tests (headless bot, `worldshaper bot`)
1. **Pacing, lumberjack script, Normal:** first `Whisper` at tick ≤ 900; first `Enacted` in ticks [9600, 15600]; it is `trees_fear_axe`.
2. **Idle bot:** `idle_bird` by tick 900; first law is a Neglect law by tick 15600.
3. **Speed scaling:** Fast gives first law in [4800, 7800]; Frozen writes zero entries in 72 000 ticks; switching Normal → Fast mid-run never moves `dc` backwards.
4. **5 h soak** (360 000 ticks, mixed script, wild 2): `D(world, sig0) ≥ 6000`; active laws in [14, 24]; no cap in §7 ever exceeded; `ws-law` mean < 0.1 ms, max < 1 ms per tick.
5. **Determinism:** same command log twice, and once with save/load at tick 50 000 → identical `LawState` hash and identical history bytes.
6. **Revert exactness:** hash of effective props + mods + installed rules before enactment equals the hash after Revert; the record gains no pressure for 30 dc-min; a sealed law never re-enacts in 2 h of feeding; Restore returns the enacted hash.
7. **Lock:** a Locked law survives a higher-tier claim collision, cap eviction, `LawBend` and strength decay over 2 h.
8. **Attribution:** every `Enacted` entry has ≥ 1 contrib, shares sum to 100, and walking `Chain` parents reaches a non-Chain cause within the wild depth cap.
9. **Metric:** on 200 random signatures `D(A,A) = 0`, `D(A,B) = D(B,A)`, `D(A,C) ≤ D(A,B) + D(B,C)`; installing any law strictly raises `D(world, sig0)`.
10. **Abuse:** 10 000 Kill deeds in one tick credit ≤ 300 pts that minute and enact nothing before `0.8 * SLOT_MIN[1]`.
11. **Import fuzz:** 10 000 mutated `LawState` blobs never panic, never exceed caps, and invalid laws become `Rejected` entries.
