# ws-create: fuse, describe, truths, tools (lead: create agent)
Everything here is a pure function of its inputs and the `Registry`. No clock, no RNG beyond hashes of the inputs, no AI.
Magic (`magic.rs`, `magic_*.rs`) is documented in docs/build/magic.md.

## API (crates/ws-create/src/lib.rs)
| Call | Gives |
|---|---|
| `fuse(a, b, binder, reg)` | `Made`. Commutative. Any two things of any kind; unknown keys are the only error. |
| `describe(words, reg)` | `Made` for any text with a letter in it. Valid against `reg` as it stands. |
| `describe_parts(words, reg)` | `(Made, Vec<Made>)`: also makes what the sentence invents on the way ("a tree that grows gold apples" -> the Goldapple item). **Register the parts first.** The sim calls plain `describe` today, which falls back to the nearest existing thing and says so in the notes. |
| `truth_to_law(words, reg)` | `Option<Law>`, already through `validate::law`. None when nothing in the sentence can be made true. |
| `world_from_words(words)` | `(WorldSettings, truth)`. The truth is the part of the sentence that is a law, ready for `truth_to_law`. |
| `tool_stats(stack, reg)` | bite = Hard, speed = Sharp, damage = (6 + 0.7*Sharp*2/5) * damage_pct + Strength/5, endurance = max uses = Mass*10, guard = Armor * slot share (20/35/30/15 %). Material = `stack.material`, else the item itself. Worn (wear >= endurance): speed/2, bite-20, damage/2, guard/2. |
| `craft_plan(recipe, count, slots, material, reg)` | what to take from each slot, exact ingredients before tags, material units from the chosen or first workable stack. |
| `dig_ticks`, `hit_damage` | the formulas of progression.md 2 and 10, for anyone who wants them. |
| `data_errors()` | problems in the word and reaction data (duplicate words, bad `like`). Must be empty. |

`Made.notes` are plain sentences in reading order: what it is, what it does, reactions, gained/lost properties with a gloss, weakness, band. `Made.words` marks each word understood or not. `Made.instability` 0..=100: 25+ quirky (one harmless quirk rule), 50+ volatile (reverts to the dominant parent after about three days through Decay + `forms[Rotted]`, or a 1%-per-minute Transform for creatures), 75+ may collapse into the `dross` block (per recipe, not per try).

## How it works
One pipeline, `make.rs`: a `Draft` (a definition plus working properties) is filled by fusion or by the parser, then `finish` does, in order: opposed pairs, up to two reactions, loose payload (weapons/spells/food/wear turn what they are made of into a rule), kind legality, power cap 40, weakness, instability, rules (asked-for first, then weakness, reactions, inherited; 8 at most), body and shape, colour (Oklab mix + tints for what was gained), name, notes, `validate::creation`.
- `acts.rs`: every behaviour (56 acts) is written once and compiled per host kind, trigger and target into `Rule`s. Verbs in the lexicon, reactions and "makes X happy" all name an act. Every rule goes through `validate::rule` on the spot; what fails becomes a note.
- `describe.rs`: tokens -> lexicon (longest phrase first, plain endings, one-letter typos for 6+ letters) -> one pass: head noun phrase, `with` parts, `of` materials, `that` clauses (`[when] verb [target] [when]`, `is adj`, `makes X adj/verb`, `turns X into Y`, `not/never/without`). Head = last noun; earlier nouns and materials are fused in with the head leading. Under 34% understood = a curio named after the longest unknown word.
- `fusion.rs`: leader = creature > building > item > block > spell, then (blocks) solid > plant > liquid, then power, then key. Property maths of fusion.md 2 with `Prop` names.
- `building.rs`: 24 templates drawn into a voxel canvas, cropped, emitted as `StructureDef`. Materials from nouns or nearest colour.
- `truth.rs`: world dials for abstract subjects (gravity, time, moons, rain, magic...), weather subjects ("rain makes creatures grow"), and everything else through the describe parser: the subject becomes a `Sel`, describing words become `PropMod`s, clauses become `LawRule`s.

## Data (ws-content/content)
- `lexicon/*.ron`: 725 entries, about 6800 words and phrases. One struct, `ws_create::lexicon::Lex`. Classes: Noun, Adj, Verb, When, Quant, Part, Kind, Colour, Link, Group, Num, Glue. A word may appear once; `data_errors()` lists duplicates.
  - Noun: `m` (material preset: Stone, Wood, Beast, Weapon...) + `p` props + `col`; `base` = shipped key it stands for (cloned when the world has it); `like` borrows another noun; `sel` = what it means as the object of a verb; `when` = it is an hour or a weather.
  - Adj: `d` deltas, `set` absolutes, `act` = what it does to someone else, `x` = size factor, `obj: true` = usable as a verb ("slows enemies").
  - Verb: `act`, `x` base power, `animate` = implies a creature.
  - `s` is the naming stem; "mush/shroom" gives front/back halves.
- `reactions/base.ron`: 44 reactions (`ws_create::make::Reaction`): opposed pairs and needs/any/lacks thresholds, adds, act, adjective, weakness, pattern, tint.

## Tuning
- New word: add it to an entry's `w`. New behaviour: an `Act` variant, its row in `effects`, `tuning`, `verb`.
- Too strong / too weak: `POWER_CAP` (make.rs), `tuning()` chances and budgets (acts.rs), instability formula (finish step 5).
- Names: stems in the lexicon; `naming::coin` (whole word if <= 12 letters, else head+tail).
- Binders: anything tagged `stable` takes 30 off instability, `reagent` 15-25, else by Hard+Mass.

## Known gaps
- Creatures see beings and dropped items, not blocks: "a moth that loves fire" follows burning things, not lava. Block targets use `Cond::Near` instead (fears fire, guards crops).
- A block cannot change with the hour (no per-cell props); the notes say so and the property is permanent. Creatures and carried items get timed `ModProp` rules.
- Area effects on beings are limited to what `Where::Ring` supports (flags, moods); "heals everyone nearby" falls back to touch.
- `Who::Owner` is used for wearer/holder/eater-of-own-item and for Self spells; the sim must resolve it that way.
- Design names differ in two places: whole-word compounds up to 12 letters win ("Boomchicken", not "Boomken"), and "Grimsheep"/"Goldapple Tree"-style picks depend on which word weighs most.
- Every draft is a starting point: the sim proves and mends it (docs/build/proving.md).
- AI enrichment (fusion.md 7) is not here; `Made.creation` is the draft an enricher would start from.

## Check
`scripts/cargo-lock.sh run --release -p ws-create --example imagine [describe|fuse|truth|world]` prints 110 prompts, 100 fusions, 32 truths, 9 worlds.
`scripts/cargo-lock.sh test --release -p ws-create` (12 integration tests incl. 20k random sentences and ~22k fusion pairs both ways).

## Names with an opinion (`wit.rs`, content/naming/wit.ron)
Things described in words are named by what they do, then by what they mostly are, the way a local would ("Goodbye Lamb", "Cold Shoulder", "Mind the Chimney"); a material stays in the animal's name ("Doorstep Glasswolf"). Fusions keep their compounds, and a thing named for what it brings forth keeps that ("Goldapple Tree"). Laws take titles from the same file ("A Truce with Wolves"). Add a row: `on` an act or a property ("-" for little of it), `of` the kind, `n` names split by `|`.

## Odd inputs (`hear.rs`)
Short typos (swapped neighbours, one lost letter), questions with no thing in them (`ANSWERS`), real places plus violence (a party popper and a kind word), asking words in front ("make me a"). 100 of them: ws-sim/examples/proving_odd.txt, printed by `--example odd`.
Seasons are heard as their weather, "turns night into day" clears the sky: no rule can wait for a month or move the sun.

