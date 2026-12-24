# ws-ui: the `Ui` API (lead: widgets/text/draw/game; home.rs builds on this)

Status: signatures below are the contract and compile today. Bodies land over the next hour; nothing here will be renamed.
Everything is re-exported from the crate root: `use ws_ui::*;`.

## Frame
```rust
let mut ui = Ui::new();                       // once. Loads system fonts (CoreText), owns the glyph atlas.
ui.begin_frame(&input, &A11y::from_settings(&app));
// ... build screens: home::frame(&mut ui, ..) or game_ui.frame(&mut ui, &snap, &app) -> Vec<UiAction>
let out = ui.end_frame();                     // UiOutput { draw: &DrawList, atlas: &[u8], wants_pointer, wants_keys, cursor, announce, copy }
```
- `UiInput.size` and `.mouse` are **window points** (winit logical), `UiInput.scale` is the backing factor (2.0 on Retina).
  `Ui` picks the ui scale itself (ui.md section 1) and works in **canvas pt**: `ui.canvas()` is `Rect{0,0,cw,ch}`, 1280x720 at a 720p window, never under 1024x576.
- `DrawList.scale` = device px per canvas pt. All `Draw` rects are canvas pt. `Draw::Glyph.uv = [x, y, w, h]` in atlas texels, R8 coverage, `ATLAS` square. `atlas_dirty = Some((first_row, last_row_exclusive))` when rows changed this frame.
- `Draw::Box.fill -> fill2` is a vertical gradient (top -> bottom); equal = flat. Radius is clamped to half the short side. Icons made by ws-ui (vector glyphs) arrive as `Draw::Glyph`; `Draw::Icon` is only for things (items, blocks, creatures, spells).
- Screens push actions with `ui.emit(UiAction::..)`; the screen's entry point returns `ui.take_actions()`. Sounds: `ui.sound("click")`.

## Colours, type, theme
`type Color = [u8; 4]` (straight alpha). `rgb(0xF0B45C)`, `rgba(0xFFFFFF, 0.08)`, `fade(color, 0.5)`.
`ui.th` is the `Theme` for this frame (already adjusted for high contrast and colour vision): `ink1 ink2 ink3 ink_off fill0 fill_hover fill_press hairline accent on_accent good warn bad info paper paper_ink paper_ink2 paper_rule solid`. `ui.th.cause(CauseKind) -> (Icon, Color)`.
`TextStyle`: `Display Title1 Title2 Headline Body BodyEm Callout CalloutEm Caption Book BookEm BookItalic BookTitle BookCaption Num NumSmall`. Sizes per ui.md section 2; SF Pro, New York for `Book*`, SF Mono for `Num*`.

## Layout
Two ways, mix freely.
1. **Explicit rect**: `ui.put(r).button("Play", ButtonKind::Primary)`: the next widget is drawn exactly at `r`.
2. **Flow**: inside `ui.area(r, |ui| ..)` widgets stack downwards at full width (gap 8). `ui.row(gap, |ui| ..)` lays children left to right at their natural width (`ui.width(w)` fixes the next one), `ui.col(gap, ..)` nests a column, `ui.grid(cols, [cw, ch], gap, ..)`.
```rust
fn canvas(&self) -> Rect;                 fn avail(&self) -> Rect;            // what is left of the current area
fn put(&mut self, r: Rect) -> &mut Ui;    fn width(&mut self, w: f32) -> &mut Ui;
fn alloc(&mut self, w: f32, h: f32) -> Rect;                                  // take space for custom drawing
fn area(&mut self, r: Rect, f: impl FnOnce(&mut Ui));
fn row / col(&mut self, gap: f32, f: impl FnOnce(&mut Ui));
fn grid(&mut self, cols: u32, cell: [f32; 2], gap: f32, f: impl FnOnce(&mut Ui));
fn scroll(&mut self, key: &str, r: Rect, f: impl FnOnce(&mut Ui));           // clipped, wheel + rubber band, keeps focus in view
fn space(&mut self, pt: f32);  fn divider(&mut self);
fn push_id(&mut self, key: impl Hash, f: impl FnOnce(&mut Ui));               // wrap list items so equal labels get distinct ids
fn disabled(&mut self, reason: &str, f: impl FnOnce(&mut Ui));                // dim, no input, reason as tooltip
fn clip(&mut self, r: Rect, f: impl FnOnce(&mut Ui));
fn layer(&mut self, l: Layer, f: impl FnOnce(&mut Ui));                       // Base < Sheet < Modal < Popup < Tip; higher layers draw later and block input below
```
`Rect` helpers: `Rect::new(x,y,w,h)`, `.right() .bottom() .center() .contains(p) .inset(d) .inset_xy(dx,dy) .offset(dx,dy) .split_left(w) .split_right(w) .split_top(h) .split_bottom(h)` (each split returns `(taken, rest)`), `.intersect(o)`.

## Surfaces
```rust
fn panel(&mut self, key: &str, r: Rect, m: Material, f: impl FnOnce(&mut Ui));   // surface + area inset 24
fn surface(&mut self, r: Rect, radius: f32, m: Material);                          // just the material: shadow, glass, tint, hairline
fn sheet(&mut self, key: &str, title: &str, open: bool, sidebar: bool, f: impl FnOnce(&mut Ui, &SheetRects)) -> SheetResponse; // ui.md "Sheet": scrim, glass.thick, header with close, animates in/out
fn sheet_rects(canvas: Rect, sidebar: bool) -> SheetRects;    // { outer, header, sidebar, body, footer } pure layout, table-exact
fn modal(&mut self, key: &str, title: &str, open: bool, f: impl FnOnce(&mut Ui)) -> SheetResponse;   // 420 wide, centred, traps focus
fn scrim_left(&mut self, w: f32);                              // Home / Pause left gradient
fn presence(&mut self, key: &str, open: bool) -> f32;          // 0..1 spring (120 ms fade under Reduce Motion); use it to animate your own things
fn spring(&mut self, key: &str, target: f32, response: f32, damping: f32) -> f32;
fn with_alpha(&mut self, a: f32, f: impl FnOnce(&mut Ui));  fn with_scale(&mut self, s: f32, origin: [f32; 2], f: impl FnOnce(&mut Ui));
```
`SheetResponse { visible: bool, close: bool }`: keep calling `sheet(.., open = false, ..)` until `!visible` so it can animate out. `close` = Esc, close button or click outside.
`Material::{None, Thin, Regular, Thick, Paper}`. Never put a glass surface on another glass surface; use `fill0` boxes inside panels.

## Widgets (all return `Response { rect, hovered, focused, held, clicked, secondary, changed, submitted }` unless noted)
```rust
fn label(&mut self, text: &str, style: TextStyle, color: Color);                 // one line, ellipsis
fn paragraph(&mut self, text: &str, style: TextStyle, color: Color);             // wraps to the area width
fn button(&mut self, label: &str, kind: ButtonKind) -> Response;                 // Primary | Normal | Quiet | Danger
fn icon_button(&mut self, icon: Icon, spoken: &str) -> Response;
fn hold_button(&mut self, label: &str, secs: f32, kind: ButtonKind) -> Response; // clicked when the fill completes
fn menu_row(&mut self, label: &str) -> Response;                                 // Home / Pause rows: no box, accent bar, slides 4 pt
fn toggle(&mut self, label: &str, v: &mut bool) -> Response;
fn slider(&mut self, label: &str, v: &mut f32, range: RangeInclusive<f32>, step: f32, fmt: Fmt) -> Response;
fn stepper(&mut self, label: &str, v: &mut i32, range: RangeInclusive<i32>) -> Response;
fn segmented(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response; // label "" = no label column
fn dropdown(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response;
fn chips(&mut self, label: &str, on: &mut u64, items: &[&str], min_on: u32) -> Response;
fn chip(&mut self, label: &str, icon: Option<Icon>, selected: bool) -> Response; // one pill
fn swatches(&mut self, label: &str, v: &mut u32, palette: &[u32], custom: bool) -> Response;   // 0xRRGGBB
fn text_field(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, secret: bool) -> Response;  // submitted = Enter
fn text_area(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, lines: u32) -> Response;
fn search_field(&mut self, key: &str, s: &mut String, hint: &str) -> Response;
fn card(&mut self, key: &str, image: Option<u64>, title: &str, sub: &str, selected: bool) -> Response;      // image id as in Draw::Image
fn list_row(&mut self, key: &str, icon: Option<Icon>, title: &str, sub: &str, trailing: &str) -> Response;
fn sidebar_row(&mut self, label: &str, icon: Option<Icon>, selected: bool) -> Response;
fn setting_row(&mut self, label: &str, f: impl FnOnce(&mut Ui, Rect));           // label left, your control drawn in the right rect
fn section(&mut self, title: &str);                                             // Caption heading with space above
fn meter(&mut self, v: f32, color: Color, r: Rect);   fn progress(&mut self, label: &str, v: Option<f32>);
fn prop_bars(&mut self, props: &[(Prop, u8)]);         fn prop_ranges(&mut self, props: &[(Prop, u8, u8)]);
fn slot(&mut self, key: &str, v: &SlotView) -> Response;                         // inventory cell
fn viewport(&mut self, key: &str, r: Rect, look: &Appearance) -> Response;       // Draw::Person, drag to rotate
fn key_hint(&mut self, a: Action);  fn key_cap(&mut self, text: &str);  fn tooltip(&mut self, text: &str);   // tooltip for the previous widget
fn toast(&mut self, text: &str, kind: ToastKind);
```
`Fmt::{Int, Pct, Times, Mins, Days, Secs, Deg, Named(&'static [(f32, &'static str)])}` formats the slider value.
Low level (for custom looks): `ui.interact(id, r) -> Response` (registers hover, press, focus), `ui.id(key) -> Id`, `ui.fill(r, radius, color)`, `ui.stroke(r, radius, color, w)`, `ui.boxed(r, radius, fill, border, w)`, `ui.gradient(r, radius, top, bottom)`, `ui.shadow(r, radius, blur, color)`, `ui.hline(x, y, w, color)`, `ui.vline(x, y, h, color)`, `ui.icon(r, Icon, color)`, `ui.thing(r, Thing, dim)`, `ui.image(r, id, radius)`, `ui.person(r, &Appearance, yaw)`,
`ui.text(x, y, s, style, color) -> f32` (top-left of the line box, returns width), `ui.text_in(r, s, style, color, Align)` (one line, centred vertically, ellipsis), `ui.text_wrap(r, s, style, color, max_lines) -> f32` (returns height), `ui.measure(s, style) -> f32`, `ui.measure_wrap(s, style, w) -> f32`, `ui.line_h(style) -> f32`.

## Input and focus
- Every widget that returns `Response` is focusable. Arrows move focus by direction, Tab / Shift-Tab in order, Enter / Space activate, Esc goes to the top sheet / modal (`SheetResponse.close`).
- `ui.focus(id)`, `ui.focus_default(id)` (only if nothing is focused in this layer), `ui.typing()` (a text field owns the keyboard: ignore game keys), `ui.input_kind()`, `ui.key(UiKey) -> bool` (consumes it), `ui.mouse() -> [f32; 2]`, `ui.dt()`.
- The focus ring shows for keys / pad and hides when the mouse moves.

## Accessibility
`A11y { ui_scale, text_scale, high_contrast, reduce_motion, reduce_transparency, limit_flashes, color_vision, hold_secs, ring }`, `A11y::from_settings(&AppSettings)`. Text styles scale with `text_scale`; lay out with `ui.line_h(style)` rather than constants when stacking text by hand.

## Game side (`game.rs`)
```rust
let mut g = GameUi::new();
g.set_registry(arc_registry);         // on RenderEvent::Registry
g.event(&render_event);               // Toast (law banner / whisper), Bubble (captions), Forming, Died, Saved
g.set_view(yaw, pitch);               // compass
let actions = g.frame(&mut ui, &snap, &app);
g.overlay();  g.wants_cursor();  g.open(Overlay::History);  g.close();
```
