# ws-render: how the frame is built (lead's part)

Hooks for entities, particles, forming, icons, UI: `docs/build/render-hooks.md`. Quad bits: `docs/build/quad-format.md`.
Check images: `scripts/cargo-lock.sh run --release -p ws-render --example scene -- target/scene [--only name] [--bench 300] [--pace 8] [--size 1920x1080]`
`examples/moods.rs`: `--biomes` (32 lands x morning, noon, dusk, night), `--places`, `--caves`, `--borders`, `--laws`, `--pairs` (the before/after cameras), `--view name:eye:look:time:wet`. `WS_SHADERS=crates/ws-render/src/shaders` reads shaders from disk: tune a look without compiling.
(the Classic valley from ws-gen in 23 shots: times of day, weathers, foliage, the falls, a storm, a torch at night; then a fly-around benchmark; `--only patterns` writes the pattern sheet).
Window check: `WS_BIN=target/release/examples/window scripts/game-lock.sh --frames 600` (real window, vsync presents, prints frame pacing).

## Files
| File | What |
|---|---|
| `renderer.rs` | `Renderer`: the public API of the stub, the frame, capture, thumbnails, GPU timers |
| `sections.rs` | quad arena, section table, uploads, frustum + connectivity flood, draw lists, shadow caster lists |
| `lod.rs` | distant tiles (`ws_voxel::mesh_lod`), their arena, cross-fade against full detail |
| `arena.rs` | offset allocator (first fit, coalescing, grow) |
| `sky.rs` | `SkyState` -> key light, sky colours, ambient, fog, exposure (pure, tested) |
| `material.rs` | one row per `BlockId` from look + tags + effective props; OKLab chroma cap for natural blocks |
| `patterns.rs` | 24 pattern layers + brush, straw, cobble, needles (256 px, tone + slope + hollow), the 1024 px paint sheet and the noise, generated at start |
| `looks.rs` | art direction of each biome by key: light, shade, exposure, mist, grade, water, clouds, aurora, motes |
| `glow.rs` | colour and side of lamplight: 64^3 grid of 4 m cells from the glowing faces in section meshes |
| `land.rs` | which green grows where (16 m squares), fed by `Renderer::biomes` |
| `targets.rs`, `pipes.rs`, `gpu.rs` | render targets and shared resources, pipelines, device |
| `shaders/` | `globals` + `scene` (shared preludes), `terrain`, `lod` (far ground, far trees), `sky`, `fx`, `post`, `air` (contact, lit air, puddles), `mirror` (screen-space reflection) |

## Frame
1. Upload queued meshes, nearest first: at most 12 sections or 3 MB per frame (`Renderer::flush_uploads` drains everything for load screens and captures).
2. Cull: flood from the camera section through `connectivity`, never stepping back, frustum test per cell, then a tight test on each mesh's bounds. Unknown sections count as open.
3. Distant tiles: mesh up to 6 changed tiles, list the ones in view. A tile is hidden only where full detail is **drawn**: columns that are loaded but beyond the view radius, or still arriving, keep their tile, and the outermost ring of full detail keeps its tile 0.5 m underneath (full detail has no side walls at its rim). A column's sections fade in together once they have stopped arriving for 0.2 s.
4. Shadows: near cascade (32 m half size, 3 cm texels) every frame; far cascade (128 m, 12.5 cm) only when its 16 m-snapped centre moves, the light turns (0.1 degree steps) or geometry changed (at most every 4th frame).
5. Passes: [rain map], shadow near, shadow far, opaque (terrain, fading sections, cut-outs, thin leaves, foliage shells, distant tiles, hooks, sky last), translucent (clouds first when seen from below, block highlight, water, glass, weather, hooks; depth read-only and sampled), bloom (5 levels from quarter size), tonemap (with sun shafts), [UI blur], final (anti-aliasing + UI hooks), [thumbnail].
Per section the opaque face groups the camera cannot see are skipped (`RUN_GAP`), so a section is 1 to 2 draws plus cut-out and water.

## Look ("gouache diorama"), and where to tune it
- **Paint**: `material_surface` in `scene.wgsl`. Pattern mixes colour A/B and shades value; a shared brush layer and a slow wash add strokes and warm/cool drift; per-voxel jitter is small. Amplitudes are the constants on the `c *=` and `c +=` lines.
- **Edges**: convex edges bend the normal over a 5 to 12 cm rim with a noisy width and thin the paint (`shade` in `terrain.wgsl`). Topped blocks (turf) hang their top colour over the side; far away the side takes the top colour so hills read as one slope.
- **Light**: `light_surface`: warm key, cool hemisphere ambient, cool occlusion (`AO_TINT`), warm block light, back-light through leaves, sheen on metal/ice/wet. Levels per time of day are the `KEYS` table in `sky.rs`; `exposure` there sets overall brightness (0.40 by day).
- **Sky**: analytic gradient `sky_base` (also the fog colour, so distance dissolves into sky), soft sun, phased moon, hash stars, cut-paper clouds on a plane at y 236 with two flat tones and a shadow on the ground.
- **Foliage**: leaf blocks are drawn solid with dark gaps between leaf shapes; within 52 m two shells repeat the leaf faces lifted 10 and 20 cm off the block with fewer leaves on each (`vs_shell`/`fs_shell`), stirring in the wind. Crown outlines are bitten back along every outer edge (leaf by leaf near, clump by clump far) and corners are rounded; back faces stay so the bites show shade, not sky. Leaf blocks the mesher puts in the see-through stream (Opaque < 25, e.g. elder) are pulled back into this solid path, shadows included.
- **Plants**: cut-out silhouettes are procedural (`plant_mask`), chosen by `MaterialGpu.params2.z` (leaf, tuft, flower, bush, crop, hanging, mushroom) from shape and tags in `material.rs`.
- **Water**: depth-tinted body, sky and cloud reflection, sun glint, caustics on shallow beds, a foam line and lapping bands at shores, white threads on falling faces and churn on sloping surfaces, seen from below as a bright window.
- **Post**: curve and grade in `fs_tonemap`, vignette 0.34, paper grain, FXAA-style pass, optional daltonise.
- **Weather**: `SkyState.weather` greys the sky, thickens fog, dims the key light; rain/snow/ash are stateless particles in a 36 m box; `snow` whitens what the sky can see; `wetness` darkens and adds sheen; storms turn the sky dark slate. `lightning`: the sim says when, the renderer shows one 0.26 s flash with a forked bolt in view and a cool rim light from its side, at most one per 0.34 s, nothing at all with `reduce_flashes`. A 256 px top-down rain map (48 m square, redrawn when the camera moves 4 m or geometry changes) stops rain and snow under roofs, crowns and overhangs.
- **Carried light**: `PlayerView.glow` lights terrain and water around the player (`held_light` in `scene.wgsl`, reach 2.5 + 0.85 m per level). Windows glow warm from the block light behind them once daylight goes. Low sun throws shafts (10 taps of the bloom buffer in `fs_tonemap`).

## Material and light (24 December, after the ramen-stand reference)
- **Relief**: every pattern carries its slope; `MaterialGpu::params3.x` is its depth in metres. It leans the normal within 46 m and darkens joints (`hollow`).
- **Paint**: `material_surface` lays blades, broad strokes, daubs or bristle marks from the paint sheet over the pattern; two turned looks at the sheet change places so no repeat shows.
- **Shine**: GGX (`shine`) from sun, moon, the nearest lamps (`find_lamp`) and moving lights; roughness per material in `material.rs`. `params3.w` = how much rain it drinks: earth goes dark and dull, tile and metal go glossy.
- **Wet**: `SkyState::wetness` darkens what the sky reaches and gathers in puddles (`puddle_at`); they mirror the sky in `terrain.wgsl` and the scene in `fs_puddles`, not under roofs (rain map). Everything dries as `wetness` falls. The first half metre above sea level is always damp.
- **Lamps**: a lamp's hue comes from its paint; a nearly white one burns amber when made, teal when natural. `glow.rs` tints block light with it, lights surfaces from the lamp's side and hangs a glow in the air. Standing and hanging lamps are drawn as cages and paper lanterns (`params3.y`, mask 8).
- **Contact**: `fs_contact` at a third of the resolution, two directions of two steps, smoothed, multiplied in before water. Skips the hand.
- **Air**: `fs_air` at quarter resolution marches 14 steps: low mist over the low ground near by, sun between shadows, lamp glow, beams under water.
- **Water**: refracted copy of the scene, coloured by depth, screen-space mirror with sky and cloud behind it, light webs on the bed. Only what is on screen can be mirrored.
- **Molten things** (a glowing fluid) take their own path in `fs_water`.
- **Crowns**: leaf-block corners are pushed about by a hash (`crown_shift`), so nothing lines up. Far tiles draw single trees (`trees_of` in lod.rs, `vs_tree`), outline by `TreeShape`, at the very places the real ones will stand (`LodTile::trees`). Nearest tiles first: that alone saved 0.17 ms on the valley view.
- **Leaves**: two greens in patches as large as a bough (`color_a`, `color_b` of the leaf); the shells hold cupped leaves at their own angles; crowns let round spots of sun through (`cut_caster`, near cascade only; `Look::open` says how much).
- **Grass**: `grass.rs` + `grass.wgsl`, blades and flowers within 30 m of the eye, no geometry stored; height and flowers from `Look::{grass, bloom, bloom_color}`.
- **Step water** (one level to the next) leans out from the edge and tears into threads.
- **Plants tagged `ice` or `glass`** come in the see-through stream: `fs_translucent` cuts them out like any plant.
- **Film**: ACES (Hill) with the biome's split tone in front; noise the size of the target's own steps removes banding (`undither`).

## Quality
`quality_step(0..5)` plus the `Quality` setting (Low +3, Medium +1). `Renderer::override_quality` switches single features for measuring.
| step | what goes | best GPU ms, valley / ground | frame ms uncapped |
|---|---|---|---|
| 0 | everything, 1920x1080 | 4.05 / 3.15 | 4.6..6.9 / 3.6..5.1 |
| 1 | 85 % resolution | 3.6 / 2.7 | 5.5..6.6 / 3.6..4.4 |
| 2 | 75 %, no contact, no mirrors, no far shadow, 384 m | 2.7 / 2.0 | 3.8..4.6 / 2.8..3.3 |
| 3 | 67 %, no shadows, no lit air, no foliage shells, 256 m | 1.9 / 1.4 | 2.7..2.9 / 1.9..3.0 |
| 4 | 50 %, no bloom, no motes, 192 m | 1.4 / 1.1 | 1.8..2.1 / 1.4..2.0 |
| 5 | no anti-aliasing | 1.4 / 1.1 | 1.5..1.7 / 1.3..1.4 |

(Steps 1 to 5 were timed just before far trees were sorted, so the valley may be a little cheaper there now.) Features that a step takes away fade over 1.2 s (`Soft`), the far edge moves at 160 m/s. Anything that times a step must wait for that first (`--quality` runs 130 frames before it measures).

**The first seconds on a slower chip** (`AutoStep`, only in a window, only on Auto, needs GPU timestamps): the median of the first forty measured frames, divided by `STEP_COST`, picks the best step that fits 62 % of a frame at once. Later it takes three slow windows of forty frames to go one step down and twelve fast ones to go up. Frames during a fade are not counted. The step used is the worse of this one and the application's. Tested with made-up times only: no slower chip has run it.

Single features at step 0 (difference in best GPU ms, ground / village at night): contact 0.3 / 0.35, lit air 0.35 / 0.4, mirrors 0.1 / 0, all shadow sampling 0.2 / 0.25, bloom 0..0.1. `render_scale_pct`, `shadows`, `bloom`, `clouds`, `particles_pct`, `view_chunks`, `brightness_pct`, `color_vision`, `reduce_motion`, `reduce_flashes`, `fps_cap == 0` (no vsync) are honoured.

## Measured (Mac mini, Apple M6, 1920x1080, step 0; other agents were compiling and rendering throughout, so "best" = fastest tenth of 160 frames)
| | |
|---|---|
| The six pair cameras, before -> after | village dusk 1.5 -> 2.7, river night 1.9 -> 3.4, village night 1.8 -> 3.4, workshop 1.7 -> 2.7, forest noon 3.0 -> 4.0, lumen cave 1.0 -> 2.2 ms (best of three runs) |
| Medians on the busy machine | mostly within 0.1 ms of the best, up to 5.9 ms when another program used the GPU |
| Tried, no gain | depth prepass for cut-outs (slower), rejecting boughs of far trees early (slower), two shadow taps in the far cascade, no brush strokes on far leaves, sorting far land |
| Fly-around paced at about 85 fps | GPU 4.7 ms (average, other programs running), CPU `frame()` median 1.4, p99 2.4 ms |
| 32 moving lights | no difference beyond noise (measured in the round before) |
| Far shadow cascade | was redrawn on every frame the camera moved (its centre was not snapped along the light); now 25 of 400 frames in the fly-around |
| Renderer start | about 290 ms (was 62 to 155), mostly the paint sheet |
| GPU memory | about 148 MB (was 122) |
| M1, **an estimate, never run** | taking its GPU as a third to a quarter as fast: 12 to 16 ms at step 0, so `AutoStep` should put it at step 2 (about 8 to 10 ms) |

Tests: `scripts/cargo-lock.sh test --release -p ws-render` (all pass; 6 run on the GPU through `Renderer::new_without_hooks`): arena, frustum vs brute force, sky continuity and dark storms, OKLab, patterns tile; on the GPU: WGSL decode against `Quad::pack`, cave culling, identical bytes for identical frames, distant tiles hand over without a hole, loaded-but-out-of-range columns stay covered, thumbnail, quality steps, resize.

## Contract notes for callers
- `Renderer::mesh`: send **every** mesh output, also empty ones and buried sections. Their `connectivity` is what culls caves; a section the renderer never heard of is treated as open air.
- `Camera`: yaw 0 = north (-Z), positive towards east; `Camera::forward()` is the definition.
- `FrameInput::time` must keep running (seconds); fades, clouds and sway use it. Same sequence of frames, same bytes.
- `capture(w, h)`: offscreen = the final image with UI; in a window it replays anti-aliasing and the UI stage into a copy.
- `request_thumb` / `poll_thumb`: 480 x 270 RGBA8 of the scene without UI, ready a frame or two later.
- `Renderer::new` does not fail because of the entity/particle/UI passes: if they do not build (or break on resize) it logs, drops them and renders the world; `Renderer::hook_error()` says why. They share one pass, so it is all or none.
- `LodTile::canopy_block`: per-cell leaf block of the crown (AIR = unknown), filled by `ws_gen::lod`, used by `mesh_lod`, so far woods keep their own colour.
- `Renderer::new_without_hooks(w, h, settings)`: offscreen, world passes only (tests, benches; the example's `--no-hooks`).
- Extra, not in the stub: `flush_uploads`, `pending_uploads`, `pass_stats`, `cpu_split`, `draw_split`, `world_stats`, `quality`.

## Known gaps
- Translucents are premultiplied alpha, not weighted OIT: glass is sorted by section only; particles behind water are not tinted; clouds seen from above the layer are drawn over glass.
- No id layer for bots, no MSAA.
- Mirrors see only what is on screen: a lamp above the picture leaves no streak in the river.
- Coloured lamplight can leak a few metres through a wall between two rooms (4 m cells); its strength does not, that is still voxel light.
- Contact darkness also dims sunlit corners a little (it multiplies the finished picture).
- The rain map covers 48 m around the camera; beyond it rain is only stopped by the depth buffer, and the particle box is 36 m anyway.
- Hook passes are protected when they are built and resized, not per frame: a validation error raised by a hook during a frame still goes to wgpu's default handler.
- The arena starts at 24 MB and doubles on demand up to 96 MB with one GPU copy; it is never compacted.
