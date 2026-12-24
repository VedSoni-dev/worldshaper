# Rules for every build agent
Repo: /Users/vedantsoni/.t3/scratch/2026-12-24-build-worldshaper-working-title-a-a5453e8f (work here, shared tree, many agents at once).
1. Read docs/SPEC.md, crates/ws-types/src (all), your design doc(s), and the stub APIs you touch.
2. Edit ONLY the files you own. Never edit ws-types, SPEC, another crate or another agent's file. You may add new files inside your own area. In a shared crate, `lib.rs` belongs to the lead; others add `mod` lines only.
3. Never leave your crate broken for long: write new code so it compiles, others depend on it. If another crate is broken, wait a minute and retry, or check just yours with `-p`.
4. Cargo only through `scripts/cargo-lock.sh` (max 2 at once, one target dir), always `--release`, always `-p <crate>`; prefer `check`/`clippy` over `build`. It queues; be patient, batch your edits. Never run bare cargo, `cargo clean`, `cargo update`.
5. The game binary only through `scripts/game-lock.sh`. No other GUI. Leave other apps and processes alone.
6. No git commits, branches, stash, checkout or reset. The orchestrator commits.
7. No subagents. No new dependencies unless in the root Cargo.toml already.
8. Finish the whole job: no `todo!()`, no placeholder, no "later". Hot paths: no per-frame/tick allocation. Sim code: deterministic, no HashMap iteration order, no clock, no panics on bad data.
9. Write notes for others in docs/build/<your-topic>.md (short: how it works, how to tune, known gaps). Code comments only where they help.
10. Final report under 150 words: what works (with measured numbers), what is weak, contract requests.
