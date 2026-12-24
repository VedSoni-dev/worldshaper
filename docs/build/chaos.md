# Chaos: the torture test for the whole sim

`ws-sim/tests/chaos.rs`. Two worlds get the same random orders, sensible and hostile (NaN steps, impossible slots, smuggled items, far teleports, changed settings and modes). Twin A never stops. Twin B is saved, dropped and loaded every few thousand ticks, with a section store that acts like the app's. Every saved part must hash the same right after the tick, 1, 2, 5, 20, 60, 200 and 600 ticks after each load, and at every save.

- In the suite: `chaos_short`, 3 seeds of 6,000 ticks, saved every 1,000.
- Long: `TICKS=200000 EVERY=5000 SEEDS=1,2,3 scripts/cargo-lock.sh test --release -p ws-sim --test chaos chaos_long -- --ignored --nocapture`.
- A failure names the seed, the tick, the last load, the part, and the first field that differs.
- One allowance: a save waits (at most 2,000 ticks) until queued light is done. Light is derived and not saved, so a world saved in the middle of a relight is lit at once on loading, a few seconds before the twin that ran on.

Rules it has taught, for whoever adds state:
1. Anything read next tick is saved, or rebuilt before it is read (the grid of bodies, the forming laws the guide quotes, the benches in reach).
2. Never walk slots in arrival order; sort by place or id (rule scans).
3. What the workers have ready must not show in the world (`stream::land`).
4. A clean-up on load must accept everything live play can produce. If it clamps, clamp in live play too (breath, the world's edge, falling out of the bottom or the top).
5. A limit on load that live play does not have loses the player's things (crates, pack animals, settlements).
