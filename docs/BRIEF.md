# WORLDSHAPER (working title): product brief
Native Mac voxel sandbox where every player starts in the same world and what they do or say permanently changes how it works. Minecraft-level depth and customization, original look.

## Core idea
- Every default world opens in the same familiar valley: same starter blocks, creatures, villagers, rules. Then it diverges because of the player:
  - Actions: overhunt wolves and survivors start hunting in the dark. Chop too much and trees learn to fear you.
  - Words: tell villagers the moon is a god and a religion forms.
  - Creations: fuse blocks or describe anything, and it joins the ecosystem and spreads.
  - Neglect: things you ignore change too.
- Pacing: first small surprise within 60 s, first lasting new law around 10 min, unrecognizable after 5 h.
- Every change has a discoverable cause. A World History book records what changed, why, who caused it. Players can revert or lock any law.

## World
- Move, dig, place, craft, fuse, describe, talk.
- Infinite terrain, biomes, caves, water, weather, day/night, farming, tools, building, creatures, optional survival and combat.
- Villagers have needs, moods, memories, relationships, jobs, beliefs, grudges.
- Magicians bend laws and make mistakes. A hidden Director turns past events into new species, feuds, disasters, miracles.

## Home screen
- Play, New World, My Worlds, Import World, Creations, Settings, over a live view of the player's last world.
- New World: Classic start by default, or optional "strange truth", or describe a world in words.
- World options: seed, size, terrain, biomes, sea level, gravity, day length, seasons, weather, difficulty, survival/creative/peaceful, creature density, villager count, emotion intensity, magic strength, how fast the world changes, how wild changes get, Director personality, AI on/off, rules toggles. Presets and an advanced view.
- Player: body, face, clothing, colors, starting items.
- Creations library: save any block, creature, spell, building; bring it into another world.
- Settings: graphics, FPS cap, battery mode, controls, audio, accessibility.
- Most world options changeable mid-game.

## Sharing
- A world = seed + settings + laws + change history + edited chunks.
- Export/import one compressed .world file with thumbnail and history. "Fork this world".
- Imported files are untrusted: validate everything, cap sizes, never execute content, never include API keys.
- Design for multiplayer later (fixed tick, deterministic sim, input commands). Don't build it.

## Tech
- Rust workspace, small crates, wgpu/Metal, WGSL. No Electron, webview, existing game engine. Apple Silicon .app.
- Everything is data built from ~60 composable properties and triggers. AI outputs only schema-validated data, never code. Limits so no creation spawns or spreads forever.
- Separate render, sim, chunk, AI threads. Nothing may block a frame.
- AI requests run in background with an in-world "forming" animation. Key: GAME_AI_KEY env or macOS Keychain. Cache results. Full game must work with no key via procedural fallbacks.
- Original art, names, sounds. Do not copy Minecraft's look or assets.

## Performance budget (hard; target base M1 8 GB)
- 60 fps at 1080p, 12-chunk view distance, p99 frame < 20 ms. Sim tick < 8 ms at 20 TPS. Memory < 1.5 GB. Launch to menu < 3 s. World load < 5 s.
- Greedy meshing, palette chunks, frustum + occlusion culling, distant LOD, instancing, pooled memory, no per-frame heap allocation in hot paths.
- Distant creatures/villagers simulated cheaply. Fire, water, growth spread across ticks.
- FPS capped by default, throttled in background, quality drops automatically when hot.
- Benchmark after every wave; >5% regression blocks. Report actual hardware; never claim untested results.

## Priority when trading off
fun > performance > stability > divergence > content
