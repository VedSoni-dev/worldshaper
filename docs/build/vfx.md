# Drawn effects: blows, spells, telegraphs, falling trees, titles
Files (crates/ws-render/src): `vfx.rs` (the pool of strokes and ground marks, `VfxGpu`), `vfx_events.rs` (`RenderEvent` -> effects), `spellfx.rs` (spell stages), `vfx_swing.rs` (weapon strings), `vfx_parts.rs` (pieces with weight, falling trees, block pops), `vfx_title.rs` (sky lettering when there is no interface), `impact.rs` (ink frames, camera kick). Shaders `vfx.wgsl`, `impact.wgsl`.

## Where events come from (ws-sim)
| Event | Sent by |
|---|---|
| `Slash`, `Impact` | `moves_player::swing` (needs the `Weapon(..)` strings of content/moves/e_weapons.ron), `moves::impact` |
| `Telegraph` | `moves.rs`, every creature move with a tell |
| `Spell` | `ops::show_cast` for the player's casts and `npc_casts`: Release, Travel (bolts), Impact; Fizzle on a miscast |
| `Topple` | `player::start_felling`: foot, the way the player faces, height, trunk and leaf block |
| `Title` | bosses, nemesis, story |

## How it is wired
- `hook_list.rs` passes every event to `Vfx::event`; a `Telegraph` goes to the body tell (`Entities::telegraph`) **and** to the ground mark.
- `Renderer::settings` publishes `reduce_motion` / `reduce_flashes` (`vfx::set_access`) and the player's look. Reduce flashes: no ink frames, a softer flash. Reduce motion: no kick, no shake, no hit-stop, a squash instead.
- `Renderer::frame` applies the camera kick (`impact::kicked`); callers do not.
- Titles are lettered by ws-ui (`valley_story.rs`); `vfx_title` draws only when a frame has no interface.
- `vfx::cpu_ms()` and `vfx::counts()` report the last frame.

## Tuning
- Paint is capped at 0.72 linear in `paint()` (vfx.wgsl): above that paper feeds the bloom and glows.
- Hit-stop 45 to 90 ms from power 70; ink frames 1 to 3 from power 70, at most one run per `FRAME_GAP` (0.5 s).
- Fall of a tree: `vel: 0.1` at the cut, gravity term in `Bits::update`.
- Telegraph release ring: width `0.22 / r`.

## Looking at it
In the real game, with the bot (docs/build/app.md): `catch heavy <name> 24` writes a contact sheet of the frames around the next heavy blow. Without the game: `scripts/cargo-lock.sh run --release -p ws-render --example filmstrip -- <dir> [--only law,topple] [--bench]`.

## Known gaps

## Wind-up and felling (sim side in `ops::cast`, `player::felling`)
- A spell of power 45-64 is drawn for 8 ticks, 65 and up for 14, weaker ones go at once (`ops::wind_up`). `cast` sends `SpellStage::Charge` aimed where the spell will land, `release` does the rest; a refusal after the wind-up shows `Fizzle`. Dying drops it. `Player::casting` is saved in a blob of its own (`hands`), so older worlds open.
- A felled tree loses two logs a tick, then its orphaned leaves (none of another tree's), up to 24 a tick with their drops: the crown is gone in about two seconds.
