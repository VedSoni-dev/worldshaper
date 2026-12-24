# ws-mind: villager minds

Owner: ws-mind agent. Everything is in `crates/ws-mind` plus content folders `synonyms wordlists predicates voices speech personas jobs` and `villagers/wrenfold.ron`. No AI key needed for any of it.

## How it works
- `MindState::step(w, events, ops)` once per tick: events -> memories, relations, evidence; a few villagers think (every 10 ticks near the player, 20 loaded, 200 unloaded); the bell and the 12:15 / 18:15 gatherings run one sermon round; once per game hour: larder, far gossip, customs, faiths, requests; once per day: belief fade, promises, grudges aired, epithet.
- **Talking** (`talk.rs`, `lex.rs`): `Event::Said` from the player -> `lex::parse` (normalise, longest phrase match, plurals, one-letter typos, pronouns, "your wife", "the baker", made-up names) -> intent -> effects -> a reply built by `voice.rs`: line picked by (act, reason), slots filled from live state, the speaker's own lines preferred 4 times in 5, voice opener/closer, tic, and 30% a clause from what is on their mind.
- **Beliefs** (`belief.rs`): the acceptance formula of villagers.md section 5 in integers. `hear()` returns the reason it fell short and that reason picks the reply. Evidence (`evidence()`): seen things add 25 or take 40, drop trust in whoever said it by 25 and leave `lied:<them>`. A listener who goes against their grain while half the square believes becomes a dissenter (holds the denial, hears the claim at half strength).
- **Secrets** (`personas`): each is a set of true facts plus an hour window. The deed happens daily, victims notice, watchers catch, the player can walk in on it, be told at affinity 60, or name it.
- **Facing ws-law**: no `Op::ProposeLaw`. `ClaimMade { topic, text, believed }` when the player tells a claim; `ConvictionSpread { topic, text, holders, of }` whenever the head count of a claim changes. **Topic = `predicate:subject`** (`is_god:moon`, `is_wise:you`, `stole:hesk`, `is_forbidden:founders_oak`), which is what `ws_law::ledger::split_topic` reads. Subject keys: registry keys, concept keys from `synonyms` (moon sun rain night ...), villager keys, `you`, `village`, or a coined slug (`sky_whale`). A denial is sent as `ClaimMade` on the same topic with the denying text ("The moon is no god") and never as `ConvictionSpread`.
- Customs, faiths, schisms and feuds go to the book with `Op::Record` (cause = who told whom) and a toast.

## API beyond the stub (additive)
`readout(id)`, `epithet()`, `relationship(id)`, `grudge(a, b)`, `credence(id)`, `beliefs()`, `seed_belief(topic, conf, holders)`, `law_line(who, key, tick)` (line for `Effect::Say`), `offer_worth(w, with, thing)` (what they credit for an offered thing; `price` is what they ask), `wares(v, w)`, `reveal(holder, witnesses, w, ops)`, `person(key)`, `save()` / `load(bytes)` (postcard, validated), `state_hash()`, `mock::MockWorld` (a stand-in world for tests and `examples/talk.rs`), `lex::debug_tokens`.

## What the sim must send
`Said{to,words}` `Gave` `Traded` `Stole` `Hurt{who}` `Killed{who,species}` with `actor` = who did it, `BlockBroken` `BlockPlaced` `TreeFelled` `BellRung` `Created` `Cast` `Tamed` `Fed` `Respawned` `PlayerDied` `WeatherStarted` `IdleFor` `LawBorn` `SignalFired` (hooks `build_like_player`, `post_watch`, `village_project`). `w.entity(id)` returning None for a villager means "not loaded" (far tier). Ops out: `Goal Speech SetMood Emit Record Toast GiveItem SetBlock(soft) Hurt Ai`.

## Tuning
- Lines: `content/speech/*.ron` (`a` act, `w` reason, `v` voice). A line whose `{slot}` cannot be filled is never picked. Per-person lines, tics, memories, secrets: `content/personas`. `tests::lines_are_well_formed` lists the (act, reason) pairs the code asks for and the legal slots.
- Words: `wordlists` (intent phrases, stop words, epithets, names), `predicates` (words, verbs, orders, salience, trait fit), `synonyms` (things, places, acts, lore, fallback props, faith names).
- Numbers: thresholds are constants next to their use (`URGENT`, `NEED_W` in life.rs; relation deltas in events.rs; pair talk cooldown 600 ticks scaled by `Dial::GossipSpeed`; `TradePrice`, `VillagerJoy`, `HungerRate` dials are read).
- See a parse: `scripts/cargo-lock.sh run --release -p ws-mind --example parse -- "the moon is a god"` (`PARSE_DEBUG=1` shows tokens). Transcript: `--example talk`.

## Measured (Mac mini M6, release, mock world)
64 loaded villagers with the player among them: mean 0.0015 ms, p99 0.0025 ms, max 0.017 ms per tick. 64 unloaded: 0.0001 ms. 0.05 heap allocations per tick in which nobody speaks (failed bark attempts; a think itself allocates nothing). Parse 9.7 us per sentence. Save 7.3 KB for 12 villagers.

## Known gaps
- Homes, workplaces and named places (`at:` in synonyms) are written against first-ten-minutes.md coordinates. If ws-gen puts Wrenfold, the oak, the grove or the stall elsewhere, change `villagers/wrenfold.ron` and `synonyms/mind.ron`.
- Ownership of blocks is a guess: built or crop blocks within 6 m of a home or workplace belong to whoever lives or works there.
- 8 secret templates for invented villagers, not 16. Invented villagers have voices but no lines of their own.
- No shrine building, torch placing or dusk feeding here: ws-law's templates do the world side. Faith Bends for magic are not created (`credence` is provided).
- Text the AI parses for us (`AiHeard`) has no Command, so unknown sentences stay unknown; `enrich` only rewords.
- The readout line has no field in `TalkView`: it is the first entry of `beliefs`, and `readout(id)`.
- Births, deaths by old age and settlers are not driven from here (`invent` and `add` exist).
