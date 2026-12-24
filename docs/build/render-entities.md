# ws-render: creatures, people, things, particles, forming, icons, UI pass

Owner files: `entities.rs` + `entities/{body,person,items}.rs`, `particles.rs`, `forming.rs`, `icons.rs`, `ui_pass.rs`, `hook_list.rs`,
`part.wgsl`, `particle.wgsl`, `forming.wgsl`, `ui.wgsl`, `examples/lineup.rs`.

## Look at it
`scripts/cargo-lock.sh run --release -p ws-render --example lineup -- <out dir>` writes PNGs of every species (standing and acting),
12 villagers, the first-person hand, every fx key, forming + law ripple, a UI sheet, the icon sheet of the whole registry, and one frame
through the real `Renderer` (`ingame.png`). It ends with CPU timings. Run it after touching any model.

## How it plugs in
`hook_list.rs` installs one `Pass` ("extras") that owns everything, because the pieces feed each other.
| Stage | Draws |
|---|---|
| `Shadow(0)` | all parts, low mesh, when `quality.shadows` |
| `Opaque` | parts, blob shadows (only when shadows are off), first-person hand (own view, depth squeezed into the nearest tenth) |
| `Translucent` | forming ghosts, particles (premultiplied; additive ones write alpha 0) |
| `Ui` | speech bubbles, then the `DrawList` |
`prepare` order: forming -> particles -> entities -> hand -> bubbles -> UI list -> icon and preview renders (offscreen, into `enc`).
`RenderEvent`: `Fx` -> particles (an fx `fizzle` within reach of a forming site cancels that site instead), `Forming`, `Ripple`, `Bubble`.
Every module is also usable alone with its own device (that is what the example does): `PartGpu`, `ParticleGpu`, `FormingGpu`, `UiPass`, `IconAtlas`.

## Parts
Everything alive, held, dropped or thrown is instanced rounded boxes: `PartInst` 64 bytes, one mesh (56 verts; 108 triangles smooth, 44 low),
models built in immediate mode with `Builder` (`b.at(offset, rotation, |b| ..)`, `b.put(bx(centre, size, colour).r(round).tp(taper, axis))`). No allocation.
- Faces are SDF decals on thin boxes (`dc(..)`, shapes `SH_EYE`, `SH_EYE_IRIS`, `SH_ARC`, `SH_MOUTH`, `SH_BLUSH`...), alpha-blended over the head, so they are smooth without MSAA.
- Patterns (`Look::pattern`) are procedural in the part's own frame; `Look::contrast` is their strength. Block items use these, not the terrain material table.
- Conventions: models face +Z, Y up. `yaw_quat` / `yaw_forward`: yaw 0 looks -Z, positive turns to +X (same as `Camera`).
- LOD by distance / scale: `< detail` (from quality, 8..96 m) full; `< 96` no decals or fine parts; `< 160` no small parts; `< 256` one box; beyond culled.
- Cap `MAX_PARTS` 16,384 (6000 at quality step >= 4); when full, later entities are dropped.

## Reading `BodyDef` (content authors)
`*_pct`: 100 = the plan's default. `ears`: 0 none, 1 small, 2 pointed, 3 big, 4+ long. `eyes`: count, 0 blind, 1 cyclops, 3+ adds small extra eyes.
`horns`: 1 nose horn, 2-3 a curved pair, 4+ antlers (horns/2 tines a side); a stocky quadruped (`neck_pct <= 45`) wears a pair as tusks; on bugs they are feathered antennae.
`mane` = ruff or wool lumps (also automatic for fur patterns with `girth_pct >= 140`); `shell` = dome; `spikes` = back row; `wings` fold along the body and open with `Anim::Fly`.
`Glow` prop lights glow parts (bug lantern, wisp, eyes with `glow_eyes`). Blush appears when `Aggressive < 45` and `Dread < 30`.
`EntView::scale` sizes the whole animal; plans are about 1 m long at scale 1 (Giant 2.6 m tall).

## Animation (render-only)
Per-entity state in `Entities` (gait phase, anim weights blended over ~0.2 s, blink timer, squash spring, mood strength). Every `Anim` has a pose in every plan.
Mood tells at the root: fear = crouch + 12 Hz tremble, anger = lean + 8 % bigger, joy = bounce, sorrow = head down, awe = head up, curiosity = head tilt.
`face(&Pose)` gives one expression for people and creatures (lids, brow tilt, smile, mouth open, happy / sleeping eye arcs).
Hurt: `EntView::hurt < 6` flashes and kicks the squash spring. New entities fade in over 0.25 s; one that appears within 4 m of a creature forming site assembles part by part.

## People
`person::person(b, &Appearance, &Pose, held, registry)`: 8 faces, 9 hair, 5 beards, 8 outfits, 9 hats, 4 cloaks; names in `person::*_NAMES`, counts in `person::FACES` etc.
Any index is taken modulo its count. `height_pct` 70..130, `build_pct` 65..140. Villagers hold `EntView::thing` when its key is set.
The player's look comes from `entities::set_player_look(&AppSettings.profile.look)` (process-wide); default `Appearance::default()`.

## Things
`items::thing(b, registry, Thing, Sil, seed)`: blocks in their `Shape` with look colours, items by silhouette (`ItemDef::icon` key, else item key, else role / tool / slot:
43 silhouettes, list in `items::NAMES`), creatures, spells (orb + rune), buildings (little house). One model serves icon, hand, ground and projectile.

## Particles
CPU pool of 16,384, no allocation, `Particles::fx(at, key, colour, n)`. Recipes for every SPEC fx key in `particles::recipe`; unknown keys fall back by prefix, then to `dust`.
Recipe colour 0 = the event colour. 16 SDF shapes. To add an fx: one match arm of `Burst { .. }` lines.

## Forming and law ripple
`Forming::start(at, size, kind, ticks, colour, now)`: gathering progress `0.9 * (1 - exp(-t / (dur / 2.3)))` with inward motes and a lattice ghost, 0.4 s resolve (cells fill bottom-up), then ring + glints + flash.
`Forming::ripple`: thin ground rings to ~20 m, a light pillar, rising runes (the terrain pulse is the lead's `G.ripple`). `Forming::progress()` and `Forming::done` are the audio hooks.

## Icons and previews
`IconAtlas`: 625 cells of 80 px, 4x MSAA, premultiplied; `uv(thing)` returns None on the first frame and queues it; 12 icons per frame; redrawn after `Renderer::registry`; least recently used cell is reused when full.
Models are auto-fitted to the cell. `Previews`: up to 8 `Draw::Person` per frame, 320x512 each, redrawn every frame.

## UI pass
One pipeline, 80-byte instances, clip in the shader: the whole interface is one draw call plus one per run of a different image.
Superellipse corners (n = 5), circular when the radius equals half the size. Dark tints are thickened to compensate for linear-light blending.
Speech bubbles are drawn here with their own `ws_ui::Fonts` (atlas 1), under the HUD, kept 2.2 s + 0.06 s per character (max 8 s); `"..."` shows thinking dots.

## Measured (Mac mini M6, release)
| What | Result |
|---|---|
| `Entities::build`, 600 creatures + 64 villagers (hits the 16,384 part cap) | 0.36 ms per frame |
| Particles, 16,124 live: update + build | 0.26 ms per frame |
| Icon render | 478 icons in 25 ms (0.05 ms each) |
| In the real frame (14 entities, bubble, HUD, forming) | shadow 0.12, opaque 0.11, translucent 0.23 ms GPU for the whole stage |

## Known gaps
- Entities do not sample the shadow map or voxel light: sky light is `1 - 0.9 * in_cave` for all of them (`EntView` has no light). They cast into cascade 0.
- Block items and falling blocks use part patterns, not `material_surface`, so their grain differs slightly from the placed block.
- Head yaw follows turning speed; there is no `look_at` in `EntView`.
- Translucent particles are not sorted against each other. Law ripple rings are flat: on steep ground they cut into the slope.
- More than 625 distinct icons in one frame, or more than 8 person previews, are skipped that frame.
