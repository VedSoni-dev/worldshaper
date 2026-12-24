# Magic (ws-create::magic)

Files: `magic.rs` (state, the cast, bends, rites, unbinding), `magic_glyphs.rs` (tables and compilation), `magic_miscast.rs` (severity, lasting rows, rifts), `magic_npc.rs` (magicians), `magic_tests.rs`.
Data: `content/spells/base.ron` (30 spells), `content/miscasts/base.ron` (13 rows with their numbers, lines and what magicians say).

## What the sim has to do
1. `Command::Cast`: `let plan = magic.cast(w, caster, &spell, at, target)`. `at` = aimed block (anything for Self), `target` = aimed entity or NONE.
   Run every rule in `plan.rules` (trigger `Used`) once per entry of `plan.hits`, with `Who::Me` = caster and `Who::Target` / `Where::Target` = that hit (`who` NONE = the block at `at`). Then apply `plan.ops` in order.
   `plan.ops` already holds the `Cast` / `Miscast` events, particles, weather, health paid for missing sway and any `ProposeLaw`. Do not emit the events again. `plan.line` is the sentence for the HUD.
2. Each tick: `magic.step(w, events, ops)`, then `for c in magic.take_npc_casts()` run `c.plan.rules` the same way with `c.caster`. Their ops are already in `ops`.
   **Until the sim does this, magicians' instant spells show and are logged but change no properties.** Lasting spells and miscasts work regardless (they are laws).
3. HUD: `magic.sway(id)`, `magic.strain(pos)`, `magic.rite_marks(pos)`, `magic.scars()`, `magic.caster(id)` (rank, book, known glyphs).
4. Optional: `set_name(id, name)` (ws-mind knows villager names; otherwise the authored villager key or species name is used), `set_focus(w, id, 0..=15)`, `learn(w, id, &spell)` for `Command::LearnSpell`, `study(w, id, thing)`, `add_magician(..)`.
5. Save: `magic.save()` gives the postcard blob, `MagicState::load(bytes)` reads and clamps it (None if damaged). The log is not saved.

## How it works
- A spell is `SpellDef { form, verb, subject, power }` plus modifier tags (`long wide deep quiet slow`). `compile` derives cost, reach, colour and rules; the data file lists the derived numbers and a test fails if they drift.
- Instant forms (Touch, Self, Bolt, Burst) give rules. Lasting forms (Wall, Aura, Rain, Kind) and the verb Bind give a **bend**: a scoped `Law` with an expiry, sent as `Op::ProposeLaw`. Living things inside get a 60-tick `ModProp` every 40 ticks; blocks change on random ticks.
- Blocks have no per-cell properties, so on a block a subject means a flag, a level or a form (Heat up melts or ignites, Wet up wets or soaks, Growth up adds growth stages, Hard down at power 75 breaks). Guards stop Rotted/Melted/Burnt from deleting blocks that have no such form.
- Cost `ceil((form + verb x power/25) x mods)`. Missing sway up to 10 is paid in health.
- Risk `clamp(4 x glyphs + strain/2 + 2 x deficit + 10 unpractised + 15 taboo + mods - 6 x rank - focus - 10 on `stable` ground, 1, 90) x wildness`. Rolls use `Rng::new(seed, tick, caster, 0x4D01)`.
- Power `power x magic% x (100 + credence + belief)% x (100 - null)%`. Credence = villagers who watched the caster succeed (max 25). Belief = active Belief-caused laws here whose key or mods name the subject (max 50). `null` tag on the block or species = nothing happens.
- Strain is per 128 m region: `+ceil(cost/2)` per cast, +5 on a miscast, -1 per 100 ticks.
- Miscast: severity picks a row. Rows 82+ become a law named "{Actor}'s {Word} {Spell}" with a Cause (actor, place, risk, severity, strain, witnesses) and a scar. Reverting the law in History removes bend and scar; locking makes it permanent and immune to Unbind.
- Rite: three clean casts of one lasting spell within 16 m and one day, by anyone, make it permanent at half power.
- Unbind: `power + 10 x rank` against `bend power + 10 x owner rank + 20 if permanent`. Win: the law is reverted. Lose: a fading bend loses time by the ratio.
- Magic 0: casts refused, fading bends are lifted and return with their remaining time when magic comes back.
- Magicians: villagers with `Magic >= 30` on them (30 hedge, 50 adept, 75 loremaster), creatures with `Magic >= 50` (one innate Burst spell, cast when hurt). They think every 200 ticks: heal, repel, village needs (tags `need:dark cold fire crops dry`), show off to an audience (+10 risk), experiment with a made-up sentence (+15 risk). They learn spells by watching clean casts, and the player learns glyphs the same way.

## Tuning
- `magic::tune` in `magic.rs`: strain decay, sway regen, caps (6 fading bends per region, 48 per world, 24 permanent), rank thresholds, magician thresholds and timings.
- `form_info` / `verb_info` in `magic_glyphs.rs`: cost, rank, reach, duration per glyph. `kin`, `color`, `fx`, `concepts` per subject.
- `content/miscasts/base.ron`: severity bands, each row's two numbers, every line of text.

## Differences from docs/design/magic.md
- Forms and verbs are the ones in ws-types (no Mark, Spread, Tie, Shape; Wall, Aura, Give, Steal, Fix, Turn instead). Null, Arcane, Charge map to the `null` tag, Magic and Charged.
- Glyph knowledge does not block a cast; rank and power do. Glyphs are tracked for the UI and for experiments.
- No windup state: `cast` resolves at once. Cooldown is 10 ticks.
- Stray moves the law to a spot up to about 60 m away instead of spawning a wisp. Rifts have no block; they are a position that proposes weak bends (20 times, every 45 s).
- Severity above the cap folds back into the fading rows 82..=90. With a hard cap every bad roll in calm air became a world-wide Habit.
- Bend caps are lower than the design's (ACTIVE_LAWS is 256 for everything).

## Known gaps
- Magicians outside the 96 m scan around the player do nothing (no distant daily roll).
- Grudge curses and commissions need ws-mind; nothing here reads grudges.
- Scars are data (`scars()`) plus a mote every 100 ticks. No decal.
- Law-scoped rules need ws-sim to honour `LawScope::Sphere` for `LawRule`s. A world-wide Habit uses `PropMod`, which the registry applies everywhere.
- Fix on a block only sets the Hexed flag.

## Measured (Apple M6, release)
`step` with 48 bends and 40 magicians: mean 0.6 us per tick, worst 15 us, mock world included. 15 tests. `cargo test --release -p ws-create magic::tests::session_log -- --nocapture` prints a village day.
