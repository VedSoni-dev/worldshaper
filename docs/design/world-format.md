# World format: saving, sharing, forking (`ws-save`)

Player view: the world is never "unsaved". Quit, crash or power loss costs at most 30 s. A world is one file you can send to a friend; opening it shows a card (picture, "Day 212 · 37 laws · by Mira · Classic valley → Moon Cult → yours") before anything loads. Import always makes *your* copy; the sender's file is never modified. A damaged piece of world regrows from the seed instead of refusing to load.

All sizes below are constants in `ws-types::limits` (prefix `SAVE_`). All integers little-endian. Hash = BLAKE3; "h64" = first 8 bytes, "h128" = first 16. Timing numbers marked *est.* are estimates to be confirmed by the wave benchmark, not measurements.

## 1. Disk layout

Root = `$WORLDSHAPER_HOME` if set (tests, bot), else `~/Library/Application Support/Worldshaper/`.

```
settings.ron            app settings (§10)
profile.ron             player profile (§10)
presets/<slug>.ron      user world-option presets
worlds/<uuid>/
  world.lock            flock(LOCK_EX|LOCK_NB) while open; second instance gets "already open"
  state.bin             WSFILE kind=Local: META, RULES, STATE, ENTITIES, MINDS  (the commit point)
  state.prev.bin        hard link to the previous committed state.bin
  history.log           append-only framed HistoryEntry records
  thumb.bin             WSFILE kind=Local: THUMB only
  regions/<rx>.<rz>.wsr append-only section records; region = 16x16 columns (rx = cx >> 4)
creations/<h128 hex>.wscreation   Creations library (§8)
imports/tmp-<uuid>/     import staging; deleted on launch if present
backups/<uuid>-s<schema>/         clonefile copy made before a migration (keep 1 per world)
cache/ai/               owned by ws-ai; never read by ws-save, never exported
```
No file or directory name is ever derived from a string inside a file: names are UUIDs, hashes and integers we generate. Deleting a world moves its directory to the macOS Trash (`NSFileManager trashItem`), never `rm`.

## 2. What is stored

| Part | Where | Notes |
|---|---|---|
| Seed, settings, `gen_version`, `content_version`, lineage, stats | META | small, read alone for My Worlds |
| Builtin name table, runtime content defs, laws | RULES | ids 0..4095 by key string, 4096..6143 by full def |
| Tick, weather, time, budgets, player (pos, inventory, health) | STATE | player *appearance* is not here; it comes from `profile.ron` |
| All creatures/villager bodies (near and far) | ENTITIES | global list, cap 16,384 |
| Villager minds | MINDS | cap 1,024 |
| History | `history.log` / HISTORY | cap 50,000 entries; committed length lives in STATE |
| Edited sections (voxels + block data) | region records / CHUNKS | only sections that differ from generation; light is **not** stored |

A section becomes "edited" the first time any Command or rule effect changes it; it stays stored forever (no diff-back-to-generated check). Unedited terrain is regenerated from `(seed, gen_version)`.

## 3. Container: WSFILE

Used for `state.bin`, `thumb.bin`, `.world`, `.wscreation`. One parser, one validator.

```
Header (32 B)
 0  [8] magic  = "WSFILE\x1A\n"
 8  u16 format_version = 1
10  u8  file_kind      1=World 2=Creation 3=Local
11  u8  section_count  1..=16
12  u32 flags          must be 0
16  u64 file_len       must equal real length
24  u64 table_hash     h64 of header[0..24] ++ section table
Section table: section_count x 40 B
 0  u16 kind           §3.1
 2  u16 schema         payload schema version
 4  u8  codec          0=raw 1=zstd
 5  u8  flags          bit0 = optional (unknown kind may be skipped); other bits 0
 6  u16 reserved = 0
 8  u64 offset
16  u64 stored_len
24  u64 raw_len        (= stored_len when codec=0)
32  u64 hash           h64 of stored bytes
Payloads, back to back in table order
Trailer (32 B): BLAKE3 of bytes [0, file_len-32)    -> snapshot_hash = first 16 B
```
Table rules: kinds unique; entries sorted by offset; first offset = `32 + 40*n`; each offset = previous end; last end = `file_len - 32`. Any violation = reject.
Header + table are ≤ 672 B, so the preview card (META + THUMB) is read and verified without touching the rest.

### 3.1 Section kinds and caps

| kind | Name | codec | raw cap | Required in .world | Payload |
|---|---|---|---|---|---|
| 1 | META | raw | 64 KiB | yes, first | postcard `WorldMeta` |
| 2 | THUMB | zstd | exactly 331,776 B | yes, second | RGBA8 384x216, row-major, sRGB, alpha ignored |
| 3 | RULES | zstd | 16 MiB | yes | postcard `RulesBlob` |
| 4 | HISTORY | zstd | 16 MiB | yes | postcard `Vec<HistoryEntry>` |
| 5 | STATE | zstd | 1 MiB | yes | postcard `SimGlobals` |
| 6 | ENTITIES | zstd | 4 MiB | yes | postcard `Vec<EntitySave>` |
| 7 | MINDS | zstd | 16 MiB | yes | postcard `Vec<MindSave>` |
| 8 | CHUNKS | raw | 224 MiB | yes (may be empty) | section records §4, sorted by (cx, cz, sy), `gen`=0 |
| 9 | JOURNAL | zstd | — | reserved, optional | command log for multiplayer/replay; not written in v1 |
| 16 | DEFS | zstd | 1 MiB | creation only | §8 |
| 17 | STRUCTURE | zstd | 2 MiB | creation only | §8 |

THUMB is raw pixels on purpose: no image decoder ever touches untrusted bytes. Whole-file caps: `.world` ≤ 256 MiB, `.wscreation` ≤ 4 MiB, sum of all raw_len ≤ 1 GiB.

## 4. Section record and region file

Region file = 16 B header (`"WSRG"`, u16 version=1, u16 0, i32 rx, i32 rz) then records back to back.

```
Record header (32 B)
 0 u8  kind = 1 (Section)     4 i32 cx        16 u32 raw_len    (≤ 80,000)
 1 u8  schema                 8 i32 cz        20 u32 stored_len (≤ 80,000)
 2 u8  codec = 1 (zstd)      12 u32 gen       24 u64 hash = h64(header[0..24] ++ payload)
 3 u8  sy  (0..=7)
payload: zstd( SectionSave )
```
`SectionSave` raw layout (owned by ws-voxel, validated here): `u16 palette_len (1..=8192)`, `u8 bits (0 if palette_len==1, else ceil(log2(palette_len)), max 13)`, `palette_len x u16 BlockId`, `ceil(32768*bits/8)` index bytes (x + z*32 + y*1024 order), `u16 block_data_count (≤ 256)`, then `block_data_count x { u16 local_index, postcard BlockData }` sorted by local_index.

`gen` = checkpoint number that wrote the record. Loader rule: **a record is live iff gen ≤ committed and it is the newest such record for its key.** Records with gen > committed are a torn checkpoint and are ignored. A record whose hash fails ends the scan of that file (torn tail); everything after it is dropped at the next compaction.

Index: per open region, `BTreeMap<(cx,cz,sy), RecLoc{offset, stored_len, gen}>` built by one sequential read on first touch (on a chunk worker, never main/sim). LRU of 32 open regions.
Compaction (save thread, right after a commit, max one region per checkpoint): when dead bytes > 50% and file > 1 MiB, or file > 64 MiB. Write `<name>.tmp`, keeping per key the newest record with gen ≤ committed **and** the newest with gen ≤ committed−1, fsync, rename, swap index under its write lock. Readers holding the old fd finish safely.

## 5. Autosave (no blocked frame, no blocked tick)

New thread `save` (QoS utility) owned by ws-save; talks to Sim over `crossbeam_channel::bounded::<SaveJob>(1)`.

Dirty tracking in Sim: `dirty: BTreeSet<SectionKey>` (ordered so file bytes are reproducible), inserted on every section COW write. Evicting a dirty section from memory moves its `Arc<Section>` into `Store.overlay` (read-your-writes for chunk workers) until committed.

| Trigger | Behaviour |
|---|---|
| every 600 ticks (30 s) | checkpoint |
| pause menu opened, app deactivated/hidden | checkpoint now |
| before Export / Fork / world switch | checkpoint, wait for commit on the *calling job thread*, not on main |
| overlay > 64 MiB or dirty > 20,000 | checkpoint now |
| quit | checkpoint; main shows "Saving…" and waits ≤ 5 s, then exits anyway (worst case: last checkpoint) |

Capture, on the sim thread at end of tick T (budget 0.3 ms, asserted in bench):
1. `sections = dirty.iter().map(|k| (k, arc_clone))` — pointer clones only.
2. Clone `SimGlobals`, entity array, minds, rules (all behind `Arc` + copy-on-write in ws-sim, so this is ref-count bumps; worst case one 2.4 MiB memcpy).
3. `history_new` = entries appended since the last capture.
4. `try_send(SaveJob{gen: committed+1, tick: T, ..})`. If the channel is full (previous job still running) do nothing and retry in 20 ticks; `dirty` is cleared only when a send succeeds.

Save thread, per job:
1. Encode + zstd level 3 each section, append to its region file; append `history_new` to `history.log`.
2. `fcntl(F_BARRIERFSYNC)` every touched region file and `history.log`.
3. Write `state.tmp` (STATE carries `committed = gen`, `history_len_bytes`), `F_FULLFSYNC`.
4. `link(state.bin, state.prev.bin)` (replace), `rename(state.tmp, state.bin)`, fsync the directory. **This rename is the commit.**
5. Update indexes, drop overlay entries with gen ≤ committed, maybe compact one region, publish `SaveStatus::Saved{tick, ms, bytes}`.

Worked example (*est.*): 150 dirty sections → capture ~0.05 ms on sim; save thread ~12 ms encode + 20–40 ms fsync; ~270 KiB appended. A 5 h world: ~6,000 edited sections ≈ 11 MiB regions, `state.bin` ≈ 400 KiB, history ≈ 1.2 MiB, export ≈ 12 MiB.

Thumbnail: render thread, on request from save thread at most every 5 min and at pause/quit, renders the current view without UI to 384x216 and reads it back asynchronously; save thread writes `thumb.bin` atomically. Not part of the commit; a missing thumb shows a generated gradient from the seed.

Failure: any IO error → `SaveStatus::Failed(SaveError)`, HUD banner "Can't save: disk full" etc., retry every 5 s, dirty set and overlay retained. Never panic, never drop edits silently.

## 6. Loading and crash recovery

```
open(world): lock -> read state.bin (table_hash, section hashes, trailer)
   ok        -> committed = N
   bad       -> read state.prev.bin -> committed = N-1, toast "Restored the previous save"
   both bad  -> world listed as Damaged; offered "Restore backup" if backups/ has one
truncate history.log to STATE.history_len_bytes; drop state.tmp and *.wsr.tmp
sections load lazily: overlay -> region index -> else generate from seed
bad section record (hash/zstd/validation) -> generate from seed, append History entry
   "A piece of the valley was lost and regrew" (Cause::Damage), keep playing
```
Local files go through the same `decode_validated` functions as imports (§9); the only difference is that failures are repaired instead of rejected. World load reads only `state.bin` + the tail of `history.log` + regions around the player.

## 7. Export, import, fork, lineage

```rust
struct WorldMeta { world_id: Uuid, name: String, author: String, created_unix: u64,
  app_build: u32, content_version: u32, gen_version: u16, seed: u64, tick: u64,
  settings: WorldSettings, lineage: Lineage, stats: WorldStats, headlines: Vec<String> /* ≤3 */ }
struct Lineage  { origin_id: Uuid, origin_name: String, depth: u16, ancestors: Vec<ParentRef> /* ≤32, newest last */ }
struct ParentRef{ world_id: Uuid, snapshot_hash: [u8;16], tick: u64, name: String, author: String }
struct WorldStats { edited_sections: u32, laws_active: u16, laws_total: u16, runtime_blocks: u16, creatures_defs: u16, villagers: u16, play_ticks: u64 }
```
`world_id` is random (OS RNG) and never feeds the sim RNG, so a fork replays identically to its parent for identical commands.

**Export** (job thread): checkpoint → write `<dest>.tmp-<uuid>` next to the destination → META, THUMB, small sections at zstd level 9, CHUNKS by copying live records in sorted order with `gen` rewritten to 0 and hash recomputed (no recompression) → trailer → fsync → rename. No `exported_at` field: exporting the same checkpoint twice yields identical bytes. If over a cap, export fails before writing with "This world is 31 MB too big to share".

**Import** state machine: `Idle → Sniff → Preview → Importing{progress, cancelable} → Done(world_id) | Rejected(ImportError)`.
- Sniff: read header + table + META + THUMB only (≤ ~470 KiB of file), validate, show the card. Double-click never auto-plays.
- Importing: full validation (§9) streamed into `imports/tmp-<uuid>/` as a normal world directory, then one `rename` into `worlds/`. Cancel or crash leaves only a tmp dir that launch deletes. Target ≤ 30 s for a maximum-size file on M1 (*est.*).
- **Import is always a fork.** New `world_id`; `ancestors.push(ParentRef{file's world_id, file's snapshot_hash, tick, name, author})`; `depth += 1`; if ancestors > 32 drop index 1 (index 0, the origin, is kept). Importing the same file twice gives two independent worlds.

**Fork this world** (My Worlds or pause menu): checkpoint → `clonefile(2)` the world directory (APFS copy-on-write, near-instant; fall back to file copy) → rewrite `state.bin` with new id and lineage, `snapshot_hash` = h128 of the parent's `state.bin` trailer → name "<name> (fork)".
On first tick of any fork, ws-save submits `Command::WorldForked{parent: ParentRef}`; ws-law records it in History ("This world split from *Moon Cult* on day 212"). History, laws and locks carry over unchanged.

`ImportError`: `NotAWorldFile, TooNew{file, ours}, TooLarge{what, cap}, Corrupt{section}, Invalid{section, reason}, UnknownGen(u16), DiskFull, Cancelled`. Each has one plain-language sentence; `Invalid.reason` is from a fixed enum, never a string from the file.

## 8. Creation files (`.wscreation`)

WSFILE kind=Creation: META (`CreationMeta{name, author, kind: Block|Creature|Item|Spell|Building, source_world: Uuid, content_version}`), THUMB, DEFS, optional STRUCTURE.
- DEFS: `Vec<ContentDef>` = the creation plus the dependency closure of everything its rules reference (≤ 32 defs, else "too tangled to save"). Refs inside the file are **file-local indices** `ContentRef{kind, id: 0..31}` or builtin keys; world ids never appear.
- STRUCTURE (buildings): box ≤ 64x64x64, local palette (≤ 256 entries, each a builtin key or DEFS index), 8-bit indices, zstd.
- Library filename = h128 of canonical DEFS+STRUCTURE bytes, so saving the same thing twice dedups.
- Bringing into a world: validate (§9), then `Command::ImportCreation{defs, structure}`; ws-create allocates new runtime ids (fails cleanly with "This world is full of inventions" at 2,048), rewrites every ref through `VisitRefs`, and reuses an existing def when its h128 already exists in the world. Budgets on imported rules are reset to full, then clamped by `limits`.

## 9. Untrusted input: the complete list

Policy: **integrity or structure wrong → reject the file. Number out of range → clamp. Dangling reference → drop that item.** All three are pure functions of the bytes, so every machine loads the same world. Nothing in a file is executed, used as a path, URL, format string or shell argument.

Decompression (zip-bomb defence):
1. Check `raw_len` against the per-kind cap *before* allocating or decoding.
2. zstd streaming decoder, `window_log_max` = 23 for sections, 17 for records; dictionaries refused; multiple frames refused.
3. Stop at `raw_len`; output shorter or longer than declared = reject.
4. Running total of raw bytes ≤ 1 GiB. Records are decoded one at a time, so peak import memory ≤ 16 MiB + one record. No ratio rule is needed because every absolute size is capped.
5. Hash is verified on stored bytes before decompression.

Postcard decoding: only non-recursive types with no zero-sized elements; `Vec` preallocation capped at 4,096 elements; every collection length checked against its cap during decode; leftover bytes after the value = reject; unknown enum discriminant = reject.

| Item | Rule | On violation |
|---|---|---|
| format_version / schema > ours | — | reject `TooNew` |
| unknown section kind | skip if optional bit, | else reject |
| `gen_version` unknown | — | reject `UnknownGen` |
| CHUNKS records | sorted strictly by (cx,cz,sy); ≤ 131,072; `|cx|,|cz|` ≤ 262,144; sy ≤ 7; outside world size | reject (out-of-size: drop) |
| Section palette | 1..=8192 entries; bits matches; every index < palette_len; padding bits 0 | reject record → regrows from seed |
| Builtin name table | ≤ 4,096 entries; key = `[a-z0-9_:]{1,64}`; ids unique < 4096 | reject; unknown key → remap to `core:forgotten_stone` |
| Runtime defs | blocks ≤ 2,048 (ids 4096..=6143), creatures ≤ 1,024, items ≤ 2,048, spells ≤ 512; ids unique | reject on duplicate/out-of-range id |
| `Props` | 64 values, each ≤ 100 | clamp to 100 |
| Laws | ≤ 512; rules per law ≤ 32; status ∈ {Active, Locked, Reverted} | reject |
| Rules | per def ≤ 16; conditions ≤ 8; effects ≤ 8; chance ≤ 10,000 (per-10k u16); cooldown ≥ `limits::MIN_COOLDOWN`; radius, count, budget ≤ their `limits` caps; spawn/spread effect with budget 0 or absent → budget = default | clamp; over-count → reject |
| Rule refs (`ContentRef`) | must resolve to a builtin or a def in this file | drop the rule; drop the law if it has no rules left |
| Floats (every f32/f64) | `is_finite()`; −0.0 normalised to 0.0 | reject |
| Positions / velocity | `|x|,|z|` ≤ 8,388,608; y ∈ [−64, 512]; `|v|` ≤ 256 per axis | entity dropped; player moved to world spawn |
| Entities | ≤ 16,384; ids unique; `next_entity_id` > max id; kind resolves; health ≤ max | duplicate id reject; bad kind drop; health clamp |
| Minds | ≤ 1,024; memories ≤ 64, beliefs ≤ 32, relationships ≤ 64 each; body entity exists | over-count reject; orphan drop |
| Inventory | ≤ 64 slots; stack ≤ 999; item resolves | clamp; drop slot |
| History | ≤ 50,000; ticks non-decreasing and ≤ STATE.tick; law refs resolve | reject; bad ref → entry kept with ref cleared |
| Tick | ≤ 2^40 | reject |
| `WorldSettings` | each field through `WorldSettings::sanitize()` | clamp |
| Lineage | ancestors ≤ 32; depth ≥ ancestors.len() | reject |
| Runtime budgets | effective budget always `min(stored, limits)`; region/global budget counters recomputed, not trusted | — |

Strings (applied on import and on anything typed by the player), `sanitize(s, max_chars)`:
1. Must be valid UTF-8 (else reject).
2. Remove: C0/C1 controls and DEL, U+2028/2029, bidi controls U+202A–202E and U+2066–2069, zero-width U+200B–200F and U+FEFF, private-use, noncharacters.
3. Keep at most 2 combining marks after any base character.
4. Collapse whitespace runs to one space, trim, truncate to `max_chars` and 4x that in bytes.
5. Empty result → generated fallback ("Unnamed world", "Someone").

Caps: world/creation/def/law name 48; author 32; description 280; history text 400; memory/belief text 200; sign text 120; headline 80. Text is drawn by our own layout only: no markup, no links. Imported text that later reaches an AI prompt is passed as quoted data, and AI output is schema-validated like any other input.

## 10. Secrets, settings, profile

Never written to any file by ws-save: AI key, Keychain items, AI cache, raw AI prompts/responses, home path, macOS user name, hostname, hardware ids, `settings.ron`, player appearance. Enforcement: `ws-save` does not depend on `ws-ai`; the key lives in `ws_ai::Secret` which implements neither `Serialize` nor `Debug`; `author` comes from `profile.display_name` (default "Shaper", never the login name). The export sheet states "Includes your world's history and what you said to villagers."

`settings.ron` (RON, `version: 1`, `#[serde(default)]` everywhere, unknown fields ignored, each value clamped on load):
```
graphics: (quality: Auto|Low|Medium|High, view_chunks: 4..=16 (12), fps_cap: 30|60|120|Uncapped (60), vsync, battery_mode, auto_quality)
controls: (mouse_sens: 0.1..=4.0, invert_y, keybinds: {Action: Key})
audio: (master, music, sfx, voices: 0..=100)
accessibility: (text_scale: 0.8..=1.6, reduce_motion, high_contrast, colorblind: None|Deutan|Protan|Tritan, subtitles)
ai: (enabled, key_source: None|Env|Keychain)        // Keychain service "app.worldshaper.ai", account "default"
last_world: Option<Uuid>, window: (w, h, fullscreen)
```
`profile.ron`: `display_name, body, face, clothing, colors[6], starting_items` (enums/indices owned by the player-customisation topic). Both are written atomically (tmp + rename) on the save thread, debounced 500 ms after the last change. Unparseable file → renamed `settings.bad.ron`, defaults used, one toast.

## 11. macOS file association

`Info.plist`: `UTExportedTypeDeclarations` for `app.worldshaper.world` (extension `world`, conforms to `public.data`) and `app.worldshaper.creation` (extension `wscreation`); `CFBundleDocumentTypes` for both with `CFBundleTypeRole = Editor`, `LSHandlerRank = Owner`, document icons. Open events: winit 0.30 exposes no open-file event. ws-app adds `application:openURLs:` to winit's application delegate class through objc2 before `run_app`, and forwards each path as `UserEvent::OpenFile(PathBuf)` via `EventLoopProxy`. Fallback if that proves unworkable: an `NSAppleEventManager` handler for `kAEOpenDocuments`. **Spike this on day 1.**
Events before the menu is ready are queued (max 8). A `.world` path goes to Import/Sniff; a `.wscreation` goes to the Creations library after validation. `worldshaper <path>` on the command line does the same (bot and tests use it). The source file is opened read-only and never moved.

## 12. Versioning and migration

- Three independent numbers: `format_version` (container), per-section `schema`, per-record `schema`. Plus `content_version` (builtin key table) and `gen_version` (terrain).
- Postcard is not self-describing, so every saved struct is frozen under `ws_save::schema::vN`; a change means a new `vN+1` and a pure `fn up(vN) -> vN+1`. Decode = decode at stored schema, chain `up` to current.
- Local world with an old schema: `clonefile` the directory to `backups/`, migrate `state.bin` and `history.log` eagerly, section records lazily (decoder accepts all known record schemas; rewritten when next dirty).
- Newer than us: reject with `TooNew`, file untouched. Older `content_version`: remap by key string. Older `gen_version`: ws-gen must still produce it.

## Interfaces (assumed)

| From | Name | Shape |
|---|---|---|
| ws-types | `SectionKey{cx:i32, cz:i32, sy:u8}`, `BlockId(u16)`, `ContentRef{kind: ContentKind, id: u16}`, `Uuid` | |
| ws-types | `trait VisitRefs { fn visit_refs_mut(&mut self, f: &mut dyn FnMut(&mut ContentRef)); }` | on `Rule`, `ContentDef`, `Law`, `EntitySave`, `ItemStack`, `BlockData`, `HistoryEntry` |
| ws-types | `limits::*` and `limits::clamp_rule(&mut Rule)`, `Rule::validate(&self, &Registry) -> Result<(), RuleError>` | single source of every cap above |
| ws-voxel | `Section::encode(&self, out: &mut Vec<u8>)`, `Section::decode_validated(&[u8], remap: &IdRemap) -> Result<Section, SectionError>` | layout §4 |
| ws-sim | `SimCapture{tick, globals: Arc<SimGlobals>, entities: Arc<[EntitySave]>, dirty: Vec<(SectionKey, Arc<Section>)>}`; `Command::ImportCreation`, `Command::WorldForked` | capture is O(dirty) |
| ws-mind | `MindSave` (serde, no floats outside [−1e6, 1e6]) | |
| ws-law | `HistoryEntry{tick, text, cause, law: Option<LawId>}`, `Law`, `Cause::Damage` | appended only via Commands |
| ws-content | `Registry::key_of(BlockId) -> &str`, `Registry::id_of(&str) -> Option<BlockId>`, `core:forgotten_stone` | stable key strings forever |
| ws-render | `request_thumbnail() -> Receiver<Box<[u8; 331_776]>>` | async readback, no UI |
| ws-save → all | `Store::load_section(SectionKey) -> Option<Arc<Section>>`, `Store::saved_mask(cx, cz) -> u8`, `SaveStatus`, `import::{sniff, run}`, `export::run`, `fork` | thread-safe |

## Open conflicts

1. **Extra thread.** Decision 3 lists no save thread; this adds one (fsync cannot run on chunk workers without stalling meshing).
2. **Extra dependency.** `blake3` is not in decision 6. Alternative: `crc32c` for integrity and no content hash, which loses dedup and lineage hashes.
3. **`gen_version` must be frozen.** Any terrain change that alters output needs a new version with the old one kept, or every existing world shows seams at unedited chunks.
4. **Entities are one global list**, not per chunk. Fits "distant creatures simulated cheaply" only if ws-sim caps at 16,384.
5. **Light is not saved.** Loading an edited section costs a relight on a chunk worker; if world load misses 5 s, store light in the record (schema 2).
6. **Export cap 256 MiB.** A very long, far-travelled world could exceed it; v1 refuses, later "export the area around me".
7. **Sim-driven spread dirties many sections** (forests growing, water). If dirty/checkpoint regularly exceeds ~5,000, budgets in the growth design need to be lower or checkpoints more frequent.
8. **Player in exports.** Position and inventory travel with the file; the importer's appearance is used. Customisation topic may want starting items re-applied on fork.
9. **zstd is a C library** parsing untrusted bytes. Mitigated by caps and hash-first; `ruzstd` (pure Rust) for imports is the alternative at ~2–3x slower decode.
10. **winit open-file hook** (§11) is unproven until spiked.

## Tests

1. **Round trip.** Bot plays 2,000 ticks with edits → export → import → state hash of the imported world at the same tick equals the original; after 600 more ticks with the same commands both still match.
2. **Deterministic export.** Exporting the same checkpoint twice gives byte-identical files.
3. **Crash safety.** Kill the process (`SIGKILL`) at each of the 5 save-thread steps via a fault-injection hook, 100 iterations each: world always opens, state equals checkpoint N or N−1 exactly, never a mix (verified by state hash recorded per checkpoint).
4. **Tick budget.** With 5,000 dirty sections, sim-thread capture p99 < 0.3 ms and no tick > 8 ms while a save and a compaction run; frame p99 unchanged within 5%.
5. **Torn tail.** Truncate a region file at every byte offset of its last record: load succeeds, earlier records intact, the affected section regrows and a History entry is added.
6. **Bomb and bounds.** A corpus of crafted files (raw_len lie, 1 GiB-of-zeros frame, overlapping sections, palette index ≥ len, 2^32 Vec length, NaN position, duplicate entity id, schema 999, id 7000, unsorted records) each returns the expected `ImportError` in < 1 s with peak RSS growth < 64 MiB and nothing left in `worlds/`.
7. **Fuzz.** `cargo fuzz` targets on `sniff`, WSFILE parse, record decode, `Section::decode_validated`: 10 min each in CI, zero panics/aborts/timeouts.
8. **Secrets.** Run with `GAME_AI_KEY=CANARY-9f3a…`, a profile name and AI enabled; export; scan the file and every decompressed section for the canary, `$HOME`, `$USER` and hostname: zero hits.
9. **Strings.** A name containing bidi overrides, NULs, 500 combining marks and 10,000 chars imports as ≤ 48 visible chars; an all-control-character name becomes "Unnamed world".
10. **Fork and creations.** Fork → new id, `depth+1`, parent hash matches, History has the fork entry, parent directory bytes unchanged. Import the same creation twice into one world → one def; into a world with 2,048 runtime blocks → clean refusal, no partial ids.
