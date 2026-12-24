# Progress (read this first to resume)
**Read docs/ROADMAP.md: feature freeze until v1 ships.**
Test hardware: Mac mini, Apple M6, 12 cores, 16 GB, macOS 27.0. NOT the M1/8GB target.
Rules: `docs/BRIEF.md`, `docs/DECISIONS.md`. Use `scripts/cargo-lock.sh` and `scripts/game-lock.sh`.
- [ ] Wave 1 design (docs/design/*.md -> docs/SPEC.md)
- [x] Wave 1 design done: docs/design/*.md, merged in docs/SPEC.md. Shared types in crates/ws-types; stub contracts in every crate.
- [ ] Swarm A = waves 2+3 merged + base content: 24 agents, ownership in the task list below. Rules in docs/AGENTS.md
  - Done: voxel, light, mesher, terrain, valley, magic, saves, AI providers, audio, menus v1, in-game UI v1, entities/particles/icons, sim core, base content + laws.
  - Running: renderer core, rule engine, creatures, minds, divergence, Director, fusion/describe, app, hero scene, Windows port, UI v2 (docs/ART_UI.md), biomes/trees, deep creatures, structures, machines.
  - Gaps to close: docs/INTEGRATION.md
  - 2026-12-23 22:45 FIRST PLAYABLE: `scripts/bundle.sh` -> dist/Worldshaper.app, installed to /Applications. Bot run OK (0.75 ms median frame offscreen, M6).
  - Second rounds running for: sim core (gifts hooks), rules, creatures, minds, Director, renderer, valley art, UI v2 theme, audio, structures+loot, machines, laws. New: D1 gifts (docs/GIFTS.md), B1 hero, B2 Windows.
  - Then: integrate, clippy, test, bench baseline, Wave 5 playtest (24 personas), Wave 6 polish x3.
- Repo: https://github.com/VedSoni-dev/worldshaper Push after each integration.
- When everything is done: put Windows zip and Mac app in a GitHub release.
- Windows zip builds (scripts/windows-build.sh); never run on Windows. GitHub Actions gives startup_failure on all the user's private repos (billing?): workflow .github/workflows/windows-smoke.yml is ready (`gh workflow run windows-smoke.yml -f tag=<release>`). Do not make the repo public without asking.
- Running squads: E1 story, E2 guide, E3 vfx/impact, E4 bosses, E5 proving ground (docs/PEAK.md) + round 2-4 of the others.

## 2026-12-23 23:55: Fable quota gone for good, everything continues on Opus 5.6 (user said so)
- Tree compiles, app installed in /Applications, `good` git tag = last bot-verified build. `scripts/fresh-build.sh` = build + bot + bundle + install.
- Opus crew: O1 story/quests/echoes engine + wiring, O2 Proving Ground wiring + AI packs, O3 bosses/horrors/folk, O4 fantastic/beasts + monster models, O5 app/UI/VFX/sound integration.
- Unfinished from before: laws/deeds.ron and words.ron (~90 laws), Director lane + 24x24 distance matrix in ws-law, rules-engine round 2 leftovers, describe round 2 (150 reactions), renderer round 4 (moving lights, 32 biome moods), machines round 3, creature round 4, chaos torture test.
- Then: bench baseline, Wave 5 playtest (24 personas), 3 polish rounds, soak 30 min, Windows zip + release + email link.

## 2026-12-24 10:45: PHASE 1 SHIPPED
- Public downloads (no source): https://github.com/VedSoni-dev/worldshaper-releases/releases/tag/phase-1 (Mac arm64 zip and Windows x64 zip). Source stays private; tag `phase-1` here.
- Windows was never run: Actions on this account are locked by billing, the public repo too. The smoke workflow is in worldshaper-releases, ready to run (`gh workflow run windows-smoke.yml -R VedSoni-dev/worldshaper-releases -f tag=phase-1`).
- AI: any OpenAI-compatible server works (tested with Gemma 4 31B); in-game Settings > AI shows the activity.

## 2026-12-24 afternoon: simpler start (user: "overcomplicated, overwhelming, make it like mc")
- Tools climb wood > stone (any natural rock) > metal: `Registry::{tool_props, makes, is_rock, same_stuff}`. Bench = 4 planks. Straw bedroll = 6 fiber.
- Craft page: `ws-ui/src/craft_cards.rs`, one card per thing, groups Basics/Tools/Build/Food/Wear/More. Fuse/Describe tabs hidden until their gift is earned.
- New World opens on a short page (name, mode, how to play); all options behind "More options". First run shows "How to play".
- First-day steps card (`guide.rs` STEPS), hearts and food always on, frame counter off by default.
- Calmer picture: 9 grass blades (was 22), 40% of the tall grass, softer block patterns, weaker vignette, lifted shadows.
