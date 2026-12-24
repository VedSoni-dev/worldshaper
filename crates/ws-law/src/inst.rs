//! Templates -> laws: binding `bind` to the thing that fed the template, naming it, and scaling by strength.
use crate::{deeds::Syms, state::Names};
use ws_types::*;

pub fn lower(s: &str) -> String { s.trim().to_lowercase() }
pub fn cap_first(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
pub fn lower_first(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() }
/// "a wolf", "an elder log".
pub fn a(word: &str) -> String { format!("{} {word}", if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }) }

/// English plural, good enough for made-up nouns.
pub fn plural(s: &str) -> String {
    let (head, last) = match s.rfind(' ') { Some(i) => (&s[..=i], &s[i + 1..]), None => ("", s) };
    let p = if last.is_empty() { String::new() }
        else if ["fish", "deer", "sheep", "grain", "moss", "grass", "kelp", "turf", "wool"].iter().any(|x| last.ends_with(x)) { last.to_string() }
        else if let Some(stem) = last.strip_suffix("fe").filter(|_| ["knife", "life", "wife"].contains(&last)) { format!("{stem}ves") }
        else if let Some(stem) = last.strip_suffix('f').filter(|_| ["wolf", "leaf", "calf", "half", "elf", "shelf", "loaf", "thief"].iter().any(|x| last.ends_with(x))) { format!("{stem}ves") }
        else if last.ends_with(['s', 'x', 'z']) || last.ends_with("ch") || last.ends_with("sh") { format!("{last}es") }
        else if let Some(stem) = last.strip_suffix('y').filter(|st| !st.ends_with(['a', 'e', 'i', 'o', 'u']) && !st.is_empty()) { format!("{stem}ies") }
        else { format!("{last}s") };
    format!("{head}{p}")
}
pub fn pretty(key: Sym) -> String { key.as_str().replace(['_', '.', ':'], " ") }

/// Words for a bound thing. Tree trunks are called by their tree, so "paleleaf log" gives "the paleleaf trees".
pub fn names(reg: &Registry, t: Thing) -> Names {
    if t.key.is_none() { return Names::default(); }
    let (u, uu) = match t.kind {
        ThingKind::Creature => match reg.species(t.key) { Some(d) if !d.name.is_empty() => { let u = lower(&d.name); let uu = if d.plural.is_empty() { plural(&u) } else { lower(&d.plural) }; (u, uu) } _ => { let u = pretty(t.key); let uu = plural(&u); (u, uu) } },
        _ => { let u = if reg.exists(t) { lower(reg.name(t)) } else { pretty(t.key) }; let uu = plural(&u); (u, uu) }
    };
    let (u, uu) = (text::clean(&u, limits::NAME_LEN), text::clean(&uu, limits::NAME_LEN + 4));
    if t.kind == ThingKind::Block && let Some(tree) = reg.trees.iter().find(|x| x.trunk == t.key) {
        let s = if tree.name.is_empty() { pretty(tree.key) } else { lower(&tree.name) };
        let s = text::clean(&s, limits::NAME_LEN);
        return Names { ss: format!("{s} trees"), s, u, uu, q: String::new() };
    }
    Names { s: u.clone(), ss: uu.clone(), u, uu, q: String::new() }
}

/// Words for the subject of a belief. `phrase` (laws made straight from a conviction) reads as a noun phrase on its own:
/// "wolves", "the moon", "you", "jun". Otherwise it is the plain name, for templates that write "the {s}" themselves.
pub fn belief_names(reg: &Registry, subject: Thing, quote: &str, phrase: bool) -> Names {
    const UNIQUE: [&str; 24] = ["moon", "sun", "sky", "well", "river", "bell", "sea", "rain", "wind", "night", "dark", "forest", "mountain", "village", "stars", "storm", "snow", "fog", "dawn", "dusk", "lake", "mill", "shrine", "valley"];
    let mut n = names(reg, subject);
    // "The moon is a god" reads on as "the moon is a god"; "Jun stole from Dov" keeps its capital.
    const LEADS: [&str; 16] = ["The", "A", "An", "You", "Your", "Our", "All", "No", "Every", "Some", "This", "That", "These", "Those", "It", "They"];
    let q = quote.trim().trim_end_matches('.');
    let q = if LEADS.contains(&q.split(' ').next().unwrap_or("")) || reg_word(reg, q) { lower_first(q) } else { q.to_string() };
    n.q = text::clean(if q.is_empty() { "it" } else { &q }, 120);
    if phrase {
        let s = if subject.kind == ThingKind::Creature { n.ss.clone() } else if UNIQUE.contains(&n.s.as_str()) { format!("the {}", n.s) } else { n.s.clone() };
        n = Names { s: s.clone(), ss: s.clone(), u: s.clone(), uu: s, q: n.q };
    }
    n
}

/// Replace `{s}` `{ss}` (as written), `{S}` `{Ss}` (capitalised), `{u}` `{uu}` (the counted unit). `title` capitalises every word put in.
pub fn fill(text: &str, n: &Names, title: bool) -> String {
    if !text.contains('{') { return text.to_string(); }
    // Title case for what is put in, with its small words kept small: "the Moon", "Wolves of the North".
    const SMALL: [&str; 15] = ["the", "of", "a", "an", "and", "to", "in", "on", "for", "with", "at", "by", "is", "are", "from"];
    let t = |s: &str| if title { s.split(' ').map(|w| if SMALL.contains(&w.to_lowercase().as_str()) { w.to_lowercase() } else { cap_first(w) }).collect::<Vec<_>>().join(" ") } else { s.to_string() };
    let out = text.replace("{Ss}", &cap_first(&t(&n.ss))).replace("{SS}", &cap_first(&t(&n.ss))).replace("{ss}", &t(&n.ss)).replace("{S}", &cap_first(&t(&n.s))).replace("{s}", &t(&n.s)).replace("{uu}", &t(&n.uu)).replace("{u}", &t(&n.u))
        .replace("{Q}", &cap_first(&t(&n.q))).replace("{q}", &t(&n.q)).replace("{claim}", &n.q).replace("{V}", VILLAGE).replace("{n}", "most").replace("{of}", "all");
    if title { cap_first(&out) } else { out }
}
/// SPEC ruling 12.
pub const VILLAGE: &str = "Wrenfold";

/// Does the sentence begin with the name of a shipped thing ("Woolbacks are holy")? Those are common nouns.
fn reg_word(reg: &Registry, sentence: &str) -> bool {
    let first = sentence.split(' ').next().unwrap_or("").to_lowercase();
    !first.is_empty() && (reg.species.iter().any(|d| d.name.to_lowercase() == first || d.plural.to_lowercase() == first || plural(&d.name.to_lowercase()) == first) || reg.item_ix.keys().chain(reg.block_ix.keys()).any(|k| k.as_str() == first || plural(k.as_str()) == first))
}

/// A template's omen as a clause: capitalised, bound, without a full stop.
pub fn omen(t: &LawTemplate, n: &Names) -> String { cap_first(fill(&t.omen, n, false).trim().trim_end_matches('.')) }

pub fn text_uses_bind(s: &str) -> bool { ["{s}", "{ss}", "{S}", "{Ss}", "{SS}", "{u}", "{uu}", "{q}", "{Q}", "{claim}"].iter().any(|k| s.contains(k)) }

/// Visits every content key inside a rule.
fn rule_syms(r: &mut Rule, f: &mut impl FnMut(&mut Sym)) {
    use Trigger::*;
    match &mut r.on { Broken { by } | Touched { by } | Hit { by } | Died { by } => f(&mut by.id), Strikes { what } | Ate { what } | Killed { what } | Sees { what } => f(&mut what.id), _ => {} }
    for c in &mut r.conds { match &mut c.c { Cond::Is { sel, .. } => f(&mut sel.id), Cond::Near { what, .. } | Cond::Adjacent { what, .. } | Cond::Holding { what, .. } => f(&mut what.id), _ => {} } }
    let at = |w: &mut Where, f: &mut dyn FnMut(&mut Sym)| if let Where::RandomNear { sel, .. } | Where::Ring { sel, .. } = w { f(&mut sel.id) };
    for e in &mut r.effects {
        match e {
            Effect::SetBlock { at: w, to } => { at(w, f); if let BlockRef::Id(k) = to { f(k) } }
            Effect::SetFlag { at: w, .. } | Effect::SetLevel { at: w, .. } | Effect::Break { at: w, .. } | Effect::Feel { at: w, .. } => at(w, f),
            Effect::Spread { to, into, .. } => { if let BlockRef::Id(k) = to { f(k) } f(&mut into.id) }
            Effect::Spawn { what: SpawnRef::Species(k), .. } => f(k),
            Effect::Transform { into, .. } => f(into), Effect::Drop { item, .. } => f(item), Effect::Teach { whom, .. } => f(&mut whom.id),
            _ => {}
        }
    }
}
fn law_syms(law: &mut Law, f: &mut impl FnMut(&mut Sym)) {
    for r in &mut law.rules { f(&mut r.host.id); rule_syms(&mut r.rule, f); }
    for m in &mut law.mods { f(&mut m.sel.id); }
}
fn is_bind(k: Sym, sy: &Syms) -> bool { k == sy.bind || k == sy.bind_leaf || k == sy.bind_sapling || k == sy.bind_fruit || k == sy.bind_trunk }

/// True when the template mentions the bound thing anywhere, so each fed family gets its own record.
pub fn parametric(t: &LawTemplate, sy: &Syms) -> bool {
    let mut hit = false;
    let mut probe = t.law.clone(); probe.rules.extend(t.omen_rules.iter().cloned());
    law_syms(&mut probe, &mut |k| hit |= is_bind(*k, sy));
    hit || [&t.law.name, &t.law.text, &t.omen, &t.murmur].iter().any(|s| text_uses_bind(s)) || t.gates.iter().any(|g| is_bind(g.sel.id, sy))
}

/// Key of the law a template makes for one bound thing: "prey_grows_wary.woolback". Stable and within the key length limit.
pub fn instance_key(tpl: Sym, bind: Thing) -> Sym {
    if bind.key.is_none() { return tpl; }
    let full = format!("{}.{}", tpl.as_str(), bind.key.as_str());
    if full.len() <= sym::MAX_KEY_LEN && let Some(k) = Sym::try_new(&full) { return k; }
    let head: String = tpl.as_str().chars().take(28).collect();
    Sym::new(&format!("{head}.{:012x}", bind.key.stable_hash() & 0xFFFF_FFFF_FFFF))
}

fn binder<'a>(bind: Thing, reg: &'a Registry, sy: &'a Syms) -> impl FnMut(&mut Sym) + 'a {
    let tree = reg.trees.iter().find(|x| x.trunk == bind.key);
    let or = move |k: Sym| if k.is_none() { sy.nothing } else { k };
    move |k: &mut Sym| {
        if *k == sy.bind || *k == sy.bind_trunk { *k = or(bind.key) }
        else if *k == sy.bind_leaf { *k = or(tree.map(|t| t.leaf).unwrap_or(Sym::NONE)) }
        else if *k == sy.bind_sapling { *k = or(tree.map(|t| t.sapling).unwrap_or(Sym::NONE)) }
        else if *k == sy.bind_fruit { *k = or(tree.map(|t| t.fruit).unwrap_or(Sym::NONE)) }
    }
}

/// Bind and validate a template's rules (the law itself or its omen). Rules whose references do not exist in this world are dropped.
pub fn bind_rules(rules: &[LawRule], bind: Thing, reg: &Registry, sy: &Syms) -> Vec<LawRule> {
    let mut b = binder(bind, reg, sy);
    let mut probe = Law { key: sy.bind, name: "omen".into(), rules: rules.to_vec(), ..Law::default() };
    law_syms(&mut probe, &mut b);
    let _ = validate::law(&mut probe, reg);
    probe.rules
}

/// The law this template makes for `bind`, as authored (strength 60 numbers). None when nothing in it would work in this world.
pub fn instantiate(t: &LawTemplate, bind: Thing, n: &Names, reg: &Registry, sy: &Syms) -> Option<Law> {
    let mut law = t.law.clone();
    { let mut b = binder(bind, reg, sy); law_syms(&mut law, &mut b); for k in &mut law.replaces { b(k); } }
    law.key = instance_key(t.law.key, bind);
    law.name = fill(&law.name, n, true); law.text = fill(&law.text, n, false);
    validate::law(&mut law, reg).ok()?;
    Some(law)
}

/// `v * strength * mag / 6000`: authored numbers are what the law does at strength 60 in a world of ordinary wildness.
pub fn scale(v: u32, strength: u8, mag: u32) -> u32 { (v as u64 * strength as u64 * mag as u64 / 6000) as u32 }

/// A copy with every scalable number scaled, and `strength` set to 100 so that nobody scales it twice.
pub fn scaled(law: &Law, strength: u8, mag: u32) -> Law {
    let mut l = law.clone();
    for r in &mut l.rules {
        r.rule.chance = scale(r.rule.chance as u32, strength, mag).clamp(1, 10_000) as u16;
        // A weak law fires less often, but a rule must always be able to afford itself once.
        let cost: u32 = r.rule.effects.iter().map(|e| e.cost()).sum();
        let floor = cost.min(r.rule.budget.cap as u32).max(1);
        r.rule.budget.cap = scale(r.rule.budget.cap as u32, strength, mag).clamp(floor, (limits::BUDGET_CAP as u32).max(floor)) as u8;
        r.rule.budget.regen = scale(r.rule.budget.regen as u32, strength, mag).min(limits::BUDGET_REGEN as u32) as u8;
    }
    for m in &mut l.mods { *m = scaled_mod(m, strength, mag); }
    for d in &mut l.dials { d.v = scaled_dial(*d, strength, mag); }
    l.strength = 100;
    l
}
pub fn scaled_mod(m: &PropMod, strength: u8, mag: u32) -> PropMod {
    let mut m = m.clone();
    if matches!(m.op, Math::Add | Math::Sub) { m.v = scale(m.v as u32, strength, mag).clamp(1, 100) as u8; }
    m
}
pub fn scaled_dial(d: DialMod, strength: u8, mag: u32) -> u32 {
    if crate::sig::is_tint(d.dial) { return d.v; }
    let delta = (d.v as i64 - 100) * strength as i64 * mag as i64 / 6000;
    validate::clamp_dial(d.dial, (100 + delta).clamp(0, 100_000) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_read_like_english() {
        for (a, b) in [("wolf", "wolves"), ("woolback", "woolbacks"), ("driftfish", "driftfish"), ("paleleaf log", "paleleaf logs"), ("glowcap", "glowcaps"), ("daisy", "daisies"), ("torch", "torches"), ("bench", "benches"), ("branchdeer", "branchdeer"), ("knife", "knives"), ("fenhen", "fenhens"), ("lily", "lilies"), ("hullgrain", "hullgrain")] { assert_eq!(plural(a), b); }
        assert_eq!(a("elder log"), "an elder log"); assert_eq!(a("wolf"), "a wolf");
    }
    #[test]
    fn fill_names_and_titles() {
        let n = Names { s: "paleleaf".into(), ss: "paleleaf trees".into(), u: "paleleaf log".into(), uu: "paleleaf logs".into(), q: "the moon is a god".into() };
        assert_eq!(fill("The {ss} Fear the Axe", &n, true), "The Paleleaf Trees Fear the Axe");
        assert_eq!(fill("{Ss} flinch. You felled {uu}.", &n, false), "Paleleaf trees flinch. You felled paleleaf logs.");
        assert_eq!(fill("{V} Holds: {Q}", &n, true), "Wrenfold Holds: The Moon is a God");
        assert_eq!(fill("The Worship of {s}", &Names { s: "the moon".into(), ..Names::default() }, true), "The Worship of the Moon");
        assert_eq!(fill("{s} Kept Holy", &Names { s: "the well".into(), ..Names::default() }, true), "The Well Kept Holy");
        assert_eq!(fill("{Ss} Are as Bad as They Say", &Names { ss: "woolbacks".into(), ..Names::default() }, true), "Woolbacks Are as Bad as They Say");
        assert_eq!(fill("{V} holds that {claim}.", &n, false), "Wrenfold holds that the moon is a god.");
    }
    #[test]
    fn a_weak_law_can_still_afford_its_rules() {
        let spawn = Rule::new(Trigger::DayPhase(Phase::Dawn), &[], &[Effect::Spawn { what: SpawnRef::Same, count: 2, r: 4, inherit: false }]).budget(16, 1);
        let law = Law { rules: vec![LawRule { host: Sel::default(), rule: spawn }], ..Law::default() };
        let weak = scaled(&law, 30, 60);
        assert_eq!(weak.rules[0].rule.budget.cap, 16, "cost of two spawns is 16; scaling to 4 would have silenced the rule");
        assert_eq!(scaled(&law, 100, 200).rules[0].rule.budget.cap, 53);
    }
    #[test]
    fn scaling_is_identity_at_sixty() {
        assert_eq!(scale(1500, 60, 100), 1500); assert_eq!(scale(1500, 100, 100), 2500); assert_eq!(scale(1500, 30, 100), 750);
        assert_eq!(scaled_dial(DialMod { dial: Dial::NightLength, v: 120 }, 60, 100), 120);
        assert_eq!(scaled_dial(DialMod { dial: Dial::NightLength, v: 120 }, 100, 200), 166);
        assert_eq!(scaled_dial(DialMod { dial: Dial::TradePrice, v: 60 }, 100, 100), 34);
        assert_eq!(instance_key(Sym::new("prey_grows_wary"), Thing::creature(Sym::new("woolback"))).as_str(), "prey_grows_wary.woolback");
        assert!(instance_key(Sym::new("a_very_long_template_name_that_goes_on"), Thing::creature(Sym::new("an_equally_long_species_name"))).as_str().len() <= 48);
    }
}
