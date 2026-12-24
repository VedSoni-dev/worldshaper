# Audio: how it works, how to hook it up, how to tune, known gaps

Everything is synthesised; there are no samples. `ws-audio` is the synth and mixer. `crates/ws-app/src/soundscape.rs` decides what the game's state and events should sound like. `Audio` (main thread) only builds small `Copy` commands and pushes them into a wait-free ring; the `Engine` runs in the cpal callback with no locks and no heap (`tests/no_alloc.rs`). A thread named `ws-audio` owns the stream and reopens it when the device changes. `Offline` drives the same engine without a device.

## Hook-up for the app lead (4 calls)
`soundscape.rs` is compiled (`mod soundscape;` is in main.rs) but not called yet. Add `sound: Soundscape` to `Game` and replace the three direct audio call sites in game.rs:

```rust
// 1. once per frame, instead of audio.listener_facing(..) + audio.scene(..)   (game.rs "---- sound ----")
self.sound.frame(&mut self.audio, &FrameIn { snap, reg: reg.map(|r| &**r), cam_pos: cam.pos, cam_forward: camera::forward(cam.yaw, cam.pitch),
    dt, menu: self.mode != Mode::Playing, paused: pause && self.mode == Mode::Playing, mood, biome }, &|p| self.meshes.cell(p));
// 2. for EVERY RenderEvent (not only Sound), instead of audio.play(Some(at), sound, gain, pitch)
self.sound.event(&mut self.audio, &e, snap, reg, &|p| self.meshes.cell(p));
// 3. UiAction::Sound(k)
self.sound.ui(&mut self.audio, k);
// 4. when a world is opened or closed
self.sound.reset();
```
Until then the game sounds as in round one (the old calls still work; all additions are additive).

## What the soundscape does
- **Player**: its own footsteps from the block under the feet, cadence from pace, left/right pitch, armour rustle; the sim's player `step_*` events are dropped so nothing doubles. Landing by fall height on the surface hit (`land_<mat>`), swim strokes, splash, dive/surface, gasp when breath was low, breath after 4 s of sprinting, heartbeat under 30 % health, swing by weapon weight, brushing through plants.
- **Creatures**: per entity within 44 m: idle calls paced by the species' Social and Loud, alarm when afraid or angry, hurt, attack, death, young (scale < 0.62), sleeping breath, wing flaps. Voice = body plan + size (scale x girth), coloured by the species `voice` key. A sim sound of the creature family played at a creature is replaced by that creature's own voice.
- **Villagers**: every `Bubble` is spoken (`say`) in a voice that is stable per villager; work sounds by job slot (hammer, saw, sweep, anvil, oven), laughter when joyful and talking, the valley tune hummed at dusk, a low hum at worship.
- **Combat and spells** (new events): `Impact` scales the blow by power, `Slash` swings rise through a combo, `Telegraph` is the attacker's alarm call plus a rush of air where it lands, `Spell` stages map to charge / cast / travel / impact, `Topple` is creak + crash + leaves, `Title` cues boss music or a discovery phrase. Older builds without `Spell` events are covered from the `cast` sound and flying lights.
- **Re-voicing**: world `click` -> `machine_click`, `open/close` -> door or crate by the block's role, `craft` -> the recipe's station, `eat` -> crunch / soft / meat / drink by the held item, a giant's low step -> `stomp`. Effects (`Fx`) that arrive with no sound of their own get one (steam, spark, flame, heal, frost, crumble, hearts, leaves...).
- **Blocks around the player**: one 17x17 layer per frame (full pass every 9 frames) finds steady sources: water running over an edge (stream) or down a column (falls), lava, hearth/kiln/torch (fire), forge, running machines, hives, crystals, vents (draught); clustered per 4 m and sent as up to 32 `Emitter`s (the engine plays the 8 that matter). 14 rays measure the room: `Surround { enclosed, room_size, height, snow }`. Every positional sound gets an occlusion value from a block ray.
- **HUD**: a new law plays `law`, a gift level plays `gift` and cues Wonder, `wonder` rising plays a discovery phrase, a long clock jump (sleep) plays `wake`, death plays the death phrase and cues Grief; laws count -> `strangeness`, HUD strain -> `strain`; anything hunting the player raises tension, a giant doing so cues Boss.
- **Far world**: echoes and rare rockfalls underground, gusts on high ground.
`Soundscape::counts` and `surroundings()` expose what it did, for tests and overlays.

## ws-audio API (stub signatures unchanged)
`play`, `scene`, `listener(pos, yaw)` (the game's yaw: 0 = -Z, positive = right), `listener_facing`, `settings`, plus: `set_occlusion(0..1)` (applies to positional sounds started after it), `surround(Surround)`, `emitters(&[Emitter])`, `creature_voice(at, body, size, voice, Call, gain)` (`Call`: Idle Alert Hurt Attack Death Young Sleep), `spell(at, verb, form, subject, SpellStage, power)`, `say`, `music_cue(Cue, secs)` (Boss, Wonder, Grief), `moment(Sting)` (Law, Gift, Death, Sleep, Wake, Discovery), `strangeness`, `strain`, `duck_birds`, `water_source`, `captions`, `stats` (voices, cap, lite, cpu, peak). `family(key)` names a key's family for audits.

## Sound keys (253 with their own recipe: `ws_audio::SOUND_KEYS`)
Round one's 140 plus: `hit_ land_ slide_<material>` (16 materials each), `swing swing_heavy throw bow_draw armor chain coin eat_crunch eat_soft eat_meat drink crate_open crate_close craft_<hand|bench|hearth|kiln|forge|loom|resonator> dive surface breath gasp stomp rockfall echo gust leaves machine_click machine_thunk lever gear piston spring spark machine_hum hammer anvil saw sweep oven laughter song quill seal sign_creak paper book_open book_close gift sleep wake spell_<verb>[_<element>][_travel|_impact] cry_<body>_young cry_<body>_sleep`.
For the book UI: `page paper quill seal sign_creak book_open book_close` are ready; ws-ui still asks for `click/open/close` in most places.
An interface key played more than 3 m from the listener becomes its world stand-in (`click` -> machine click, `deny` -> thunk, `open/close` -> door, `page` -> paper), so content that names `click` for a machine is not played in the player's head.
Spells: 12 verbs are 12 gestures (rise, fall, bloom, suck, cross, lock, horn call, whoosh away, spin, sparkle, tighten, release); the subject property picks one of 11 elements (fire frost water earth life mind light storm rot air arcane) as texture; the form sets length and weight.

## Music (`music.rs`): twelve pieces and one tune
Menu, Dawn, Day, Dusk, Night, Caves, Snow, Sea, Danger, Boss, Wonder, Grief. Each has its own mode, tempo, chord loop, lead (pluck, glass, flute, bowed), accompaniment (arpeggio kinds, shaker, heartbeat, drums) and a written motif. A piece cycles: motif, free answer by the phrase generator, motif a third up, then the valley tune.
The valley tune (`LEIT`, seven notes, stated in full by the menu theme) is quoted by every piece in its own colour: plain, at half speed, inverted, or in the bass. As `strangeness` rises the quote bends: 1-3 wrong notes above 0.3, backwards above 0.6, upside down above 0.85; the rhythm never changes, so it stays recognisable.
The world picks the piece (menu > boss cue > danger at tension 0.5, leaving at 0.3 > grief/wonder cue > caves > sea/underwater > snow > hour). World pieces play 80-140 s and rest 35-75 s; the others hold. Law, gift, death, sleep, wake and discovery are short phrases in the current key that duck the music and the world; `law`, `gift`, `sleep` and `wake` keys bring theirs automatically.

## Mix
- Ducking: speech pulls ambience -25 % and music -30 %; big moments (priority >= 200, stings) pull ambience -35 %; loud world sounds pull both -30 %; back up over ~0.7 s. Stings duck the music by 60 % for 4.5 s.
- Night: wind and water beds 20-35 % lower; crickets and owls carry it.
- No machine-gunning: the same sound within 28 ms is dropped, within 110 ms it comes in softer, at most 3 voices of one family overlap, 4 shapes never repeat back to back.
- Occlusion: up to -72 % level and a low-pass down to 300 Hz, direction blurs. Rooms: reverb time from room size (0.35-4.5 s) blended by `enclosed`; a roof halves rain hiss and turns it into low drumming; snow is a hush without patter; height adds wind and whistle.
- 16 voices; over 3.8 % of a core the cap steps down to 6; still over, "lite" drops the music reverb, half the emitters and the outdoor echo until it recovers.

## Checking it without ears
- `scripts/cargo-lock.sh test --release -p ws-audio`: 44 tests. `--test audit -- --nocapture` prints every key the game uses with its family.
- `scripts/cargo-lock.sh run --release -p ws-audio --example analyse -- <out dir> [quick] [live]`: tables and spectrograms for all keys, creatures, speech, 12 ambiences, the 12 pieces, moments, emitters, a scripted walk, render cost; `live` times the real callback, muted.

Measured 2026-12-24 on this Mac mini (Apple M6, 48 kHz, 512-frame callback) while other agents' builds ran (load average 8-11):
- Audit: 66 distinct keys in content and code (94 content files, 44 sim call sites, 77 interface call sites), 0 unknown, 0 in the wrong family. 170 species x 7 calls all audible and ending, 111 distinct idle voices, 9 of 9 giants carry sub-bass. 142 spells x 3 stages, 104 distinct verb/element/form combinations.
- 253 keys analysed, 0 problems (NaN, clipping, silence, start clicks, DC, never ending).
- Music RMS: night -33, snow -33, dawn -29, day -27, menu -27, grief -26, danger -22, boss -21 dBFS; all twelve pairwise distinct. Ambience RMS: calm noon -47, day -37, storm -22 dBFS. Scripted walk: peak -3.7 dBFS, limiter never engaged, deepest duck 0.65.
- Offline render cost on a performance core: quiet 0.10 %, day music alone 0.33 %, typical play (music, 3 emitters, room, steps, digs, speech) 0.56 %, storm + boss + 8 emitters + fight 2.2 %.
- Live callback, three runs: quiet 0.8-1.0 %, typical 1.7 / 3.7 / 3.7 %, storm + boss + fight 4.0 / 4.4 / 4.5 % (governor and lite active). The callback wakes cold on a loaded machine and costs 4-10 times the offline figure.

## Known gaps
- Not hooked into game.rs yet (4 calls above). ws-app did not compile at hand-over because game.rs and syncworld.rs do not yet match new `UiAction::TestAi` and `RenderEvent` variants; soundscape.rs type-checks, its 4 tests could not be run.
- Live typical cost was over 3 % in two of three runs on the loaded machine; it needs a re-measure on an idle one.
- Nobody has listened: every level and timbre was set from numbers and spectrograms.
- Slide sounds exist (`slide_<mat>`) but nothing triggers them; no per-tool impact sound beyond swing weight and the block's `hit_<mat>`.
- Villager jobs are guessed from the entity id, not the real job; the sim does not say which villager is a smith.
- Weather per biome is wind character, snow hush and surf; there is no separate sandstorm or ash fall bed.
- Captions cover one-shots only.
