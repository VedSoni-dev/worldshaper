# Guide: help for beginners (docs/PEAK.md section 2)

Files: `crates/ws-sim/src/guide.rs` (what the player needs, deterministic), `crates/ws-ui/src/guide.rs` + `guide_page.rs` (how it is shown),
`crates/ws-ui/src/guide_plan.rs` (the recipe planner, compiled into both crates through `#[path]`), `crates/ws-content/content/hints/base.ron` (every word).
For the interface calls see docs/build/ui-api.md, "Guide".

## How it works
- **Deeds.** `GuideState::counts[Deed]` counts things the player has done (Moved, Dug, Wood, Placed, Made, Tool, Bench, Light, Ate, Talked, Met, Village, Slept, Dawn, Law...), from last tick's events and a few slow counters (distance walked, turning, jumps, belt changes).
- **Margin notes.** Every 5 ticks each `Note` checks its `when` list (crosshair, hand, pack, hunger, time, water, a wall, a pit, idleness...). Conditions that hold for `after` ticks make it a candidate; the highest `pri` is said, at most one per 7 s (urgent ones, `pri >= 90`, after 2 s). A note is retired for good when its `done: (Deed, n)` is reached, or after `shows` sayings.
- **The first path** (`kind: Path`: look, wood, tools, light, food, Pip, people, village, night, first law): only the first unfinished step whose conditions fit is on offer, and only after `after` ticks with *nothing new* (`novelty_at`). A busy player never sees it.
- **Praise** (`kind: Praise`): one line when `on: (Deed, n)` is first reached. Six lines in all.
- **Rescues.** 60 s (`LOST`) with nothing new: the nearest villager within 90 m (Pip first) shouts and runs over (`Op::Speech`, `Op::Goal Follow`), says where the village is and walks home; next time a dawnwren is spawned and sent toward the nearest people with a line of motes; then smoke and a bell at the village for 30 s; then a villager brings a present (chert, bread or torches, whichever is lacked). At most one per 75 s, four a day. Jumping three times inside a closed hole grows earth steps out of it (`root_stair`, three a day). In water for 10 s the note names the side dry land is on.
- **"What can I do?"** `Command::AskHelp` fills `HudView::ideas` with three lines, each `"<icon>|<text>"`: every `Idea` whose conditions hold and whose words can be filled is ranked by `pri`; urgent needs (`pri >= 90`) come first, then one per `group`; asking again turns the list. `{goal}` is the planner's first move toward the first `Goal` thing never held.
- **Recipe helper.** `guide_plan::plan(reg, Have { slots, stations, known }, thing, 1)` walks the real recipe graph from what is carried: `Get` (raw thing, have / need, where it comes from: tree, block to break and whether hands will do, ore depth, biome, creature), `Station` (stand by or build), `Make`, in doing order. The helper page lists it; a pinned thing hangs under the compass and its `wanted` list is what the pack should mark.
- **Out to the interface.** `RenderEvent::Toast { icon: "guide", title: <key>, text: "<text>\x1F<short>\x1F<icon>\x1F<pri>" }` shows a note, `icon: "guide_done"` retires one. `{Dig}`-style names stay in the text and become key caps drawn from the player's bindings; lower-case `{target}` words are filled in the sim.
- **Per player, not per world.** ws-ui keeps `guide.json` in the Worldshaper folder: notes switch (All / Few / None), retired note keys, the pin. A returning player sees no note twice in any world. "Few" shows only `pri >= 80` as a drawing and the `short` form.

- **Conversations.** `hold_still`: every 5 ticks the villager being talked to gets a short `Talk` goal toward the player, so they stand and face them.

## Tune
- Words, conditions, timing, order of the path, goals: `content/hints/base.ron` only. Test `the_hints_file_is_sound` checks key names, 96-character lines, short forms, goal things and rescue lines.
- Pace: `NOTE_GAP` 140 ticks, `LOST` 1200, `RESCUE_GAP` 1500, `RESCUES_PER_DAY` 4 (guide.rs). Note life on screen: 6.5 s + 0.32 s per word (`Guide::offer`).
- Look: margin note position and size in `Guide::draw_note`, the pin in `draw_pin`, pages in `guide_page.rs`.

## Hooks in other owners' files (one line each; please keep)
- ws-sim: `lib.rs` (`pub mod guide`, `guide: Default::default()`, `guide::step(self)` after `gifts::step`), `world.rs` (`pub guide: GuideState`), `commands.rs` (`Command::AskHelp => guide::ask(w)`), `snapshot.rs` (`ideas: guide::ideas(w)`), `save.rs` (blob `guide`, saved and hashed).
- ws-ui `game.rs`: field `guide`, `guide.event(e)` first in `event`, `guide.keys(ui)` first in `keys`, `guide.frame(..)` after `death`, `wants_cursor` also true while the page is open.
- ws-app: `uihost.rs` `help_key` / `help_hold`; `game.rs` calls them (`/` key code 44 while the mouse steers; History key held 0.45 s).

## Known gaps
- No `Action::Help` in ws-types, so `?` is fixed to the `/` key and cannot be rebound; holding the History key is the rebindable way.
- The notes switch lives on the help page; Settings has no row for it (`Guide::set_notes`, `Guide::forget` are there for one).
- The pack does not ring its pockets yet: `Guide::wanted(thing)` and `Guide::lacking()` are ready for `valley_bench.rs`; today the pinned scrap beside the pack carries the marks.
- A bird "leads" only as far as creature AI obeys `Op::Goal Seek`; the mote line always shows the way.
- Opening the pack, the book or the map is only known to the interface, so the notes `pack`, `station`, `book`, `p_law`, `map` are retired there (`Guide::frame`), not by a deed.
