# Properties and the rule engine

One engine runs blocks, creatures, villagers, the player, items, spells and laws. A thing is `Props` + up to 8 `Rule`s. Physics ("natives") reads only effective props, so a law that sets `Flammable` to 0 on wood really stops wood burning, and anything a player invents is covered by every existing law whose selector matches its props.

## 1. Data model
- `Props = [u8; 64]`, 0 = absent, 1..=100. Slots 0..=62 are defined below, slot 63 is reserved and must be 0.
- Props live on the **definition** (`BlockDef`, `SpeciesDef`, `ItemDef`, `SpellDef`). `eff[def] = clamp(def.props, then every Active/Locked law's PropMod in LawId order)`, rebuilt only when a law or def changes.
- Entities (creatures, villagers, player, dropped/held items) carry an instance copy: `inst = eff[def] + up to 8 permanent deltas (Prop, i8) + up to 8 timed mods`. Blocks never have per-cell props.
- Each cell is `(BlockId u16, CellState u8)`. `CellState`: bits 0..=3 `level` (fluid level, growth stage, fuel left), bits 4..=7 flags `Burning, Wet, Charged, Hexed`. Entities carry the same 4 flags. `Hexed` has no native meaning: it is the free flag for curses, blessings and marks.
- A block changes nature by becoming another block. Each `BlockDef` has `forms: [BlockId; 8]` indexed by `Form { Burnt, Melted, Frozen, Soaked, Dried, Grown, Withered, Rotted }`; 0 = air for Burnt/Melted/Rotted, "no change" for the rest.
- Host kinds: **B** block, **C** creature/villager/player, **I** item, **S** spell. A prop set on a kind that does not use it is zeroed by the validator.

## 2. The 63 properties
"Native" is what the engine does with no rule. `v` is the effective value. RT = on a random tick of that cell/entity.

| # | Name | Kinds | Meaning and native behaviour |
|---|---|---|---|
| 0 | Solid | B | v>=50 collides as a full cube. 1..49 is passable and scales movement speed by (100-v)%. |
| 1 | Hard | B I | Dig ticks = 4 + 2v, divided by (1 + tool Sharp/25). 100 = unbreakable. Items: durability = 20v uses. |
| 2 | Mass | B C I | Knockback divided by (1 + v/25). Fall damage x (0.5 + v/100). A falling block deals v/5 damage. |
| 3 | Fluid | B | Flows down, then sideways up to 1 + v/14 cells (max 8), one step every 12 - v/10 ticks, using `level`. |
| 4 | Loose | B | Falls when the cell below has Solid < 50. Slides off a 1-wide pillar if v >= 70. |
| 5 | Opaque | B | Light attenuation = 15v/100 per cell. v >= 90 culls hidden faces. |
| 6 | Glow | B C I | Emits block light 15v/100. Entities and held items light dynamically at half radius. |
| 7 | Slick | B | Ground friction x (1 - 0.9v/100). |
| 8 | Bouncy | B C | Restitution v/100 on landing; fall damage x (1 - v/100). |
| 9 | Sticky | B C | Entities touching it move at (100-v)% speed and cannot jump if v >= 60. Loose neighbours do not fall. |
| 10 | Climbable | B | Entities climb at 3v/100 m/s. |
| 11 | Brittle | B I | Breaks without drops when hit or landed on with impulse > 100 - v. |
| 12 | Buoyant | B C I | Rises in Fluid at v/50 m/s. Loose blocks with v >= 50 float on fluid instead of sinking. |
| 13 | Porous | B | RT: takes the Wet flag from a Wet neighbour with chance v%; at v >= 50 turns into forms[Soaked]. |
| 14 | Heat | B C I | RT: ignites one neighbour with chance v x Flammable / 100 %; melts neighbours whose Meltable >= 100 - v; clears Wet nearby. Touch damage v/20 per second if v >= 40. |
| 15 | Cold | B C I | RT: clears Burning on neighbours; freezes neighbours whose Freezable >= 100 - v; touching entities move at (100 - v/2)% speed. |
| 16 | Flammable | B C I | Chance % to take the Burning flag per fire step from a Burning neighbour. Never while Wet. |
| 17 | Fuel | B C I | On ignition `level = 1 + 14v/100`. A fire step runs every 20 ticks and lowers level by 1; at 0 the cell becomes forms[Burnt]. Burning entities lose 1 HP per step. |
| 18 | Meltable | B | Becomes forms[Melted] next to Heat >= 100 - v. |
| 19 | Freezable | B | Becomes forms[Frozen] next to Cold >= 100 - v. |
| 20 | Wet | B C I | Counts as carrying the Wet flag permanently: puts out neighbours, waters Thirsty things within 4 cells. |
| 21 | Conductive | B C I | The Charged flag hops to Conductive neighbours, at most v/5 cells from its source, one cell per tick. |
| 22 | Charged | B C I | A charge source of power v. Touch damage v/10. Sets Charged on Conductive neighbours each 10 ticks. |
| 23 | Explosive | B C I | Explodes with r = min(8, v/12), power v when it gains Burning or Charged, or on Brittle break. |
| 24 | Corrosive | B I | RT: dissolves one neighbour with Hard < v (to air). Touch damage v/10 per second. |
| 25 | Toxic | B C I | Touching or eating it poisons: v/10 damage over 5 s. Creatures with Smart >= 30 avoid it after one exposure. |
| 26 | Alive | B C | Takes part in life sim. Entities: max HP = v. Blocks: can wither (Sunfed/Thirsty) and are valid food for grazers. |
| 27 | Growth | B C | RT with chance v%: level += 1; at level 15 the block becomes forms[Grown]. Creatures: juvenile to adult in (101 - v) x 240 ticks. |
| 28 | Spread | B | RT with chance v% x crowding (section 5): copies itself to one adjacent cell that is Fertile >= 20, not Alive, with Opaque < 50 above (non-solid spreaders take air cells touching a Solid). Budgeted. |
| 29 | Fertile | B | Multiplies Growth and Spread chance of things on or next to it by (1 + v/50). |
| 30 | Edible | B C I | Eating restores v/5 hunger. Marks prey and forage for anything with Hunger. |
| 31 | Healing | B C I | Eating or touching heals v/10 HP (touch: per second). |
| 32 | Hunger | C | Food bar drains v/100 per minute; below 30% the creature gets goal Seek(Edible). At 0 it loses 1 HP per 10 s. |
| 33 | Sunfed | B C | Needs sky or block light >= 15v/100. RT without it: block becomes forms[Withered]; creature loses 1 HP. |
| 34 | Thirsty | B C | Needs Wet within 4 cells. RT without it with chance v%: forms[Withered] / creature seeks water. |
| 35 | Decay | B I | RT with chance v/10 %: becomes forms[Rotted]. Items: spoil after (101 - v) x 1200 ticks. |
| 36 | Breeds | C | Two fed adults within 4 m produce one young with chance v/10 % per RT. Budgeted and capped by census. |
| 37 | Aging | C | Dies of age after (101 - v) x 2400 ticks. |
| 38 | Speed | C | Walk speed 8v/100 m/s. |
| 39 | Jump | C | Jump height v/25 blocks. |
| 40 | Flying | C | Can fly; gravity x (1 - v/100); cruise height v/5 blocks above ground. |
| 41 | Swimming | C | Speed in Fluid = Speed x v/50; v >= 60 breathes in fluid. |
| 42 | Burrow | C | Pathfinding may break blocks with Hard <= v at 1 block per 20 ticks. Budgeted. |
| 43 | Strength | C I | Melee damage v/5; knockback impulse v. Items: added to the wielder. |
| 44 | Armor | B C I | Damage taken x (1 - v/125). Blocks: added to Hard/2 against explosions. |
| 45 | Sharp | B C I | Tool dig divisor (see Hard) and +v/10 damage. Blocks: v/10 damage to entities moving through. |
| 46 | Size | C | Body scale 0.25 + 3.75v/100 m. HP x and Mass x (0.5 + v/50). |
| 47 | Aggressive | C | Attacks a seen target when v > target's Dread and own HP% > 100 - v. |
| 48 | Fearful | C | Flees a seen threat (Aggressive, Dread, or a remembered attacker) when v > own Aggressive, for 5 s. |
| 49 | Social | C | Stays within 16 - v/10 m of same species; alarms and goals copy to neighbours with chance v%. |
| 50 | Curious | C | Approaches things it has not seen in 2 min, and anything with Charm, to within 3 m. |
| 51 | Tameable | C | Being fed raises trust by v/5; at 100 the feeder becomes Owner (follows, defends). |
| 52 | Smart | C | Memory slots = v/10. Rule slots learnable through `Teach` = v/25. v >= 50 opens doors and uses items. |
| 53 | Senses | C | Perception radius v/4 m (max 25), checked every 10 ticks, staggered. |
| 54 | Nocturnal | C | v >= 50: sleeps by day, active by night. In its off-phase Senses and Speed are halved. |
| 55 | Stealth | B C I | Other creatures' perception radius toward it x (1 - v/125). |
| 56 | Magic | B C I S | Spells: effect amounts x (0.5 + v/100), mana cost v/5. Blocks within 4 cells restore v/20 mana per second. |
| 57 | Sacred | B C I | Villagers gain mood near it and take harm to it as an offence (event to ws-mind). |
| 58 | Dread | B C I | Fear source: Fearful creatures within v/8 m flee; villager mood drops near it. |
| 59 | Value | B I | Trade worth v. Villagers and hoarding creatures want it. |
| 60 | Charm | B C I | Curious creatures within v/8 m approach; villager mood rises near it. |
| 61 | Loud | B C I | Moving, breaking, stepping on or using it emits a sound event of radius v/4 m. |
| 62 | Levity | B C I | Gravity x (1 - v/50). Above 50 it falls upward; Loose blocks with v > 50 rise until blocked. |

## 3. Types (ws-types)
```rust
pub type Props = [u8; 64];
#[repr(u8)] pub enum Prop { Solid = 0, Hard, Mass, /* ... table order ... */ Levity = 62 }
pub enum Cmp { Lt, Le, Eq, Ge, Gt }
pub enum Flag { Burning, Wet, Charged, Hexed }
pub enum Who { Me, Other, Owner, Target }          // Other = trigger counterpart, Target = what the player/spell aims at
pub struct Sel {                                    // 12 bytes; match = mask test + <= 3 byte compares
    pub kinds: KindMask,                            // BLOCK | CREATURE | VILLAGER | PLAYER | ITEM | SPELL
    pub id: Option<DefId>, pub tag: Option<TagId>,
    pub need: ArrayVec<(Prop, Cmp, u8), 3>,
}
pub enum Where { Here, Above, Below, Other, Target, Offset(i8, i8, i8) /* each |n| <= 8 */,
                 RandomNear { r: u8, sel: Sel }, Ring { r: u8, sel: Sel, max: u8 /* <= 16 */ } }
pub enum BlockRef { Id(BlockId), Me, Air, Form(Form) }

pub enum Trigger {                                  // letters = host kinds allowed
    RandomTick,                                     // B C
    Every { ticks: u16 },                           // B C I(held)  ticks >= 20; puts a cell in the active set
    Placed, Broken { by: Sel }, NeighborChanged,    // B
    Touched { by: Sel },                            // B C I(dropped)
    Hit { by: Sel }, Strikes { what: Sel },         // B C  /  C I
    Used,                                           // B I S (interact, use, cast)
    Eaten, Ate { what: Sel },                       // B C I  /  C
    FlagSet(Flag), FlagCleared(Flag), LevelMax,     // B C I
    Born, Hurt, Died { by: Sel }, Killed { what: Sel }, // C
    Sees { what: Sel }, Hears { min_r: u8 },        // C
    DayPhase(Phase),                                // B C  Dawn | Noon | Dusk | Midnight | Moonrise
    Weather(WeatherKind),                           // B C  fires when the weather starts
    Counter { key: CounterKey, cmp: Cmp, v: i32 },  // any; fires once on crossing
    Spoken { topic: TopicId },                      // C (villagers)
    Signal(SignalId),                               // any; raised by Effect::Emit
}
pub struct Condition { pub not: bool, pub c: Cond } // flat, no nesting; all must pass
pub enum Cond {
    Prop { who: Who, prop: Prop, cmp: Cmp, v: u8 },
    Flag { who: Who, flag: Flag }, Level { who: Who, cmp: Cmp, v: u8 },
    Is { who: Who, sel: Sel },
    Near { what: Sel, r: u8, cmp: Cmp, n: u8 },     // r <= 8, counts stop at 16
    Adjacent { what: Sel, dirs: DirMask },
    Light { cmp: Cmp, v: u8 }, Phase(Phase), Weather(WeatherKind), Biome(TagId), Height { cmp: Cmp, y: u8 },
    Health { who: Who, cmp: Cmp, pct: u8 }, Holding { who: Who, what: Sel },
    Counter { key: CounterKey, cmp: Cmp, v: i32 },
}
pub enum Effect {
    SetBlock { at: Where, to: BlockRef },           // cost 1
    SetFlag { at: Where, flag: Flag, on: bool },    // cost 1 (Burning 2); works on cells and entities
    SetLevel { at: Where, delta: i8 },              // cost 1
    Spread { to: BlockRef, into: Sel, dirs: DirMask, count: u8 }, // count <= 4, cost 2 each, crowding applies
    Break { at: Where, drop: bool },                // cost 2
    Explode { r: u8, power: u8 },                   // r <= 8, cost r^3
    Spawn { what: SpawnRef, count: u8, r: u8, inherit: bool }, // count <= 4, cost 8 each; SpawnRef = Species(id) | Same
    Transform { who: Who, into: DefId },            // cost 4
    Damage { who: Who, amount: u8, kind: DamageKind }, Heal { who: Who, amount: u8 },
    ModProp { who: Who, prop: Prop, op: Op, v: u8, dur: u16 }, // entities only; Op = Add|Sub|Set|Min|Max; dur 0 = permanent
    Push { who: Who, dir: PushDir, force: u8 },     // Away | Toward | Up | Down | Facing
    Teleport { who: Who, r: u8 },                   // r <= 32, lands on a safe standable cell
    Drop { item: ItemId, count: u8 },               // count <= 8, cost 1 each
    Consume,                                        // removes Me (cell to air, entity gone, item -1)
    Goal { who: Who, goal: GoalKind, toward: Who, dur: u16 }, // Flee|Attack|Follow|Seek|Take|Wander|Guard|Worship|Sleep
    Feel { who: Where, mood: Mood, delta: i8 },     // ws-mind
    Remember { who: Who, fact: FactId, about: Who },// ws-mind
    Teach { whom: Sel, r: u8, rule: RuleId },       // cost 16; uses a Smart slot of each learner
    Count { key: CounterKey, delta: i16 },
    Emit { signal: SignalId, r: u8 },               // delivered next tick, r <= 16, cost 1
    Weather { kind: WeatherKind, dur: u16 },        // cost 50
    Fx { fx: FxId, sound: SoundId }, Say { line: TextId }, Record { kind: HistoryKind }, // free, cosmetic/history
}
pub struct Rule {                                   // ~96 bytes, no heap
    pub id: RuleId, pub trigger: Trigger,
    pub conds: ArrayVec<Condition, 4>, pub effects: ArrayVec<Effect, 4>,
    pub chance: u16,                                // per 10_000
    pub cooldown: u16,                              // ticks
    pub budget: Budget,
}
pub struct Budget { pub cap: u8 /* 1..=64 */, pub regen_per_min: u8 /* 0..=60 */ }
pub struct CounterKey { pub scope: Scope /* World | Region | Me */, pub id: CounterId }
pub struct PropMod { pub sel: Sel, pub prop: Prop, pub op: Op, pub v: u8 }
pub struct LawRule { pub host: Sel, pub rule: Rule } // a Law = <= 8 LawRule + <= 8 PropMod + <= 4 GlobalMod + Cause + status
```
Effects run in order. A failed budget check skips that effect and all later costed effects in the rule; free effects still run so the player sees the attempt (a fizzle Fx is added).

## 4. Indexing and evaluation
**Compile** (on any law/def change, on the sim thread, incremental per changed law or def): expand every `LawRule` to each def its `host` matches (against `eff` props) and fill
- `table[def][trigger_kind] -> (start: u16, len: u8)` into one flat `Vec<RuleIx>`, ordered by (LawId, slot); def-owned rules first.
- `trig_mask[def]: u32`, one bit per trigger kind, plus bit 31 = "has native tick props" (Heat, Cold, Growth, Spread, Porous, Corrosive, Decay, Sunfed, Thirsty).
- `section.ticking: bool` = any palette entry with RandomTick or native bit. Recomputed when a palette gains or loses an entry.
`Sel` in `Sees/Hit/Touched/...` and all `Cond`s are checked at run time against instance props. Full recompile worst case 6144 defs x 2048 law rules is about 12 M byte compares (< 15 ms); it is spread over ticks at 1 ms per tick and swapped in atomically.

**Per tick, in this fixed order** (rule engine budget 2.0 ms of the 8 ms tick):
1. **Events** from last tick: ring buffer of `Event { kind, host, other, pos, cause: CauseId, depth: u8 }`, drained in push order. Lookup = `trig_mask` bit test, then the table slice.
2. **Timers**: 256-slot wheel for `Every`, timed `ModProp` expiry and `Goal` durations.
3. **Active cells**: per section a sorted `Vec<u16>` of cell indices that are Burning, Charged, flowing, falling or host an `Every` rule. Sections visited in Morton order from a rotating cursor, at most 4096 cells per tick; the rest wait (slows, never drops).
4. **Random ticks**: 16 cells per `ticking` section inside the sim radius (128 blocks: up to 648 sections, about 10 k picks, about 0.1 ms). Cell = `rng(seed, tick, section_key, i) & 32767`. Each pick runs natives for the block's props, then its RandomTick rules. A cell is hit once per 102 s on average.
5. **Entities**: RandomTick when `rng(seed, tick, eid) % 64 == 0`; `Sees` rides the staggered 10-tick perception pass, which queries the spatial hash once per entity and tests every `Sees`/Aggressive/Fearful/Curious selector against that one result list.
6. **Apply**: effects append to a `WorldEdits` buffer; applied sorted by (section Morton key, cell index, RuleIx). First writer per cell per tick wins. Applying an edit pushes `NeighborChanged`/`FlagSet`/... events for the next tick.

Rule evaluation: `chance` roll first (`rng(seed, tick, host_key, rule.id) % 10_000 < chance`), then cooldown, then conditions left to right, then budget per effect. Cheapest rejects come first.
Cooldown storage: entities have `cool: [u32; 16]` ready-ticks (slots 0..=7 own rules, 8..=15 law rules by `RuleIx % 8`). Cell-hosted rules key the cooldown on `Other` if it is an entity, else on (rule, section) in a small sorted vec.
Unloaded sections run nothing. On load they get `min(elapsed_ticks, 24_000) / 100` catch-up random ticks of natives only (Growth, Decay, Sunfed, Thirsty), no rules, no Spread.

## 5. Budgets and hard limits (`ws_types::limits`)
Three buckets are charged for every costed effect and every budgeted native (Spread, Breeds, Burrow, fire ignition, Corrosive, Explosive):
| Bucket | Size | Refill |
|---|---|---|
| Rule | `budget.cap` (default 8, max 64) | `regen_per_min` (default 4, max 60), shifted right by fatigue |
| Region (per 32^3 section) | rules lane 48, natives lane 240 | fully each 1200 ticks, pro rata |
| Global | 400 units | per 20 ticks |
- **Fatigue**: each time a rule bucket hits 0, `fatigue += 1` (max 4, halves regen each step). 6000 quiet ticks remove one step. Fatigue 4 held for 12 000 ticks sets `runaway`: chance x 1/4 and one World History line ("the valley pushes back against X").
- **Crowding** for Spread (native and effect): `chance_eff = chance x (cap - n)^2 / cap^2`, n = count of that block in the target section (palette count), `cap = 16_384` (half a section), or 4096 for runtime-created blocks.
- **Census**: `census[def]` kept incrementally over loaded sections. Runtime-created block: max 150 000 cells. Any species: max 48 loaded, 6 per section; 600 creatures total. At the cap, Spread/Spawn/Breeds fail before charging.
| Limit | Value | Limit | Value |
|---|---|---|---|
| Rules per def / per law | 8 / 8 | Rules total / active laws | 4096 / 256 |
| Conditions / effects per rule | 4 / 4 | Radius: Near, Ring, RandomNear, Explode | 8 |
| `Every` minimum | 20 ticks | Events per tick | 4096 |
| Rule evaluations per tick | 8000 | Block edits per tick | 2048 |
| Emit chain depth | 4 | Explosion chain depth | 4 |
| Min cooldown: Spread / Spawn / Explode | 20 / 200 / 100 | Min cooldown: Teach / Weather | 1200 / 6000 |
| Max chance on RandomTick with costed effect | 2500 | Replication rate (count x chance / 10 000 / cooldown) | <= 0.05 per tick |
| Permanent ModProp per use / total drift per prop | 25 / 60 | Timed mods per entity | 8 |
Over the evaluation cap: remaining random ticks are skipped this tick and undrained events stay queued. Over the event cap: cosmetic events drop first, then `NeighborChanged`; `dropped_events` is a bench metric. Explosions break a cell at distance d when `Hard + Armor/2 < power x (r - d) / r`; entities take `power/4 x (r - d)/r`.

## 6. Validation (AI output and imported files, same path)
`validate(def | law, &Registry) -> Result<Validated<T>, Vec<Violation>>`. Only `Validated<T>` can become a Command. Numbers out of range are clamped and logged; structural faults reject the rule (the def survives with its remaining rules, a law survives if at least one rule or mod is left).
1. RON source <= 64 KB per def, `deny_unknown_fields`, names <= 48 chars, printable only. Enums are flat, so parse depth is bounded.
2. Props 0..=100, slot 63 zero, props not used by the host kind zeroed.
3. Every `BlockId/DefId/ItemId/TagId/SignalId/TextId/FxId/CounterId` resolves in the registry; imported ids are remapped first. `forms[]` must resolve and may not point at a block of another world's id space.
4. Trigger allowed for the host kind (letters in section 3). `ModProp`, `Goal`, `Remember`, `Teach` need an entity target; `SetBlock/Spread/Break/SetLevel` need a cell.
5. All limits in section 5. A costed effect with `cooldown` below its minimum gets the minimum. `cap = 0` or missing budget gets the defaults.
6. Creation graph: edge A -> B when a rule or form on A can produce B. Every cycle must pass through a costed effect, and no rule may list the same costed effect kind twice.
7. Signal graph (`Emit` -> rules on `Signal`) must be acyclic. Counters with ids below 1024 are engine-owned and read-only.
8. Rule engine counters only: no wall clock, no floats, no strings in conditions.
9. Duplicate rules (same hash of trigger, conds, effects) are merged. Totals over cap reject the newest.

## 7. Worked examples
Notation: `on Trigger [if conds] -> effects | chance%, cd ticks, budget cap/regen`. Unlisted chance = 100%, cd = 0.
**Blocks**
1. **Meadow turf**: `Solid 100, Hard 12, Alive 40, Spread 30, Sunfed 40, Flammable 15, Fuel 8, Fertile 30`, forms Withered = loam, Burnt = ash loam. No rules: it creeps over loam, dies under a roof, burns briefly.
2. **Emberflow** (`Fluid 20, Heat 90, Glow 80`): `on NeighborChanged if Adjacent(B Wet>=50) -> SetBlock Here Form(Frozen), Fx steam`. Frozen form is glasstone.
3. **Bramble** (`Solid 20, Sharp 40, Alive 30, Spread 10, Flammable 60`): `on Touched{by C} -> Damage Other 2 Pierce, Fx | cd 10`.
4. **Bouncecap** (`Bouncy 90, Glow 20, Alive 30`): `on RandomTick if Light<=6, Near(Me r4) < 5 -> Spread Me into (B Fertile>=20) x1 | 20%, cd 20, 6/2`. Fills caves thinly, never carpets them.
5. **Skyglass** (`Conductive 90, Brittle 60`): `on RandomTick if Weather(Storm), Height>=110 -> SetFlag Here Charged, Fx spark | 10%, cd 100`. Players build lightning rods to power things.
6. **Blastpod** (`Explosive 60, Alive 20, Growth 15`): native blast on fire. `on Hit{by any} -> SetFlag Here Burning | 5%`. Farming it is a gamble.
7. **Reedgrass** (`Alive 30, Thirsty 60`): `on DayPhase(Dusk) -> Spawn Species(glowmote) x1 r3 | 2%, cd 200, 2/1`.
**Creatures**
8. **Wolf** (`Alive 40, Speed 55, Aggressive 60, Social 70, Senses 60, Hunger 50, Edible 20`): `on Sees{C Edible>=20} if Health Me >= 30, Near(wolf r8) >= 1 -> Goal Me Attack Other 200`. Alone it only watches.
9. **Woolback** (`Fearful 70, Social 80`): `on Hurt -> Emit HerdPanic r8`; `on Signal(HerdPanic) -> Goal Me Flee Other 100`; `on Died -> Drop wool x2`.
10. **Gloop** (`Size 60, Bouncy 70, Alive 30`): `on Hurt if Prop Me Size >= 30 -> ModProp Me Size Sub 15 perm, Spawn Same x1 inherit | cd 200, 4/1`. Splits three times, then is too small to split.
11. **Magpie** (`Flying 70, Curious 80, Smart 40`): `on Sees{I Value>=40} -> Goal Me Take Other 200`; `on Hurt -> Drop (held), Goal Me Flee Other 100`.
12. **Molder** (`Burrow 40, Hunger 30`): `on Every{40} -> Break RandomNear{r1, B Hard<=40 Fertile>=1} nodrop, Count Region tunnels +1 | 3/3`. Leaves tunnels that later rules can read.
13. **Glowmote** (`Flying 80, Glow 60, Nocturnal 90`): `on DayPhase(Dawn) -> Fx fade, Consume`.
**Items**
14. **Striker**: `on Used if Prop Target Flammable >= 1 -> SetFlag Target Burning, Fx spark | cd 10, 8/8`.
15. **Flask** (`Wet 80`): `on Used -> SetFlag Target Wet, SetFlag Target Burning off, Fx splash | cd 10`.
16. **Zingberry** (`Edible 20, Healing 30, Decay 40`): `on Eaten -> ModProp Other Speed Add 20 dur 600 | 10%`.
17. **Storm hammer** (`Strength 40, Conductive 80`): `on Strikes{any} if Weather(Storm) -> SetFlag Other Charged, Push Other Away 60 | cd 40`.
**Spells**
18. **Ember dart** (`Magic 40`): `on Used -> Damage Target 6 Fire, SetFlag Target Burning | cd 20, 8/6`.
19. **Bloom** (`Magic 60`): `on Used -> SetLevel Ring{r4, B Growth>=1, max 16} +3, Fx petals | cd 100, 16/8`.
20. **Lift** (`Magic 30`): `on Used -> ModProp Target Levity Set 80 dur 200`. Works on the caster, a wolf, or a dropped item.
21. **Hush** (`Magic 50`): `on Used -> ModProp Other Aggressive Sub 60 dur 400, Goal Other Wander` applied through `Emit Hush r6` to creatures; a miscast rule `on Used -> Weather Storm 600, Record Miscast | 5%, cd 6000` sits on the same spell.
**Laws**
22. **Night Hunters** (cause: `Counter World wolves_killed_by_player >= 12`): mods `(wolf) Nocturnal Set 90, Stealth Add 30`; rules on wolves: `on Sees{PLAYER} if Light > 7 -> Goal Me Flee Other 200`; `on Sees{PLAYER} if Light <= 7, Near(wolf r8) >= 2 -> Goal Me Attack Other 300`.
23. **Wary Woods** (cause: `trees_felled_by_player >= 200`): on `B tag trunk`: `on Hit{by I Sharp>=30} -> Emit TreeAlarm r8, Push Other Away 30, Say "the wood shudders"`; on `B tag leaf`: `on Signal(TreeAlarm) -> SetBlock Here Form(Withered) | 30%, cd 20`; mod `(B tag trunk) Hard Add 20`.
24. **Moonfaith** (cause: `Spoken{moon_is_god}` heard by 3 villagers): mod `(B Glow>=40, Cold>=1) Sacred Set 80`; on villagers: `on DayPhase(Moonrise) -> Goal Me Worship Target 600, Feel Here Joy +10`; on `B Sacred>=50`: `on Broken{by PLAYER} -> Feel Ring{r8, VILLAGER} Anger +20, Count World grudge_player +5, Record Sacrilege`.
25. **Reclaiming** (neglect; cause: `Counter Region days_unvisited >= 3`): on `B tag built, Porous>=20`: `on RandomTick if Counter Region days_unvisited >= 3 -> SetBlock Here Form(Rotted) | 5%, cd 20, 8/4`; mod `(B tag vine) Spread Add 20`.

## 8. Interfaces assumed
- **ws-types**: everything in section 3, `limits`, `rng(seed, tick, a, b) -> u32`, ids `BlockId, SpeciesId, ItemId, SpellId, DefId, RuleId, LawId, TagId, SignalId, CounterId, CauseId`.
- **ws-voxel**: `cell(pos) -> (BlockId, CellState)`, `set_cell(pos, BlockId, CellState)`, `section.count(BlockId) -> u16` from the palette, `section.palette_ids()`. `CellState` is part of the palette key, so no second array.
- **ws-sim water/fire/growth**: implement the natives of section 2 from `eff` props only and charge the natives lane.
- **ws-sim creatures**: `Entity { def, props: Props, flags, hp, cool: [u32; 16], deltas, timed }`, `spatial.query(pos, r, &Sel, max, out)`, `set_goal(eid, GoalKind, target, dur)`. Creatures own `GoalKind` behaviour.
- **ws-mind**: consumes `Feel`, `Remember`, Sacred/Dread events; produces `Spoken{topic}` events.
- **ws-law**: owns `Law`, `Counters::{get, add}` (ids < 1024 engine-owned), `Cause`, `History::record(kind, cause, pos)`; calls `RuleIndex::apply_law(&Law)` / `remove_law(LawId)`. Reverting a law removes its expansion and PropMods, nothing else.
- **ws-create / ws-ai**: emit RON of `BlockDef | SpeciesDef | ItemDef | SpellDef | Law` and must pass `validate`.
- **ws-save**: stores rule bucket tokens, fatigue, cooldowns, counters. `RuleIndex`, `eff` and census are rebuilt on load.

## 9. Open conflicts
- `CellState` in the palette key multiplies palette entries for fluids and fires (up to 16 levels x 16 flag sets per block). ws-voxel must confirm palettes cope, or move state to a sparse side map.
- A created block with forms needs several `BlockId`s; 2048 runtime ids may mean about 700 creations. ws-create should reuse stock forms (ash, rot) by default.
- Random tick rate (16 per section per tick) sets all growth speeds; the farming design must tune props to it, not add its own ticker.
- Creature caps (48 per species, 600 total) and sim radius 128 blocks are my assumptions; the creature and LOD designs may want other numbers.
- `GoalKind` and `Mood` enums are owned elsewhere; the names used here must match.
- Decisions say 64 props; this uses 63 and reserves one. Adding a 64th later is a save-format-safe change, removing one is not.
- Per-section cooldowns for cell rules mean one bramble cooldown can cover its neighbours when no entity is involved.

## 10. Tests
1. Fire: 32^3 of a block with `Flammable 100, Fuel 100`, ignite one cell. Ignitions per section never exceed 240 per 1200 ticks and the tick stays under 8 ms.
2. Spread cap: a block with `Spread 100` on an all-Fertile plain for 200 000 ticks. No section exceeds 16 384 cells of it; a runtime-created copy stops at 4096 per section and 150 000 total.
3. Spawn loop: species A spawns B on Born, B spawns A on Born. Population never passes 48 each, both rules reach `runaway`, and one history line is written.
4. Determinism: two runs with the same seed and command log for 10 000 ticks give identical world hashes, with rule-heavy content loaded.
5. Fuzz validation: 100 000 random and mutated RON defs. No panic, every accepted def satisfies every limit, any signal cycle is rejected.
6. Law revert: hash `eff` and `RuleIndex`, apply Night Hunters, revert it, hash again. Hashes match and wolves' Nocturnal is back to the def value.
7. Selector reach: activate a law on `B Flammable>=30`, then register a new block with Flammable 50. Its `table` rows contain the law's rules without touching the law.
8. Gloop: hit one Gloop until nothing splits. Exactly 3 generations appear and Size never goes below 15.
9. Load: 648 ticking sections, 600 creatures, 256 laws with 2048 rules. Rule phase p99 under 2.0 ms on the test machine; evaluations per tick never exceed 8000.
10. Emit chain: a signal rule that emits a second signal five levels deep stops at depth 4 and takes one tick per level.
