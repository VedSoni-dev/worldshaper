# ws-render pass hooks (for entities, particles, icons, forming, UI)

Lead owns the frame: targets, terrain, sky, water, shadows, post. Everything else plugs in as a `Pass` (`crates/ws-render/src/hooks.rs`).
You never touch `renderer.rs` or `lib.rs` (except your `mod` lines).

## Registering
`crates/ws-render/src/hook_list.rs` is **yours** (lead created it empty). Build your passes there:
```rust
pub(crate) fn install(gpu: &Gpu, shared: &Shared) -> Vec<Box<dyn Pass>> {
    vec![Box::new(entities::EntityPass::new(gpu, shared)), Box::new(particles::ParticlePass::new(gpu, shared)), Box::new(ui_pass::UiPass::new(gpu, shared))]
}
```
Called once in `Renderer::new`. Passes draw in list order inside each stage. `Renderer` forwards `registry`, `people`, `event`, `image`, `clear_world` to every pass.

## The trait (all methods optional except `name`)
| Method | When | Use |
|---|---|---|
| `stages() -> u32` | each frame after `prepare` | OR of `STAGE_SHADOW0 / SHADOW1 / OPAQUE / TRANSLUCENT / UI` |
| `prepare(gpu, enc, &FrameInput, &FrameCtx)` | once per frame, first | interpolate with `f.alpha`, cull, `queue.write_buffer` instances; encode your own offscreen passes (icon atlas, person preview) into `enc` |
| `draw(stage, &mut RenderPass, &FrameCtx)` | once per stage you asked for | set your pipeline + bind groups, draw. Nothing is pre-bound. May be called twice with the same data (capture replays `Ui`) |
| `resize(gpu, shared, &TargetViews)` | after creation and when views change | rebuild bind groups holding `depth` or `ui_blur` |
| `wants_ui_blur()` | each frame | return true when a `Draw::Glass` is in the list; the blur is only produced on demand |
| `registry / people / event / image / clear_world` | forwarded from `Renderer` | `event(gpu, &RenderEvent, now)`: Fx, Forming, Ripple, Bubble... `now` = `FrameInput::time` clock |
| `counts() / gpu_bytes()` | each frame | feeds `FrameStats.draws / ents / gpu_mb` |

No per-frame heap allocation after warm-up: keep `Vec`s and `clear()` them.

## Stages: targets and pipeline state
| Stage | Colour target | Depth | Helpers on `Gpu` |
|---|---|---|---|
| `Shadow(0)` every frame, `Shadow(1)` only when the far cascade is redrawn (static things only) | none | `SHADOW_FORMAT` (Depth16Unorm), normal 0..1 depth, `LessEqual` | `gpu.shadow_depth_state()` (bias included) |
| `Opaque` | `gpu.hdr_format` (Rg11b10Ufloat or Rgba16Float), no blend | `DEPTH_FORMAT` (Depth32Float) **reverse-Z**, write on, `GreaterEqual` | `gpu.hdr_target()`, `gpu.depth_state(true)` |
| `Translucent` (after water and glass) | same, premultiplied alpha: output `vec4(rgb * a, a)`; `a = 0` is additive | same texture, bound **read-only**: `gpu.depth_state(false)` | `gpu.hdr_blend_target()` |
| `Ui` | `gpu.out_format` (sRGB when `gpu.out_srgb`: write **linear** colour), premultiplied alpha | none | `gpu.ui_target()` |

All: `sample_count = 1`, `FrontFace::Ccw`. HDR values are scene-linear; ~1.0 = sunlit white paper, emissive may go to 8 (bloom picks it up). Do not tonemap in Opaque/Translucent.
Scene stages run at `ctx.render_size` (render scale applied); `Ui` at `ctx.out_size`. The viewport is already set.

## Spaces and conventions
- **Render space = world - camera position** (`ctx.rel(world)`), camera at the origin, so precision holds at 1,000,000 blocks. `ctx.view_proj` maps render space to clip. `ctx.shadow_vp[c]` likewise for cascades.
- Projection: `ws_render::perspective_reverse(fov_y, aspect, 0.05)` (reverse-Z, infinite far). View: `ws_render::look_to(eye, dir, up)`. Cascades: `ws_render::orthographic`. (glam 0.34 moved its own helpers into `glam::camera`.) Y up, right-handed. North = -Z, east = +X.
- **Yaw**: 0 looks north (-Z), positive turns towards east (+X). Forward = `(sin yaw * cos pitch, sin pitch, -cos yaw * cos pitch)` = `Camera::forward()`. Same as `entities::yaw_forward`.
- Sun: `a = sky.time * TAU`, direction to sun = `normalize(cos a, sin a, 0.28)`. Key light = sun by day, moon by night, with a dimmed crossover at dusk. Read `ctx.globals.key_dir` (w = direct light visibility) instead of recomputing.
- Culling helpers: `ctx.sphere_visible(world, r)`, `ctx.frustum.aabb(min, max)` (render space), `ctx.section_visible(world)` (false when cave/frustum culling hid that 32 m section).

## Matching the terrain lighting
`ctx.globals: &GlobalsData` is exactly what terrain shaders see (meanings in `shaders/globals.wgsl`). Two ways:
1. **Own uniform** (what `entities::SceneParams` does): fill it from the globals so colours agree:
   `sun_dir = key_dir`, `sun_col = key_color * key_dir.w`, `sky_col = ambient_sky`, `bounce_col = ambient_ground`, `block_col = block_light.rgb * block_light.w`,
   `fog_col = (sky_horizon.rgb * fog_color.rgb, fog_color.w)`, `misc.x = ambient_ground.w` (night floor), exposure stays 1 (post does it).
2. **Shared bindings**: `gpu.shader("name", &[GLOBALS_WGSL, SCENE_WGSL, your_src])`, pipeline layout `[Some(&shared.globals_layout), Some(&shared.scene_layout), Some(&yours)]`,
   bind `shared.globals(stage)` at group 0 and `shared.scene` at group 1 (not in Shadow stages: use `GLOBALS_WGSL` only and leave group 1 out). You get:
   `G` (uniforms), `apply_fog(color, rel)`, `fog_amount(rel)`, `sky_base(dir)`, `shadow_at(rel, n)`, `cloud_shadow(rel)`, `light_surface(Surf, n, v, LightIn)`,
   `material_surface(block_id, p, n, cell_hash, is_top) -> Surf` (the painted look of any block: use it for held blocks, falling blocks, dropped block items and block icons), `dither(px)`, hashes.
   To render your own view (icons, previews) with the same shaders: own uniform buffer with `shared.globals_layout`, contents = `*ctx.globals` with `view_proj` replaced.

Shadows on your geometry: sample through option 2 (`shadow_at`), or build your own bind group from `shared.shadow_view` (depth 2D array, 2 layers) + `shared.shadow_sampler` (comparison, `LessEqual`) and `ctx.shadow_vp`.
Casting: draw in `Shadow(0)` with `view_proj = ctx.shadow_vp[0]`; cascade 0 covers about 28 m around the camera. Skip `Shadow(1)` for moving things.

Entity light: `EntView` has no light value, so entities cannot know the voxel light at their feet. Until the snapshot carries it, use sky light `1 - 0.9 * ctx.sky.in_cave` and the shadow map.

## Quality
`ctx.quality`: `step` 0..5, `particles` 0..1 (multiply counts), `detail_distance` (m), `shadows`. Low steps turn shadows off: draw blob shadows in `Opaque` when `!ctx.quality.shadows`.

## UI
`FrameInput::ui` is the `DrawList` (canvas pt; multiply by `DrawList::scale` for px), `FrameInput::atlas` the R8 glyph atlas. Target is `gpu.out_format` at `ctx.out_size`.
`Draw::Glass`: sample `TargetViews::ui_blur` (tonemapped scene, quarter res, blurred, linear) with `shared.linear_clamp`, uv = pixel / `out_size`; return true from `wants_ui_blur()` that frame.
`Renderer::capture` in a window replays the Ui stage into an offscreen copy, so `draw(Stage::Ui)` must not consume its buffers.

## If a pass fails to build
`Renderer::new` wraps `hook_list::install` and the first `resize` in a wgpu error scope and `catch_unwind`. A shader that does not compile or a panic in a constructor is logged (`ws-render: building the entity/particle/UI passes failed ...`), every hook pass is dropped, and the world renders without them; `Renderer::hook_error()` returns the message. Use `gpu.shader(...)` so the message names the WGSL line.

## Moving lights (for VFX: impacts, spells, fire, explosions)
Up to 32 point lights at a time light terrain, water, foliage shells and (through you) characters. No shadows.
```rust
// from a Pass (prepare or event), through the frame context:
ctx.lights.add(world_pos, [r, g, b], radius_m, ttl_s);
// from outside the renderer (ws-app):
renderer.add_light(world_pos, [r, g, b], radius_m, ttl_s);
```
- `color` is linear radiance next to the source: `[1.0, 0.72, 0.42]` is a torch, 3 to 6 a spell burst, 10+ an explosion flash (it blooms). Clamped to 64.
- `radius` is where the light reaches zero (falloff `(1 - d/r)^2`), at most 48 m. A flash wants a big radius and a short life.
- `ttl > 0`: the renderer keeps it and fades it out quadratically over `ttl` seconds: add it **once** (an impact flash: `ttl 0.12`; an explosion: `0.5`). `ttl <= 0`: this frame only: add it **every frame** while the thing exists (a held spell, a moving projectile, a fire).
- Lights added in `prepare` show from the next frame (one frame late); lights added in `event` or by the app show the same frame.
- More than 32 near the camera: the strongest for their distance win (`power * radius^2 / distance^2`), the rest are dropped that frame. Lights further than 72 m + radius are ignored. Up to 256 may be queued or alive.
- The lead already adds one light per entity with `EntView::glow > 0` (colour from `tint`, warm when 0) and the player's held light: do not add those again.
- **Lighting your own geometry**: on the CPU, `ctx.lights.at(world_pos) -> Vec3` is the moving light reaching a point (already faded, direction-less); add it to a part's or particle's light. In a shader with `SCENE_WGSL`: `dynamic_light(rel, n)` (multiply by albedo and add). `ctx.lights.count()` says how many are on.
- Wet and smooth surfaces also shine from these lights (`moving_light` in `SCENE_WGSL` returns light and shine).
- Cost measured with 32 lights on screen: see docs/build/renderer.md.

## Light you can share
`held_light(rel, n)` in `SCENE_WGSL`: the light the player carries (`PlayerView.glow`), multiply by albedo and add; `G.held_light` = (position in render space, reach). `G.weather.w` is the lightning flash envelope (0 when `reduce_flashes`), `G.bolt.xy` the ground direction to the bolt: `light_surface` already adds the rim light. `G.rain` and the rain map are the lead's; particles that should stop under roofs can ask for them.

## Shaders
`gpu.shader(label, &[parts])` panics with the WGSL line and message when a module does not compile, so mistakes show at start-up, not as a silent black pass.
`class` is a reserved word in WGSL. Noise and pattern lookups anchored to the world should use scales that divide 256 m (render-space xz + `G.cam_wrap.xz` wraps there).
For clouds use `cloud_cover_at(rel.xz)`: `G.wind.zw` already holds the camera position and scroll wrapped at the cloud period.

## Known gaps
- No `ids` layer. No MSAA. Translucents are not sorted against each other (premultiplied blend, depth-tested against opaque only).

## Entity light and shadows (from the entities agent)
What the extras pass does now, and the one thing it would like from the renderer:
- **Entities** use `EntView::light` (sky << 4 | block, sampled by the sim where they stand) and `EntView::glow`, smoothed over ~0.1 s.
- **Sun shadows**: parts sample `shared.shadow_view` with `shared.shadow_sampler` and `GlobalsData::shadow_vp` / `shadow` (same maths as `shadow_at`, a slightly larger normal offset because parts also cast into cascade 0). Nothing to do on your side; if the layer count, depth convention or the meaning of `G.shadow` changes, `part_shadow.wgsl` must follow.
- **Player body, first-person hand**: `PlayerView` has no light, so they read `ws_render::entities::light_grid()`, a process-wide `Mutex<LightGrid>`, and fall back to `1 - 0.9 * in_cave` while it is empty. **Request**: fill it from the columns the renderer is given, when the camera has moved 4 blocks or a section near it was remeshed:
  `entities::light_grid().lock().fill(origin, IVec3::new(24, 16, 24), |x, y, z| column.light_raw(BlockPos::new(x, y, z)))` with `origin = camera block - (12, 8, 12)`. 9216 bytes, no allocation after the first fill. Alternatively add `light: u8` to `PlayerView` and the grid can go.
