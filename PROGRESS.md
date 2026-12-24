# Progress (read this first to resume)
Test hardware: Mac mini, Apple M6, 12 cores, 16 GB, macOS 27.0. NOT the M1/8GB target.
Rules: `docs/BRIEF.md`, `docs/DECISIONS.md`. Use `scripts/cargo-lock.sh` and `scripts/game-lock.sh`.
- [ ] Wave 1 design (docs/design/*.md -> docs/SPEC.md)
- [x] Wave 1 design done: docs/design/*.md, merged in docs/SPEC.md. Shared types in crates/ws-types; stub contracts in every crate.
- [ ] Swarm A = waves 2+3 merged + base content: 24 agents, ownership in the task list below. Rules in docs/AGENTS.md
  - Done: voxel, light, mesher, terrain, valley, magic, saves, AI providers, audio, menus v1, in-game UI v1, entities/particles/icons, sim core, base content + laws.
  - Running: renderer core, rule engine, creatures, minds, divergence, Director, fusion/describe, app, hero scene, Windows port, UI v2 (docs/ART_UI.md), biomes/trees, deep creatures, structures, machines.
  - Gaps to close: docs/INTEGRATION.md
