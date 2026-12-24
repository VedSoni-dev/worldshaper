# ws-ui home: the menus (home.rs + home_*.rs)

## Use (ws-app)
```rust
let mut home = HomeUi::new();                       // once
// each frame on the Home screen (or over a paused game, with data.in_game = true):
let actions = home.frame(&mut ui, &data, &mut app); // edits `app` in place AND emits UiAction::Settings(app) on any change
home.open(Screen::Settings); home.open_settings(2); home.back(); home.close_all(); home.screen() -> Option<Screen>
```
`HomeData` (home_model.rs) is plain data, no ws-save types. Fill it and keep it alive:
- `worlds: Vec<WorldCard>`: id (the string every world action carries), name, `thumb` (a `Draw::Image` id, 0 = none), day, laws, play_secs, mode, bytes, last_played + now (unix s), forked_from, truth, `history` (newest titles first, 5 shown).
- `creations: Vec<CreationCard>`: thing, name, origin world, made_from line, props (top 6 shown), behaviours (3), limits (4). Sentences come from ws-create; the UI never reads rules.
- `ai: Vec<(AiProvider, usable, status or reason)>` (one row per provider; missing rows read as "Not available", except Automatic and Built-in), `ai_in_use: AiProvider` (what answers now; `Off` = built-in), `key_tail` (last 4 chars of the Keychain key), `key_from_env`, `version`.
- `import: ImportView`: `file` ("" = nothing picked), `steps: (name, StepState, reason)`, `world` (id once imported), `warnings`. A change of `file` to non-empty opens the Import sheet, so a file dropped on the window only needs ws-app to start reading it.
- `bindings: Vec<(Action, String)>` current key label per action; `listening: Option<Action>` while waiting for a key after `UiAction::Rebind(a)`. ws-app writes the override into `app.keys`; "Reset Keys" clears `app.keys`.

## Actions emitted
`Play` (last world, or Classic when there are none), `OpenWorld(id)`, `CreateWorld { name, settings, words }` (`words` only for the Describe start: hand them to ws-ai `WorldFrom…`; `settings` already holds the built-in reading and is sanitised), `RenameWorld`, `ForkWorld`, `ExportWorld`, `DeleteWorld` (after a confirm; means move to Trash), `RevealWorlds`, `ImportFile` (open panel), `BringCreation`, `ExportCreation`, `DeleteCreation`, `SetAiKey`, `ClearAiKey`, `Rebind(Action)`, `Settings(Box<AppSettings>)`, `QuitApp`.
The player's look, name and kit live in `app.profile` and travel with `Settings`. In game, send `Command::SetLook` when the profile in a `Settings` action differs.

## World option editor (shared with the in-game sheet)
```rust
pub fn world_options(ui: &mut Ui, ed: &mut OptionEditor, s: &mut WorldSettings, cx: &EditorCtx) -> bool   // true = s changed
```
Call it inside a `ui.scroll`. `EditorCtx { biomes, in_game, ai_line }` (`ai_line` = `HomeData::ai_line()`): with `in_game` the options fixed at creation are dimmed ("Set when the world was made") and the Classic valley switch is hidden. Stage edits on a copy and send one `Command::SetOptions`. Simple view = 6 rows, Advanced = tabs World / Nature / People / Change / Rules.
The table is `home::OPTIONS` (+ `RULES`): id, label, help, tab, basic, fixed, control with range. `get/set/range/value_text` treat every option as one integer. Tests check that every `WorldSettings` field has a control and that min, max and default round-trip through `sanitize()`.
Also exported: `PRESETS`, `apply_preset`, `preset_of`, `summary()` (the plain-English paragraph), `describe()` (keyword reading of free text -> removable chips), `TRUTHS` + `deal_truths(counter)`, `world_name(n)`.

## Player
`Appearance` indices are bounded by the name lists in home_model.rs: `FACES` 8, `HAIR_STYLES` 12, `BEARDS` 5, `OUTFITS` 10, `HATS` 8, `CLOAKS` 6; `HEIGHT` 85..115, `BUILD` 70..130. `sanitize_look` wraps anything else. ws-render's person model should draw these counts (index 0 of beard, hat, cloak = none).
`PlayerProfile::kit` indexes `home::KITS`; `home::kit_items(kit) -> &[(key, count)]` gives the stacks (canonical SPEC keys) for whoever fills the pack at world start.

## Tuning
Sheet content geometry is `home_main.rs::inner()` (24 inset, 16 under the header). Tiles: `tile()`. Inspector width 320 (`home_library.rs::INSPECTOR`). Settings rows are capped to a 640 pt column.

## Known gaps
- No "Save as preset": there is no place to store user presets in `AppSettings` and no action for it.
- Import has no confirm step (the `UiAction` list has `ImportFile` only): ws-app validates and imports, the sheet shows the checklist and then offers Play / Play as a Fork.
- Creations cannot be renamed or favourited from the library (no action for either).
- `BringCreation(Thing)` carries no world id: from Home it means the last played world.
- Settings that ui.md lists but `AppSettings` lacks (aim assist, pad options, output device, caption split, crosshair, hold time) have no control.

## Looking at the menus without a GPU
`scripts/cargo-lock.sh run --release -p ws-ui --example home_shots -- <out dir> [scene prefix ...]` paints every screen at 1280x720 and 1920x1080 to PNG (62 images) from `demo_data()`. The painter is a stand-in: backdrop, thumbnails, thing icons and the person are placeholders; boxes, glass, shadows and text are the real draw list. `HomeUi::stage("worlds_delete")` etc. puts the menus in a named state (shots and tests only).
The Home scrim is drawn by `home_main.rs::scrim` (whole-device-pixel strips, no overlap, at most 2 alpha steps apart), not `Ui::scrim_left`; `home_scrim_has_no_seams_at_any_size` checks it. Pause can reuse it if `scrim` is made public.
Measured on the test Mac (M6): every sheet builds in 0.004 to 0.48 ms per frame (Creations with 507 cards is the slowest), 290 to 790 draw items, at 1280x720, 1920x1080 and 1024x640.
