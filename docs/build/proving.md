# The Proving Ground (docs/PEAK.md 5): mods on demand
Nothing that is described, fused, imported, written by an AI or invented by the Director enters a world unproven.
Words -> promises -> draft -> validate and worth -> trial in a pocket world -> look -> repair -> trial again -> best draft -> `Command`.

| File | Holds |
|---|---|
| `ws-create/promise.rs` | words -> checkable statements (`read`), statements of a draft without words (`of_creation`), `implied` / `safety` / `looks`, `holds` (what needs no world), `pieces` (a long ask cut into things and laws) |
| `ws-create/look_check.rs` | silhouette, contrast with grass, snow and night, twins, size |
| `ws-create/repair.rs`, `promise_build.rs`, `promise_tweak.rs` | one fix per failed check; plans of buildings and named parts; "bigger", "make it follow me" |
| `ws-sim/proving.rs` | `Ground`: `gate_words`, `gate_drafts`, `gate_tweak`, `prove_law`; `Proof`, `Outcome` |
| `ws-sim/proving_arena.rs`, `proving_checks.rs` | the pocket world and its scripted visitor; one tour per kind of thing; the wild run beside a hut, a field and 12 animals; the judges |
| `ws-sim/proving_worker.rs` | `Prover`, the thread |
| `ws-sim/proving_state.rs` | what lives in the `World`: page, versions, what waits (`hook::*`), saved as blob `proving` |

## Flow
1. The tick makes a draft (0.1 ms), prices it, pushes a forming job and `RenderEvent::Ai(Enrich)`. It does no checking.
2. `simthread::forward` hands the request to its `Prover`; the app also asks the connected AI (`Ai::request_pack`).
3. `Prover::poll` gives `Command::Ai(AiReply::Pack)` with the proven result; the tick loop sends it like any command. **A replay of the command log needs no prover**: the proven result is what is logged. Set `world.proving.live = true` in the replay, as in the original run.
4. AI answers go through `Prover::ai_reply`. Each draft is proven with its own law; the first draft that breaks promises is sent back once (`Prover::retry` -> `MainMsg::AiRetry` -> `Ai::repair_pack`). A draft wins only when it scores at least as high as the one in play. One that arrives after the thing has formed becomes its next version, the first one tap away.
- `live == false` (tests, headless): the quick check runs inside the tick (properties, parts, colours, looks), no trial. The same check is the fallback when a trial does not answer before the job's deadline.
- Ids with bit `MINE` are tweaks, imports and Director species. A Director's species is in the world at once and replaced if its trial finds fault.
- An empty `Pack` means "kept out": everything offered comes back. `gate_words` avoids that: a thing that still harms the valley loses first what does the harm, then all its rules.

## The trial
- Pocket world: flat, 3 x 3 columns, this world's definitions and World-scope laws, `World::pocket` (no landmarks, hints or bosses). A stage with water, ice, wood, grass, crops.
- `eager` copy (full chance, short timers) for "can it do this at all"; `brisk` copy (four times as fast, real budgets) for the wild run.
- `Lab::rest` refills budgets between parts (each stands for a visit of its own), `revive` stands a dead subject up again, `wound` makes healing visible, `master` gives the visitor rank and sway: the spell is on trial, not the caster.
- A sound or sparkle counts only for a thing that has a rule for it.

## Measured (M-series Mac, other builds running)
`scripts/cargo-lock.sh run --release -p ws-sim --example proving_eval [-- file=..] [only=..] [v] ["words"]`, prompts in `examples/`.
| Set | Kept before mending | After | Every promise kept |
|---|---|---|---|
| 500 prompts, first run of the round | 75.7 % | 81.8 % | 361 |
| 500 prompts, now | 90.5 % | 98.4 % of 930 | 485 |
| 300 held-out prompts, first look | 85.7 % | 95.3 % | 272 |
| 300 held-out prompts, now (causes found there were fixed) | 88.9 % | 97.6 % of 619 | 285 |
| 40 weak-spot prompts (pulling, hours, seasons, two-part spells) | 78.6 % | 91.1 % of 56 | 35 |
| 100 odd inputs | 88.6 % | 97.1 % of 175 | 98 |
Two thirds of the first two sets are templated from everyday words; hand-written ones are 180 and 60. 51 and 33 promises could not be put to the test ("is small" of a house) and are not counted. Words nobody understood are not promises; the page lists them.
Time per built-in draft, one gate at a time, machine at load 27: median 15 to 18 ms, p90 35 to 41, p99 68 to 79, worst 98. `--example proving_time` shows where it goes. Nothing on trial costs one comparison a tick.

Fusions (`--example proving_fusions` finds things that set off each of the 183 reactions and gates the result): every reaction has fired in at least one search, though a single search misses up to a dozen of the chained ones. Of 183 results 102 to 110 come through with everything kept and none is refused; 87 to 91 % of what the results promise is kept. What is missed is mostly inherited habits that wait for a rare moment. Reactions are frozen for v1.

## What the trials found in the real game
- Every described or fused spell was compiled into the glyphs Touch Raise Heat: all of them set fire to things. Now `magic_words.rs`: worded spells run their own rules (docs/build/magic.md).
- Rules could not freeze or drink water (`Hard: 100`, `eval.rs`).
- Weather called by a creature, item or spell needed a place's whole minute of budget; it now costs 24 (blocks still 50).
- Pushes and launches were too weak to see; "Used" and "Eaten" rules fired by chance.

## Tuning
New behaviour: `shows` in proving_checks.rs says what it looks like in the log, `kin` in promise.rs what else it may come out as. New facet: `Facet`, `implied`, `judge_facet`, `fix_facet`. Look thresholds: top of look_check.rs. Harm limits: `judge_risk`. Waiting times, versions kept: top of proving_state.rs.

## Known gaps
- Pulling from a block one stands on, pulling animals, strength from a hat at noon, and "makes villagers love you" are the most common misses.
- A page of a spell's rank is not shown: a strong spell may be proven and still ask for a rank the player has not reached.
- Nothing can move the sun or wait for a season: "turns night into day" clears the sky, seasons are heard as their weather, and the page says so.
- `gate_drafts` trusts the caller's `paid`; the sim caps the result again (`gifts::enrich_cap`).
