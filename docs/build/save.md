# ws-save: world folders, checkpoints, .world and .wscreation
Design: docs/design/world-format.md. This file says what was built and where it differs.

## Using it
- `Store::create(name, &parts)` / `Store::open(id)` give a store with its own `save` thread (utility priority). `open` returns validated `WorldParts`.
- Every 600 ticks (and on pause, quit, before export): `store.save(parts, dirty_sections, thumb)`. It only moves pointers and returns at once. `false` = the last checkpoint is still being written: keep your dirty set and try again in 20 ticks.
- Sections given to `save` stay readable through `store.section(pos)` until they are on disk, so the sim may drop them from memory straight away.
- `store.section`, `saved_mask`, `has_column` read disk (first touch of a region reads its file once). Call them from a chunk worker, not from the sim or main thread. `None` = generate from the seed.
- `store.status()` for the HUD ("Can't save" on `Failed`; it retries every 5 s and merges with the next `save`, no edit is dropped). `store.take_notices()` after open and now and then: `SectionLost(pos)` deserves a History entry ("a piece of the valley was lost and regrew"), `RestoredPreviousSave` a toast.
- Quit: `store.flush_timeout(5 s)`, drop the store, `flush_settings()`.
- `export(id, path)`, `import_preview(path)`, `import(path)`, `fork(id, name)`, `rename`, `trash`, `list`, `thumb` work whether or not the world is open in this process (an open one is flushed first). They block on disk: job thread only.
- Tests and bots: set `WORLDSHAPER_HOME`. Then `trash` moves into `<home>/trash/` instead of the macOS Trash.

## Files
```
settings.ron                 app settings, profile included (no profile.ron)
presets/<hash>.ron           world-option presets
worlds/<uuid>/world.lock     flock while open
worlds/<uuid>/state.bin      WSFILE Local: META, RULES, HISTORY, STATE   <- rename onto this = the commit
worlds/<uuid>/state.prev.bin hard link to the state before
worlds/<uuid>/thumb.bin      WSFILE Local: THUMB
worlds/<uuid>/regions/<rx>.<rz>.wsr   append-only section records, 16x16 columns per file
creations/<hash>.wscreation  library
imports/tmp-<uuid>/          staging for create/import/fork/migration, removed if left behind
backups/<uuid>-c<version>/   the folder as it was before a content update moved block ids
```
WSFILE and the record header are as in the design (32 B header, 40 B table entries, BLAKE3 trailer; 32 B record header). Section payload is `Section::encode` + zstd 3; cap 256 KiB raw.
RULES = block key table, then length-framed postcard items (`(u16, Creation)`, then `Law`). HISTORY = framed `HistoryEntry`. STATE = tick + the named opaque blobs. Framing means one bad item is one lost item, and each item is decoded under its own size caps.

## Crash safety
Checkpoint g: append records numbered g and barrier-fsync the region files, write `state.tmp` and F_FULLFSYNC, link `state.prev.bin`, rename, then index the new records and release the in-memory copies.
A record counts only if its number is <= the committed number in `state.bin`. The first checkpoint of a session first marks `state.bin` "unclean"; a clean close clears it. Opening an unclean world (or falling back to `state.prev.bin`) first removes records above the committed number from every region file, so a lost checkpoint's number can be reused without its records coming back.
A damaged stretch in a region file costs the sections in it only: the scan resyncs on the next intact record.
Compaction: one region per checkpoint, when over half of a file larger than 1 MiB is dead; it keeps what `state.bin` and `state.prev.bin` both need.

## Untrusted input
One validator (`model::decode_world`) for imports and local files; imports reject where local files repair.
- Sizes checked before allocating; zstd is streamed with a window cap, one frame, exact length; hashes checked before unpacking.
- Own postcard reader (`pc.rs`): caps on every list and string while decoding, finite floats only, no leftover bytes, error text never quotes the file.
- Before any key is interned, a dry run counts the new key-shaped strings: more than 32,768 in one shared file = refused.
- Creations and laws go through `ws_types::validate`; nothing may take the key of shipped content; runtime block ids must be unique in 4096..6144.
- Every block id in every section must be a shipped block or one of the world's creations, else that cell becomes `stone`. The key table lets ids move between builds.
- Text through `sanitize` (controls, bidi, zero-width, private use, more than 2 stacked marks, length).
- State blobs: names `[a-z0-9_]{1,32}`, at most 32, 16 MiB each, 32 MiB together. Their contents belong to their owners.
- Export refuses to write if any section contains `$GAME_AI_KEY` or `$HOME`. ws-save does not depend on ws-ai.

## Differences from the design
- History is a section of `state.bin`, rewritten each checkpoint (no `history.log`): the sim hands over the whole history and may edit old entries.
- Entities and minds are opaque blobs inside STATE, not sections of their own (SPEC ruling 14).
- A fork or import adds its "This world split from ..." History entry itself, with id = highest id + 1 (there is no `Command::WorldForked`).
- `.wscreation` has no picture; the card can be drawn from the definition. It can carry up to 32 definitions (`export_creations`, `library_add_with`); the single-creation calls carry one.
- Import cannot be cancelled half way.

## Tuning
`region::COMPACT_MIN/MAX`, `wsfile::CAP_*`, `model::CAP_*` and `SYM_BUDGET`, `region::RAW_CAP`. Changing a saved struct in ws-types fails the test `saved_layout_is_frozen`: bump `wsfile::SCHEMA` and keep a decoder for the old shape.

## Measured (Apple M6, 16 GB; release, real fsync)
`cargo test --release -p ws-save bench -- --ignored --nocapture --test-threads=1`
- `save()` with 5,000 dirty sections: p50 0.18 ms, p99 0.23 ms, max 0.29 ms on the caller.
- Checkpoint on the save thread: 14-26 ms for 150 sections, 115 ms for 5,000.
- Open 3 ms. Section read 61 us. Export 3.6 MiB in 76 ms, preview 0.09 ms, import 317 ms, fork 21 ms.
