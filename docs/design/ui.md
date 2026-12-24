# UI design (ws-ui): visual language, every screen, widget API

Player view first: the world is the hero, so menus are quiet glass over it and never a wall of boxes. Three things must always be legible: **what just changed, why, and how to undo it**. The law banner, the History book and the "clamped" notes on creations carry that. Everything else stays out of the way.

## 1. Units, scale, performance
- All numbers are **points (pt)**. `auto = clamp(floor((1 + (min(w/1280, h/720) - 1) / 2) * 4) / 4, 1.0, 2.0)`; `scale = min(auto * settings.ui_scale, w/1024, h/576)`. So 1280x720 -> 1.0, 1920x1080 -> 1.25, 2560x1440 -> 1.5. Canvas = window / scale (1280x720 and 1536x864). Device px = pt * scale * backing factor. Minimum window 1024x640.
- Every size below is a multiple of 4 pt, so the 1080 column is exactly x1.25. Layout rule per element: **anchor** (TL, T, TR, L, C, R, BL, B, BR) + offset + size. 1080 rects in the tables are window points (divide by 1.25 for canvas pt).
- Layout functions are pure: `layout::hud(canvas: Vec2) -> HudRects` etc. No widget measures the world.
- Budget (M1): HUD <= 0.3 ms CPU, <= 600 instances; full screens <= 1.5 ms, <= 4000 instances; 3 draw calls (backdrop blur composite, SDF shapes + glyphs from one atlas, images). Zero heap allocation per frame after warm-up: draw list, id map and a 64 KB frame string arena are retained.
- Text: CoreText for shaping and glyph raster (system SF Pro, New York for the book, SF Mono for numbers), cached in a 2048^2 R8 atlas keyed by (font, glyph, px size, 1/4 px subpixel bin). Shaped lines cached by (string hash, style, width) for 120 frames. This gets kerning, CJK, emoji and fallback fonts for player-typed and AI-made names for free.
- Icons: 56 vector glyphs drawn in code into the atlas at start (SDF, 32 px). Item and creature icons are 64 px offscreen renders of the real model from ws-render, cached by content id + look hash.
- Strings come from `ui_strings.ron` through `t(key)`; no literal player-facing text in code. Every label must fit at +40% length (ellipsis, never clip mid-glyph).

## 2. Visual language
**Type** (pt size / line height, weight, tracking):
| Style | Spec | Used for |
|---|---|---|
| `Display` | 40/44 Bold, -0.4 | wordmark only |
| `Title1` | 28/34 Semibold, -0.2 | sheet titles |
| `Title2` | 22/28 Semibold | home menu, law names |
| `Headline` | 17/22 Semibold | card titles, section heads |
| `Body` | 15/20 Regular | everything readable |
| `Callout` | 13/18 Medium | controls, chips, HUD |
| `Caption` | 11/14 Medium, +0.2 | metadata, key hints. Nothing smaller than 11 |
| `Book` | New York 17/26 Regular | History book body |
| `Num` | SF Mono, tabular, size of neighbour | counts, coordinates, seeds |

**Space**: 4, 8, 12, 16, 24, 32, 48, 64. Panel padding 24, control gap 8, section gap 24. **Radius**: control 8, slot 10, card 12, panel 20, all superellipse (n = 5) in the SDF shader. **Heights**: compact 28, regular 36, primary/controller 44. Hit target >= 44x28 mouse, >= 44x44 when `InputKind::Pad`.

**Color** (sRGB; one accent, no gradients, no glow, no drop shadows larger than 12 pt blur at 25%):
| Token | Value | Use |
|---|---|---|
| `ink.1 / .2 / .3 / .off` | `#F4F1EA` at 100 / 68 / 44 / 28% | text levels |
| `glass.thin / .regular / .thick` | blur + `#14161A` at 55 / 72 / 88% | HUD chips / panels / sheets, modals |
| `solid` | `#1B1D22` | replaces glass when Reduce Transparency or High Contrast |
| `fill.0 / .hover / .press` | white at 8 / 12 / 16% | control backgrounds |
| `hairline` | white at 10% (30% High Contrast), 1 device px | borders, dividers |
| `accent` "lantern" | `#F0B45C`, text on it `#1A1408` | primary button, selection, focus, new-law mark |
| `good / warn / bad / info` | `#7FBF8A / #E3C26A / #E5654F / #7FB2D9` | health, clamps, delete, forming |
| `paper / paper.ink / paper.rule` | `#EDE6D6 / #2A2620 / #2A2620 at 14%` | History book (the one light surface in the game) |

**Cause marks** (always glyph + word + color, never color alone): Action (hand, `#D98A5F`), Words (speech mark, `#7FB2D9`), Creation (spark, `#F0B45C`), Neglect (hourglass, `#9A968C`), Director (eye, `#B79AD6`), Magic (rune, `#6FC7B5`), Setting (gear, `ink.2`).

**Material**: backdrop = world color buffer downsampled to 1/4 res, 2 dual-Kawase passes, luminance clamped to <= 0.45, then tint. Only computed when a glass rect is on screen; cost <= 0.6 ms at 1080p. Text on `glass.thin` uses Callout or heavier plus a 1 px 40% black shadow. On battery mode or "hot" the blur is replaced by `solid` at 92%.

**Motion** (UI clock = frame dt, never the sim): spring `x'' = -k(x - t) - c x'`, `k = (2*pi/r)^2`, `c = 4*pi*d/r`.
| Motion | r (s), d | Notes |
|---|---|---|
| Sheet / panel in | 0.32, 1.0 | scale 0.96 -> 1 + fade, from the control that opened it |
| Sheet out | 0.22, 1.0 | interruptible: reopening reverses from current value |
| Hover, focus ring move | 0.16, 1.0 | ring slides between widgets, does not blink |
| Press | 0.12, 0.8 | scale 0.97, releases with one small overshoot |
| Law banner | 0.45, 0.85 | drops from top, holds 6 s (2 s per extra line), fades 0.3 s |
| Slot pickup / drop | 0.18, 0.75 | item follows cursor with spring lag |
Reduce Motion: every spring becomes a 120 ms opacity crossfade, no scale, no camera drift on Home.

## 3. Widget API (immediate mode)
```rust
pub struct Ui { /* retained: id map, focus, springs, text cache, draw list, arena */ }
pub struct Id(u64);                       // fnv1a(label or explicit key) xor parent id stack
pub struct Response { pub rect: Rect, pub hovered: bool, pub focused: bool, pub held: bool,
                      pub clicked: bool, pub secondary: bool, pub changed: bool }
pub enum Material { None, Thin, Regular, Thick, Paper }
pub enum ButtonKind { Primary, Normal, Quiet, Danger }
pub enum InputKind { Mouse, Keys, Pad }   // last device used; picks hints and focus ring

impl Ui {
  pub fn begin_frame(&mut self, input: &UiInput, canvas: Vec2, scale: f32, dt: f32, a11y: &A11y);
  pub fn end_frame(&mut self) -> UiOutput<'_>;   // { draw: &DrawList, actions: &[UiAction], wants_pointer, wants_keys, cursor, announce: Option<&str> }
  // layout
  pub fn panel(&mut self, key: &str, r: Rect, m: Material, f: impl FnOnce(&mut Ui));
  pub fn row(&mut self, gap: f32, f: impl FnOnce(&mut Ui));   pub fn col(&mut self, gap: f32, f: impl FnOnce(&mut Ui));
  pub fn grid(&mut self, cols: u32, cell: Vec2, gap: f32, f: impl FnOnce(&mut Ui));
  pub fn scroll(&mut self, key: &str, r: Rect, f: impl FnOnce(&mut Ui));   // momentum, rubber band, keeps focus in view
  pub fn space(&mut self, pt: f32);  pub fn divider(&mut self);  pub fn focus_scope(&mut self, key: &str, trap: bool, f: impl FnOnce(&mut Ui));
  // widgets
  pub fn label(&mut self, text: &str, style: TextStyle, color: Color);
  pub fn button(&mut self, label: &str, kind: ButtonKind) -> Response;
  pub fn icon_button(&mut self, icon: Icon, spoken: &str) -> Response;
  pub fn hold_button(&mut self, label: &str, secs: f32, kind: ButtonKind) -> Response;  // fills while held; clicked at 100%
  pub fn toggle(&mut self, label: &str, v: &mut bool) -> Response;
  pub fn slider(&mut self, label: &str, v: &mut f32, range: RangeInclusive<f32>, step: f32, fmt: Fmt) -> Response;
  pub fn stepper(&mut self, label: &str, v: &mut i32, range: RangeInclusive<i32>) -> Response;
  pub fn segmented(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response;
  pub fn dropdown(&mut self, label: &str, v: &mut usize, items: &[&str]) -> Response;
  pub fn chips(&mut self, label: &str, on: &mut u64, items: &[&str], min_on: u32) -> Response;   // multi-select bitset
  pub fn swatches(&mut self, label: &str, v: &mut Rgb, palette: &[Rgb], custom: bool) -> Response;
  pub fn text_field(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, secret: bool) -> Response;
  pub fn text_area(&mut self, key: &str, s: &mut String, hint: &str, max_chars: u32, lines: u32) -> Response;
  pub fn slot(&mut self, key: &str, v: &SlotView) -> SlotResponse;     // click, split, drag, quick-move
  pub fn card(&mut self, key: &str, tex: Option<TextureId>, title: &str, sub: &str, selected: bool) -> Response;
  pub fn list_row(&mut self, key: &str, icon: Option<Icon>, title: &str, sub: &str, trailing: &str) -> Response;
  pub fn meter(&mut self, v: f32, color: Color, r: Rect);  pub fn progress(&mut self, label: &str, v: Option<f32>);
  pub fn prop_bars(&mut self, props: &[(PropId, u8)]);                 // top-N property bars with names
  pub fn viewport(&mut self, key: &str, r: Rect, what: Preview) -> Response;   // 3D preview, drag to rotate
  pub fn key_hint(&mut self, a: Action);  pub fn tooltip(&mut self, text: &str);
  pub fn modal(&mut self, key: &str, title: &str, f: impl FnOnce(&mut Ui));     // traps focus, Esc/B closes
  pub fn toast(&mut self, text: &str, kind: ToastKind);  pub fn osk(&mut self, s: &mut String, max_chars: u32);  // pad keyboard, 10x4
}
```
- A widget is focusable if it returns `Response`. Disabled: wrap in `ui.disabled(reason, f)`; reason shows as tooltip and is spoken.
- UI never touches sim state. It emits `UiAction` (section 13); ws-app turns those into `Command`s or app calls. Views are plain read-only structs handed in each frame.
- `DrawList { quads: Vec<Quad>, glyphs: Vec<GlyphQuad>, images: Vec<ImageQuad>, blurs: Vec<Rect> }`, `Quad { rect, radius, fill, border, border_w, clip }`, sorted by layer then insertion.

## 4. Screen graph
`Screen = Boot | Home | NewWorld | PlayerEdit | MyWorlds | Import | Creations | Settings | Loading | Game`. In `Game`, `Overlay = None | Pause | Workbench(Pack|Craft|Fuse|Describe) | Talk(EntityId) | History | WorldOptions | Creations | Settings | Death`. Screens are a stack (max depth 4); Esc/B pops one. Opening an overlay in single player pauses the sim except `Talk`, `Workbench` and `History` (world keeps living while you read). `Loading` shows the world thumbnail, a thin progress line and one line of that world's most recent History entry.

**Sheet** (New World, My Worlds, Import, Creations, Settings, World Options): centered `glass.thick` panel, `w = min(cw - 128, 1120)`, `h = ch - 96`; header 56 (Title1, close), optional sidebar 240, footer 64 with actions right-aligned and key hints left. 720: (80, 48, 1120x624). 1080: (260, 60, 1400x960).

## 5. Home
Live view: the last world, **sim paused** (nothing changes while you are in the menu, so no unexplained laws). Render-only motion: wind, water, clouds, camera drifting 0.5 m/s on a 40 m circle around the saved player position, 30 fps cap, 8-chunk view. Launch shows the saved thumbnail scaled up within 1 frame of the menu, then crossfades (0.6 s) to live once 9 columns are meshed. No worlds yet: the Classic valley.
| Element | Anchor | 720 rect (x, y, w, h) | 1080 rect |
|---|---|---|---|
| Left scrim (black 45% -> 0%) | L | 0, 0, 520, 720 | 0, 0, 650, 1080 |
| Wordmark `Display` | TL | 64, 96, 400, 44 | 80, 120, 500, 55 |
| Last-world line `Callout`, `ink.2` ("Hollow Vale · Day 41 · 17 laws") | TL | 64, 148, 400, 18 | 80, 185, 500, 23 |
| Menu rows `Title2`, 6 x 44: Play, New World, My Worlds, Import World, Creations, Settings | TL | 64, 264, 320, 264 | 80, 330, 400, 330 |
| Quit `Callout` | BL | 64, 668, 80, 28 | 80, 1005, 100, 35 |
| AI status chip + version `Caption` | BR | 1016, 668, 240, 28 | 1590, 1005, 300, 35 |
Rows have no boxes: focused row gets `ink.1`, a 3 pt accent bar at x - 16 and slides 4 pt right; others `ink.2`. Play is focused by default and reads "Play Hollow Vale"; with no worlds it reads "Play" and starts Classic directly. Dropping a `.world` file on the window opens Import.

## 6. New World
One sheet, no wizard. Footer: Player chip (opens PlayerEdit), Cancel, **Create World**.
| Element | 720 rect | 1080 rect |
|---|---|---|
| Start cards x3 (Classic, Strange truth, Describe), gap 12 | 104, 120, 320x136 each (y 120, 268, 416) | 290, 150, 400x170 each (y 150, 335, 520) |
| Options column (scrolls) | 448, 120, 728, 472 | 720, 150, 910, 770 |
| Player chip / Cancel / Create | 104, 620, 200x40 / 896, 620, 104x40 / 1016, 620, 160x40 | 290, 955, 250x50 / 1280, 955, 130x50 / 1430, 955, 200x50 |
- **Classic** (default): "The same valley everyone starts in." Locks seed, size, terrain, biomes, sea level (lock glyph, reason on hover). All other options free.
- **Strange truth**: 3 truth cards dealt from `ws-content/truths.ron` (>= 24), Shuffle redeals (seeded by a counter so it is repeatable). Each is one sentence plus its mark, e.g. "Water climbs at night.", "Nobody here can lie.", "The moon is listening." Or write your own (<= 120 chars). A truth is a starting Law, visible as entry 1 of the History book, cause Setting.
- **Describe**: text area <= 400 chars ("a drowned world where villagers worship lighthouses"). Submit -> `Forming` (live view behind the sheet shifts fog and light) -> **interpretation chips**: each changed option ("Sea level 140", "Terrain: Islands") and up to 3 starting laws, each removable before creating. Fallback keyword parser always answers within 1 frame; the AI result, if any, replaces the chips when it lands and says so.
- Options column shows: Name (<= 32 chars, default from a seeded name list), Preset dropdown, then the 7 **basic** options (marked B below), then a disclosure "Advanced" that reveals tabs World, Nature, People, Change, Rules. Any edit switches Preset to "Custom"; "Save as preset" stores `presets/<name>.ron` (max 32).

**World options** (`WorldOptions` field, control, range, default, mid-game). Mid-game: **Live** = applies next tick; **New land** = only columns not yet generated; **Fixed** = set at creation.
| Field | Control | Range | Default | Mid-game |
|---|---|---|---|---|
| `seed` | text field (text hashes to u64), dice button | any u64 | random; Classic = `CLASSIC_SEED` | Fixed |
| `size` | segmented | Infinite, Large 8192, Medium 2048, Small 512 (blocks per side) | Infinite | Fixed |
| `terrain` | dropdown | Valley, Rolling, Mountains, Islands, Flat, Hollow (mostly caves) | Valley | New land |
| `terrain_height`, `terrain_rough`, `cave_density` | sliders | 50..200%, 0..100, 0..100 | 100, 50, 50 | New land |
| `biomes`, `biome_size` | chips (>= 2 on), segmented S/M/L | all biomes from ws-gen | all, M | New land |
| `sea_level` | slider | 32..160 | 96 | Fixed |
| `gravity` | slider | 0.25..3.00x, step 0.05 | 1.00 | Live |
| `day_minutes`, `time_frozen` | slider, toggle | 2..120 min | 20, off | Live |
| `seasons`, `year_days` | toggle, slider | 4..96 days | on, 28 | Live |
| `weather` | segmented | Off, Calm, Normal, Stormy | Normal | Live |
| `difficulty` B | segmented | Gentle, Normal, Hard, Brutal | Normal | Live |
| `mode` B | segmented | Survival, Creative, Peaceful | Survival | Live |
| `creature_density` | slider | 0..300%, step 10 | 100 | Live |
| `villagers_start`, `villager_cap` | steppers | 0..64, 16..256 | 12, 96 | Fixed, Live |
| `emotion` | slider | 0..200% | 100 | Live |
| `magic` | slider (0 = no magicians) | 0..200% | 100 | Live |
| `change_speed` B | slider with names Still 0, Slow 50, Normal 100, Fast 200, Feverish 400 | 0..400% | 100 | Live |
| `wildness` B | slider with names Grounded 0, Odd 35, Strange 65, Unhinged 100 | 0..100 | 50 | Live |
| `director` B | dropdown with one-line description each | Chronicler (balanced), Gardener (gentle, growth), Trickster (harmless reversals), Matchmaker (feuds and bonds), Tempest (disasters), Asleep (none) | Chronicler | Live |
| `ai` B | toggle + status ("No key: built-in imagination") | off, on | on if a key exists | Live |
| `preset` B | dropdown | below | Classic | n/a |
| Rules (toggles) | Rules tab | keep items on death (off), hunger (on), fall damage (on), fire spreads (on), creatures change blocks (on), night danger (on), villagers can die (on), laws affect the player (on), creations can spread (on), magicians make mistakes (on), cheats (off) | as listed | Live |
In game, World Options is the same sheet minus start cards. Fixed rows are dimmed with "Set when the world was made". Edits are staged; **Apply** sends them in one batch and each becomes a History entry ("You changed gravity 1.00x -> 0.40x"), revertible like any law.

**Presets** (differences from defaults): Classic (none) · Cozy (Peaceful, Gentle, Calm weather, change 60, wildness 30, Gardener, keep items) · Survivor (Hard, creatures 150, change 120, Tempest) · Fever Dream (change 300, wildness 90, magic 180, emotion 160, Trickster) · Slow Burn (change 40, wildness 60, day 40 min) · Builder (Creative, creatures 50, change 50, Calm) · Pocket (Small, Islands, villagers 6) · Still Life (change 0, Asleep: a pure sandbox).

## 7. Player
Sheet with a 3D `viewport` on the left (720: 104, 120, 360x472; 1080: 290, 150, 450x770; drag or right stick rotates, idle animation) and tabs on the right. Randomize (seeded), Reset, Done.
| Tab | Controls (count, default) |
|---|---|
| Body | build: Slim, Medium, Broad (Medium); height 0.90..1.10 (1.00); skin: 12 swatches + custom |
| Face | eyes 8, brows 6, nose 4, mouth 6, hair 12, facial hair 5 (first of each); eye and hair color swatches |
| Clothing | top 10, bottom 8, shoes 5, hat 8 incl. none, accessory 6 incl. none |
| Colors | one row of 24 swatches + custom HSV per part: top, bottom, shoes, hat, accent |
| Start | name (<= 24 chars); kit: Nothing, Basics (default), Builder, Explorer, Custom (9 slots picked from the starter list, 1 stack each). Creative mode ignores the kit |
Look is changeable any time from Pause; kit only before the world is created.

## 8. My Worlds, Import, Creations
- **My Worlds**: search field, sort (Recent, Name, Size), grid of `card`s 256x200 (thumbnail 256x144, name `Headline`, "Day 41 · 17 laws · 6 h" `Caption`, mode chip), gap 16: 4 columns at 720, 5 at 1080. Selecting shows footer actions: **Play**, Options, Rename, Fork (duplicate with new id, records `forked_from`), Export (.world, native save panel), Delete (`hold_button` 1.0 s, then moved to Trash folder, not erased). Empty state: one line and a New World button.
- **Import**: drop zone or native open panel. Then a checklist that fills in as ws-save validates: Read header, Check size limits, Decompress, Validate laws and content, Validate chunks, Build thumbnail. Each row: pending / ok / failed with the plain reason ("History is larger than the 8 MB limit"). On success: thumbnail, name, day, law count, file size, warnings ("3 laws were clamped to this version's limits"), buttons **Import** and **Import as fork**. All strings from the file are shown as plain text, control characters stripped, capped at 64 chars. Nothing from the file is ever interpreted as markup. Failure leaves no partial world on disk.
- **Creations**: sidebar kinds (All, Blocks, Creatures, Items, Spells, Buildings), search, grid of cards 160x176 (preview 160x120; only the focused card rotates), detail column 320 wide on the right: name (editable), cause mark, `prop_bars` top 6, up to 3 behaviour sentences, origin world, limits ("spreads up to 40 blocks per region"). Actions: **Bring into world** (in game: block/item to pack, creature as a spawn token, spell to spellbook, building as a ghost blueprint to place; from Home: pick a world, queued for next load), Favorite, Export, Delete (hold). Saving: any slot's context menu "Save to Creations"; buildings use a two-corner selection tool (max 48^3) started from the Workbench.

## 9. Settings
Sidebar tabs. Changes apply immediately; "Reset tab" in the footer.
| Tab | Controls (range; default) |
|---|---|
| Graphics | quality preset Low/Medium/High/Auto (Auto); view distance 4..16 chunks (12); far terrain on/off (on); render scale 50..100% (100); shadows Off/Low/High (Low); ambient occlusion (on); water Simple/Full (Full); clouds (on); particles 0..100% (100); FOV 60..110 (75); brightness 50..150% (100); V-sync (on); fullscreen (off) |
| Performance | FPS cap 30/60/90/120/Unlimited (60); background FPS 5/15/30 (15); battery mode Auto/On/Off (Auto: on battery -> 30 fps, 8 chunks, no blur, render scale 75%); cool-down when hot (on); show FPS (off) |
| Controls | mouse sensitivity 10..300% (100); invert Y (off); raw mouse (on); stick sensitivity X/Y 10..300% (100); dead zone 0..40% (12); aim assist Off/Light/Strong (Light); vibration 0..100% (60); sprint and sneak Hold/Toggle (Hold/Toggle); auto-jump (off); full rebinding list per action for keys and pad, conflicts shown inline, "Reset bindings" |
| Audio | master, music, world, creatures, voices, UI 0..100% (80, 50, 100, 100, 100, 60); output device; mute in background (on); mono (off) |
| Accessibility | section 12 |
| AI | AI features on/off (on); key: `secret` field, stored in Keychain, shown afterwards only as "…last 4", Remove key; status line; monthly request cap 0..5000 (1000); "Never send what I type to a villager" (off) |
| General | UI scale 80..150%, step 5 (100); language; autosave every 1..30 min (5); screenshots folder; open saves folder |

## 10. HUD
Hidden by F1. Everything is `glass.thin` or bare. No hearts, no pixel icons.
| Element | Anchor | 720 rect | 1080 rect | Behaviour |
|---|---|---|---|---|
| Crosshair | C | 632, 352, 16, 16 | 950, 530, 20, 20 | 2 pt dot + 4 ticks, inverted against the world; ticks close when a target is in reach |
| Target chip | C | 664, 348, <=240, 24 | 990, 525, <=300, 30 | name + strongest 2 props ("Ashbark · burns, afraid"); a spark if runtime-created |
| Prompt | C | centered, y 400, h 28 | centered, y 590, h 35 | key hint + verb ("E Talk to Maren") |
| Hotbar, 9 slots of 48, gap 4 | B | 408, 656, 464, 48 | 670, 1000, 580, 60 | selected slot: accent 2 pt ring, name fades in above for 1.5 s |
| Health / hunger bars | B | 408, 640, 224, 8 / 648, 640, 224, 8 | 670, 980, 280, 10 / 970, 980, 280, 10 | Survival only; bar flashes once on change, number on hover of Pack |
| Breath bar | B | 528, 624, 224, 8 | 820, 960, 280, 10 | only under water |
| World chip (time dial, weather, season, compass) | TL | 24, 24, 168, 28 | 30, 30, 210, 35 | |
| Forming chip | TR | 1088, 24, 168, 28 | 1680, 30, 210, 35 | "Forming: glass wolf" with a 3-dot pulse; one row per pending AI/fallback job, max 3 |
| **Law banner** | T | 400, 24, 480, 56 | 660, 30, 600, 70 | cause mark, law name `Headline`, cause line `Callout` ("because you killed 9 wolves"), hint "H History". Queue, one at a time |
| Whispers (small surprises, pickups) | BL | 24, up from y 696, 320 x 32 each, max 4 | 30, up from y 1050, 400 x 40 | 4 s each; small surprises show their mark so the first 60 s reads as cause and effect |
| Captions | B | 360, 548, 560, <=72 | 610, 865, 700, <=90 | speech and (optional) sound captions with direction arrow |
| Pinned law (optional, from History) | R | 1040, 320, 216, 80 | 1620, 490, 270, 100 | live counter of a law you chose to watch |
Law banner detail setting: Off / Brief / Full (Full). Debug overlay (F3): frame ms, tick ms, chunks, entities, laws, budgets, in `Num` on the left.

## 11. In-game overlays
**Workbench** (`glass.regular`, 720: 260, 120, 760x480; 1080: 485, 240, 950x600). Left column 208: player viewport and 4 equipment slots. Right column 480: `segmented` Pack | Craft | Fuse | Describe above a 9x4 pack grid (slots 48, gap 4) that stays visible on every tab's lower half except Craft.
- **Pack**: click picks up, right-click splits, shift-click quick-moves, drag paints one per slot, Q drops. Pad: A pick/place, X split, Y quick-move, cursor snaps slot to slot. Context menu: Save to Creations, Rename (created things), Inspect (props card).
- **Craft**: no shaped grid. Left: searchable recipe list with filter "Can make now"; unseen recipes are silhouettes named "?" until you have held one ingredient. Right: ingredients with have/need counts, quantity stepper 1..64, **Make** (hold to repeat at 5/s).
- **Fuse**: slots A + B + optional catalyst. Before committing, a preview card shows blended `prop_bars` (top 6, ranges not exact values), an editable name (<= 24 chars), the cost, and the world counter "Creations 37 / 2048". **Fuse** -> result card: name, mark, props, 1..3 behaviour sentences, **clamp notes** in `warn` ("Spread capped at 40 blocks per region"), Save to Creations. Same inputs always give the same result in the same world.
- **Describe**: kind (Auto, Block, Creature, Item, Spell, Building), text area <= 280 chars, 3 example chips built from things you have seen, cost meter. State: `Idle -> Checking -> Forming(job) -> Ready(card) | Rejected(reason)`. Forming never blocks: close the overlay and the Forming chip tracks it; the thing forms in the world in front of you. Rejected shows the exact reason and what to change ("Too many abilities: keep 3 of these 5").
**Talk** (bottom panel, `glass.regular`, 720: 320, 432, 640x264; 1080: 560, 720, 800x330; world stays live, camera eases to frame the villager). Header: name, job, mood glyph + word, relationship meter (-100..100). Body: last 6 lines. Below: 4 quick replies (keys 1..4 / d-pad) generated procedurally, and a text field (<= 200 chars, Enter sends). Mode segmented: Say, Ask, Tell as true, Give. **Belief echo**: when a statement is taken as a claim, a chip appears: "Maren heard: the moon is a god · believes 32%", and it rises or falls as it spreads; tapping it opens the matching History entry once a law forms. Pad without keyboard: phrase builder (Topic list x Claim list from known nouns and verbs) or `osk`.
**World History** (`Material::Paper`, a two-page book; 720: 200, 100, 880x520; 1080: 410, 215, 1100x650; page turn is a 0.25 s slide, crossfade under Reduce Motion).
- Left page: search, filter chips (All + the 7 cause marks, + Locked, Reverted), then entries newest first, grouped by day: mark, title, one-line cause, status stamp. Virtualized list, 44 pt rows.
- Right page for the selected entry: name `Title2`; status stamp (Active / Locked / Reverted); **Because** = cause chain of up to 4 linked entries with who, what, count, day, place and "Show me" (drops a waypoint); **What it does** = each rule as one sentence produced by ws-law; **So far** = counters ("14 wolves now hunt at night"); buttons.
- Buttons by status: Active -> **Revert**, **Lock**, Pin. Locked -> **Unlock**, Pin (Revert disabled: "Unlock first"). Reverted -> **Restore**. Lock means nothing (Director, magicians, other laws, option changes) may alter or remove it. Revert opens a confirm modal with `RevertPreview`: what turns back, how long it takes, and which later laws depend on it (each offered as "also revert" checkboxes, default off). Revert and Restore are themselves entries, so nothing is ever lost.
- Footer of the book: "Laws 17 active · 3 locked · 5 reverted", and Export history as text.
**Pause** (720: column 64, 160, 280 wide, rows 44, gap 4; 1080: 80, 200, 350, rows 55, gap 5; world dimmed 35% + `glass.thin` scrim on the left like Home): Resume, World History, World Options, Player, Creations, Settings, Fork this world, Export world, Save and quit to Home. **Death**: centered, cause line ("The glass wolves you made"), Respawn, Open History.

## 12. Accessibility
On first launch read macOS Reduce Motion, Reduce Transparency, Increase Contrast and use them as defaults.
| Control | Range; default | Effect |
|---|---|---|
| Text size | 80..150%; 100 | multiplies `ui_scale` for text styles only up to 130, beyond that whole UI |
| High contrast | off | glass -> `solid`, hairline 30%, `ink.2/.3` -> 100/80%, 2 pt outlines on HUD |
| Reduce transparency / Reduce motion | system | section 2 |
| Color vision | Off, Protan, Deutan, Tritan; Off | remaps `good/warn/bad` and cause colors; glyphs and words always present |
| Captions: speech / sounds | on / off | sound captions carry a direction arrow |
| Speak focus | off | `UiOutput.announce` (role, label, value) is spoken by the system synthesizer |
| Crosshair size, color | 50..200%, 6 swatches; 100, white | |
| Camera bob, screen shake | 0..100%; 100, 100 | |
| Limit flashes | on | no UI or world flash above 3 Hz or covering > 25% of the screen |
| Hold to confirm time | 0.5..2.0 s; 1.0 | all `hold_button`s |
| Toggle instead of hold | sprint, sneak, dig; off | |
| Focus ring thickness | 2..4 pt; 2 | |
Contrast floor: `ink.1` and `ink.2` text >= 4.5:1 on every material over any world image (guaranteed by the luminance clamp), `ink.3` only for non-essential metadata.

## 13. Input and navigation
Focus: every `Response` widget registers its rect. Direction move picks the candidate in that half-plane with the lowest `d_main + 2 * d_cross`, inside the current `focus_scope`; modals trap; each screen declares a default focus; focus is remembered per screen. The ring (accent, 2 pt, 3 pt offset) shows for Keys and Pad and hides after mouse movement > 4 pt. Key hints and glyphs follow `InputKind`.
| Menus | Keys / mouse | Pad |
|---|---|---|
| Move focus / activate / back | arrows or Tab, Shift-Tab / Enter, Space, click / Esc | d-pad, left stick / A / B |
| Tabs prev, next / scroll | Cmd-[ , Cmd-] / wheel, Page keys | LB, RB / right stick, LT RT by page |
| Slider / secondary / tertiary / search | left, right (Shift x10) / right-click / Delete / Cmd-F | left, right (hold accelerates) / X / Y / press left stick |
| Game action | Keys / mouse | Pad |
| Move, look, jump, sprint, sneak | WASD, mouse, Space (double-tap: fly in Creative), Shift, Ctrl | left stick, right stick, A, press left stick, B |
| Dig or hit / place or use / pick block | left, right, middle button | RT / LT / press right stick |
| Hotbar / drop | wheel, 1..9 / Q | LB, RB / d-pad down |
| Pack, Craft, Fuse, Describe | E, C, F, G | Y, then LB RB between tabs |
| Talk or interact / History / Pause | T or right-click / H / Esc | X / View / Menu |
| Hide HUD, screenshot, debug | F1, F2, F3 | none |
All game actions are rebindable; menu keys are fixed. `UiAction` (complete list): `Play(WorldId)`, `CreateWorld{options, start, player}`, `DescribeWorld(String)`, `SetWorldOptions(Vec<(OptionKey, OptionValue)>)`, `RenameWorld`, `ForkWorld`, `ExportWorld`, `DeleteWorld`, `ImportPick`, `ImportConfirm{fork}`, `SetPlayerLook`, `SetSetting(SettingKey, SettingValue)`, `SetAiKey`, `RemoveAiKey`, `Rebind`, `SlotOp{from, to, kind}`, `Craft{recipe, n}`, `Fuse{a, b, catalyst, name}`, `Describe{kind, text}`, `Say{npc, mode, text}`, `QuickReply{npc, index}`, `RevertLaw{id, also}`, `RestoreLaw`, `LockLaw`, `UnlockLaw`, `PinLaw`, `Waypoint(IVec3)`, `SaveCreation{source}`, `BringCreation{id, world}`, `DeleteCreation`, `Resume`, `QuitToHome`, `QuitApp`.

## Interfaces (assumed; names and fields)
- **ws-types**: `WorldOptions` with the fields in section 6, `OptionKey`/`OptionValue`, `Command::SetWorldOption { key, value }`, `PlayerLook { build, height, skin, eyes, brows, nose, mouth, hair, facial, top, bottom, shoes, hat, accessory, colors: [Rgb; 7], name }`, `StartKit`.
- **ws-sim snapshot** -> `HudView { health: f32, hunger: f32, breath: Option<f32>, hotbar: [SlotView; 9], selected: u8, target: Option<TargetInfo { name, top_props: [(PropId, u8); 2], created: bool, verb }>, time_of_day: f32, season: u8, weather: u8, heading: f32 }`; `SlotView { icon: TextureId, count: u16, wear: Option<f32>, name }`.
- **ws-law** -> `HistoryEntry { id, day, tick, mark: CauseKind, title, cause_line, status, chain: [EntryId; <=4], actor, place: IVec3, rule_sentences: [String; <=6], counters: [(String, u32); <=4], lockable, revertible }`, `RevertPreview { reverts: [String; <=6], ticks: u32, dependents: [EntryId; <=8] }`, `LawNotice { entry, small: bool }` queue for banner and whispers.
- **ws-create** -> `CreationCard { id, kind, name, mark, icon, top_props: [(PropId, u8); 6], behaviours: [String; <=3], clamps: [String; <=4] }`, `FusePreview { props_lo, props_hi, cost, used, cap }`, `DescribeState`, `RejectReason`.
- **ws-mind** -> `TalkView { name, job, mood, mood_word, relation: i8, lines: [Line; <=6], quick: [String; 4], echo: Option<BeliefEcho { text, percent: u8, entry: Option<EntryId> }>, topics, claims }`.
- **ws-save** -> `WorldSummary { id, name, thumbnail, last_played, play_ticks, day, laws, mode, bytes, forked_from }`, `ImportReport { steps: [(ImportStep, StepState, String); 6], summary: Option<WorldSummary>, warnings }`.
- **ws-render**: consumes `DrawList`; provides backdrop blur target, `preview(Preview, size) -> TextureId`, item icon renders, Home camera mode `HomeDrift`.
- **ws-ai** -> `AiStatus { NoKey, Ready, Busy(u8), Offline, Capped }`. **ws-audio** <- `UiSound { Focus, Press, Open, Close, Deny, Law, Whisper, PageTurn }`. **ws-app**: native open/save panels, Keychain, gamepad events, system accessibility flags, speech.

## Open conflicts
1. Text needs CoreText (or another shaper/rasterizer) and pad input needs a gamepad library; neither is in the fixed lib list.
2. Home shows the last world with the sim **paused**. If ws-law wants "neglect" to advance while in menus, that breaks "every change has a discoverable cause" on return; I assume neglect only counts in-game ticks.
3. Changing options mid-game must be a logged `Command` and a History entry; ws-law must accept `CauseKind::Setting` and make it revertible. "New land" options need ws-gen to read options per column at generation time, not per world.
4. Lock semantics (nothing may alter a locked law, including option changes and reverts of its parents) and dependent-law listing in `RevertPreview` must come from ws-law; UI cannot compute them.
5. Rule sentences, behaviour sentences and clamp notes must be produced by the owning crates as plain text; ws-ui will not interpret Rules itself.
6. Fuse preview needs a side-effect-free `preview_fuse(a, b, c)` in ws-create, cheap enough to call when slots change (not per frame).
7. Villager defaults (12 start, cap 96) and creation cap display (2048) must match ws-mind and `limits`.
8. Talk and Workbench keep the sim running; if ws-sim wants a safe pause in Survival, that is a gameplay call I have not made.
9. Backdrop blur (0.6 ms) and 30 fps Home rendering come out of the render budget.

## Tests
1. **Layout snapshot**: `layout::*` at canvas 1280x720 and 1536x864 equals the tables here (1080 values / 1.25), every rect inside the canvas, no two HUD rects overlap except Captions over nothing.
2. **Scale**: `scale()` returns 1.0, 1.25, 1.5 for 1280x720, 1920x1080, 2560x1440, and never yields a canvas under 1024x576 for any window >= 1024x640 and `ui_scale` 0.8..1.5.
3. **Focus reachability**: for every Screen and Overlay, a bot starting at the default focus reaches every enabled focusable with direction keys only, and Esc/B from any state returns to Home or Game in <= 4 presses.
4. **Options coverage**: every `OptionKey` and `SettingKey` has exactly one control; setting min, max and default through the control round-trips; Fixed options are disabled in the in-game sheet; an Apply of N edits emits exactly one `SetWorldOptions` with N pairs.
5. **Zero allocation and time**: 600 HUD frames after warm-up with a counting allocator allocate 0 bytes; HUD build < 0.3 ms and the largest screen (Creations with 500 cards) < 1.5 ms on the test machine, instance counts under the caps.
6. **Text fit and contrast**: every string in `ui_strings.ron` padded by 40% fits its widget or ellipsizes; computed contrast of `ink.1` and `ink.2` on each material over pure white and pure black backdrops is >= 4.5:1, also in High Contrast.
7. **History flow**: with a fake ws-law holding Active, Locked and Reverted entries, the book shows the right buttons per status, Revert on a Locked law is disabled, confirm emits `RevertLaw{id, also}` with only ticked dependents, and Restore emits `RestoreLaw`.
8. **Hostile import**: an `ImportReport` with 10 KB names, control characters and markup-looking text renders without panic, names capped at 64 chars, and a failed step disables Import.
9. **Input parity**: a scripted pad-only run creates a world with a strange truth, fuses two blocks, tells a villager a claim through the phrase builder, opens History and locks a law; the same script with keys only produces the same `UiAction` sequence.
10. **Reduce motion and determinism**: with Reduce Motion on, no spring is created; feeding the same `UiInput` sequence and dt twice gives a byte-identical `DrawList`.
