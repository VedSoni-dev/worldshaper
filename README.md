# Worldshaper

A voxel engine and game in Rust, where the rules of the world change because of what you do. No game engine: the renderer, mesher, simulation, UI, save format and audio synthesis are all in this repo. About 100,000 lines across 14 crates, on wgpu, with macOS as the main platform and an experimental Windows build.

![The starting valley, rendered in game](docs/media/valley.webp)

## The interesting parts

**Meshing.** Sections are 32³. Face visibility is computed with bit operations on row masks, then faces are greedily merged on a 64-bit key covering material, ambient occlusion and all four corner lights, so merging never changes the shading. A busy section (7,210 quads) takes about 0.3 ms on one thread. [How it works](docs/build/meshing.md)

**12-byte quads.** Position, size, face, light, ambient occlusion and material pack into three `u32`s, pulled in the vertex shader. There are no vertex buffers for terrain. [Bit layout](docs/build/quad-format.md)

**Deterministic simulation.** The world ticks at 20 Hz on its own thread. Budgets are counted in operations, never in time, and voxel edits are applied in a fixed order, so the same inputs give the same world. The benchmark checks this by comparing a state hash across runs. [Simulation core](docs/build/sim-core.md)

**Rules as data.** Blocks, creatures, items, spells and world laws all run through one rule engine: trigger, conditions, effects. It compiles them into per-trigger lists and masks, so a block that ignores an event costs one mask test. Laws can be added while the world runs. [Rule engine](docs/build/rules-engine.md)

**Rendering never waits for the simulation.** Snapshots cross threads through a lock-free triple buffer that reuses its allocations. [`triple.rs`](crates/ws-app/src/triple.rs) is under 100 lines and has a tearing test.

**Crash-safe saves.** Region files are append-only, and a checkpoint commits with a single atomic rename. After a crash, records newer than the last commit are discarded. World files from other players are treated as hostile: sizes are capped before allocating and hashes checked before unpacking. [Save format](docs/build/save.md)

## Threads

```
main ──── input, UI, mesh scheduling, render
  ▲  │
  │  └─ commands ──▶ ws-sim ──── owns the world, 20 ticks/s
  └──── snapshots (triple buffer) ◀──┘
              │
ws-hot, ws-cold ── terrain generation, meshing, distant tiles (priority queue)
ws-io, save ────── disk
audio callback ─── synthesis
```

## Performance

1080p offscreen, paced at 60 fps, on a Mac mini (M6). This is one quick run from 24 December 2026, taken while other builds were running, so treat it as a rough guide.

| Scenario | Frame, median / p99 (ms) | GPU (ms) | Tick, median / p99 (ms) |
|---|---|---|---|
| Standing still | 1.38 / 3.71 | 5.28 | 0.30 / 2.07 |
| Flying, streaming terrain | 1.74 / 13.45 | 5.33 | 0.47 / 3.03 |
| Digging and building | 1.25 / 5.76 | 4.14 | 0.40 / 2.24 |
| Crowd | 1.49 / 12.34 | 4.87 | 0.37 / 2.44 |
| Flood and fire | 1.13 / 5.81 | 4.25 | 0.37 / 1.22 |

Frame is main-thread time for the whole frame. What still misses its target: p99 while streaming and in crowds, and about 166 allocations per frame inside the renderer, traced to wgpu's encoders and submits.

```bash
cargo run --release -p ws-app -- bench --scenario all --out base.json
cargo run --release -p ws-app -- bench-compare base.json new.json    # exits 1 on a regression
```

A regression has to be more than 5% worse and more than three times the measured noise.

## Build

```bash
cargo run --release -p ws-app     # play
cargo test --release
scripts/bundle.sh                 # dist/Worldshaper.app
scripts/windows-build.sh
```

There are 477 tests. One in `ws-save` fails at the moment: `saved_layout_is_frozen`, which guards the save format, caught a layout change that still needs a schema bump.

The game can also play itself: `worldshaper headless` runs 24 scripted personas without graphics, and `worldshaper bot` drives the real game from a script and saves screenshots. The picture above came from a bot script. [Automation](docs/build/app.md)

## Crates

| Crate | Job |
|---|---|
| `ws-types`, `ws-content` | Shared types, validation, game data in RON |
| `ws-voxel`, `ws-gen` | Sections, light, meshing; terrain, caves, structures |
| `ws-sim` | World, tick, rules, fluids, fire, creatures |
| `ws-law`, `ws-mind` | How laws form from play; villager beliefs and dialogue |
| `ws-create`, `ws-ai` | Turning descriptions into tested game content; optional AI providers |
| `ws-render`, `ws-ui`, `ws-audio` | wgpu renderer, UI, synthesised sound |
| `ws-save`, `ws-app` | Persistence; threads, window, benchmarks, bots |

Design notes for each system are in [`docs/build/`](docs/build). The game runs fully without any AI provider.
