# Hero: the live cinematic behind the Home menu

Files: `crates/ws-app/src/hero.rs` (director, API), `hero_shots.rs` (shot list and camera paths), `hero_cast.rs` (staged
villagers and creatures), `hero_title.rs` (the WORLDSHAPER voxels), `hero_check.rs` (offscreen frame renders, tests).
Status: API below is fixed; see "State" at the bottom for what is finished.

## Hook-in for the ws-app lead (6 places in `game.rs`; `mod hero;` is already in `main.rs`)

```rust
// 1. field
hero: hero::Hero,                                   // Hero::new()

// 2. drain_sim: let the hero see sections as they arrive (it keeps the few it needs for the title)
MainMsg::Voxel(VoxelEvent::Section { pos, blocks, light, version, urgent }) => {
    self.hero.on_section(pos, &blocks, &light, version);
    self.meshes.on_section(pos, blocks, light, version, urgent, t)
}

// 3. camera, instead of `self.look.home(..)` while mode == Home
let hero_on = self.mode == Mode::Home && session started && registry + generator known;
let cam = if hero_on {
    let out = self.hero.frame(&hero::HeroIn {
        dt, snap,                                   // the session snapshot (paused is fine)
        registry: reg, generator: generator,        // &Arc<Registry>, &Arc<Generator>
        mouse: self.ui_in.mouse, size: [wpt, hpt],  // window points
        reduce_motion: self.settings.reduce_motion,
        staged: session is the unsaved Classic valley (new_world(.., persist: false, play: false)),
        covered: a sheet hides most of the scene,   // false if you do not know
    }, &mut self.meshes, &mut self.renderer);
    hero_focus = out.focus;                         // use as `focus` for meshes.schedule and lod.step
    out.cam
} else { self.hero.waiting(dt); ... };

// 4. draw: the hero's own snapshot (its sky, its cast) and its two full-screen draws under the menu
let f = FrameInput { snap: if hero_on { self.hero.snapshot() } else { snap }, alpha: if hero_on { 1.0 } else { alpha }, .. };
//    self.hero.draws(size_pt) -> &[Draw]: put them FIRST in the DrawList (under the scrim and the menu text).
//    They are the launch cover (opaque until the first shot is meshed, then fades) and the cut cover of a dissolve.

// 5. leaving Home for the world (Play, OpenWorld of the session behind the menu): take the hero's blocks out of the mesh data
self.hero.leave(&mut self.meshes);
// 6. end_session (next to renderer.clear_world / meshes.clear): forget the world
self.hero.world_closed();
```
When the hook is in, delete the `#![allow(dead_code)]` line at the top of `hero.rs`.

Rules the hero relies on:
- While `hero_on`, mesh and LOD scheduling follow `out.focus`, not the player. The sim stays paused; the hero never sends commands.
- `hero.frame` must be called every Home frame (it advances with `dt`), `waiting` every Home frame before the world exists.
- `leave` before the camera goes back to the player. It is cheap and safe to call twice.
- Frame pacing: the hero is tuned for a 30 fps cap on Home (`governor` already caps Home); nothing in it needs 60.

## What it does
- A director walks a shot list. Each shot is a camera path (position + look-at splines, eased), a sky script (time of day
  moving as a time-lapse, weather, cloud, fog, moon) and a list of timed events (forming sites, law ripple, sparks, lightning).
- Classic valley shots: title on the meadow, Wrenfold at golden hour, river mist, the dive past Founder's Oak, wolves on the
  ridge under the moon, the Yawn glowcap chamber, the magician's hut misfiring, the storm over The Count.
- Any other world: shots are built from the terrain around the saved player position (crane, drone, orbit, low glide).
- Composition: the subject sits on the right two thirds; the look-at point is shifted so the left third holds calm ground or sky.
- Cuts are mist dissolves: fog swells in the scene, a sky-coloured cover hides the one frame where the camera jumps, the next
  shot comes out of the mist. No second render, no readback.
- `staged: true` replaces the paused world's entities with a scripted cast (villagers on their rounds, woolbacks in the pen,
  wolves). Otherwise the world's own entities are shown standing calmly (a paused world must not look frozen mid-step).
- The title is real blocks: the hero copies the affected sections, writes the letters into air cells only, and hands them to
  `MeshDirector::on_section` with the section's own version, so the sun lights them and they cast shadows. `leave` hands the
  original sections back. Nothing reaches the sim or the save.
- Reduce motion: cameras are locked off, no parallax, no time-lapse, the title is already standing; dissolves stay.

## Tuning
`hero_shots.rs`: one `Shot` per entry; `secs`, the path points and `sky` are plain numbers. `PARALLAX` in `hero.rs`.

## State
Hooked in and running. Launch: a dawn haze (`DAWN` in hero.rs, never black) covers the scene until the 5 x 5 columns round the first camera are meshed, then lifts over 1.6 s. First run: `HeroIn::greeting` moves the word up and right, because the "Who goes there?" card and the traveller stand in the lower left.
River mist uses `steam` with n > 8, which draws puffs only; n <= 8 (a pot, a vent) also gets brushed curls.

## The title (round 3)
Two rows, WORLD on a turfed bank behind SHAPER (`ROWS`, `RISE`, `STEP_BACK`), W eight columns wide because at six it read as an H. `Fit::camera` solves distance, aim and lens so that all eight corners of the name stay inside the free part of the frame (right of the signpost, or above the first-run card) at every moment of the path and in every window; the test `the_name_stays_in_its_part_of_the_frame_in_every_window` holds it there.
