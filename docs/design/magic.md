# Magic design (ws-create::magic)

## 1. What the player gets
- A spell is a three-glyph sentence: **Form + Verb + Subject** ("Touch, Raise, Heat"). Subjects are the world's properties, so anything that exists, including fused and described things, can be the noun of a spell.
- Magic is safe when you are practised and the air is calm, and risky when you spam it, overreach, or try something new. Risk is visible before you cast: the air in a strained place shimmers and sounds go off pitch.
- A bad miscast does not just hurt. It becomes a **Law** with your name on it, a scar on the ground where it happened, and a page in the World History. You can live with it, unbind it, revert it or lock it.
- Villager magicians use the same pipeline and make the same mistakes without you.

## 2. Data model
All of this is content in `content/glyphs.ron`, `content/spells.ron`, `content/miscast.ron`. A spell compiles to one ordinary `Rule`. No spell id is referenced in code.

```rust
struct SpellDef { id: SpellId /*u16*/, name: String /*<=32*/, form: Form, verb: Verb,
                  subject: PropId, object: Option<PropId> /*Swap only*/, mods: [Option<Mod>; 2], power: u8 /*25|50|75|100*/ }
type SpellHash = u64;            // hash of (form, verb, subject, object, mods, power); name excluded
struct Caster   { sway: u16, sway_max: u16, rank: u8 /*0..=5*/, known: GlyphSet /*3 bitsets*/,
                  practised: SmallSet<SpellHash>, state: CastState, focus: u8 /*0..=15 from held item*/ }
enum   CastState { Idle, Windup { spell: SpellHash, left: u8 }, Cooldown { left: u8 } }
struct Bend     { id: BendId /*u16*/, law: LawId, owner: EntityId, spell: SpellHash, center: IVec3, radius: u8,
                  power: u8, expires: Tick /*u64::MAX = permanent*/, origin: BendOrigin }
enum   BendOrigin { Cast, Miscast(u8 /*row*/), Ritual, Faith(BeliefId), Innate }
struct StrainCell { strain: u8 /*0..=100*/, bends: [Option<BendId>; 4], ritual: [(SpellHash, u8 count, Tick first); 2] }
```
Strain cells are 32x32-block columns, stored sparsely in a `BTreeMap<(i32,i32), StrainCell>` and dropped when empty.

### Forms (who or what is hit)
| Form | Selector | Default duration (ticks) | Cost | Rank | Persistent (makes a Bend) |
|---|---|---|---|---|---|
| Touch | one block/entity, reach 4 m | 600 | 1 | 0 | no |
| Self | caster | 600 | 1 | 0 | no |
| Bolt | first hit on a 24 m ray | 600 | 2 | 1 | no |
| Burst | sphere r=3 at caster, max 12 targets | 600 | 4 | 1 | no |
| Mark | rune on one block face, fires on step/touch, 8 uses | until used | 3 | 2 | yes |
| Ward | sphere r=5 at aim point, affects whatever is inside | 2400 | 6 | 2 | yes |
| Rain | column r=8 under open sky, top surface only | 1200 | 8 | 3 | yes |
| Kind | every block of the aimed BlockId, or creature of the aimed species, within r=16 | 1200 | 12 | 4 | yes |

### Verbs (what happens to the Subject prop `p`; `P` = effective power)
| Verb | Compiled effect | Cost | Inverse (for Flip) |
|---|---|---|---|
| Raise | `AddPropTimed(p, +P/2, dur)` | 2 | Lower |
| Lower | `AddPropTimed(p, -P/2, dur)` | 2 | Raise |
| Swap | `SwapPropsTimed(p, object, dur)` | 4 | Swap |
| Lend | `CopyProp(p, from: caster's held block or self, dur)` | 3 | Lower |
| Spread | `AttachRule(on Tick/40: neighbours AddPropTimed(p,+10,dur), budget P/5)` | 6 | Bind |
| Bind | `FreezeProp(p, strength P, dur)`: later changes weaker than P are ignored | 3 | Unbind |
| Unbind | contest against Bends, Marks, Binds, inscribed blocks at target (section 7) | 3 | Bind |
| Call | `Pull` entities with p >= 50 within 16 m toward target, P/10 m | 3 | Banish |
| Banish | `Push` entities with p >= 50 away from target, P/10 m | 3 | Call |
| Shape | `TransmuteNearest`: block becomes the registered block closest in props after p += P/2 | 6 | Shape (p -= P/2) |
| Reveal | `Highlight` everything with p >= 50 in range for 200 ticks; on a scar or Bend, shows its Cause | 1 | Reveal |
| Tie | `LinkProp(p, A -> B, dur)`: changes to p on the first target are mirrored on the second, budget 20 | 5 | Unbind |

### Modifiers (rank 2 allows one, rank 4 allows two)
| Mod | Effect | Cost multiplier | Miscast |
|---|---|---|---|
| Long | duration x3 | x2 | 0 |
| Wide | radius or target cap x2 | x2 | 0 |
| Deep | power +25 (max 100) | x1.5 | +10 |
| Quiet | no witness events, power x0.75 | x1 | 0 |
| Slow | windup +100 ticks | x1 | -10 |
| Twin | second target (Touch/Bolt), required by Tie | x2 | +5 |

### Subjects
One glyph per prop: `SubjectGlyph { prop: PropId, kin: PropId, study: u8 }`. `kin` is the prop a "Wrong noun" miscast slides to (Heat->Wet, Light->Loud, Growth->Rot, Weight->Float, Size->Speed, Fear->Hunger, Hard->Sticky). `study` is the prop value a thing must have to teach the glyph (default 60).

## 3. Cast pipeline
`Command::Cast { caster, spell: SpellDef, aim: Aim { origin, dir } }` (the full def travels in the command, so replays need no spell book).

1. **Validate.** Glyphs known, form rank <= caster rank, power <= 50 + 10*rank, mods allowed, `magic_strength > 0`. Fail: rejected, no cost.
2. **Cost.** `cost = ceil((form_cost + verb_cost * power/25) * product(mod multipliers))`. If `sway < cost`, deficit `D = cost - sway` is allowed up to 10 and is paid in health (1 HP per point). `D > 10`: rejected.
3. **Windup.** `5 * G` ticks, where `G` = glyph count (3 plus mods). Taking damage during windup ends it as a Fizzle at half cost.
4. **Miscast check.** `miss = clamp(4*G + S/2 + 2*D + N + T + M - 6*R - F, 1, 90) * wild/100`
   - `S` cell strain, `D` deficit, `N` = 10 if the hash is not in `practised`, `T` = 15 if the subject is taboo here (section 9), `M` mod terms, `R` rank, `F` focus, `wild` = the "how wild changes get" option (50..200).
   - Roll `rng(seed, tick, caster, 0x4D01) % 100 < miss`.
5. **Resolve.** Clean cast: `P = min(100, power * magic_strength/100 * (100 + credence + belief_bonus)/100 * (100 - null)/100)`, then run the compiled Rule. Miscast: section 5.
6. **Aftermath.** Cell strain `+= ceil(cost/2)` (+5 more on a miscast). Clean cast adds the hash to `practised`. Emit `Witnessed` unless Quiet. Cooldown 10 ticks.

Compile: `Rule { trigger: Cast(hash), conditions: form selector, effects: [verb effect], chance: 100, cooldown: 10, budget: form target cap }`. Persistent forms wrap the Rule in a scoped Law and a `Bend`.

## 4. Sway and strain
- `sway_max = 20 + 10*rank`. Regen 1 per 40 ticks, scaled by `magic_strength/100`. Doubled while the caster's cell has strain >= 50 (wild air feeds you, which is the temptation). Sleeping refills it.
- Strain decays 1 per 400 ticks. Feedback tiers, driven only by the number: 25 shimmer, 50 off-pitch ambient sound and drifting motes, 75 small objects lift and settle.
- Typical loop: Warm Hands costs 3 and adds 2 strain. Twenty casts on one spot in three minutes puts the cell near 35. Walk 40 m and you are back on calm ground.

## 5. Miscast table
`sev = d100 + S/2 + power/4 + 2*D + (magic_strength - 100)/5`, d100 from `rng(seed, tick, caster, 0x4D02)`. Capped at 99 unless `S >= 60`; capped at 90 if `wild < 75`. Rows are data: `MiscastRow { lo, hi, kind: MiscastKind, a: i16, b: i16 }`. Cost is always paid.

| sev | Kind | What happens | Lasting |
|---|---|---|---|
| 1-30 | Fizzle | grey puff, nothing else | no |
| 31-45 | Sputter | resolves at half power | no |
| 46-55 | Drift | resolves on the nearest other valid target within 8 m | no |
| 56-63 | Swell | radius and target cap x2, strain +10 | no |
| 64-70 | Backwash | resolves on the caster | no |
| 71-76 | Flip | verb replaced by its inverse | no |
| 77-81 | WrongNoun | subject replaced by its `kin` prop | no |
| 82-86 | Echo | recasts itself at this spot every 1200 ticks, 5 times | Bend, expires |
| 87-90 | Stray | a wisp entity wanders up to 64 m from here and applies the spell to what it touches, 20 uses | Bend, expires |
| 91-94 | Graft | the effect is baked permanently into the target's BlockId or species within 48 m | Law |
| 95-97 | Stick | the spell becomes a permanent Ward, r=32, at half power | Law |
| 98-99 | Habit | world-wide Law at quarter power ("all water is slightly warm") | Law |
| 100+ | Tear | Stick, plus a Rift block that casts a random spell the caster knows at power 25 every 600 ticks, 50 times, then seals | Law |

### How a miscast becomes a traceable change
For rows 82 and up:
1. Build `Cause { kind: Miscast, actor, spell: SpellDef, tick, pos, miss, sev, row, witnesses: [EntityId; <=8] }`.
2. `ws_law::propose_law(LawDraft { name, rules: [compiled rule, re-triggered per row], scope, expires, cause })`. The name comes from a fixed grammar: `"{Actor}'s {row adjective} {spell name}"`, for example "Pell's Stuck Lantern Thought". Row adjectives: Echoing, Stray, Grafted, Stuck, Habitual, Torn.
3. Place a **scar**: a decal on the nearest solid block face storing the `LawId`. It glows faintly in the spell's subject colour. Looking at it shows the law name; Reveal on it or opening History shows the full Cause.
4. History gets one entry with the row text, the numbers (miss %, sev) and the witness names.
5. Revert in History removes the Law, its Bend and the scar. Lock makes it immune to Unbind and to fading.

## 6. Bending laws on purpose
- Every persistent cast is a **Bend**: a scoped Law that expires. Limits: 4 Bends per cell (a fifth cast fails with "the air here is full"), 256 Bends per world, 64 permanent magic Laws per world. At 64, the unlocked permanent Law with the lowest power, oldest first, fades: status Reverted, cause "Faded", recorded in History.
- **Ritual.** Three clean casts of the same `SpellHash` with a persistent form in the same cell within 24000 ticks make it permanent at half power, origin `Ritual`, Cause kind `Ritual` listing all three casts. Three magicians casting it once each count the same, so villages can do this without the player. The cell shows a ring of three marks filling in, so the player sees it coming.
- Entities check the Bends of their own cell every 10 ticks, staggered by entity id. Block effects from Kind and Rain run through the normal per-rule and per-region budgets.

## 7. Counter-magic
- **Unbind** is a contest with no roll: `attack = P + 10*rank` against `defence = bend.power + 10*owner_rank + 20 if permanent`. `attack >= defence`: the Bend ends, and a permanent Law goes to Reverted with Cause `Unbound { by }`. Otherwise the remaining duration is multiplied by `1 - attack/defence` and the cell gains 5 strain. A Locked law cannot be contested; the cast fizzles with "This law is locked."
- **Null.** `null` in step 5 is the highest `Null` prop among the target, what it wears or holds, and the block it stands on. Null 100 means magic does nothing there. Villagers who fear magic build with null stone (ws-mind decides).
- **Bind** shields one prop: any later change to it with power below the Bind's is ignored.
- **Ward + Unbind** is an anti-magic field: every spell effect entering it must win the Unbind contest against the ward.
- **Reveal** is the forensic tool: it reads a scar's or Bend's Cause without the book.

## 8. Learning and discovery
- Start: Touch, Self, Raise, Lower, and the Heat glyph. Warm Hands and Cold Word are in the book.
- **Subjects by study.** Use Study on a block or creature for 100 ticks. If one of its props is at or above that glyph's `study` value, you learn that glyph (highest unlearned prop first). Lava teaches Heat, a feather-light fused block teaches Float. Fusing things to make an extreme prop is the way to reach rare glyphs.
- **Verbs** from magicians (section 9), from scrolls placed in structures by ws-gen, and from watching: witnessing a Flip teaches the inverse verb that appeared.
- **Forms** unlock with rank. **Rank** counts distinct practised hashes: 3, 8, 16, 30, 50 for ranks 1 to 5. Repeating one spell never raises rank.
- A saved spell is a `SpellDef` and goes into the Creations library. Import: enums must parse, power one of the four values, name <= 32 chars, subject prop must exist in this world, otherwise the spell is dropped. In survival an imported spell is greyed out until its glyphs are known ("missing: Rain"); in creative it is usable at once. Imported spells start unpractised.

## 9. Magicians, beliefs, fusion
**NPC magicians** are villagers with job `Magician` and a `Caster`. Count = `round(villagers/12 * magic_strength/100)`, at least 1 when magic is on.

| Archetype | Rank | Known spells | Trait |
|---|---|---|---|
| Hedge | 1 | 3 | Curious: experiments when idle |
| Adept | 3 | 6 | takes commissions |
| Loremaster | 5 | 10 | teaches, joins rituals |

Every 200 ticks (staggered) a magician with enough sway takes the first matching row of `content/cast_motives.ron`:

| Priority | Motive from ws-mind | Casts |
|---|---|---|
| 1 | hurt villager within 8 m | spell tagged `heal` |
| 2 | hostile creature within 16 m | tag `repel` |
| 3 | grudge >= 60 against someone within 24 m | tag `curse` |
| 4 | player commission accepted | the commissioned spell |
| 5 | village need (cold, dry crops, dark) | tag matching the need |
| 6 | pious, at shrine | any known spell whose subject matches the belief |
| 7 | Curious and idle for 1200 ticks | random valid composition of known glyphs (unpractised, so it often miscasts) |

- The Classic valley has one authored Hedge magician, Pell, whose row 7 fires at the first dawn. That is a reliable early surprise, produced by data.
- Teaching: relationship >= 40 gives one subject glyph per day, >= 70 gives one verb. Commission price = spell cost in trade value.
- Magicians outside the full-sim radius are not ticked. Once per 24000 ticks each rolls `2% * magic_strength/100 * wild/100`; on success a Stick law for one of their known spells is proposed at their home cell with a normal Cause.

**Beliefs.** Magic reads three numbers from ws-mind and sends one event.
- `credence(caster)`: `min(25, 2 * villagers who believe this caster is powerful)`, added to power in step 5.
- `belief_bonus(subject, cell)`: `min(50, 5 * adherents)` when a local belief reveres the subject's concept (moon -> Light at night, rain -> Wet). Tell the village the moon is a god and Lantern Thought gets stronger there after dark.
- `taboo(subject, cell)`: adds `T = 15` and makes witnesses angry.
- `Witnessed { caster, spell, outcome: Clean | Miscast(row), pos }` goes to at most 8 villagers within 24 m with line of sight, nearest first. ws-mind turns these into memories: rain during a drought seeds "X brings rain"; three witnessed miscasts seed "magic is dangerous", which can end in a ban, Quiet casting and exile.
- **Faith Bends.** A belief with >= 6 adherents and conviction >= 70 makes ws-mind create a Bend (`Ward, Raise, subject`, power `min(40, 3 * adherents)`) at the shrine, origin `Faith`. It fades when adherents drop below 6. Unbinding it sends a `Heresy` event.

**Fusion.**
- **Inscribe.** Fusing a scroll with a block makes a runtime block: base props, plus the spell's Rule with its trigger swapped by form (Touch -> Touched, Mark -> Stepped, Burst and Ward -> Tick every 200, Bolt -> Hit). Its `Charge` prop starts at the spell's power and drops by 1 per firing; at 0 it reverts to the base block. Raise Charge refills it. Inscribed blocks are deduplicated by `(base BlockId, SpellHash)` and capped at 256 of the world's 2048 runtime ids.
- **Innate casters.** Any creature with `Arcane >= 50` (from fusion or describe) gets one spell, derived deterministically: `Burst, Raise, its highest prop, power 25`. It casts when threatened, with a flat 5% miss, through the same pipeline. An ember-furred fox that scorches the ground when cornered needs no new code.
- Fused blocks with extreme props are the main source of new subject glyphs (section 8).

## 10. Magic strength option
`magic_strength: u8`, 0..=200 in steps of 25. Presets: Off 0, Faint 50, Classic 100, High 150, Wild 200. Changeable mid-game through `Command::SetOption`, applied on the next tick.

| Reads it | Effect |
|---|---|
| power (step 5) | x strength/100, capped at 100 |
| sway regen | x strength/100 |
| severity | + (strength - 100)/5 |
| magician count, distant roll | x strength/100 |
| 0 | Cast rejected, glyph UI hidden, magicians work as herbalists, all Bends suspended (kept, not ticked) and resume when magic returns |

## 11. Starter spells (`content/spells.ron`)
Cost is computed, shown here for checking. "Start" = in the player's book; names in the last column are who knows it in the Classic valley.

| # | Name | Form | Verb | Subject | Mods | Power | Cost | Rank | Tags / known by |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Warm Hands | Touch | Raise | Heat | - | 25 | 3 | 0 | need:cold / Start |
| 2 | Cold Word | Touch | Lower | Heat | - | 25 | 3 | 0 | Start |
| 3 | Lantern Thought | Self | Raise | Light | - | 50 | 5 | 0 | need:dark / Pell |
| 4 | Featherfall | Self | Lower | Weight | - | 50 | 5 | 0 | scroll |
| 5 | Quickroot | Touch | Raise | Growth | - | 50 | 5 | 0 | need:crops / Pell |
| 6 | Mend Flesh | Touch | Raise | Vigor | - | 50 | 5 | 0 | heal / Pell |
| 7 | Fleetfoot | Self | Raise | Speed | - | 50 | 5 | 0 | scroll |
| 8 | Douse | Bolt | Raise | Wet | - | 50 | 6 | 1 | need:fire |
| 9 | Wither | Bolt | Raise | Rot | - | 50 | 6 | 1 | curse |
| 10 | Calm Beast | Bolt | Lower | Fear | - | 50 | 6 | 1 | |
| 11 | Dry Spell | Burst | Lower | Wet | - | 50 | 8 | 1 | |
| 12 | Dread | Burst | Raise | Fear | - | 50 | 8 | 1 | repel, curse |
| 13 | Beckon | Bolt | Call | Hunger | - | 50 | 8 | 1 | |
| 14 | Shoo | Burst | Banish | Vigor | - | 50 | 10 | 1 | repel |
| 15 | Truthlight | Burst | Reveal | Arcane | - | 25 | 5 | 1 | |
| 16 | Borrowed Glow | Touch | Lend | Light | - | 50 | 7 | 0 | |
| 17 | Keep | Touch | Bind | Hard | - | 50 | 7 | 0 | |
| 18 | Undo Knot | Touch | Unbind | Arcane | - | 50 | 7 | 0 | counter |
| 19 | Trade Places | Touch | Swap | Heat (object Wet) | - | 50 | 9 | 0 | |
| 20 | Catching Green | Touch | Spread | Growth | - | 50 | 13 | 0 | |
| 21 | Tether | Touch | Tie | Heat | Twin | 50 | 22 | 2 | |
| 22 | Tripword | Mark | Raise | Loud | - | 75 | 9 | 3 | |
| 23 | Mire | Ward | Raise | Sticky | - | 50 | 10 | 2 | curse |
| 24 | Greenward | Ward | Raise | Growth | Long | 50 | 20 | 2 | need:crops |
| 25 | Stonefast | Touch | Raise | Hard | - | 75 | 7 | 3 | |
| 26 | Crumble | Bolt | Lower | Hard | - | 75 | 8 | 3 | |
| 27 | Loft | Touch | Raise | Float | - | 75 | 7 | 3 | |
| 28 | Remake | Touch | Shape | Heat | - | 75 | 19 | 3 | |
| 29 | Rainmaking | Rain | Raise | Wet | - | 75 | 14 | 3 | need:dry |
| 30 | Timber Dread | Kind | Raise | Fear | - | 50 | 16 | 4 | |

```ron
(id: 5, name: "Quickroot", form: Touch, verb: Raise, subject: "Growth", object: None, mods: (None, None), power: 50, tags: ["need:crops"])
```

## 12. Worked example
Rank 1 player, cell strain 40, first ever Quickroot on an oak sapling, full sway, no focus.
- Cost `ceil(1 + 2*2) = 5`. `miss = 4*3 + 40/2 + 0 + 10 - 6*1 = 36`. Roll 21: miscast.
- `sev = 60 (d100) + 20 + 12 + 0 + 0 = 92`: **Graft**.
- Law "Ansel's Grafted Quickroot": every oak sapling within 48 m has Growth +25 for good. A green scar sits on the dirt by the sapling. Two villagers saw it and now remember it. Strain goes to 48.
- Later the player can leave it (a fast orchard), Unbind it (attack `50 + 10` against `50 + 10 + 20`: fails, the scar dims, try again at rank 3), revert it in History, or lock it.

## 13. Interfaces assumed
- **ws-types:** `PropId(u8)` with props named Heat, Wet, Light, Loud, Weight, Float, Hard, Sticky, Growth, Rot, Vigor, Fear, Hunger, Speed, Size, Charge, Null, Arcane. `Trigger::{Cast(SpellHash), Touched, Stepped, Hit, Tick(u16), PropChanged(PropId)}`. `Effect::{AddPropTimed, SwapPropsTimed, CopyProp, AttachRule, FreezeProp, Pull, Push, TransmuteNearest, Highlight, LinkProp}`. `Command::{Cast, SetOption}`. `rng(seed, tick, entity, salt) -> u64`.
- **ws-law:** `propose_law(LawDraft { name, rules, scope: Scope::{World, Sphere { center, radius }, Kind { block_or_species, center, radius }}, expires: Option<Tick>, cause: Cause }) -> LawId`; `set_status(LawId, Active | Locked | Reverted, Cause)`; `status(LawId)`. The Director receives `MagicEvent::{Lasting { law, row }, Tear { cell }}` and may build on them.
- **ws-mind:** `credence(EntityId) -> u8`, `belief_bonus(PropId, cell) -> u8`, `taboo(PropId, cell) -> bool`, `motive(EntityId) -> Option<CastMotive>`, `relationship(a, b) -> i8`. Receives `Witnessed` and `Heresy`. Creates and removes Faith Bends through `magic::add_bend` and `magic::end_bend`.
- **ws-sim:** timed prop modifiers on blocks and entities, entity-to-cell lookup, the `limits` module holding `BENDS_PER_CELL 4`, `BENDS_WORLD 256`, `MAGIC_LAWS 64`, `INSCRIBED_BLOCKS 256`, `WITNESSES 8`.
- **ws-ui:** glyph wheel (hold to pick Form, Verb, Subject; slots 1-9 for saved spells), sway bar, strain effects from `StrainCell.strain`, ritual marks, scar tooltip.
- **ws-ai:** optional. May suggest a spell name, or turn a typed description into a `SpellDef` that goes through step 1 like any other. No key: the name grammar and the glyph wheel cover everything.
- **ws-save:** `Caster`, `Bend` list, strain map and scars are saved; spells are stored by value.

## 14. Open conflicts
1. Prop names and count: this needs Null, Arcane and Charge among the 64. If they are missing, magic needs three slots.
2. Laws must support a scope and an expiry. If ws-law only has world-wide permanent Laws, Bends need their own store and History needs a second entry type.
3. Lasting miscasts and the Director both make Laws. The pacing target (first lasting law near 10 minutes) needs one shared counter, or magic alone can beat it.
4. Strain cells are 32 blocks; if the region budget grid uses another size, pick one.
5. Player Lock beats Unbind here. If design elsewhere lets magicians break locks, the contest needs a rule for it.
6. Faith Bends are created by ws-mind but stored here. Ownership of their lifetime should be confirmed.
7. `TransmuteNearest` scans every registered block (up to 6144) per changed block. Fine for Touch, needs a per-tick cap or a lookup cache for Kind.
8. Timed prop changes on blocks need per-block state the palette format does not carry; a side table keyed by position, capped, is assumed.

## 15. Tests
1. **Replay.** Run a 2000-tick bot script with 200 casts twice from the same seed and command log; world hash, strain map and Law list are identical.
2. **Cost table.** All 30 starter spells compile to a valid `Rule`, and their computed cost and rank match the table in section 11.
3. **Miss formula.** With fixed inputs (rank 1, strain 40, unpractised, G=3), `miss == 36`; clamps hold at 1 and 90; `wild = 50` halves it.
4. **Severity coverage.** Sweeping d100 1..100 at strain 0/60/100 reaches every row; Tear never occurs below strain 60; nothing above row 90 occurs when `wild < 75`.
5. **Traceability.** Force a Graft: exactly one Law, one scar and one History entry exist, and the Cause holds the actor, tick, position, miss and sev. Reverting removes the Law, the Bend and the scar, and the props return to their old values.
6. **Caps.** A fifth Bend in one cell is refused; the 65th permanent magic Law fades the weakest unlocked one and never a Locked one; a Rift stops after 50 casts.
7. **Ritual.** Three clean Greenward casts in one cell within 24000 ticks make one permanent Law with a Ritual Cause listing three casts; a third cast at tick 24001 does not.
8. **Counter-magic.** Unbind with attack >= defence ends a Bend; a weaker one shortens it by the stated ratio; a Locked law is untouched; a target with Null 100 takes no prop change.
9. **Strength 0.** Casts are rejected, no Bend ticks, and setting it back to 100 restores every suspended Bend with its remaining duration.
10. **Cost of running.** 256 active Bends and 40 magicians in a loaded area: the magic part of the sim tick stays under 0.3 ms on the bench machine (report the hardware used).
