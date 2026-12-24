# ws-mind: villager minds

Owner: ws-mind agent. Everything is in `crates/ws-mind` plus content folders `synonyms wordlists predicates voices speech personas jobs` and `villagers/wrenfold.ron`. No AI key needed for any of it.

## How it works
- `MindState::step(w, events, ops)` once per tick: events -> memories, relations, evidence; queued block placements; a few villagers think (every 10 ticks near the player, 20 loaded, 200 unloaded); the bell and the 12:15 / 18:15 gatherings run one sermon round; once per game hour: larder, far gossip, customs, faiths, requests, then the hour's "works"; once per day: belief fade, promises, grudges aired, epithet.
- **Talking** (`talk.rs`, `lex.rs`): `Event::Said` from the player (to a villager, or to nobody: the nearest awake villager within 8 m answers) -> `lex::parse` -> intent -> effects -> a reply built by `voice.rs`: line picked by (act, reason), slots filled from live state, the speaker's own lines preferred 4 times in 5, voice opener/closer, tic, and 30% a clause from what is on their mind. `TalkView.readout` / `.belief` are filled after a claim.
- **Nobody repeats a line within a day** (`Villager::said`, 32 hashes with ticks; openers and closers count). When every line for a moment is used up, a reply takes the stalest one and a bark stays silent. Shared lines anyone said in the last minute are skipped (`MindState::recent`). A tic never lands on two lines running and each person has 3-5 forms of it.
- **Villagers talking to each other** (`life.rs::pair_talk`): a claim (gossip), or what one saw you do and the other has not heard (built, planted, killed, felled, made, wore, gave, hit: `talk/*` lines, memory copied at half weight), or small talk (`chat/*`). Spoken aloud only near the player.
- **Beliefs** (`belief.rs`): the acceptance formula of villagers.md section 5 in integers. `hear()` returns the reason it fell short and that reason picks the reply. Evidence: seen things add 25 or take 40, drop trust in whoever said it by 25 and leave `lied:<them>`. Dissenters hold the denial and hear the claim at half strength.
- **Secrets** (`personas`): true facts plus an hour window. The deed happens daily, victims notice, watchers catch, the player can walk in on it, be told at affinity 60, or name it. Invented villagers take one of 16 templates in rotation, each with its own tic and lines; 12 voices.
- **Works** (`works.rs`): what the village does about its customs, through `Op::SetBlock(soft)` and errands, with caps:
  | Custom | What you see | Cap |
  |---|---|---|
  | a faith (3 convinced of `is_god` / `is_sacred`) | shrine block + 2 lanterns + flowers, built over about a minute by the builder: by the thing itself if it stands within 260 m, at The Count for sky things, else lamps and flowers at the old village shrine. History entry. | 4 shrines |
  | same, every day at 17h | up to 3 believers walk there (`Goal Worship`) and leave a flower each, in a widening ring; one food each from the larder | 36 flowers |
  | `is_dangerous` / `is_enemy` about a creature (the old fear of wolves counts) | at 18h 4 torches on the side of the village facing where that creature lives; the hunter and the boldest stand guard there till 20:30 | 24 torches |
  | `is_friend` / `is_safe` about a creature | the ward stops; at 18h one villager carries food to that edge | 1 a day |
  | a fright (player or beast hurt a villager today, or half the village fears or shuns the player) | at 21h a fence post in every doorway; taken down at 3h | 16 doors |
  | `is_cursed` about a place | gatherings move 18 m off if it is within 14 m of the square; whoever works within 8 m of it stops working; passers-by mutter and lose Safety | 4 places |
- **Children** (`WorkStyle::Play`): tag with another child, chase a timid creature, trail the player, or run about; `bark/play` lines.
- **Journeys**: a body's pathfinder gives up on long routes, so walks over 44 m are sent as legs of 36 m (`Goal Seek`), over the bridge when the straight line crosses the river (`wordlists`: `river_wrenfold`, `bridges_wrenfold`). A goal is sent only when it changes (the body restarts its route on every `Op::Goal`), with `ticks: 0`.
- **Facing ws-law**: no `Op::ProposeLaw`. `ClaimMade { topic, text, believed }` when the player tells a claim; `ConvictionSpread { topic, text, holders, of }` whenever a head count changes. **Topic = `predicate:subject`** (`is_god:moon`, `is_wise:you`, `stole:hesk`), as `ws_law::ledger::split_topic` reads it. A denial is a `ClaimMade` on the same topic with the denying text and never a `ConvictionSpread`.

## API beyond the stub (additive)
`readout(id)`, `epithet()`, `relationship(id)`, `grudge(a, b)`, `credence(id)`, `beliefs()`, `seed_belief(topic, conf, holders)`, `law_line(who, key, tick)`, `asking(w, with, thing)` / `offer_worth(w, with, thing)` (the two sides of a barter; `price` answers both because the sim calls it for both), `wares(v, w)`, `reveal(holder, witnesses, w, ops)`, `person(key)`, `meeting_place()`, `works` (public state), `save()` / `load(bytes)`, `state_hash()`, `mock::MockWorld`, `lex::debug_tokens`.

## Asks of the sim (also in docs/INTEGRATION.md)
1. `Effect::Say`: in `rules.rs` `say()`, for a villager host: `let text = self.mind.law_line(id, line, self.tick).unwrap_or_else(|| words(line));`. `law_line` has two lines per key in `content/speech/b_life.ron` (act `law`), obeys the no-repeat rule, and falls back to the key as a sentence. Until then law lines appear as the bare key.
2. `trade()`: offered side through `offer_worth`, wanted side through `asking`.
3. `SignalFired` for `build_like_player`, `post_watch`, `village_project`; `Stole` when the player takes from a villager's crate.
4. Events used: `Said Gave Traded Stole Hurt Killed BlockBroken BlockPlaced TreeFelled Planted BellRung Created Cast Miscast Tamed Fed Respawned PlayerDied WeatherStarted IdleFor LawBorn SignalFired`. `w.entity(id)` None = not loaded. Ops out: `Goal Speech SetMood Emit Record Toast GiveItem SetBlock Fx Hurt Ai`.

## Coordinates
`villagers/wrenfold.ron`: `home` = the bedroll cell of gen-valley.md, `work` = where they stand to work; y 0 means "on the ground at that x,z" (resolved with `surface_y`). Secrets' spots are in `personas/wrenfold.ron` (`at:`), doors (`door:`) too. Named places are in `synonyms/mind.ron` (`at:`). The square is the Elder's work spot, in front of the bell door.

## Tuning
- Lines: `content/speech/*.ron` (`a` act, `w` reason, `v` voice). A line whose `{slot}` cannot be filled is never picked. `tests::lines_are_well_formed` lists every (act, reason) the code asks for and the legal slots.
- People: `content/personas` (tic with `alts`, own lines, memories, secret, door). Templates for invented people have `pool: true`.
- Words: `wordlists`, `predicates`, `synonyms`. Caps for works: constants at the top of `works.rs`.
- See a parse: `--example parse -- "the moon is a god"` (`PARSE_DEBUG=1` shows tokens). Mock transcript: `--example talk`. Three days in the real sim: `--example wrenfold -- 3`.

## Known gaps
- One settlement per world. A world without the Classic twelve gets an invented village name, but two villages would share one square and one larder.
- Ownership of blocks is a guess: built or crop blocks within 6 m of a home or workplace.
- "Wore" only knows armour (`EntityInfo.props` Armor >= 10); "named" is the name of a creation. There is no event for clothes or for naming a creature.
- Faith Bends for magic are not created (`credence` is provided). `AiHeard` has no Command, so unknown sentences stay unknown; `enrich` only rewords.
- Births, old age and settlers are not driven from here (`invent` and `add` exist).
