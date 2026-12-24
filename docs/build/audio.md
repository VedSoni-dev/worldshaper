# ws-audio: how it works, how to tune, known gaps

Everything is synthesised; there are no samples and no content files. `Audio` (main thread) only builds small `Copy` commands and pushes them into a wait-free SPSC ring (256 slots). The `Engine` runs in the cpal callback: no locks, no heap (checked by `tests/no_alloc.rs` under a counting allocator), fixed pools. A small thread named `ws-audio` owns the stream, reopens it when the device changes, and discards queued one-shots while there is no device, so the game runs silently without one. `Offline` drives the same engine without a device.

## API for ws-app (stub signatures unchanged, the rest is additive)
- `start(&AppSettings)`, `settings(&AppSettings)`: five volumes and the captions flag.
- `listener(pos, yaw)`: **yaw 0 faces -Z (north), positive turns left**. If the camera uses another convention call `listener_facing(pos, forward)`.
- `play(at, sound, gain, pitch)`: forward every `RenderEvent::Sound` here. `at: None` = in the head (interface, own actions).
- `scene(Scene)`: every frame or on change. `time` (0 sunrise .. 0.5 sunset) drives birds and the music's hour, `night` crickets, `tension` danger music, `cave` reverb and drips, `mood` (100 normal, 0 = unset), `biome` accepts biome keys or `BiomeDef::music` keys, `menu` plays the menu theme and turns the world down to 30 %, `paused` mutes the world and keeps music at 60 %.
- New: `creature(at, BodyPlan, size, Call, gain)`, `say(at, voice, text, Mood)` (wordless speech; same voice + same text = same sound; `?` rises, `!` is louder; `voice` is `voice_low/mid/high` or any key, each key being its own stable voice), `strangeness(0..1)` (how far the world has drifted: feed it from the law count or a divergence dial), `strain(0..1)` (magic strain, off-pitch ambience), `duck_birds(secs)` (the hush before the Turning), `water_source(Option<pos>)` (the weir: `Scene::water_near` then comes from that side), `music_now()`, `stop_all()`, `captions(&mut Vec<Caption>)` (text, direction in radians, distance; only while captions are on), `stats()` (voices, voice cap, callback CPU share, peak, device).

## Sound keys
`ws_audio::SOUND_KEYS` lists all 140 keys with their own recipe: every SPEC key plus `whisper omen drip land swim death heal pop ignite fizz door_open door_close twang thunk equip drop heartbeat bleat cluck moo buzz hiss roar purr croak caw hoot cry_<body>[_alert|_hurt|_attack|_death]`. `step_ dig_ break_ place_` take any suffix and pick one of 16 materials by substring (`dig_deepstone` is stone, `break_paleleaf_log` wood, unknown is soil). Other unknown keys fall back by dropping `_suffix` parts (`bell_small` is a bell), then to a soft blip. Each play picks one of 4 shapes (never the same twice running) plus small pitch and timing jitter.

## How a sound is made (`patch.rs`, `sounds.rs`)
A `Patch` is up to 8 `Layer`s: sine (optional FM), triangle, saw, pulse or noise; pitch glide and bend; state-variable filter with sweep; attack/hold/decay; vibrato and tremolo; and repeats whose timing and pitch come from a counter hash shared by the layers (grains of gravel, syllables, chirps). Materials are a table in `mat()`: thump, noise band, grain count, three ringing modes. Impacts are levelled by `Patch::est_peak` so every material lands at the same loudness; other sounds set `Patch::new(bus, priority, gain)` by hand.
To tune: edit the numbers, run the analysis, read the table and look at the pictures.

## Mixer (`engine.rs`)
- 16 voices at once (22 slots, the rest absorb 1 ms fade-outs). A new sound steals the lowest `priority - 60 * distance/radius - age`. If the callback uses more than 3 % of a core the cap steps down to 6 and back up when it recovers (`governor`).
- Space: equal-power pan with head shadow on the far ear, rear sounds 15 % quieter and duller, distance roll-off scaled by each sound's radius (steps 16 m, bell 300 m, thunder everywhere), air absorption, reverb send growing with distance and `cave`. World reverb is an 8-line FDN, 0.7 s outdoors to 4 s in caves; music has its own 3 s one. Underwater low-passes the whole world bus to 550 Hz.
- Buses: world, voices, ui (also `law` and `heartbeat`), music; then a look-ahead limiter with a soft ceiling at 0.98. A non-finite sample silences the block and resets the engine.

## Ambience (`ambience.rs`) and music (`music.rs`)
Ambience: air and wind with gusts, leaf rustle, ridge whistle, surf, rain hiss and patter, brook bands and bubbles, cave drone, moan and drips, 4 crickets, katydid wash, frogs, 4 birds with 6 song styles (owl at night), underwater bed, wrong notes when the world is strange. Levels are the constants at the top of the file; per-biome amounts are in `biome.rs`.
Music: a 16th-note sequencer. Chords walk a transition table every 2 bars; a warm pad holds the chord, a felt/glass pluck plays sparse phrases that are answered and varied, a low drone sits under it. Mode follows hour + biome + mood - danger - cave (lydian at dawn down to phrygian in danger); tempo 40..110; night adds single high notes; danger drops the tune for a heartbeat, a tremolo cluster and a low ostinato; caves go an octave down; strangeness detunes notes, swaps in odd scales (lydian augmented, hungarian minor, octatonic, whole tone), inharmonic FM and swells. Pieces last 80-150 s with 35-80 s of rest (longer at night); danger wakes the music at once. The menu plays a written 8-bar motif in D over I vi IV V / I iii IV V, then 8 freer bars. `MUSIC_G`, `PAD_G`, `SCALES`, `NEXT`, `MOTIF` are at the top of the file.

## Checking it without ears
`scripts/cargo-lock.sh run --release -p ws-audio --example analyse -- <out dir> [quick] [live]` renders every key 8 times, creature and speech sets, 12 ambience and 9 music scenes; prints peak, RMS, length, spectral centroid, band shares, stereo correlation, limiter activity and render cost; flags NaN, clipping, silence, start clicks, DC and sounds that never end; writes log-frequency spectrogram PNGs (40 Hz bottom, 20 kHz top, ticks at 100 Hz / 1 kHz / 10 kHz). `live` also times the real callback on the output device, muted.

Measured on this Mac mini (Apple M6, 48 kHz, 512-frame callback), 2026-12-23, while other agents' builds were running (load average about 7):
- One-shots: 140 keys, loudest variation peaks -19.7..-3.9 dBFS, median -9.9. 0 problems flagged.
- Ambience RMS: calm noon -47, day -37, night -35, brook -28, storm -22 dBFS. Music RMS -26..-33 dBFS.
- 60 loud sounds at once: peak 0.847, no clipping.
- Offline render cost on a performance core: quiet day 0.1 %, typical play with music 0.5 %, storm + fight + music at 16 voices 1.6 % of one core. Pinned to efficiency cores: 0.2 / 1.2 / 3.7 %.
- Live callback: quiet 1.1 %, typical play 1.8-2.4 %, storm + fight + music 4.7 % with the governor (7-8 % without it). The callback wakes cold and often on slow cores, so it costs 4-10 times the offline figure.

## Known gaps
- The heaviest live case is above the 3 % budget on a busy machine; typical play is inside it. If it matters: render voices at half rate, or drop the music reverb while the governor is active.
- No occlusion: a sound behind a wall is as loud as in the open (the engine has no world access). `Scene::cave` is the only enclosure cue.
- No looping emitters (fire, forge): play `fire` again every 1.5 s, or use `Scene`.
- Tuned by measurement and spectrogram only; nobody has listened to it yet. Levels and timbres need a pass by ear.
- Captions cover one-shots and "Rain begins"; birds, crickets and music have none.
- Tests pin 48 kHz; other device rates run the same code but are not measured.
- Music data lives in `music.rs`, not in `ws-content/content/music`.
