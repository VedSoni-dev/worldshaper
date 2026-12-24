# ws-ui: the `Ui` kit and the in-game interface

Lead files: `lib.rs draw.rs text.rs icons.rs widgets.rs controls.rs game.rs game_bench.rs game_book.rs game_menus.rs demo.rs`, `examples/shots.rs`, `tests/game_ui.rs`.
Home screens (`home*.rs`) are built on this kit by another agent: see `home.md`. `text_portable.rs` (fontdue, Windows) mirrors the public surface of `text.rs`: see `windows.md`; a change to `Fonts`, `Metrics`, `TextStyle` or `Painter` must be made in both.
Everything is re-exported from the crate root: `use ws_ui::*;`.

## Look at it
`scripts/cargo-lock.sh run --release -p ws-ui --example shots -- <out dir> 2 [name filter]` draws 23 png: every HUD state, every overlay, high contrast, and a sheet with every control. It uses a CPU rasteriser that implements `Draw` the way ws-render must, a painted backdrop (day, night, near-white) and the demo world in `demo.rs`. Change a screen, run it, open the png.

## Frame (ws-app)
```rust
let mut ui = Ui::new();  let mut g = GameUi::new();      // once
g.set_registry(arc_registry);                             // on RenderEvent::Registry (also handled by g.event)
g.event(&render_event);                                   // Toast -> law banner (entry != 0) or whisper; Bubble, Sound -> captions; Forming; Died; Saved
g.set_view(yaw, pitch);                                   // radians, 0 = north (-z), clockwise: compass, map, caption arrows
ui.begin_frame(&input, &A11y::from_settings(&app));
let actions = g.frame(&mut ui, &snap, &app);             // Vec<UiAction>; empty Vec = no allocation
let out = ui.end_frame();                                 // UiOutput { draw, atlas, wants_pointer, wants_keys, cursor, announce, copy }
```
- `UiInput.size` and `.mouse` are **window points**, `.scale` the backing factor. `Ui` picks the interface scale (ui.md section 1) and works in **canvas pt**; 1280x720 window = 1280x720 canvas, never under 1024x576.
- Keys: send every press as `UiKey`. Game bindings arrive as `UiKey::Action(a)`; `GameUi` opens and closes overlays itself (Inventory, Fuse, Describe, History, Map, Talk, Pause, HideUi) and ignores them while `ui.typing()`. Pasted text goes in `UiInput.text` together with `UiKey::Paste`. `out.copy` is text to put on the clipboard.
- `g.overlay()`, `g.wants_cursor()` (free the pointer), `g.pauses_sim()` (Pause, Options, Settings, Map), `g.open(Overlay::..)`, `g.close()`.
- Talk opens by itself when `HudView::talk` becomes `Some` and closes when it becomes `None`. Death opens on `PlayerView::dead` or `RenderEvent::Died`.
- Describe word highlighting: call `g.set_describe_words(text, made.words)` with the result of `ws_create::describe` when you have it; until then the interface marks the words it knows (property names, registry names and tags, a short vocabulary).
- Map: `g.set_map_image(Some((image_id, [x, z], metres_across)))` puts a top-down picture under the marks; without it the map is paper with a grid.
- Emitted: `UiAction::Command(MoveStack | DropSlot | Equip | Eat | Craft | Fuse | Describe | CrateMove | Say | Give | Trade | Cast | LearnSpell | LawStatus | SetOptions | Respawn)`, `Resume`, `SaveAndQuit`, `ForkWorld`, `ExportWorld`, `Settings`, `SaveCreation`, `Sound`.

## Draw contract (ws-render)
- `DrawList.items` in painter's order; `scale` = device px per canvas pt; all rects are canvas pt; every item has a `clip`.
- `Box`: `fill` -> `fill2` is a vertical gradient (equal = flat); `border` is drawn inside the rect; `radius` is already clamped.
- `Glyph`: `uv = [x, y, w, h]` texels of the R8 atlas (`out.atlas`, `ATLAS` square). Text and the vector icons of ws-ui both arrive like this. The quad is 1:1 with device pixels except while a sheet scales in, so sample linear, no mips. `atlas_dirty = Some((first_row, last_row_exclusive))`: upload those rows.
- `Glass`: blurred world + `tint` over it. **Hold the blurred backdrop to an sRGB-encoded luma of 0.45 at most (linear about 0.17) before tinting**; the 4.5:1 text contrast is proven against that (`text_keeps_its_contrast_on_every_material`). Under Reduce Transparency / High Contrast ws-ui sends solid boxes instead.
- `Shadow`: at most 12 pt blur, 25% black. `Icon { thing }` is the only thing ws-render must draw from content (item, block, creature, spell); `dim` = draw at about 35%.

## Kit (for screens)
Two layouts, mix freely. **Explicit**: `ui.put(r).button("Play", ButtonKind::Primary)`. **Flow**: `ui.area(r, |ui| ..)` stacks full-width widgets downwards (gap 8); `row(gap)`, `row_h(h, gap)` (children centred in a fixed height), `row_rev(h, gap)` (right-aligned footers), `col`, `grid(cols, [w, h], gap)`, `scroll(key, r)`, `space`, `divider`, `width(w)` for the next widget, `alloc(w, h)` for custom drawing, `avail()`.
```rust
// surfaces
panel(key, r, Material, f)   surface(r, radius, Material)   overlay(key, r, Material, open, dim, |ui, r| ..) -> SheetResponse
sheet(key, title, open, sidebar, |ui, &SheetRects| ..) -> SheetResponse      sheet_rects(canvas, sidebar)      modal(key, title, open, f) -> SheetResponse
scrim_left(w)   presence(key, open) -> 0..1   spring(key, target, response, damping)   with_alpha   with_scale   with_text_shadow   layer(Layer, f)   clip(r, f)
disabled(reason, f)   enabled_if(on, reason, f)   push_id(key, f)
// widgets: all return Response { rect, hovered, focused, held, clicked, secondary, changed, submitted }
label paragraph section  button button_icon icon_button hold_button menu_row  toggle slider stepper segmented dropdown chip chips swatches
text_field text_area search_field  card list_row list_row_sel sidebar_row setting_row  meter progress prop_bars prop_ranges  slot viewport key_cap key_cap_at key_hint tooltip toast
// drawing and text
fill stroke boxed gradient shadow hline vline icon thing image person
text(x, y, s, style, color) -> width   text_max   text_in(r, s, style, color, Align)   text_wrap(r, s, style, color, max_lines) -> height   text_marked(r, s, style, |word, i| (color, Option<bg>))
measure   measure_wrap   line_h   hair()
// input and focus
interact(id, r)   interact_r(id, r, ring_radius /* < 0 = no ring */)   id(key)   focus(id)   focus_default(id)   is_focused(id)   key(UiKey) -> bool (consumes)   typing()   input_kind()   mouse()   dt()   time()   emit(UiAction)   sound(key)   take_actions()   copy_text(s)   value(id, init) / set_value(id, v)
```
- `SheetResponse { visible, close }`: keep calling with `open = false` until `!visible` so it animates out. `close` = Esc, the close button or a click outside.
- `Layer::{Base, Sheet, Modal, Popup, Tip}`: later layers draw on top and (except `Tip`) block input below. Esc goes to the top one.
- `ui.th` is the `Theme` of this frame (inks, fills, hairline, accent, good/warn/bad/info, paper tokens, `cause(kind) -> (Icon, Color)`). Inside a `Material::Paper` overlay `ui.th` is swapped for dark ink on paper, so every control works on the book.
- `TextStyle`: `Display Title1 Title2 Headline Body BodyEm Callout CalloutEm Caption` (SF Pro), `Book BookEm BookItalic BookTitle BookCaption` (New York), `Num NumSmall` (SF Mono, tabular). Sizes scale with Larger Text: stack lines with `ui.line_h(style)`.
- Focus: every `Response` widget is focusable. Arrows pick the nearest widget in that direction in the top layer, Tab goes in order, Enter / Space activate, the ring slides between widgets and hides when the mouse moves. Scrollers follow focus.
- Tests can ask `ui.focusables()`, `ui.focused()`, `ui.spring_count()`.

## How it works
- **Text**: CoreText through plain `extern "C"` (no crate): `CTLine` shapes whole strings (kerning, tracking, fallback fonts for any script), glyphs are rasterised with CoreGraphics at device scale into the R8 atlas, keyed by (face, glyph, quarter-pixel bin). Faces come from the system UI font with weight and design traits, so they are the real SF Pro, New York and SF Mono with optical sizing. Shaped lines are cached by hash for about 30 s; the atlas resets when the scale changes or it fills.
- **Icons**: 71 line icons drawn with CoreGraphics paths on a 24 grid (`icons.rs`), rasterised per pixel size into the same atlas.
- **Motion**: `x'' = -k(x - t) - c x'` with `k = (2pi/r)^2`, `c = 4 pi d / r`, integrated at 240 Hz from the frame dt. Sheets 0.32/1.0 in and 0.22 out (scale 0.96 + fade), hover 0.16, press 0.12/0.8, law banner 0.45/0.85, held stack 0.18/0.75. Reduce Motion: springs are not created at all, presence becomes a 120 ms linear fade, nothing scales.
- **State**: `Ui` keeps focus per layer, springs, scroll offsets, the text being edited and the atlas. `GameUi` keeps which overlay is open, what is typed and selected. Nothing reads the clock; the same input gives the same `DrawList`.

## Tune
Colours and contrast: `Theme::new` / `Theme::on_paper` in `widgets.rs`. Type sizes: `TextStyle::spec` in `text.rs`. HUD and overlay rects: `game::layout` (table-tested). Spring constants: `hover_t`, `press_t`, `presence_id`. Banner timing: `GameUi::event` (6 s + 2 s per extra line). Whisper 4 s, max 4. Describe vocabulary: `VOCAB` in `game_bench.rs`.

## Measured (M6, 1280x720 at 2x, release)
HUD 0.002 ms per frame, 166 draws, 0 allocations in 600 frames. History 0.007 ms / 593 draws, Pack 0.008 / 329, Options 0.004 / 269, Map 0.005 / 349, Talk 0.007 / 356. First frame of a screen pays glyph rasterising (0.2 to 0.4 ms). 42 tests in `-p ws-ui` (8 in `tests/game_ui.rs`).

## Known gaps
- Player-facing strings are literals in the screen code, not `ui_strings.ron` / `t(key)`; there is no language switch.
- No gamepad input type in `UiInput` and no on-screen keyboard or phrase builder; `InputKind::Pad` only exists as a setter.
- Describe is one tab-high panel without the pack grid (ui.md kept the grid on every tab but Craft); Spells is a fifth tab ui.md did not list.
- Fuse shows a property-range preview computed in the interface (min..max of the two things), not `ws_create`'s own preview; clamp notes on the result card are one standing sentence, because `Made::notes` does not reach `HudView`.
- "Show me" waypoints, sound-caption text for arbitrary sounds (only 7 named ones), and a debug overlay are not here.
- History export is "copy as text" to the clipboard (`UiOutput::copy`); there is no file export action.
- The key shown in hints is the default binding (`key_label`), not `AppSettings::keys`.
- Hit targets follow the mouse sizes (28 pt rows); the 44 pt pad sizes are not applied.
