# ws-render: how the frame is built (lead's part)

Hooks for entities, particles, forming, icons, UI: `docs/build/render-hooks.md`. Quad bits: `docs/build/quad-format.md`.
Check images: `scripts/cargo-lock.sh run --release -p ws-render --example scene -- target/scene [--only name] [--bench 300] [--pace 8] [--size 1920x1080]`
(the Classic valley from ws-gen at 14 times of day and weathers, then a fly-around benchmark; `--only patterns` writes the pattern sheet).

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
3. Distant tiles: mesh up to 6 changed tiles, list the ones in view.
4. Shadows: near cascade (32 m half size, 3 cm texels) every frame; far cascade (128 m, 12.5 cm) only when its 16 m-snapped centre moves, the light turns (0.1 degree steps) or geometry changed (at most every 4th frame).
5. Passes: shadow near, shadow far, opaque (terrain, fading sections, cut-outs, distant tiles, hooks, sky last), translucent (block highlight, water, glass, clouds, weather, hooks; depth read-only and sampled), bloom (5 levels from quarter size), tonemap, [UI blur], final (anti-aliasing + UI hooks), [thumbnail].
Per section the opaque face groups the camera cannot see are skipped (`RUN_GAP`), so a section is 1 to 2 draws plus cut-out and water.

## Look ("gouache diorama"), and where to tune it
- **Paint**: `material_surface` in `scene.wgsl`. Pattern mixes colour A/B and shades value; a shared brush layer and a slow wash add strokes and warm/cool drift; per-voxel jitter is small. Amplitudes are the constants on the `c *=` and `c +=` lines.
- **Edges**: convex edges bend the normal over a 5 to 12 cm rim with a noisy width and thin the paint (`shade` in `terrain.wgsl`). Topped blocks (turf) hang their top colour over the side; far away the side takes the top colour so hills read as one slope.
- **Light**: `light_surface`: warm key, cool hemisphere ambient, cool occlusion (`AO_TINT`), warm block light, back-light through leaves, sheen on metal/ice/wet. Levels per time of day are the `KEYS` table in `sky.rs`; `exposure` there sets overall brightness (0.40 by day).
- **Sky**: analytic gradient `sky_base` (also the fog colour, so distance dissolves into sky), soft sun, phased moon, hash stars, cut-paper clouds on a plane at y 236 with two flat tones and a shadow on the ground.
- **Plants**: cut-out silhouettes are procedural (`plant_mask`), chosen by `MaterialGpu.params2.z` (leaf, tuft, flower, bush, crop, hanging, mushroom) from shape and tags in `material.rs`.
- **Water**: depth-tinted body, sky and cloud reflection, sun glint, foam where shallow, seen from below as a bright window.
- **Post**: curve and grade in `fs_tonemap`, vignette 0.34, paper grain, FXAA-style pass, optional daltonise.
- **Weather**: `SkyState.weather` greys the sky, thickens fog, dims the key light; rain/snow/ash are stateless particles in a 36 m box; `snow` whitens what the sky can see; `wetness` darkens and adds sheen; `lightning` is a flash on sky, clouds and ground.

## Quality
`quality_step(0..5)` plus the `Quality` setting (Low +3, Medium +1): render scale 1 / 0.85 / 0.75 / 0.67 / 0.5, far cascade off from step 2, all shadows off from 3, bloom off from 4, anti-aliasing off at 5, distant terrain 512 / 384 / 256 / 192 m. `render_scale_pct`, `shadows`, `bloom`, `clouds`, `particles_pct`, `view_chunks`, `brightness_pct`, `color_vision`, `reduce_motion`, `reduce_flashes`, `fps_cap == 0` (no vsync) are honoured.

## Measured (Mac mini, Apple M6, 1920x1080 offscreen, quality 0; other agents were compiling on the machine)
Scene: 169 columns = 1,352 section meshes, 1.32 M quads (15.2 MB), 968 distant tiles; 80 to 180 sections in view.
| | |
|---|---|
| Renderer start (device, 19 pipelines, patterns) | 59 ms |
| GPU, first pass begin to last pass end, uncapped loop | 2.2 to 3.3 ms |
| GPU, same frames paced at about 85 fps | 4.8 to 5.5 ms (the GPU clocks down when it is mostly idle; pass times overlap, so they do not add up) |
| CPU `frame()`, paced (8 to 16 ms between frames) | median 0.44 to 0.96 ms, p99 1.2 to 3.0 ms |
| of which our code | cull 0.08 to 0.13, shadow lists 0.03 to 0.05, hooks 0.01 to 0.03, encode 0.02 ms; the rest is `queue.submit` |
| CPU `frame()`, uncapped loop | median 1.8 to 2.1 ms: `submit` blocks while the GPU is busy |
| Draw calls | 500 to 850; about 1,300 on a frame that redraws the far cascade |
| GPU memory reported | 83 MB for the world passes (arena 24, shadows 16, distant tiles 8, targets at 1080p about 32, materials and textures 3); 120 MB with the entity, particle and UI passes |
Tests: `scripts/cargo-lock.sh test --release -p ws-render` (all pass; 5 of them run on the GPU through `Renderer::new_without_hooks`): arena, frustum vs brute force, sky continuity, OKLab, patterns tile; on the GPU: WGSL decode against `Quad::pack`, cave culling, identical bytes for identical frames, distant tiles hand over without a hole, thumbnail, quality steps, resize.

## Contract notes for callers
- `Renderer::mesh`: send **every** mesh output, also empty ones and buried sections. Their `connectivity` is what culls caves; a section the renderer never heard of is treated as open air.
- `Camera`: yaw 0 = north (-Z), positive towards east; `Camera::forward()` is the definition.
- `FrameInput::time` must keep running (seconds); fades, clouds and sway use it. Same sequence of frames, same bytes.
- `capture(w, h)`: offscreen = the final image with UI; in a window it replays anti-aliasing and the UI stage into a copy.
- `request_thumb` / `poll_thumb`: 480 x 270 RGBA8 of the scene without UI, ready a frame or two later.
- `Renderer::new_without_hooks(w, h, settings)`: offscreen, world passes only (tests, benches; the example's `--no-hooks`).
- Extra, not in the stub: `flush_uploads`, `pending_uploads`, `pass_stats`, `cpu_split`, `draw_split`, `world_stats`, `quality`.

## Known gaps
- Translucents are premultiplied alpha, not weighted OIT: glass is sorted by section only; particles behind water are not tinted.
- No id layer for bots, no MSAA, no screen-space reflections. Lightning has no bolt, only the flash.
- Distant tiles carry no tree kind: all far canopies get one middling green, so a pine wood lightens a little when it turns into tiles. Needs a canopy block id in `LodTile`.
- Entities get no voxel light (`EntView` has none).
- Rain is stopped by the depth buffer and fades with `SkyState.in_cave`, but there is no roof map: under an open-sided roof it still falls.
- The window path (surface, present, resize) is written against the wgpu 31 API and compiles, but only the offscreen path has been run here.
- The arena starts at 24 MB and doubles on demand up to 96 MB with one GPU copy; it is never compacted.
