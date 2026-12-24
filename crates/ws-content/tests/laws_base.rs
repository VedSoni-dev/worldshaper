//! Checks on content/laws/{base,deeds,words}.ron: every law passes the real validator untouched, every rule that makes,
//! moves or removes something has a limiter besides its budget, and the set covers what docs/build/laws.md promises.
use ws_content::{content, parse_list};
use ws_types::*;

const FILES: [(&str, &str); 4] = [("base.ron", include_str!("../content/laws/base.ron")), ("deeds.ron", include_str!("../content/laws/deeds.ron")), ("words.ron", include_str!("../content/laws/words.ron")), ("hours.ron", include_str!("../content/laws/hours.ron"))];
/// Stand-ins for `bind`: a creature, a block, an item, a tree trunk (whose `bind.leaf` and `bind.sapling` ws-law resolves).
const SAMPLES: [&str; 4] = ["wolf", "plank", "bread", "paleleaf_log"];
/// ws-mind's key for the player as the subject of a belief ("is_wise:you").
const YOU: &str = "you";
/// Signals with no rule in this file: ws-mind is expected to act on them.
const MIND_HOOKS: [&str; 3] = ["build_like_player", "post_watch", "village_project"];
const FX: &str = "dust leaves splash steam spark flame smoke petals glow_motes heal poison frost shock crumble hearts anger tears stars confetti fizzle ripple blood_none";
const SOUNDS: &str = "hit hurt eat splash bell howl bird chirp hum shiver ripple forming_start forming_end law toast page click hover deny open close cast miscast thunder rain wind fire explode craft pickup levelup voice_low voice_mid voice_high growl squeak flap";
const SOUND_PREFIXES: [&str; 4] = ["step_", "dig_", "break_", "place_"];
const ICONS: &str = "hand speech spark hourglass eye rune temple globe book map pack hammer fuse quill wand heart leaf drop flame bolt sun moon cloud rain snow storm fog north pin star person people paw cube warn home key shield bell clock lock";
const PREDICATES: &str = "is_god is_sacred is_cursed is_lucky is_friend is_enemy is_dangerous is_safe is_food is_poison is_valuable is_forbidden is_wise causes stole killed lied helped owns loves";
const ARCHETYPES: &str = "hunter lumberjack miner builder farmer prophet liar arsonist explorer hermit wizard tamer idler";
const DESIGNED: &str = "hunted_go_nocturnal prey_grows_wary pack_remembers trees_fear_axe forest_walks tended_woods stone_resents deep_wakes waters_empty burnt_land_remembers \
 fire_follows tired_soil butchers_shadow gentle_hand paths_form long_nights dreams_leak things_want_owners village_copies_you sky_notices_towers \
 doors_close gift_circle shades_of_you guild_of_copies shrine_to church_of taboo proof_demanded names_bind said_until_true \
 oathstones crowned finds_a_niche goes_feral fusion_bleeds spell_scars village_carries_on home_reclaimed dark_thickens unwatched_multiply \
 flinching_wood stirred_earth word_travels night_hunters prey_remembers bolted_doors desire_paths builders_fashion it_spreads unwatched_grows";

/// The shipped files, or drafts: `WS_LAWS_DIR=/path/to/dir` checks any of the three files found there before they are installed.
fn texts() -> Vec<(&'static str, String)> {
    let dir = std::env::var("WS_LAWS_DIR").ok();
    FILES.iter().map(|(name, shipped)| (*name, dir.as_ref().and_then(|d| std::fs::read_to_string(format!("{d}/{name}")).ok()).unwrap_or_else(|| shipped.to_string()))).collect()
}
fn parse(fill: impl Fn(&str) -> String) -> Vec<LawTemplate> { texts().iter().flat_map(|(name, x)| parse_list::<LawTemplate>(&fill(x)).unwrap_or_else(|e| panic!("laws/{name}: {e}"))).collect() }
fn laws() -> Vec<LawTemplate> { parse(|x| x.to_string()) }
/// The file with `bind` filled in the way ws-law's binder does it: tree parts only exist when the bound block is a trunk.
fn bound(sample: &str) -> Vec<LawTemplate> {
    let tree = content().registry.trees.iter().find(|t| t.trunk == s(sample));
    let part = |k: Option<Sym>| k.filter(|k| k.is_some()).map(|k| k.as_str()).unwrap_or("no.such.thing");
    parse(|x| { let mut x = x.to_string();
    for (hole, with) in [("bind.leaf", part(tree.map(|t| t.leaf))), ("bind.sapling", part(tree.map(|t| t.sapling))), ("bind.fruit", part(tree.map(|t| t.fruit))), ("bind.trunk", sample), ("bind", sample)] { x = x.replace(&format!("\"{hole}\""), &format!("\"{with}\"")); }
    x })
}
fn is_bound(k: Sym) -> bool { k.as_str() == BIND || k.as_str().starts_with("bind.") }
fn all_rules(t: &LawTemplate) -> impl Iterator<Item = (&LawRule, bool)> { t.law.rules.iter().map(|r| (r, false)).chain(t.omen_rules.iter().map(|r| (r, true))) }
fn cost(r: &Rule) -> u32 { r.effects.iter().map(|e| e.cost()).sum() }
fn s(k: &str) -> Sym { Sym::new(k) }
fn is_air(x: &Sel) -> bool { x.id == s("air") }

fn where_sel(w: &Where) -> Option<&Sel> { match w { Where::RandomNear { sel, .. } | Where::Ring { sel, .. } => Some(sel), _ => None } }
/// Every selector a rule mentions.
fn sels(r: &LawRule) -> Vec<&Sel> {
    let mut v = vec![&r.host];
    match &r.rule.on { Trigger::Broken { by } | Trigger::Touched { by } | Trigger::Hit { by } | Trigger::Died { by } => v.push(by), Trigger::Strikes { what } | Trigger::Ate { what } | Trigger::Killed { what } | Trigger::Sees { what } => v.push(what), _ => {} }
    for c in &r.rule.conds { match &c.c { Cond::Is { sel, .. } => v.push(sel), Cond::Near { what, .. } | Cond::Adjacent { what, .. } | Cond::Holding { what, .. } => v.push(what), _ => {} } }
    for e in &r.rule.effects { match e {
        Effect::SetBlock { at, .. } | Effect::SetFlag { at, .. } | Effect::SetLevel { at, .. } | Effect::Break { at, .. } | Effect::Feel { at, .. } => v.extend(where_sel(at)),
        Effect::Spread { into, .. } => v.push(into), Effect::Teach { whom, .. } => v.push(whom), _ => {} } }
    v
}
/// Does anything shipped match this selector? People and spells cannot be checked here.
fn resolves(x: &Sel, r: &Registry) -> bool {
    let k = x.kinds.0;
    if k & (Kinds::VILLAGER.0 | Kinds::PLAYER.0) != 0 || k == Kinds::SPELL.0 { return true; }
    let hit = |kind: Kinds, key: Sym, tags: &[Sym], p: &Props| x.matches(kind, key, tags, p);
    r.blocks.iter().any(|d| d.key.is_some() && hit(Kinds::BLOCK, d.key, &d.tags, &d.props)) || r.species.iter().any(|d| hit(Kinds::CREATURE, d.key, &d.tags, &d.props)) || r.items.iter().any(|d| hit(Kinds::ITEM, d.key, &d.tags, &d.props))
        || (k == 0 && r.structures.iter().any(|d| hit(Kinds::ANY, d.key, &d.tags, &Props::EMPTY)))
}

#[test] fn parses_and_is_complete() {
    let v = laws(); assert!(v.len() >= 80, "{} laws", v.len());
    let keys: Vec<Sym> = v.iter().map(|t| t.law.key).collect();
    for k in DESIGNED.split_whitespace() { assert!(keys.contains(&s(k)), "missing designed law {k}"); }
    assert!(v.len() - DESIGNED.split_whitespace().count() >= 30, "needs 30 laws beyond the designed ones");
    let errs: Vec<&String> = content().errors.iter().filter(|e| e.starts_with("law ") || e.starts_with("laws/")).collect();
    assert!(errs.is_empty(), "{errs:?}");
}

#[test] fn validator_changes_nothing() {
    // validate::law clamps and drops silently. A law that comes back different was written out of range or names something missing.
    let reg = &content().registry; let plain = laws();
    let variants: Vec<Vec<LawTemplate>> = SAMPLES.iter().map(|x| bound(x)).collect();
    for (i, t) in plain.iter().enumerate() {
        let mut ok = false; let mut why = String::new();
        for (v, sample) in variants.iter().zip(SAMPLES) {
            let before = &v[i]; let mut law = before.law.clone();
            match validate::law(&mut law, reg) {
                Err(e) => why = format!("{sample}: {}", e.0),
                Ok(()) if law == before.law => {
                    // Omen rules go through the same rule validator.
                    let mut omen = before.law.clone(); omen.rules = before.omen_rules.clone(); omen.mods.clear(); omen.dials.clear();
                    let want = omen.clone();
                    if validate::law(&mut omen, reg).is_ok() && omen == want { ok = true; } else { why = format!("{sample}: an omen rule was clamped or dropped"); }
                }
                Ok(()) => { let n = law.rules.len(); why = format!("{sample}: clamped or dropped ({} of {} rules left; first difference at rule {:?})", n, before.law.rules.len(), law.rules.iter().zip(&before.law.rules).position(|(a, b)| a != b)); }
            }
            if ok { break; }
        }
        assert!(ok, "{}: {why}", t.law.key);
    }
}

#[test] fn texts_and_names() {
    for t in laws() {
        let k = t.law.key; let holes = |x: &str| ["{s}", "{ss}", "{S}", "{Ss}"].iter().map(|h| x.matches(h).count()).sum::<usize>();
        assert!(t.law.name.len() + 11 * holes(&t.law.name) <= limits::NAME_LEN, "{k}: name too long once a thing's name is filled in");
        assert!(t.law.text.len() + 11 * holes(&t.law.text) <= limits::LORE_LEN, "{k}: sentence too long");
        assert!(t.law.text.len() >= 60 && t.omen.len() >= 25 && t.murmur.len() >= 25, "{k}: needs a real sentence, omen and murmur");
        assert!(t.omen.len() <= 150 && t.murmur.len() <= limits::SAY_LEN, "{k}: omen or murmur too long");
        let bound = as_text(&t).contains("\"bind");
        for x in [&t.law.name, &t.law.text, &t.omen, &t.murmur] {
            assert!(bound || holes(x) == 0, "{k}: uses {{s}} but binds nothing");
            // ws-law also fills {V} (the village), {q} {Q} {claim} (what the villagers say) and {u} {uu} (the counted unit).
            let mut bare = (*x).clone(); for h in ["{ss}", "{s}", "{Ss}", "{S}", "{V}", "{q}", "{Q}", "{claim}", "{uu}", "{u}"] { bare = bare.replace(h, ""); }
            assert!(!bare.contains(['{', '}']), "{k}: stray brace");
            // ws-law lower-cases the name it fills in (and title-cases it in law names), so a sentence may not open with the lower-case hole.
            assert!(std::ptr::eq(x, &t.law.name) || (!x.starts_with("{s") && !x.contains(". {s") && !x.contains("? {s")), "{k}: a sentence starts with {{s}}; use {{S}} or {{Ss}}");
        }
        assert!(!bound || holes(&t.law.name) > 0 || holes(&t.law.text) > 0, "{k}: binds a thing but never names it");
        assert!(ICONS.split_whitespace().any(|i| t.law.icon == s(i)), "{k}: unknown icon {}", t.law.icon);
        assert!(t.aspect.is_some() && t.aspect.as_str().len() <= 16 && t.aspect.as_str().bytes().all(|b| b.is_ascii_lowercase()), "{k}: aspect {}", t.aspect);
        assert!((1..=4).contains(&t.wild), "{k}: wild"); assert_eq!(t.law.strength, 60, "{k}: written for strength 60");
        assert!(!t.law.tags.is_empty() && !t.omen_rules.is_empty() && !t.feeds.is_empty(), "{k}: tags, omen rules and feeds");
    }
}
fn as_text(t: &LawTemplate) -> String { ron::to_string(t).unwrap_or_default() }

#[test] fn selectors_match_shipped_things() {
    let reg = &content().registry;
    for t in laws() {
        let k = t.law.key;
        let mut all: Vec<&Sel> = all_rules(&t).flat_map(|(r, _)| sels(r)).collect();
        // A belief's subject is a word from ws-mind's lexicon (moon, river, pip ...), not always a thing in the registry.
        all.extend(t.law.mods.iter().map(|m| &m.sel)); all.extend(t.feeds.iter().filter(|f| !matches!(f.src, FeedSrc::Belief(_)) || f.sel.id.is_none()).map(|f| &f.sel)); all.extend(t.gates.iter().map(|g| &g.sel));
        for x in all { if !is_bound(x.id) && x.id != s(YOU) { assert!(resolves(x, reg), "{k}: nothing shipped matches {x:?}"); } }
        // Tree parts may only stand in selectors (ws-law resolves them; the content check does not know them).
        for (r, _) in all_rules(&t) { for e in &r.rule.effects { match e {
            Effect::SetBlock { to: BlockRef::Id(x), .. } | Effect::Spread { to: BlockRef::Id(x), .. } | Effect::Drop { item: x, .. } | Effect::Spawn { what: SpawnRef::Species(x), .. } => assert!(!x.as_str().starts_with("bind."), "{k}: {x} outside a selector"),
            _ => {} } } }
        for (r, _) in all_rules(&t) {
            assert!(r.host.kinds.0 != 0, "{k}: a host needs kinds (0 would be read as a block)");
            for e in &r.rule.effects { if let Effect::Fx { fx, sound } = e {
                assert!(FX.split_whitespace().any(|f| *fx == s(f)), "{k}: unknown fx {fx}");
                assert!(SOUNDS.split_whitespace().any(|f| *sound == s(f)) || SOUND_PREFIXES.iter().any(|p| sound.as_str().starts_with(p)), "{k}: unknown sound {sound}");
            } }
        }
        for m in &t.law.mods { assert!(matches!(m.op, Math::Add | Math::Sub) && m.v <= 80, "{k}: mods only add or subtract, at most 80"); }
        for d in &t.law.dials { match d.dial {
            Dial::SkyTint | Dial::GrassTint | Dial::WaterTint => assert!(d.v > 0 && d.v <= 0xFF_FFFF, "{k}: tint"),
            Dial::Gravity => assert!((60..=150).contains(&d.v), "{k}: gravity {}", d.v),
            _ => assert!((25..=400).contains(&d.v) && d.v != 100, "{k}: dial {:?} = {}", d.dial, d.v) } }
    }
}

/// The stability argument, rule by rule. See docs/build/laws.md "Why nothing runs away".
#[test] fn every_rule_stays_bounded() {
    let player = Kinds::PLAYER; let v = laws();
    // Guard against this test passing because it looked at nothing.
    let (rules, costed) = v.iter().flat_map(all_rules).fold((0, 0), |(n, c), (r, _)| (n + 1, c + (cost(&r.rule) > 0) as u32));
    assert!(rules >= 300 && costed >= 90, "{rules} rules, {costed} with a cost");
    for t in v {
        let k = t.law.key;
        for (lr, omen) in all_rules(&t) {
            let r = &lr.rule; let c = cost(r);
            // 1. The budget can pay for the whole rule, and refills slowly.
            assert!(c <= r.budget.cap as u32, "{k}: rule costs {c}, budget holds {}", r.budget.cap);
            let only_emit = r.effects.iter().all(|e| e.cost() == 0 || matches!(e, Effect::Emit { .. }));
            if c > 0 { assert!(r.budget.regen >= 1 && r.budget.regen <= if only_emit { 30 } else { 12 }, "{k}: regen {} per minute", r.budget.regen); }
            if omen { assert!(only_emit, "{k}: an omen may only use free effects and Emit"); }
            // 2. Nothing a law does is unbounded in one step.
            for e in &r.effects {
                assert!(!matches!(e, Effect::Explode { .. } | Effect::Teach { .. } | Effect::Teleport { .. } | Effect::Transform { .. }), "{k}: effect not allowed in base laws: {e:?}");
                if let Effect::ModProp { dur: 0, v, .. } = e { assert!(r.on == Trigger::Born && *v <= 25, "{k}: a permanent change is only allowed once, at birth"); }
                if let Effect::Weather { .. } = e { assert!(r.budget.cap >= 50 && r.budget.regen == 1 && r.cooldown >= limits::CD_WEATHER, "{k}: weather must be rare"); }
                if let Effect::SetFlag { flag: Flag::Burning, .. } = e { assert!(r.budget.regen <= 2, "{k}: at most one ignition a minute"); }
                if let Effect::Count { key, delta } = e {
                    assert!(key.id.as_str().starts_with("c_") && *delta > 0, "{k}: counter");
                    assert!(r.conds.iter().any(|x| !x.not && matches!(&x.c, Cond::Counter { key: kk, cmp: Cmp::Lt | Cmp::Le, .. } if kk == key)), "{k}: counter {} needs a cap", key.id);
                }
            }
            if matches!(r.on, Trigger::Signal(_)) { assert!(!r.effects.iter().any(|e| matches!(e, Effect::Emit { .. })), "{k}: a signal rule may not emit (no chains)"); }
            // 3. Whatever makes or moves matter needs a limiter that is not the budget.
            let player_paced = match &r.on { Trigger::Broken { .. } | Trigger::Placed | Trigger::Used | Trigger::Hit { .. } | Trigger::Died { .. } | Trigger::Ate { .. } | Trigger::Hurt => true, Trigger::Touched { by } => by.kinds == player, _ => false };
            let density = r.conds.iter().any(|x| !x.not && matches!(&x.c, Cond::Near { cmp: Cmp::Lt | Cmp::Le, .. } | Cond::Counter { cmp: Cmp::Lt | Cmp::Le, .. }));
            let uses_up_here = r.effects.iter().any(|e| matches!(e, Effect::SetBlock { at: Where::Here, .. } | Effect::Break { at: Where::Here, .. } | Effect::Consume));
            let grows_into_air_above = r.effects.iter().any(|e| matches!(e, Effect::SetBlock { at: Where::Above, .. })) && r.conds.iter().any(|x| !x.not && matches!(&x.c, Cond::Adjacent { what, dirs } if is_air(what) && dirs & 4 != 0));
            let limited = player_paced || density || uses_up_here || grows_into_air_above;
            for e in &r.effects { match e {
                Effect::Spawn { .. } => assert!(density, "{k}: a spawn needs a `Near .. Lt n` test on what it spawns"),
                Effect::Spread { .. } => assert!(density || uses_up_here, "{k}: a spread needs a density test or must move (clear its own cell)"),
                Effect::SetBlock { to, .. } if *to != BlockRef::Air => assert!(limited, "{k}: SetBlock needs a limiter"),
                Effect::Drop { .. } => assert!(limited || (r.budget.regen <= 1 && r.budget.cap <= 4), "{k}: an item source may give at most one a minute"),
                _ => {} } }
            // 4. A spawn guard must look at the species it makes.
            for e in &r.effects { if let Effect::Spawn { what, .. } = e {
                let who = match what { SpawnRef::Species(x) => *x, SpawnRef::Same => lr.host.id };
                assert!(r.conds.iter().any(|x| !x.not && matches!(&x.c, Cond::Near { what, cmp: Cmp::Lt | Cmp::Le, n, .. } if what.id == who && *n <= 6)), "{k}: spawn of {who} is not capped by its own numbers");
            } }
        }
        // 5. Signals are answered inside the law (or by ws-mind), so nothing is emitted into the void.
        for omen in [false, true] {
            let mine: Vec<&LawRule> = all_rules(&t).filter(|(_, o)| *o == omen).map(|(r, _)| r).collect();
            for r in &mine { for e in &r.rule.effects { if let Effect::Emit { signal, .. } = e {
                assert!(MIND_HOOKS.iter().any(|h| *signal == s(h)) || mine.iter().any(|x| x.rule.on == Trigger::Signal(*signal)), "{k}: nobody answers signal {signal}");
            } } }
        }
    }
}

/// Block-to-block changes made by laws must not form a loop (a loop could churn a field for ever).
#[test] fn block_changes_have_no_cycles() {
    let reg = &content().registry; let mut edges: Vec<(Sym, Sym, Sym)> = vec![];
    for t in laws() { for (lr, _) in all_rules(&t) { for e in &lr.rule.effects { if let Effect::SetBlock { at, to: BlockRef::Id(to) } = e {
        let from: Vec<Sym> = match at { Where::Here | Where::Other | Where::Target => reg.blocks.iter().filter(|d| d.key.is_some() && lr.host.matches(Kinds::BLOCK, d.key, &d.tags, &d.props)).map(|d| d.key).collect(),
            Where::RandomNear { sel, .. } | Where::Ring { sel, .. } => reg.blocks.iter().filter(|d| d.key.is_some() && sel.matches(Kinds::BLOCK, d.key, &d.tags, &d.props)).map(|d| d.key).collect(), _ => vec![] };
        // A dug cell is empty by the time a `Broken` rule's edit lands, so "stone -> glowcap" and "soil -> water" at `Here` convert nothing.
        if matches!(lr.rule.on, Trigger::Broken { .. }) && matches!(at, Where::Here) { continue; }
        for f in from { if f != s("air") && f != *to { edges.push((f, *to, t.law.key)); } }
    } } } }
    fn reach(from: Sym, goal: Sym, edges: &[(Sym, Sym, Sym)], seen: &mut Vec<Sym>) -> bool {
        if seen.contains(&from) { return false; } seen.push(from);
        edges.iter().any(|(a, b, _)| *a == from && (*b == goal || reach(*b, goal, edges, seen)))
    }
    for (a, b, law) in &edges { assert!(!reach(*b, *a, &edges, &mut vec![]), "{law}: {a} -> {b} closes a loop"); }
}

#[test] fn chains_escalate() {
    let v = laws(); let get = |k: Sym| v.iter().find(|t| t.law.key == k);
    for t in &v {
        let k = t.law.key;
        for r in &t.law.replaces { assert!(get(*r).is_some(), "{k}: replaces unknown {r}"); }
        for f in &t.feeds { if let FeedSrc::LawActive(p) = &f.src { assert!(get(*p).is_some_and(|p| p.wild <= t.wild), "{k}: fed by a wilder or missing law {p}"); } }
        if t.next.is_none() { continue; }
        let n = get(t.next).unwrap_or_else(|| panic!("{k}: unknown next"));
        assert!(n.law.replaces.contains(&k), "{k}: {} must list it in replaces", t.next);
        assert!(n.tier >= t.tier && n.wild >= t.wild && n.group == t.group, "{k}: next must not be smaller, tamer or in another group");
        assert!(n.feeds.iter().any(|f| f.src == FeedSrc::LawActive(k)), "{k}: {} is not fed by it", t.next);
        // ws-law keys a bound law "template.thing", so `replaces` cannot name it: the stages must meet on (thing, aspect) instead.
        if as_text(t).contains("\"bind") { assert!(n.aspect == t.aspect && as_text(n).contains("\"bind"), "{k}: a bound law and its next stage need the same aspect"); }
        // What the old law changed in the world's numbers, the new one keeps (it replaces it in place). `burnt_land_remembers` is the one deliberate reversal.
        if k != s("burnt_land_remembers") { for m in &t.law.mods { assert!(n.law.mods.iter().any(|x| x.sel == m.sel && x.prop == m.prop && x.op == m.op && x.v >= m.v.min(10)), "{k}: {} drops {:?} on {:?}", t.next, m.prop, m.sel); } }
        let mut depth = 1; let mut cur = n; while cur.next.is_some() { cur = get(cur.next).unwrap(); depth += 1; assert!(depth <= 3, "{k}: chain too long"); }
    }
}

/// A sequel is fed by `LawActive(parent)` without being the parent's `next`: it must be able to stand beside the parent.
#[test] fn sequels_stand_beside_their_parents() {
    let v = laws(); let get = |k: Sym| v.iter().find(|t| t.law.key == k);
    let bound = |t: &LawTemplate| as_text(t).contains("\"bind");
    let mut sequels = 0;
    for t in &v { for f in &t.feeds { if let FeedSrc::LawActive(p) = &f.src {
        let parent = get(*p).unwrap_or_else(|| panic!("{}: fed by unknown law {p}", t.law.key));
        if parent.next == t.law.key { continue; }
        sequels += 1;
        assert!(!(parent.aspect == t.aspect && bound(parent) == bound(t)), "{}: shares aspect {} with {p}, so one would push the other out", t.law.key, t.aspect);
        assert!(!t.law.replaces.contains(p), "{}: a sequel does not replace {p}", t.law.key);
        // A law about one thing can only follow from a law about that thing.
        assert!(!bound(t) || bound(parent), "{}: binds a thing but {p} has none to hand on", t.law.key);
    } } }
    assert!(sequels >= 50, "{sequels} sequels");
}

#[test] fn covers_every_kind_of_player() {
    let v = laws();
    for g in LawGroup::ALL { let n = v.iter().filter(|t| t.group == *g).count(); assert!(n >= 6, "{g:?} has {n} laws"); }
    for tier in Tier::ALL { assert!(v.iter().any(|t| t.tier == *tier), "{tier:?}"); }
    for a in ARCHETYPES.split_whitespace() { let n = v.iter().filter(|t| t.law.tags.contains(&s(a))).count(); assert!(n >= 3, "{a} has {n} laws"); }
    // Different lives, different worlds: no two kinds of player share more than a third of their laws.
    let set = |a: &str| -> Vec<Sym> { v.iter().filter(|t| t.law.tags.contains(&s(a))).map(|t| t.law.key).collect() };
    let kinds: Vec<&str> = ARCHETYPES.split_whitespace().collect();
    for (i, a) in kinds.iter().enumerate() { for b in &kinds[i + 1..] {
        let (x, y) = (set(a), set(b)); let both = x.iter().filter(|k| y.contains(k)).count();
        assert!(both * 3 <= x.len() + y.len() - both, "{a} and {b} share {both} of {} laws", x.len() + y.len() - both);
    } }
    // An archetype must be able to reach a law at the Tame setting too.
    for a in ARCHETYPES.split_whitespace() { assert!(v.iter().any(|t| t.law.tags.contains(&s(a)) && t.wild == 1 && t.tier == Tier::Minor), "{a} has no gentle first law"); }
    for n in ["folk", "crops", "tamed", "home", "night", "far", "creation", "wild"] { assert!(v.iter().any(|t| t.feeds.iter().any(|f| f.src == FeedSrc::Neglect(s(n)))), "nothing answers neglect of {n}"); }
    let preds: Vec<Sym> = v.iter().flat_map(|t| t.feeds.iter()).filter_map(|f| if let FeedSrc::Belief(p) = &f.src { Some(*p) } else { None }).collect();
    for p in PREDICATES.split_whitespace() { assert!(preds.contains(&s(p)), "no law listens to belief {p}"); }
    let verbs: Vec<Verb> = v.iter().flat_map(|t| t.feeds.iter()).filter_map(|f| if let FeedSrc::Deed(x) = &f.src { Some(*x) } else { None }).collect();
    for x in [Verb::Dig, Verb::Place, Verb::Fell, Verb::Kill, Verb::Hurt, Verb::Plant, Verb::Harvest, Verb::Craft, Verb::Fuse, Verb::Describe, Verb::Cast, Verb::Miscast, Verb::Talk, Verb::Claim, Verb::Give, Verb::Steal, Verb::Trade, Verb::Feed, Verb::Tame, Verb::Burn, Verb::Eat, Verb::Sleep, Verb::Walk, Verb::Swim, Verb::Discover, Verb::Die, Verb::Idle] {
        assert!(verbs.contains(&x), "no law is fed by {x:?}");
    }
    // Every law changes the world's numbers, not only how things act: at least one mod, dial or costed rule.
    for t in &v { assert!(!t.law.mods.is_empty() || !t.law.dials.is_empty() || t.law.rules.iter().any(|r| cost(&r.rule) > 0), "{}: only cosmetic", t.law.key); }
}

/// Two players of one style who pick different targets must not get the same world: every style that has a target
/// (a prey, a tree, a rock, a crop, a block, a fuel, a creed) has laws that bind to it, with a second act, and a bound
/// law says in its name or sentence which thing it is about.
#[test] fn different_targets_make_different_worlds() {
    let v = laws();
    let is_bound = |t: &LawTemplate| as_text(t).contains("\"bind");
    for a in "hunter lumberjack miner builder farmer prophet liar arsonist tamer wizard".split_whitespace() {
        let mine: Vec<&LawTemplate> = v.iter().filter(|t| t.law.tags.contains(&s(a)) && is_bound(t)).collect();
        assert!(mine.len() >= 2, "{a}: {} laws bind to the player's target", mine.len());
        assert!(mine.iter().any(|t| t.tier >= Tier::Major), "{a}: no bound law beyond Minor");
        // The bound laws alone must move the signature by a visible amount between two such players (ws-law: 35 * x / (x + 1200),
        // x = both players' tier weights at full strength for the best three stages they can hold on one thing).
        let mut w: Vec<u32> = mine.iter().map(|t| match t.tier { Tier::Minor => 100, Tier::Major => 300, Tier::Epochal => 800 }).collect();
        w.sort_unstable_by(|x, y| y.cmp(x)); let x = 2 * w.iter().take(3).sum::<u32>();
        assert!(35 * x / (x + 1200) >= 14, "{a}: bound laws are too light to tell two players apart ({x})");
    }
    for t in v.iter().filter(|t| is_bound(t)) {
        let named = |x: &str| ["{s}", "{ss}", "{S}", "{Ss}", "{q}", "{Q}", "{claim}"].iter().any(|h| x.contains(h));
        assert!(named(&t.law.name) || named(&t.law.text), "{}: a bound law must say what it is bound to", t.law.key);
    }
}
