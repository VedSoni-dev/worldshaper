# UI materials: the draw contract for art direction v2 (docs/ART_UI.md)

For: the ws-render UI pass (implements these in WGSL), the home screens (use them through `Ui`), entities.rs (speech scraps).
Types: `crates/ws-ui/src/draw.rs`. **Reference implementation, pixel by pixel, in Rust: `crates/ws-ui/src/soft.rs`** (`ws_ui::soft`). Where this text and `soft.rs` differ, `soft.rs` wins: port its functions. Pictures of every primitive: `scripts/cargo-lock.sh run --release -p ws-ui --example shots -- <dir> 2 materials`.

Everything already in `Draw` (Box, Shadow, Glass, Glyph, Icon, Image, Person) is unchanged and still used by the Plain accessibility style (v1). Seven variants are new. No bitmaps, no extra textures: only the R8 glyph atlas and noise.

## Common rules
- Units are canvas pt; multiply by `DrawList::scale` for px. Colours are straight-alpha sRGB8, blended in sRGB like the rest of the UI.
- **Light comes from the upper left**: `L = normalize(-0.5, -0.8)` (pointing at the light, y down). Every material is lit by it. Shadows fall to the lower right.
- Every item has a `clip` rect in canvas space (not transformed).
- `Transform { m }`: affine for all following items until the next `Transform`; identity at list start and after `Transform { m: IDENTITY }`. `x' = m0 x + m2 y + m4`, `y' = m1 x + m3 y + m5`. Applies to the old variants too (transform the four corners; evaluate shapes in local space). ws-ui uses it for the book lying at an angle, hanging boards, shaking scraps. Scale in `m` is always uniform or 1.
- `rot` on `Sheet`, `Blot`, `Mark`: clockwise radians about the centre of `r`, applied before the current `Transform`.
- Noise: `hash(ivec2, seed) -> 0..1` (any good integer hash), `vnoise(p)` = bilinear value noise with smoothstep, `fbm(p)` = 4 octaves, gain 0.5, lacunarity 2. Noise is evaluated in the item's **local pt space** plus an offset from `seed`, so materials do not swim when an item moves or rotates.
- Budgets ws-ui keeps: at most 6000 items a frame, at most `INK_FRAME_CURVES` (6000) `Ink` items, HUD under 700 items. No item needs more than one quad except `Sheet` (one quad, enlarged by `lift * 2 + thick + 8` pt for shadow and edge).

## Sheet: a slab of material
`Sheet { r, rot, radius, stuff, edge, sides, seed, tint, lift, thick, curl, clip }`

Per pixel, with `p` = position relative to the centre of `r` in local pt, `h` = half size:
1. **Shape** `d0 = sdRoundBox(p, h, radius)`; `d = d0 + edge_offset(edge, p, h, sides, seed)` (table below). Coverage `a = saturate(0.5 - d * scale)`, softened for Deckle.
2. **Shadow** (drawn first, under everything): the same shape shifted by `(0.4 lift + 0.45 thick, 0.8 lift + thick)`, blurred by `1 + 0.9 lift` pt, colour `0x1A120A` at 30% (40% when `lift > 6`). No shadow when `lift == 0 && thick == 0`.
3. **Side** (when `thick > 0`): the shape shifted by `(0.45 thick, thick)`, minus the top face, in the side colour: Paper = albedo x 0.86 with page lines (period 1.1 pt across the shift direction, 10% darker); others = albedo x 0.6.
4. **Top face**: `albedo(stuff, p, seed) * tint.rgb`, then
   - bevel: `n = normalize(grad d0)`, `k = saturate(1 + d / bevel)`, `rgb *= 1 + gain * dot(n, L) * k^2`;
   - `curl`: `rgb *= 1 + 0.06 curl (2 fbm(p * 0.012) - 1)`; the lower right corner lifts: a light band then a shade where `(p.x / h.x + p.y / h.y)` passes `2 - 0.5 curl` (gain 0.10 curl), and the shadow there is drawn as if `lift` were 4 curl larger;
   - Paper only: one faint fold, a vertical line at `x = (hash(seed) - 0.5) * 0.6 h.x`, 5% darker in a 1.2 pt gaussian with a 3% lighter flank on the lit side.
5. Output alpha = `a * tint.a`.

| Stuff | Base | Texture (local pt) | Bevel pt / gain |
|---|---|---|---|
| Paper | `0xEFE6D2` | fibre: `1 + 0.035 (2 n - 1)`, `n = 0.5 fbm(p * 0.9) + 0.5 vnoise(p.x * 0.15, p.y * 2.2)`; mottle +-3% from `fbm(p * 0.03)`; dark specks where `hash(floor(p * 0.7)) > 0.985` (6%) | 0.7 / 0.10 |
| Leather | `0x5A2E22` | pores: cellular `f1(p * 0.55) < 0.18` darkens 18%; creases +-10% from ridged `fbm(p * 0.05)`; worn: within 14 pt of a corner or 3 pt of an edge, mix toward `0x9A6A4E` by up to 35% x noise | 2.4 / 0.30 |
| Canvas | `0xCDBE9C` | weave `0.90 + 0.14 (0.5 + 0.5 sin(pi p.x / 0.8) sin(pi p.y / 0.8))`; slubs +-5% from `vnoise(p.x * 0.08, p.y * 1.5)` | 1.6 / 0.16 |
| Wood | `0xB58D5C` | grain along x: `g = fbm(p.x * 0.02, p.y * 0.6)`, `0.92 + 0.08 sin((p.y + 8 g) * 0.9)`; fine tool marks: 2% diagonal lines every 9 pt; long plank mottle +-5% | 1.6 / 0.22 |
| Stone | `0x5B6166` | slate layers +-8% `fbm(p * 0.08)`; speckle +-5% `vnoise(p * 1.7)`; a few thin lighter cleavage streaks along x | 2.2 / 0.28 |
| Hide | `0xD9C49A` | blotches toward `0xC2A878` by `fbm(p * 0.02)`; 12% darker within 20 pt of the edge; fine pores 3% | 1.0 / 0.12 |
| Brass | `0xB8923A` | brushed along x: +-10% `vnoise(p.x * 0.05, p.y * 3)`; a bright band on the upper left third | 1.4 / 0.50 |
| Cloth | `0xFFFFFF` (the tint is the colour) | satin: `0.85 + 0.25 sin^2(pi (p.x / (2 h.x) + 0.5))`; ribs 3% every 0.8 pt along y | 0.8 / 0.14 |

| Edge | `edge_offset` on the sides in `sides` (`u` = p.x on top/bottom, p.y on left/right) |
|---|---|
| Straight | 0 |
| Deckle | `1.2 (2 fbm(p * 0.35) - 1)`; coverage softened over 1 pt; alpha dithered by fibre noise in the last 1.5 pt |
| Torn | `2.6 (2 fbm(p * 0.22) - 1) + 0.8 (2 vnoise(p * 1.3) - 1)`; within 2.2 pt inside the edge the albedo mixes 55% toward `0xFBF7EC` (the torn core) |
| Jagged | teeth: `4.5 (2 |fract(u * 0.09 + vnoise(u * 0.05)) - 0.5| - 0.5) + 1.5 (2 vnoise(u * 0.6) - 1)`; core as Torn |
| Stitched | straight; a row of stitches 4.5 pt inside: dashes 4 pt, gaps 3 pt, thread 1.3 pt wide, colour `0xE9DFC8` (on light stuff `0x6B5238`), each dash lit on the upper left and with a 0.5 pt shadow; a dark hole dot at each dash end |
| Chipped | angular bites: `max(0, 12 (vnoise(u * 0.11) - 0.62))`, and the bevel is doubled |
| Notched | on the bottom side only: a V cut, depth `0.6 w`, removed where `p.y > h.y - 0.6 w (1 - |p.x| / h.x)` |
| Dotted | half-round bites, radius 1.1 pt, every 4.5 pt along the side |

## Ink: one curve of a stroke
`Ink { a, c, b, width, color, kind, seed, u, ends, clip }`: quadratic Bezier `a -> b` with control `c`. Use the closed-form distance to a quadratic (Inigo Quilez's `sdBezier`); when `|a - 2c + b| < 0.01` treat it as the segment `a b`. `t` along the curve gives `s = u + t * length` (pt along the whole stroke), so the texture is continuous over the pieces of one stroke. `ends` bit 0: the stroke starts at `a`; bit 1: it ends at `b`. Ends are round; joins between pieces are simply overlapping round ends.

Half width `w = 0.5 width * (0.82 + 0.30 vnoise(s * 0.18))`, coverage `saturate(0.5 - (dist - w) * scale)`.
| Kind | Look |
|---|---|
| Ink | alpha `x (0.86 + 0.14 vnoise(s * 0.5))`; within `1.5 width` of a true end: width x 1.15 and alpha x 1.1 (pooling) |
| Pencil | width x 0.8, alpha x 0.55, coverage x `step(0.35, vnoise(p * 2.2))` (paper tooth); no pooling |
| Wet | Ink, plus a halo: the stroke at 2.5 x width, alpha x 0.25, soft; plus runs: in every 6 pt cell of `s` where `hash > 0.8`, a line straight down of length 4..10 x width, alpha fading to 0 |
| Crayon | coverage x `smoothstep(0.25, 0.6, vnoise(p * 1.4))`; rough edge +-0.2 width |
| Thread | a round cord: across the stroke, lit toward the upper left (+25%) and shaded on the other side (-25%); twist: +-12% stripes with period `1.6 width` slanted 45 degrees along `s`; a soft shadow offset `(0.4, 0.7) pt`, alpha 0.35 |
| Stitch | Thread cut into dashes of `3.2 width` with gaps of `2.2 width` along `s`; a dark dot (radius `0.45 width`, alpha 0.5) under each dash end |
| Gold | Ink in the given colour, lightened up to 45% where `vnoise(s * 0.9) > 0.6` |
| Carve | a groove: the colour, 20% darker along its upper left inner edge, and a 0.5 pt lip lightened 30% just outside the lower right edge |

## Blot, Seal, Mark, Vignette
- `Blot { r, rot, color, soft, seed, add }`: ellipse of `r`. `q = length(p / h)`, edge wobble `q += 0.18 (2 fbm(p * 0.08) - 1)`; alpha `= color.a * (1 - smoothstep(1 - soft, 1, q))`; density +-15% `fbm(p * 0.2)`; when `soft < 0.3` a tide line: 20% darker in the last 8% before the edge. `add`: add `color.rgb * alpha` instead of blending (a crack of light, a candle).
- `Seal { c, radius, color, seed, press }`: wax. Outline radius `R (1 + 0.08 (2 fbm(angle * 2.2) - 1))` with one or two drips (`+0.12 R` lobes at seeded angles). Height field: rim torus between `0.72 R` and `R`; inside it a flat face lower by `press`, domed when `press = 0`. Shade `0.75 + 0.35 dot(normal, L)`, a small specular spot on the upper left of the rim, 1.5 pt shadow. The emblem on a seal is drawn by ws-ui as `Ink` of kind `Carve` on top.
- `Mark { r, rot, uv, color }`: `Glyph` rotated about the centre of `r`. Sample linear.
- `Vignette { r, color, inner, outer }`: `q = length((p - centre) / half)`; alpha `= color.a * smoothstep(inner, outer, q)`.

## Text
Themed text is set with embedded OFL fonts rasterised by fontdue into the same kind of R8 atlas (`UiOutput::atlas`); nothing changes for the renderer except that the atlas content differs between the themed and the Plain style (a style switch marks all rows dirty). Hand-written and mood text arrives as `Mark`s with per-glyph offsets and turns; carved text as two offset copies.

## Using it from `Ui` (home screens)
```rust
ui.stuff(r, Stuff::Paper).edge(Edge::Deckle).lift(3.0).seed(7).draw();        // builder; also .rot .radius .sides .tint .thick .curl
let pen = Pen::ink(1.4).seed(3);                                               // also Pen::pencil, Pen::new(kind, width, color), .wobble .progress .color
ui.stroke_path(&pen, &[[x, y], ..]);  stroke_loop  stroke_poly(.., closed)  stroke_line(a, b)  stroke_circle  stroke_ellipse  stroke_rect  hatch(&pen, poly, spacing, angle)
ui.blot(r, color, soft, seed);  ui.light(..);  ui.seal(c, radius, color, seed, press);  ui.vignette(color, inner, outer);
ui.with_transform(m, |ui| ..);  ui.with_rot(angle, pivot, |ui| ..);              // hit testing follows
ui.write(x, y, text, Typeface::Fell, size, color) -> width;  write_in  write_wrap    // the valley's faces at any size
ui.hand(x, y, text, Typeface::Hand, size, color, mess, seed) -> width;              // handwriting: letters off the line
ui.sketch(r, &Sketch::of_thing(thing, &reg), &pen);  Sketch::of_words(text, &reg)  // procedural ink drawing: creature, block, tree, moon...
ui.style() -> UiStyle::{Valley, Plain};  ui.set_style(..)
```
Every v1 widget keeps its name and behaviour and draws itself as an object in the Valley style (button = stamped paper tag, toggle = wooden peg, slider = bead on a cord, choice = stamped word with an ink ring, text field = ruled line, scroll = ribbon, focus = an ink ring drawn by hand). `Material::{Thin, Regular, Thick, Paper}` surfaces become paper sheets, so a screen that has not been redesigned yet is at least in the same world.

## Speech scraps (entities.rs)
```rust
pub struct Scrap<'a> { pub text: &'a str, pub mood: Mood, /** 0..1 of the words written so far */ pub progress: f32, /** metres to the listener */ pub distance: f32, pub seed: u32, pub kind: ScrapKind, /** seconds since it appeared */ pub age: f32 }
pub enum ScrapKind { Said, Overheard, Child, Spell }
impl Scribe { pub fn speech_scrap(&mut self, s: &Scrap, mouth: [f32; 2], canvas: [f32; 2], out: &mut Vec<Draw>) -> Rect }
```
`Scribe` is the embedded-font engine (`ws_ui::Scribe`): it owns its own R8 atlas (`scribe.atlas()`, `scribe.take_dirty()`, `scribe.begin(px_per_pt)` once a frame), so ws-render keeps one for the world (its "atlas 1") exactly as it keeps a `Fonts` today. `mouth` = the speaker's mouth on the canvas; the scrap places itself up and to the side, keeps inside `canvas`, and returns its rect. All of the mood rules of ART_UI.md are inside: torn strip, sharp-torn and shaking once, wavering, damp and running, bouncing baseline, deep blue paper with gold ink, letters that settle, crayon, scribble that resolves with distance (legible within 6 m, pure scribble beyond 14 m), smaller with a dotted edge when overheard, a torn sliver toward the mouth.

## Notes from building the screens
- Large `Blot`s (a bloom over the whole view, an eyelid, shade under the spell ring) are drawn two or three times with different seeds: one blot is 85% dense with grain, which reads as static when it is the size of the screen.
- Focus under a `Transform` uses the widget's own size about its turned centre (`Ui::nav_rect`), not the bounding box, so rows on a tilted page do not overlap for the direction keys.
- `Ui::carve` and text over the world are cut to the canvas width; a scrap cuts a word that would leave its paper (hostile text stays one scrap: under 600 items).
- `Scribe::speech_scrap` allocates nothing after the first call with a warm `Vec`; the tail sliver is a `Notched` sheet whose long axis points from the paper to the mouth (`rot = atan2(-d.x, d.y)`).

