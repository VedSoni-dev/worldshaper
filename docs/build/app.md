# ws-app: the `worldshaper` binary and `scripts/bundle.sh`

## Layout (crates/ws-app/src)
| File | Job |
|---|---|
| `main.rs` | arguments, subcommands, counting allocator |
| `host.rs` | winit 0.30 window: fullscreen, mouse capture, raw mouse motion, keys, dropped / opened files, frame pacing |
| `game.rs` | the core, no winit: sessions, input -> `Command`s, every `UiAction`, autosave, thumbnails, screenshots, governor hookup |
| `simthread.rs` | `ws-sim` thread: 20 TPS tick runner, column streaming, snapshot publish, checkpoint capture, export / fork |
| `syncworld.rs` | the same world driven synchronously (headless, `sim_only`) |
| `pool.rs` | priority worker pool (2 hot + cores-4 cold, P0..P3, caps 64/512/1024/2048) |
| `triple.rs` | lock-free snapshot triple buffer |
| `meshing.rs` | mesh director (scores, 24 in flight, 8 uploads or 2 MB per frame, 20 Hz / 5 Hz remesh limit) and LOD tile scheduler |
| `governor.rs` | quality steps, FPS cap, background throttle, battery, thermal |
| `camera.rs` `input.rs` `platform.rs` `shelf.rs` `uihost.rs` | camera maths, key codes and bindings, macOS calls, disk operations on `ws-io` threads, bridge to ws-ui |
| `soundscape.rs` | what the state and events sound like (docs/build/audio.md) |
| `hero*.rs` | the live scene behind Home (docs/build/hero.md) |
| `offer.rs` | price of a making while the player is still typing: `ws_create` quote on a short thread, 0.2 s after the last change |
| `mapper.rs` | the map picture: one column a frame within 3 columns of the player, kept in `<home>/cache/maps/<world>.map` |
| `beginner.rs` | the clueless newcomer of the bot |
| `bot.rs` `persona.rs` `headless.rs` `bench.rs` `soak.rs` `icon.rs` `offscreen.rs` | subcommands |

## Threads
`main` (events, UI, mesh scheduling, render), `ws-sim` (owns `World`), `ws-hot-0/1` + `ws-cold-N` (generation, meshing, LOD tiles), `ws-io` (one short thread per disk operation: list, import, export, fork, settings), ws-save's own save thread, ws-ai's threads, cpal's audio callback. QoS is set per thread (`platform::set_qos`).
- main -> sim: `Command` channel (1024; overflow is kept and retried), `SimCtl` (pause, save, persist, export, fork, stop).
- sim -> main: snapshots through the triple buffer (latest wins), everything else (`VoxelEvent`, `RenderEvent`, status) through one bounded channel (8192). When main is stalled by a system dialog the sim keeps a local queue and compacts it (newest handle per section; effects and sounds dropped), so nothing that carries state is lost.
- The sim thread never ticks while `World::ready()` is false: it raises missing columns to P0 and waits (counted as `stall`). It runs at most 2 ticks back to back and resets its clock when more than 150 ms behind (slow motion, counted as `slips`).
- Columns: `World::wanted()` -> pool job (`Generator::column`, then saved sections from the store laid over it, `recompute_height` + `light_alone`) -> `World::provide()`, at most 6 per tick once ready. Results are only provided while still wanted.
- The last `Command::Move` is re-sent every tick until main sends a new one, so a slow frame does not stop the player.
- **Terrain before the first tick.** ws-sim activates a provided column only inside a tick, so a paused world would show nothing. Until the first tick of a session the sim thread also sends each generated column's sections straight to main (version 0). The loading card and the Home backdrop are meshed from those; the sim's own section events replace them once it runs. The world's clock does not move while loading.
- Section events whose blocks and light are the same `Arc`s as before only update the version (ws-sim re-announces the neighbours of every new column; the mesh director already tracks new neighbours itself).
- Sections farther than `(R_UNLOAD + 3) * 32 * 1.42` m from the focus are forgotten by the mesh director even without a `ColumnGone` (previews of columns the sim never activated).

## Input
- Key code (`AppSettings::keys`, the `u16`) = macOS virtual key code; mouse buttons are `0x200 + n` (0 left, 1 right, 2 middle). `0xFFFF` = unbound. Names: `input::key_name`.
- Defaults: WASD, Space, Shift sprint, Control crouch, mouse dig / use / pick, Q drop, E pack, T talk, G describe, F fuse, R cast, X next spell, H history, M map, V camera, F1 hide HUD, F2 screenshot, Esc pause, Z fly. Fixed: F3 debug overlay, F11 fullscreen, double-tap Space toggles flying in Creative.
- Mouse look is applied to the camera on main in the same frame as the motion event; position comes from the snapshot (interpolated `prev -> pos`).
- Right button: `Use` when the target is an entity or a block with a role (and not crouching), else `Place` when the hand holds a block or something that places one, else `Use`. Held: repeats every 0.2 s.
- Left button: `Attack` when an entity is targeted, else `Dig(true)` until release.
- Every pressed action is also sent to ws-ui as `UiKey::Action`; ws-app itself only acts on movement, dig, use, pick, drop, hotbar, fly, camera, cast.

## Sessions
- Home shows a live view: the last world opened paused, or an unsaved Classic valley (same seed, so Play is instant: `SimCtl::Persist` gives it a folder). The camera drifts on a 40 m circle.
- Play -> Loading until the 7x7 columns around the player are meshed (`MeshDirector::progress`), or 20 s with more than half, or 45 s.
- Autosave: every 600 ticks, when a pausing overlay opens, when the window loses focus, before export / fork / quit. `Store::save` returning false keeps the dirty sections for a retry 20 ticks later; they stay readable by the generator through an overlay so an unloaded edited column comes back edited.
- Thumbnail: `Renderer::request_thumb` 20 s after entering a world, every 5 min, on pause and on quit; resampled from the renderer's 480x270 to ws-save's 384x216 (`game::fit_thumb`); it travels with the next checkpoint. World card image id = `game::thumb_id(world id)`.
- Save trouble: `Store::status()` failures and `take_notices()` repairs are shown once each as a toast.
- Home backdrop: `hero::Hero` (docs/build/hero.md) directs the camera, sky and cast while `mode == Home` and the world has started; before that, and during loading, the plain orbit in `camera.rs` is used.
- A panic on the sim thread or inside ws-save is caught: the world closes with a message and the menu stays up.
- SIGTERM / SIGINT quit normally (final save, AI helper processes stopped).

## AI
Started with `AppSettings::ai_provider` / `ai_model`, switched live with `Ai::set_provider`. `available()` and `provider_in_use()` go to `HomeData` once a second. `RenderEvent::Ai` -> `Ai::request`; replies -> `Command::Ai`. With no provider the request is answered `Failed` at once.
Describe-a-world: the built-in reading starts the world unless a provider is live, in which case the AI gets up to 8 s behind the loading card; the player's own mode, difficulty and AI switch are kept.
Bots, bench, headless and soak never create an `Ai` at all.

## Subcommands
```
worldshaper [file.world|file.wscreation] [--world <id|new>] [--workers hot,cold]
worldshaper bot --script <file> --shots <dir> [--home <dir>]
worldshaper headless --persona <name|all> --minutes <n> --json <out> [--seed n] [--truth "..."] [--speed pct] [--mode creative|peaceful] [--verbose]
worldshaper bench [--scenario a,b|all] [--runs 5] [--seconds s] [--ticks n] [--quick] [--fps 60] [--out file] [--compare base.json]
worldshaper bench-compare base.json new.json        (exit 1 = regression)
worldshaper soak --minutes <n> [--out soak.jsonl]
worldshaper icon --out <dir>
```
All four automation commands use a private `WORLDSHAPER_HOME` (bot: `<shots>/home`; bench and soak: a temp folder) and never read the player's settings or library.

### Bot script (one command per line, `#` comments, `"quotes"` keep spaces)
`size W H` · `home <dir>` · `world classic|new|home|seed <n>|<id>` (before the game starts; default `classic` = unsaved Classic valley)
`wait <s>` · `frames <n>` · `wait_ticks <n>` · `wait_playing [s]` · `wait_idle [s]`
`key <name> down|up` · `tap <name> [s]` · `action <Action> down|up|tap` · `mouse <dx> <dy>` · `look <yaw°> <pitch°>` · `cursor <x> <y>` · `click [left|right|middle] [s]` · `scroll <lines>` · `text <words>`
`cmd teleport x y z | time n | weather clear|cloudy|rain|storm|snow|fog|ash | skip n | give block|item <key> [n] | slot n | fly on|off | mode creative|survival|peaceful | say <words> | describe <words> | fuse a b | craft <recipe> | cast <spell> | respawn | place | use | pick | attack | dig on|off`
`ui play | home | resume | quit | screenshot | open <id> | new <name> | fork | export <path> | import <path>`
`strip <name> <frames> [every]` (contact sheet of the next frames at exactly 1/60 s each) · `catch <event> <name> [after] [timeout s] [before] [every]` (the frames around the next impact, kill, heavy, slash, telegraph, spell, topple, title, ripple, forming, bubble or toast)
`fight on|off [seconds between blows] [species]` (chase and strike; `wait` keeps fighting) · `wound <species> <pct>` (health of the nearest one, to see phases and endings) · `near villager|creature|item [dist]` then follows and faces it until `look` or `unwatch` · `tree [height]` · `calm motion|flashes|both|off` · `plain on|off` · `third on|off` · `cmd tie <card> <card>` · `ai <provider> [target]` at the top of a script (the only way a bot run gets an AI: `claude`, `chatgpt`, `local`, `agent <command>`, `server <address> [model]`; without a model the server's first one is used) · `stats` (audio, soundscape and event counts into the report)
`beginner <seed> <minutes>`: a newcomer with real keys and mouse; logs margin notes, deaths and `STUCK` (30 s with nothing new), a picture every 30 s
`shot <name>` (PNG in the shots folder) · `expect playing|home|alive|no_stall|tick_ge n|columns_ge n|meshes_ge n|target <text>|file <path>` · `log <text>` · `quit`
A `report.json` is written next to the shots; the exit code is 1 when any line failed.

### Headless personas
24: builder hunter liar pacifist arsonist farmer prophet explorer miner lumberjack fisher tamer thief wizard fuser dreamer hermit trader warrior gardener architect trickster healer sleeper.
Each is a weighted mix of activities (`persona.rs`) that only sees the snapshot and only sends `Command`s; decisions use the counter RNG, so a run repeats exactly. They start with a kit (`PlayerProfile::kit`) plus `CreativeGive` extras and may `Teleport` when lost. The JSON holds: first surprise / first history entry / first law (seconds), laws with causes, forming pressures, history tail, toasts, deaths, divergence (`ws_law::distance` start vs end), tick times, state hash, what the persona did.

### Bench
Render scenarios run the real game offscreen at 1920x1080, governor locked, paced at 60 fps (`--fps 0` = unpaced). `frame_ms` is main-thread time for a whole frame; `render_cpu_ms` / `render_gpu_ms` are what ws-render reports. `sim_only` runs 6000 ticks headless and must give the same `state_hash` in every run. Absolute gates (12.2) and `target_verified` are in the JSON; off an M1/8 GB the tick gate is the 4 ms proxy and the frame gate is not judged.
Compare: regress when a metric is more than 5% worse and more than 3x noise (1.4826 x MAD, with floors); 5% inside noise reruns that scenario with 10 runs, then blocks above 10%.

### Last bench (Mac mini M6, 2026-12-24 01:28, `--quick`, one run, other agents building; before the graphics round of that night)
| scenario | frame ms median / p99 | GPU ms | tick ms median / p99 | peak MB |
|---|---|---|---|---|
| valley_idle | 1.38 / 3.71 | 5.28 | 0.30 / 2.07 | 631 |
| fly_stream | 1.74 / 13.45 | 5.33 | 0.47 / 3.03 | 880 |
| dig_build | 1.25 / 5.76 (remesh p95 22.7) | 4.14 | 0.40 / 2.24 | 732 |
| crowd | 1.49 / 12.34 | 4.87 | 0.37 / 2.44 | 759 |
| flood_fire | 1.13 / 5.81 | 4.25 | 0.37 / 1.22 | 670 |
| cave_dense | 1.39 / 5.51 (1366 draws, gate 1200) | 5.34 | 0.34 / 0.97 | 665 |
| sim_only | | | 0.15 / 0.86 | 268 |
Launch to first frame 734 ms. World load 5.07 s (gate 5.0): the loading card was waiting for ~900 distant tiles; it now waits for near sections only.
Failing gates: hot allocations. Traced over 1200 frames: 166 of them per frame are inside `Renderer::frame` (wgpu's encoders and submits), the app, UI, sound and mesh director make none; about 8 per tick are in the sim.

## Tuning
`simthread.rs`: `AUTOSAVE_TICKS`, `MAX_COLS_IN_FLIGHT`. `meshing.rs`: `MAX_MESH_IN_FLIGHT`, `UPLOADS_PER_FRAME`, `UPLOAD_BYTES_PER_FRAME`, `NEIGHBOUR_WAIT_NS`, detail distance (`detail_m`). `governor.rs`: thresholds 0.90 / 0.65 of budget, 2 s / 10 s / 5 s. `game.rs`: memory shed ladder in `slow_tick` (1100 MB soft ceiling), `THUMB_EVERY_S`. `camera.rs`: `LOOK_SPEED`, bob, sprint FOV.

## Known gaps
- The map remembers at 2 m per pixel and at most 6000 columns per world.
- Occlusion (`WindowEvent::Occluded`) pauses the world; there is no "keep running in the background" switch in `AppSettings`.
- `AppSettings::battery_mode` is a bool: true = saver always on; false = on only while macOS Low Power Mode is on.
- Import shows three steps from two calls: `import_preview` (step 1), then `import` (steps 2 and 3 together; a failure is shown on step 2).
- Benchmark `crowd` and `flood_fire` can only use what `Command`s allow (options, placing blocks); there is no way to inject 512 synthetic laws or spawn 1536 entities directly.
- `hud.spell` (selected spell) has no `Command`; next-spell is kept in ws-app, `Cast` sends the chosen key and `GameUi::set_spell` tells the HUD.
- The open-file hook adds `application:openURLs:` to winit's delegate class; it only fires for the bundled app (a bare binary gets files as arguments).
