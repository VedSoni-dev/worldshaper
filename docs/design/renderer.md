# Renderer (ws-render) — wgpu 31 / Metal

All ms figures are **budgets to hit on base M1 8 GB at 1080p, not measurements**. Bench after each wave decides.

## 1. Art direction: "Gouache diorama"
The world reads as a hand-painted paper model: flat matte colour fields, soft cool shadows, warm light, chipped sunlit edges. No pixel textures, no outlines, no square sun.
| Element | Rule |
|---|---|
| Colour | Each material = two OKLab colours A/B blended by a code-generated grain pattern. Saturation cap 0.55 for natural blocks; only `glow`/`crystal`/magic may exceed it, so strange things pop. |
| Per-voxel jitter | `cell = floor(world_pos - n*0.5)`; `h = hash3(cell)`; L ±3 %, hue ±2°, computed in the fragment shader so greedy merges keep per-voxel variation. |
| Chipped edge | Convex quad edges get a 1/16 m rim: +12 % L toward sun colour on lit faces, −8 % on shadow faces. Driven by 4 edge bits per quad. Replaces outlines. |
| AO | 4 levels → `[0.55, 0.72, 0.86, 1.0]`, applied as `mix(shadow_tint, vec3(1), ao)`; `shadow_tint = (0.62, 0.66, 0.86)` (cool, never black). |
| Light | Sun warm `(1.00, 0.93, 0.80)`, sky ambient cool `(0.55, 0.68, 0.95)`, ground bounce `(0.60, 0.52, 0.42)`, block light `(1.00, 0.72, 0.42)`. Night floor 0.03 with blue shift: caves stay legible. |
| Shapes | Small detail geometry (tufts, pebbles, bevel lumps, crystals) within 48 m breaks the grid silhouette. |
| Sky | Round soft sun (2.2°), phased moon (2.6°), painted two-band discs, cut-paper clouds, hash stars. |
| Legibility | Law changes are visible from far away: sky sigils, material pulse, forming effect (§12). |

Patterns: `R8` 2D array, 32 layers × 64² with mips, generated at startup from seeded noise (grain, strata, planks, weave, speckle, cracks, scales, veins, bricks, rings, moss, frost, ripples, pores, facets, ash …). Sampled triplanar-by-face at 1 tile/m, trilinear, so never pixel-art.

## 2. Frame layout and passes
Depth: `Depth32Float`, reverse-Z, infinite far. Scene colour: `Rg11b10Ufloat` (needs `RG11B10UFLOAT_RENDERABLE`; else `Rgba16Float`). Camera-relative: shaders use `(section_origin - cam_section)*32 + local - cam_frac`, so precision is constant at any world coordinate.

| # | Pass | Target | Content | GPU ms |
|---|---|---|---|---|
| 0 | CPU prep | — | snapshot interpolate, cull, fill indirect + instance buffers, ≤8 mesh uploads | 1.5 CPU |
| 1 | Shadow | 2×2048² D32 array | cube+detail quads, creature parts (cascade 0 only) | 1.6 |
| 2 | Opaque | HDR + depth | cube quads, detail quads (alpha-test last), creatures, LOD tiles, sky+clouds at far depth | 4.2 |
| 3 | Refraction copy | half-res HDR + linear depth R16F | blit of pass 2 | 0.3 |
| 4 | Water | HDR + depth | water quads, back-to-front by section | 0.8 |
| 5 | Translucent | accum `Rgba16Float` + reveal `R8Unorm` | glass/crystal quads, particles, weather, forming ghosts | 0.8 |
| 6 | Composite | HDR | WBOIT resolve | 0.2 |
| 7 | Bloom | 5-mip chain from half-res | 13-tap down, tent up | 0.7 |
| 8 | Tonemap | swapchain/offscreen `Rgba8UnormSrgb` | exposure, curve, grade LUT 16³, grain 1.5 %, vignette 0.15, FXAA | 0.6 |
| 9 | UI | same | ws-ui draw list | 0.5 |
| | **Total** | | GPU 9.7 + 1.3 slack = 11.0; CPU render thread ≤ 5.0 | |

Each pass has `timestamp_writes` (feature `TIMESTAMP_QUERY`; if absent, CPU encode timers only). Results read back 3 frames late into `PassStats { name, gpu_us, cpu_us, draws, tris }`, EMA 0.1, shown in F3 overlay and written to bench JSON. A pass over budget ×1.25 for 120 frames logs once and feeds the governor (§14).

Graph is a static ordered `[PassDesc; 10]` with `enabled(tier, level)`; no dynamic graph compiler. Resources are created at init/resize only.

## 3. Quad formats (vertex pulling, 12 bytes each)
One storage buffer `array<u32>` holds every quad; no vertex buffers. Draw is non-indexed triangle list: `q = vertex_index / 6u`, `corner = CORNERS[flip][vertex_index % 6u]`, `first_vertex = 6 * quad_offset`.

**CubeQuad** (greedy faces):
| Word | Bits | Field |
|---|---|---|
| w0 | 0–4, 5–9, 10–14 | x, y, z (0..31, min corner in section) |
| w0 | 15–19, 20–24 | w−1, h−1 (1..32 along face U,V) |
| w0 | 25–27 | face: 0 +X, 1 −X, 2 +Y, 3 −Y, 4 +Z, 5 −Z |
| w0 | 28 | flip diagonal; 29–31 spare |
| w1 | 4 × 8 | per corner: sky light 4 bits, block light 4 bits |
| w2 | 0–12 | `MaterialId` (0..8191) |
| w2 | 13–20 | AO, 2 bits × 4 corners (water: 13–24 = 4 × 3-bit corner height, n/8 m) |
| w2 | 21–24 | convex edge flags (U−, U+, V−, V+) |
| w2 | 25–31 | spare |

**DetailQuad** (non-cube shapes, tufts): w0 = origin x,y,z 10 bits each in 1/16 m + AO 2; w1 = edge U as 3 × i6 (1/16 m) + sway 3 + sky 4 + block 4 + flags 3 (two-sided, alpha-test, no-shadow); w2 = edge V 3 × i6 + `MaterialId` 13 + spare 1. Normal = `normalize(cross(U, V))`. Triangles = degenerate quad.

Section lookup without per-draw data: arena granule = 256 quads; `granule_table[q >> 8] -> section_slot (u16)`; `section_table[slot] = { origin: vec3<i32>, fade_t0: f32 }`.

## 4. Meshing (ws-voxel worker, renderer consumes)
Input: 34³ padded copy (ids → `MeshClass` + light). Target ≤ 0.6 ms average per section, hard cap 4 ms.
1. Classify each block via `BlockVisual.mesh_class`: `Empty, Opaque, Cutout, Water, Translucent, Detail`.
2. Per face direction, per 32×32 slice, build a `u64` key: `material | ao8 | light32 | class`. Face exists if neighbour class does not hide it (Opaque hides all; Water hides Water; Translucent hides same material).
3. AO per corner = `3 - (side1 + side2 + corner)`, 0 if both sides solid. Flip when `ao00 + ao11 > ao01 + ao10`. Corner light = rounded mean of the non-opaque cells among the 4 touching that corner in the outward layer.
4. Greedy merge rectangles of equal key (bitmask rows, widen then extend). Edge flag set if every cell on that rectangle edge is convex (no coplanar or outward neighbour face).
5. Emit Detail blocks from `SHAPES[shape_id]` (§8) and tufts for `detail_tufts > 0` on exposed top faces.
6. Flood-fill non-opaque cells → `vis: u16`, 15 bits, one per face pair (cave culling).

Output `SectionMesh { quads: Vec<u32> (pooled), opaque_face_off: [u32; 7], detail: Range, water: Range, translucent: Range, vis: u16, aabb_min/max: [u8; 3] }`. Opaque quads are sorted by face so face groups are contiguous. Light is baked, so a light change dirties the section (ws-voxel owns that).

Limits: worst case 98,304 quads per section (3D checkerboard) = 1.18 MB, allowed; arena pressure evicts farthest sections to LOD.

## 5. GPU memory and draw submission
| Buffer | Size | Notes |
|---|---|---|
| `QuadArena` | 48 MB = 4 M quads | TLSF-style offset allocator, 256-quad granules, one allocation per section. Second arena created on demand (max 2). |
| `granule_table` | 15,625 × u32 | rewritten for touched granules only |
| `section_table` | 4096 × 16 B | slot free-list |
| `material_table` | 8192 × 32 B | rewritten when content changes |
| `indirect` | 4096 × 16 B | per frame |
| `part_instances` | 16,384 × 32 B | per frame |
| `emitters` | 64 × 32 B, `particles` implicit | per frame |
| `lod_arena` | 8 MB | LOD tile vertices |
| `frame_uniforms` | 512 B | per frame |

All created at init. CPU staging = fixed-capacity `Vec`s, `clear()` per frame, zero heap allocation in the frame loop. Mesh uploads: `queue.write_buffer`, ≤ 8 sections and ≤ 2 MB per frame, priority = in-frustum then distance. Fragmentation: if an alloc fails while free ≥ 2× request, compact ≤ 1 MB/frame through a 1 MB scratch buffer (same-buffer copies are not allowed). Total renderer GPU memory budget 140 MB.

Draws: Metal has no native multi-draw and no indirect-count, so culling is **CPU-side** and the list is compacted. Per visible section emit 1–3 runs of face groups: +X visible iff `cam.x > min.x`, −X iff `cam.x < max.x`, same for Y, Z; adjacent visible groups merge into one run. Expected ≤ 700 opaque draws, hard cap 4096. Submit with `multi_draw_indirect` when the adapter exposes it (wgpu loops it on Metal, saving per-call validation), else a plain `draw()` loop. Verify the feature name against wgpu 31 at implementation; both paths must exist and be covered by a test.

Pipelines (all created at launch, async, menu shows first): `cube_opaque, cube_shadow, detail_opaque, detail_shadow, water, cube_translucent, part_opaque, part_shadow, lod, sky, particle, forming, wboit_resolve, bloom_down, bloom_up, tonemap, ui`.

## 6. Culling
1. **Frustum**: 6 planes vs section AABB (tight `aabb_min/max`), camera-relative floats.
2. **Cave BFS**: start at the camera section; step to a neighbour through face `f_out` only if `vis` connects the entry face to `f_out`, the step does not go against the view direction (`dot(step, view_fwd_sign) >= 0` per axis already travelled), and the neighbour passes the frustum. Unloaded sections count as fully connected. ≤ 904 sections, ≤ 0.2 ms.
3. **Entities**: sphere vs frustum, and their section must have been reached by the BFS.
4. **Shadow**: sections intersecting the cascade ortho box; only the 3 face groups facing the sun.
No GPU occlusion queries or Hi-Z.

## 7. LOD terrain to 512 m
Full sections to 192 m. Beyond: heightfield tiles from `SurfaceSummary` (no section generation).
| Ring | Range | Cell | Tile | Verts/tile max |
|---|---|---|---|---|
| LOD1 | 160–320 m | 2 m | 128 m (64² cells) | 12 k |
| LOD2 | 288–512 m | 4 m | 128 m (32² cells) | 4 k |

Tile mesh = greedy top quads + side skirts down to the lower neighbour, 8-byte vertex `{x: u8, z: u8, y: u16, color: rgb565, normal: 3 bits, sky: 4 bits, water: 1 bit}`; colour baked from the material's colour A with the same jitter hash. About 60 tiles alive, built on chunk workers, ≤ 2 uploads/frame. Seams: `column_mask` texture (64×64 `R8`, toroidal, one texel per 32 m column) holds `fade` 0..255; LOD fragments discard where `dither(px) < fade`, sections fade in with the inverse test over 0.4 s using `fade_t0`. No pops, no stitching. Trees/structures in LOD: `SurfaceSummary.canopy` adds a +h bump coloured like leaves. Fog (§9) reaches 85 % at 480 m so the far edge dissolves into the sky.

## 8. Materials from properties, shapes
`BlockVisual` is a **pure function of `Props`** (`visual_from_props`), so runtime-created blocks look like what they do. Content may override any field.
```
BlockVisual { mesh_class, shape: ShapeId, surface: SurfaceClass, color_a, color_b: [u8;3], pattern: u8, contrast: u8,
              emissive: [u8;3], emissive_strength: u8, rough: u8, sway: u8, pulse: u8, detail_tufts: u8, alpha: u8 }
```
| Prop (assumed name) > threshold | Visual |
|---|---|
| `glow` > 10 | `emissive_strength = glow`, HDR up to 8× → bloom; `pulse` 0.3 Hz ±15 % if `alive` > 30 |
| `metal` > 40 | `SurfaceClass::Metal`: sky-LUT reflection along `reflect`, anisotropic streak along U, rough = 100 − metal |
| `crystal` > 40 | `Crystal`: per-cell faceted normal (hash picks 1 of 8 tilts), sharp spec, inner glow; Translucent if `transparent` > 30 |
| `fur` > 30 | `Fur`: wrap lighting 0.5 + rim sheen, tuft DetailQuads on top/side faces, `sway = fur/2` |
| `liquid` > 50 | `Liquid`: Water mesh class, wave + flow animation, tint = colour A, opacity from `transparent` |
| `hot` > 60 | ember pattern scroll, emissive orange floor, heat motes emitter |
| `cold` > 60 | frost pattern overlay, blue rim, breath-fog motes |
| `alive` > 40 | breathing: L ±4 % at 0.3 Hz, phase from cell hash |
| `soft`/`sticky` > 50 | `Goo`: rounded `Lump` shape, spec blob, slow wobble |
| `transparent` > 30 | Translucent class, `alpha = 100 − transparent` |
| `fear` (law-driven modifier) | `sway` direction biased away from the player within 12 m: trees visibly lean away |
`SurfaceClass { Matte, Metal, Crystal, Fur, Liquid, Glow, Goo, Leafy, Ember, Ice }` selects a branch in one fragment shader (uniform branching on a material-table field).

`ShapeId { Cube, SlabLo, SlabHi, Stair, Slope, Pillar, Post, Pane, Layer(1..8), Cross, Tuft, Lump, CrystalCluster, Torch, Blob, Pebbles }`. Each is a static list of ≤ 12 DetailQuads in 1/16 m, rotated by a 2-bit facing; `CrystalCluster`, `Pebbles`, `Tuft` pick 1 of 4 variants by cell hash. Shapes outside 48 m (tufts, pebbles only) are skipped at mesh time via a `detail: bool` mesh request flag.

## 9. Sky, fog, weather
- **Sky LUT** 64×32 lat-long `Rg11b10`, re-rendered every 4th frame from `SkyState`: gradient keyframes by sun elevation (−18°, −6°, 0°, 10°, 90°) × weather blend. Used by sky pass, fog, ambient, metal reflection.
- **Sun/moon**: discs with a two-band soft edge. Moon phase mask, 8 phases. Stars: hash points, density from `SkyState.star_density`, twinkle 2 Hz.
- **Sigils** (law-visible sky): `SkySigil { kind: Halo|Ring|SecondMoon|Aurora|Crack|Glyph, strength, tint, anchor }`, max 4, drawn in the sky shader. A moon religion can literally put a halo on the moon.
- **Clouds**: one plane at y = 220, 2-octave noise threshold = `1 − cloud_cover`, 4 parallax steps for thickness, flat two-tone shading, wind scroll from `SkyState.wind`. Cloud shadow = same noise sampled at ground position in the lighting term (one fetch).
- **Fog**: `f = 1 − exp(−(d·density)²) · exp(−max(0, y_fade))`, colour = sky LUT at view direction. Density: clear 0.0022, rain 0.006, storm 0.012, underwater 0.12 with water tint.
- **Weather**: stateless streak particles in a 32 m camera cylinder (rain 8 k, snow 4 k, ash/petals 2 k), position = `f(id, time)`; killed below `rain_height` (128² `R16` top-solid map around the camera). Wetness 0..1 darkens albedo 15 % and lowers rough where sky light = 15. Lightning: one-frame ambient ×4 flash.

## 10. Water, translucency, shadows
**Water**: vertex wave = 3 summed sines of world xz (amp 3, 2, 1 cm; calm ×0.3, storm ×3). Fragment: refraction = half-res copy sampled with normal·0.02 offset, rejected if the sample is in front; absorption `exp(−depth · (0.35, 0.09, 0.06))`; reflection = sky LUT + sun glint; Fresnel F0 0.02; foam where depth < 0.25 m. Sorted by section only. High tier adds 8-step SSR.
**Translucent** (glass, crystal, particles, ghosts): weighted blended OIT, no sorting. `w = clamp(a · max(1e-2, 3e3 · z_rev³), 1e-2, 3e3)`; accum += `rgb·a·w, a·w`; reveal *= `1 − a`. Known limit: translucents are composited after water, so glass behind a water surface is not water-tinted.
**Cutout** (leaves, tufts): alpha-test in the opaque pass, drawn last, alpha-to-coverage off.
**Shadows**: 2 cascades, 2048² each, texel-snapped. C0 = 0–24 m every frame (creatures cast). C1 = 24–96 m re-rendered only when the quantized sun direction (0.25° steps) changes or a section inside it remeshes, at most every 4th frame. 4-tap PCF with comparison sampler, normal-offset bias 1.5 texels. Beyond 96 m: sky-light + cloud shadow only. Low tier: no maps; entities get a blob shadow quad at `ground_y`.

## 11. Creatures, villagers, player
Everything alive is boxes: `BodyPlan { parts: [Part; ≤24], palette_slots: 6 }`, `Part { parent: u8, pivot, offset, size: [f32;3], taper: f32, round: f32, slot: u8, osc: [Osc; 2], detail: bool, flags }`, `Osc { channel: Limb|Spine|Tail|Wing|Head|Jaw|Ear|Breath, axis, amp, freq_mul, phase }`.
Instance (32 B): `pos: [f32;3]`, `quat: [i16;4]`, `size: [u16;3]` (1/256 m), `color: rgb8`, `light: u8`, `taper: u8`, `flags: u8` (emissive, fur, hurt-flash). One unit cube mesh, bevel faked in the fragment shader by `round`.
Animation is procedural on the render thread (≤ 16 k parts, ≤ 0.3 ms), no keyframes:
- `phase += speed · stride_inv · dt`; limb angle = `amp · gait_gain[gait] · sin(phase + part.phase)`; gaits blend over 0.2 s.
- `Gait { Idle, Walk, Run, Swim, Fly, Sleep, Sit, Attack, Eat, Talk, Flee, Pray, Work, Dead }`.
- Mood is readable at 20 m: fear = crouch 15 % + 12 Hz 1 cm tremble; anger = lean 10° + scale 1.08; joy = bounce; grief = head −25°, slow; awe/pray = head +30°, arms raised.
- Villager face = eye, brow, mouth parts with 8 expression presets; blink every 2–6 s from entity hash. Head yaws to `look_at`, clamped ±70°.
- Squash/stretch on land and hit (render-only spring, not in sim).
Creature plans for created species come from Props via `bodyplan_from_props` (legs 0/2/4/6/8, wings, tail, horns, size, `fur` → tuft flag, `glow` → emissive parts). Player/villager customization: height 0.8–1.2, limb thickness 0.7–1.3, head size, 6 palette colours, 8 hair shapes, 8 hats, 6 face presets, cape/pack/tool attachments from a part library. Held item = that block's shape at 0.3 scale.
LOD: > 48 m drop `detail` parts; > 96 m 3 merged parts at 10 Hz animation; > 160 m one box; > 256 m culled.

## 12. Particles and the forming effect
Stateless GPU particles: `Emitter { origin, t0, seed, kind: u8, count: u16, color, vel, spread }`; vertex shader computes `p = origin + v·t + ½g·t²`, clamps at emit floor. Max 64 emitters × 256 = 16,384 quads; oldest emitter evicted. `Kind { Dust, Chip, Spark, Ember, Leaf, Drip, Splash, Smoke, Mote, Heart, Rune, Bubble, Snowpuff, Feather, Glint, Ring }`. `Chip` takes the broken block's colours. Spark/Ember/Mote are additive: drawn after the WBOIT resolve in pass 6 with blend `One, One`, depth test on, depth write off.

**Forming** (any pending creation, AI or fallback, looks identical):
| State | Trigger | Visual |
|---|---|---|
| `Gathering` | `FormingState` appears | Motes spiral inward to the AABB, rate ∝ progress; ghost lattice of the AABB with noise dissolve. Progress `p = 0.9 · (1 − exp(−t / 2.5 s))`. Low hum hook for audio. |
| `Resolving` | `resolved_tick` set | 0.4 s: block cells appear bottom-up in cell-hash order; creature parts fly in one by one (0.15 s each, index order) and snap with a squash; law = ring wave across the sky from the cause position + 1.5 s fog tint. |
| `Done` | +0.4 s | `Ring` + `Glint` burst, one-frame bloom kick ×1.5. |
| `Fizzled` | `failed` | lattice collapses inward, grey `Dust`. |
Render-only, driven by tick numbers from the snapshot, so replays look the same.

## 13. Lighting formula (opaque fragment)
```
albedo = mix(A, B, pattern*contrast) * jitter(cell) * (1 - 0.15*wet)
sky    = pow(sky_l/15, 1.5);  blk = pow(blk_l/15, 2.0) * 1.6
sun    = sun_color * max(dot(n,L),0) * shadow * cloud_shadow * sky
amb    = mix(bounce, sky_ambient, n.y*0.5+0.5) * sky * aoTint + night_floor
color  = albedo * (sun + amb + block_color*blk*aoTint) + emissive;  color = mix(color, fog_color, fog)
```
Tonemap: exposure auto (EMA of log-average from bloom mip 4, range −2..+2 EV, 1.5 s adapt), curve = Hable-style shoulder with 20 % highlight desaturation, grade LUT built in code (warm highs, cool lows).

## 14. Quality tiers and thermal governor
| Setting | Low | Medium (bench reference) | High |
|---|---|---|---|
| Render scale | 0.75 | 1.0 | 1.0 |
| Full detail / LOD | 8 chunks / 320 m | 12 / 512 m | 12 / 512 m |
| Shadows | blob only | C0 + C1 2048² | same + 3×3 PCF |
| Detail geometry | 24 m | 48 m | 64 m |
| Water | no refraction, flat tint | refraction + foam | + SSR |
| Clouds | 1 step | 4 steps | 8 steps |
| Bloom / AA | off / FXAA | on / FXAA | on / FXAA (MSAA 4× opaque is a later stretch) |
| Particles / parts cap | 4 k / 6 k | 16 k / 16 k | 16 k / 16 k |

Governor level `L` 0..8 on top of the tier: L1–L4 render scale 0.9/0.8/0.7/0.6 (bilinear upscale + light sharpen in tonemap), L5 C1 off, L6 detail distance ÷2 and particles ÷2, L7 LOD to 320 m, L8 view 8 chunks + 30 fps cap.
- Step down: frame p95 over 120 frames > 15.5 ms for 2 s. Step up: p95 < 12 ms for 10 s. One step at a time.
- `NSProcessInfo.thermalState`: Fair → L ≥ 2, Serious → L ≥ 4, Critical → L = 8. Battery mode: 30 fps cap and L ≥ 3.
- Unfocused: 10 fps. Occluded/minimized: no render, sim continues. Home-screen background world: Low tier, 30 fps, slow orbit.
- FPS cap default 60 via present mode `Fifo`; uncapped is opt-in. Governor is off in bench and capture modes.

## 15. Offscreen and bot path
`RenderTarget { Surface, Offscreen { w, h } }`. Headless: adapter with `compatible_surface: None`, same graph, pass 8 writes an `Rgba8UnormSrgb` texture → `copy_texture_to_buffer` (rows padded to 256 B) → PNG.
- `Renderer::capture(&RenderSnapshot, &Camera, CaptureOpts { w, h, tier, layers }) -> Capture { rgba, ids?, depth? }`.
- Deterministic clock: `RenderClock::Fixed { tick, alpha: 0 }` → shader time = `tick / 20`, governor off, exposure fixed at 0 EV, all streaming waited for (`flush_uploads()` blocks until no section is pending).
- `layers.ids`: extra `R32Uint` target in pass 2 writing `kind(2 bits) | id(30 bits)` (material or entity). `Capture::id_histogram()` lets bots assert "a wolf is on screen" or "glowing block covers > 1 % of pixels" without vision.
- World thumbnail = 480×270 capture at Low. CLI: `worldshaper bot --screenshot out.png --ids out.ids`.
Same-machine runs must produce identical bytes; across GPUs tests use tolerances.

## Interfaces (assumed)
- **ws-sim → render** `RenderSnapshot { tick, prev/curr entities: [EntityView { id, plan: BodyPlanId, palette: [u32;6], pos, yaw, look_at, gait, speed, mood: Mood, mood_strength: u8, flags, ground_y, scale }], sky: SkyState, forming: [FormingState], emitters_new: [Emitter], camera_hint }`; `SkyState { time_of_day, sun_dir, moon_phase, moon_scale, sun_tint, moon_tint, sky_hue_shift, star_density, cloud_cover, wind, weather: Clear|Rain|Snow|Storm|Ash, weather_strength, wetness, sigils: [SkySigil;4] }`; `FormingState { id, kind: Block|Creature|Law|Spell|Structure, pos, aabb, started_tick, resolved_tick: Option, failed }`.
- **ws-voxel → render** `MeshResult { section: SectionPos, version: u32, mesh: SectionMesh }` over a crossbeam channel, plus `SectionRemoved`. Renderer sends `MeshRequest { section, detail: bool }` priorities and returns `Vec<u32>` buffers to the pool. Light changes re-emit meshes.
- **ws-gen/ws-voxel → render** `SurfaceSummary { col: ColumnPos, height: [u8; 16×16] (2 m cells), material: [MaterialId; 256], water: bitset, canopy: [u8; 256] }`, updated when an edited column is saved; `rain_height` map.
- **ws-content/ws-types** `Props` names used above (`glow, metal, crystal, fur, liquid, hot, cold, alive, soft, sticky, transparent`); `visual_from_props` and `bodyplan_from_props` live in ws-content, pure and deterministic; `MaterialId` = dense index ≤ 8191 assigned per world (block id → material id table).
- **ws-ui → render** `UiDrawList { verts, indices, clips, atlas }` drawn in pass 9; ws-ui receives `PassStats` for the overlay.
- **ws-app** owns the window, calls `Renderer::frame(&snapshot_pair, alpha, &camera, &settings)`; `GraphicsSettings { tier, fps_cap, battery_mode, render_scale_override }`.

## Open conflicts
1. Baked per-corner light means every light change remeshes; if ws-voxel plans dynamic light without remesh, the quad format must change (light volume texture instead, +38 MB).
2. `MaterialId` cap 8191 vs 4096 + 2048 block ids: fits only if one material per block; blocks with per-state visuals (growth stages) need a shared budget in `limits`.
3. Prop names and thresholds here are guesses until the props design lands; `fear`-style law modifiers need a route into `BlockVisual` (per-material table rewrite on law change).
4. `SurfaceSummary` requires ws-gen to produce surface heights without full section generation, and ws-save to update it for edited far columns.
5. Section size 32 with 8-section columns gives ~904 section slots at 12 chunks; a larger view distance setting breaks the 48 MB arena assumption.
6. `png` encoder and `objc2` (thermal state) are extra dependencies not in DECISIONS §6.
7. Glass behind water is untinted (WBOIT after water); acceptable unless builds with aquariums become common.
8. `multi_draw_indirect` naming/availability in wgpu 31 is unverified here.

## Tests
1. **Quad round-trip**: pack/unpack 1 M random CubeQuads and DetailQuads; all fields equal. WGSL decode checked against the Rust decode on a 64-quad offscreen render (id layer).
2. **Greedy correctness**: for 200 random sections, rasterize quads back to face cells; equals the naive face set exactly; AO and light per corner equal the naive mesher. Flat 32×32 floor → 1 quad; checkerboard → 98,304.
3. **Arena**: 100 k random alloc/free cycles never overlap, granule table always maps to the owning slot, compaction restores ≥ 95 % contiguous free space.
4. **Culling**: sealed stone box around the camera → 0 draws outside the box sections; opening one block raises the draw count; frustum result equals brute-force AABB test on 10 k random sections.
5. **Determinism**: two `capture()` calls of the Classic valley at tick 1200 with `RenderClock::Fixed` give identical PNG bytes; a different tick gives different bytes.
6. **Id layer**: spawn one wolf 10 m ahead → histogram contains its entity id with > 200 px; place a `glow` 80 block → its material id present and mean luminance of its pixels > 1.0 pre-tonemap.
7. **LOD seam**: capture from 150 m altitude looking at the horizon; no pixel has depth = far within the terrain silhouette (no holes) during and after section fade-in.
8. **Budget**: bench flythrough (60 s, Medium, 1080p offscreen) writes `PassStats`; fails if any pass EMA > budget × 1.25, p99 frame > 20 ms, draws > 4096, or any frame-loop heap allocation is counted by the debug allocator.
9. **Governor**: feed synthetic 22 ms frames → level rises one step per 2 s to L8; feed 10 ms → returns to L0; thermal `Serious` clamps L ≥ 4.
10. **Forming**: a `FormingState` with no `resolved_tick` for 30 s keeps progress ≤ 0.9; setting it produces the `Ring` emitter within 0.4 s + 1 tick; `failed` produces `Dust` and no flash.
