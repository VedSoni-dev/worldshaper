# Performance architecture

Target: base M1 (4P+4E), 8 GB, 1080p, 12 chunks. All numbers below are **design budgets, unmeasured**. The only machine on hand is an M6/16 GB, so nothing here may be reported as verified on M1 (see 11.4).

## 1. Player-facing rules (what the player must never see)
1. **Never freeze.** Late world shows as fog and LOD terrain, never a hitch. Late sim shows as slow motion, never a skipped event.
2. **Edits feel instant.** A block the player breaks or places within 32 m is remeshed and on screen in <= 2 frames (p95 <= 35 ms).
3. **Quality drops are invisible steps**, one level at a time, at most one change per 5 s. The world itself never behaves differently because the Mac is hot.
4. **Mass events degrade by spreading slower, not by lagging.** A 10,000-block flood takes longer to settle; the frame rate stays.

## 2. The one rule that shapes everything: sim budgets count operations, never time
Decision 4 forbids wall clock in the sim, so the sim may not say "stop after 1 ms". Every sim cap is a **fixed operation count** in `limits` (cells, nodes, entities, rule ops per tick), calibrated so the count costs the budgeted time on M1. Work over the cap goes to a FIFO backlog processed next tick, in deterministic order. Wall time is measured for telemetry only. The quality governor (section 9) changes render and worker settings only; it never touches a sim constant.

## 3. Threads (M1 layout; own pool, not rayon, because jobs need priorities)
| Thread | Count | QoS (`pthread_set_qos_class_self_np`) | Role |
|---|---|---|---|
| `ws-main` | 1 | `QOS_CLASS_USER_INTERACTIVE` | winit events, UI, culling, wgpu encode, mesh upload |
| `ws-sim` | 1 | `QOS_CLASS_USER_INTERACTIVE` | fixed 20 TPS tick, owns world + streamer |
| `ws-hot-{0,1}` | 2 | `QOS_CLASS_USER_INITIATED` | jobs P0..P3 |
| `ws-cold-{0..3}` | `clamp(cores-4, 1, 6)` = 4 | `QOS_CLASS_UTILITY` | jobs P1..P3; P0 only when `job_q[0].len() > 2` |
| `ws-io` | 1 | `QOS_CLASS_UTILITY` | save journal, zstd, region files, import/export |
| `ws-ai-{0,1}` | 2 | `QOS_CLASS_UTILITY` | blocking `ureq` calls, cache lookups |
| audio | 1 | set by CoreAudio via cpal, do not change | callback: no locks, no alloc, no logging |

Main, sim and both hot workers fill the 4 P cores. `worldshaper --workers 2,4` forces this layout on bigger machines so benchmarks are comparable. Main/sim never take a lock a worker can hold (priority inversion onto an E core); all cross-thread traffic is the channels below.

## 4. Queues
| Name | From -> to | Payload | Cap | When full |
|---|---|---|---|---|
| `cmd_q` | main -> sim | `Command` | 1024 | main keeps it in a reused local Vec and retries next frame; Move/Look are coalesced to one per tick |
| `ext_cmd_q` | ai, io -> sim | `Command` | 64 | sender blocks |
| `snap` | sim -> main | `Snapshot` triple buffer | 3 slots | latest wins (lossy by design) |
| `evt_q` | sim -> main | `RenderEvent` | 8192 | sim drops, sets `Snapshot.resync = true`, then re-sends every loaded section handle at 256 per tick |
| `job_q[0..4]` | sim, main -> workers | `Job` | 64 / 512 / 1024 / 2048 | submitter keeps the job in its own pending heap and re-ranks next tick/frame |
| `col_done_q` | workers -> sim | `ColumnReady` | 64 | worker blocks |
| `mesh_done_q` | workers -> main | `MeshReady` | 64 | worker blocks (back-pressure from the upload cap) |
| `ai_req_q` | sim -> ai | `AiRequest` | 16 | request refused, procedural fallback runs at once |
| `io_q` | sim -> io | `SaveJob` | 256 | sim skips this autosave slice and retries next tick |
| `audio_q` | main -> audio | `AudioCmd` (own SPSC ring) | 256 | drop oldest ambient sound |

Job priorities: **P0** column gen/light the sim is about to block on; remesh of sections edited within 32 m. **P1** prefetch columns; remesh of other dirty sections in the frustum; first mesh of sections in the frustum. **P2** meshes outside the frustum, LOD tiles. **P3** pipeline warm-up, thumbnails. Every `Job` carries the `version` it was made for; a worker drops it unread if the section or column has moved on.

## 5. Snapshot handoff (sim -> render)
Two channels, because one must be lossy and the other must not be.
- **Continuous state: triple buffer.** Three preallocated `Snapshot`s and one `AtomicU8` (slot index + dirty bit). Sim fills the back slot (Vecs keep capacity, so no allocation), swaps it with the middle slot. Main swaps middle with front when dirty. No lock, no wait on either side.
- **Discrete events: `evt_q`**, lossless. Section handles, effects and sounds must not vanish when main skips a snapshot.

```rust
struct Snapshot { tick: u64, publish_ns: u64, resync: bool, player: PlayerView,
                  ents: Vec<EntRender>, env: EnvView, hud: HudView }      // POD only, no Strings
struct EntRender { id: u32, kind: u16, anim: u8, flags: u8, pos_prev: [f32;3], pos_curr: [f32;3],
                   yaw_prev: u16, yaw_curr: u16, tint: u32 }               // 40 bytes
enum RenderEvent { Section{ key: SectionKey, blocks: Arc<Section>, light: Arc<LightSection>, version: u32 },
                   ColumnGone(ColKey), Fx(FxEvent), Sound(SoundEvent) }
```
Each entity carries both `prev` and `curr`, so one snapshot is enough to interpolate and a skipped snapshot causes no jump. `publish_ns` is stamped by the tick runner, outside sim state. Render uses `alpha = clamp((now_ns - publish_ns) / 50e6, 0, 1)` and draws `lerp(prev, curr, alpha)`, so the world is shown up to one tick (50 ms) late. Camera yaw/pitch are applied on main the same frame as the mouse event and also sent as a `Look` command; only position lags.

Copy-on-write cost: after the sim sends a `Section` event, main holds an `Arc`, so the next edit clones the section (<= 64 KB, from `SectionPool`). That is at most one clone per dirty section per tick, capped by `MAX_DIRTY_SECTIONS_PER_TICK = 64` (worst case ~4 MB copied, ~0.4 ms). The mesher copies its 34^3 padded neighbourhood into worker scratch and drops all `Arc`s before meshing.

## 6. Chunk streaming scheduler
Distances are in columns (32 m), Chebyshev, measured from the player's column. All sets are functions of the player position in sim state, so they are identical on every machine.

| Constant | Value | Meaning |
|---|---|---|
| `R_TICK` | 4 (128 m) | blocks receive rule, fluid, fire and growth ticks |
| `R_BLOCK` | 6 (192 m) | sim reads these columns; individual entities exist here. 13x13 = 169 columns |
| `R_PREFETCH` | 7, plus 8 in the 3 columns ahead of velocity | requested early, not read by the sim |
| `R_UNLOAD` | 9 | dropped beyond this; `MAX_LOADED_COLS = 400` |
| `R_LOD` | 16 (512 m) | heightfield `LodTile`s only (1 KB each), no voxels |

`ColState`: `Absent -> Queued -> Generating -> Lit -> Ready -> (Unloading -> Absent)`. Gen and initial light are pure functions of (seed, column, saved edits), so finishing early or late cannot change the result. A column becomes sim-visible at the tick it enters `R_BLOCK`, never earlier.

**Blocking rule.** If a column inside `R_BLOCK` is not `Ready` at tick start, the sim does not tick. It raises that job to P0 and waits on `col_done_q`. Game time dilates; nothing is skipped. Counted as `sim_stall_ms`. The prefetch ring gives 32 m of warning: at the 20 m/s flight cap that is 1.6 s to produce <= 15 columns.

Streamer step (start of each tick, sim thread): apply <= 6 `ColumnReady`; unload <= 4 columns; submit missing columns sorted by `(ring, dot(velocity, dir) descending, ColKey)`.
Mesh director step (each frame, main thread): `score = dist2_m - 4096*in_frustum - 16384*edited_near`; submit lowest score first; at most 24 mesh jobs in flight. Upload cap per frame: 8 sections or 2 MB, whichever first. Remesh rate limit per section: 20 Hz within 48 m, 5 Hz beyond; newest `version` wins.

Assumed costs (P core): column gen 6 ms, light 3 ms, mesh 0.8 ms per non-uniform section (~3 per column). Estimated throughput ~250 columns/s with 6 workers. World load shows the first playable frame when the 49 columns within radius 3 are meshed and all `LodTile`s exist; the rest arrives behind fog.

## 7. Memory budget (process `phys_footprint`, which on Apple Silicon includes GPU memory)
| Subsystem | MB | Cap mechanism |
|---|---|---|
| Baseline: binary, dyld, Metal/wgpu, pipelines | 130 | <= 12 render pipelines |
| Voxel blocks + light, <= 400 columns | 110 | `MAX_LOADED_COLS`, uniform sections share one static |
| GPU terrain mesh slabs | 96 | 6 x 16 MB slabs, sub-allocated; assumes <= 8 bytes per quad |
| GPU LOD terrain + entity impostors | 24 | `R_LOD` |
| GPU render targets at 1080p | 80 | HDR colour 16, depth 8, shadow 2048^2 16, post 12, drawables 24, misc 4 |
| GPU textures (material table, noise, glyph atlas 2048^2) | 32 | fixed sizes |
| Entities SoA + spatial grid | 8 | `MAX_LOADED_ENTS = 1536` |
| Off-world regions + abstract villagers | 8 | 4096 regions |
| Villager minds | 16 | 256 villagers x 64 KB |
| Content, compiled rules, laws | 24 | `limits` caps |
| Snapshots x3 + event queues | 8 | fixed |
| Worldgen caches + `LodTile`s | 32 | LRU, 1024 tiles |
| Worker scratch arenas | 36 | 6 x 6 MB |
| Section and mesh pool free lists | 32 | trimmed above cap |
| Save/IO (zstd contexts, journal, region index) | 32 | fixed contexts |
| History log tail in RAM | 8 | older pages on disk |
| AI buffers + cache index | 12 | responses <= 256 KB |
| Audio (voices, synthesized sample cache) | 24 | LRU |
| UI CPU state + profiler rings | 12 | fixed |
| Fragmentation + untracked | 120 | gate: `global_live - sum(reported) < 150` |
| **Total planned** | **844** | |

Ceilings: **1100 MB** soft (shed ladder), **1300 MB** benchmark failure, 1500 MB brief limit. Shed ladder, one step per 2 s while over soft: trim pools; `R_LOD` 16 -> 10; free meshes not drawn for 10 s; `R_UNLOAD` 9 -> 8. None of these is read by the sim. Each subsystem implements `MemReport { fn bytes(&self) -> (MemTag, u64) }`; footprint is read with `task_info(TASK_VM_INFO).phys_footprint` once per second.

## 8. Time budgets
### 8.1 Tick: 8 ms hard, 6.7 ms planned
| # | Phase (`ProfId`) | ms | Deterministic cap |
|---|---|---|---|
| 1 | `sim.commands` | 0.2 | 256 commands per tick |
| 2 | `sim.streamer` | 0.4 | 6 column applies, 4 unloads |
| 3 | `sim.player` | 0.2 | n/a |
| 4 | `sim.ents_full` (T0) | 1.4 | 128 entities |
| 5 | `sim.ents_lod` (T1, T2) | 0.6 | 96 + 52 entities per tick |
| 6 | `sim.minds` | 0.6 | 8 thinks; 2000 A* nodes shared, 600 per request, resumable |
| 7 | `sim.rules` | 1.0 | `RULE_OPS_PER_TICK = 20_000` condition evaluations |
| 8 | `sim.water` | 0.6 | 2048 cell updates |
| 9 | `sim.fire` | 0.3 | 512 cell updates |
| 10 | `sim.growth` | 0.2 | ~450 random ticks |
| 11 | `sim.light` | 0.4 | 8192 BFS nodes |
| 12 | `sim.law` | 0.2 | Director: 1 slice of 500 ops every 20 ticks |
| 13 | `sim.snapshot` | 0.5 | 1536 entities, 64 dirty sections |
| 14 | `sim.journal` | 0.1 | hand `Arc`s to `io_q` only |
| | Slack | 1.3 | |

Tick runner: `next = t0 + tick * 50 ms`, sleep with `mach_wait_until`. If behind, run at most 2 ticks back to back. If behind by > 150 ms, set `next = now` (slow motion) and count `sim_slip`. No catch-up spiral.

### 8.2 Frame: 16.67 ms at 60 fps, p99 < 20 ms
| CPU on main | ms | | GPU pass | ms |
|---|---|---|---|---|
| events + input | 0.3 | | shadow (2 cascades) | 2.0 |
| snapshot acquire + interpolate | 0.4 | | opaque terrain | 4.0 |
| drain `evt_q` + mesh director | 0.4 | | LOD terrain | 0.8 |
| mesh upload (8 sections / 2 MB) | 1.0 | | entities (instanced) | 0.8 |
| culling: frustum + section visibility BFS | 1.0 | | water + transparent | 1.5 |
| encode terrain, LOD, entities, water, particles, sky | 3.1 | | particles + weather | 0.5 |
| UI | 0.8 | | fog, AO, tonemap | 1.5 |
| submit + present | 0.5 | | UI | 0.4 |
| **CPU total** | **7.5** | | **GPU total** | **11.5** |

Scene caps the renderer must hold at Q0: <= 1200 draw calls, <= 2.5 M triangles in view, <= 2x average overdraw from transparents.
Launch: only the window, device and menu pipeline are created before the first frame (target <= 1.2 s). Game pipelines and RON content compile on workers at P3 behind the menu.

## 9. Simulation LOD
Tier = function of integer Chebyshev block distance to the nearest player. Upgrade at the boundary, downgrade at boundary + 8 m.

| Tier | Distance | Cadence | What runs |
|---|---|---|---|
| T0 Full | <= 48 m | every tick | full physics and collision, pathfinding, all rules, animation state |
| T1 Reduced | <= 128 m | every 4 ticks, slot `id % 4`, dt x4 | ground-snap movement, follows existing path, rules with their cooldowns scaled |
| T2 Coarse | <= 192 m | every 20 ticks, slot `id % 20` | straight-line or nav-graph moves, needs decay, no collision, drawn as impostor |
| T3 Abstract | not loaded | creatures every 600 ticks, villagers every 200 | `RegionPop` counts per 128 m region with logistic growth and predation; `AbstractVillager` needs, job output, relationship drift |

- Caps: T0 128, T1 384, T2 1024. Overflow in a tier is demoted one tier, ordered by `(distance, id)`.
- Pinned to T0: anything the player targets, fights, talks to, or that is within 16 m.
- Villager thinks: due every 10 ticks (T0), 40 (T1), 200 (T2); 8 per tick from a queue ordered by `(due_tick, id)`. Daily schedule times are offset by `hash(id) % 200` ticks so a village does not replan in one tick at dawn.
- T3 -> loaded: materialize individuals from `RegionPop` with RNG `(seed, region, tick, slot)`. Loaded -> T3: fold back into counts; named villagers keep their full record.
- Entity neighbour queries use a 16 m uniform grid rebuilt each tick by counting sort (no allocation).

## 10. Spreading fire, water and growth across ticks
One mechanism, `SpreadWheel`: 64 slots (ticks), each a reused `Vec<CellPos>`. A cell is enqueued only when it or a neighbour changes; settled cells cost nothing. Each tick processes slot `tick % 64` up to the system cap; the remainder is moved in order to the next slot and counted in `spread_backlog`.

| System | Cell cadence | Cap per tick | Active-cell cap | Under load |
|---|---|---|---|---|
| Water | 5 ticks | 2048 | 65,536 global | backlog > 16,384 -> cadence 10 ticks until backlog < 4096; at the cap new spread fails (decision 5 budget) |
| Fire | 10..30 ticks, RNG per cell | 512 | 4096 per region, 16,384 global | burn-out timer always runs, so fire always ends |
| Growth | random ticks | 12 voxels in 1/4 of tickable sections, phase `(sx+sy+sz) % 4` | n/a | sections whose palette has no tickable prop are skipped |

Worked example: a dam break frees 40,000 water cells. 2048 per tick at 20 TPS = 40,960 cell updates per second, so each cell updates about once per second (once per 20 ticks) instead of every 5 ticks: the flood advances at one quarter speed while `sim.water` stays at 0.6 ms. Catch-up on load: a section with `last_tick` behind applies `min(elapsed, 24000)` ticks of growth in closed form (expected value plus RNG rounding), never by replaying ticks.

## 11. Pacing and quality on macOS
**FPS cap** (30 / 60 default / 120 / display). `PresentMode::Fifo`. If cap >= display refresh, vsync alone paces. Otherwise `ControlFlow::WaitUntil(next_frame)`, and `request_redraw()` once `now >= next_frame - 0.5 ms`; `next_frame += 1/cap`. No spin-waiting. Refresh rate from `MonitorHandle::refresh_rate_millihertz()`.

**Background** (winit `WindowEvent::Focused` / `Occluded`):
| State | Render | Sim | Workers |
|---|---|---|---|
| Focused | cap | 20 TPS | all |
| Visible, not focused | 15 fps | 20 TPS | cold only |
| Occluded or minimized | stopped (`ControlFlow::Wait`) | paused, unless setting "keep running" | idle; audio fades in 0.5 s |

**Battery mode** (Auto / On / Off; Auto = on when `IOPSGetProvidingPowerSourceType` reports battery, or `NSProcessInfo.isLowPowerModeEnabled`; polled every 5 s): cap 30 fps, quality floor Q2, 1 hot + 2 cold workers. Sim unchanged.

**Thermal** (`NSProcessInfo.thermalState`, polled every 2 s): nominal -> no floor; fair -> floor Q1; serious -> floor Q3; critical -> Q4 and cap 30.

| Q | Render scale | Draw distance | Shadows | LOD ring | Particles |
|---|---|---|---|---|---|
| 0 | 1.0 | 12 chunks | 2048, 2 cascades | 512 m | 100% |
| 1 | 0.85 | 12 | 1024, 2 cascades | 512 m | 75% |
| 2 | 0.75 | 10 | 1024, 1 cascade | 384 m | 50% |
| 3 | 0.67 | 8 | off (AO only) | 256 m | 25% |
| 4 | 0.5 | 6 | off | 192 m | off |

Governor: over the last 120 frames, `p95 > 0.90 * budget` for 2 s -> Q+1; `p95 < 0.65 * budget` for 10 s and above the floor -> Q-1; minimum 5 s between changes. `budget = 1000 / cap` ms. Draw distance changes what is meshed and drawn, never what is loaded inside `R_BLOCK`.

## 12. Benchmark mode
`worldshaper bench --scenario <name|all> --runs 5 --out bench/<sha>.json [--workers 2,4]`. Classic seed, scripted command log, fixed camera path, governor locked at Q0, 1920x1080, `PresentMode::AutoNoVsync`, first 3 s of each run discarded, one warm-up run discarded.

| Scenario | Content | Main gate |
|---|---|---|
| `boot` | process start -> first menu frame | < 3000 ms |
| `load_classic` | Play -> first playable frame | < 5000 ms |
| `valley_idle` | stand at spawn 30 s | frame p99, 0 hot allocations |
| `fly_stream` | 20 m/s for 60 s, 90-degree turn every 15 s | `sim_stall_ms = 0`, columns/s |
| `dig_build` | 20 edits/s for 30 s within 8 m | remesh latency p95 <= 35 ms |
| `crowd` | 1536 entities, 60 villagers, 512 synthetic laws | tick p99 |
| `flood_fire` | 64 water sources on a hill + 32x32 forest fire | tick p99, frame p99 |
| `cave_dense` | camera path through caves | culling: draw calls <= 1200 |
| `sim_only` | headless, 6000 ticks of crowd + flood | tick p99, `state_hash` |

```json
{ "schema": 1, "git": "2f104c8", "hardware": { "model": "Mac17,2", "chip": "Apple M6", "cores": "8P+4E", "ram_gb": 16,
    "os": "27.0", "display": "1920x1080@60", "power": "ac", "target_verified": false },
  "scenarios": { "valley_idle": { "runs": 5, "thermal_start": "nominal", "thermal_end": "nominal",
    "frame_ms": { "median": 6.1, "mad": 0.05, "p95": 7.0, "p99": 8.2, "max": 11.9 },
    "tick_ms":  { "median": 2.4, "mad": 0.03, "p99": 3.9 }, "tick_phase_ms": { "sim.rules": 0.61 },
    "mem_peak_mb": 702, "hot_allocs_per_frame": 0, "hot_allocs_per_tick": 0, "sim_stall_ms": 0,
    "draw_calls": 640, "tris": 1400000, "state_hash": "9f3c..." } } }
```
(Values above show the format only. They are not measurements.)

**12.1 Regression compare.** `worldshaper bench-compare base.json new.json`, exit code 1 blocks the wave. Per metric, `value` = median of runs, `noise = 1.4826 * MAD`.
- `delta = new - base`. **Regress** when `delta > 0.05 * base` and `delta > 3 * max(noise_base, noise_new, floor)`. Floors: frame 0.15 ms, tick 0.05 ms, memory 8 MB, load 50 ms.
- `delta > 5%` but inside noise -> rerun that scenario once with 10 runs. Still ambiguous: block if `delta > 10%`, otherwise `warn`.
- Files are comparable only if `schema`, `model`, `ram_gb`, OS major, `display` and `--workers` match. Otherwise the result is `incomparable` and a new baseline `bench/baseline-<model>.json` is recorded.
- A run is `tainted` and repeated when thermal state is not nominal at start (wait up to 120 s first) or the Mac is on battery.

**12.2 Absolute gates** (block regardless of baseline): tick p99 >= 8 ms; memory peak >= 1300 MB; `state_hash` differs between runs; hot allocations per frame or tick != 0 in `valley_idle`, or more than 64 in total in any other scenario.

**12.3 Target honesty.** `target_verified` is true only when `chip` is M1 and `ram_gb` is 8. On any other machine the frame gate is reported as `reference-only` and a proxy gate of half the budget is used (frame p99 < 10 ms, tick p99 < 4 ms). The factor 0.5 is a guess at the M6/M1 gap, not a measurement; replace it the first time an M1 is measured.

## 13. Soak test
`worldshaper soak --minutes 120 --bot mixed --seed classic`. The bot, driven by seeded commands, loops: walk, dig, build, fight, talk, fuse (procedural path), autosave every 5 min, teleport 2 km every 10 min then stand still 20 s, export + import the world at minute 60. Sample every 10 s to `soak.jsonl`: footprint, `MemReport` per tag, pool occupancy, queue depths, entity counts per tier, loaded columns, GPU slab bytes, tick p99, frame p99, backlog sizes, history and save sizes.

Pass when all hold: footprint slope after minute 15 < 10 MB/hour (least squares) and peak < 1300 MB; no `MemTag` rises in 6 consecutive 10-minute windows; tick p99 of the last 10 min <= 1.15x tick p99 of minutes 15..25; no single stall > 250 ms; at the end of every 20 s idle checkpoint all `job_q` are empty, `spread_backlog = 0` and loaded columns <= 400. Lengths: 10 min per wave, 120 min nightly, 8 h before release.

## 14. Profiling hooks
- `prof_scope!(ProfId::SimWater)`: writes `(id: u16, thread: u8, start_ns: u64, dur_ns: u32)` to a per-thread ring of 16,384 records. Always compiled, about 50 ns per scope, no allocation. Limit 200 scopes per frame per thread; never inside per-voxel or per-entity loops.
- `counter!(Counter::ColsLoaded, n)`: atomics sampled once per frame.
- Overlay (F3): frame and tick graphs, tick phase bars against the table in 8.1, queue depths, memory by tag, Q level, thermal state, tier counts.
- F4 or `--trace out.json`: dump the last 10 s of all rings as Chrome trace JSON (opens in Perfetto).
- GPU: per-pass timestamps through wgpu `timestamp_writes` when `Features::TIMESTAMP_QUERY` is present, bench and overlay only.
- Cargo feature `prof-signpost`: mirror scopes to Instruments' Points of Interest. The exact FFI must be checked when implemented.

## 15. Allocation tracking in hot paths
`#[global_allocator] CountingAlloc` in ws-app wraps `System`. It keeps `LIVE_BYTES` and `ALLOC_COUNT` atomics plus `const`-initialised thread-locals `HOT_DEPTH: Cell<u32>` and `HOT_ALLOCS: Cell<u32>`. `hot_scope!()` returns a guard that raises `HOT_DEPTH`; any `alloc` or `realloc` while it is > 0 increments `HOT_ALLOCS`. With feature `alloc-trap` (debug and bench builds) the first hit after warm-up captures a backtrace and panics.

Hot zones: the whole sim tick after tick 200; the frame from snapshot acquire to submit after frame 600; the mesher inner loop; the audio callback (always trapped). Supporting pools: `TickArena` (4 MB bump, reset per tick), `FrameArena` (2 MB bump, reset per frame), per-worker `MeshScratch` (6 MB), `SectionPool` (size classes 16 / 32 / 64 KB). UI text is written with `write!` into reused buffers; `format!` is banned in hot zones.

## 16. Likeliest performance traps, ranked
1. **Remesh thrash from fluids and fire.** One moving water cell remeshes a whole 32^3 section and its neighbours 20 times a second. Fix: version coalescing, the 5 Hz far limit, and a separate water mesh so opaque geometry is not rebuilt.
2. **Rule cost growing with every law.** After 5 hours there are hundreds of rules. Rules must be indexed by trigger kind and a 64-bit "props present" mask, never scanned. `crowd` runs with 512 synthetic laws to catch this.
3. **Sim blocked on chunk generation** (the price of determinism). Fix: prefetch ring, P0 lane, `fly_stream` gate of zero stall.
4. **Light floods.** If rules read light ("hunt in the dark"), light is sim state and must use the 8192-node deterministic cap with a FIFO backlog. Sky-light rescans after tall builds are the worst case.
5. **Copy-on-write clone storms** when render or a mesh job holds `Arc`s during a mass edit. Fix: scratch copy, 64 dirty sections per tick.
6. **Hash lookups per voxel.** `get_block(x, y, z)` through a map in inner loops. Use a dense 32x32 column window indexed by offset and a cached 3x3x3 section cursor (maps with unordered iteration are banned in the sim anyway).
7. **wgpu object churn.** A buffer or bind group per section, or > 1200 draws. Fix: slab buffers, one bind group, base-vertex draws.
8. **Runtime-created blocks rebuilding global state.** A new block must be one row in a material storage buffer, never an atlas rebuild or a re-mesh of the world.
9. **Synchronized villagers.** Everyone replans at dawn; long A* paths. Fix: hashed offsets, resumable node budget.
10. **Transparent overdraw** on a tile-based GPU: water, alpha-tested leaves, rain. Leaves should be opaque geometry; detail geometry only within 32 m.
11. **Save hitches.** Serializing or compressing on the sim thread. The sim only hands `Arc`s to `ws-io`.
12. **Hidden allocation in the UI and snapshot** (`format!`, `String` in HUD, `Vec` growth). Caught by section 15.
13. **E-core demotion and priority inversion.** A missing QoS call or a shared mutex puts main or sim behind a utility thread.
14. **O(n^2) entity sensing.** Fixed by the counting-sort grid.
15. **Unbounded growth over hours**: history log, AI cache, off-world regions, pool free lists. Caught by the soak test.

## Interfaces (assumed from other topics)
- ws-types (orchestrator): `ProfId`, `Counter`, `MemTag` enums; `prof_scope!`, `counter!`, `hot_scope!`; `trait MemReport`; `limits::{R_TICK, R_BLOCK, R_PREFETCH, R_UNLOAD, R_LOD, MAX_LOADED_COLS, MAX_LOADED_ENTS, MAX_DIRTY_SECTIONS_PER_TICK, RULE_OPS_PER_TICK, WATER_CELLS_PER_TICK, FIRE_CELLS_PER_TICK, LIGHT_NODES_PER_TICK, ASTAR_NODES_PER_TICK, TIER_CAPS}`; `Snapshot`, `EntRender`, `RenderEvent`, `SectionKey{cx, sy, cz}`, `ColKey{cx, cz}`.
- ws-voxel: `Section` (palette widths 0 / 4 / 8 / 16 bits) and `LightSection` (1 byte per voxel) behind `Arc`, each with `version: u32` and `tickable: bool`; `mesh(padded: &[u16; 34*34*34], light, scratch: &mut MeshScratch) -> MeshData` with separate opaque and water outputs and <= 8 bytes per quad; `SectionPool`.
- ws-gen: `gen_column(seed, ColKey, edits) -> Column` and `gen_lod_tile(seed, ColKey) -> LodTile`, both pure and callable from any worker.
- ws-sim: `tick(&mut World, &[Command])` with the phase order of 8.1; `SpreadWheel`; `Tier` on every entity; `RegionPop`, `AbstractVillager`; `World::state_hash() -> u64`.
- ws-mind: `think(villager, budget_nodes)` resumable; due-tick queue.
- ws-render: accepts `Snapshot` + `RenderEvent`; exposes `QualityLevel` setter, slab allocator stats, per-pass GPU times, draw call and triangle counts.
- ws-save: `SaveJob { sections: Vec<Arc<Section>>, journal: Vec<Command> }` consumed on `ws-io`.
- ws-app: subcommands `bench`, `bench-compare`, `soak`; flags `--workers`, `--trace`; owns `CountingAlloc`, tick runner, governor, power and thermal polling.

## Open conflicts
1. **Light as sim state.** If creature or law rules read light, light must run inside the tick under an operation cap (this design). If lighting design computes it on workers, results would depend on timing and break replays.
2. **Blocking on columns.** The streaming design may prefer "tick what is loaded". That is not deterministic. This design blocks instead.
3. **Governor vs world options.** "Creature density" and "villager count" are world options changed by `Command`; the governor must never lower them for performance.
4. **Entity caps vs divergence.** `MAX_LOADED_ENTS = 1536` and the tier caps bound how large a spawned plague or army can appear near the player; ws-law budgets must fit inside them.
5. **Decision 3 says "interpolates"** without saying where `prev` lives. This design stores `prev` and `curr` in each snapshot; ws-render must not keep its own history.
6. **Crate list is fixed**, so profiling and allocation macros have to live in ws-types, which only the orchestrator edits.
7. **Detail geometry and painterly leaves** (decision 8) fight the triangle and overdraw caps in 8.2.
8. **Menu live view of the last world** competes with launch < 3 s; it must load after the first menu frame.

## Tests
1. **Determinism under starvation.** Run `sim_only` with `--workers 2,4` and with `--workers 1,0` plus an injected 20 ms delay per job: `state_hash` at tick 6000 is identical.
2. **Snapshot loss.** Main thread sleeps 500 ms mid-run: no entity jumps more than `speed * 0.05 s + 0.1 m` between consecutive drawn frames, and every section's rendered `version` equals the sim's within 1 s.
3. **`evt_q` overflow.** Set the cap to 8, edit 500 sections: `resync` fires and all rendered versions converge within 3 s.
4. **Zero hot allocations.** `valley_idle` with `alloc-trap` completes; `hot_allocs_per_frame` and `hot_allocs_per_tick` are 0.
5. **Flood stays in budget.** `flood_fire`: `sim.water` processes <= 2048 cells every tick, backlog reaches 0 within 120 s, tick p99 < 8 ms.
6. **Tier caps.** Spawn 2000 creatures within 48 m: T0 count == 128, loaded entities <= 1536, overflow order equals sort by `(distance, id)`.
7. **No stall while flying.** `fly_stream`: `sim_stall_ms == 0` and no column inside `R_BLOCK` is ever not `Ready` at tick start.
8. **Governor.** Feed a synthetic p95 of 1.2x budget: Q rises one level per >= 5 s and stops at Q4; feed thermal `serious`: floor is Q3; `state_hash` matches a run with the governor locked at Q0.
9. **Compare tool.** Synthetic pairs: +4% -> pass; +6% with noise 0.1% -> block; +6% with noise 5% -> rerun then warn; different `model` -> `incomparable`.
10. **Memory accounting.** After `load_classic`, `sum(MemReport)` is within 150 MB of `phys_footprint` and no tag exceeds its row in section 7.
