# Magic (ws-create::magic)

Files: `magic.rs` (state, the cast, bends, rites, unbinding), `magic_glyphs.rs` (tables and compilation), `magic_miscast.rs` (severity, variants, lasting rows, rifts), `magic_npc.rs` (magicians near and far), `magic_learn.rs` (how the player comes by spells, hints, lessons), `magic_deals.rs` (grudges, commissions), `magic_tests.rs`.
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

## Round two: learning, deals, far magicians (what other owners need)
**ws-sim**
- After `magic.step`: `for s in magic.take_learned() { learn_spell(w, s) }`. These are spells the player just came by (watching, a bookshelf page, a lucky sentence). Until then they are castable by key (the cast falls back to the registry) but not in `player.spells`.
- `magic.cast` now refuses a survival player who lacks a glyph of the sentence and was never given the spell ("you do not know the glyph Glow yet"). `magic.learn` (already called from `learn_spell`) is what gives a spell. Creative is exempt.
- Lessons and hiring need the pack count: `magic.buy_lesson(w, magician, key, has, ops)` and `magic.hire(w, magician, key, target, has, ops)`, where `has` = how many of the price item the player holds. They push `TakeItem`. A paid commission to the player pushes `GiveItem`.
- Villagers paying a magician is book-keeping only (no items move between NPCs).
- Saves from before this round do not load (new fields); `load` returns None and the sim starts magic fresh.

**ws-ui**
- `magic.known(PLAYER)`: the player's book, in the order learned.
- `magic.hints(w)`: one `SpellHint` per spell in the world, the player's own first, then the ones they are closest to. `name` is empty until they have seen it, met someone who knows it, or know all three glyphs. `glyphs` = which of form, verb, subject they can say. `how` is one sentence: where it came from or what to do next. `magic.hint(w, key)` for one.
- `magic.lessons(w, magician)`: what a magician will teach and the price (essence: 1 + the spell's rank; `ok: false` with `why` when they refuse).
- `magic.deals()`: open requests and how recent ones ended. `Deal.words` is what the villager said.

**ws-mind**
- `magic.set_grudge(a, b, 0..=100)` if mind wants its grudges to drive curses. Without it magic only knows what it sees: who hurt whom (+25), who stole (+40), gifts (-20), a lasting miscast in front of someone (+15), a botched job (+30).
- A settled deal emits `Traded { with: magician }` from the client; a botched one sets the client's mood to Anger.

How it behaves:
- **Learning.** A new player has the two `start` spells. Watching a clean cast gives its glyphs and a sighting; two sightings give the spell. Knowing all three glyphs lets the player say the sentence, and if the registry has a name for it they have found that spell. A flip or wrong noun (their own or someone else's) teaches the glyph it turned into. Bookshelves within two blocks are read once: half hold a page, no more than two ranks above the reader. Rank still gates casting; a known spell above the player's rank says so in `how`.
- **Commissions.** Every 400 ticks one villager near the player with a need (hurt, a grudge of 60+, snow, now and then crops or dark) asks the nearest magician who has a spell with that tag, or the player if within 10 m and able. Price 1 + cost/4 of the first of egg, bread, hullgrain, honeycomb, wool_tuft, salt_pinch that exists. A magician does the job on their next turn ("As agreed."). The player answers by casting a spell with the tag on the target. Clean = paid and remembered (+1 standing, a regular tips); a miscast that lands elsewhere = botched (-2 standing, +30 grudge, they will not ask or teach again). Unanswered requests lapse after 3 minutes.
- **Grudge curses.** A magician with a `curse` spell and a grudge of 60+ against someone within 24 m casts it on them, which settles 40 of the grudge.
- **Far magicians.** Magicians are remembered after the player leaves. Out of sight for 300 ticks, each gets a turn every 1200 ticks and uses one in three: a book spell at home, same risk formula, no targets and no rules. It leaves strain at home, a law if the spell is a lasting one, and on a lasting miscast the usual law with cause and scar ("Nobody you know saw it"). Measured over 3 days for two magicians: 41 casts, 1 miscast, 1 law, home strain peaked at 8.
- **Miscast variants.** Rows with `lo: 0` are variants of the base row of the same kind and are picked as often as it is (`miscast::variant`). Tear takes its width from `r` (metres), or from the Stick row when `r` is 0.
- `compile` keeps a non-zero `color` from the data.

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
- A survival player needs the glyphs of a sentence, or to have been given the spell; magicians are not checked. There is no Study action in the commands, so glyphs come from watching, pages, lessons and spells that turn (`study` exists for whoever adds one).
- No windup state: `cast` resolves at once. Cooldown is 10 ticks.
- Stray moves the law to a spot up to about 60 m away instead of spawning a wisp. Rifts have no block; they are a position that proposes weak bends (20 times, every 45 s).
- Severity above the cap folds back into the fading rows 82..=90. With a hard cap every bad roll in calm air became a world-wide Habit.
- Bend caps are lower than the design's (ACTIVE_LAWS is 256 for everything).

## Known gaps
- Far magicians only cast from their book: no experiments, healing or deals out of sight.
- Only one villager asks per 400 ticks, and only near the player. NPCs do not teach each other for pay (they still learn by watching).
- Bookshelf pages are by position and seed, not placed by ws-gen; any bookshelf can hold one, including ones the player builds.
- Scars are data (`scars()`) plus a mote every 100 ticks. No decal.
- Law-scoped rules need ws-sim to honour `LawScope::Sphere` for `LawRule`s. A world-wide Habit uses `PropMod`, which the registry applies everywhere.
- Fix on a block only sets the Hexed flag.

## Measured (Apple M6, release)
`step` with 48 bends and 40 magicians: mean 0.9 us per tick, worst 85 us (the tick a bookshelf or request scan lands on), mock world included. 22 tests. `cargo test --release -p ws-create magic::tests::session_log -- --nocapture` prints a village day.

## Worded spells (`magic_words.rs`)
A spell made by describing, fusing or an AI has rules of its own and the tag `worded` (or rules and no subject). `glyphs::compile` leaves its rules alone and only sets cost (6 to 20 sway), reach and colour. `MagicState::cast` runs `plan.rules` on everyone it lands on and `plan.once` once. Rank asked for: 0 up to power 60, then 1, 2, 3. It can fizzle, half work or turn on the caster; it never bends a law, starts a rite or teaches a glyph. A spell without its own rules is still Form + Verb + Subject.
