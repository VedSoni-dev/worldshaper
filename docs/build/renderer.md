# ws-render: how the frame is built (lead's part)

Hooks for entities, particles, forming, icons, UI: `docs/build/render-hooks.md`. Quad bits: `docs/build/quad-format.md`.
Check images: `scripts/cargo-lock.sh run --release -p ws-render --example scene -- target/scene [--only name] [--bench 300] [--pace 8] [--size 1920x1080]`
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
| `patterns.rs` | 24 pattern layers + brush layer (128 px, tileable, mips) and the RGBA noise texture, generated at start |
| `targets.rs`, `pipes.rs`, `gpu.rs` | render targets and shared resources, pipelines, device |
| `shaders/` | `globals` + `scene` (shared preludes), `terrain`, `lod`, `sky`, `fx`, `post` |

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

## Quality
`quality_step(0..5)` plus the `Quality` setting (Low +3, Medium +1): render scale 1 / 0.85 / 0.75 / 0.67 / 0.5, far cascade off from step 2, all shadows off from 3, bloom off from 4, anti-aliasing off at 5, distant terrain 512 / 384 / 256 / 192 m. `render_scale_pct`, `shadows`, `bloom`, `clouds`, `particles_pct`, `view_chunks`, `brightness_pct`, `color_vision`, `reduce_motion`, `reduce_flashes`, `fps_cap == 0` (no vsync) are honoured.

## Measured (Mac mini, Apple M6, quality 0; other agents were compiling and rendering on the machine throughout)
Scene: 169 columns = 1,352 section meshes, 1.34 M quads (15.3 MB), 1,089 distant tiles; 80 to 180 sections in view.
| | |
|---|---|
| Renderer start (device, 22 pipelines, 256 px patterns) | 62 to 155 ms; about 2 s the first time new shaders are compiled |
| Window, 1920x933 on screen, vsync | 600 frames presented, 0 skipped; frame to frame mean 8.33 ms, median 8.15, p95 9.34, p99 9.50, max 9.87; no frame over 1.5x the mean; resize and capture work |
| GPU offscreen 1080p, first pass begin to last pass end, uncapped loop | 2.7 to 3.6 ms |
| GPU, same frames paced at about 85 fps | 4.8 to 5.3 ms (the GPU clocks down when mostly idle; pass times overlap, so they do not add up) |
| CPU `frame()`, paced | median 0.44 to 1.3 ms, p99 0.84 to 3.0 ms; single frames of 20 ms were seen inside `queue.submit` while the machine was loaded |
| of which our code | cull 0.05 to 0.19, shadow lists 0.02 to 0.06, hooks 0.01 to 0.04, encode 0.02 to 0.04 ms |
| CPU `frame()`, uncapped loop | median 1.8 to 2.4 ms: `submit` blocks while the GPU is busy |
| Draw calls | 500 to 950; about 1,500 on a frame that redraws the far cascade |
| GPU memory reported | 122 MB with all passes (about 85 MB for the world passes) |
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
- No id layer for bots, no MSAA, no screen-space reflections.
- Far tree tops in distant tiles are still square bumps (the tile mesher's shape); only full-detail crowns get the rounded, leafy outline.
- A waterfall has no mist of its own: that is for particles (`Fx`), which the sim has to send.
- Only the player's light reaches the terrain; glowing creatures (`EntView.glow`) do not light the ground yet.
- The rain map covers 48 m around the camera; beyond it rain is only stopped by the depth buffer, and the particle box is 36 m anyway.
- Hook passes are protected when they are built and resized, not per frame: a validation error raised by a hook during a frame still goes to wgpu's default handler.
- The arena starts at 24 MB and doubles on demand up to 96 MB with one GPU copy; it is never compacted.
