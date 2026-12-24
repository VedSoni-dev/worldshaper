# Is it fair to a person?

`ws-sim/tests/fair.rs`. An ordinary beginner (nothing in the pack, Fair) wanders, swings back when bitten, runs below 55 % health. Two kinds: *clueless* (walks about all night) and *sensible* (dirt hut and a torch from dusk). A meal, torches and the hut are handed over, not simulated block by block.
`LIVES=24 DAYS=3 scripts/cargo-lock.sh test --release -p ws-sim --test fair -- --ignored --nocapture` runs the lives, the first caves and one meeting with every kind that means harm. `TRACE=1` prints who bit first and why. In the suite: `horrors_give_warning`, `every_death_is_explained`.

| 24 lives of 3 days | died by day 1 | died in the first night | deaths in all |
|---|---|---|---|
| clueless | 1 (a fall) | 6 | 22 |
| sensible | 0 | 1 | 10 |

First cave, five minutes on day 1, first deaths of 12: in the dark 4, torch in hand 1. Every one was heard 2.5 s or more before the first bite.
Standing still in front of a horror: 2.2 s or more from first notice to first bite, 11 s or more to death. Elites: 2.5 s and 12 s.

## What was changed
- **Fair warning** (`moves.rs`, `flag::NOTICED`): whatever comes for the player first calls out, shows a sign and holds its first blow: 1.7 s for horrors and elites, 1.1 s for the rest. Not if the player began it. Before, eight horrors bit within a second.
- **The first day** (`spawn::first_day`): until the first dusk nothing dangerous spawns within 260 m of where the player woke, and ruins there are not peopled yet. Caves are not covered.
- **Soft start** (`player::hurt`): on Gentle and Fair, creatures (not giants) do 65 % on day 1 and 80 % on day 2.
- **Thorns and poison** weaken but do not finish anybody on Gentle and Fair.
- **Waking up** (`respawn`): hunters lose you, the night's creatures nearby are gone, others move off for ten seconds.
- **The death line** (`player::last_words`): who, where and the one thing that would have helped, as a history entry the death screen reads. It was never written before.
- **Elites** existed only as code. Five are in `moves/f_elites.ron`, from the second day on.
