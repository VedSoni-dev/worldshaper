# Grimoire (content/spells/grimoire.ron, content/miscasts/grimoire.ron)

112 spells beyond the 30 starters and 25 miscast variants. Data only; no code was changed. Check: `python3 docs/build/grimoire_check.py`.

## Spells
- Same shape as base.ron. Sections: building 8, farming 9, travel 9, stealth 6, weather 7, creature charming 10, village mischief 8, combat 19, disguise 7, sound 8, time of day 7, legendary 14.
- By rank needed: 0: 20, 1: 11, 2: 22, 3: 41, 4: 6, 5: 12. Costs run 5 to 56 sway (the most anyone has is 70).
- Every spell is its own sentence (form, verb, subject, power, modifiers): none repeats a starter or another grimoire spell, so each counts toward rank.
- The comment above each spell gives the plain use and two less obvious ones. Each was checked against `magic_glyphs.rs` (what the verb does to a living thing, `block_effects` / `turn_form` for blocks, `weather`) and properties.md section 2.
- How you get them: none is tagged `start`. Magicians draw their books from every registry spell their rank allows, so they turn up in villages; you learn a spell by watching it cast cleanly. Rank 5 ones are only in a loremaster's book.
- Tags that drive magicians: `heal` (sickroom, round_of_soup, share_the_loaf), `repel` (a_word_in_your_ear), `need:cold` (thaw_line, mild_spell), `need:fire` (wet_blanket), `need:crops` (fat_rain), `need:dry` (dewpond), `need:dark` (second_noon). `curse` on the 14 that can hurt or burn, so nobody shows off with them. `counter` on the_plain_acre keeps it out of magicians' books.

### Things worth knowing when adding more
- Raise and Lower move a property by half the power. A threshold needs Turn, which sets it: Nocturnal 50 (sleeps by day), Swimming 60 (breathes water). That is why night_shift, owl_hours, siesta and otters_oath are Turn spells.
- Burst only reaches living things. Blocks change through Touch, Bolt, and the lasting forms (random ticks).
- Subjects with no native behaviour on a creature and no block effect do nothing: Slick, Climbable, Porous, Opaque, Fluid, Value, Corrosive. Hunger and Edible are weak on the caster (Hunger is the drain rate, not the food bar).
- Heat on a block lights it only at power 50 or more: thaw_line and mild_spell stay at 25 so they are safe beside thatch.

## Miscast variants
`content/miscasts/grimoire.ron` holds 25 rows with `lo: 0, hi: 0`: Echo 4, Stray 5, Graft 5, Stick 5, Habit 3, Tear 3. Each has its own law word ("Pell's Doorstep Quickroot"), its own two numbers, lines and what the magician says. They are sized to be lived with: a doormat-sized strong spot, a parish-wide faint one, a world-wide habit at 8% of power, a rift that seals after 6 slow casts.

**They are not live yet.** base.ron covers severity 1..=255 and `miscast::rows()` falls back to the built-in table (losing every authored line) if the bands overlap, so new bands cannot be added from a second file. `rows()` drops `lo: 0` rows today, which keeps the base table whole. To switch the variants on, `magic_miscast.rs` needs this (the magic owner's file, not edited by me):

```rust
// in rows(): keep the variants aside before `v.retain(..)`
//   let (mut v, extra): (Vec<_>, Vec<_>) = v.into_iter().partition(|r| r.lo >= 1);   // clean `extra` the same way as `v`
// store both: static R: OnceLock<(Vec<MiscastRow>, Vec<MiscastRow>)>
/// The row for a severity, or one of its variants (same kind, lo 0). `pick` is any roll; 0 always gives the base row.
pub fn variant(sev: u8, pick: u32) -> (u8, &'static MiscastRow) {
    let (i, base) = row(sev); let n = variants().iter().filter(|r| r.kind == base.kind).count() as u32;
    match pick % (n + 1) { 0 => (i, base), k => (i, variants().iter().filter(|r| r.kind == base.kind).nth(k as usize - 1).unwrap_or(base)) }
}
```
and in `resolve` (magic.rs, where it calls `miscast::row(sev)`) use `miscast::variant(sev, rng.below(1000))`; under `#[cfg(test)]` with `rig` set pass 0 so the existing tests keep their law names.

## Requests to the magic owner
1. `magic_tests.rs` `starter_spells_cost_and_rank` asserts `w.reg.spells.len() == 30`. With any second spell file that is false. It should be `>= 30`, and the derived-number loop should run over every registry spell, not the 30 named (grimoire_check.py does that from outside in the meantime).
2. The variant picker above.
3. Colour is `color(subject)`, so 142 spells share 25 colours (48 subjects). If each spell should have its own colour, `compile` must keep a non-zero `color` from the file instead of overwriting it; the data can then be given hand-picked gouache tones.
4. `MiscastKind::Tear` takes its radius from `row.a`, which is the rift's period in ticks, so every tear is 64 m wide. Probably meant to be the Stick radius.

## Known gaps
- Nothing was play-tested in the running game; uses are read from the rules the glyphs compile to.
- A few "also" uses depend on species numbers (a wolf's Aggressive against Dread +25, a woolback's Smart reaching 50 for doors) and will be stronger or weaker per creature.
