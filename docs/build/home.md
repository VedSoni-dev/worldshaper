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
`scripts/cargo-lock.sh run --release -p ws-ui --example home_shots -- <out dir> [scene prefix ...] [--plain]` paints every screen at 1280x720 and 1920x1080 to PNG (62 images) from `demo_data()` with the reference rasteriser `ws_ui::soft`. The backdrop is a stand-in for the hero scene; thumbnails, thing icons and the person are the rasteriser's placeholders. `HomeUi::stage("worlds_delete")` etc. puts the menus in a named state (shots and tests only).
The Home scrim is drawn by `home_main.rs::scrim` (whole-device-pixel strips, no overlap, at most 2 alpha steps apart), not `Ui::scrim_left`; `home_scrim_has_no_seams_at_any_size` checks it. Pause can reuse it if `scrim` is made public.
Measured on the test Mac (M6): every sheet builds in 0.004 to 0.48 ms per frame (Creations with 507 cards is the slowest), 290 to 790 draw items, at 1280x720, 1920x1080 and 1024x640.

## Art direction v2: things from the valley (docs/ART_UI.md)
The default look. The menus follow `ui.style()`: `ui.set_style(UiStyle::Plain)` (the Plain accessibility style) gives the v1 sheets back; all v1 code and tests are kept. Behaviour, data and actions are identical in both.
| Screen | Object | File |
|---|---|---|
| Home | a signpost: a squared post running out of the bottom of the frame, six boards pegged to it (Play is the big freshly painted one with the world's name in a hand), a small weathered Quit board. The pointed-at board swings out on a loose spring. No wordmark: the hero scene's voxel title is the title | `home_paper.rs::signpost` |
| New World | an open leather journal. Left page: how it begins (ringed in ink) and the chronicler's summary. Right page: a page per topic (Basics, World, Nature, People, Change, Rules), presets as "bundles of notes", Create World as a red stamp | `home_paper.rs::new_world` |
| Settings | the same journal: contents on the left, the topic's rows on the right | `home_paper.rs::settings` |
| Player | the live person standing free in the scene on a board; one pinned sheet of notes beside them | `home_paper.rs::player` |
| My Worlds | framed paintings leaning on shelves, names on scraps under the shelf edge, a pinned note for the chosen one | `home_shelf.rs::my_worlds` |
| Creations | paper cards pinned to a cloth board in a wooden frame, a pinned label for the chosen one | `home_shelf.rs::creations` |
| Import | a letter: checks ticked in ink, a wax seal when it passes | `home_shelf.rs::import` |
| Confirm | a small paper note (`craft::slip`), red tag to confirm | `home_craft.rs` |
`home_craft.rs` is the kit: `plank`, `peg`, `pin`, `paper`, `journal`, `ribbon`, `frame`, `rule`, `ink_ring`, `word` / `words_row` (a choice = a word ringed in ink), `tag` (stamped paper tag: `Stamp`, `Plain`, `Red`, `Quiet`), `slip`, `carved`, `on_paper`. They are built from the lead's materials (docs/build/ui-materials.md): wood, paper (deckle or cut), stitched leather, canvas, cloth, brass as `Sheet`s; rings, rules and stamp frames as `Ink`; the import seal as `Seal`. Handwriting is `Typeface::Hand` through `hand_in` / `hand_label` / `hand_par`; stamps are `Typeface::FellSc`. Boards, paintings and pinned cards hang a little off level with `ui.with_rot` (hit testing follows). Creations are ink `Sketch`es: the thing itself when the base registry knows it, else what its name and origin suggest, chosen once per list and cached. Shared v1 pieces (`tile`, `pick_grid`, `fact`, the settings rows, the option rows) check `ui.on_paper` and draw in ink.
`home::option_rows(ui, ed, s, cx, advanced, tab)` gives just the rows of one page, for callers with their own page switch (the journal uses it; `world_options` still draws Simple / Advanced itself).

### Signpost and the hero scene: the agreement proposed to the hero agent
**Drawn boards, not voxels, anchored to the screen.** Reasons: the hero camera travels and cuts between shots, so a post that is real geometry would leave the frame or need re-planting every shot; ws-render cannot set crisp text on 3D faces; hit testing stays exact and free. What ties it to the scene instead:
- `home::signpost_post(canvas) -> Rect` and `home::signpost_boards(canvas) -> [Rect; 7]` (canvas pt, pure) say exactly where it stands. Everything is left of 40% of the width (tested), which is the third `hero.md` already keeps calm.
- The post runs off the bottom edge, so it reads as planted in ground below the frame from any camera.
- Light: boards are lit from the upper left like every UI material. If the hero wants the post to belong more, it can (a) keep the ground behind `signpost_post` darker than the sky, (b) add a soft `Blot` shadow to the right of the post with the sun's colour, using the rects above. No call into ws-ui is needed.
- If the hero agent prefers a real post in a locked-off shot, the same two functions give the screen rects to project; say so in `docs/build/hero.md` and the boards can drop their drawn post and keep only the lettering and hit areas.
The signpost fades out while any journal, shelf or board is open (one strong object at a time) and takes no input then.

Measured in the valley style on the test Mac (M6), 500 creations and 65 worlds loaded: signpost under 700 draw items; sheets 160 to 1080 items; 0.003 to 0.40 ms per frame (Creations is the slowest; rows out of sight are skipped and the name sort is cached).
World option added since: `Opt::Powers` (Earned / From the start / None) on the People page.

## Round 3
- **Signpost lettering** is cut in and painted (`craft::painted`): cream `LETTER_CREAM` on the dark and weathered boards, umber `LETTER_UMBER` on the pale ones, dark green on the painted Play board. A test holds each pair at 4.5:1 or better against the board's mean colour (`craft::contrast`, `craft::tinted`) and checks that every word fits its board to the right of the post at 1280x720, 1920x1080 and 1024x640 (no ellipsis). The Quit board is 142 pt wide.
- **Intro** (`home_intro.rs`, first run only): the live valley tour plays under three captions, then "Start Tutorial". Skip or Escape leaves at any time. Reduce motion goes straight to the button.
- **First run** (`HomeData::first_run`): after the intro, instead of the signpost, the traveller standing in the scene and one pinned note: "Who goes there?", a name line, "Roll the dice" for the look, the stamp "Into the valley" (or Return) -> `Settings` + `Play`. An empty name becomes the default. "Other roads" shows the signpost. Asked once per run (`HomeUi` remembers).
- **Loading** (`home::loading(ui, &LoadingView { name, thumb, line, progress })`): the world's last picture in a leaning frame, its name on a scrap, the chronicler's latest line in the margin hand (`Typeface::Note`), a thread pulled across as the land arrives. ws-app calls it; it draws nothing else.
- **Bundles**: a mix that is not already a preset shows "Tie up as a bundle" on the Basics page -> a slip asks its name -> `UiAction::SavePreset(name, settings)`. Saved ones (`HomeData::presets`, 8 shown) sit with the built-in bundles; `apply_saved` takes their rules but keeps this world's land, seed and truth.
- **Creations**: "Bring into World" from Home with more than one world asks which (six most recent) -> `UiAction::BringCreationTo { thing, world }`; with one world it goes there; in game `BringCreation(thing)` as before.
- **Powers** (`Opt::Powers`, People page): Earned / From the start / None. In Creative the row reads "Everything unlocked" with the reason under it, and the summary says so.
- **Every tab in the real renderer**: `home_shots --bot <w> <h>` prints a bot script built from the live layout (`signpost_boards`, `craft::journal_pages`, `craft::words_rects`): all six New World pages, the three starts with typed words, the five Player tabs, My Worlds, Import, Creations, the seven Settings topics.
- **Imagination** now lists eight choices one line each (meaning under the chosen one, tooltip for the rest). "Any ACP agent": detected agents (`HomeData::agents`) with plain status, plus a command field (`ai_target`). "Any compatible server": address (`ai_target`) and an optional key. "Try it" emits `UiAction::TestAi`; `HomeData::ai_test` shows "Answered in 1.8 s" with the sample line, or "No answer" with the reason.
- **Real renderer**: every tab was run through the bot at 1920x1080 and 1280x720 (28 shots each, no failures) with `home_shots --bot`. Known: the bot's `scroll` did not move the journal pages, so the lower part of long pages (keys, rules, the fields under the provider list) was only seen in the reference rasteriser.
