# ws-law: divergence (everything except `director*.rs`)

Deeds -> ledger -> pressure -> whisper / omen -> law, plus the History book, revert/lock/restore, dials, Signature and distance.
Files: `lib.rs` (API, step, ingest), `deeds.rs` (Event -> deed), `ledger.rs`, `press.rs` (stages, governor, Turning, enact, status), `inst.rs` (`bind`, names, scaling), `whisper.rs`, `book.rs` (every sentence), `sig.rs`, `state.rs` (saved types and every constant).

## What ws-sim has to do (the whole contract)
| When | Call |
|---|---|
| every tick, after events exist | `law.step(&world, &events, &mut ops)` |
| `Op::ProposeLaw(l)` | `if let Some(id) = law.enact(*l, tick) { emit LawBorn { law: id, key } }`. `None` = refused **or queued for a slot**; a queued law comes back later as a new `Op::ProposeLaw` from `step` and then always succeeds. |
| `Op::SetLaw { law, status, why }` | `law.set_status(law, status, &why, tick)`, emit `LawChanged` when true |
| `Command::LawStatus { law, status }` | `law.set_status(law, status, "you", tick)` |
| `Op::Record(e)` | `law.record(*e)` |
| `law.version()` changed since last tick | rebuild: `reg.rebuild(&law.prop_mods())` (refs to the returned Vec), compile rules from `law.engine_laws(&reg)`, refresh `dial(d)` |
| save / load | `law.save()` / `LawState::load(&bytes, &settings)` (validates and clamps; plain serde also works, state is cleaned on first use) |

- `engine_laws()` returns copies **already scaled** by strength and wildness (`v * strength * mag / 6000`, authored numbers = strength 60), with `strength` set to 100 so a second scaling by `strength / 100` is harmless. It also contains omen rules of forming laws as pseudo-laws (ids from `OMEN_ID_BASE = 0x4000_0000`, tag `omen`). `laws` / `active()` are the real laws as authored, for the UI. `prop_mods()` = scaled PropMods of World-scope laws in LawId order.
- ws-law already emits the player feedback: `Op::Toast` (law banner: name + "Because you ..."; whispers; omens), `Op::Fx` (sound `law`, `bell`, `shiver`), `Op::Ripple` at the cause centroid, `Op::Speech` (villager murmur), `Op::Emit(Event::Omen)` and `Op::Emit(Event::LawChanged)` for changes it makes itself (superseded, faded, expired). The sim should only emit `LawBorn` after `enact` and `LawChanged` after `set_status`.
- `set_status`: `Reverted` = undo (Active or Locked; Locked only by "you"), `Locked` = lock (max 12), `Active` = unlock (from Locked) or restore (from Reverted/Faded), `Expired` = let it fade. `seal(id, tick)` is extra (no status for it). `revert_preview(id, &reg)`, `dependents(id)`, `explain(&law, &reg)` (rule sentences) and `cause_detail(id)` feed the book.
- Events read: BlockBroken/Placed/Changed, TreeFelled, Ignited, Hurt, Killed, Tamed, Fed, PlayerDied, Slept, Ate, Crafted, Harvested, Planted, Moved, IdleFor, Landmark, BiomeEntered, Said, ClaimMade, ConvictionSpread, Gave, Traded, Stole, Created, Cast, Miscast, BaseFound. `actor` must be `EntityId::PLAYER` for the player; villager actors count at 25 %; `NONE` is ignored. `IdleFor { ticks }` = current idle streak (any cadence). `Moved { meters }` = metres since the last event. `BlockBroken` + `TreeFelled` and `BlockBroken` + `Harvested` (same pos, same tick) are not counted twice.
- `ConvictionSpread { topic, holders, of }` drives belief laws. Topic format: `subject:is_god` (or `is_god.subject`, or just `is_god`).

## How it works
- **Clock.** `dc += change_speed_pct` per tick; a "dc-minute" is 120 000. Speed 0 or `rules.laws_enabled = false` = Frozen: nothing is counted or written. The law step runs every 200 dc-ticks.
- **Ledger.** Cells `(you | villagers, Verb, Thing)` with lifetime total and a decayed recent count (half-life 5 dc-min), plus per-region cells. Points per deed = base (table in `deeds.rs`) x units, first 3 units of a kind double, kills x scarcity (100..300 %), x1.5 if a villager is within 16 m, villagers x0.25, Creative dig/place x0.25.
- **Neglect.** folk, crops, tamed, home, far feed after their grace at 150/150/120/150/60 pts per dc-min; night = 150 per night with < 2 min outdoors; creation(thing) and wild(species) are per thing (cap 64).
- **Pressure.** One record per (template, bound thing), cap 96. At most 300 pts per real minute per record, at most 200 % of theta (Minor 1000, Major 2500, Epochal 6000; x100/speed; x2 per revert, cap x4). Unfed records lose half every 20 dc-min.
- **Before the first law the world is impressionable**: deed points x4 and the minute cap is 500, so casual play (about 20 logs, 5 kills, 120 blocks dug) reaches an omen within a few minutes. Neglect and belief are not boosted.
- **Stages.** Stirring >= 30 % (a glint and a sound), Looming >= 65 % (omen rules installed, pencil entry, toast, a villager says the template's `murmur` when one is within 16 m), Ready >= 100 % with gates met and 60 s of Looming. Dropping below 50 % writes "It passed: ...".
- **The Turning (Classic).** The first law waits for the first sunset on the divergence clock (`ticks_per_day / 2 * 100` dc: tick 12 000 at Normal, 6 000 at Fast, 24 000 at Slow). At 80 % of that the leader is shown as an omen. At the bell: best record with score >= 100 % -> strength 60..80; 40..100 % -> faint (45); otherwise the best idle/neglect record, otherwise anything with points. It always lands. Non-Classic worlds use slot 1 (opens at 10 dc-min, forced by 13).
- **Governor.** Slots open at `SLOT_MIN` (10, 22, 35 ... then +20), one enactment per slot, 2 dc-min apart, at most 2 banked. Early open at 80 % of the slot time for a record >= 150 %. While a slot stands unused `g` falls 100 -> 25 over `clamp(0.3 * slot minute, 3, 12)` dc-min (every threshold shrinks), halfway through the leader is forced to Looming, at the end it is enacted regardless. Every 1200 ticks distance is compared with the target curve: below 80 % -> `g *= 0.85` and one bonus slot per 30 dc-min; above 125 % -> new slots are skipped. Major unlocks at slot 3, Epochal at slot 8; Tame worlds stop at Major.
- **Outside proposals** (`enact` from mind, magic, Director) share the same counter: with a free slot they are enacted at once, otherwise queued (cap 8) and compete as 110 %. Never refused for pacing: `CauseKind::Setting`/`Origin` laws and Magic laws whose `cause.actor_id` is the player. Laws with `expires` are temporary: no slot, they end as "wore off". Tags on outside laws: `major`/`epochal`, a group name (`fauna` ...), `aspect:<name>`; `cause.thing` is the bound thing for claims.
- **Conflicts and caps.** One law per (bound thing, aspect) and per key. Locked wins (record held at 99 %, hint in `pressures()`); else higher tier wins; equal tier needs 125 %. The loser becomes Reverted ("gave way", restorable). Caps: 16/24/32/40 active unlocked by wildness, 6 per group, 3 per bound thing, 256 rules, 12 locks, 256 law records. At a cap the weakest unlocked Minor fades, or the newcomer waits.
- **Strength.** Starts 60. Further feeding: +1 per theta/20 points (max 100). Unfed: -1 per 15 dc-min (floor 30); locked laws never ebb. The engine is told (version bump) only every 5 points. At 100 with a `next` template whose tier is open: replaced in place (no slot, at most one per 10 dc-min).
- **Chains.** `LawActive(template)` feeds `pts_pct` points per dc-min into the child (same bound thing); depth <= wildness level. Undoing the parent fades unlocked children 60 s later.
- **Revert** zeroes the pressure, blocks the record 30 dc-min and doubles theta. **Restore** needs free ground and a free cap, returns at strength 60 with the original cause.
- **Cause.** Up to four `(who, verb, thing)` lines per law with exact counts since the record began (counts are never capped, only points) and shares summing to 100. `cause.line` example: "You felled 78 paleleaf logs (88 %) and set fire to 9 blocks (12 %). A villager saw." `cause.at` = points-weighted centroid, `cause.from` = omen entry and parent law entry.
- **Signature / distance.** Six L1 components (laws 35, props 20, ecology 15, beliefs 10, dials 10, terrain 10) through `x / (x + K)`, rounded up, so it is an exact integer metric. Built-in families store only what laws changed (risen part under the family key, fallen part under `key ^ NEG_SALT`). Terrain is counted from block events seen by ws-law.

## For content authors (`content/laws/*.ron`)
- `bind` in any `Sel.id`, `BlockRef::Id`, `SpawnRef::Species`, `Transform.into`, `Drop.item` is the fed thing. A template that mentions `bind` or `{s}` anywhere gets one record per fed thing; otherwise one record for the world. Also `bind.leaf`, `bind.sapling`, `bind.fruit` when the bound block is a tree trunk (the content check does not know these yet, so only use them in `Sel.id`).
- Texts: `{s}` / `{ss}` name and plural, `{S}` / `{Ss}` capitalised, `{u}` / `{uu}` the counted unit. In `law.name` every inserted word is capitalised. A bound trunk is named by its tree: "the paleleaf trees", unit "paleleaf logs".
- `feeds`: `Deed(verb)` with `sel` filtering the thing; `Neglect("folk" | "crops" | "tamed" | "home" | "night" | "far" | "creation" | "wild")`; `Belief("is_god")` (points per step = adoption %); `LawActive("template")`. `pts_pct` scales a feed.
- `gates`: recent units (not points) of a deed; `sel: (id: "bind")` means "of the bound thing". Scaled with speed and ease.
- Numbers are what the law does at strength 60. Rules that reference things missing from the world are dropped at enactment; a law with nothing left does not enact.
- Verbs with no event behind them yet: Swim, Light, Worship. There is no "awake all night" verb (design `long_nights`).
- Working examples: `crates/ws-law/tests/templates.ron`.

## For the Director (`director.rs`, same crate)
`law.tally(&TallyKey)`, `tally_total`, `top_deeds(verb, region, n)`, `magnitude()` (monotonic credited points: diff two looks), `answered(verb, what)` (a forming law already answers that deed), `pacing()` (slots, ease, first law tick, distance vs target), `forming()`, `adoption(topic)`, `history`, `laws`, `cause_detail(id)`. Propose with `Op::ProposeLaw`; watch `laws` for your key if `enact` queued it. The first whisper is guaranteed by ws-law at tick <= 900 (Normal) and written to `history` before `director.step` runs.

## Tuning (all in `state.rs`)
`THETA`, `SLOT_MIN`, `FIRST_BOOST` (400), `FIRST_MINUTE_CAP` (500), `MINUTE_CAP` (300), `START_STRENGTH`/`FAINT_STRENGTH`, stage thresholds in `press.rs::stages`, neglect `GRACE_MIN`/`RATE` in `press.rs`, base points in `deeds.rs::base_pts`, whisper table in `whisper.rs`, target curve in `sig.rs::target_centi`.
