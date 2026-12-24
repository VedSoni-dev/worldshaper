# Casts: who is at home in ruins and dungeons

Code `ws-sim/src/casts.rs`, content `ws-content/content/casts/world.ron`, tests `ws-sim/tests/casts.rs`. State is `MoveState::casts` (saved and hashed in the `moves` blob).

- **Record**: `(key, chance, line, who: [(species, min, max, percent, post)])`. `key` is a structure key or tag. The key wins, then the last tag that has a record. Two more keys: `settlement`, `abandoned`. Structures tagged `arena`, `clue` or `built` never get a cast.
- **When**: `Generator::places_near` lists structures within 112 m. A place is made once, when its columns are loaded; its anchor then goes into `done` for good. Limits: 12 bodies a place, 96 casts, 96 bodies in the world at once.
- **Posts**: Asleep (until you are close or loud), Posted (until it sees you inside), Hidden (its own rules: mimics, statues), Roaming (never far). Waking one wakes the rest. Opening a crate or ringing a bell inside is a disturbance; so is a blow or being targeted.
- **Afterwards**: beyond 220 m the bodies are stored whole, within 180 m they come back. The dead stay dead. Night spirits that left at dawn are back at their post the next night.
- **Off** in pocket worlds (proving ground) and at 0 % creatures.

To people a new structure, add one record. `the_cast_list_is_whole` checks keys and species.
