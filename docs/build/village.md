# The village looks after its own (`ws-sim/src/village.rs`, state `World::village`, blob `village`)

A beast cannot kill a villager. What would have killed them puts them **down** (`bit::DOWN`, 1 hp, nothing wild can hurt or target them). The player's own hand still kills.

- **Alarm**: the first wound by a wild creature raises a shout. Up to four of the bold (hunter, smith, traits) go out together, never one alone and not against giants or bosses; everybody else goes in. Two of them close to a wounded beast is usually enough to send it off. Over when it is dead, gone 44 blocks, or after 45 s.
- **By day** enraged beasts do not pick villagers near the houses, and leave if they were hunting one.
- **Down**: whoever is near is told. Saved by food or anything healing given to them, or by staying within 2.6 blocks for 10 s. After 45 s a neighbour comes, the healer first. If nobody at all is left to come, and the player knew, they die after 4 minutes; that is recorded as `left_to_die` and becomes an echo.
- **After**: they walk home to bed for 5 minutes; saved by the player, they owe you a life (`MindState::owes_life`) and an echo is planted.
- Lines: `content/speech/d_village.ron`. Events: `Recorded` `villager_down`, `village_alarm`, `saved_life`, `left_to_die`.
- `village.holds(id)`: ws-mind's goals are ignored while somebody is fighting, helping or lying down.

Tests: `ws-sim/tests/village.rs` (a day with three wolves on the green, rescue both ways, the player can kill, saving, settlers' ties).

Families of settlers: `ws_mind::remark::families` runs when a settlement is peopled (`ops::settle_step`): households share a door; spouses, children, brothers and sisters, friends, rivals, debts.
